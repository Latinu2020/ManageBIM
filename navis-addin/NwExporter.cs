using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using Autodesk.Navisworks.Api;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Export of the open Navisworks document (NWD / NWC / NWF / any loaded format) to .bimc:
    /// one ManageBIM element for each Navisworks object (e.g. a Revit element), with all its
    /// triangulated geometry, the displayed color, all properties, GUID and level.
    /// </summary>
    public static class NwExporter
    {
        public sealed class Result
        {
            public int Elements;
            public long Triangles;
            public long Bytes;
            public List<string> Warnings = new List<string>();
            /// the times per stage (for the log)
            public string Timing = "";
        }

        /// <param name="progress">(fractie 0..1, text) -> false = anulare</param>
        /// <param name="selection">null = the whole document; otherwise only these items (and what is under them):
        /// each selected item below an object is exported as its own element, a selected layer / group exports
        /// its objects. An item whose ancestor is also selected is not exported twice.</param>
        public static Result Export(Document doc, string path, Func<double, string, bool> progress, IList<ModelItem> selection = null)
        {
            Func<IEnumerable<Level>> tops = () => selection == null ? ModelTops(doc) : SelectionTops(selection);
            double toM = UnitConversion.ScaleFactor(doc.Units, Units.Meters);
            var res = new Result();
            var sw = System.Diagnostics.Stopwatch.StartNew();
            long tMeta = 0, tGeo = 0, tWrite = 0;
            progress?.Invoke(0.0, "Reading the model structure");

            // Measured on a 1.3 GB NWD (2 062 326 nodes): Navisworks gets slower with every LIVE ModelItem. Walking the
            // whole tree while keeping nothing takes 0.8 s; the old export kept every object and geometry node until the
            // end (hundreds of thousands) and dropped from 9 000 to 600 nodes/s - the import looked frozen for an hour.
            // So the export streams: each object is exported as soon as its subtree has been walked, and every
            // ModelItem is disposed once it is no longer needed. At any moment only one object is alive.

            // pass 0: count the nodes (keeps nothing, ~1 s for 2 M nodes) -> a real progress bar for the export
            long totalPrims = 0;
            long totalNodes = Walk(tops, (lv, it, depth) =>
            {
                // the primitive count of every geometry node: the progress follows the triangles, not the nodes
                // (the geometry is not spread evenly over the tree)
                if (!it.HasGeometry) return;
                using (var g = it.Geometry) totalPrims += g?.PrimitiveCount ?? 0;
            });
            long tCount = sw.ElapsedMilliseconds;

            // the element = the first node from the top that is NOT a file, layer or group (collection) - for Revit, the
            // Revit element. Objects that are actually large groups (3ds / FBX / DWG without blocks, assemblies): above
            // SplitAbove geometry nodes each node becomes an element (with the object properties).
            const int SplitAbove = 50;
            long nprops = 0, visited = 0, lastReport = 0;
            int split = 0, geoNodes = 0, objects = 0;
            var gs = new GeoStats();
            using (var outp = new BimcStream(path))
            {
                void Unit(ModelItem obj, List<ModelItem> geo, ModelItem parent, string chain, string layer)
                {
                    var e = new BimcElement();
                    long t0 = sw.ElapsedMilliseconds;
                    // element of a split group: the node properties + those of the parent object
                    FillMetadata(obj, parent != null ? new List<ModelItem> { parent } : geo, e, chain, layer);
                    long t1 = sw.ElapsedMilliseconds;
                    tMeta += t1 - t0;
                    foreach (ModelItem g in geo)
                    {
                        uint col = ColorOf(g);
                        try { AddGeometry(g, e, col, toM, gs); }
                        catch (Exception ex) { res.Warnings.Add($"{e.Name}: geometry skipped ({ex.Message})"); }
                        if (g.IsHidden) e.DefaultHidden = true;
                    }
                    long t2 = sw.ElapsedMilliseconds;
                    tGeo += t2 - t1;
                    if (e.TriangleCount == 0) return;
                    nprops += e.Props.Count;
                    outp.Add(e); // encoded and written; the element geometry is released here
                    tWrite += sw.ElapsedMilliseconds - t2;
                }

                void Emit(ObjCtx o)
                {
                    if (o.Geo.Count == 0) return; // object without geometry (e.g. only annotations)
                    objects++;
                    geoNodes += o.Geo.Count;
                    if (o.Geo.Count > SplitAbove)
                    {
                        split++;
                        foreach (var g in o.Geo) Unit(g.Item, new List<ModelItem> { g.Item }, o.Item, g.Chain, g.Layer);
                    }
                    else Unit(o.Item, o.Geo.Select(g => g.Item).ToList(), null, o.Chain, o.Layer);
                }

                Walk(tops, (lv, it, depth) =>
                {
                    visited++;
                    if (progress != null && sw.ElapsedMilliseconds - lastReport > 500)
                    {
                        lastReport = sw.ElapsedMilliseconds;
                        double frac = totalPrims > 0 ? Math.Min(1.0, (double)outp.Triangles / totalPrims) : (double)visited / Math.Max(1, totalNodes);
                        if (!progress(0.98 * frac, $"{outp.Triangles:N0} / {totalPrims:N0} triangles - {outp.Elements:N0} elements - {visited:N0} / {totalNodes:N0} nodes [properties {tMeta / 1000} s, geometry {tGeo / 1000} s]"))
                            throw new OperationCanceledException();
                    }
                }, (parentLv, child) =>
                {
                    // decide object / geometry for this node; returns the context of its level
                    ObjCtx ctx = parentLv.Ctx;
                    bool owns = false, kept = false;
                    if (ctx == null && !child.IsLayer && !child.IsCollection && !IsFileNode(child))
                    {
                        ctx = new ObjCtx { Item = child, Chain = parentLv.ChainStr(), Layer = parentLv.LayerName() };
                        owns = true;
                        kept = true;
                    }
                    if (child.HasGeometry)
                    {
                        if (ctx == null)
                        {
                            // geometry directly under file / layer: a standalone element, exported now
                            var solo = new ObjCtx { Item = child, Chain = parentLv.ChainStr(), Layer = parentLv.LayerName() };
                            solo.Geo.Add(new GeoNode { Item = child, Chain = solo.Chain, Layer = solo.Layer });
                            Emit(solo);
                        }
                        else
                        {
                            ctx.Geo.Add(new GeoNode { Item = child, Chain = parentLv.ChainStr(), Layer = parentLv.LayerName() });
                            kept = true;
                        }
                    }
                    return (ctx, owns, kept);
                }, done =>
                {
                    // an object's subtree is complete: export it, then release its geometry nodes
                    Emit(done.Ctx);
                    foreach (var g in done.Ctx.Geo)
                        if (!ReferenceEquals(g.Item, done.Item)) g.Item.Dispose();
                });

                res.Elements = (int)outp.Elements;
                res.Triangles = outp.Triangles;
                if (outp.Elements == 0) throw new InvalidOperationException("The model has no geometry that can be exported.");

                var info = new List<KeyValuePair<string, string>>
                {
                    new KeyValuePair<string, string>("Source", string.IsNullOrEmpty(doc.FileName) ? doc.Title : doc.FileName),
                    new KeyValuePair<string, string>("Exported from", Autodesk.Navisworks.Api.Application.Version.RuntimeProductName + " (ManageBIM add-in)"),
                    new KeyValuePair<string, string>("Source units", doc.Units.ToString()),
                    new KeyValuePair<string, string>("Exported", DateTime.Now.ToString("yyyy-MM-dd HH:mm")),
                    new KeyValuePair<string, string>("Models", string.Join(", ", doc.Models.Select(m => System.IO.Path.GetFileName(m.FileName)))),
                };
                if (selection != null) info.Add(new KeyValuePair<string, string>("Selection", $"{selection.Count:N0} selected items sent from Navisworks"));
                progress?.Invoke(0.99, "Writing");
                long tw0 = sw.ElapsedMilliseconds;
                res.Bytes = outp.Finish(info, res.Warnings.Distinct().Take(200).ToList());
                tWrite += sw.ElapsedMilliseconds - tw0;
            }
            long tTotal = sw.ElapsedMilliseconds;
            res.Timing = $"count {tCount} ms ({totalNodes} nodes, {totalPrims} primitives), walk {tTotal - tCount - tMeta - tGeo - tWrite} ms, properties {tMeta} ms ({nprops} values), geometry {tGeo} ms, encode+write {tWrite} ms; {geoNodes} geometry nodes, {objects} objects, {split} large groups split into their parts; fragments: {gs.Enumerated} enumerated, {gs.Used} used, {gs.CacheHits} paths from the instance cache, {gs.Reused} reused from another instance";
            return res;
        }

        /// an object being collected (the first non file / layer / group node from the top)
        private sealed class ObjCtx
        {
            public ModelItem Item;
            public string Chain, Layer;
            public readonly List<GeoNode> Geo = new List<GeoNode>();
        }

        private sealed class GeoNode
        {
            public ModelItem Item;
            public string Chain, Layer;
        }

        /// the whole document: the children of every model root
        private static IEnumerable<Level> ModelTops(Document doc)
        {
            foreach (Model mdl in doc.Models)
            {
                ModelItem rootIt = mdl.RootItem;
                yield return new Level { En = rootIt.Children.GetEnumerator(), Item = rootIt, Kept = true };
            }
        }

        /// The selected items: for each one a level whose only child is that item, below a chain of its ancestors
        /// (only their names are used: the Selection Tree path and the layer). The items of the selection are the
        /// caller's: not disposed. A selected item with a selected ancestor is skipped (it is under it already).
        private static IEnumerable<Level> SelectionTops(IList<ModelItem> selection)
        {
            var set = new HashSet<ModelItem>(selection);
            var lifted = new HashSet<string>();
            foreach (ModelItem x in selection)
            {
                var chain = new List<ModelItem>();
                bool nested = false;
                foreach (ModelItem a in x.Ancestors)
                {
                    chain.Add(a);
                    if (set.Contains(a)) { nested = true; break; }
                }
                // A node inside an element (a solid, a part of a family instance...) is not the element: the properties of
                // the element are on the object above it. As in the full export, the object is the first node from the
                // top that is not a file, a layer or a group - the whole object is sent (unless it is a huge assembly).
                if (!nested)
                {
                    int objAt = -1;
                    for (int i = chain.Count - 1; i >= 0; i--)
                    {
                        ModelItem a = chain[i];
                        if (!a.IsLayer && !a.IsCollection && !IsFileNode(a)) { objAt = i; break; }
                    }
                    if (objAt >= 0 && FewGeometryNodes(chain[objAt]))
                    {
                        ModelItem obj = chain[objAt];
                        string key = obj.InstanceGuid != Guid.Empty ? obj.InstanceGuid.ToString() : "h" + obj.GetHashCode();
                        if (lifted.Add(key))
                        {
                            Level up2 = null;
                            for (int i = chain.Count - 1; i > objAt; i--) up2 = new Level { Item = chain[i], Up = up2, Kept = true, NoDispose = true };
                            yield return new Level { En = new List<ModelItem> { obj }.GetEnumerator(), Item = up2 != null ? up2.Item : obj, Up = up2, Kept = true, NoDispose = true };
                        }
                        foreach (ModelItem a in chain) a.Dispose();
                        continue;
                    }
                }
                if (!nested)
                {
                    // chain = parent ... root: from the top down, each level above the next
                    Level up = null;
                    for (int i = chain.Count - 1; i >= 0; i--) up = new Level { Item = chain[i], Up = up, Kept = true, NoDispose = true };
                    yield return new Level { En = new List<ModelItem> { x }.GetEnumerator(), Item = up != null ? up.Item : x, Up = up, Kept = true, NoDispose = true };
                }
                foreach (ModelItem a in chain) a.Dispose();
            }
        }

        /// an object with at most SplitAbove (50) geometry nodes is sent whole; a bigger one (an assembly, a 3ds / DWG
        /// without blocks) is split by the export into its parts, so a selected part stays a part
        private static bool FewGeometryNodes(ModelItem obj)
        {
            int n = 0;
            foreach (ModelItem d in obj.DescendantsAndSelf)
            {
                using (d) if (d.HasGeometry && ++n > 50) return false;
            }
            return true;
        }

        /// one level of the depth-first walk
        private sealed class Level
        {
            public IEnumerator<ModelItem> En;
            public ModelItem Item;
            public Level Up;
            public ObjCtx Ctx;
            /// this level created Ctx (it is the object): the object is exported when the level is done
            public bool Owns;
            /// the ModelItem is still needed (object or geometry node): disposed by its owner, not by the walk
            public bool Kept;
            /// the finished child, disposed after the enumerator has moved past it (the enumerator reaches the next
            /// child through the previous one, GetNextSibling)
            public ModelItem Done;
            /// the items of this level belong to the caller (the Navisworks selection): never disposed here
            public bool NoDispose;
            private string name, chain, layer;
            private bool named, chained, layered;

            public string Name()
            {
                if (!named) { name = Item.DisplayName; named = true; }
                return name;
            }

            /// the Selection Tree path down to and including this node (empty names skipped)
            public string ChainStr()
            {
                if (!chained)
                {
                    string up = Up?.ChainStr() ?? "";
                    string n = Name();
                    chain = string.IsNullOrEmpty(n) ? up : (up.Length == 0 ? n : up + " > " + n);
                    chained = true;
                }
                return chain;
            }

            /// the nearest layer at or above this node (null = none)
            public string LayerName()
            {
                if (!layered) { layer = Item.IsLayer ? Name() : Up?.LayerName(); layered = true; }
                return layer;
            }
        }

        /// Depth-first walk with one children enumerator per level. Without `visit` it only counts the nodes.
        private static long Walk(Func<IEnumerable<Level>> tops, Action<Level, ModelItem, int> onNode,
            Func<Level, ModelItem, (ObjCtx ctx, bool owns, bool kept)> visit = null, Action<Level> onObjectDone = null)
        {
            long n = 0;
            var stk = new List<Level>();
            foreach (Level rootLv in tops())
            {
                stk.Clear();
                n++;
                stk.Add(rootLv);
                while (stk.Count > 0)
                {
                    var top = stk[stk.Count - 1];
                    bool more = top.En.MoveNext();
                    if (top.Done != null) { if (!top.NoDispose) top.Done.Dispose(); top.Done = null; }
                    if (!more)
                    {
                        top.En.Dispose();
                        stk.RemoveAt(stk.Count - 1);
                        if (top.Owns) onObjectDone?.Invoke(top);
                        // not kept (or the object itself, now exported): released after the parent moved past it
                        if (!top.Kept || top.Owns)
                        {
                            if (stk.Count > 0) stk[stk.Count - 1].Done = top.Item;
                            else top.Item.Dispose();
                        }
                        continue;
                    }
                    ModelItem it = top.En.Current;
                    n++;
                    onNode?.Invoke(top, it, stk.Count);
                    var lv = new Level { En = it.Children.GetEnumerator(), Item = it, Up = top };
                    if (visit != null)
                    {
                        var r = visit(top, it);
                        lv.Ctx = r.ctx;
                        lv.Owns = r.owns;
                        lv.Kept = r.kept;
                    }
                    stk.Add(lv);
                }
            }
            return n;
        }

        /// file-type node (and the attached files / xref from NWF, composite NWD)
        private static bool IsFileNode(ModelItem it)
        {
            string c = it.ClassName ?? "";
            return c == "LcOaPartition" || c.IndexOf("Partition", StringComparison.OrdinalIgnoreCase) >= 0;
        }

        // ------------------------------------------------------------------ metadata
        /// <summary>
        /// All properties: the object categories + the categories that exist only on its
        /// geometry nodes (e.g. Material, Geometry) + the Selection Tree path.
        /// </summary>
        private static void FillMetadata(ModelItem obj, List<ModelItem> geo, BimcElement e, string treePath, string layerAbove)
        {
            e.Name = !string.IsNullOrEmpty(obj.DisplayName) ? obj.DisplayName : obj.ClassDisplayName;
            string guid = null, level = null, category = null, layer = null;
            var seen = new HashSet<string>(StringComparer.Ordinal);
            var sources = new List<ModelItem> { obj };
            foreach (ModelItem g in geo) if (!g.Equals(obj)) sources.Add(g);
            // every PropertyCategory / DataProperty / VariantData is a live Navisworks object like ModelItem: they are
            // released as soon as they are read (a Revit element has hundreds of properties; kept alive, they slowed
            // the whole export down the same way the ModelItems did)
            foreach (ModelItem src in sources)
            foreach (PropertyCategory cat in src.PropertyCategories)
            using (cat as IDisposable)
            {
                string g = cat.DisplayName;
                // the same category on the object and on the geometry: we keep it only once (the object's)
                if (!seen.Add(g)) continue;
                foreach (DataProperty p in cat.Properties)
                using (p as IDisposable)
                {
                    string n = p.DisplayName;
                    string v;
                    try
                    {
                        var val = p.Value;
                        using (val as IDisposable) v = val == null ? "" : val.ToDisplayString();
                    }
                    catch { continue; }
                    if (string.IsNullOrEmpty(v)) continue;
                    e.Add(g, n, v);
                    // GUID stable between versions: IFC GlobalId (from Revit / IFC), otherwise the Navisworks GUID
                    if (guid == null && (n == "IfcGUID" || n == "IFC GUID" || n == "GlobalId" || n == "IfcGlobalId" || n == "Ifc GUID")) guid = v;
                    if (level == null && (n == "Level" || n == "Base Constraint" || n == "Reference Level" || n == "Building Storey")) level = v;
                    if (category == null && n == "Category" && g != "Item") category = v;
                    if (layer == null && g == "Item" && n == "Layer") layer = v;
                }
            }
            // the Selection Tree path (file > level / layer > ... > object), from the walk (ModelItem.Parent is slow)
            if (!string.IsNullOrEmpty(treePath)) e.Add("Navisworks", "Tree path", treePath);
            e.Add("Navisworks", "Class", obj.ClassDisplayName);
            if (obj.InstanceGuid != Guid.Empty) e.Add("Navisworks", "Instance GUID", obj.InstanceGuid.ToString());
            if (guid == null && obj.InstanceGuid != Guid.Empty) guid = obj.InstanceGuid.ToString();
            e.Guid = guid ?? "";
            e.Level = level ?? layer ?? layerAbove ?? "";
            e.Type = category ?? obj.ClassDisplayName ?? "";
        }

        private static uint ColorOf(ModelItem g)
        {
            using (var geo = g.Geometry) return ColorOf(geo);
        }

        private static uint ColorOf(ModelGeometry geo)
        {
            if (geo == null) return 0xFFC8C8C8;
            var c = geo.ActiveColor;
            double t = geo.ActiveTransparency;
            // Navisworks reports Revit glazing (curtain panels, window glass) as 100% transparent.
            // Alpha 0 makes the element disappear in ManageBIM (the shader discards a < 0.01), so
            // the glass looked "not exported" even though its triangles were in the file. Keep at
            // least 15% opacity, exactly like the Revit exporter (BimcExportContext.cs) and the
            // AutoCAD one (alpha >= 40): the glass stays visible and still reads as glass.
            byte r = ToByte(c.R), gg = ToByte(c.G), b = ToByte(c.B), a = ToByte(Math.Max(0.15, 1.0 - t));
            return (uint)(r | (gg << 8) | (b << 16) | (a << 24));
        }

        private static byte ToByte(double v) => (byte)Math.Max(0, Math.Min(255, Math.Round(v * 255.0)));

        // ------------------------------------------------------------------ geometry (COM API)
        // Note: Navisworks returns a new COM object on every access to frag.Geometry, so the instanced
        // geometry cannot be recognized / reused through the API (tested: 0 matches) - we triangulate it per fragment.
        // Without Autodesk.Navisworks.Interop.ComApi (a different version every year): the path and fragments through
        // IDispatch (a few calls / fragment), the vertices through the vtable (NwCom.cs) - the same DLL in 2022-2026.
        internal sealed class GeoStats
        {
            public long Enumerated, Used, CacheHits;
            /// this Navisworks does not expose the typed interfaces: the `dynamic` path is used
            public bool NoTyped;
            /// reads the vertices without a managed wrapper per vertex (one buffer for the whole export)
            public readonly VertexReader Reader = new VertexReader();
            /// fragments met while enumerating a shared (instanced) geometry, kept for the paths they belong to:
            /// Fragments() of an instance returns the fragments of EVERY instance, so N instances cost N x N calls
            /// without this; with it each fragment is enumerated about once.
            public readonly Dictionary<string, List<object>> Pending = new Dictionary<string, List<object>>();
            /// the vertices held by the SharedGeo of the instances still to come, and the fragments served from them
            public long SharedVertices, Reused;
        }

        /// the triangles of a fragment that several instances share, in its local coordinates: read from Navisworks
        /// once (~2 us per triangle), only transformed for the other instances
        private sealed class SharedGeo
        {
            public const long MaxVertices = 6000000; // ~150 MB in all; above it the fragments are read one by one
            public List<V3> Local;
            public bool Mirrored;
            public int Left;
        }

        private sealed class SharedFrag
        {
            public INwOaFragment3 Frag;
            public SharedGeo Geo;
        }

        private static string PathKey(int[] p) => string.Join(",", p);

        private static void AddGeometry(ModelItem item, BimcElement e, uint color, double toM, GeoStats st)
        {
            object pathObj = NwCom.ToPath(item);
            // the typed (vtable) path; `dynamic` only if this Navisworks does not expose the interfaces
            if (!st.NoTyped && pathObj is INwOaPath typed)
            {
                try { AddGeometryTyped(item, typed, e, color, toM, st); return; }
                catch (InvalidCastException) { st.NoTyped = true; }
            }
            AddGeometryDynamic(item, pathObj, e, color, toM, st);
        }

        /// the fragments of this item, from the instance cache or by enumerating them; null = enumerate here
        private static List<object> CachedFragments(ModelItem item, string ownKey, GeoStats st)
        {
            // a cache hit only when it holds ALL the fragments of this item (FragmentCount from the .NET API);
            // an item with its own extra fragments is enumerated normally
            int want = -1;
            try { using (var gm = item.Geometry) want = gm != null ? gm.FragmentCount : -1; } catch { }
            List<object> mine;
            if (st.Pending.TryGetValue(ownKey, out mine) && want > 0 && mine.Count == want)
            {
                st.Pending.Remove(ownKey);
                st.CacheHits++;
                return mine;
            }
            st.Pending.Remove(ownKey);
            return null;
        }

        private static void Park(GeoStats st, int[] fp, object frag)
        {
            string k = PathKey(fp);
            List<object> l;
            if (!st.Pending.TryGetValue(k, out l)) st.Pending[k] = l = new List<object>();
            l.Add(frag);
        }

        private static void AddGeometryTyped(ModelItem item, INwOaPath path, BimcElement e, uint color, double toM, GeoStats st)
        {
            int[] own = NwCom.Ints(path.get_ArrayData());
            string ownKey = PathKey(own);
            List<object> mine = CachedFragments(item, ownKey, st);
            if (mine == null)
            {
                mine = new List<object>();
                INwNodeFragsColl frags = path.Fragments();
                int n = frags.get_Count();
                var byPath = new Dictionary<string, List<SharedFrag>>();
                for (int i = 1; i <= n; i++)
                {
                    st.Enumerated++;
                    var frag = new SharedFrag { Frag = (INwOaFragment3)frags.get_Item(i) };
                    // the instanced geometry is shared between several paths: we keep only the fragments of this element
                    int[] fp = NwCom.Ints(frag.Frag.get_path().get_ArrayData());
                    if (own.SequenceEqual(fp)) mine.Add(frag);
                    else Park(st, fp, frag);
                    string k = PathKey(fp);
                    if (!byPath.TryGetValue(k, out var l)) byPath[k] = l = new List<SharedFrag>();
                    l.Add(frag);
                }
                // the k-th fragment of every instance is the same geometry (only its matrix differs)
                if (byPath.Count > 1 && byPath.Values.All(l => l.Count == n / byPath.Count))
                    for (int k = 0; k < n / byPath.Count; k++)
                    {
                        var g = new SharedGeo { Left = byPath.Count };
                        foreach (var l in byPath.Values) l[k].Geo = g;
                    }
            }
            foreach (object o in mine)
            {
                st.Used++;
                var shared = o as SharedFrag;
                var frag = shared != null ? shared.Frag : (INwOaFragment3)o;
                SharedGeo geo = shared?.Geo;
                var tr = (INwLTransform3f3)frag.GetLocalToWorldMatrix();
                double[] m = NwCom.Doubles(tr.get_Matrix(), 16);
                var sink = new TriangleSink(e, color, m, toM, st.Reader);
                bool mirrored = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5]) < 0;
                if (geo != null) geo.Left--;
                if (geo?.Local != null && geo.Mirrored == mirrored)
                {
                    st.Reused++;
                    sink.Replay(geo.Local);
                }
                else
                {
                    bool keep = geo != null && geo.Local == null && geo.Left > 0 && st.SharedVertices < SharedGeo.MaxVertices;
                    if (keep) sink.Local = new List<V3>();
                    // 0 = eNONE: no normals (ManageBIM recomputes them) - less data through COM per vertex
                    frag.GenerateSimplePrimitives(0, sink);
                    if (keep) { geo.Local = sink.Local; geo.Mirrored = mirrored; st.SharedVertices += geo.Local.Count; }
                }
                if (geo != null && geo.Left == 0 && geo.Local != null) { st.SharedVertices -= geo.Local.Count; geo.Local = null; }
            }
        }

        private static void AddGeometryDynamic(ModelItem item, object pathObj, BimcElement e, uint color, double toM, GeoStats st)
        {
            dynamic path = pathObj;
            int[] own = NwCom.Ints((object)path.ArrayData);
            string ownKey = PathKey(own);
            List<object> mine = CachedFragments(item, ownKey, st);
            if (mine == null)
            {
                mine = new List<object>();
                foreach (dynamic frag in path.Fragments())
                {
                    st.Enumerated++;
                    int[] fp = NwCom.Ints((object)frag.path.ArrayData);
                    if (own.SequenceEqual(fp)) mine.Add(frag);
                    else Park(st, fp, frag);
                }
            }
            foreach (object o in mine)
            {
                dynamic frag = o is SharedFrag s ? s.Frag : o;
                st.Used++;
                double[] m = NwCom.Doubles((object)frag.GetLocalToWorldMatrix().Matrix, 16);
                var sink = new TriangleSink(e, color, m, toM, st.Reader);
                frag.GenerateSimplePrimitives(0, sink);
            }
        }
    }

    /// receives the triangles from Navisworks (fragment local coordinates) and transforms them to meters
    [ComVisible(true)]
    [ClassInterface(ClassInterfaceType.None)]
    public sealed class TriangleSink : INwSimplePrimitivesCB
    {
            private readonly BimcElement e;
            private readonly uint color;
            private readonly double[] m;
            private readonly double s;
            private readonly VertexReader rd;
            private readonly double[] c = new double[3];

            internal TriangleSink(BimcElement e, uint color, double[] m, double toM, VertexReader rd) { this.e = e; this.color = color; this.m = m; s = toM; this.rd = rd; }

            /// when set, it also receives the local (untransformed) vertices
            internal List<V3> Local;

            /// the triangles read for another instance of the same geometry
            internal void Replay(List<V3> local)
            {
                for (int i = 0; i + 2 < local.Count; i += 3) e.AddTriangle(World(local[i]), World(local[i + 1]), World(local[i + 2]), color);
            }

            private V3 P(IntPtr v)
            {
                rd.Read(v, c);
                var p = new V3(c[0], c[1], c[2]);
                Local?.Add(p);
                return World(p);
            }

            private V3 World(V3 p)
            {
                // column matrix (the translation in elements 12..14)
                double x = p.X, y = p.Y, z = p.Z;
                return new V3((m[0] * x + m[4] * y + m[8] * z + m[12]) * s, (m[1] * x + m[5] * y + m[9] * z + m[13]) * s, (m[2] * x + m[6] * y + m[10] * z + m[14]) * s);
            }

            public void Triangle(IntPtr v1, IntPtr v2, IntPtr v3)
            {
                e.AddTriangle(P(v1), P(v2), P(v3), color);
            }

            public void Line(IntPtr v1, IntPtr v2) { }
            public void Point(IntPtr v1) { }
            public void SnapPoint(IntPtr v1) { }
    }
}
