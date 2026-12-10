using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Collections.Concurrent;

namespace ManageBIM.Navis
{
    /// <summary>
    /// Writing .bimc version 2 "in chunks": each element is encoded and written immediately, then freed from memory.
    /// Memory stays constant however large the model is and there is no 4 GB limit of version 1.
    ///
    /// Format v2 (flags = 2):  "BIMC" u16 2  u16 2, then chunks:
    ///   u8 type | u32 uncompressed size | u32 compressed size | DEFLATE
    ///   type 1 STRINGS : n, n x (length, UTF-8 bytes)  - appended to the string table
    ///   type 2 ELEMENTS: n, n x element (exactly the element encoding from v1)
    ///   type 3 INFO    : info (k, v) + warnings (indices into the string table)
    ///   type 0 END     : end
    /// Must stay compatible with src/bimc.rs (read_v2).
    ///
    /// The geometry (vertex welding, varints) and the DEFLATE of each chunk run on all the cores; one worker puts the
    /// results back in the order they were added, so the file is byte-identical to a single-threaded one. Add only
    /// queues the element: Navisworks keeps extracting geometry meanwhile.
    /// </summary>
    public sealed class BimcStream : IDisposable
    {
        private const double Q = 10000.0; // 0.1 mm
        private const int FlushBytes = 8 << 20;

        private readonly string path, tmp;
        private FileStream fs;
        private readonly Dictionary<string, uint> map = new Dictionary<string, uint>(StringComparer.Ordinal);
        private readonly List<string> strings = new List<string>();
        private int stringsWritten;
        private readonly Buf body = new Buf();
        private int pending;
        // buffers reused between the elements encoded on the same thread
        private sealed class Scratch
        {
            public readonly Dictionary<(long, long, long), int> Vmap = new Dictionary<(long, long, long), int>();
            public readonly List<(long, long, long)> Verts = new List<(long, long, long)>();
            public readonly List<int> Idx = new List<int>();
            public readonly Buf Out = new Buf();
        }
        [ThreadStatic] private static Scratch scratch;

        private long elements, triangles;
        public long Elements => Interlocked.Read(ref elements);
        public long Triangles => Interlocked.Read(ref triangles);

        private readonly BlockingCollection<KeyValuePair<BimcElement, Task<byte[]>>> queue = new BlockingCollection<KeyValuePair<BimcElement, Task<byte[]>>>(4096);
        // bounded by triangles too (~150 bytes each): if the encoding falls behind, Add waits instead of filling the memory
        private const long MaxInFlight = 1500000;
        private long inFlight;
        private readonly object gate = new object();
        private readonly Queue<KeyValuePair<byte, KeyValuePair<int, Task<byte[]>>>> chunks = new Queue<KeyValuePair<byte, KeyValuePair<int, Task<byte[]>>>>();
        private readonly Thread worker;
        private volatile Exception failed;

        public BimcStream(string path)
        {
            this.path = path;
            tmp = path + ".tmp";
            fs = new FileStream(tmp, FileMode.Create, FileAccess.Write, FileShare.None, 1 << 20);
            fs.Write(Encoding.ASCII.GetBytes("BIMC"), 0, 4);
            fs.Write(BitConverter.GetBytes((ushort)2), 0, 2); // version
            fs.Write(BitConverter.GetBytes((ushort)2), 0, 2); // flags: DEFLATE chunks
            worker = new Thread(Run) { IsBackground = true, Name = "bimc encoder" };
            worker.Start();
        }

        private void Run()
        {
            try
            {
                foreach (var q in queue.GetConsumingEnumerable())
                {
                    Encode(q.Key, q.Value.GetAwaiter().GetResult());
                    Release(q.Key);
                }
            }
            catch (Exception ex)
            {
                failed = ex;
                // keep draining so Add never blocks forever; the error is reported by Add / Finish
                lock (gate) Monitor.PulseAll(gate);
                foreach (var _ in queue.GetConsumingEnumerable()) { }
            }
        }

        private void Release(BimcElement e)
        {
            lock (gate) { inFlight -= e.TriangleCount; Monitor.PulseAll(gate); }
        }

        private void ThrowIfFailed()
        {
            if (failed != null) throw new IOException("Writing the .bimc failed: " + failed.Message, failed);
        }

        private uint Id(string s)
        {
            s = s ?? "";
            if (map.TryGetValue(s, out uint i)) return i;
            i = (uint)strings.Count;
            map[s] = i;
            strings.Add(s);
            return i;
        }

        /// <summary>Queues the element for encoding; the caller must not change it afterwards.</summary>
        public void Add(BimcElement e)
        {
            ThrowIfFailed();
            Interlocked.Increment(ref elements);
            Interlocked.Add(ref triangles, e.TriangleCount);
            lock (gate)
            {
                while (failed == null && inFlight > 0 && inFlight + e.TriangleCount > MaxInFlight) Monitor.Wait(gate);
                inFlight += e.TriangleCount;
            }
            queue.Add(new KeyValuePair<BimcElement, Task<byte[]>>(e, Task.Run(() => Geometry(e))));
        }

        /// the element encoding (on the worker thread)
        private void Encode(BimcElement e, byte[] geometry)
        {
            body.U(Id(e.Name)); body.U(Id(e.Type)); body.U(Id(e.Guid)); body.U(Id(e.Level));
            body.U(e.DefaultHidden ? 1UL : 0UL);
            body.U((ulong)e.Props.Count);
            foreach (var p in e.Props) { body.U(Id(p.Group)); body.U(Id(p.Name)); body.U(Id(p.Value)); }
            body.Bytes(geometry);

            pending++;
            if (body.Length >= FlushBytes) Flush();
        }

        /// the geometry part of the element: independent of every other element (any thread)
        private static byte[] Geometry(BimcElement e)
        {
            var sc = scratch ?? (scratch = new Scratch());
            var vmap = sc.Vmap; var verts = sc.Verts; var idx = sc.Idx; var body = sc.Out;
            vmap.Clear(); verts.Clear(); idx.Clear(); body.Length = 0;
            foreach (V3 v in e.Vertices)
            {
                var q = ((long)Math.Round(v.X * Q, MidpointRounding.AwayFromZero),
                         (long)Math.Round(v.Y * Q, MidpointRounding.AwayFromZero),
                         (long)Math.Round(v.Z * Q, MidpointRounding.AwayFromZero));
                if (!vmap.TryGetValue(q, out int k)) { k = verts.Count; vmap[q] = k; verts.Add(q); }
                idx.Add(k);
            }
            body.U((ulong)verts.Count);
            body.U((ulong)e.TriangleCount);
            long px = 0, py = 0, pz = 0;
            foreach (var v in verts)
            {
                body.I(v.Item1 - px); body.I(v.Item2 - py); body.I(v.Item3 - pz);
                px = v.Item1; py = v.Item2; pz = v.Item3;
            }
            long pa = 0;
            for (int t = 0; t + 2 < idx.Count; t += 3)
            {
                long a = idx[t];
                body.I(a - pa); body.I(idx[t + 1] - a); body.I(idx[t + 2] - a);
                pa = a;
            }
            // colors by runs
            var runs = new List<(uint, int)>();
            foreach (uint c in e.Colors)
            {
                if (runs.Count > 0 && runs[runs.Count - 1].Item1 == c) runs[runs.Count - 1] = (c, runs[runs.Count - 1].Item2 + 1);
                else runs.Add((c, 1));
            }
            body.U((ulong)runs.Count);
            foreach (var r in runs) { body.U(r.Item1); body.U((ulong)r.Item2); }
            e.Vertices.Clear(); e.Vertices.TrimExcess(); // the memory is free already while the element waits for its turn
            if (e.Colors.Count > 500000) scratch = null; // one huge element must not keep its buffers on every thread
            var bytes = new byte[body.Length];
            Buffer.BlockCopy(body.Data, 0, bytes, 0, body.Length);
            return bytes;
        }

        private void Flush()
        {
            WriteNewStrings();
            if (pending == 0) return;
            var head = new Buf();
            head.U((ulong)pending);
            var chunk = new byte[head.Length + body.Length];
            Buffer.BlockCopy(head.Data, 0, chunk, 0, head.Length);
            Buffer.BlockCopy(body.Data, 0, chunk, head.Length, body.Length);
            WriteChunk(2, chunk, chunk.Length);
            body.Length = 0;
            pending = 0;
        }

        private void WriteNewStrings()
        {
            if (stringsWritten == strings.Count) return;
            var b = new Buf();
            b.U((ulong)(strings.Count - stringsWritten));
            for (int i = stringsWritten; i < strings.Count; i++)
            {
                byte[] s = Encoding.UTF8.GetBytes(strings[i]);
                b.U((ulong)s.Length);
                b.Bytes(s);
            }
            WriteChunk(1, b.Data, b.Length);
            stringsWritten = strings.Count;
        }

        private void WriteChunk(byte kind, byte[] data, int len)
        {
            chunks.Enqueue(new KeyValuePair<byte, KeyValuePair<int, Task<byte[]>>>(kind, new KeyValuePair<int, Task<byte[]>>(len, Task.Run(() => Deflate(data, len)))));
            while (chunks.Count > 8) WriteOldestChunk();
        }

        private static byte[] Deflate(byte[] data, int len)
        {
            using (var ms = new MemoryStream(len / 3 + 64))
            {
                using (var ds = new DeflateStream(ms, CompressionLevel.Fastest, true)) ds.Write(data, 0, len);
                return ms.ToArray();
            }
        }

        private void WriteOldestChunk()
        {
            var c = chunks.Dequeue();
            byte[] comp = c.Value.Value.GetAwaiter().GetResult();
            fs.WriteByte(c.Key);
            fs.Write(BitConverter.GetBytes((uint)c.Value.Key), 0, 4);
            fs.Write(BitConverter.GetBytes((uint)comp.Length), 0, 4);
            fs.Write(comp, 0, comp.Length);
        }

        /// <summary>Writes the model info, closes the file and moves it to its final place. Returns the size.</summary>
        public long Finish(IList<KeyValuePair<string, string>> info, IList<string> warnings)
        {
            queue.CompleteAdding();
            worker.Join();
            ThrowIfFailed();
            Flush();
            var b = new Buf();
            var ids = new List<uint>();
            foreach (var kv in info) { ids.Add(Id(kv.Key)); ids.Add(Id(kv.Value)); }
            var wids = new List<uint>();
            foreach (var w in warnings) wids.Add(Id(w));
            WriteNewStrings();
            b.U((ulong)info.Count);
            foreach (uint i in ids) b.U(i);
            b.U((ulong)wids.Count);
            foreach (uint i in wids) b.U(i);
            WriteChunk(3, b.Data, b.Length);
            WriteChunk(0, new byte[0], 0);
            while (chunks.Count > 0) WriteOldestChunk();
            fs.Flush();
            fs.Dispose();
            fs = null;
            if (File.Exists(path)) File.Delete(path);
            File.Move(tmp, path);
            return new FileInfo(path).Length;
        }

        public void Dispose()
        {
            if (!queue.IsAddingCompleted) queue.CompleteAdding();
            worker.Join();
            if (fs != null)
            {
                fs.Dispose();
                fs = null;
                try { File.Delete(tmp); } catch { }
            }
        }

        private sealed class Buf
        {
            public byte[] Data = new byte[1 << 16];
            public int Length;
            private void Ensure(int n)
            {
                if (Length + n <= Data.Length) return;
                Array.Resize(ref Data, Math.Max(Data.Length * 2, Length + n));
            }
            public void Bytes(byte[] b) { Ensure(b.Length); Buffer.BlockCopy(b, 0, Data, Length, b.Length); Length += b.Length; }
            public void U(ulong v)
            {
                Ensure(10);
                while (true)
                {
                    byte x = (byte)(v & 0x7f);
                    v >>= 7;
                    if (v == 0) { Data[Length++] = x; return; }
                    Data[Length++] = (byte)(x | 0x80);
                }
            }
            public void I(long v) => U((ulong)((v << 1) ^ (v >> 63)));
        }
    }
}
