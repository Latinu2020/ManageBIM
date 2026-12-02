using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;
using TaskDialog = Autodesk.Revit.UI.TaskDialog;

namespace ManageBIM.Revit
{
    /// <summary>
    /// Live Link: synchronised selection Revit &lt;-&gt; ManageBIM (and Navisworks), through small files in
    /// %LOCALAPPDATA%\ManageBIM\Sync. The button starts / stops the link for the current session.
    /// </summary>
    [Transaction(TransactionMode.ReadOnly)]
    public class SyncCommand : IExternalCommand
    {
        public Result Execute(ExternalCommandData data, ref string message, ElementSet elements)
        {
            string msg = message;
            Result r = Safe.Command(GetType().Name.Replace("Command", ""), () => Run(data, ref msg, elements), out string error);
            message = error ?? msg;
            return r;
        }

        private Result Run(ExternalCommandData data, ref string message, ElementSet elements)
        {
            // no dialog on every click: the ribbon button shows the state ("Live Link ● ON")
            bool on = SelectionSync.Toggle();
            App.ShowLiveLinkState(on);
            return Result.Succeeded;
        }
    }

    public static class SelectionSync
    {
        /// <summary>Zoom the active view to what ManageBIM / Navisworks selected.</summary>
        public static bool ZoomOnSync = true;
        public static bool IsOn => _on;
        static bool _on;
        static ExternalEvent _event;
        static System.Threading.Timer _timer;
        static DateTime _seen = DateTime.MinValue;
        static string _lastKey = "";
        static Dictionary<string, ElementId> _index;
        static string _indexDoc;
        static DateTime _indexBuilt = DateTime.MinValue;

        static string Dir => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ManageBIM", "Sync");
        static string Incoming => Path.Combine(Dir, "managebim.sel");
        static string Outgoing => Path.Combine(Dir, "revit.sel");
        const string PEER = "revit";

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
                // the old selection (from before starting) is not applied
                _seen = File.Exists(Incoming) ? File.GetLastWriteTimeUtc(Incoming) : DateTime.MinValue;
                _lastKey = "";
                if (_event == null) _event = ExternalEvent.Create(new Handler());
                _timer = new System.Threading.Timer(_ => { try { _event.Raise(); } catch { } }, null, 500, 500);
                _started = "";
                _beat = DateTime.MinValue;
                Beat(true);
            }
            else
            {
                _timer?.Dispose();
                _timer = null;
                Beat(false);
            }
            return _on;
        }

        class Handler : IExternalEventHandler
        {
            public void Execute(UIApplication app)
            {
                if (!_on) return;
                // a sync error must never disturb the work in Revit, but it is logged (it used to vanish)
                try { Poll(app); } catch (Exception ex) { ManageBimLink.Log("Revit", "Live Link: " + ex.Message); }
            }
            public string GetName() => "ManageBIM selection sync";
        }

        static void Poll(UIApplication app)
        {
            Beat(true);
            UIDocument uidoc = app.ActiveUIDocument;
            if (uidoc == null) return;
            Document doc = uidoc.Document;

            // ---- received from ManageBIM
            if (File.Exists(Incoming))
            {
                DateTime t = File.GetLastWriteTimeUtc(Incoming);
                if (t > _seen)
                {
                    _seen = t;
                    var found = Apply(uidoc, ReadIds(Incoming), ZoomOnSync);
                    _lastKey = Key(found);
                    return;
                }
            }

            // ---- sent to ManageBIM
            ICollection<ElementId> sel = uidoc.Selection.GetElementIds();
            string key = Key(sel);
            if (key == _lastKey) return;
            _lastKey = key;
            var sb = new StringBuilder("MBSEL1\n");
            foreach (ElementId id in sel.Take(20000))
            {
                Element e = doc.GetElement(id);
                if (e == null) continue;
                var parts = new List<string> { e.UniqueId };
                string ifc = e.get_Parameter(BuiltInParameter.IFC_GUID)?.AsString();
                if (!string.IsNullOrEmpty(ifc)) parts.Add(ifc);
                try { parts.Add(ExportUtils.GetExportId(doc, id).ToString()); } catch { }
                sb.Append(string.Join("|", parts)).Append('\n');
            }
            Directory.CreateDirectory(Dir);
            string tmp = Outgoing + ".tmp";
            File.WriteAllText(tmp, sb.ToString());
            if (File.Exists(Outgoing)) File.Delete(Outgoing);
            File.Move(tmp, Outgoing);
        }

        /// <summary>A selection received from ManageBIM / Navisworks: finds the elements by UniqueId /
        /// IFC GUID / export GUID, selects them and (zoom) frames them in the ACTIVE view only -
        /// ShowElements could open Revit's "searching through closed views" dialog on every selection.
        /// Public so the Live Link can be tested inside Revit (pyRevit / MCP).</summary>
        public static List<ElementId> Apply(UIDocument uidoc, List<string> ids, bool zoom)
        {
            Document doc = uidoc.Document;
            var found = new List<ElementId>();
            if (ids.Count > 0)
            {
                var index = Index(doc, false);
                foreach (string s in ids) if (index.TryGetValue(s, out ElementId id) && !found.Contains(id)) found.Add(id);
                if (found.Count == 0 && (DateTime.UtcNow - _indexBuilt).TotalSeconds > 20)
                {
                    index = Index(doc, true);
                    foreach (string s in ids) if (index.TryGetValue(s, out ElementId id) && !found.Contains(id)) found.Add(id);
                }
                if (found.Count == 0)
                    ManageBimLink.Log("Revit", "Live Link: none of the " + ids.Count + " identifiers received is in " + doc.Title + " (" + string.Join(", ", ids.Take(3)) + ")");
            }
            uidoc.Selection.SetElementIds(found);
            if (zoom && found.Count > 0) ZoomTo(uidoc, found);
            return found;
        }

        /// <summary>Frames the elements in the active view (30 % margin). Elements that the active view
        /// does not show are skipped; if it shows none, the view is left as it is.</summary>
        static bool ZoomTo(UIDocument uidoc, List<ElementId> ids)
        {
            try
            {
                View view = uidoc.ActiveView;
                UIView ui = uidoc.GetOpenUIViews().FirstOrDefault(v => v.ViewId == view.Id);
                if (ui == null) return false;
                XYZ min = null, max = null;
                foreach (ElementId id in ids)
                {
                    BoundingBoxXYZ bb = uidoc.Document.GetElement(id)?.get_BoundingBox(view);
                    if (bb == null) continue;
                    XYZ a = bb.Transform.OfPoint(bb.Min), b = bb.Transform.OfPoint(bb.Max);
                    XYZ lo = new XYZ(Math.Min(a.X, b.X), Math.Min(a.Y, b.Y), Math.Min(a.Z, b.Z));
                    XYZ hi = new XYZ(Math.Max(a.X, b.X), Math.Max(a.Y, b.Y), Math.Max(a.Z, b.Z));
                    min = min == null ? lo : new XYZ(Math.Min(min.X, lo.X), Math.Min(min.Y, lo.Y), Math.Min(min.Z, lo.Z));
                    max = max == null ? hi : new XYZ(Math.Max(max.X, hi.X), Math.Max(max.Y, hi.Y), Math.Max(max.Z, hi.Z));
                }
                if (min == null) return false;
                XYZ pad = (max - min) * 0.3 + new XYZ(1, 1, 1); // 30 % + 1 ft, so one small element is not glued to the edges
                ui.ZoomAndCenterRectangle(min - pad, max + pad);
                return true;
            }
            catch (Exception ex)
            {
                ManageBimLink.Log("Revit", "Live Link zoom: " + ex.Message);
                return false;
            }
        }

        public static List<string> ReadIdsFile(string path) => ReadIds(path);

        static string Key(IEnumerable<ElementId> ids) => string.Join(",", ids.Select(i => i.ToString()).OrderBy(s => s, StringComparer.Ordinal));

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

        /// <summary>UniqueId / IfcGUID / export GUID -> element (for the active document, rebuilt when needed).</summary>
        static Dictionary<string, ElementId> Index(Document doc, bool rebuild)
        {
            string key = doc.PathName + "|" + doc.Title;
            if (!rebuild && _index != null && _indexDoc == key) return _index;
            var idx = new Dictionary<string, ElementId>();
            foreach (Element e in new FilteredElementCollector(doc).WhereElementIsNotElementType())
            {
                if (e.Category == null) continue;
                idx[e.UniqueId] = e.Id;
                string ifc = e.get_Parameter(BuiltInParameter.IFC_GUID)?.AsString();
                if (!string.IsNullOrEmpty(ifc)) idx[ifc] = e.Id;
                try { idx[ExportUtils.GetExportId(doc, e.Id).ToString().ToLowerInvariant()] = e.Id; } catch { }
            }
            _index = idx;
            _indexDoc = key;
            _indexBuilt = DateTime.UtcNow;
            return idx;
        }
    }
}
