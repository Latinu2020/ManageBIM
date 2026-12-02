using System;
using System.IO;
using Autodesk.Revit.UI;
using Autodesk.Revit.UI.Events;

namespace ManageBIM.Revit
{
    /// <summary>
    /// Self-test for tools\test-addins.ps1 (Revit has no headless mode). Only when Revit is started with the
    /// environment variable MANAGEBIM_AUTOTEST=&lt;folder&gt; and a model: once the model is open and Revit is
    /// idle, the 3D view is exported exactly like "Send to ManageBIM" into &lt;folder&gt;\revit.bimc, the result
    /// goes to &lt;folder&gt;\revit.result ("OK &lt;elements&gt;" or "FAIL &lt;error&gt;") and Revit closes.
    /// Without the variable nothing is registered.
    /// </summary>
    internal static class AutoTest
    {
        private static string _dir;
        private static bool _done;

        public static void Register(UIControlledApplication app)
        {
            _dir = Environment.GetEnvironmentVariable("MANAGEBIM_AUTOTEST");
            if (string.IsNullOrEmpty(_dir)) return;
            app.Idling += OnIdling;
        }

        /// <summary>The Levels and Walk path commands' work on synthetic input, inside a transaction group that is rolled back.</summary>
        private static string LevelsAndWalk(Autodesk.Revit.DB.Document doc)
        {
            using (var g = new Autodesk.Revit.DB.TransactionGroup(doc, "ManageBIM autotest"))
            {
                g.Start();
                try
                {
                    string tmp = Path.Combine(_dir, "levels.txt");
                    File.WriteAllText(tmp, "MBLEVELS1\nL\tMB Test A\t123.456\nL\tMB Test B\t130.5\n");
                    var plan = LevelsCommand.Compare(doc, LevelsCommand.Read(tmp));
                    int[] made = LevelsCommand.Apply(doc, plan, true);
                    var again = LevelsCommand.Compare(doc, LevelsCommand.Read(tmp));
                    string levels = $"levels: {plan.Missing.Count} missing, {made[0]} created, {made[1]} plans, then {again.Missing.Count} missing";
                    string wf = Path.Combine(_dir, "walkpath.txt");
                    File.WriteAllText(wf, "MBWALK 1\nNAME\tAutoTest\nSPEED\t1.4\nEYE\t1.7\nFOV\t60\nP\t0 0 0\nP\t10 0 0\nP\t10 8 0\n");
                    var views = WalkCommand.Apply(doc, WalkCommand.Read(wf));
                    int again2 = WalkCommand.Apply(doc, WalkCommand.Read(wf)).Count;
                    string walk = $"walk: {views.Count} views, sent again {again2} (replaced)";
                    bool ok = made[0] == 2 && made[1] == 2 && again.Missing.Count == 0 && views.Count >= 10 && again2 == views.Count;
                    return (ok ? "tools OK " : "tools FAIL ") + levels + "; " + walk;
                }
                catch (Exception ex) { return "tools FAIL " + ex.Message; }
                finally { try { g.RollBack(); } catch { } }
            }
        }

        private static void OnIdling(object sender, IdlingEventArgs e)
        {
            if (_done || !(sender is UIApplication uiapp)) return;
            UIDocument uidoc = uiapp.ActiveUIDocument;
            if (uidoc == null) return; // the model is still opening
            _done = true;
            string result;
            try
            {
                Directory.CreateDirectory(_dir);
                var view = SendCommand.View3DToSend(uidoc);
                if (view == null) result = "FAIL the model has no 3D view";
                else
                {
                    int n = SendCommand.Export(uidoc.Document, view, Path.Combine(_dir, "revit.bimc"), uiapp.Application.VersionNumber);
                    result = "OK " + n + " elements from view '" + view.Name + "'";
                    // Levels and Walk path (ManageBIM -> Revit), on synthetic input and rolled back (the model is left as it was)
                    result += " | " + LevelsAndWalk(uidoc.Document);
                }
            }
            catch (Exception ex)
            {
                result = "FAIL " + ex.Message;
                ManageBimLink.Log("Revit", "AutoTest failed: " + ex);
            }
            try { File.WriteAllText(Path.Combine(_dir, "revit.result"), result); } catch { }
            // close Revit without saving (the model was only read)
            try { uiapp.PostCommand(RevitCommandId.LookupPostableCommandId(PostableCommand.ExitRevit)); } catch { }
        }
    }
}
