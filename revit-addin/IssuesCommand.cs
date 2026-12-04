using System;
using System.Collections.Generic;
using System.Linq;
using Autodesk.Revit.Attributes;
using Autodesk.Revit.DB;
using Autodesk.Revit.UI;

namespace ManageBIM.Revit
{
    /// <summary>
    /// "ManageBIM Issues": you pick an issue from ManageBIM -> a 3D view with the same camera and the same section box,
    /// with the issue's elements selected. The ManageBIM coordinates are the shared ones, in metres.
    /// </summary>
    [Transaction(TransactionMode.Manual)]
    [Regeneration(RegenerationOption.Manual)]
    public class IssuesCommand : IExternalCommand
    {
        private const double FeetToMetres = 0.3048;

        public Result Execute(ExternalCommandData commandData, ref string message, ElementSet elements)
        {
            string msg = message;
            Result r = Safe.Command(GetType().Name.Replace("Command", ""), () => Run(commandData, ref msg, elements), out string error);
            message = error ?? msg;
            return r;
        }

        private Result Run(ExternalCommandData commandData, ref string message, ElementSet elements)
        {
            UIDocument uidoc = commandData.Application.ActiveUIDocument;
            if (uidoc == null) { message = "Open a project first."; return Result.Failed; }
            Document doc = uidoc.Document;
            var issues = ManageBimIssues.Read(out string err);
            if (issues.Count == 0) { TaskDialog.Show("ManageBIM", err); return Result.Cancelled; }
            var pick = ManageBimIssues.Pick(issues, "ManageBIM issues", "Open in a 3D view", false);
            if (pick == null || pick.Count == 0) return Result.Cancelled;
            MbIssue it = issues[pick[0]];

            // shared (metres) -> Revit internal coordinates (feet); the export does the opposite: toShared = total.Inverse
            Transform total = doc.ActiveProjectLocation?.GetTotalTransform() ?? Transform.Identity;
            XYZ P(double[] v) => total.OfPoint(new XYZ(v[0] / FeetToMetres, v[1] / FeetToMetres, v[2] / FeetToMetres));
            XYZ D(double[] v) => total.OfVector(new XYZ(v[0], v[1], v[2])).Normalize();

            View3D view;
            using (var tr = new Transaction(doc, "ManageBIM issue view"))
            {
                tr.Start();
                string name = ViewName(doc, "ManageBIM - " + it.Name);
                var vft = new FilteredElementCollector(doc).OfClass(typeof(ViewFamilyType)).Cast<ViewFamilyType>().First(x => x.ViewFamily == ViewFamily.ThreeDimensional);
                bool persp = it.OrthoHeight <= 0;
                view = persp ? View3D.CreatePerspective(doc, vft.Id) : View3D.CreateIsometric(doc, vft.Id);
                view.Name = name;
                XYZ fwd = D(it.Fwd);
                XYZ up = D(it.Up);
                // up perpendicular to the direction (a Revit requirement)
                up = (up - fwd.Multiply(up.DotProduct(fwd))).Normalize();
                view.SetOrientation(new ViewOrientation3D(P(it.Eye), up, fwd));
                if (it.BoxMin != null && it.BoxMax != null)
                {
                    // the box is aligned to the shared axes: the box transform = shared -> internal
                    var bb = new BoundingBoxXYZ
                    {
                        Transform = total,
                        Min = new XYZ(Math.Min(it.BoxMin[0], it.BoxMax[0]) / FeetToMetres, Math.Min(it.BoxMin[1], it.BoxMax[1]) / FeetToMetres, Math.Min(it.BoxMin[2], it.BoxMax[2]) / FeetToMetres),
                        Max = new XYZ(Math.Max(it.BoxMin[0], it.BoxMax[0]) / FeetToMetres, Math.Max(it.BoxMin[1], it.BoxMax[1]) / FeetToMetres, Math.Max(it.BoxMin[2], it.BoxMax[2]) / FeetToMetres),
                    };
                    try { view.SetSectionBox(bb); view.IsSectionBoxActive = true; } catch { }
                }
                tr.Commit();
            }
            uidoc.ActiveView = view;
            string markInfo = it.Lines.Count + it.Texts.Count > 0 ? AddMarkups(doc, view, it, P, D) : "";

            // the issue's elements: UniqueId (Revit export) or the IFC GUID parameter
            var ids = new List<ElementId>();
            var want = new HashSet<string>(it.Selected.Select(g => g.Contains(":") ? g.Substring(g.LastIndexOf(':') + 1) : g));
            foreach (string g in want.ToList())
            {
                Element e = null;
                try { e = doc.GetElement(g); } catch { }
                if (e != null) { ids.Add(e.Id); want.Remove(g); }
            }
            if (want.Count > 0)
            {
                foreach (Element e in new FilteredElementCollector(doc).WhereElementIsNotElementType())
                {
                    Parameter p = e.get_Parameter(BuiltInParameter.IFC_GUID);
                    string v = p?.AsString();
                    if (!string.IsNullOrEmpty(v) && want.Remove(v)) ids.Add(e.Id);
                    if (want.Count == 0) break;
                }
            }
            if (ids.Count > 0) uidoc.Selection.SetElementIds(ids);

            var td = new TaskDialog("ManageBIM issue")
            {
                MainInstruction = it.Name,
                MainContent = $"Status: {it.Status}   Priority: {it.Priority}" + (string.IsNullOrEmpty(it.Assigned) ? "" : $"   Assigned to: {it.Assigned}") +
                              (string.IsNullOrEmpty(it.Text) ? "" : "\n\n" + it.Text) +
                              (it.Selected.Count > 0 ? $"\n\n{ids.Count} of {it.Selected.Count} elements found and selected." : "") + markInfo,
            };
            // the way back: the status the user chooses goes to ManageBIM (Return\issue-updates.txt)
            td.MainContent += "\n\nWhat is the status of this issue now?";
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink1, "Leave it as it is");
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink2, "In progress", "Send the status back to ManageBIM");
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink3, "Resolved", "Send the status back to ManageBIM (when the model is sent again with the element fixed, ManageBIM resolves the issue by itself)");
            td.AddCommandLink(TaskDialogCommandLinkId.CommandLink4, "Closed", "Send the status back to ManageBIM");
            td.CommonButtons = TaskDialogCommonButtons.Close;
            TaskDialogResult res = td.Show();
            string status = res == TaskDialogResult.CommandLink2 ? "In Progress" : res == TaskDialogResult.CommandLink3 ? "Resolved" : res == TaskDialogResult.CommandLink4 ? "Closed" : null;
            // a comment typed here goes back too, with or without a change of status; closing the dialog with X sends nothing
            bool answered = res == TaskDialogResult.CommandLink1 || res == TaskDialogResult.CommandLink2 || res == TaskDialogResult.CommandLink3 || res == TaskDialogResult.CommandLink4;
            string comment = answered && !string.IsNullOrEmpty(it.Guid) ? ManageBimIssues.AskComment("ManageBIM comment - " + it.Name) : "";
            if (!string.IsNullOrEmpty(it.Guid) && (status != null || !string.IsNullOrEmpty(comment)))
                IssueReturn.Write("Revit", new[] { new[] { it.Guid, status ?? "", Environment.UserName, DateTime.Now.ToString("yyyy-MM-ddTHH:mm:ss", System.Globalization.CultureInfo.InvariantCulture), comment } });
            return Result.Succeeded;
        }

        /// <summary>
        /// The issue's markups in the 3D view: the lines as coloured Model Lines (line style "ManageBIM Markup RRGGBB")
        /// on a plane perpendicular to the camera direction, just inside the section box, grouped in a group
        /// "ManageBIM markup - ..." (easy to delete); the texts as Text Notes in the locked view.
        /// </summary>
        private static string AddMarkups(Document doc, View3D view, MbIssue it, Func<double[], XYZ> P, Func<double[], XYZ> D)
        {
            // the plane distance (metres): at the entry into the section box (+10 cm), otherwise 2 m in front of the camera
            double d = 2.0;
            if (it.BoxMin != null && it.BoxMax != null)
            {
                double along = 0, half = 0;
                double fl = Math.Sqrt(it.Fwd[0] * it.Fwd[0] + it.Fwd[1] * it.Fwd[1] + it.Fwd[2] * it.Fwd[2]);
                for (int i = 0; i < 3; i++)
                {
                    double f = it.Fwd[i] / (fl > 0 ? fl : 1);
                    double c = (it.BoxMin[i] + it.BoxMax[i]) * 0.5;
                    along += (c - it.Eye[i]) * f;
                    half += Math.Abs(f) * Math.Abs(it.BoxMax[i] - it.BoxMin[i]) * 0.5;
                }
                d = Math.Max(0.5, along - half + 0.1);
            }
            int lines = 0, texts = 0, textFailed = 0;
            var curveIds = new List<ElementId>();
            using (var tr = new Transaction(doc, "ManageBIM markups"))
            {
                tr.Start();
                XYZ origin = P(ManageBimIssues.OnPlane(it, 0, 0, d));
                SketchPlane sp = SketchPlane.Create(doc, Plane.CreateByNormalAndOrigin(D(it.Fwd), origin));
                double tol = doc.Application.ShortCurveTolerance;
                foreach (var l in it.Lines)
                {
                    GraphicsStyle gs = MarkupStyle(doc, l.R, l.G, l.B);
                    XYZ prev = null;
                    foreach (var p in l.Pts)
                    {
                        XYZ q = P(ManageBimIssues.OnPlane(it, p[0], p[1], d));
                        if (prev != null && prev.DistanceTo(q) > tol * 1.5)
                        {
                            try
                            {
                                ModelCurve mc = doc.Create.NewModelCurve(Line.CreateBound(prev, q), sp);
                                if (gs != null) mc.LineStyle = gs;
                                curveIds.Add(mc.Id);
                                lines++;
                            }
                            catch { }
                            prev = q;
                        }
                        else if (prev == null) prev = q;
                    }
                }
                if (curveIds.Count > 0)
                {
                    try
                    {
                        Group g = doc.Create.NewGroup(curveIds);
                        string gname = "ManageBIM markup - " + it.Name;
                        foreach (char c in "{}[]|;<>?`~:\\") gname = gname.Replace(c, '-');
                        var used = new HashSet<string>(new FilteredElementCollector(doc).OfClass(typeof(GroupType)).Select(x => x.Name));
                        string n = gname;
                        for (int i = 2; used.Contains(n); i++) n = $"{gname} ({i})";
                        g.GroupType.Name = n;
                    }
                    catch { }
                }
                if (it.Texts.Count > 0)
                {
                    // the texts require a locked 3D view
                    try { if (!view.IsLocked) view.SaveOrientationAndLock(); } catch { }
                    // the text height: ~3.5% of the view height at the markup plane (size on paper = model / scale)
                    double viewH = it.OrthoHeight > 0 ? it.OrthoHeight : 2 * d * Math.Tan(it.FovDeg * Math.PI / 360.0);
                    double paperFt = Math.Max(0.0066, Math.Min(0.1, viewH * 0.035 / FeetToMetres / Math.Max(1, view.Scale)));
                    foreach (var t in it.Texts)
                    {
                        try
                        {
                            ElementId tt = MarkupTextType(doc, t.R, t.G, t.B, paperFt);
                            TextNote.Create(doc, view.Id, P(ManageBimIssues.OnPlane(it, t.X, t.Y, d)), t.Text, tt);
                            texts++;
                        }
                        catch { textFailed++; }
                    }
                }
                tr.Commit();
            }
            string s = $"\n\nMarkups: {lines} lines" + (it.Texts.Count > 0 ? $", {texts} texts" : "") + " (Model Lines in the group \"ManageBIM markup\" - delete the group to remove them).";
            if (textFailed > 0) s += $"\n{textFailed} texts could not be placed in this 3D view (Revit allows text only in locked 3D views):\n" + string.Join("\n", it.Texts.Select(x => "• " + x.Text));
            return s;
        }

        /// <summary>
        /// Text type "ManageBIM Markup RRGGBB h.hmm": a copy of the default type, with the markup colour, bold,
        /// no border, the given height (feet, on paper). Reused if it already exists.
        /// </summary>
        private static ElementId MarkupTextType(Document doc, int r, int g, int b, double paperFt)
        {
            ElementId def = doc.GetDefaultElementTypeId(ElementTypeGroup.TextNoteType);
            try
            {
                string name = $"ManageBIM Markup {r:X2}{g:X2}{b:X2} {paperFt * 304.8:0.0}mm";
                var found = new FilteredElementCollector(doc).OfClass(typeof(TextNoteType)).Cast<TextNoteType>().FirstOrDefault(x => x.Name == name);
                if (found != null) return found.Id;
                var baseType = doc.GetElement(def) as TextNoteType;
                if (baseType == null) return def;
                var nt = baseType.Duplicate(name) as TextNoteType;
                if (nt == null) return def;
                nt.get_Parameter(BuiltInParameter.TEXT_SIZE)?.Set(paperFt);
                nt.get_Parameter(BuiltInParameter.LINE_COLOR)?.Set(r + (g << 8) + (b << 16));
                nt.get_Parameter(BuiltInParameter.TEXT_STYLE_BOLD)?.Set(1);
                nt.get_Parameter(BuiltInParameter.TEXT_BACKGROUND)?.Set(1); // transparent
                nt.get_Parameter(BuiltInParameter.TEXT_BOX_VISIBILITY)?.Set(0);
                return nt.Id;
            }
            catch { return def; }
        }

        /// <summary>Line style "ManageBIM Markup RRGGBB" (a subcategory of Lines), created when needed.</summary>
        private static GraphicsStyle MarkupStyle(Document doc, int r, int g, int b)
        {
            try
            {
                Category lines = doc.Settings.Categories.get_Item(BuiltInCategory.OST_Lines);
                string nm = $"ManageBIM Markup {r:X2}{g:X2}{b:X2}";
                Category sub = lines.SubCategories.Contains(nm) ? lines.SubCategories.get_Item(nm) : doc.Settings.Categories.NewSubcategory(lines, nm);
                sub.LineColor = new Color((byte)r, (byte)g, (byte)b);
                sub.SetLineWeight(6, GraphicsStyleType.Projection);
                return sub.GetGraphicsStyle(GraphicsStyleType.Projection);
            }
            catch { return null; }
        }

        /// <summary>A valid and unique view name (Revit refuses some characters and duplicate names).</summary>
        private static string ViewName(Document doc, string name)
        {
            foreach (char c in "{}[]|;<>?`~:\\") name = name.Replace(c, '-');
            var used = new HashSet<string>(new FilteredElementCollector(doc).OfClass(typeof(View)).Cast<View>().Select(v => v.Name));
            string n = name;
            for (int i = 2; used.Contains(n); i++) n = $"{name} ({i})";
            return n;
        }
    }
}
