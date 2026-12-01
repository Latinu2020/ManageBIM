using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using Autodesk.Navisworks.Api;
using Autodesk.Navisworks.Api.Plugins;
using NwApp = Autodesk.Navisworks.Api.Application;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Test of the Live Link (tools\test-addins.ps1, Automation API): applies a ManageBIM selection
    /// file exactly like the live timer (NavisSync.Apply - select + zoom) and writes a report:
    /// identifiers requested / found, items selected, whether the camera moved, and the identifier
    /// properties Navisworks has on the first items (to see why an identifier would not match).
    /// Parameters: file=&lt;managebim.sel&gt; out=&lt;report.txt&gt;. Returns 0 when the selection was found,
    /// selected and framed.
    /// </summary>
    [Plugin("ManageBIMSyncCheck", "MBIM", DisplayName = "ManageBIM Live Link check")]
    [AddInPlugin(AddInLocation.None)]
    public class SyncCheckPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin("SyncCheck", parameters, () => Run(parameters));

        private static string Arg(string[] ps, string key) =>
            ps?.FirstOrDefault(p => p.StartsWith(key + "=", StringComparison.OrdinalIgnoreCase))?.Substring(key.Length + 1);

        private int Run(string[] parameters)
        {
            string file = Arg(parameters, "file"), outp = Arg(parameters, "out");
            Document doc = NwApp.ActiveDocument;
            var r = new StringBuilder();
            if (doc == null || doc.Models.Count == 0 || file == null) { r.AppendLine("ERROR no document or no file="); Write(outp, r); return 3; }

            // what Navisworks knows about the first items with geometry: their identifiers and every
            // property whose name looks like an identifier
            int shown = 0;
            foreach (ModelItem it in doc.Models.RootItemDescendantsAndSelf)
            {
                if (!it.HasGeometry) continue;
                r.AppendLine("ITEM " + it.DisplayName + " | ids: " + string.Join(", ", NavisSync.IdsOf(it)));
                // the identifiers usually sit on an ancestor (the element node), not on the geometry
                for (ModelItem a = it.Parent; a != null; a = a.Parent)
                    r.AppendLine("  PARENT " + a.DisplayName + " [" + a.ClassDisplayName + "] | ids: " + string.Join(", ", NavisSync.IdsOf(a)));
                foreach (PropertyCategory cat in it.Parent?.PropertyCategories ?? it.PropertyCategories)
                    foreach (DataProperty p in cat.Properties)
                    {
                        string n = p.DisplayName ?? "";
                        if (n.IndexOf("guid", StringComparison.OrdinalIgnoreCase) < 0 && n.IndexOf("global", StringComparison.OrdinalIgnoreCase) < 0 && n.IndexOf("uniqueid", StringComparison.OrdinalIgnoreCase) < 0 && n.IndexOf("unique id", StringComparison.OrdinalIgnoreCase) < 0) continue;
                        string v; try { v = p.Value?.ToDisplayString(); } catch { v = "?"; }
                        r.AppendLine("  PROP " + cat.DisplayName + " / " + n + " = " + v);
                    }
                if (++shown >= 3) break;
            }

            List<string> ids = NavisSync.ReadIdsFile(file);
            Point3D before = doc.CurrentViewpoint.Value.Position;
            ModelItemCollection found = NavisSync.Apply(doc, ids, true);
            Point3D after = doc.CurrentViewpoint.Value.Position;
            double moved = Math.Sqrt(Math.Pow(after.X - before.X, 2) + Math.Pow(after.Y - before.Y, 2) + Math.Pow(after.Z - before.Z, 2));
            int selected = doc.CurrentSelection.SelectedItems.Count;
            r.AppendLine("REQUESTED " + ids.Count);
            r.AppendLine("FOUND " + found.Count);
            r.AppendLine("SELECTED " + selected);
            r.AppendLine("CAMERA_MOVED " + moved.ToString("0.###", System.Globalization.CultureInfo.InvariantCulture));
            Write(outp, r);
            return found.Count > 0 && selected == found.Count && moved > 1e-6 ? 0 : 2;
        }

        private static void Write(string path, StringBuilder r)
        {
            if (!string.IsNullOrEmpty(path)) File.WriteAllText(path, r.ToString());
        }
    }
}
