using System;
using System.IO;
using System.Windows.Forms;
using Autodesk.Navisworks.Api;
using Autodesk.Navisworks.Api.Plugins;
using NwApp = Autodesk.Navisworks.Api.Application;

namespace ManageBIM.Navis
{
    /// <summary>
    /// "Send to ManageBIM": exports the open model directly into ManageBIM (Inbox), with no dialog.
    /// A second send updates the model already open in ManageBIM live.
    /// </summary>
    [Plugin("SendBimc", "MBIM", DisplayName = "Send to ManageBIM", ToolTip = "Send the open model straight into ManageBIM (opens it if needed); send again to update it live")]
    [AddInPlugin(AddInLocation.None)]
    public class SendPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin(GetType().Name.Replace("Plugin", ""), parameters, () => Run(parameters));

        private int Run(string[] parameters)
        {
            Document doc = NwApp.ActiveDocument;
            if (doc == null || doc.Models.Count == 0)
            {
                MessageBox.Show("Open a model first (NWD, NWC, NWF, RVT, DWG, IFC...).", "ManageBIM");
                return 1;
            }
            string src = string.IsNullOrEmpty(doc.FileName) ? doc.Models[0].FileName : doc.FileName;
            string path = ManageBimLink.InboxPath("Navisworks - " + Path.GetFileNameWithoutExtension(src));
            string tmp = ManageBimLink.TempPath(path);
            Progress pr = NwApp.BeginProgress("ManageBIM", "Sending to ManageBIM");
            try
            {
                NwExporter.Result r = NwExporter.Export(doc, tmp, (f, msg) => pr.Update(f));
                ManageBimLink.Log("Navisworks", $"sent: {r.Elements} elements, {r.Triangles} triangles; {r.Timing}");
                NwApp.EndProgress();
                pr = null;
                ManageBimLink.Commit(tmp, path);
                ManageBimLink.EnsureRunning(path);
                return 0;
            }
            catch (OperationCanceledException)
            {
                return 2;
            }
            catch (Exception ex)
            {
                MessageBox.Show("Send to ManageBIM failed:\n" + ex.Message, "ManageBIM");
                return 3;
            }
            finally
            {
                if (pr != null) NwApp.EndProgress();
                try { File.Delete(tmp); } catch { }
            }
        }
    }

    /// <summary>
    /// "Send selection": only the items selected in Navisworks (Selection Tree or 3D view) go to ManageBIM - geometry,
    /// colours, all properties, GUIDs - through the same Inbox. For a big model: select the level, the discipline or the
    /// area that is needed and send just that. A second send of the same model updates it live.
    /// </summary>
    [Plugin("SendSelection", "MBIM", DisplayName = "Send selection to ManageBIM", ToolTip = "Send only the selected elements into ManageBIM")]
    [AddInPlugin(AddInLocation.None)]
    public class SendSelectionPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin(GetType().Name.Replace("Plugin", ""), parameters, () => Run(parameters));

        private int Run(string[] parameters)
        {
            Document doc = NwApp.ActiveDocument;
            if (doc == null || doc.Models.Count == 0)
            {
                MessageBox.Show("Open a model first (NWD, NWC, NWF, RVT, DWG, IFC...).", "ManageBIM");
                return 1;
            }
            var items = new System.Collections.Generic.List<ModelItem>(doc.CurrentSelection.SelectedItems);
            if (items.Count == 0)
            {
                MessageBox.Show("Select the elements to send (in the Selection Tree or in the 3D view), then press Send selection.", "ManageBIM");
                return 1;
            }
            string src = string.IsNullOrEmpty(doc.FileName) ? doc.Models[0].FileName : doc.FileName;
            string path = ManageBimLink.InboxPath("Navisworks - " + Path.GetFileNameWithoutExtension(src) + " (selection)");
            string tmp = ManageBimLink.TempPath(path);
            Progress pr = NwApp.BeginProgress("ManageBIM", "Sending the selection to ManageBIM");
            try
            {
                NwExporter.Result r = NwExporter.Export(doc, tmp, (f, msg) => pr.Update(f), items);
                NwApp.EndProgress();
                pr = null;
                ManageBimLink.Commit(tmp, path);
                ManageBimLink.EnsureRunning(path);
                ManageBimLink.Log("Navisworks", $"selection sent: {items.Count} items -> {r.Elements} elements, {r.Triangles} triangles");
                return 0;
            }
            catch (OperationCanceledException)
            {
                return 2;
            }
            catch (Exception ex)
            {
                MessageBox.Show("Send selection failed:\n" + ex.Message, "ManageBIM");
                return 3;
            }
            finally
            {
                if (pr != null) NwApp.EndProgress();
                try { File.Delete(tmp); } catch { }
            }
        }
    }

    /// <summary>
    /// The "Export to ManageBIM (.bimc)" button in the Tool add-ins tab.
    /// From Automation (nwd2bimc.exe): parameters[0] = the .bimc path, no dialogs.
    /// </summary>
    [Plugin("ExportBimc", "MBIM", DisplayName = "Export to ManageBIM (.bimc)", ToolTip = "Export the open model (geometry, colours, all properties) to a ManageBIM .bimc file")]
    [AddInPlugin(AddInLocation.None)]
    public class ExportPlugin : AddInPlugin
    {
        public override int Execute(params string[] parameters) => Safe.Plugin(GetType().Name.Replace("Plugin", ""), parameters, () => Run(parameters));

        private static System.Collections.Generic.List<ModelItem> TestSelection(Document doc, string spec)
        {
            var parts = spec.Split(':');
            if (parts[0] == "leaf")
            {
                // "leaf:N": every 7th leaf node with geometry, N of them (a click on a deep node in the Selection Tree)
                int want = int.Parse(parts[1]), k = 0;
                var leaves = new System.Collections.Generic.List<ModelItem>();
                foreach (ModelItem it in doc.Models[0].RootItem.Descendants)
                {
                    if (it.HasGeometry && !it.Children.GetEnumerator().MoveNext() && (k++ % 7 == 0)) leaves.Add(it);
                    if (leaves.Count >= want) break;
                }
                return leaves;
            }
            int depth = int.Parse(parts[0]), count = int.Parse(parts[1]);
            var level = new System.Collections.Generic.List<ModelItem> { doc.Models[0].RootItem };
            for (int d = 0; d < depth; d++)
            {
                var next = new System.Collections.Generic.List<ModelItem>();
                foreach (ModelItem it in level) foreach (ModelItem c in it.Children) next.Add(c);
                level = next;
            }
            var pick = new System.Collections.Generic.List<ModelItem>();
            foreach (ModelItem it in level)
            {
                bool geo = false;
                foreach (ModelItem g in it.DescendantsAndSelf) { if (g.HasGeometry) { geo = true; break; } }
                if (geo) pick.Add(it);
                if (pick.Count >= count) break;
            }
            return pick;
        }

        private int Run(string[] parameters)
        {
            Document doc = NwApp.ActiveDocument;
            bool batch = parameters != null && parameters.Length > 0 && !string.IsNullOrWhiteSpace(parameters[0]);
            if (doc == null || doc.Models.Count == 0)
            {
                if (!batch) MessageBox.Show("Open a model first (NWD, NWC, NWF, RVT, DWG, IFC...).", "ManageBIM");
                return 1;
            }
            string path;
            if (batch)
            {
                path = parameters[0];
            }
            else
            {
                string src = string.IsNullOrEmpty(doc.FileName) ? (doc.Models.Count > 0 ? doc.Models[0].FileName : "") : doc.FileName;
                using (var dlg = new SaveFileDialog { Title = "Export to ManageBIM", Filter = "ManageBIM model (*.bimc)|*.bimc", FileName = Path.GetFileNameWithoutExtension(src) + ".bimc" })
                {
                    if (!string.IsNullOrEmpty(src) && Directory.Exists(Path.GetDirectoryName(src))) dlg.InitialDirectory = Path.GetDirectoryName(src);
                    if (dlg.ShowDialog() != DialogResult.OK) return 0;
                    path = dlg.FileName;
                }
            }

            Progress pr = batch ? null : NwApp.BeginProgress("ManageBIM", "Exporting to .bimc");
            try
            {
                var t0 = DateTime.Now;
                string progFile = path + ".progress";
                // in Navisworks: the progress bar; from nwd2bimc: a small file read by nwd2bimc / ManageBIM
                Func<double, string, bool> report = (f, msg) =>
                {
                    if (pr != null) return pr.Update(f);
                    try { File.WriteAllText(progFile, f.ToString("0.000", System.Globalization.CultureInfo.InvariantCulture) + "\t" + msg); } catch { }
                    return true;
                };
                // tests (nwd2bimc, MANAGEBIM_NW_SELECT=<depth>:<count>): the first <count> nodes with geometry at that depth
                // of the first model, exported as a selection - the same code path as the Send selection button
                System.Collections.Generic.List<ModelItem> testSel = null;
                if (batch && parameters.Length > 1 && parameters[1].StartsWith("select:")) testSel = TestSelection(doc, parameters[1].Substring(7));
                NwExporter.Result r;
                try { r = NwExporter.Export(doc, path, report, testSel); }
                finally { try { File.Delete(progFile); } catch { } }
                File.WriteAllText(path + ".log", $"OK {r.Elements} elements, {r.Triangles} triangles, {r.Bytes} bytes, {(DateTime.Now - t0).TotalSeconds:0.0} s\r\n" + r.Timing + "\r\n" + string.Join("\r\n", r.Warnings));
                if (!batch)
                {
                    NwApp.EndProgress();
                    pr = null;
                    MessageBox.Show($"Exported {r.Elements:N0} elements ({r.Triangles:N0} triangles) to\n{path}\n\n{r.Bytes / 1e6:0.0} MB in {(DateTime.Now - t0).TotalSeconds:0.0} s." + (r.Warnings.Count > 0 ? $"\n\n{r.Warnings.Count} warnings (see {Path.GetFileName(path)}.log)." : ""), "ManageBIM");
                }
                return 0;
            }
            catch (OperationCanceledException)
            {
                return 2;
            }
            catch (Exception ex)
            {
                try { File.WriteAllText(path + ".log", "ERROR " + ex); } catch { }
                if (!batch) MessageBox.Show("Export failed:\n" + ex.Message, "ManageBIM");
                return 3;
            }
            finally
            {
                if (pr != null) NwApp.EndProgress();
            }
        }
    }
}
