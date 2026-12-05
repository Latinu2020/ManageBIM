using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using Autodesk.Revit.DB;

namespace ManageBIM.Revit
{
    /// <summary>
    /// Levels and grids written into the model info as `~levels` / `~grids`, so ManageBIM shows the real names and
    /// elevations of a Revit model instead of guessing them from the elements. Same JSON as the IFC reader writes
    /// (src/ifc.rs) and ManageBIM reads (src/app/grids.rs): [[name, z], ...] and [[name, [x,y,z], [x,y,z]], ...],
    /// shared coordinates, metres.
    /// </summary>
    public static class ModelLevels
    {
        private const double FeetToMetres = 0.3048;

        /// <summary>Adds `~levels` and `~grids` to `info` when the project has any (empty lists are not written).</summary>
        public static void Add(List<KeyValuePair<string, string>> info, Document doc)
        {
            if (info == null || doc == null) return;
            Transform toShared;
            try { toShared = (doc.ActiveProjectLocation?.GetTotalTransform() ?? Transform.Identity).Inverse; }
            catch { toShared = Transform.Identity; }

            // levels: elevation in project coordinates -> shared coordinates, metres
            var levels = new List<Level>();
            try
            {
                levels.AddRange(new FilteredElementCollector(doc).OfClass(typeof(Level)).Cast<Level>()
                    .Where(l => l != null && !string.IsNullOrWhiteSpace(l.Name))
                    .OrderBy(l => l.Elevation));
            }
            catch { }
            if (levels.Count > 0)
            {
                var sb = new StringBuilder("[");
                for (int i = 0; i < levels.Count; i++)
                {
                    Level l = levels[i];
                    double z;
                    try { z = (toShared.OfPoint(new XYZ(0, 0, l.Elevation)) * FeetToMetres).Z; }
                    catch { continue; }
                    if (sb.Length > 1) sb.Append(',');
                    sb.Append('[');
                    Str(sb, l.Name);
                    sb.Append(',').Append(Num(z));
                    sb.Append(']');
                }
                info.Add(new KeyValuePair<string, string>("~levels", sb.Append(']').ToString()));
            }

            // grids: the two ends of the grid line (an arc is written as its chord - enough for the plan view)
            var grids = new List<Grid>();
            try { grids.AddRange(new FilteredElementCollector(doc).OfClass(typeof(Grid)).Cast<Grid>()); }
            catch { }
            var lines = new List<string>();
            foreach (Grid g in grids)
            {
                if (g == null || string.IsNullOrWhiteSpace(g.Name)) continue;
                try
                {
                    Curve c = g.Curve;
                    if (c == null) continue;
                    IList<XYZ> pts = c.Tessellate();
                    if (pts.Count < 2) continue;
                    XYZ a = toShared.OfPoint(pts[0]) * FeetToMetres;
                    XYZ b = toShared.OfPoint(pts[pts.Count - 1]) * FeetToMetres;
                    if (a.DistanceTo(b) < 1e-6) continue;
                    var sb = new StringBuilder("[");
                    Str(sb, g.Name);
                    sb.Append(",[").Append(Num(a.X)).Append(',').Append(Num(a.Y)).Append(',').Append(Num(a.Z)).Append(']');
                    sb.Append(",[").Append(Num(b.X)).Append(',').Append(Num(b.Y)).Append(',').Append(Num(b.Z)).Append("]]");
                    lines.Add(sb.ToString());
                }
                catch { }
            }
            if (lines.Count > 0)
                info.Add(new KeyValuePair<string, string>("~grids", "[" + string.Join(",", lines) + "]"));
        }

        /// <summary>A JSON number without a locale-dependent comma; not-a-number and infinities become 0.</summary>
        private static string Num(double v)
        {
            if (double.IsNaN(v) || double.IsInfinity(v)) v = 0;
            return v.ToString("0.0000", CultureInfo.InvariantCulture);
        }

        /// <summary>A JSON string (quotes and backslashes escaped, control characters as \u00XX).</summary>
        private static void Str(StringBuilder sb, string s)
        {
            sb.Append('"');
            foreach (char ch in s ?? "")
            {
                switch (ch)
                {
                    case '"': sb.Append("\\\""); break;
                    case '\\': sb.Append("\\\\"); break;
                    case '\n': sb.Append("\\n"); break;
                    case '\r': sb.Append("\\r"); break;
                    case '\t': sb.Append("\\t"); break;
                    default:
                        if (ch < ' ') sb.Append("\\u").Append(((int)ch).ToString("x4", CultureInfo.InvariantCulture));
                        else sb.Append(ch);
                        break;
                }
            }
            sb.Append('"');
        }
    }
}
