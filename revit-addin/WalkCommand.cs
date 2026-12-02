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
    /// "ManageBIM Walk path": the walk path drawn in ManageBIM (Walk Path › To Navisworks, the file
    /// %LOCALAPPDATA%\ManageBIM\Outbox\walkpath.txt, metres, shared coordinates) becomes a series of perspective 3D
    /// views along the path - key frames at equal distances, at eye height, looking forward - named
    /// "ManageBIM walk - NAME 001, 002, ...". (The Revit API cannot create a Walkthrough, so the views are the
    /// frames: flip through them in the Project Browser.) Adds views to the project, in one transaction; a walk with
    /// the same name sent before is replaced.
    /// </summary>
    [Transaction(TransactionMode.Manual)]
    [Regeneration(RegenerationOption.Manual)]
    public class WalkCommand : IExternalCommand
    {
        private const double FeetToMetres = 0.3048;
        private const int MaxFrames = 60;

        public Result Execute(ExternalCommandData commandData, ref string message, ElementSet elements)
        {
            string msg = message;
            Result r = Safe.Command(GetType().Name.Replace("Command", ""), () => Run(commandData, ref msg), out string error);
            message = error ?? msg;
            return r;
        }

        internal sealed class WalkPath
        {
            public string Name = "Walk path";
            public double Speed = 1.4, Eye = 1.7, Fov = 60;
            public List<double[]> Points = new List<double[]>();
        }

        internal static string DefaultFile() => Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ManageBIM", "Outbox", "walkpath.txt");

        internal static WalkPath Read(string file)
        {
            if (!File.Exists(file)) throw new FileNotFoundException(file);
            var w = new WalkPath();
            string[] lines = File.ReadAllLines(file);
            if (lines.Length == 0 || !lines[0].StartsWith("MBWALK")) throw new InvalidDataException("Not a ManageBIM walk path file.");
            double D(string v) => double.Parse(v, CultureInfo.InvariantCulture);
            foreach (string l in lines.Skip(1))
            {
                string[] t = l.Split('\t');
                if (t.Length < 2) continue;
                switch (t[0])
                {
                    case "NAME": w.Name = t[1]; break;
                    case "SPEED": w.Speed = Math.Max(0.1, D(t[1])); break;
                    case "EYE": w.Eye = D(t[1]); break;
                    case "FOV": w.Fov = D(t[1]); break;
                    case "P":
                        double[] c = t[1].Split(' ').Select(D).ToArray();
                        if (c.Length == 3) w.Points.Add(c);
                        break;
                }
            }
            if (w.Points.Count < 2) throw new InvalidDataException("The walk path has less than two points.");
            return w;
        }

        private static double Dist(double[] a, double[] b) => Math.Sqrt((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]));

        internal static double Length(List<double[]> p)
        {
            double l = 0;
            for (int i = 1; i < p.Count; i++) l += Dist(p[i - 1], p[i]);
            return l;
        }

        /// <summary>Points at equal distances along the path (corners are not kept: equal frames = constant speed), at most MaxFrames.</summary>
        internal static List<double[]> Resample(List<double[]> pts, double step)
        {
            step = Math.Max(step, Length(pts) / (MaxFrames - 1));
            var outp = new List<double[]> { pts[0] };
            double carry = 0;
            for (int i = 1; i < pts.Count; i++)
            {
                double[] a = pts[i - 1], b = pts[i];
                double seg = Dist(a, b);
                double at = step - carry;
                while (at < seg - 1e-9)
                {
                    double f = at / seg;
                    outp.Add(new[] { a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f });
                    at += step;
                }
                carry = seg - (at - step);
            }
            double[] last = pts[pts.Count - 1];
            if (Dist(outp[outp.Count - 1], last) > 1e-6) outp.Add(last);
            return outp;
        }

        /// <summary>Creates the views (own transaction); returns the views created.</summary>
        internal static List<View3D> Apply(Document doc, WalkPath w)
        {
            Transform total = doc.ActiveProjectLocation?.GetTotalTransform() ?? Transform.Identity;
            XYZ P(double[] v, double dz) => total.OfPoint(new XYZ(v[0] / FeetToMetres, v[1] / FeetToMetres, (v[2] + dz) / FeetToMetres));
            List<double[]> keys = Resample(w.Points, Math.Max(0.3, w.Speed * 0.5));
            string prefix = "ManageBIM walk - " + w.Name + " ";
            var made = new List<View3D>();
            using (var tr = new Transaction(doc, "ManageBIM walk path"))
            {
                tr.Start();
                // the walk sent before with this name is replaced
                var old = new FilteredElementCollector(doc).OfClass(typeof(View3D)).Cast<View3D>().Where(v => !v.IsTemplate && v.Name.StartsWith(prefix)).Select(v => v.Id).ToList();
                foreach (ElementId id in old) { try { doc.Delete(id); } catch { } }
                ViewFamilyType vft = new FilteredElementCollector(doc).OfClass(typeof(ViewFamilyType)).Cast<ViewFamilyType>().First(x => x.ViewFamily == ViewFamily.ThreeDimensional);
                for (int i = 0; i < keys.Count; i++)
                {
                    double[] p = keys[i], q = keys[Math.Min(i + 1, keys.Count - 1)], r = keys[Math.Max(i - 1, 0)];
                    // horizontal, toward the next frame (at the last one: the direction goes on)
                    double[] f = i + 1 < keys.Count ? new[] { q[0] - p[0], q[1] - p[1] } : new[] { p[0] - r[0], p[1] - r[1] };
                    if (Math.Abs(f[0]) + Math.Abs(f[1]) < 1e-9) f = new[] { 1.0, 0.0 };
                    XYZ fwd = total.OfVector(new XYZ(f[0], f[1], 0)).Normalize();
                    XYZ up = total.OfVector(XYZ.BasisZ).Normalize();
                    View3D v = View3D.CreatePerspective(doc, vft.Id);
                    v.SetOrientation(new ViewOrientation3D(P(p, w.Eye), up, fwd));
                    string name = prefix + (i + 1).ToString("000", CultureInfo.InvariantCulture);
                    try { v.Name = name; } catch { v.Name = name + " " + Guid.NewGuid().ToString("N").Substring(0, 4); }
                    made.Add(v);
                }
                tr.Commit();
            }
            return made;
        }

        private Result Run(ExternalCommandData commandData, ref string message)
        {
            UIDocument uidoc = commandData.Application.ActiveUIDocument;
            if (uidoc == null) { message = "Open a project first."; return Result.Failed; }
            WalkPath w;
            try { w = Read(DefaultFile()); }
            catch (Exception ex)
            {
                TaskDialog.Show("ManageBIM", "No walk path from ManageBIM yet.\nIn ManageBIM: Viewpoint › Walk Path › Draw, then To Navisworks (it writes the file for Revit too).\n\n" + ex.Message);
                return Result.Cancelled;
            }
            double len = Length(w.Points);
            int frames = Resample(w.Points, Math.Max(0.3, w.Speed * 0.5)).Count;
            var td = new TaskDialog("ManageBIM walk path")
            {
                MainInstruction = $"Walk path \"{w.Name}\"",
                MainContent = $"{len:0.0} m, eye height {w.Eye:0.0} m. This adds {frames} perspective 3D views along the path to the project (one step: Undo removes them; a walk with this name sent before is replaced).",
            };
            td.CommonButtons = TaskDialogCommonButtons.Ok | TaskDialogCommonButtons.Cancel;
            if (td.Show() != TaskDialogResult.Ok) return Result.Cancelled;
            List<View3D> views = Apply(uidoc.Document, w);
            if (views.Count > 0) uidoc.ActiveView = views[0];
            ManageBimLink.Log("Revit", $"walk path \"{w.Name}\": {views.Count} views");
            TaskDialog.Show("ManageBIM walk path", $"{views.Count} views \"ManageBIM walk - {w.Name} 001...\" added. The first one is open; the others are in the Project Browser, 3D Views.");
            return Result.Succeeded;
        }
    }
}
