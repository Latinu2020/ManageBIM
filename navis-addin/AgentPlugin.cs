using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;
using Autodesk.Navisworks.Api;
using Autodesk.Navisworks.Api.Plugins;
using NwApp = Autodesk.Navisworks.Api.Application;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Live MCP bridge for Navisworks (the equivalent of the pyRevit agent in Revit).
    /// A small HTTP server on 127.0.0.1 answers read-only queries about the open document
    /// and runs a few commands on the Navisworks UI thread. tools/navis_mcp_server.py
    /// exposes these endpoints as MCP tools for OpenCode / Claude / any MCP client.
    /// </summary>
    [Plugin("ManageBIMAgent", "MBIM", DisplayName = "Live MCP bridge", ToolTip = "Start / stop the local live bridge (MCP) for this Navisworks session")]
    [AddInPlugin(AddInLocation.None)]
    public class AgentPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin(GetType().Name.Replace("Plugin", ""), parameters, () => NavisAgent.Toggle());
    }

    internal sealed class AgentRequest
    {
        public string Method, Path, Query, Body;
        public string Response = "{}";
        public readonly ManualResetEvent Done = new ManualResetEvent(false);
    }

    internal static class NavisAgent
    {
        private static readonly object Gate = new object();
        private static readonly Queue<AgentRequest> Queue = new Queue<AgentRequest>();
        private static TcpListener _listener;
        private static Thread _thread;
        private static System.Windows.Forms.Timer _timer;
        private static int _port = 8765;

        public static bool IsOn { get { return _listener != null; } }
        public static int Port { get { return _port; } }

        public static int Start() { return StartCore(); }
        public static void Stop() { StopCore(); }

        private static int ConfiguredPort()
        {
            int p;
            return int.TryParse(Environment.GetEnvironmentVariable("MANAGEBIM_NAVIS_PORT"), out p) && p > 1024 && p < 65535 ? p : 8765;
        }

        public static int Toggle()
        {
            if (IsOn) { StopCore(); return 0; }
            return StartCore();
        }

        private static int StartCore()
        {
            _port = ConfiguredPort();
            try
            {
                _listener = new TcpListener(IPAddress.Loopback, _port);
                _listener.Start();
            }
            catch (Exception ex)
            {
                MessageBox.Show("Could not start the ManageBIM live bridge on port " + _port + ":\n" + ex.Message, "ManageBIM");
                _listener = null;
                return 1;
            }
            lock (Gate) Queue.Clear();
            // the Navisworks API is STA: all calls happen in this timer on the UI thread
            _timer = new System.Windows.Forms.Timer { Interval = 40 };
            _timer.Tick += (s, e) => Pump();
            _timer.Start();
            _thread = new Thread(Serve) { IsBackground = true, Name = "ManageBIM.Navis.Agent" };
            _thread.Start();
            ManageBimLink.Log("Navisworks", "Live MCP bridge listening on http://127.0.0.1:" + _port);
            return 0;
        }

        private static void StopCore()
        {
            try { if (_listener != null) _listener.Stop(); } catch { }
            _listener = null;
            if (_timer != null) { _timer.Stop(); _timer.Dispose(); }
            _timer = null;
            lock (Gate)
            {
                while (Queue.Count > 0) Queue.Dequeue().Done.Set();
            }
        }

        private static void Serve()
        {
            while (IsOn)
            {
                TcpClient client = null;
                try
                {
                    client = _listener.AcceptTcpClient();
                    var stream = client.GetStream();
                    var req = Read(stream);
                    lock (Gate) Queue.Enqueue(req);
                    if (!req.Done.WaitOne(20000)) req.Response = "{\"ok\":false,\"error\":\"timeout\"}";
                    var bytes = Encoding.UTF8.GetBytes(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: " +
                        Encoding.UTF8.GetByteCount(req.Response) + "\r\nConnection: close\r\n\r\n" + req.Response);
                    stream.Write(bytes, 0, bytes.Length);
                    stream.Flush();
                }
                catch { /* a closed client must never stop the bridge */ }
                finally { if (client != null) try { client.Close(); } catch { } }
            }
        }

        private static AgentRequest Read(NetworkStream s)
        {
            var head = new StringBuilder();
            var one = new byte[1];
            while (s.Read(one, 0, 1) == 1)
            {
                head.Append((char)one[0]);
                if (head.Length >= 4 && head.ToString(head.Length - 4, 4) == "\r\n\r\n") break;
            }
            string[] lines = head.ToString().Split(new[] { "\r\n" }, StringSplitOptions.None);
            string first = lines.Length > 0 ? lines[0] : "GET / HTTP/1.1";
            string[] parts = first.Split(' ');
            string target = parts.Length > 1 ? parts[1] : "/";
            int q = target.IndexOf('?');
            var r = new AgentRequest
            {
                Method = parts.Length > 0 ? parts[0] : "GET",
                Path = q < 0 ? target : target.Substring(0, q),
                Query = q < 0 ? "" : target.Substring(q + 1)
            };
            int len = 0;
            foreach (string l in lines)
                if (l.StartsWith("Content-Length:", StringComparison.OrdinalIgnoreCase))
                    int.TryParse(l.Substring(15).Trim(), out len);
            if (len > 0 && len < 1024 * 1024)
            {
                var body = new byte[len];
                int got = 0;
                while (got < len) { int n = s.Read(body, got, len - got); if (n <= 0) break; got += n; }
                r.Body = Encoding.UTF8.GetString(body, 0, got);
            }
            return r;
        }

        private static void Pump()
        {
            AgentRequest r = null;
            lock (Gate) { if (Queue.Count > 0) r = Queue.Dequeue(); }
            if (r == null) return;
            try { r.Response = Handle(r); }
            catch (Exception ex) { r.Response = "{\"ok\":false,\"error\":" + Q(ex.Message) + "}"; }
            r.Done.Set();
        }

        // ---------------------------------------------------------------- HTTP handlers (UI thread)
        private static string Handle(AgentRequest r)
        {
            switch (r.Path.TrimEnd('/'))
            {
                case "/": return Help();
                case "/status": return Status();
                case "/selection": return Selection();
                case "/elements": return Elements(r.Query);
                case "/command": return Command(r.Body);
                default: return "{\"ok\":false,\"error\":\"unknown endpoint\"}";
            }
        }

        private static string Help()
        {
            return "{\"ok\":true,\"endpoints\":[\"/status\",\"/selection\",\"/elements?filter=&limit=\",\"/command {\"name\":\"sync|select|export\"}\"]}";
        }

        private static Document Doc { get { return NwApp.ActiveDocument; } }

        private static string Status()
        {
            Document doc = Doc;
            int sel = doc != null ? doc.CurrentSelection.SelectedItems.Count : 0;
            int models = doc != null ? doc.Models.Count : 0;
            return "{\"ok\":true,\"bridge\":true,\"port\":" + _port +
                ",\"sync\":" + (NavisSync.IsOn ? "true" : "false") +
                ",\"document\":" + Q(doc == null ? "" : (string.IsNullOrEmpty(doc.FileName) ? doc.Title : doc.FileName)) +
                ",\"models\":" + models + ",\"selected\":" + sel + "}";
        }

        private static string Selection()
        {
            Document doc = Doc;
            var sb = new StringBuilder("{\"ok\":true,\"selection\":[");
            if (doc != null)
            {
                int i = 0;
                foreach (ModelItem it in doc.CurrentSelection.SelectedItems)
                {
                    if (i++ > 0) sb.Append(',');
                    Item(sb, it, 0);
                }
            }
            return sb.Append("]}").ToString();
        }

        private static string Elements(string query)
        {
            string filter = QArg(query, "filter").ToLowerInvariant();
            int limit = 200;
            int.TryParse(QArg(query, "limit"), out limit);
            limit = Math.Max(1, Math.Min(2000, limit));
            Document doc = Doc;
            var sb = new StringBuilder("{\"ok\":true,\"elements\":[");
            int n = 0;
            if (doc != null)
            {
                foreach (ModelItem it in doc.Models.RootItemDescendantsAndSelf)
                {
                    string nm = it.DisplayName ?? "";
                    if (nm.Length == 0) continue;
                    if (filter.Length > 0 && nm.ToLowerInvariant().IndexOf(filter, StringComparison.Ordinal) < 0) continue;
                    if (n++ > 0) sb.Append(',');
                    sb.Append("{\"id\":").Append(Q(it.InstanceGuid != Guid.Empty ? it.InstanceGuid.ToString() : ""))
                      .Append(",\"name\":").Append(Q(nm))
                      .Append(",\"type\":").Append(Q(it.ClassDisplayName ?? ""))
                      .Append(",\"hasGeometry\":").Append(it.HasGeometry ? "true" : "false").Append('}');
                    if (n >= limit) break;
                }
            }
            return sb.Append("]}").ToString();
        }

        private static void Item(StringBuilder sb, ModelItem it, int props)
        {
            string id = it.InstanceGuid != Guid.Empty ? it.InstanceGuid.ToString() : "";
            string name = it.DisplayName ?? it.ClassDisplayName ?? "";
            string type = it.ClassDisplayName ?? "";
            sb.Append("{\"id\":").Append(Q(id)).Append(",\"name\":").Append(Q(name))
              .Append(",\"type\":").Append(Q(type)).Append(",\"props\":").Append(props).Append('}');
        }

        private static string Command(string body)
        {
            string name = Arg(body, "name").ToLowerInvariant();
            if (name == "sync")
            {
                bool on = NavisSync.Toggle();
                return "{\"ok\":true,\"sync\":" + (on ? "true" : "false") + "}";
            }
            if (name == "select")
            {
                string filter = Arg(body, "filter").ToLowerInvariant();
                Document doc = Doc;
                if (doc == null || filter.Length == 0) return "{\"ok\":false,\"error\":\"filter required\"}";
                var found = new ModelItemCollection();
                foreach (ModelItem it in doc.Models.RootItemDescendantsAndSelf)
                {
                    string nm = it.DisplayName ?? "";
                    if (nm.Length == 0) continue;
                    if (nm.ToLowerInvariant().IndexOf(filter, StringComparison.Ordinal) < 0) continue;
                    if (!it.HasGeometry && !it.Children.Any(c => c.HasGeometry)) continue;
                    found.Add(it);
                    if (found.Count >= 200) break;
                }
                doc.CurrentSelection.CopyFrom(found);
                return "{\"ok\":true,\"selected\":" + found.Count + "}";
            }
            if (name == "export")
            {
                string path = Arg(body, "path");
                Document doc = Doc;
                if (doc == null || path.Length == 0) return "{\"ok\":false,\"error\":\"path required\"}";
                string tmp = path + ".tmp";
                var r = NwExporter.Export(doc, tmp, null);
                File.Move(tmp, path);
                return "{\"ok\":true,\"elements\":" + r.Elements + ",\"triangles\":" + r.Triangles + ",\"bytes\":" + r.Bytes + "}";
            }
            return "{\"ok\":false,\"error\":\"unknown command\"}";
        }

        // query-string value (filter=...&limit=...), URL-decoded
        private static string QArg(string query, string key)
        {
            if (string.IsNullOrEmpty(query)) return "";
            foreach (string pair in query.Split('&'))
            {
                int eq = pair.IndexOf('=');
                if (eq < 0) continue;
                if (Uri.UnescapeDataString(pair.Substring(0, eq)) != key) continue;
                return Uri.UnescapeDataString(pair.Substring(eq + 1));
            }
            return "";
        }

        private static string Arg(string text, string key)
        {
            if (string.IsNullOrEmpty(text)) return "";
            var m = Regex.Match(text, "\"" + Regex.Escape(key) + "\"\\s*:\\s*\"([^\"]*)\"");
            return m.Success ? m.Groups[1].Value : "";
        }

        private static string Q(string s)
        {
            if (s == null) s = "";
            return "\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\r", " ").Replace("\n", " ") + "\"";
        }
    }
}
