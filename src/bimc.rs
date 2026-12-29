//! ManageBIM Cache (.bimc) - native, compact model cache (similar in role to Navisworks NWC).
//!
//! Layout:  "BIMC" | u16 version | u16 flags | compressed payload
//!   flags 0: LZ4 block, size-prepended (written by ManageBIM)
//!   flags 1: u32 LE uncompressed size + raw DEFLATE (RFC 1951) - easy to write from .NET
//!            (System.IO.Compression.DeflateStream), used by the Revit add-in.
//! Next to a cache written by ManageBIM sits `<cache>.meta` (see `cache_status`): the reader version and the source
//! file's size and date, so an old cache is never opened just because its date is newer than the source's.
//! Payload (all integers LEB128 varints, signed values zig-zag encoded):
//!   string table (every name / type / property group / property name / value stored once)
//!   model info + warnings (string indices)
//!   per element: name, type, guid, level, flags, properties (group,name,value index triples),
//!                indexed geometry quantized to 0.1 mm, delta-coded; colour runs.
use crate::model::{Model, Prop, RawElement, RawModel};
use glam::DVec3;
use std::collections::HashMap;

pub const MAGIC: &[u8; 4] = b"BIMC";
/// the version written by ManageBIM (its own caches). v3 = v1 + shared geometry: an element whose
/// quantised geometry is IDENTICAL to that of an earlier element (only displaced) refers to it, with the displacement.
/// The properties, names and colours stay per element; on reading, the geometry is rebuilt exactly.
pub const VERSION: u16 = 3;
/// the newest version we can read. v2 = "chunked" (the Navisworks add-in, very large models):
///   "BIMC" u16 2 u16 2, then chunks: u8 type | u32 uncompressed size | u32 compressed size | DEFLATE
///   type 1 new strings, 2 elements (v1 encoding), 3 info + warnings, 0 end
pub const MAX_READ_VERSION: u16 = 3;
/// Bumped whenever the same source file would read differently: a new reader, a new fallback path, other units or
/// element types. A cache stamped with another version is not opened - it is rebuilt from the source instead.
/// Base reader version: the cache stamp format, not the reader of any one format. A format whose reading changed
/// gets a higher version through `reader_version`; everything else keeps its cache (a NWD/NWC conversion takes up
/// to an hour, so a global bump would make the user wait again for nothing).
pub const READER_VERSION: u32 = 1;

/// The reader version used for the cache of a file - the higher, the newer. A cache written by an older reader is
/// not opened, it is rebuilt from the source; so a new entry here invalidates only the caches of its formats.
///
/// History:
/// - IFC, IFCZIP, RVT: v2 in 0.31.0-rc3 (storeys placed at 0 take their Elevation; the files of the built-in Revit
///   reader had every level at 0.00 in the cache).
/// - IFC, IFCZIP, IFCXML: v3 after 0.35.0-rc8 (what an element is part of - assembly, nest, group, space - is kept for the
///   IDS checks; an older cache would fail them without a reason).
/// - DWG, DXF: v2 in 0.31.0-rc3 (the „Cut to DWG” marker is stored in the model info by the reader, so a cached
///   drawing is placed on its plane without reading the file a second time; an older cache has no such info).
/// - IFC, IFCZIP, IFCXML, RVT: v3 after 0.35.0-rc8 (openings as deep as their wall are cut; Revit doors, windows,
///   furniture... have the geometry saved by Revit, the older caches hold their bounding boxes).
/// - DWG, DXF: v3 after 0.36.0 (the arcs of polylines were drawn as the rest of their circle).
pub fn reader_version(src: &str) -> u32 {
    let ext = std::path::Path::new(src).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "ifc" | "ifczip" | "ifcxml" | "rvt" => 3,
        "dwg" | "dxf" => 3,
        _ => READER_VERSION,
    }
}
/// quantisation: 1 unit = 0.1 mm
const Q: f64 = 10_000.0;

// ------------------------------------------------------------------ writer
struct W {
    buf: Vec<u8>,
}

impl W {
    fn u(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.buf.push(b);
                break;
            }
            self.buf.push(b | 0x80);
        }
    }
    fn i(&mut self, v: i64) {
        self.u(((v << 1) ^ (v >> 63)) as u64);
    }
}

struct Strings {
    map: HashMap<String, u32>,
    list: Vec<String>,
}

impl Strings {
    fn id(&mut self, s: &str) -> u32 {
        if let Some(i) = self.map.get(s) {
            return *i;
        }
        let i = self.list.len() as u32;
        self.map.insert(s.to_string(), i);
        self.list.push(s.to_string());
        i
    }
}

#[derive(Default)]
struct ElemScratch {
    vmap: HashMap<[i64; 3], u32>,
    verts: Vec<[i64; 3]>,
    idx: Vec<u32>,
}

/// The encoding of an element (shared by v1 / v2): metadata as indices into the string table, indexed geometry
/// quantised to 0.1 mm and delta-coded, colours in runs.
fn write_element(body: &mut W, st: &mut Strings, e: &RawElement, sc: &mut ElemScratch) {
    for s in [&e.name, &e.ifc_type, &e.guid, &e.storey] {
        let a = st.id(s);
        body.u(a as u64);
    }
    body.u(e.default_hidden as u64);
    body.u(e.props.len() as u64);
    for p in &e.props {
        let (g, n, v) = (st.id(&p.group), st.id(&p.name), st.id(&p.value));
        body.u(g as u64);
        body.u(n as u64);
        body.u(v as u64);
    }
    sc.vmap.clear();
    sc.verts.clear();
    sc.idx.clear();
    for t in &e.tris {
        for p in t {
            let q = [(p.x * Q).round() as i64, (p.y * Q).round() as i64, (p.z * Q).round() as i64];
            let n = sc.verts.len() as u32;
            let verts = &mut sc.verts;
            let k = *sc.vmap.entry(q).or_insert_with(|| {
                verts.push(q);
                n
            });
            sc.idx.push(k);
        }
    }
    body.u(sc.verts.len() as u64);
    body.u(e.tris.len() as u64);
    let mut prev = [0i64; 3];
    for v in &sc.verts {
        for a in 0..3 {
            body.i(v[a] - prev[a]);
        }
        prev = *v;
    }
    let mut pa = 0i64;
    for t in sc.idx.as_chunks::<3>().0 {
        let a = t[0] as i64;
        body.i(a - pa);
        body.i(t[1] as i64 - a);
        body.i(t[2] as i64 - a);
        pa = a;
    }
    let mut runs: Vec<([u8; 4], u32)> = Vec::new();
    for c in &e.colors {
        match runs.last_mut() {
            Some((rc, n)) if rc == c => *n += 1,
            _ => runs.push((*c, 1)),
        }
    }
    body.u(runs.len() as u64);
    for (c, n) in runs {
        body.u(u32::from_le_bytes(c) as u64);
        body.u(n as u64);
    }
}

/// The quantised geometry of an element: vertices (0.1 mm) + indices, exactly as in the v1 encoding.
fn quantize(e: &RawElement) -> (Vec<[i64; 3]>, Vec<u32>) {
    let mut vmap: HashMap<[i64; 3], u32> = HashMap::new();
    let mut verts = Vec::new();
    let mut idx = Vec::with_capacity(e.tris.len() * 3);
    for t in &e.tris {
        for p in t {
            let q = [(p.x * Q).round() as i64, (p.y * Q).round() as i64, (p.z * Q).round() as i64];
            let n = verts.len() as u32;
            let k = *vmap.entry(q).or_insert_with(|| {
                verts.push(q);
                n
            });
            idx.push(k);
        }
    }
    (verts, idx)
}

/// How the geometry of an element is written in v3.
enum Geo {
    /// own geometry (tag 0), or own and reused by later elements (tag 2)
    Own { shared: bool },
    /// the same geometry as the shared geometry `id`, displaced by `delta` (units of 0.1 mm)
    Ref { id: u32, delta: [i64; 3] },
}

fn write_geometry(body: &mut W, verts: &[[i64; 3]], idx: &[u32]) {
    body.u(verts.len() as u64);
    body.u((idx.len() / 3) as u64);
    let mut prev = [0i64; 3];
    for v in verts {
        for a in 0..3 {
            body.i(v[a] - prev[a]);
        }
        prev = *v;
    }
    let mut pa = 0i64;
    for t in idx.as_chunks::<3>().0 {
        let a = t[0] as i64;
        body.i(a - pa);
        body.i(t[1] as i64 - a);
        body.i(t[2] as i64 - a);
        pa = a;
    }
}

fn write_colors(body: &mut W, colors: &[[u8; 4]]) {
    let mut runs: Vec<([u8; 4], u32)> = Vec::new();
    for c in colors {
        match runs.last_mut() {
            Some((rc, n)) if rc == c => *n += 1,
            _ => runs.push((*c, 1)),
        }
    }
    body.u(runs.len() as u64);
    for (c, n) in runs {
        body.u(u32::from_le_bytes(c) as u64);
        body.u(n as u64);
    }
}

/// For each element: its own geometry or the reference to an identical geometry (only displaced).
/// The comparison is exact on the quantised integers, so the geometry rebuilt on reading is identical to v1.
fn plan_shared(raw: &RawModel) -> (Vec<Geo>, usize) {
    use std::hash::{Hash, Hasher};
    let q: Vec<(Vec<[i64; 3]>, Vec<u32>)> = raw.elements.iter().map(quantize).collect();
    let rel = |(v, i): &(Vec<[i64; 3]>, Vec<u32>)| -> (u64, [i64; 3]) {
        let o = v.first().copied().unwrap_or([0; 3]);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in v {
            [p[0] - o[0], p[1] - o[1], p[2] - o[2]].hash(&mut h);
        }
        i.hash(&mut h);
        (h.finish(), o)
    };
    let same = |a: &(Vec<[i64; 3]>, Vec<u32>), b: &(Vec<[i64; 3]>, Vec<u32>)| -> bool {
        if a.0.len() != b.0.len() || a.1 != b.1 || a.0.is_empty() {
            return false;
        }
        let (oa, ob) = (a.0[0], b.0[0]);
        a.0.iter().zip(&b.0).all(|(p, r)| p[0] - oa[0] == r[0] - ob[0] && p[1] - oa[1] == r[1] - ob[1] && p[2] - oa[2] == r[2] - ob[2])
    };
    // hash -> the "representative" elements (the first occurrence of each geometry)
    let mut reps: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut ref_of: Vec<Option<usize>> = vec![None; q.len()];
    for i in 0..q.len() {
        // small geometries (< 4 triangles) are not worth references
        if q[i].1.len() < 12 {
            continue;
        }
        let (h, _) = rel(&q[i]);
        let list = reps.entry(h).or_default();
        match list.iter().copied().find(|&r| same(&q[i], &q[r])) {
            Some(r) => ref_of[i] = Some(r),
            None => list.push(i),
        }
    }
    let mut used = vec![false; q.len()];
    for r in ref_of.iter().flatten() {
        used[*r] = true;
    }
    let mut shared_id: HashMap<usize, u32> = HashMap::new();
    let mut plan = Vec::with_capacity(q.len());
    let mut nref = 0;
    for i in 0..q.len() {
        plan.push(match ref_of[i] {
            Some(r) => {
                nref += 1;
                let (a, b) = (q[i].0[0], q[r].0[0]);
                Geo::Ref { id: shared_id[&r], delta: [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
            }
            None => {
                if used[i] {
                    let id = shared_id.len() as u32;
                    shared_id.insert(i, id);
                }
                Geo::Own { shared: used[i] }
            }
        });
    }
    (plan, nref)
}

pub fn encode(raw: &RawModel) -> Vec<u8> {
    let mut st = Strings { map: HashMap::new(), list: Vec::new() };
    let mut body = W { buf: Vec::with_capacity(1 << 20) };
    let (plan, _) = plan_shared(raw);
    // info / warnings
    body.u(raw.info.len() as u64);
    for (k, v) in &raw.info {
        let (a, b) = (st.id(k), st.id(v));
        body.u(a as u64);
        body.u(b as u64);
    }
    body.u(raw.warnings.len() as u64);
    for w in &raw.warnings {
        let a = st.id(w);
        body.u(a as u64);
    }
    body.u(raw.elements.len() as u64);
    for (e, g) in raw.elements.iter().zip(&plan) {
        // metadata: identical to v1 (each element keeps its name, type, properties)
        for s in [&e.name, &e.ifc_type, &e.guid, &e.storey] {
            let a = st.id(s);
            body.u(a as u64);
        }
        body.u(e.default_hidden as u64);
        body.u(e.props.len() as u64);
        for p in &e.props {
            let (g, n, v) = (st.id(&p.group), st.id(&p.name), st.id(&p.value));
            body.u(g as u64);
            body.u(n as u64);
            body.u(v as u64);
        }
        match g {
            Geo::Own { shared } => {
                body.u(if *shared { 2 } else { 0 });
                let (v, i) = quantize(e);
                write_geometry(&mut body, &v, &i);
            }
            Geo::Ref { id, delta } => {
                body.u(1);
                body.u(*id as u64);
                for d in delta {
                    body.i(*d);
                }
            }
        }
        // the colours stay per element (the same geometry can have another material)
        write_colors(&mut body, &e.colors);
    }
    // payload = string table + body
    let mut head = W { buf: Vec::with_capacity(st.list.iter().map(|s| s.len() + 2).sum()) };
    head.u(st.list.len() as u64);
    for s in &st.list {
        head.u(s.len() as u64);
        head.buf.extend_from_slice(s.as_bytes());
    }
    head.buf.extend_from_slice(&body.buf);
    let comp = lz4_flex::compress_prepend_size(&head.buf);
    let mut out = Vec::with_capacity(comp.len() + 8);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&comp);
    out
}

// ------------------------------------------------------------------ reader
struct R<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn u(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        let mut sh = 0;
        loop {
            let c = *self.b.get(self.p).ok_or("Unexpected end of .bimc data")?;
            self.p += 1;
            v |= ((c & 0x7f) as u64) << sh;
            if c & 0x80 == 0 {
                return Ok(v);
            }
            sh += 7;
            if sh > 63 {
                return Err("Corrupt varint in .bimc".into());
            }
        }
    }
    fn i(&mut self) -> Result<i64, String> {
        let v = self.u()?;
        Ok(((v >> 1) as i64) ^ -((v & 1) as i64))
    }
    fn n(&mut self, max: usize) -> Result<usize, String> {
        let v = self.u()? as usize;
        if v > max {
            return Err("Corrupt count in .bimc".into());
        }
        Ok(v)
    }
}

/// One element (the same encoding in v1 and in the ELEMENTS chunks of v2).
fn read_element(r: &mut R, strs: &[crate::model::Txt], lim: usize, verts: &mut Vec<DVec3>) -> Result<RawElement, String> {
    // a: the text of the table itself (the properties share it), s: a copy
    let a = |i: u64| -> Result<crate::model::Txt, String> { strs.get(i as usize).cloned().ok_or_else(|| "Bad string index".to_string()) };
    let s = |i: u64| a(i).map(|x| x.to_string());
    let name = s(r.u()?)?;
    let ifc_type = s(r.u()?)?;
    let guid = s(r.u()?)?;
    let storey = s(r.u()?)?;
    let default_hidden = r.u()? != 0;
    let np = r.n(lim)?;
    let mut props = Vec::with_capacity(np);
    for _ in 0..np {
        props.push(Prop { group: a(r.u()?)?, name: a(r.u()?)?, value: a(r.u()?)? });
    }
    let nv = r.n(lim)?;
    let nt = r.n(lim)?;
    verts.clear();
    let mut prev = [0i64; 3];
    for _ in 0..nv {
        for a in prev.iter_mut() {
            *a = a.checked_add(r.i()?).ok_or("Bad vertex delta")?;
        }
        verts.push(DVec3::new(prev[0] as f64 / Q, prev[1] as f64 / Q, prev[2] as f64 / Q));
    }
    let mut tris = Vec::with_capacity(nt);
    let mut pa = 0i64;
    let g = |i: i64| -> Result<DVec3, String> { verts.get(i as usize).copied().ok_or_else(|| "Bad vertex index".to_string()) };
    for _ in 0..nt {
        let a = pa.checked_add(r.i()?).ok_or("Bad triangle index")?;
        let b = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
        let c = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
        tris.push([g(a)?, g(b)?, g(c)?]);
        pa = a;
    }
    let nr = r.n(lim)?;
    let mut colors = Vec::with_capacity(nt);
    for _ in 0..nr {
        let c = (r.u()? as u32).to_le_bytes();
        let n = r.n(nt)?;
        colors.extend(std::iter::repeat_n(c, n));
    }
    colors.resize(nt, [200, 200, 200, 255]);
    Ok(RawElement { name, ifc_type, guid, storey, props, tris, colors, default_hidden })
}

/// v3: metadata as in v1, then the geometry tag (0 own, 2 own + shared, 1 reference), then the colours.
fn read_element_v3(r: &mut R, strs: &[crate::model::Txt], lim: usize, shared: &mut Vec<(Vec<[i64; 3]>, Vec<u32>)>) -> Result<RawElement, String> {
    // a: the text of the table itself (the properties share it), s: a copy
    let a = |i: u64| -> Result<crate::model::Txt, String> { strs.get(i as usize).cloned().ok_or_else(|| "Bad string index".to_string()) };
    let s = |i: u64| a(i).map(|x| x.to_string());
    let name = s(r.u()?)?;
    let ifc_type = s(r.u()?)?;
    let guid = s(r.u()?)?;
    let storey = s(r.u()?)?;
    let default_hidden = r.u()? != 0;
    let np = r.n(lim)?;
    let mut props = Vec::with_capacity(np);
    for _ in 0..np {
        props.push(Prop { group: a(r.u()?)?, name: a(r.u()?)?, value: a(r.u()?)? });
    }
    let tag = r.u()?;
    let to_tris = |v: &[[i64; 3]], idx: &[u32], d: [i64; 3]| -> Result<Vec<[DVec3; 3]>, String> {
        let p = |k: u32| -> Result<DVec3, String> {
            let q = v.get(k as usize).ok_or("Bad vertex index")?;
            Ok(DVec3::new((q[0] + d[0]) as f64 / Q, (q[1] + d[1]) as f64 / Q, (q[2] + d[2]) as f64 / Q))
        };
        idx.as_chunks::<3>().0.iter().map(|t| Ok([p(t[0])?, p(t[1])?, p(t[2])?])).collect()
    };
    let tris = match tag {
        0 | 2 => {
            let nv = r.n(lim)?;
            let nt = r.n(lim)?;
            let mut v = Vec::with_capacity(nv);
            let mut prev = [0i64; 3];
            for _ in 0..nv {
                for a in prev.iter_mut() {
                    *a = a.checked_add(r.i()?).ok_or("Bad vertex delta")?;
                }
                v.push(prev);
            }
            let mut idx = Vec::with_capacity(nt * 3);
            let mut pa = 0i64;
            for _ in 0..nt {
                let a = pa.checked_add(r.i()?).ok_or("Bad triangle index")?;
                let b = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
                let c = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
                if a < 0 || b < 0 || c < 0 {
                    return Err("Bad vertex index".into());
                }
                idx.extend_from_slice(&[a as u32, b as u32, c as u32]);
                pa = a;
            }
            let t = to_tris(&v, &idx, [0; 3])?;
            if tag == 2 {
                shared.push((v, idx));
            }
            t
        }
        1 => {
            let id = r.n(shared.len().saturating_sub(1))?;
            let d = [r.i()?, r.i()?, r.i()?];
            let (v, idx) = shared.get(id).ok_or("Bad shared geometry index")?;
            to_tris(v, idx, d)?
        }
        t => return Err(format!("Unknown geometry tag {t} in .bimc")),
    };
    let nt = tris.len();
    let nr = r.n(lim)?;
    let mut colors = Vec::with_capacity(nt);
    for _ in 0..nr {
        let c = (r.u()? as u32).to_le_bytes();
        let n = r.n(nt)?;
        colors.extend(std::iter::repeat_n(c, n));
    }
    colors.resize(nt, [200, 200, 200, 255]);
    Ok(RawElement { name, ifc_type, guid, storey, props, tris, colors, default_hidden })
}

/// v2: independent chunks, each compressed separately (written as the export goes).
fn decode_v2(b: &[u8], budget: Option<usize>) -> Result<RawModel, String> {
    let chunks = v2_chunks(b)?;
    // pass 1 (only for a model over the budget): the triangles and the size of every element, to find its cap
    let plan = match budget {
        Some(bud) => plan_cap(&chunks, bud)?,
        None => None,
    };
    let mut strs: Vec<crate::model::Txt> = Vec::new();
    let mut elements: Vec<RawElement> = Vec::new();
    let mut info = Vec::new();
    let mut warnings = Vec::new();
    // the strings first: an element chunk then needs nothing from the others and they are read in parallel
    for &(_, raw, body) in chunks.iter().filter(|c| c.0 == 1) {
        let data = inflate_chunk(raw, body)?;
        let lim = data.len();
        let mut r = R { b: &data, p: 0 };
        let n = r.n(lim)?;
        strs.reserve(n);
        for _ in 0..n {
            let l = r.n(lim)?;
            let s = data.get(r.p..r.p + l).ok_or("Corrupt string table")?;
            strs.push(String::from_utf8_lossy(s).into());
            r.p += l;
        }
    }
    let of_kind = |k: u8| chunks.iter().filter(move |c| c.0 == k).copied().collect::<Vec<_>>();
    // every element is simplified as soon as it is read: the full geometry of only one per core is in memory
    use rayon::prelude::*;
    let parts: Vec<Vec<RawElement>> = of_kind(2)
        .par_iter()
        .enumerate()
        .with_max_len(1)
        .map(|(ci, &(_, raw, body))| {
            let data = inflate_chunk(raw, body)?;
            let lim = data.len();
            let mut r = R { b: &data, p: 0 };
            let n = r.n(lim)?;
            let mut verts = Vec::new();
            let mut out = Vec::new();
            for k in 0..n {
                let mut e = read_element(&mut r, &strs, lim, &mut verts)?;
                if let Some((caps, _)) = &plan {
                    simplify_element(&mut e, caps[ci][k]);
                }
                out.push(e);
            }
            Ok(out)
        })
        .collect::<Result<_, String>>()?;
    elements.extend(parts.into_iter().flatten());
    for (_, raw, body) in of_kind(3) {
        let data = inflate_chunk(raw, body)?;
        let lim = data.len();
        let mut r = R { b: &data, p: 0 };
        let s = |i: u64| -> Result<String, String> { strs.get(i as usize).map(|x| x.to_string()).ok_or_else(|| "Bad string index".to_string()) };
        let ni = r.n(lim)?;
        for _ in 0..ni {
            let k = s(r.u()?)?;
            let v = s(r.u()?)?;
            info.push((k, v));
        }
        let nw = r.n(lim)?;
        for _ in 0..nw {
            warnings.push(s(r.u()?)?);
        }
    }
    if let Some((_, total)) = plan {
        let kept: u64 = elements.iter().map(|e| e.tris.len() as u64).sum();
        info.push(("Simplified".into(), format!("{total} -> {kept} triangles")));
        warnings.push(simplified_warning(total, kept));
    }
    Ok(RawModel { lines: None, elements, info, warnings })
}

/// A chunk of a v2 file, still compressed: (type, uncompressed size, bytes).
type Chunk<'a> = (u8, usize, &'a [u8]);
/// The triangle cap of every element (by chunk) and the triangles of the whole file.
type CapPlan = (Vec<Vec<usize>>, u64);

/// The chunks of a v2 file, up to the end mark.
fn v2_chunks(mut b: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    let mut out = Vec::new();
    loop {
        if b.len() < 9 {
            return Err("Incomplete .bimc (the export was interrupted or the file is truncated).".into());
        }
        let raw = u32::from_le_bytes([b[1], b[2], b[3], b[4]]) as usize;
        let comp = u32::from_le_bytes([b[5], b[6], b[7], b[8]]) as usize;
        let body = b.get(9..9 + comp).ok_or("Incomplete .bimc chunk")?;
        if b[0] == 0 {
            return Ok(out);
        }
        out.push((b[0], raw, body));
        b = &b[9 + comp..];
    }
}

fn inflate_chunk(raw: usize, body: &[u8]) -> Result<Vec<u8>, String> {
    if raw == 0 {
        return Ok(Vec::new());
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(body, raw).map_err(|e| format!("Corrupt .bimc chunk (deflate): {e:?}"))
}

/// Pass 1: the triangle count and the size of every element (no geometry is kept), then the cap of each one.
/// The caps grow with the size of the element (the square root of its surface): the same precision everywhere, so a
/// machine keeps its shape and a bolt does not cost as much as the machine. None = the model fits, nothing to do.
fn plan_cap(chunks: &[Chunk], budget: usize) -> Result<Option<CapPlan>, String> {
    use rayon::prelude::*;
    let parts: Vec<Vec<(usize, f64)>> = chunks
        .par_iter()
        .filter(|c| c.0 == 2)
        .map(|&(_, raw, body)| {
            let data = inflate_chunk(raw, body)?;
            let lim = data.len();
            let mut r = R { b: &data, p: 0 };
            let n = r.n(lim)?;
            let mut out = Vec::new();
            let mut verts: Vec<DVec3> = Vec::new();
            for _ in 0..n {
                // the same layout as read_element
                for _ in 0..5 {
                    r.u()?;
                }
                let np = r.n(lim)?;
                for _ in 0..np * 3 {
                    r.u()?;
                }
                let nv = r.n(lim)?;
                let nt = r.n(lim)?;
                verts.clear();
                let mut prev = [0i64; 3];
                for _ in 0..nv {
                    for a in prev.iter_mut() {
                        *a = a.checked_add(r.i()?).ok_or("Bad vertex delta")?;
                    }
                    verts.push(DVec3::new(prev[0] as f64 / Q, prev[1] as f64 / Q, prev[2] as f64 / Q));
                }
                let mut area = 0.0;
                let mut pa = 0i64;
                let g = |i: i64| verts.get(i as usize).copied().ok_or("Bad vertex index");
                for _ in 0..nt {
                    let a = pa.checked_add(r.i()?).ok_or("Bad triangle index")?;
                    let b = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
                    let c = a.checked_add(r.i()?).ok_or("Bad triangle index")?;
                    let o = g(a)?;
                    area += (g(b)? - o).cross(g(c)? - o).length() * 0.5;
                    pa = a;
                }
                let nr = r.n(lim)?;
                for _ in 0..nr {
                    r.u()?;
                    r.n(nt)?;
                }
                out.push((nt, area.sqrt()));
            }
            Ok(out)
        })
        .collect::<Result<_, String>>()?;
    let els: Vec<(usize, f64)> = parts.iter().flatten().copied().collect();
    let total: u64 = els.iter().map(|e| e.0 as u64).sum();
    if total <= budget as u64 {
        return Ok(None);
    }
    let mut caps = element_caps(&els, budget).into_iter();
    Ok(Some((parts.iter().map(|p| caps.by_ref().take(p.len()).collect()).collect(), total)))
}

/// The triangles a simplified model kept: its "Simplified" line reads "<total> -> <kept> triangles". None when the
/// model is whole (or the line cannot be read).
pub fn simplified_kept(info: &[(String, String)]) -> Option<u64> {
    let v = &info.iter().find(|(k, _)| k == "Simplified")?.1;
    v.split("->").nth(1)?.trim().trim_end_matches("triangles").trim().parse().ok()
}

/// A cache of a simplified model (a very large one, cut down to the triangle budget of the computer that read it) is
/// opened only when what it kept fits the budget of this computer, with a quarter to spare so that the free memory
/// changing a little between two openings does not send every open back to the source. A whole model always fits.
pub fn cache_fits(info: &[(String, String)], budget: usize) -> bool {
    if !info.iter().any(|(k, _)| k == "Simplified") {
        return true;
    }
    simplified_kept(info).is_some_and(|kept| kept <= budget as u64 + budget as u64 / 4)
}

pub fn simplified_warning(total: u64, kept: u64) -> String {
    format!(
        "Large model simplified to fit in memory: {total} triangles in the file, {kept} loaded (less detail, the same shapes). \
         Names, properties and positions are unchanged and the file on disk is untouched. MANAGEBIM_TRI_BUDGET=<millions of triangles> changes the limit."
    )
}

/// How many triangles each element (triangles, square root of its surface) may keep so that they fit in the budget.
pub fn element_caps(els: &[(usize, f64)], budget: usize) -> Vec<usize> {
    // at least 16 triangles (a bar with a round-ish section); 12 (a box) when even that does not fit
    let cap = |e: &(usize, f64), k: f64, least: usize| e.0.min(((e.1 * k) as usize).max(least));
    let cost = |k: f64, least: usize| -> u64 { els.iter().map(|e| cap(e, k, least) as u64).sum() };
    let least = if cost(0.0, 16) <= budget as u64 { 16 } else { 12 };
    let (mut lo, mut hi) = (0.0f64, 1e9f64);
    for _ in 0..60 {
        // the bisection is on a log scale: the useful values go from a few to thousands of triangles per metre
        let mid = if lo == 0.0 { hi * 1e-3 } else { (lo * hi).sqrt() };
        if cost(mid, least) <= budget as u64 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi < 1e-6 {
            break;
        }
    }
    els.iter().map(|e| cap(e, lo, least)).collect()
}

/// Simplifies an element to at most `cap` triangles by collapsing the edges that change its shape the least (quadric
/// error): a long pipe stays a pipe, flat faces stay flat. Each kept triangle keeps its colour. An element at or
/// under the cap is not touched.
pub fn simplify_element(e: &mut RawElement, cap: usize) {
    let n = e.tris.len();
    if n <= cap || cap == 0 {
        return;
    }
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for t in &e.tris {
        for v in t {
            lo = lo.min(*v);
            hi = hi.max(*v);
        }
    }
    let size = (hi - lo).max_element();
    if !(size.is_finite() && size > 0.0) {
        return;
    }
    // a huge mesh is first thinned on a fine grid: the edge collapse is slower
    let most = 20_000.max(cap * 8);
    let mut cells = 2048.0;
    while e.tris.len() > most && cells >= 64.0 {
        (e.tris, e.colors) = cluster_build(&e.tris, &e.colors, lo, size / cells);
        cells /= 2.0;
    }
    let (tris, colors) = collapse_edges(&e.tris, &e.colors, lo, cap);
    if tris.is_empty() {
        // everything collapsed: the bounding box (12 triangles) keeps the element visible and clashable
        let c = |x: f64, y: f64, z: f64| DVec3::new(if x == 0.0 { lo.x } else { hi.x }, if y == 0.0 { lo.y } else { hi.y }, if z == 0.0 { lo.z } else { hi.z });
        let q = [c(0., 0., 0.), c(1., 0., 0.), c(1., 1., 0.), c(0., 1., 0.), c(0., 0., 1.), c(1., 0., 1.), c(1., 1., 1.), c(0., 1., 1.)];
        let f = [[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
        let col = e.colors.first().copied().unwrap_or([200, 200, 200, 255]);
        e.tris = f.iter().map(|t| [q[t[0]], q[t[1]], q[t[2]]]).collect();
        e.colors = vec![col; 12];
    } else {
        e.tris = tris;
        e.colors = colors;
    }
}

/// FxHash: a multiply-rotate hash for the small integer keys of the clustering (SipHash was most of the time)
#[derive(Default, Clone, Copy)]
struct FxHasher(u64);

impl FxHasher {
    #[inline]
    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.add(*b as u64);
        }
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    #[inline]
    fn write_i32(&mut self, i: i32) {
        self.add(i as u32 as u64);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

type FastMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<FxHasher>>;
type FastSet<K> = std::collections::HashSet<K, std::hash::BuildHasherDefault<FxHasher>>;

fn cell_of(v: DVec3, lo: DVec3, cell: f64) -> (i32, i32, i32) {
    let q = (v - lo) / cell;
    (q.x as i32, q.y as i32, q.z as i32)
}

/// the squared distance to a set of planes (the upper triangle of the symmetric 4 x 4 matrix)
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn add_plane(&mut self, n: DVec3, d: f64, w: f64) {
        let p = [n.x, n.y, n.z, d];
        let mut k = 0;
        for i in 0..4 {
            for j in i..4 {
                self.0[k] += p[i] * p[j] * w;
                k += 1;
            }
        }
    }
    fn plus(mut self, o: &Quadric) -> Quadric {
        for (a, b) in self.0.iter_mut().zip(o.0) {
            *a += b;
        }
        self
    }
    fn error(&self, v: DVec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (v.x, v.y, v.z);
        (q[0] * x * x + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x) + q[4] * y * y + 2.0 * (q[5] * y * z + q[6] * y) + q[7] * z * z + 2.0 * q[8] * z + q[9]).max(0.0)
    }
}

/// an edge waiting to be collapsed; the cheapest first. Stale when one of its ends has changed since (`stamp`).
struct Collapse {
    cost: f64,
    a: u32,
    b: u32,
    stamp: (u32, u32),
    at: DVec3,
}

impl PartialEq for Collapse {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Collapse {}
impl PartialOrd for Collapse {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Collapse {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.cost.total_cmp(&self.cost).then(o.a.cmp(&self.a)).then(o.b.cmp(&self.b))
    }
}

/// The buffers of `collapse_edges` and `cluster_build`, kept by each thread: allocating them for every element made
/// opening a 659 M triangle model about 1.5 times slower.
#[derive(Default)]
struct MeshScratch {
    ids: FastMap<[u64; 3], u32>,
    pos: Vec<DVec3>,
    tri: Vec<[u32; 3]>,
    src: Vec<usize>,
    quad: Vec<Quadric>,
    head: Vec<u32>,
    tail: Vec<u32>,
    next: Vec<u32>,
    edges: Vec<(u32, u32, u32)>,
    alive: Vec<bool>,
    stamp: Vec<u32>,
    near: Vec<u32>,
    heap: std::collections::BinaryHeap<Collapse>,
    cells: FastMap<(i32, i32, i32), u32>,
    sum: Vec<(DVec3, u32)>,
    seen: FastSet<[u32; 3]>,
    kept: Vec<([u32; 3], usize)>,
}

thread_local! {
    static MESH: std::cell::RefCell<MeshScratch> = std::cell::RefCell::default();
}

/// `v` with `n` copies of `x`
fn refill<T: Clone>(v: &mut Vec<T>, n: usize, x: T) {
    v.clear();
    v.resize(n, x);
}

/// Quadric edge collapse down to `cap` triangles. `origin` is near the element (the precision of the quadrics).
fn collapse_edges(tris: &[[DVec3; 3]], colors: &[[u8; 4]], origin: DVec3, cap: usize) -> (Vec<[DVec3; 3]>, Vec<[u8; 4]>) {
    MESH.with(|m| collapse_edges_in(&mut m.borrow_mut(), tris, colors, origin, cap))
}

fn collapse_edges_in(m: &mut MeshScratch, tris: &[[DVec3; 3]], colors: &[[u8; 4]], origin: DVec3, cap: usize) -> (Vec<[DVec3; 3]>, Vec<[u8; 4]>) {
    let MeshScratch { ids, pos, tri, src, quad, head, tail, next, edges, alive, stamp, near, heap, .. } = m;
    // welded: the same position = the same vertex
    ids.clear();
    pos.clear();
    tri.clear();
    src.clear();
    for (ti, t) in tris.iter().enumerate() {
        let k = t.map(|v| {
            *ids.entry(v.to_array().map(f64::to_bits)).or_insert_with(|| {
                pos.push(v - origin);
                pos.len() as u32 - 1
            })
        });
        if k[0] != k[1] && k[1] != k[2] && k[0] != k[2] {
            tri.push(k);
            src.push(ti);
        }
    }
    let normal = |pos: &[DVec3], t: &[u32; 3]| (pos[t[1] as usize] - pos[t[0] as usize]).cross(pos[t[2] as usize] - pos[t[0] as usize]);
    refill(quad, pos.len(), Quadric::default());
    // the triangles around a vertex: a linked list of corners (triangle * 3 + i), joined in one step by a collapse
    const END: u32 = u32::MAX;
    refill(head, pos.len(), END);
    refill(tail, pos.len(), END);
    refill(next, tri.len() * 3, END);
    edges.clear(); // (a, b, triangle)
    for (ti, t) in tri.iter().enumerate() {
        let n = normal(pos, t);
        let (len, u) = (n.length(), n.normalize_or_zero());
        for i in 0..3 {
            quad[t[i] as usize].add_plane(u, -u.dot(pos[t[0] as usize]), len);
            let (v, corner) = (t[i] as usize, (ti * 3 + i) as u32);
            next[corner as usize] = head[v];
            if head[v] == END {
                tail[v] = corner;
            }
            head[v] = corner;
            edges.push((t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3]), ti as u32));
        }
    }
    // the open edges (a plate, a cut pipe) are held by a plane across them, otherwise the outline shrinks
    edges.sort_unstable();
    let same = |x: &(u32, u32, u32), y: &(u32, u32, u32)| (x.0, x.1) == (y.0, y.1);
    for group in edges.chunk_by(same) {
        if let &[(a, b, ti)] = group {
            let d = pos[b as usize] - pos[a as usize];
            let u = d.cross(normal(pos, &tri[ti as usize])).normalize_or_zero();
            for v in [a, b] {
                quad[v as usize].add_plane(u, -u.dot(pos[a as usize]), d.length_squared() * 10.0);
            }
        }
    }
    refill(alive, tri.len(), true);
    let mut left = tri.len();
    refill(stamp, pos.len(), 0);
    let edge = |pos: &[DVec3], quad: &[Quadric], stamp: &[u32], a: u32, b: u32| -> Collapse {
        let (a, b) = (a.min(b), a.max(b));
        let (pa, pb) = (pos[a as usize], pos[b as usize]);
        let q = quad[a as usize].plus(&quad[b as usize]);
        let (mut cost, mut at) = (f64::INFINITY, pa);
        for p in [(pa + pb) * 0.5, pa, pb] {
            let c = q.error(p);
            if c < cost {
                (cost, at) = (c, p);
            }
        }
        // between collapses that change nothing (a flat face) the shortest edge goes first
        Collapse { cost: cost + pa.distance_squared(pb) * 1e-9, a, b, stamp: (stamp[a as usize], stamp[b as usize]), at }
    };
    // the first round refuses a collapse that turns a triangle over; the second one takes what is left
    for guard in [true, false] {
        if left <= cap {
            break;
        }
        heap.clear();
        if guard {
            heap.extend(edges.chunk_by(same).map(|g| (g[0].0, g[0].1)).map(|(a, b)| edge(pos, quad, stamp, a, b)));
        } else {
            let mut all: FastSet<(u32, u32)> = FastSet::default();
            for (t, _) in tri.iter().zip(alive.iter()).filter(|x| *x.1) {
                for i in 0..3 {
                    all.insert((t[i].min(t[(i + 1) % 3]), t[i].max(t[(i + 1) % 3])));
                }
            }
            heap.extend(all.iter().map(|&(a, b)| edge(pos, quad, stamp, a, b)));
        }
        while left > cap {
            let Some(c) = heap.pop() else { break };
            let (a, b) = (c.a as usize, c.b as usize);
            if c.stamp != (stamp[a], stamp[b]) {
                continue;
            }
            let turns_over = |v: usize, other: u32| {
                let mut k = head[v];
                while k != END {
                    let ti = k as usize / 3;
                    k = next[k as usize];
                    let t = &tri[ti];
                    if !alive[ti] || t.contains(&other) {
                        continue;
                    }
                    let q = t.map(|k| if k as usize == v { c.at } else { pos[k as usize] });
                    let (n0, n1) = (normal(pos, t), (q[1] - q[0]).cross(q[2] - q[0]));
                    if n0.dot(n1) < 0.2 * n0.length() * n1.length() {
                        return true;
                    }
                }
                false
            };
            if guard && (turns_over(a, c.b) || turns_over(b, c.a)) {
                continue;
            }
            // b goes into a
            pos[a] = c.at;
            quad[a] = quad[a].plus(&quad[b]);
            let mut k = head[b];
            while k != END {
                let ti = k as usize / 3;
                if alive[ti] && tri[ti].contains(&c.a) {
                    alive[ti] = false;
                    left -= 1;
                }
                tri[ti][k as usize % 3] = c.a;
                k = next[k as usize];
            }
            if head[b] != END {
                if head[a] == END {
                    head[a] = head[b];
                } else {
                    next[tail[a] as usize] = head[b];
                }
                tail[a] = tail[b];
                head[b] = END;
            }
            // the neighbours, and the dead triangles out of the list
            near.clear();
            let (mut k, mut last) = (head[a], END);
            while k != END {
                let ti = k as usize / 3;
                let following = next[k as usize];
                if alive[ti] {
                    near.extend(tri[ti].iter().filter(|&&v| v != c.a));
                    last = k;
                } else if last == END {
                    head[a] = following;
                } else {
                    next[last as usize] = following;
                }
                k = following;
            }
            tail[a] = last;
            stamp[a] += 1;
            stamp[b] += 1;
            near.sort_unstable();
            near.dedup();
            for &k in near.iter() {
                heap.push(edge(pos, quad, stamp, c.a, k));
            }
        }
    }
    let mut t2 = Vec::with_capacity(left);
    let mut c2 = Vec::with_capacity(left);
    for (i, t) in tri.iter().enumerate().filter(|(i, _)| alive[*i]) {
        t2.push(t.map(|k| pos[k as usize] + origin));
        c2.push(colors.get(src[i]).copied().unwrap_or([200, 200, 200, 255]));
    }
    (t2, c2)
}

fn cluster_build(tris: &[[DVec3; 3]], colors: &[[u8; 4]], lo: DVec3, cell: f64) -> (Vec<[DVec3; 3]>, Vec<[u8; 4]>) {
    MESH.with(|m| cluster_build_in(&mut m.borrow_mut(), tris, colors, lo, cell))
}

fn cluster_build_in(m: &mut MeshScratch, tris: &[[DVec3; 3]], colors: &[[u8; 4]], lo: DVec3, cell: f64) -> (Vec<[DVec3; 3]>, Vec<[u8; 4]>) {
    let MeshScratch { cells: ids, sum, seen, kept: out, .. } = m;
    ids.clear();
    sum.clear();
    seen.clear();
    out.clear();
    for (ti, t) in tris.iter().enumerate() {
        let mut k = [0u32; 3];
        for (i, v) in t.iter().enumerate() {
            let id = match ids.get(&cell_of(*v, lo, cell)) {
                Some(&id) => id,
                None => {
                    let id = sum.len() as u32;
                    ids.insert(cell_of(*v, lo, cell), id);
                    sum.push((DVec3::ZERO, 0));
                    id
                }
            };
            sum[id as usize].0 += *v;
            sum[id as usize].1 += 1;
            k[i] = id;
        }
        if k[0] != k[1] && k[1] != k[2] && k[0] != k[2] {
            let mut sorted = k;
            sorted.sort_unstable();
            if seen.insert(sorted) {
                out.push((k, ti)); // the winding and the colour of the first source triangle
            }
        }
    }
    let pos: Vec<DVec3> = sum.iter().map(|(s, c)| *s / (*c).max(1) as f64).collect();
    let mut t2 = Vec::with_capacity(out.len());
    let mut c2 = Vec::with_capacity(out.len());
    for &(k, ti) in out.iter() {
        t2.push([pos[k[0] as usize], pos[k[1] as usize], pos[k[2] as usize]]);
        c2.push(colors.get(ti).copied().unwrap_or([200, 200, 200, 255]));
    }
    (t2, c2)
}

/// v2 from Rust (the same structure as the Navisworks add-in) - used in tests and for very large models.
pub fn encode_v2(raw: &RawModel, chunk_elements: usize) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    let chunk = |out: &mut Vec<u8>, kind: u8, data: &[u8]| {
        let comp = miniz_oxide::deflate::compress_to_vec(data, 1);
        out.push(kind);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(comp.len() as u32).to_le_bytes());
        out.extend_from_slice(&comp);
    };
    let mut st = Strings { map: HashMap::new(), list: Vec::new() };
    let mut written = 0usize;
    let flush_strings = |out: &mut Vec<u8>, st: &Strings, written: &mut usize| {
        if *written == st.list.len() {
            return;
        }
        let mut w = W { buf: Vec::new() };
        w.u((st.list.len() - *written) as u64);
        for s in &st.list[*written..] {
            w.u(s.len() as u64);
            w.buf.extend_from_slice(s.as_bytes());
        }
        chunk(out, 1, &w.buf);
        *written = st.list.len();
    };
    let mut sc = ElemScratch::default();
    for part in raw.elements.chunks(chunk_elements.max(1)) {
        let mut w = W { buf: Vec::new() };
        w.u(part.len() as u64);
        for e in part {
            write_element(&mut w, &mut st, e, &mut sc);
        }
        // the new strings before the elements that use them
        flush_strings(&mut out, &st, &mut written);
        chunk(&mut out, 2, &w.buf);
    }
    let mut w = W { buf: Vec::new() };
    let ids: Vec<(u32, u32)> = raw.info.iter().map(|(k, v)| (st.id(k), st.id(v))).collect();
    let wids: Vec<u32> = raw.warnings.iter().map(|x| st.id(x)).collect();
    flush_strings(&mut out, &st, &mut written);
    w.u(ids.len() as u64);
    for (a, b) in ids {
        w.u(a as u64);
        w.u(b as u64);
    }
    w.u(wids.len() as u64);
    for a in wids {
        w.u(a as u64);
    }
    chunk(&mut out, 3, &w.buf);
    chunk(&mut out, 0, &[]);
    out
}

pub fn decode(data: &[u8]) -> Result<RawModel, String> {
    decode_budget(data, None)
}

/// `decode` with a triangle budget: for a chunked (v2) file bigger than the budget every element gets a cap and the
/// ones above it are simplified while they are read, so the whole model is never in memory. Other layouts: full detail.
pub fn decode_budget(data: &[u8], budget: Option<usize>) -> Result<RawModel, String> {
    // The MBXT trailer (stamp + drawing lines) sits after the compressed model. Strip it before
    // LZ4/DEFLATE: a block decoder would otherwise read those bytes as more compressed data.
    let data = xt_strip(data);
    if data.len() < 8 || &data[0..4] != MAGIC {
        return Err("Not a ManageBIM cache file (.bimc).".into());
    }
    let ver = u16::from_le_bytes([data[4], data[5]]);
    if ver > MAX_READ_VERSION {
        return Err(format!("This .bimc was written by a newer ManageBIM (format v{ver})."));
    }
    let flags = u16::from_le_bytes([data[6], data[7]]);
    if ver == 2 {
        if flags & 0xff != 2 {
            return Err(format!("Unknown .bimc v2 layout ({flags})"));
        }
        return decode_v2(&data[8..], budget);
    }
    let payload = match flags & 0xff {
        0 => {
            // the declared size comes from the file: LZ4 does not compress more than ~255:1, otherwise the header is corrupt
            // (otherwise up to 4 GB would be allocated before finding out that the file is broken)
            if data.len() < 12 {
                return Err("Corrupt .bimc header".into());
            }
            let size = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
            if size > (data.len() - 12).saturating_mul(255).saturating_add(4096) {
                return Err("Corrupt .bimc (declared size does not match the file)".into());
            }
            lz4_flex::decompress_size_prepended(&data[8..]).map_err(|e| format!("Corrupt .bimc: {e}"))?
        }
        1 => {
            if data.len() < 12 {
                return Err("Corrupt .bimc header".into());
            }
            let size = u32::from_le_bytes([data[8], data[9], data[10], data[11]]) as usize;
            let out = miniz_oxide::inflate::decompress_to_vec_with_limit(&data[12..], size.max(1)).map_err(|e| format!("Corrupt .bimc (deflate): {e:?}"))?;
            out
        }
        c => return Err(format!("Unknown .bimc compression ({c})")),
    };
    let mut r = R { b: &payload, p: 0 };
    let ns = r.n(payload.len())?;
    let mut strs: Vec<crate::model::Txt> = Vec::with_capacity(ns);
    for _ in 0..ns {
        let l = r.n(payload.len())?;
        let s = payload.get(r.p..r.p + l).ok_or("Corrupt string table")?;
        strs.push(String::from_utf8_lossy(s).into());
        r.p += l;
    }
    let s = |i: u64| -> Result<String, String> { strs.get(i as usize).map(|x| x.to_string()).ok_or_else(|| "Bad string index".to_string()) };
    let lim = payload.len();
    let ni = r.n(lim)?;
    let mut info = Vec::with_capacity(ni);
    for _ in 0..ni {
        let k = s(r.u()?)?;
        let v = s(r.u()?)?;
        info.push((k, v));
    }
    let nw = r.n(lim)?;
    let mut warnings = Vec::with_capacity(nw);
    for _ in 0..nw {
        warnings.push(s(r.u()?)?);
    }
    let ne = r.n(lim)?;
    let mut elements = Vec::with_capacity(ne);
    let mut verts: Vec<DVec3> = Vec::new();
    // v3: the shared geometries (quantised integers), in order of appearance
    let mut shared: Vec<(Vec<[i64; 3]>, Vec<u32>)> = Vec::new();
    for _ in 0..ne {
        if ver >= 3 {
            elements.push(read_element_v3(&mut r, &strs, lim, &mut shared)?);
        } else {
            elements.push(read_element(&mut r, &strs, lim, &mut verts)?);
        }
    }
    Ok(RawModel { lines: None, elements, info, warnings })
}

/// Same payload, DEFLATE-compressed (flags = 1). Used to test the .NET writer format.
pub fn encode_deflate(raw: &RawModel) -> Vec<u8> {
    let lz = encode(raw);
    let payload = lz4_flex::decompress_size_prepended(&lz[8..]).expect("own data");
    let comp = miniz_oxide::deflate::compress_to_vec(&payload, 6);
    let mut out = Vec::with_capacity(comp.len() + 12);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&comp);
    out
}

pub fn write(raw: &RawModel, path: &str) -> Result<usize, String> {
    // a cache that sits next to its source is stamped from the source as it is now (`cache_status` checks it)
    let stamp = source_of_cache(path).and_then(|src| source_stamp(&src));
    write_stamped(raw, path, stamp)
}

/// Writes the cache and keeps `stamp` (the source's size and date before it was read): a source changed while the
/// model was loading then does not match the cache, so the next open reads the new file instead of the old cache.
pub fn write_stamped(raw: &RawModel, path: &str, stamp: Option<(u64, u64)>) -> Result<usize, String> {
    let bytes = encode(raw);
    // write_lines() is called before this: keep its block from the previous trailer so the
    // drawing's lines and texts are not lost when the model file is rewritten.
    let mut blocks: Vec<(u8, Vec<u8>)> = xt_read(path)
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, _)| *k == XT_LINES)
        .collect();
    if let Some((size, mtime)) = stamp {
        let mut b = Vec::with_capacity(META_LEN);
        b.extend_from_slice(META_MAGIC);
        b.push(META_VERSION);
        b.extend_from_slice(&[0, 0, 0]);
        // the reader version is per format, so one format's bump does not invalidate the caches of others
        let src = source_of_cache(path).unwrap_or_else(|| path.to_string());
        b.extend_from_slice(&reader_version(&src).to_le_bytes());
        b.extend_from_slice(&size.to_le_bytes());
        b.extend_from_slice(&mtime.to_le_bytes());
        blocks.push((XT_STAMP, b));
    }
    let full = xt_append(bytes.clone(), &blocks);
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, &full).map_err(|e| format!("Cannot write {path}: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("Cannot write {path}: {e}"))?;
    Ok(bytes.len())
}

pub fn read(path: &str) -> Result<RawModel, String> {
    let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    // A file under 120 MB holds at most ~50 M triangles: it is never simplified. MANAGEBIM_TRI_BUDGET (millions of
    // triangles) forces a budget on any chunked (v2) file - for tests and for people who want a lighter model.
    let forced = std::env::var("MANAGEBIM_TRI_BUDGET").is_ok();
    let budget = (len > 120 << 20 || forced).then(triangle_budget);
    read_budget(path, budget)
}

/// Like `read`, with an explicit triangle budget (None = full detail).
pub fn read_budget(path: &str, budget: Option<usize>) -> Result<RawModel, String> {
    let data = std::fs::read(path).map_err(|e| format!("Cannot read file: {e}"))?;
    decode_budget(&data, budget)
}

/// How many triangles ManageBIM can hold: a triangle costs about 120 bytes (the model, its index and the graphics
/// card copy), at most 45 % of the free memory is used, between 4 and 60 million triangles.
/// MANAGEBIM_TRI_BUDGET=<millions> overrides it.
pub fn triangle_budget() -> usize {
    if let Some(m) = std::env::var("MANAGEBIM_TRI_BUDGET").ok().and_then(|v| v.trim().parse::<f64>().ok()) {
        return ((m * 1e6) as usize).max(1_000);
    }
    match crate::app::available_memory() {
        Some(free) => ((free as f64 * 0.45 / 120.0) as usize).clamp(4_000_000, 60_000_000),
        None => 30_000_000,
    }
}

/// Cache path next to a source model: `model.ifc` -> `model.ifc.bimc`
pub fn cache_path(src: &str) -> String {
    // drawings: a cache of their own name (the old ones, written before the lines were kept, are not used) and the
    // lines / texts next to it (`write_lines`); Revit: the built-in reader replaced the Navisworks conversion, and an
    // old cache may hold the glTF fallback (no element types / levels), so it is written under a new name too
    let low = src.to_ascii_lowercase();
    if low.ends_with(".dwg") || low.ends_with(".dxf") || low.ends_with(".rvt") {
        format!("{src}.v2.bimc")
    } else {
        format!("{src}.bimc")
    }
}

/// The lines and texts of a drawing next to its cache (`<cache>.lines`): the .bimc format has no place for them.
/// Format: "MBLN1", then counts and the values little-endian (f64 coordinates, u8 colours, u32 groups, UTF-8 texts).
pub fn write_lines(l: &crate::model::RawLines, cache: &str) -> Result<(), String> {
    let mut b: Vec<u8> = b"MBLN1".to_vec();
    let u32le = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    let f64le = |b: &mut Vec<u8>, v: f64| b.extend_from_slice(&v.to_le_bytes());
    u32le(&mut b, l.segs.len() as u32);
    for (s, c) in l.segs.iter().zip(l.col.iter().chain(std::iter::repeat(&[200, 200, 200, 255]))) {
        for p in s {
            f64le(&mut b, p.x);
            f64le(&mut b, p.y);
            f64le(&mut b, p.z);
        }
        b.extend_from_slice(c);
    }
    u32le(&mut b, l.groups.len() as u32);
    for g in &l.groups {
        u32le(&mut b, g.0);
        u32le(&mut b, g.1);
        u32le(&mut b, g.2);
    }
    u32le(&mut b, l.texts.len() as u32);
    for t in &l.texts {
        f64le(&mut b, t.pos.x);
        f64le(&mut b, t.pos.y);
        f64le(&mut b, t.pos.z);
        f64le(&mut b, t.height);
        f64le(&mut b, t.rot);
        u32le(&mut b, t.elem);
        b.extend_from_slice(&t.col);
        u32le(&mut b, t.text.len() as u32);
        b.extend_from_slice(t.text.as_bytes());
    }
    // kept inside the .bimc trailer: no extra file next to the source. If the cache does not exist
    // yet (standalone use / older callers), fall back to the old sidecar, which read_lines also finds.
    if !std::path::Path::new(cache).is_file() {
        let path = format!("{cache}.lines");
        let tmp = format!("{path}.tmp");
        std::fs::write(&tmp, &b).map_err(|e| e.to_string())?;
        return std::fs::rename(&tmp, &path).map_err(|e| e.to_string());
    }
    xt_put(cache, XT_LINES, b)
}

/// The lines written by `write_lines`; None when there are none or the file is damaged.
pub fn read_lines(cache: &str) -> Option<crate::model::RawLines> {
    struct Cur<'a>(&'a [u8], usize);
    impl Cur<'_> {
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let s = self.0.get(self.1..self.1 + n)?;
            self.1 += n;
            Some(s)
        }
        fn u32(&mut self) -> Option<u32> {
            Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn f64(&mut self) -> Option<f64> {
            Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn p(&mut self) -> Option<DVec3> {
            Some(DVec3::new(self.f64()?, self.f64()?, self.f64()?))
        }
        fn rgba(&mut self) -> Option<[u8; 4]> {
            let c = self.take(4)?;
            Some([c[0], c[1], c[2], c[3]])
        }
    }
    // an old sidecar (if present) takes precedence; otherwise the lines are in the trailer
    let b = std::fs::read(format!("{cache}.lines")).ok()
        .or_else(|| xt_read(cache).and_then(|blocks| blocks.into_iter().find(|(k, _)| *k == XT_LINES).map(|(_, b)| b)))?;
    if !b.starts_with(b"MBLN1") {
        return None;
    }
    let mut c = Cur(&b, 5);
    let mut l = crate::model::RawLines::default();
    // a damaged count cannot ask for more than the file holds
    let n = c.u32()? as usize;
    if n > b.len() / 52 + 1 {
        return None;
    }
    for _ in 0..n {
        l.segs.push([c.p()?, c.p()?]);
        l.col.push(c.rgba()?);
    }
    let g = c.u32()? as usize;
    if g > b.len() / 12 + 1 {
        return None;
    }
    for _ in 0..g {
        l.groups.push((c.u32()?, c.u32()?, c.u32()?));
    }
    let t = c.u32()? as usize;
    if t > b.len() / 48 + 1 {
        return None;
    }
    for _ in 0..t {
        let pos = c.p()?;
        let (height, rot) = (c.f64()?, c.f64()?);
        let elem = c.u32()?;
        let col = c.rgba()?;
        let len = c.u32()? as usize;
        let text = String::from_utf8_lossy(c.take(len)?).into_owned();
        l.texts.push(crate::model::RawText3 { pos, height, rot, text, elem, col });
    }
    Some(l)
}

// ------------------------------------------------------------------ single-file extras (MBXT trailer)
// The stamp and the drawing lines used to be written as `<cache>.meta` / `<cache>.lines` next to the
// source file. They now live in a trailer appended to the .bimc itself, so opening a model leaves
// exactly ONE cache file next to it. Old readers ignore the trailer; this reader also accepts the
// old sidecar files, so existing caches keep working.

const XT_MAGIC: &[u8; 4] = b"MBXT";
const XT_STAMP: u8 = 1;
const XT_LINES: u8 = 2;

/// The model bytes without a trailing MBXT block.
fn xt_strip(data: &[u8]) -> &[u8] {
    if data.len() < 12 || &data[data.len() - 4..] != XT_MAGIC {
        return data;
    }
    let Ok(len) = <[u8; 4]>::try_from(&data[data.len() - 8..data.len() - 4]) else {
        return data;
    };
    let len = u32::from_le_bytes(len) as usize;
    if len > data.len() - 12 {
        return data;
    }
    &data[..data.len() - 12 - len]
}

/// Reads the blocks of the MBXT trailer at the end of a .bimc (None when there is none).
fn xt_read(path: &str) -> Option<Vec<(u8, Vec<u8>)>> {
    let d = std::fs::read(path).ok()?;
    // ... | u32 body_len | body | u32 body_len | "MBXT"
    if d.len() < 12 || &d[d.len() - 4..] != XT_MAGIC {
        return None;
    }
    let len = u32::from_le_bytes(d[d.len() - 8..d.len() - 4].try_into().ok()?) as usize;
    if len > d.len() - 12 {
        return None;
    }
    let body = &d[d.len() - 8 - len..d.len() - 8];
    let mut out = Vec::new();
    let mut i = 0;
    while i + 5 <= body.len() {
        let kind = body[i];
        let n = u32::from_le_bytes(body[i + 1..i + 5].try_into().ok()?) as usize;
        i += 5;
        if n > body.len() - i {
            return None;
        }
        out.push((kind, body[i..i + n].to_vec()));
        i += n;
    }
    Some(out)
}

/// Appends an MBXT trailer with `blocks` to raw model bytes.
fn xt_append(mut d: Vec<u8>, blocks: &[(u8, Vec<u8>)]) -> Vec<u8> {
    if d.len() >= 12 && &d[d.len() - 4..] == XT_MAGIC {
        let len = u32::from_le_bytes(d[d.len() - 8..d.len() - 4].try_into().unwrap_or([0; 4])) as usize;
        if len <= d.len() - 12 {
            d.truncate(d.len() - 12 - len);
        }
    }
    let mut body = Vec::new();
    for (kind, data) in blocks {
        body.push(*kind);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
    }
    d.extend_from_slice(&(body.len() as u32).to_le_bytes());
    d.extend_from_slice(&body);
    d.extend_from_slice(&(body.len() as u32).to_le_bytes());
    d.extend_from_slice(XT_MAGIC);
    d
}

/// Replaces the MBXT trailer of a .bimc with `blocks` (keeping the model bytes unchanged).
fn xt_write(path: &str, blocks: &[(u8, Vec<u8>)]) -> Result<(), String> {
    let d = xt_append(std::fs::read(path).map_err(|e| e.to_string())?, blocks);
    let tmp = format!("{path}.tmp");
    std::fs::write(&tmp, &d).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Puts one block into the trailer, replacing any previous block of the same kind.
fn xt_put(path: &str, kind: u8, data: Vec<u8>) -> Result<(), String> {
    let mut blocks = xt_read(path).unwrap_or_default();
    blocks.retain(|(k, _)| *k != kind);
    blocks.push((kind, data));
    xt_write(path, &blocks)
}

// ------------------------------------------------------------------ cache stamp

/// The stamp written next to a cache (`<cache>.meta`): which reader wrote it and the source it was made from.
const META_MAGIC: &[u8; 4] = b"MBMC";
const META_VERSION: u8 = 1;
const META_LEN: usize = 28;

#[derive(Debug, Clone, Copy)]
struct CacheMeta {
    reader: u32,
    size: u64,
    mtime: u64,
}

/// Size and modification time of a file, in nanoseconds since 1970 (the same pair is kept in the stamp).
pub(crate) fn source_stamp(path: &str) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64;
    Some((m.len(), t))
}

/// Writes the stamp next to a cache: the reader version and the source file's size and date at the time of writing.
pub fn write_meta(cache: &str, src: &str) -> Result<(), String> {
    let (size, mtime) = source_stamp(src).ok_or_else(|| format!("Cannot read {src}"))?;
    write_meta_stamp(cache, src, size, mtime)
}

fn write_meta_stamp(cache: &str, src: &str, size: u64, mtime: u64) -> Result<(), String> {
    let mut b = Vec::with_capacity(META_LEN);
    b.extend_from_slice(META_MAGIC);
    b.push(META_VERSION);
    b.extend_from_slice(&[0, 0, 0]); // reserved (flags + spare)
    b.extend_from_slice(&reader_version(src).to_le_bytes());
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&mtime.to_le_bytes());
    // kept inside the .bimc trailer: no extra file next to the source
    xt_put(cache, XT_STAMP, b)
}

/// The stamp in a cache's MBXT trailer (or the old .meta sidecar); None when damaged.
fn read_meta(cache: &str) -> Option<CacheMeta> {
    // an old sidecar (if present) takes precedence; otherwise the stamp is in the trailer
    let b = std::fs::read(format!("{cache}.meta")).ok()
        .or_else(|| xt_read(cache).and_then(|blocks| blocks.into_iter().find(|(k, _)| *k == XT_STAMP).map(|(_, b)| b)))?;
    if b.len() < META_LEN || &b[0..4] != META_MAGIC || b[4] != META_VERSION {
        return None;
    }
    Some(CacheMeta {
        reader: u32::from_le_bytes(b[8..12].try_into().ok()?),
        size: u64::from_le_bytes(b[12..20].try_into().ok()?),
        mtime: u64::from_le_bytes(b[20..28].try_into().ok()?),
    })
}

/// The source a cache sits next to: `model.ifc.bimc` -> `model.ifc`, `plan.dwg.v2.bimc` -> `plan.dwg`. None when
/// the source is not there (a cache exported and copied to another folder).
pub fn source_of_cache(cache: &str) -> Option<String> {
    let low = cache.to_ascii_lowercase();
    let cut = if low.ends_with(".v2.bimc") {
        8
    } else if low.ends_with(".bimc") {
        5
    } else {
        return None;
    };
    let src = &cache[..cache.len() - cut];
    std::path::Path::new(src).is_file().then(|| src.to_string())
}

/// The state of the cache next to a source file - what `fresh_cache` decides from, and what the Models panel shows.
#[derive(Debug, Clone)]
pub struct CacheStatus {
    /// `<source>.bimc` (`.v2.bimc` for drawings and Revit)
    pub path: String,
    pub exists: bool,
    /// the cache can be opened instead of the source
    pub fresh: bool,
    /// why an existing cache is not used (None when fresh)
    pub reason: Option<String>,
    /// the reader version stamped next to the cache (None = no stamp)
    pub reader: Option<u32>,
}

/// Checks the cache next to a source: it is used only when it exists, is not empty, was written by this reader
/// (`READER_VERSION`) and was made from exactly this source (same size and date). The date alone is not enough: a
/// cache left behind by an older reader is often newer than the source, and opening it showed a stale model.
pub fn cache_status(src: &str) -> CacheStatus {
    let path = cache_path(src);
    let mut st = CacheStatus { path: path.clone(), exists: false, fresh: false, reason: Some("no cache yet".into()), reader: None };
    let Ok(cm) = std::fs::metadata(&path) else {
        return st;
    };
    st.exists = true;
    if cm.len() == 0 {
        st.reason = Some("empty (the write was interrupted)".into());
        return st;
    }
    let Some((size, mtime)) = source_stamp(src) else {
        st.reason = Some("the source file cannot be read".into());
        return st;
    };
    let Some(meta) = read_meta(&path) else {
        st.reason = Some("outdated (no reader stamp: written by an older release)".into());
        return st;
    };
    st.reader = Some(meta.reader);
    let expected = reader_version(src);
    if meta.reader != expected {
        st.reason = Some(format!("outdated (written by reader v{}, this release reads with v{expected})", meta.reader));
    } else if meta.size != size {
        st.reason = Some(format!("outdated (the model changed: {} -> {} bytes)", meta.size, size));
    } else if meta.mtime != mtime {
        st.reason = Some("outdated (the model changed since the cache was written)".into());
    } else {
        st.fresh = true;
        st.reason = None;
    }
    st
}

/// Returns the cache path if it exists and can be opened instead of the source (see `cache_status`).
pub fn fresh_cache(src: &str) -> Option<String> {
    let st = cache_status(src);
    st.fresh.then_some(st.path)
}

/// Deletes the cache, its stamp and the drawing lines next to a source, so the next load rebuilds them. Returns
/// whether anything was deleted.
pub fn remove_cache(src: &str) -> Result<bool, String> {
    let c = cache_path(src);
    let mut any = false;
    for p in [c.clone(), format!("{c}.meta"), format!("{c}.lines")] {
        match std::fs::remove_file(&p) {
            Ok(()) => any = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Cannot delete {p}: {e}")),
        }
    }
    Ok(any)
}

/// Rebuild an exportable model from a loaded one (world coordinates).
pub fn from_model(m: &Model, origin: DVec3) -> RawModel {
    let elements = m
        .elements
        .iter()
        .map(|e| {
            let t = m.tris(e);
            let tris = t.as_chunks::<3>().0.iter().map(|c| [c[0].as_dvec3() + origin, c[1].as_dvec3() + origin, c[2].as_dvec3() + origin]).collect();
            let colors = m.tri_color[e.tri_start as usize..(e.tri_start + e.tri_count) as usize].to_vec();
            RawElement {
                name: e.name.clone(),
                ifc_type: e.ifc_type.clone(),
                guid: e.guid.clone(),
                storey: e.storey.clone(),
                props: e.props.clone(),
                tris,
                colors,
                default_hidden: e.default_hidden,
            }
        })
        .collect();
    RawModel { lines: None, elements, info: m.info.clone(), warnings: m.warnings.clone() }
}

#[cfg(test)]
mod overflow_tests {
    use super::*;

    fn element_bytes(vertex_deltas: &[i64], tri_deltas: &[i64], nt: u64) -> Vec<u8> {
        let mut w = W { buf: Vec::new() };
        for _ in 0..4 {
            w.u(0); // name, type, guid, storey = string 0
        }
        w.u(0); // default_hidden
        w.u(0); // no properties
        w.u((vertex_deltas.len() / 3) as u64);
        w.u(nt);
        for d in vertex_deltas.iter().chain(tri_deltas) {
            w.i(*d);
        }
        w.u(0); // no colour runs
        w.buf
    }

    fn read(bytes: &[u8]) -> Result<RawElement, String> {
        read_element(&mut R { b: bytes, p: 0 }, &["a".into()], 100, &mut Vec::new())
    }

    /// Found by cargo-fuzz: the delta coding added the deltas unchecked ("attempt to add with overflow").
    #[test]
    fn corrupt_vertex_deltas_are_an_error_not_an_overflow() {
        let b = element_bytes(&[i64::MAX, 0, 0, i64::MAX, 0, 0], &[], 0);
        assert!(matches!(read(&b), Err(e) if e.contains("Bad vertex delta")));
    }

    #[test]
    fn corrupt_triangle_deltas_are_an_error_not_an_overflow() {
        let b = element_bytes(&[0, 0, 0], &[i64::MAX, i64::MAX, 0], 1);
        assert!(matches!(read(&b), Err(e) if e.contains("Bad triangle index")));
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    /// a UV sphere with about `n` triangles
    fn sphere(n: usize, r: f64, at: DVec3) -> Vec<[DVec3; 3]> {
        let seg = ((n as f64 / 2.0).sqrt().ceil() as usize).max(3);
        let p = |i: usize, j: usize| {
            let (a, b) = (std::f64::consts::PI * i as f64 / seg as f64, std::f64::consts::TAU * j as f64 / seg as f64);
            at + DVec3::new(r * a.sin() * b.cos(), r * a.sin() * b.sin(), r * a.cos())
        };
        let mut t = Vec::new();
        for i in 0..seg {
            for j in 0..seg {
                t.push([p(i, j), p(i + 1, j), p(i, j + 1)]);
                t.push([p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        t
    }

    fn el(name: &str, tris: Vec<[DVec3; 3]>, grey: u8) -> RawElement {
        let n = tris.len();
        RawElement { name: name.into(), ifc_type: "IfcPipeFitting".into(), guid: format!("g-{name}"), storey: "L1".into(), props: vec![Prop { group: "G".into(), name: "N".into(), value: name.into() }], tris, colors: vec![[grey, grey, grey, 255]; n], default_hidden: false }
    }

    fn model() -> RawModel {
        let mut elements = vec![el("big", sphere(20_000, 1.0, DVec3::ZERO), 10), el("big2", sphere(8_000, 0.5, DVec3::new(5.0, 0.0, 0.0)), 20)];
        for i in 0..200 {
            elements.push(el(&format!("small{i}"), sphere(40, 0.02, DVec3::new(i as f64 * 0.1, 3.0, 0.0)), 30));
        }
        RawModel { lines: None, elements, info: vec![], warnings: vec![] }
    }

    fn total(m: &RawModel) -> usize {
        m.elements.iter().map(|e| e.tris.len()).sum()
    }

    #[test]
    fn a_model_over_the_budget_is_simplified_while_it_is_read() {
        let raw = model();
        let full = total(&raw);
        let bytes = encode_v2(&raw, 50);
        // the budget is half of the model: the 200 small elements (10 000 triangles) stay whole, the two big ones are cut
        let budget = full / 2;
        let m = decode_budget(&bytes, Some(budget)).unwrap();
        assert_eq!(m.elements.len(), raw.elements.len(), "every element stays");
        assert!(total(&m) <= budget, "{} <= {budget}", total(&m));
        assert!(total(&m) > budget / 3, "the budget is used, not far undershot: {}", total(&m));
        assert!(m.info.iter().any(|(k, _)| k == "Simplified"));
        assert!(m.warnings.iter().any(|w| w.contains("simplified to fit in memory")));
        // names, GUIDs, levels and properties are exactly the original ones
        for (a, b) in raw.elements.iter().zip(&m.elements) {
            assert_eq!((&a.name, &a.guid, &a.storey, &a.ifc_type), (&b.name, &b.guid, &b.storey, &b.ifc_type));
            assert_eq!(a.props.len(), b.props.len());
            assert_eq!(b.tris.len(), b.colors.len(), "a colour for every triangle");
        }
        // the small elements are below the cap: untouched
        assert_eq!(m.elements[10].tris.len(), raw.elements[10].tris.len());
        // the big ones are reduced and still have the shape (the bounding box is about the same)
        let bb = |e: &RawElement| {
            let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
            for t in &e.tris {
                for v in t {
                    assert!(v.is_finite());
                    lo = lo.min(*v);
                    hi = hi.max(*v);
                }
            }
            (lo, hi)
        };
        assert!(m.elements[0].tris.len() < raw.elements[0].tris.len() / 2);
        let (l0, h0) = bb(&raw.elements[0]);
        let (l1, h1) = bb(&m.elements[0]);
        assert!((h1 - l1).length() > (h0 - l0).length() * 0.7 && (h1 - l1).length() < (h0 - l0).length() * 1.1, "{:?} vs {:?}", h1 - l1, h0 - l0);
        // the colour of the simplified element is its own
        assert!(m.elements[0].colors.iter().all(|c| c[0] == 10));
    }

    #[test]
    fn a_model_that_fits_the_budget_is_read_in_full() {
        let raw = model();
        let bytes = encode_v2(&raw, 50);
        let m = decode_budget(&bytes, Some(total(&raw))).unwrap();
        assert_eq!(total(&m), total(&raw));
        assert!(m.info.iter().all(|(k, _)| k != "Simplified"));
        // and no budget at all
        assert_eq!(total(&decode(&bytes).unwrap()), total(&raw));
    }

    #[test]
    fn a_long_thin_pipe_stays_a_pipe() {
        // 10 m long, 5 cm radius, not along an axis; the grid simplification flattened it to nothing
        let dir = DVec3::new(1.0, 0.7, 0.3).normalize();
        let (u, w) = (dir.any_orthonormal_pair().0, dir.any_orthonormal_pair().1);
        let p = |i: usize, j: usize| {
            let a = std::f64::consts::TAU * (j % 32) as f64 / 32.0;
            dir * (10.0 * i as f64 / 30.0) + (u * a.cos() + w * a.sin()) * 0.05
        };
        let mut t = Vec::new();
        for i in 0..30 {
            for j in 0..32 {
                t.push([p(i, j), p(i + 1, j), p(i, j + 1)]);
                t.push([p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        let area = |t: &[[DVec3; 3]]| t.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5).sum::<f64>();
        let full = area(&t);
        let mut e = el("pipe", t, 7);
        simplify_element(&mut e, 37);
        assert!(e.tris.len() <= 37 && e.tris.len() == e.colors.len());
        assert!(area(&e.tris) > full * 0.7, "{} of {full}", area(&e.tris));
        for v in e.tris.iter().flatten() {
            let along = v.dot(dir);
            assert!((-0.1..10.1).contains(&along) && (*v - dir * along).length() < 0.08, "{v:?}");
        }
        assert!(e.tris.iter().flatten().any(|v| v.dot(dir) < 0.5) && e.tris.iter().flatten().any(|v| v.dot(dir) > 9.5));
    }

    #[test]
    fn a_big_element_keeps_more_detail_than_a_small_one() {
        let elements = vec![el("machine", sphere(20_000, 2.0, DVec3::ZERO), 1), el("bolt", sphere(20_000, 0.02, DVec3::new(9.0, 0.0, 0.0)), 2)];
        let bytes = encode_v2(&RawModel { lines: None, elements, info: vec![], warnings: vec![] }, 50);
        let m = decode_budget(&bytes, Some(8_000)).unwrap();
        assert!(m.elements[0].tris.len() > 20 * m.elements[1].tris.len() && m.elements[1].tris.len() >= 12);
    }

    #[test]
    fn simplify_never_empties_an_element() {
        // a flat strip of tiny triangles collapses into one cell: the bounding box takes its place
        let mut e = el("flat", (0..500).map(|i| { let x = i as f64 * 1e-9; [DVec3::new(x, 0.0, 0.0), DVec3::new(x + 1e-9, 0.0, 0.0), DVec3::new(x, 1e-9, 0.0)] }).collect(), 5);
        simplify_element(&mut e, 12);
        assert!(!e.tris.is_empty() && e.tris.len() <= 12);
        assert_eq!(e.tris.len(), e.colors.len());
    }
}

#[cfg(test)]
mod reader_version_tests {
    use super::{cache_path, cache_status, reader_version, write, write_lines};

    /// the version written is the version expected: a cache written next to its source is fresh at once, for the
    /// bumped formats (with the drawing lines added after the model) and for the others
    #[test]
    fn a_freshly_written_cache_is_fresh_for_every_format() {
        let dir = std::env::temp_dir().join(format!("mb_rv_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["plan.dwg", "model.rvt", "model.ifc", "coord.nwd"] {
            let src = dir.join(name).to_string_lossy().to_string();
            std::fs::write(&src, b"source").unwrap();
            let cache = cache_path(&src);
            let raw = crate::model::RawModel { elements: Vec::new(), info: Vec::new(), warnings: Vec::new(), lines: None };
            write(&raw, &cache).unwrap();
            write_lines(&Default::default(), &cache).unwrap();
            let st = cache_status(&src);
            assert!(st.fresh, "{name}: {:?}", st.reason);
            assert_eq!(st.reader, Some(reader_version(&src)), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_formats_whose_reader_changed_get_a_bump() {
        for f in ["model.ifc", "model.IFC", "project.ifczip", "building.rvt", "plan.dwg", "plan.DXF"] {
            assert_eq!(reader_version(f), 3, "{f}");
        }
        // NWD / NWC conversions take up to an hour; they must NOT rebuild after the IFC bump
        for f in ["coord.nwd", "model.nwc", "clash.nwf", "scan.e57", "cache.bimc", "export.glb"] {
            assert_eq!(reader_version(f), 1, "{f}");
        }
    }
}
