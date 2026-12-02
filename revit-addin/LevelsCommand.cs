using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace ManageBIM.Revit
{
    /// <summary>
    /// "ManageBIM Levels": the levels sent from ManageBIM (View › Grids &amp; Levels › Send Levels, the file
    /// %LOCALAPPDATA%\ManageBIM\Outbox\levels.txt, elevations in metres in the shared coordinates) become Revit levels:
    /// a level that is already in the project (same elevation, to 10 mm) is left alone, the others are created -
    /// named as in ManageBIM - and, if you want, each one gets a floor plan view. It MODIFIES the model (after a
    /// confirmation), in one transaction: Undo removes everything.
    /// </summary>
    [Transaction(TransactionMode.Manual)]
    [Regeneration(RegenerationOption.Manual)]
    public class LevelsCommand : IExternalCommand
    {
        private const double FeetToMetres = 0.3048;

        public Result Execute(ExternalCommandData commandData, ref string message, ElementSet elements)
        {
            string msg = message;
            Result r = Safe.Command(GetType().Name.Replace("Command", ""), () => Run(commandData, ref msg), out string error);
            message = error ?? msg;
            return r;
        }

        /// <summary>The file: MBLEVELS1, then "L, tab, name, tab, elevation (m)" lines; sorted by elevation.</summary>
        internal static List<KeyValuePair<string, double>> Read(string file)
        {
            if (!File.Exists(file)) throw new FileNotFoundException("levels.txt not found", file);
            string[] lines = File.ReadAllLines(file);
            if (lines.Length == 0 || !lines[0].StartsWith("MBLEVELS")) throw new InvalidDataException("Not a ManageBIM levels file.");
            var list = new List<KeyValuePair<string, double>>();
            foreach (string l in lines.Skip(1))
            {
                string[] t = l.Split('\t');
                if (t.Length >= 3 && t[0] == "L" && double.TryParse(t[2], NumberStyles.Float, CultureInfo.InvariantCulture, out double z)) list.Add(new KeyValuePair<string, double>(t[1], z));
            }
            if (list.Count == 0) throw new InvalidDataException("The file has no levels.");
            return list.OrderBy(x => x.Value).ToList();
        }

        internal static string DefaultFile() => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ManageBIM", "Outbox", "levels.txt");

        /// <summary>The Revit elevation (internal feet) of a shared elevation in metres.</summary>
        internal static double ToInternal(Document doc, double sharedMetres)
        {
            Transform total = doc.ActiveProjectLocation?.GetTotalTransform() ?? Transform.Identity;
            return total.OfPoint(new XYZ(0, 0, sharedMetres / FeetToMetres)).Z;
        }

        internal sealed class Plan
        {
            /// <summary>ManageBIM name, elevation (m): already in the project</summary>
            public List<KeyValuePair<string, double>> Existing = new List<KeyValuePair<string, double>>();
            public List<KeyValuePair<string, double>> Missing = new List<KeyValuePair<string, double>>();
        }

        /// <summary>Which levels of the file the project has already and which are missing (read only).</summary>
        internal static Plan Compare(Document doc, List<KeyValuePair<string, double>> levels)
        {
            var have = new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>().Select(l => l.Elevation).ToList();
            var plan = new Plan();
            foreach (var l in levels)
            {
                double e = ToInternal(doc, l.Value);
                (have.Any(h => Math.Abs(h - e) < 0.01 / FeetToMetres) ? plan.Existing : plan.Missing).Add(l);
            }
            return plan;
        }

        /// <summary>Creates the missing levels (and their floor plans). Returns (levels, plans). Own transaction.</summary>
        internal static int[] Apply(Document doc, Plan plan, bool plans)
        {
            int made = 0, views = 0;
            using (var tr = new Transaction(doc, "ManageBIM levels"))
            {
                tr.Start();
                var names = new HashSet<string>(new FilteredElementCollector(doc).OfClass(typeof(Level)).Select(l => l.Name));
                ViewFamilyType plan2d = plans ? new FilteredElementCollector(doc).OfClass(typeof(ViewFamilyType)).Cast<ViewFamilyType>().FirstOrDefault(v => v.ViewFamily == ViewFamily.FloorPlan) : null;
                foreach (var l in plan.Missing)
                {
                    Level lv = Level.Create(doc, ToInternal(doc, l.Value));
                    string name = l.Key;
                    for (int n = 2; names.Contains(name); n++) name = l.Key + " (" + n + ")";
                    lv.Name = name;
                    names.Add(name);
                    made++;
                    if (plan2d != null)
                    {
                        try { ViewPlan.Create(doc, plan2d.Id, lv.Id); views++; } catch { }
                    }
                }
                tr.Commit();
            }
            return new[] { made, views };
        }

        private Result Run(ExternalCommandData commandData, ref string message)
        {
            UIDocument uidoc = commandData.Application.ActiveUIDocument;
            if (uidoc == null) { message = "Open a project first."; return Result.Failed; }
            Document doc = uidoc.Document;
            List<KeyValuePair<string, double>> levels;
            try { levels = Read(DefaultFile()); }
            catch (Exception ex)
            {
                TaskDialog.Show("ManageBIM", "No levels from ManageBIM yet.\nIn ManageBIM: View › Grids & Levels › Send Levels.\n\n" + ex.Message);
                return Result.Cancelled;
            }
            Plan plan = Compare(doc, levels);
            string F(IEnumerable<KeyValuePair<string, double>> l) => string.Join("\n", l.Select(x => $"   {x.Key}   {x.Value:0.###} m"));
            if (plan.Missing.Count == 0)
            {
                TaskDialog.Show("ManageBIM levels", $"The project already has all {levels.Count} levels from ManageBIM (same elevations).");
                return Result.Succeeded;
            }
            var td = new TaskDialog("ManageBIM levels")
            {
                MainInstruction = $"{plan.Missing.Count} of {levels.Count} levels from ManageBIM are not in the project",
                MainContent = "This changes the model (one step: Undo removes it).\n\nWill be created:\n" + F(plan.Missing) + (plan.Existing.Count > 0 ? "\n\nAlready in the project (left as they are):\n" + F(plan.Existing) : ""),
            };
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink1, "Create the levels and a floor plan for each", "Levels at the elevations from ManageBIM (shared coordinates)");
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink2, "Create the levels only");
            td.CommonButtons = TaskDialogCommonButtons.Cancel;
            TaskDialogResult res = td.Show();
            if (res != TaskDialogResult.CommandLink1 && res != TaskDialogResult.CommandLink2) return Result.Cancelled;
            int[] n = Apply(doc, plan, res == TaskDialogResult.CommandLink1);
            ManageBimLink.Log("Revit", $"levels from ManageBIM: {n[0]} created, {n[1]} floor plans, {plan.Existing.Count} already there");
            TaskDialog.Show("ManageBIM levels", $"{n[0]} levels created" + (n[1] > 0 ? $", {n[1]} floor plans" : "") + $"; {plan.Existing.Count} were already in the project.");
            return Result.Succeeded;
        }
    }
}
