using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Windows.Forms;
using Autodesk.Navisworks.Api;
using Autodesk.Navisworks.Api.Plugins;
using NwApp = Autodesk.Navisworks.Api.Application;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Live Link: the selection synchronised Navisworks &lt;-&gt; ManageBIM (and Revit), through small files in
    /// %LOCALAPPDATA%\ManageBIM\Sync. The button starts / stops the link for the current session.
    /// </summary>
    [Plugin("ManageBIMSync", "MBIM", DisplayName = "Sync Selection", ToolTip = "Live Link: the selection follows ManageBIM and Revit, both ways (click again to stop)")]
    [AddInPlugin(AddInLocation.None)]
    public class SyncPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin(GetType().Name.Replace("Plugin", ""), parameters, () => Run(parameters));

        private int Run(string[] parameters)
        {
            bool on = NavisSync.Toggle();
            MessageBox.Show(on
                ? "Selection sync is ON.\n\nSelect items in Navisworks and they are selected in ManageBIM (and Revit); select in ManageBIM and they are selected here.\n\nIn ManageBIM: Select › Live Link › Sync Selection.\nRun this command again to stop."
                : "Selection sync is OFF.", "ManageBIM");
            return 0;
        }
    }

    internal static class NavisSync
    {
        static bool _on;
        static Timer _timer;
        static DateTime _seen = DateTime.MinValue;
        static string _lastKey = "";
        static Dictionary<string, ModelItem> _index;
        static Document _indexDoc;
        static int _indexModels = -1;
        static DateTime _indexBuilt = DateTime.MinValue;

        static readonly HashSet<string> IdProps = new HashSet<string> { "IfcGUID", "IFC GUID", "Ifc GUID", "GlobalId", "IfcGlobalId", "UniqueId", "Unique Id" };

        public static bool IsOn { get { return _on; } }

        /// <summary>Zoom the view to what ManageBIM / Revit selected (ribbon: Live Link > Zoom to selection).</summary>
        public static bool ZoomOnSync = true;

        static string Dir => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ManageBIM", "Sync");
        static string Incoming => Path.Combine(Dir, "managebim.sel");
        static string Outgoing => Path.Combine(Dir, "navis.sel");
        const string PEER = "navis";

        // ---- "the link is on" for ManageBIM: <peer>.on = the time the link was started (unix seconds), its date is
        // refreshed every few seconds while it runs (a file left by a crash goes stale); ManageBIM turns its own Live
        // Link on when it sees a fresh one, so one button is enough
        static string OnFile => Path.Combine(Dir, PEER + ".on");
        static string _started = "";
        static DateTime _beat = DateTime.MinValue;

        static void Beat(bool on)
        {
            try
            {
                if (!on) { if (File.Exists(OnFile)) File.Delete(OnFile); return; }
                if (_started.Length == 0) _started = DateTimeOffset.UtcNow.ToUnixTimeSeconds().ToString(System.Globalization.CultureInfo.InvariantCulture);
                if ((DateTime.UtcNow - _beat).TotalSeconds < 4) return;
                _beat = DateTime.UtcNow;
                Directory.CreateDirectory(Dir);
                File.WriteAllText(OnFile, _started);
            }
            catch { }
        }

        public static bool Toggle()
        {
            _on = !_on;
            if (_on)
            {
                _seen = File.Exists(Incoming) ? File.GetLastWriteTimeUtc(Incoming) : DateTime.MinValue;
                _lastKey = "";
                // timer on the UI thread: the Navisworks API can be used directly
                _timer = new Timer { Interval = 500 };
                // never disturbs the work in Navisworks, but a failure is logged (it used to vanish)
                _timer.Tick += (s, e) => { try { Poll(); } catch (Exception ex) { ManageBimLink.Log("Navisworks", "Live Link: " + ex.Message); } };
                _timer.Start();
                _started = "";
                _beat = DateTime.MinValue;
                Beat(true);
            }
            else
            {
                _timer?.Stop();
                _timer?.Dispose();
                _timer = null;
                Beat(false);
            }
            return _on;
        }

        static void Poll()
        {
            Beat(true);
            Document doc = NwApp.ActiveDocument;
            if (doc == null || doc.Models.Count == 0) return;

            // ---- received from ManageBIM
            if (File.Exists(Incoming))
            {
                DateTime t = File.GetLastWriteTimeUtc(Incoming);
                if (t > _seen)
                {
                    _seen = t;
                    var found = Apply(doc, ReadIds(Incoming), ZoomOnSync);
                    _lastKey = Key(found);
                    return;
                }
            }

            // ---- sent to ManageBIM
            ModelItemCollection sel = doc.CurrentSelection.SelectedItems;
            string key = Key(sel);
            if (key == _lastKey) return;
            _lastKey = key;
            var sb = new StringBuilder("MBSEL1\n");
            int n = 0;
            foreach (ModelItem it in sel)
            {
                if (++n > 20000) break;
                // a geometry node (IFC / NWC) has no identifiers: they are on its element node above it
                var parts = Ids(it);
                for (ModelItem a = it.Parent; parts.Count == 0 && a != null; a = a.Parent) parts = Ids(a);
                if (parts.Count > 0) sb.Append(string.Join("|", parts)).Append('\n');
            }
            Directory.CreateDirectory(Dir);
            string tmp = Outgoing + ".tmp";
            File.WriteAllText(tmp, sb.ToString());
            if (File.Exists(Outgoing)) File.Delete(Outgoing);
            File.Move(tmp, Outgoing);
        }

        /// <summary>A selection received from ManageBIM / Revit: finds the items by their identifiers,
        /// selects them and (zoom) frames them. Used by the Live Link timer and by the
        /// ManageBIMSyncCheck test plugin, so the test runs exactly this code.</summary>
        public static ModelItemCollection Apply(Document doc, List<string> ids, bool zoom)
        {
            var found = new ModelItemCollection();
            var index = Index(doc, false);
            foreach (string s in ids) if (index.TryGetValue(s, out ModelItem it) && !found.Contains(it)) found.Add(it);
            // nothing found with an index older than a few seconds: the model may have changed - rebuild once
            if (found.Count == 0 && ids.Count > 0 && (DateTime.UtcNow - _indexBuilt).TotalSeconds > 20)
            {
                index = Index(doc, true);
                foreach (string s in ids) if (index.TryGetValue(s, out ModelItem it) && !found.Contains(it)) found.Add(it);
            }
            if (ids.Count > 0 && found.Count == 0)
                ManageBimLink.Log("Navisworks", "Live Link: none of the " + ids.Count + " identifiers received is in this model (" + string.Join(", ", ids.Take(3)) + ")");
            doc.CurrentSelection.CopyFrom(found);
            if (zoom && found.Count > 0) ZoomTo(doc, found);
            return found;
        }

        /// <summary>The identifiers Navisworks gives an item (for the test report).</summary>
        public static List<string> IdsOf(ModelItem it) => Ids(it);

        public static List<string> ReadIdsFile(string path) => ReadIds(path);

        /// <summary>Frames the items in the current view, with a 30 % margin (a clash pair or one
        /// element is not glued to the window edges); a failure leaves the view as it was.</summary>
        static void ZoomTo(Document doc, ModelItemCollection items)
        {
            try
            {
                BoundingBox3D bb = items.BoundingBox(true);
                if (bb == null || bb.IsEmpty) return;
                Vector3D half = new Vector3D(bb.Size.X * 0.65 + 0.3, bb.Size.Y * 0.65 + 0.3, bb.Size.Z * 0.65 + 0.3);
                Point3D c = bb.Center;
                var padded = new BoundingBox3D(new Point3D(c.X - half.X, c.Y - half.Y, c.Z - half.Z), new Point3D(c.X + half.X, c.Y + half.Y, c.Z + half.Z));
                Viewpoint vp = doc.CurrentViewpoint.CreateCopy();
                vp.ZoomBox(padded);
                doc.CurrentViewpoint.CopyFrom(vp);
            }
            catch (Exception ex)
            {
                ManageBimLink.Log("Navisworks", "Live Link zoom failed: " + ex.Message);
            }
        }

        /// <summary>The Navisworks GUID + IfcGUID / GlobalId / UniqueId from the properties.</summary>
        static List<string> Ids(ModelItem it)
        {
            var parts = new List<string>();
            if (it.InstanceGuid != Guid.Empty) parts.Add(it.InstanceGuid.ToString().ToLowerInvariant());
            string elementId = null, sourceFile = null;
            try
            {
                foreach (PropertyCategory cat in it.PropertyCategories)
                    foreach (DataProperty p in cat.Properties)
                    {
                        // Revit NWC: no GUID, only the Revit element id of the source file
                        if (cat.DisplayName == "Element ID" && p.DisplayName == "Value") { try { elementId = p.Value?.ToDisplayString(); } catch { } }
                        if (cat.DisplayName == "Item" && p.DisplayName == "Source File") { try { sourceFile = p.Value?.ToDisplayString(); } catch { } }
                        if (!IdProps.Contains(p.DisplayName)) continue;
                        string v;
                        try { v = p.Value == null ? "" : p.Value.ToDisplayString(); } catch { continue; }
                        v = v.Trim();
                        if (v.Length == 0) continue;
                        if (v.Length == 36 && v.Count(c => c == '-') == 4) v = v.ToLowerInvariant();
                        if (!parts.Contains(v)) parts.Add(v);
                    }
            }
            catch { }
            if (!string.IsNullOrWhiteSpace(elementId))
            {
                // the same key as sync::element_key in ManageBIM: "eid:<file name, lower case>#<element id>"
                string file = (sourceFile ?? "").Trim();
                file = file.Substring(Math.Max(file.LastIndexOfAny(new[] { '\\', '/' }) + 1, 0)).ToLowerInvariant();
                string k = "eid:" + file + "#" + elementId.Trim();
                if (!parts.Contains(k)) parts.Add(k);
            }
            return parts;
        }

        static string Key(ModelItemCollection items)
        {
            var sb = new StringBuilder();
            sb.Append(items.Count).Append(':');
            foreach (ModelItem it in items.Take(5000)) sb.Append(it.GetHashCode()).Append(',');
            return sb.ToString();
        }

        static List<string> ReadIds(string path)
        {
            var list = new List<string>();
            string[] lines;
            try { lines = File.ReadAllLines(path); } catch { return list; }
            if (lines.Length == 0 || lines[0].Trim() != "MBSEL1") return list;
            foreach (string l in lines.Skip(1))
                foreach (string t in l.Split('|'))
                {
                    string s = t.Trim();
                    if (s.Length == 0) continue;
                    list.Add(s.Length == 36 && s.Count(c => c == '-') == 4 ? s.ToLowerInvariant() : s);
                }
            return list;
        }

        /// <summary>identifier -> object, rebuilt when needed. Every node that has an identifier: in IFC / NWC
        /// files the GUID is on the element node and the geometry below it has none (indexing only the
        /// geometry nodes found nothing, so a selection from ManageBIM was never applied).</summary>
        static Dictionary<string, ModelItem> Index(Document doc, bool rebuild)
        {
            if (!rebuild && _index != null && ReferenceEquals(_indexDoc, doc) && _indexModels == doc.Models.Count) return _index;
            var idx = new Dictionary<string, ModelItem>();
            foreach (ModelItem it in doc.Models.RootItemDescendantsAndSelf)
            {
                // geometry-only leaves (no children, no instance GUID) carry no identifiers and are most
                // of the nodes of a large model: reading their properties would freeze Navisworks
                if (it.HasGeometry && it.InstanceGuid == Guid.Empty && !it.Children.Any()) continue;
                foreach (string s in Ids(it))
                    if (!idx.ContainsKey(s)) idx[s] = it;
            }
            _index = idx;
            _indexDoc = doc;
            _indexModels = doc.Models.Count;
            _indexBuilt = DateTime.UtcNow;
            return idx;
        }
    }
}
