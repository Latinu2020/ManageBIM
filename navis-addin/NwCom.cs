using System;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using Autodesk.Navisworks.Api;

namespace ManageBIM.Navis
{
    // The Navisworks COM interfaces used for extracting the geometry, declared here instead of
    // Autodesk.Navisworks.Interop.ComApi.dll (which has a different version number every year: 20.x in 2023,
    // 22.0 in 2025...). The COM contract (GUIDs, method order) is the same in all versions, so
    // the same code works in Navisworks 2022 - 2026. The definitions are copied from the 2025 interop.

    /// <summary>Our callback for GenerateSimplePrimitives (Navisworks calls it through the vtable).</summary>
    [ComVisible(true)]
    [Guid("1f4067d7-48fb-4759-bb8e-3e4a281fc841")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwSimplePrimitivesCB
    {
        // IntPtr = the raw interface pointers (Navisworks calls through the vtable): no RCW is created per vertex,
        // which was most of the geometry time (3 vertices per triangle, tens of millions of triangles)
        [DispId(1610743808)] void Triangle(IntPtr v1, IntPtr v2, IntPtr v3);
        [DispId(1610743809)] void Line(IntPtr v1, IntPtr v2);
        [DispId(1610743810)] void Point(IntPtr v1);
        [DispId(1610743811)] void SnapPoint(IntPtr v1);
    }

    /// <summary>
    /// InwSimpleVertex (derived from InwBase): called millions of times, so bound directly through the vtable.
    /// The first 15 slots are the InwBase members (unused here) - they only keep the positions.
    /// </summary>
    [ComImport]
    [Guid("3ef67071-eeb7-4e23-bacd-6a7251492a37")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwSimpleVertex
    {
        void _nwReadOnly(); void _nwInvalidated(); void _nwHandle(); void _nwID(); void _Xtension();
        void _nwProcess(); void _nwThread(); void _nwInit(); void _nwInvalidate(); void _set_nwLock();
        void _get_nwLock(); void _set_nwOwn(); void _get_nwOwn(); void _ObjectName(); void _Copy();
        [DispId(1610809344)] [return: MarshalAs(UnmanagedType.Struct)] object get_coord();
    }

    // The path / fragment interfaces, bound through the vtable instead of `dynamic` (IDispatch: a name lookup and
    // VARIANT conversions on every call - about ten calls per fragment, the main cost for models with hundreds of
    // thousands of small elements). GUIDs and slot order from Autodesk.Navisworks.Interop.ComApi (2025); the first 15
    // slots are the InwBase members, placeholders only.

    [ComImport]
    [Guid("7ca0d669-eaff-11d4-a066-00b0d011bbc8")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwOaPath
    {
        void _nwReadOnly(); void _nwInvalidated(); void _nwHandle(); void _nwID(); void _Xtension();
        void _nwProcess(); void _nwThread(); void _nwInit(); void _nwInvalidate(); void _set_nwLock();
        void _get_nwLock(); void _set_nwOwn(); void _get_nwOwn(); void _ObjectName(); void _Copy();
        void _set_ArrayData();
        [return: MarshalAs(UnmanagedType.Struct)] object get_ArrayData();
        void _set_Serialise(); void _get_Serialise(); void _Nodes();
        [return: MarshalAs(UnmanagedType.Interface)] INwNodeFragsColl Fragments();
    }

    [ComImport]
    [Guid("96e07b9d-5fdf-11d5-a06e-00b0d011bbc8")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwNodeFragsColl
    {
        bool get_ReadOnly();
        int get_Count();
        [return: MarshalAs(UnmanagedType.Struct)] object get_Item([In, MarshalAs(UnmanagedType.Struct)] object vIndex);
    }

    [ComImport]
    [Guid("38b36fde-86b8-4a12-b379-602684abc010")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwOaFragment3
    {
        void _nwReadOnly(); void _nwInvalidated(); void _nwHandle(); void _nwID(); void _Xtension();
        void _nwProcess(); void _nwThread(); void _nwInit(); void _nwInvalidate(); void _set_nwLock();
        void _get_nwLock(); void _set_nwOwn(); void _get_nwOwn(); void _ObjectName(); void _Copy();
        [return: MarshalAs(UnmanagedType.Interface)] INwOaPath get_path();
        void _get_Geometry(); void _get_Appearance();
        [return: MarshalAs(UnmanagedType.Interface)] object GetLocalToWorldMatrix();
        void _GetWorldBox(); void _GetLocalBox(); void _get_IsTransformReverses(); void _SetLocalToWorldMatrix();
        void GenerateSimplePrimitives([In] int bits, [In, MarshalAs(UnmanagedType.Interface)] INwSimplePrimitivesCB cb);
    }

    [ComImport]
    [Guid("91e7d369-a6fc-40ff-a78b-4783b679443f")]
    [InterfaceType(ComInterfaceType.InterfaceIsDual)]
    public interface INwLTransform3f3
    {
        void _nwReadOnly(); void _nwInvalidated(); void _nwHandle(); void _nwID(); void _Xtension();
        void _nwProcess(); void _nwThread(); void _nwInit(); void _nwInvalidate(); void _set_nwLock();
        void _get_nwLock(); void _set_nwOwn(); void _get_nwOwn(); void _ObjectName(); void _Copy();
        [return: MarshalAs(UnmanagedType.Struct)] object get_Matrix();
    }

    /// <summary>
    /// Reads InwSimpleVertex.coord straight through the vtable from the raw interface pointer the callback receives:
    /// QueryInterface + the get_coord slot + the SAFEARRAY, without a managed wrapper per vertex.
    /// </summary>
    internal sealed class VertexReader : IDisposable
    {
        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        private delegate int GetCoordFn(IntPtr self, IntPtr variant);

        [DllImport("oleaut32.dll")] private static extern int SafeArrayAccessData(IntPtr psa, out IntPtr data);
        [DllImport("oleaut32.dll")] private static extern int SafeArrayUnaccessData(IntPtr psa);
        [DllImport("oleaut32.dll")] private static extern int VariantClear(IntPtr variant);

        private static Guid iid = new Guid("3ef67071-eeb7-4e23-bacd-6a7251492a37");
        // IUnknown (3) + IDispatch (4) + the 15 InwBase members declared in INwSimpleVertex = slot of get_coord
        private const int CoordSlot = 3 + 4 + 15;
        private static IntPtr cachedFn;
        private static GetCoordFn fn;
        private IntPtr variant = Marshal.AllocHGlobal(24);
        private readonly float[] f = new float[3];
        private readonly double[] d = new double[3];

        /// the vertex coordinates (x, y, z) into c
        public void Read(IntPtr vertex, double[] c)
        {
            Guid g = iid;
            int hr = Marshal.QueryInterface(vertex, ref g, out IntPtr q);
            if (hr < 0) Marshal.ThrowExceptionForHR(hr);
            try
            {
                IntPtr vtbl = Marshal.ReadIntPtr(q);
                IntPtr fp = Marshal.ReadIntPtr(vtbl, CoordSlot * IntPtr.Size);
                if (fp != cachedFn) { fn = (GetCoordFn)Marshal.GetDelegateForFunctionPointer(fp, typeof(GetCoordFn)); cachedFn = fp; }
                Marshal.WriteInt64(variant, 0, 0); Marshal.WriteInt64(variant, 8, 0); Marshal.WriteInt64(variant, 16, 0);
                hr = fn(q, variant);
                if (hr < 0) Marshal.ThrowExceptionForHR(hr);
                try
                {
                    int vt = (ushort)Marshal.ReadInt16(variant);
                    if ((vt & 0x2000) == 0) throw new InvalidCastException("coord is not an array (VARTYPE " + vt + ")");
                    IntPtr psa = Marshal.ReadIntPtr(variant, 8);
                    if (SafeArrayAccessData(psa, out IntPtr data) < 0) throw new InvalidOperationException("SafeArrayAccessData");
                    try
                    {
                        switch (vt & 0x0FFF)
                        {
                            case 4: Marshal.Copy(data, f, 0, 3); c[0] = f[0]; c[1] = f[1]; c[2] = f[2]; break; // VT_R4
                            case 5: Marshal.Copy(data, d, 0, 3); c[0] = d[0]; c[1] = d[1]; c[2] = d[2]; break; // VT_R8
                            default: throw new InvalidCastException("coord element type " + (vt & 0x0FFF));
                        }
                    }
                    finally { SafeArrayUnaccessData(psa); }
                }
                finally { VariantClear(variant); }
            }
            finally { Marshal.Release(q); }
        }

        public void Dispose()
        {
            if (variant != IntPtr.Zero) { Marshal.FreeHGlobal(variant); variant = IntPtr.Zero; }
        }
    }

    /// <summary>Access to the COM API without a reference to the interop: ComApiBridge found at runtime, the rest through IDispatch.</summary>
    internal static class NwCom
    {
        private static MethodInfo toPath;
        private static Func<ModelItem, object> toPathFn;

        /// ModelItem -> InwOaPath (COM object), through ComApiBridge from the running Navisworks version
        public static object ToPath(ModelItem item)
        {
            if (toPath == null)
            {
                Assembly asm = AppDomain.CurrentDomain.GetAssemblies().FirstOrDefault(a => a.GetName().Name == "Autodesk.Navisworks.ComApi");
                if (asm == null)
                {
                    // next to Autodesk.Navisworks.Api.dll in the Navisworks folder
                    string dir = System.IO.Path.GetDirectoryName(typeof(ModelItem).Assembly.Location);
                    asm = Assembly.LoadFrom(System.IO.Path.Combine(dir, "Autodesk.Navisworks.ComApi.dll"));
                }
                Type bridge = asm.GetType("Autodesk.Navisworks.Api.ComApi.ComApiBridge", true);
                toPath = bridge.GetMethod("ToInwOaPath", new[] { typeof(ModelItem) }) ?? throw new MissingMethodException("ComApiBridge.ToInwOaPath");
            }
            if (toPathFn == null) toPathFn = (Func<ModelItem, object>)Delegate.CreateDelegate(typeof(Func<ModelItem, object>), toPath);
            return toPathFn(item);
        }

        public static int[] Ints(object safeArray)
        {
            var arr = (Array)safeArray;
            var key = new int[arr.Length];
            int k = 0;
            foreach (object o in arr) key[k++] = Convert.ToInt32(o);
            return key;
        }

        public static double[] Doubles(object safeArray, int n)
        {
            var arr = (Array)safeArray;
            var m = new double[n];
            int k = 0;
            foreach (object o in arr) { if (k < n) m[k++] = Convert.ToDouble(o); }
            return m;
        }
    }
}
