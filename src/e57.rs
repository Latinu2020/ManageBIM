//! ASTM E57 point clouds (.e57), with no external libraries: the header, the 1024-byte pages (1020 data + CRC),
//! the XML describing the scans and the compressed vectors (data packets, bit-packed fields).
//! Each scan (data3D) = one ManageBIM element without triangles; the points go into `PointCloud`.
//! The points of each scan are randomly shuffled: display density = the first N% of each scan.
use crate::model::{Prop, RawElement, RawModel};
use crate::zip::{FileSource, Source};
use glam::{DQuat, DVec3};

/// The cloud as read: coordinates relative to `base` (f32 = good precision near base), RGBA colours.
pub struct RawCloud {
    pub base: DVec3,
    pub pos: Vec<[f32; 3]>,
    pub col: Vec<[u8; 4]>,
    /// (element index, first point, number of points) per scan
    pub scans: Vec<(u32, u32, u32)>,
}

/// The most points we keep (video memory ~16 bytes / point).
pub const MAX_POINTS: usize = 40_000_000;

/// Points that fit now: MAX_POINTS, or fewer when the free memory is low (a point costs about 48 bytes in
/// memory and on the graphics card; at most 60 % of the free memory is used, at least 2 million points).
/// MANAGEBIM_POINT_BUDGET=<millions> fixes it (the reference models: the same points whatever memory is free).
pub fn point_budget() -> usize {
    if let Some(m) = std::env::var("MANAGEBIM_POINT_BUDGET").ok().and_then(|v| v.trim().parse::<f64>().ok()) {
        return ((m * 1e6) as usize).clamp(1_000, MAX_POINTS);
    }
    match crate::app::available_memory() {
        Some(free) => ((free as f64 * 0.6 / 48.0) as usize).clamp(2_000_000, MAX_POINTS),
        None => MAX_POINTS,
    }
}

/// The note shown when a point cloud is thinned out.
pub(crate) fn thinned_note(total: u64, stride: usize, shown: usize) -> String {
    let why = if (total as f64 / stride as f64) < MAX_POINTS as f64 * 0.99 && point_budget() < MAX_POINTS { " to fit in the free memory" } else { "" };
    format!("{total} points in the file: one point in {stride} kept{why} ({shown} shown).")
}

// ------------------------------------------------------------------ XML minimal

#[derive(Default, Debug)]
pub(crate) struct Node {
    pub(crate) name: String,
    pub(crate) attrs: Vec<(String, String)>,
    pub(crate) text: String,
    pub(crate) kids: Vec<Node>,
}

impl Node {
    pub(crate) fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str())
    }
    fn kid(&self, k: &str) -> Option<&Node> {
        self.kids.iter().find(|n| n.name == k)
    }
    fn num(&self) -> Option<f64> {
        let t = self.text.trim();
        if t.is_empty() {
            // E57: an element without a value = 0 (e.g. <versionMinor type="Integer"/>)
            return Some(0.0);
        }
        t.parse().ok()
    }
    fn attr_num(&self, k: &str) -> Option<f64> {
        self.attr(k).and_then(|v| v.trim().parse().ok())
    }
}

fn unesc(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

pub(crate) fn parse_xml(s: &str) -> Result<Node, String> {
    let b = s.as_bytes();
    let mut stack: Vec<Node> = vec![Node::default()];
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let j = s[i..].find('<').map(|j| i + j).unwrap_or(b.len());
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&unesc(&s[i..j]));
            }
            i = j;
            continue;
        }
        if s[i..].starts_with("<![CDATA[") {
            let j = s[i..].find("]]>").ok_or("E57: unterminated CDATA")? + i;
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&s[i + 9..j]);
            }
            i = j + 3;
        } else if s[i..].starts_with("<?") || s[i..].starts_with("<!") {
            i = s[i..].find('>').ok_or("E57: bad XML")? + i + 1;
        } else if s[i..].starts_with("</") {
            let j = s[i..].find('>').ok_or("E57: bad XML")? + i;
            let n = stack.pop().ok_or("E57: bad XML nesting")?;
            stack.last_mut().ok_or("E57: bad XML nesting")?.kids.push(n);
            i = j + 1;
        } else {
            let j = s[i..].find('>').ok_or("E57: bad XML")? + i;
            let mut tag = &s[i + 1..j];
            let selfc = tag.ends_with('/');
            if selfc {
                tag = &tag[..tag.len() - 1];
            }
            let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
            let mut n = Node { name: tag[..name_end].to_string(), ..Default::default() };
            let mut rest = &tag[name_end..];
            while let Some(eq) = rest.find('=') {
                let key = rest[..eq].trim().to_string();
                let after = rest[eq + 1..].trim_start();
                let q = after.chars().next().unwrap_or('"');
                let Some(end) = after.get(1..).and_then(|r| r.find(q)) else { break };
                n.attrs.push((key, unesc(&after[1..1 + end])));
                rest = &after[end + 2..];
            }
            if selfc {
                stack.last_mut().ok_or("E57: bad XML")?.kids.push(n);
            } else {
                stack.push(n);
            }
            i = j + 1;
        }
    }
    let mut root = stack.into_iter().next().ok_or("E57: empty XML")?;
    root.kids.pop().ok_or_else(|| "E57: no XML root".to_string())
}

// ------------------------------------------------------------------ file: pages and logical addresses

struct File {
    data: Box<dyn Source>,
    page: u64,
}

impl File {
    /// physical -> logical address (without the 4 CRC bytes at the end of each page)
    fn logical(&self, phys: u64) -> u64 {
        phys / self.page * (self.page - 4) + phys % self.page
    }
    /// `len` logical bytes starting at physical address `phys`
    fn read(&self, phys: u64, len: usize) -> Result<Vec<u8>, String> {
        // a length from a damaged header can be absurd (terabytes): check it against the file before
        // allocating, otherwise the allocation itself aborts the whole application
        let size = self.data.size();
        if len as u64 > size || phys > size {
            return Err("E57: the file is truncated or damaged".into());
        }
        if len == 0 {
            return Ok(Vec::new());
        }
        let data_per_page = self.page - 4;
        let mut pos = phys;
        if pos % self.page >= data_per_page {
            pos += self.page - pos % self.page;
        }
        // the whole physical span in one read, then the checksums are left out
        let last = self.logical(pos) + len as u64 - 1;
        let end = last / data_per_page * self.page + last % data_per_page + 1;
        let span = self.data.bytes(pos, (end - pos) as usize).ok_or("E57: the file is truncated")?;
        let mut out = Vec::with_capacity(len);
        let mut at = 0usize;
        while out.len() < len {
            let in_page = (pos + at as u64) % self.page;
            let n = ((data_per_page - in_page) as usize).min(len - out.len());
            out.extend_from_slice(span.get(at..at + n).ok_or("E57: the file is truncated")?);
            at += n + 4;
        }
        Ok(out)
    }
    /// the physical address after advancing `len` logical bytes from `phys`
    fn advance(&self, phys: u64, len: u64) -> u64 {
        let l = self.logical(phys) + len;
        l / (self.page - 4) * self.page + l % (self.page - 4)
    }
}

// damaged files: a read past the end gives 0 (the caller then reports the file as unreadable)
fn u16le(b: &[u8], o: usize) -> u16 {
    b.get(o..o + 2).map_or(0, |s| u16::from_le_bytes([s[0], s[1]]))
}
fn u64le(b: &[u8], o: usize) -> u64 {
    b.get(o..o + 8).and_then(|s| s.try_into().ok()).map_or(0, u64::from_le_bytes)
}

// ------------------------------------------------------------------ fields

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    F32,
    F64,
    /// integer packed on `bits` bits: value = (raw + min) * scale + offset
    Int { min: i64, bits: u32, scale: f64, offset: f64 },
}

struct Field {
    name: String,
    kind: Kind,
    /// the limits for normalisation (colours / intensity)
    lo: f64,
    hi: f64,
}

fn field_of(n: &Node) -> Result<Field, String> {
    let ty = n.attr("type").unwrap_or("");
    let (lo, hi) = (n.attr_num("minimum").unwrap_or(0.0), n.attr_num("maximum").unwrap_or(0.0));
    let kind = match ty {
        "Float" => {
            if n.attr("precision") == Some("single") {
                Kind::F32
            } else {
                Kind::F64
            }
        }
        "Integer" | "ScaledInteger" => {
            let (min, max) = (n.attr("minimum").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0), n.attr("maximum").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0));
            let range = (max as i128 - min as i128).max(0) as u128;
            let bits = 128 - range.leading_zeros();
            if bits > 64 {
                return Err(format!("E57: field {} is too wide", n.name));
            }
            let (scale, offset) = if ty == "ScaledInteger" { (n.attr_num("scale").unwrap_or(1.0), n.attr_num("offset").unwrap_or(0.0)) } else { (1.0, 0.0) };
            Kind::Int { min, bits, scale, offset }
        }
        other => return Err(format!("E57: unsupported field type {other} ({})", n.name)),
    };
    // for Float, the normalisation limits come from colorLimits / intensityLimits (see below)
    let (lo, hi) = match kind {
        Kind::Int { scale, offset, .. } => (lo * scale + offset, hi * scale + offset),
        _ => (lo, hi),
    };
    Ok(Field { name: n.name.clone(), kind, lo, hi })
}

/// Decodes the values of one field as its bytes arrive (packet after packet), keeping one value out of `stride`
/// (values 0, stride, 2 * stride ...): a large scan is thinned while it is read, and its raw bytes are never all in
/// memory at once.
struct Decoder {
    kind: Kind,
    /// values still to read (`recordCount`, from the file)
    left: usize,
    stride: usize,
    /// index of the next value
    k: usize,
    /// bits not used yet (integer fields), or the bytes of a float cut by the end of a packet
    acc: u128,
    have: u32,
    part: Vec<u8>,
    out: Vec<f64>,
}

impl Decoder {
    fn new(kind: Kind, count: usize, stride: usize) -> Self {
        let stride = stride.max(1);
        // `count` comes from the file: a damaged value must not reserve terabytes
        let cap = count.div_ceil(stride).min(point_budget() + 1);
        Decoder { kind, left: count, stride, k: 0, acc: 0, have: 0, part: Vec::new(), out: Vec::with_capacity(cap) }
    }

    fn feed(&mut self, mut bytes: &[u8]) {
        match self.kind {
            Kind::F32 | Kind::F64 => {
                let w = if matches!(self.kind, Kind::F32) { 4 } else { 8 };
                if !self.part.is_empty() {
                    let need = (w - self.part.len()).min(bytes.len());
                    self.part.extend_from_slice(&bytes[..need]);
                    bytes = &bytes[need..];
                    if self.part.len() < w {
                        return;
                    }
                    let v = std::mem::take(&mut self.part);
                    self.push_float(&v);
                }
                let mut chunks = bytes.chunks_exact(w);
                for c in &mut chunks {
                    if self.left == 0 {
                        return;
                    }
                    self.push_float(c);
                }
                self.part.extend_from_slice(chunks.remainder());
            }
            Kind::Int { min, bits, scale, offset } => {
                if bits == 0 {
                    return;
                }
                let conv = |raw: u64| (raw as i128 + min as i128) as f64 * scale + offset;
                let mask: u128 = if bits >= 64 { u64::MAX as u128 } else { (1u128 << bits) - 1 };
                let mut it = bytes.iter();
                while self.left > 0 {
                    while self.have < bits {
                        let Some(&b) = it.next() else { return };
                        self.acc |= (b as u128) << self.have;
                        self.have += 8;
                    }
                    if self.k.is_multiple_of(self.stride) {
                        self.out.push(conv((self.acc & mask) as u64));
                    }
                    self.acc >>= bits;
                    self.have -= bits;
                    self.k += 1;
                    self.left -= 1;
                }
            }
        }
    }

    fn push_float(&mut self, c: &[u8]) {
        if self.left == 0 {
            return;
        }
        if self.k.is_multiple_of(self.stride) {
            self.out.push(match c.len() {
                4 => f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64,
                _ => f64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]),
            });
        }
        self.k += 1;
        self.left -= 1;
    }

    fn finish(mut self) -> Vec<f64> {
        if let Kind::Int { min, bits: 0, scale, offset } = self.kind {
            // a field with one possible value has no bytes: every value is the minimum
            let n = self.left.min(point_budget()).div_ceil(self.stride);
            self.out = vec![min as f64 * scale + offset; n];
        }
        self.out
    }
}

/// Decodes `count` values from a whole byte stream (see `Decoder`).
#[cfg(test)]
fn decode(kind: Kind, bytes: &[u8], count: usize, stride: usize) -> Vec<f64> {
    let mut d = Decoder::new(kind, count, stride);
    d.feed(bytes);
    d.finish()
}

/// Reads a CompressedVector packet after packet, handing the bytes of field `k` to `decoders[k]` (None = a field
/// that is not needed, skipped).
fn read_streams(f: &File, file_offset: u64, decoders: &mut [Option<Decoder>]) -> Result<(), String> {
    let nfields = decoders.len();
    let h = f.read(file_offset, 32)?;
    if h[0] != 1 {
        return Err("E57: compressed vector section expected".into());
    }
    let section_len = u64le(&h, 8);
    let data_phys = u64le(&h, 16);
    let section_end = f.logical(file_offset) + section_len;
    let mut pos = if data_phys == 0 { f.advance(file_offset, 32) } else { data_phys };
    while f.logical(pos) + 4 <= section_end {
        let ph = f.read(pos, 4)?;
        let ptype = ph[0];
        let plen = u16le(&ph, 2) as u64 + 1;
        if plen < 4 {
            break;
        }
        if ptype == 1 {
            let p = f.read(pos, plen as usize)?;
            // the packet header: 4 bytes + the number of fields + the field lengths
            if p.len() < 6 {
                return Err("E57: data packet is truncated".into());
            }
            let n = u16le(&p, 4) as usize;
            if n != nfields {
                return Err(format!("E57: data packet with {n} fields, expected {nfields}"));
            }
            if p.len() < 6 + 2 * n {
                return Err("E57: data packet is truncated".into());
            }
            let mut o = 6 + 2 * n;
            for (k, d) in decoders.iter_mut().enumerate() {
                let len = u16le(&p, 6 + 2 * k) as usize;
                let part = p.get(o..o + len).ok_or("E57: data packet is truncated")?;
                if let Some(d) = d {
                    d.feed(part);
                }
                o += len;
            }
        } else if ptype > 2 {
            return Err(format!("E57: unknown packet type {ptype}"));
        }
        pos = f.advance(pos, plen);
    }
    Ok(())
}

fn pose_of(n: &Node) -> (DQuat, DVec3) {
    let Some(p) = n.kid("pose") else { return (DQuat::IDENTITY, DVec3::ZERO) };
    let r = p.kid("rotation").map(|r| {
        let g = |k: &str| r.kid(k).and_then(|x| x.num()).unwrap_or(0.0);
        let q = DQuat::from_xyzw(g("x"), g("y"), g("z"), g("w"));
        if q.length_squared() > 1e-12 { q.normalize() } else { DQuat::IDENTITY }
    });
    let t = p.kid("translation").map(|t| {
        let g = |k: &str| t.kid(k).and_then(|x| x.num()).unwrap_or(0.0);
        DVec3::new(g("x"), g("y"), g("z"))
    });
    (r.unwrap_or(DQuat::IDENTITY), t.unwrap_or(DVec3::ZERO))
}

/// Normalisation limits from `colorLimits` / `intensityLimits`, if present.
fn limit(n: &Node, group: &str, lo: &str, hi: &str) -> Option<(f64, f64)> {
    let g = n.kid(group)?;
    let a = g.kid(lo).map(scaled_value).unwrap_or(0.0);
    let b = g.kid(hi).map(scaled_value)?;
    (b > a).then_some((a, b))
}

fn scaled_value(n: &Node) -> f64 {
    let v = n.num().unwrap_or(0.0);
    if n.attr("type") == Some("ScaledInteger") { v * n.attr_num("scale").unwrap_or(1.0) + n.attr_num("offset").unwrap_or(0.0) } else { v }
}

pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}

/// Reads an .e57 file: the model (one element per scan, with properties) + the points. The file is read section by
/// section, not copied whole into memory.
pub fn read(path: &str, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    let src = FileSource::open(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    parse_source(Box::new(src), progress)
}

/// An .e57 file already in memory (tests, the fuzz target).
pub fn parse(data: Vec<u8>, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    parse_source(Box::new(data), progress)
}

fn parse_source(src: Box<dyn Source>, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    let data = src.bytes(0, 48).map(|h| h.into_owned()).unwrap_or_default();
    if data.len() < 48 || &data[..8] != b"ASTM-E57" {
        return Err("Not an E57 file (ASTM-E57 signature missing).".into());
    }
    let xml_off = u64le(&data, 24);
    let xml_len = u64le(&data, 32) as usize;
    let page = u64le(&data, 40);
    if !(64..=1 << 20).contains(&page) {
        return Err("E57: invalid page size".into());
    }
    let f = File { data: src, page };
    let xml = String::from_utf8_lossy(&f.read(xml_off, xml_len)?).into_owned();
    let root = parse_xml(&xml)?;
    let scans_xml: Vec<&Node> = root.kid("data3D").map(|d| d.kids.iter().filter(|k| &*k.name == "vectorChild").collect()).unwrap_or_default();
    if scans_xml.is_empty() {
        return Err("E57: the file has no 3D scans (data3D is empty).".into());
    }
    let total: u64 = scans_xml.iter().filter_map(|s| s.kid("points").and_then(|p| p.attr_num("recordCount"))).map(|v| v as u64).sum();
    // over the limit: we keep one point out of `stride`
    let stride = ((total as f64 / point_budget() as f64).ceil() as usize).max(1);
    let mut cloud = RawCloud { base: DVec3::ZERO, pos: Vec::new(), col: Vec::new(), scans: Vec::new() };
    let mut raw = RawModel { lines: None, elements: Vec::new(), info: Vec::new(), warnings: Vec::new() };
    let mut base_set = false;
    let mut done: u64 = 0;
    for (si, s) in scans_xml.iter().enumerate() {
        let name = s.kid("name").map(|n| n.text.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Scan {}", si + 1));
        progress(0.05 + 0.85 * done as f32 / total.max(1) as f32, &format!("Reading {name}"));
        let Some(pts) = s.kid("points") else { continue };
        let count = pts.attr_num("recordCount").unwrap_or(0.0) as usize;
        let off = pts.attr_num("fileOffset").unwrap_or(0.0) as u64;
        let proto = pts.kid("prototype").ok_or("E57: scan without a point prototype")?;
        let fields: Vec<Field> = proto.kids.iter().map(field_of).collect::<Result<_, _>>()?;
        // only the fields used below are decoded; the others (row / column index, time ...) are skipped
        const USED: [&str; 11] = ["cartesianX", "cartesianY", "cartesianZ", "sphericalRange", "sphericalAzimuth", "sphericalElevation", "cartesianInvalidState", "sphericalInvalidState", "colorRed", "colorGreen", "colorBlue"];
        let mut decoders: Vec<Option<Decoder>> = fields.iter().map(|x| (USED.contains(&&*x.name) || &*x.name == "intensity").then(|| Decoder::new(x.kind, count, stride))).collect();
        read_streams(&f, off, &mut decoders)?;
        let mut values: Vec<Option<Vec<f64>>> = decoders.into_iter().map(|d| d.map(Decoder::finish)).collect();
        let mut take = |n: &str| fields.iter().position(|x| &*x.name == n).and_then(|i| values[i].take());
        let (cx, cy, cz) = (take("cartesianX"), take("cartesianY"), take("cartesianZ"));
        let (sr, sa, se) = (take("sphericalRange"), take("sphericalAzimuth"), take("sphericalElevation"));
        let invalid = take("cartesianInvalidState").or_else(|| take("sphericalInvalidState"));
        let (rv, gv, bv, iv) = (take("colorRed"), take("colorGreen"), take("colorBlue"), take("intensity"));
        let (xs, ys, zs) = match (cx, cy, cz) {
            (Some(x), Some(y), Some(z)) => (x, y, z),
            _ => match (sr, sa, se) {
                (Some(r), Some(a), Some(e)) => {
                    let n = r.len().min(a.len()).min(e.len());
                    let mut x = Vec::with_capacity(n);
                    let mut y = Vec::with_capacity(n);
                    let mut z = Vec::with_capacity(n);
                    for i in 0..n {
                        x.push(r[i] * e[i].cos() * a[i].cos());
                        y.push(r[i] * e[i].cos() * a[i].sin());
                        z.push(r[i] * e[i].sin());
                    }
                    (x, y, z)
                }
                _ => {
                    raw.warnings.push(format!("{name}: no cartesian or spherical coordinates - skipped"));
                    continue;
                }
            },
        };
        let norm = |field: &str, v: Option<Vec<f64>>, limits: Option<(f64, f64)>| -> Option<Vec<u8>> {
            let v = v?;
            let i = fields.iter().position(|x| &*x.name == field)?;
            let (lo, hi) = limits.or_else(|| (fields[i].hi > fields[i].lo).then_some((fields[i].lo, fields[i].hi))).unwrap_or((0.0, 255.0));
            Some(v.iter().map(|x| ((x - lo) / (hi - lo) * 255.0).clamp(0.0, 255.0) as u8).collect())
        };
        let r = norm("colorRed", rv, limit(s, "colorLimits", "colorRedMinimum", "colorRedMaximum"));
        let g = norm("colorGreen", gv, limit(s, "colorLimits", "colorGreenMinimum", "colorGreenMaximum"));
        let b = norm("colorBlue", bv, limit(s, "colorLimits", "colorBlueMinimum", "colorBlueMaximum"));
        let inten = norm("intensity", iv, limit(s, "intensityLimits", "intensityMinimum", "intensityMaximum"));
        let (rot, tr) = pose_of(s);
        if !base_set {
            cloud.base = tr;
            base_set = true;
        }
        let n = xs.len().min(ys.len()).min(zs.len());
        let start = cloud.pos.len();
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        let mut i = 0;
        while i < n {
            if invalid.as_ref().is_some_and(|v| v.get(i).copied().unwrap_or(0.0) != 0.0) {
                i += 1;
                continue;
            }
            let p = rot * DVec3::new(xs[i], ys[i], zs[i]) + tr;
            if !p.is_finite() {
                i += 1;
                continue;
            }
            lo = lo.min(p);
            hi = hi.max(p);
            let l = p - cloud.base;
            cloud.pos.push([l.x as f32, l.y as f32, l.z as f32]);
            // the colour streams can be shorter than XYZ (incomplete scanners / exports): grey, not an error
            let c = match (&r, &g, &b, &inten) {
                (Some(r), Some(g), Some(b), _) => match (r.get(i), g.get(i), b.get(i)) {
                    (Some(r), Some(g), Some(b)) => [*r, *g, *b, 255],
                    _ => [190, 190, 190, 255],
                },
                (_, _, _, Some(t)) => t.get(i).map_or([190, 190, 190, 255], |t| [*t, *t, *t, 255]),
                _ => [190, 190, 190, 255],
            };
            cloud.col.push(c);
            i += 1;
        }
        let kept = cloud.pos.len() - start;
        // random shuffle (Fisher-Yates) -> density = the first N% points of the scan
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ (si as u64 + 1));
        for k in (1..kept).rev() {
            let j = (rng.next() % (k as u64 + 1)) as usize;
            cloud.pos.swap(start + k, start + j);
            cloud.col.swap(start + k, start + j);
        }
        let elem = raw.elements.len() as u32;
        cloud.scans.push((elem, start as u32, kept as u32));
        let guid = s.kid("guid").map(|n| n.text.trim().to_string()).unwrap_or_default();
        let mut props = vec![
            Prop { group: "Point cloud".into(), name: "Points".into(), value: kept.to_string().into() },
            Prop { group: "Point cloud".into(), name: "Points in file".into(), value: count.to_string().into() },
            Prop { group: "Point cloud".into(), name: "Colour".into(), value: if r.is_some() { "RGB".into() } else if inten.is_some() { "Intensity".into() } else { "None".into() } },
            Prop { group: "Point cloud".into(), name: "Scanner position".into(), value: format!("{:.3}, {:.3}, {:.3}", tr.x, tr.y, tr.z).into() },
        ];
        if lo.x.is_finite() {
            props.push(Prop { group: "Point cloud".into(), name: "Size X × Y × Z".into(), value: format!("{:.2} × {:.2} × {:.2} m", hi.x - lo.x, hi.y - lo.y, hi.z - lo.z).into() });
        }
        for k in ["sensorVendor", "sensorModel", "sensorSerialNumber", "description"] {
            if let Some(v) = s.kid(k).map(|n| n.text.trim().to_string()).filter(|v| !v.is_empty()) {
                props.push(Prop { group: "Point cloud".into(), name: k.into(), value: v.into() });
            }
        }
        raw.elements.push(RawElement { name, ifc_type: "PointCloudScan".into(), guid, storey: String::new(), props, tris: Vec::new(), colors: Vec::new(), default_hidden: false });
        done += count as u64;
    }
    if cloud.pos.is_empty() {
        return Err("E57: no points could be read.".into());
    }
    raw.info.push(("Format".into(), "ASTM E57 point cloud".into()));
    raw.info.push(("Scans".into(), cloud.scans.len().to_string()));
    raw.info.push(("Points".into(), cloud.pos.len().to_string()));
    if stride > 1 {
        raw.warnings.push(thinned_note(total, stride, cloud.pos.len()));
    }
    if let Some(v) = root.kid("e57LibraryVersion").map(|n| n.text.trim().to_string()).filter(|v| !v.is_empty()) {
        raw.info.push(("Written by".into(), v));
    }
    // E57 has no classification: automatic classification, each scan split into classes
    if cloud.pos.len() > 1000 && std::env::var_os("MB_NOAUTOCLASS").is_none() {
        progress(0.9, "Classifying points (ground / vegetation / buildings)");
        let has_rgb = raw.elements.iter().any(|e| e.props.iter().any(|p| &*p.name == "Colour" && &*p.value == "RGB"));
        classify_scans(&mut raw, &mut cloud, has_rgb);
    }
    progress(0.95, "Point cloud read");
    Ok((raw, cloud))
}

/// Automatic classification of a cloud with scans (E57): each scan becomes a group (the level in the tree)
/// with one element per class; the points stay shuffled inside each class.
pub(crate) fn classify_scans(raw: &mut RawModel, cloud: &mut RawCloud, has_rgb: bool) {
    let classes = auto_classify(&cloud.pos, &cloud.col, has_rgb);
    let old_elems = std::mem::take(&mut raw.elements);
    let old_scans = std::mem::take(&mut cloud.scans);
    let mut counts: std::collections::BTreeMap<u8, usize> = std::collections::BTreeMap::new();
    for (elem, first, n) in old_scans {
        let (a, b) = (first as usize, (first + n) as usize);
        // stable sort by class: the random order within each class is kept
        let mut idx: Vec<usize> = (a..b).collect();
        idx.sort_by_key(|&k| classes[k]);
        let pos: Vec<[f32; 3]> = idx.iter().map(|&k| cloud.pos[k]).collect();
        let col: Vec<[u8; 4]> = idx.iter().map(|&k| cloud.col[k]).collect();
        let cls: Vec<u8> = idx.iter().map(|&k| classes[k]).collect();
        cloud.pos[a..b].copy_from_slice(&pos);
        cloud.col[a..b].copy_from_slice(&col);
        let scan = old_elems.get(elem as usize);
        let scan_name = scan.map(|e| e.name.clone()).unwrap_or_else(|| "Scan".into());
        let mut s = 0;
        while s < cls.len() {
            let c = cls[s];
            let mut e = s;
            while e < cls.len() && cls[e] == c {
                e += 1;
            }
            *counts.entry(c).or_default() += e - s;
            let mut props = scan.map(|x| x.props.clone()).unwrap_or_default();
            props.retain(|p| &*p.name != "Points");
            props.insert(0, Prop { group: "Point cloud".into(), name: "Points".into(), value: (e - s).to_string().into() });
            props.insert(0, Prop { group: "Point cloud".into(), name: "Classification".into(), value: format!("{c} - {}", asprs_class(c)).into() });
            props.push(Prop { group: "Point cloud".into(), name: "Classification source".into(), value: "automatic (ManageBIM: ground surface + height + colour)".into() });
            props.push(Prop { group: "Point cloud".into(), name: "Scan".into(), value: scan_name.clone().into() });
            cloud.scans.push((raw.elements.len() as u32, (a + s) as u32, (e - s) as u32));
            raw.elements.push(RawElement {
                name: asprs_class(c).to_string(),
                ifc_type: "PointCloudScan".into(),
                guid: scan.map(|x| if x.guid.is_empty() { String::new() } else { format!("{}#{c}", x.guid) }).unwrap_or_default(),
                storey: scan_name.clone(),
                props,
                tris: Vec::new(),
                colors: Vec::new(),
                default_hidden: false,
            });
            s = e;
        }
    }
    raw.info.push(("Classes (automatic)".into(), counts.iter().map(|(c, n)| format!("{n} {}", asprs_class(*c))).collect::<Vec<_>>().join(", ")));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitpacked_integers_cross_byte_boundaries() {
        // values 0..=1023 on 10 bits, packed little-endian
        let vals: Vec<u64> = (0..50).map(|i| (i * 37) % 1024).collect();
        let mut bytes = Vec::new();
        let (mut acc, mut have) = (0u128, 0u32);
        for v in &vals {
            acc |= (*v as u128) << have;
            have += 10;
            while have >= 8 {
                bytes.push(acc as u8);
                acc >>= 8;
                have -= 8;
            }
        }
        if have > 0 {
            bytes.push(acc as u8);
        }
        let k = Kind::Int { min: 0, bits: 10, scale: 1.0, offset: 0.0 };
        let d = decode(k, &bytes, vals.len(), 1);
        assert_eq!(d, vals.iter().map(|v| *v as f64).collect::<Vec<_>>());
        // thinned while read: one value in 3, the same as the full decode taken one in 3
        let full: Vec<f64> = vals.iter().map(|v| *v as f64).collect();
        assert_eq!(decode(k, &bytes, vals.len(), 3), full.iter().step_by(3).copied().collect::<Vec<_>>());
        assert_eq!(decode(Kind::F32, &[0u8; 40], 10, 4).len(), 3);
        assert_eq!(decode(Kind::Int { min: 7, bits: 0, scale: 1.0, offset: 0.0 }, &[], 10, 4), vec![7.0; 3]);
        let s = decode(Kind::Int { min: -5, bits: 4, scale: 0.5, offset: 1.0 }, &[0x21], 2, 1);
        assert_eq!(s, vec![(1.0 - 5.0) * 0.5 + 1.0, (2.0 - 5.0) * 0.5 + 1.0]);
        // the packets cut the stream anywhere (inside a value too): the same values as the whole stream
        for cut in [1, 3, 7] {
            let mut d = Decoder::new(k, vals.len(), 3);
            bytes.chunks(cut).for_each(|c| d.feed(c));
            assert_eq!(d.finish(), full.iter().step_by(3).copied().collect::<Vec<_>>(), "integers cut every {cut} bytes");
            let f64s: Vec<u8> = full.iter().flat_map(|v| v.to_le_bytes()).collect();
            let mut d = Decoder::new(Kind::F64, full.len(), 2);
            f64s.chunks(cut).for_each(|c| d.feed(c));
            assert_eq!(d.finish(), full.iter().step_by(2).copied().collect::<Vec<_>>(), "doubles cut every {cut} bytes");
        }
    }

    #[test]
    fn xml_parser_reads_attributes_cdata_and_empty_values() {
        let n = parse_xml("<?xml version=\"1.0\"?><r a=\"1\"><x type=\"Float\">2.5</x><e type=\"Integer\"/><s><![CDATA[Scan <1>]]></s></r>").unwrap();
        assert_eq!(n.attr("a"), Some("1"));
        assert_eq!(n.kid("x").unwrap().num(), Some(2.5));
        assert_eq!(n.kid("e").unwrap().num(), Some(0.0));
        assert_eq!(n.kid("s").unwrap().text, "Scan <1>");
    }

    #[test]
    fn a_read_across_pages_leaves_out_the_checksums() {
        // 64-byte pages: 60 bytes of data (a running counter) + 4 of "checksum" (0xFF)
        let mut data = Vec::new();
        for page in 0..4u8 {
            data.extend((0..60u8).map(|i| page * 60 + i));
            data.extend([0xFF; 4]);
        }
        let f = File { data: Box::new(data), page: 64 };
        let got = f.read(50, 100).unwrap();
        assert_eq!(got, (50..150u8).collect::<Vec<_>>());
        // an address inside a checksum starts at the next page; past the end is an error
        assert_eq!(f.read(61, 2).unwrap(), vec![60, 61]);
        assert!(f.read(200, 100).is_err());
    }

    #[test]
    fn page_addresses_skip_crc() {
        let f = File { data: Box::new(vec![0u8; 4096]), page: 1024 };
        assert_eq!(f.logical(1024), 1020);
        assert_eq!(f.advance(1000, 30), 1024 + 10);
        assert_eq!(f.advance(48, 0), 48);
    }
}

// ------------------------------------------------------------------ LAS (point clouds, uncompressed)

/// Reads a .las file (point formats 0-10): coordinates (scale + offset from the header), RGB colour or intensity.
/// .laz (compressed) is not supported: convert it to .las (e.g. CloudCompare, LAStools).
pub fn read_las(path: &str, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let file_len = f.metadata().map_err(|e| format!("Cannot read the file: {e}"))?.len() as usize;
    // the header + the variable length records (the LASzip record is in there): `offset` bytes
    let mut head = vec![0u8; 375.min(file_len)];
    f.read_exact(&mut head).map_err(|e| format!("Cannot read the file: {e}"))?;
    if head.len() < 227 || &head[..4] != b"LASF" {
        return Err("Not a LAS file (LASF signature missing).".into());
    }
    let offset = u32::from_le_bytes([head[96], head[97], head[98], head[99]]) as usize;
    if offset < 227 || offset > file_len || offset > 256 << 20 {
        return Err("LAS: the header is damaged (the point data offset is outside the file).".into());
    }
    let mut h = vec![0u8; offset];
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    f.read_exact(&mut h).map_err(|e| format!("Cannot read the file: {e}"))?;
    let compressed = h[104] & 0x80 != 0;
    // The points are streamed in blocks and thinned while they are read: neither the file nor the decompressed
    // points are ever held in memory (a 218 MB LAZ with 33 M points used to need 218 MB + 1.1 GB + the thinned copy).
    let mut src: Box<dyn Records> = if compressed {
        progress(0.02, "Opening LAZ (streamed)");
        let vlr = laszip_vlr(&h)?;
        let rec = u16::from_le_bytes([h[105], h[106]]) as usize;
        let mut count = u32::from_le_bytes([h[107], h[108], h[109], h[110]]) as usize;
        if count == 0 && h[24] == 1 && h[25] >= 4 && h.len() >= 255 {
            count = u64::from_le_bytes(h[247..255].try_into().unwrap()) as usize;
        }
        laz_points_bytes(file_len, count, rec)?;
        laz_check_chunk_table(&mut f, offset as u64, file_len as u64, rec)?;
        f.seek(SeekFrom::Start(offset as u64)).map_err(|e| e.to_string())?;
        let dec = laz::LasZipDecompressor::new(std::io::BufReader::with_capacity(1 << 20, f), vlr).map_err(|e| format!("LAZ: {e}"))?;
        Box::new(LazRecords { dec, rec })
    } else {
        f.seek(SeekFrom::Start(offset as u64)).map_err(|e| e.to_string())?;
        Box::new(FileRecords { r: std::io::BufReader::with_capacity(1 << 20, f) })
    };
    let (mut m, c) = parse_las_core(&h, file_len, compressed, src.as_mut(), progress)?;
    if compressed {
        m.info.insert(0, ("Compression".into(), "LAZ (LASzip), streamed and thinned while reading".into()));
    }
    Ok((m, c))
}

/// Where the point records come from: a block at a time (a multiple of the record size; fewer at the end).
trait Records {
    /// fills `buf` (a whole number of records) and returns the number of bytes read; 0 = no more points
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String>;
}

/// records from a slice already in memory (parse_las, tests, the fuzz target)
struct SliceRecords<'a> {
    b: &'a [u8],
}

impl Records for SliceRecords<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let n = buf.len().min(self.b.len());
        buf[..n].copy_from_slice(&self.b[..n]);
        self.b = &self.b[n..];
        Ok(n)
    }
}

/// uncompressed records from the file
struct FileRecords {
    r: std::io::BufReader<std::fs::File>,
}

impl Records for FileRecords {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        use std::io::Read;
        let mut got = 0;
        while got < buf.len() {
            match self.r.read(&mut buf[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("Cannot read the file: {e}")),
            }
        }
        Ok(got)
    }
}

/// LASzip-compressed records, decompressed a block at a time
struct LazRecords {
    dec: laz::LasZipDecompressor<'static, std::io::BufReader<std::fs::File>>,
    rec: usize,
}

impl Records for LazRecords {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, String> {
        let n = buf.len() / self.rec.max(1) * self.rec;
        laz_guard(|| self.dec.decompress_many(&mut buf[..n]))?;
        Ok(n)
    }
}

/// The `laz` crate reserves memory for as many chunks as the file claims: a damaged count asks for tens of GB and
/// the application is closed (a failed allocation cannot be caught). Every chunk holds at least one whole point, so a
/// file cannot have more chunks than points fit in it. The table is where `laz` looks for it: at the offset written
/// at the start of the point data, or, when that was not filled in, at the offset in the last 8 bytes.
fn laz_check_chunk_table(src: &mut (impl std::io::Read + std::io::Seek), data: u64, file_len: u64, rec: usize) -> Result<(), String> {
    use std::io::SeekFrom;
    fn word<const N: usize>(src: &mut (impl std::io::Read + std::io::Seek), at: SeekFrom) -> Option<[u8; N]> {
        let mut b = [0u8; N];
        src.seek(at).ok()?;
        src.read_exact(&mut b).ok()?;
        Some(b)
    }
    // a table that cannot be found or read is reported by `laz` itself
    let Some(mut at) = word::<8>(src, SeekFrom::Start(data)).map(i64::from_le_bytes) else { return Ok(()) };
    if at <= data as i64 {
        at = word::<8>(src, SeekFrom::End(-8)).map(i64::from_le_bytes).unwrap_or(0);
    }
    if at <= data as i64 {
        return Ok(());
    }
    match word::<8>(src, SeekFrom::Start(at as u64)) {
        Some(h) if u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64 > file_len / rec.max(1) as u64 => {
            Err("LAZ: the chunk table is damaged (more chunks than the file can hold).".into())
        }
        _ => Ok(()),
    }
}

/// The `laz` crate panics on some damaged files instead of returning an error: both become our error.
fn laz_guard(f: impl FnOnce() -> std::io::Result<()>) -> Result<(), String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(r) => r.map_err(|e| format!("LAZ: decompression failed ({e}).")),
        Err(_) => Err("LAZ: decompression failed (the file is damaged).".into()),
    }
}

/// The LASzip record (user id "laszip encoded", record 22204) from the header + VLR bytes.
fn laszip_vlr(b: &[u8]) -> Result<laz::LazVlr, String> {
    let u16_ = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32_ = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as usize;
    let header = u16_(94);
    let nvlr = u32_(100);
    let mut p = header;
    for _ in 0..nvlr {
        if p + 54 > b.len() {
            break;
        }
        let user = String::from_utf8_lossy(&b[p + 2..p + 18]).trim_end_matches('\0').to_string();
        let id = u16_(p + 18);
        let len = u16_(p + 20);
        let data = &b[p + 54..(p + 54 + len).min(b.len())];
        if user == "laszip encoded" && id == 22204 {
            return laz::LazVlr::from_buffer(data).map_err(|e| format!("LAZ: invalid LASzip record ({e})."));
        }
        p += 54 + len;
    }
    Err("LAZ: the LASzip record is missing - the file is damaged or not LASzip-compressed.".into())
}

/// LAZ (LASzip) -> uncompressed LAS in memory: the header and the VLRs stay, the points are decompressed
/// (the `laz` crate, pure Rust). The compression bit in the point format is cleared.
pub fn laz_to_las(b: &[u8]) -> Result<Vec<u8>, String> {
    let u16_ = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32_ = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as usize;
    if b.len() < 227 {
        return Err("LAZ: file too short.".into());
    }
    let (maj, min) = (b[24], b[25]);
    let header = u16_(94);
    let offset = u32_(96);
    let nvlr = u32_(100);
    let rec = u16_(105);
    let mut count = u32_(107);
    if count == 0 && maj == 1 && min >= 4 && b.len() >= 255 {
        count = u64::from_le_bytes(b[247..255].try_into().unwrap()) as usize;
    }
    // the LASzip VLR: user id "laszip encoded", record 22204
    let mut p = header;
    let mut vlr: Option<laz::LazVlr> = None;
    for _ in 0..nvlr {
        if p + 54 > b.len() {
            break;
        }
        let user = String::from_utf8_lossy(&b[p + 2..p + 18]).trim_end_matches('\0').to_string();
        let id = u16_(p + 18);
        let len = u16_(p + 20);
        let data = &b[p + 54..(p + 54 + len).min(b.len())];
        if user == "laszip encoded" && id == 22204 {
            vlr = Some(laz::LazVlr::from_buffer(data).map_err(|e| format!("LAZ: invalid LASzip record ({e})."))?);
        }
        p += 54 + len;
    }
    let vlr = vlr.ok_or("LAZ: the LASzip record is missing - the file is damaged or not LASzip-compressed.")?;
    if offset >= b.len() || rec == 0 {
        return Err("LAZ: no point data.".into());
    }
    // The point count comes from the header: a damaged one must not allocate gigabytes. LASzip compresses
    // about 7-10 times, so 20x the file size is already generous; 3 GiB is a hard ceiling (a 33 M point scan is 1.1 GB decompressed). The old 100x
    // check allowed a 100 MB file to ask for 10 GB and abort the process before decompression failed.
    let points = laz_points_bytes(b.len(), count, rec)?;
    let total = offset.checked_add(points).ok_or("LAZ: point data is too large.")?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&b[..offset]);
    out[104] &= 0x7f;
    let start = out.len();
    out.resize(start + points, 0);
    let mut cur = std::io::Cursor::new(b);
    laz_check_chunk_table(&mut cur, offset as u64, b.len() as u64, rec)?;
    cur.set_position(offset as u64);
    let mut dec = laz::LasZipDecompressor::new(cur, vlr).map_err(|e| format!("LAZ: {e}"))?;
    laz_guard(|| dec.decompress_many(&mut out[start..])).map(|_| out)
}

/// A whole uncompressed LAS file in memory (tests, the fuzz target). The file reader streams instead: `read_las`.
pub fn parse_las(b: &[u8], progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    if b.len() < 227 || &b[..4] != b"LASF" {
        return Err("Not a LAS file (LASF signature missing).".into());
    }
    let offset = u32::from_le_bytes([b[96], b[97], b[98], b[99]]) as usize;
    if offset > b.len() {
        return Err(format!("LAS: unsupported point record (format {}, {} bytes).", b[104] & 0x3f, u16::from_le_bytes([b[105], b[106]])));
    }
    let mut src = SliceRecords { b: &b[offset..] };
    parse_las_core(&b[..offset.max(227).min(b.len())], b.len(), false, &mut src, progress)
}

/// The reader core: `h` = the header + VLR bytes, `file_len` = the size of the file, `src` = the point records.
fn parse_las_core(h: &[u8], file_len: usize, compressed: bool, src: &mut dyn Records, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    if h.len() < 227 || &h[..4] != b"LASF" {
        return Err("Not a LAS file (LASF signature missing).".into());
    }
    let b = h; // the header fields below are read from the header bytes only
    let u16_ = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    let u32_ = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as usize;
    let f64_ = |o: usize| f64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let (maj, min) = (b[24], b[25]);
    let offset = u32_(96);
    let fmt = b[104] & 0x3f;
    if b[104] & 0x80 != 0 && !compressed {
        return Err("This LAS file is compressed (LAZ). Convert it to plain .las (e.g. with CloudCompare) and open that.".into());
    }
    let rec = u16_(105);
    let mut count = u32_(107);
    if count == 0 && maj == 1 && min >= 4 && b.len() >= 255 {
        count = u64::from_le_bytes(b[247..255].try_into().unwrap()) as usize;
    }
    let scale = DVec3::new(f64_(131), f64_(139), f64_(147));
    let off = DVec3::new(f64_(155), f64_(163), f64_(171));
    let rgb_at: Option<usize> = match fmt {
        2 => Some(20),
        3 | 5 => Some(28),
        7 | 8 | 10 => Some(30),
        _ => None,
    };
    // the attributes of each point (formats 0-5 vs 6-10): classification, intensity, returns, GPS time
    let new_fmt = fmt >= 6;
    let class_at = if new_fmt { 16 } else { 15 };
    let gps_at: Option<usize> = match fmt {
        1 | 3 | 4 | 5 => Some(20),
        6..=10 => Some(22),
        _ => None,
    };
    // every field read from a point must lie inside its record (a damaged header could declare records too short
    // for the format: reading past the end of the file closed ManageBIM - found by the extended robustness test)
    let min_rec = [rgb_at.map(|o| o + 6), gps_at.map(|o| o + 8), Some(class_at + 1)].into_iter().flatten().max().unwrap_or(class_at + 1);
    if rec < min_rec || offset >= file_len {
        return Err(format!("LAS: unsupported point record (format {fmt}, {rec} bytes)."));
    }
    // an uncompressed file cannot hold more points than its size; a LAZ is checked against its size when opened
    let avail = if compressed { count } else { (file_len - offset) / rec };
    let count = count.min(avail);
    if count == 0 {
        return Err("LAS: the file has no points.".into());
    }
    let stride = ((count as f64 / point_budget() as f64).ceil() as usize).max(1);
    let mem_err = || "Not enough memory to read the point cloud.".to_string();
    // the points are read a block at a time and only the ones that are kept (one in `stride`) are stored
    let block_recs = count.clamp(1, 262_144);
    let mut buf: Vec<u8> = Vec::new();
    buf.try_reserve_exact(block_recs * rec).map_err(|_| mem_err())?;
    buf.resize(block_recs * rec, 0);
    let mut got = src.read(&mut buf)? / rec;
    if got == 0 {
        return Err("LAS: the file has no points.".into());
    }
    let ru16 = |r: &[u8], o: usize| u16::from_le_bytes([r[o], r[o + 1]]) as usize;
    // 16-bit colours (as in the standard) or 8-bit (some programs): detected from the first points
    let head = got.min(5000);
    let wide = rgb_at.is_some_and(|o| (0..head.min(2000)).any(|i| {
        let r = &buf[i * rec..(i + 1) * rec];
        ru16(r, o) > 255 || ru16(r, o + 2) > 255 || ru16(r, o + 4) > 255
    }));
    let max_int = (0..head).map(|i| ru16(&buf[i * rec..(i + 1) * rec], 12)).max().unwrap_or(0).max(1) as f32;
    let base = DVec3::new(i32::from_le_bytes(buf[0..4].try_into().unwrap()) as f64, i32::from_le_bytes(buf[4..8].try_into().unwrap()) as f64, i32::from_le_bytes(buf[8..12].try_into().unwrap()) as f64) * scale + off;
    let cap = count / stride + 1;
    let mut cloud = RawCloud { base, pos: Vec::new(), col: Vec::new(), scans: Vec::new() };
    cloud.pos.try_reserve_exact(cap).map_err(|_| mem_err())?;
    cloud.col.try_reserve_exact(cap).map_err(|_| mem_err())?;
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let mut classes: Vec<u8> = Vec::new();
    classes.try_reserve_exact(cap).map_err(|_| mem_err())?;
    let mut stats: std::collections::BTreeMap<u8, ClassStats> = std::collections::BTreeMap::new();
    let mut done = 0usize; // records consumed so far
    let mut ended_early: Option<String> = None;
    loop {
        // the records of this block whose position in the file is a multiple of `stride`
        let mut k = (stride - done % stride) % stride;
        while k < got {
            let r = &buf[k * rec..(k + 1) * rec];
            k += stride;
            let xyz = DVec3::new(
                i32::from_le_bytes(r[0..4].try_into().unwrap()) as f64,
                i32::from_le_bytes(r[4..8].try_into().unwrap()) as f64,
                i32::from_le_bytes(r[8..12].try_into().unwrap()) as f64,
            ) * scale
                + off;
            if xyz.is_finite() {
                lo = lo.min(xyz);
                hi = hi.max(xyz);
                let l = xyz - base;
                cloud.pos.push([l.x as f32, l.y as f32, l.z as f32]);
                let c = match rgb_at {
                    Some(o) => {
                        let q = |v: usize| if wide { (v >> 8) as u8 } else { v.min(255) as u8 };
                        [q(ru16(r, o)), q(ru16(r, o + 2)), q(ru16(r, o + 4)), 255]
                    }
                    None => {
                        let g = (ru16(r, 12) as f32 / max_int * 230.0 + 25.0).min(255.0) as u8;
                        [g, g, g, 255]
                    }
                };
                cloud.col.push(c);
                let cls = if new_fmt { r[class_at] } else { r[class_at] & 0x1f };
                let ret = r[14];
                let (rn, nr) = if new_fmt { (ret & 0x0f, ret >> 4) } else { (ret & 0x07, (ret >> 3) & 0x07) };
                let gps = gps_at.map(|o| f64::from_le_bytes(r[o..o + 8].try_into().unwrap()));
                stats.entry(cls).or_default().add(ru16(r, 12) as u32, rn, nr, gps, xyz.z);
                classes.push(cls);
            }
        }
        done += got;
        progress(0.05 + 0.85 * (done as f32 / count as f32).min(1.0), "Reading points");
        if done >= count {
            break;
        }
        let want = (count - done).min(block_recs);
        match src.read(&mut buf[..want * rec]) {
            Ok(0) => break,
            Ok(nb) => got = nb / rec,
            // a damaged tail: the points read so far are kept
            Err(e) => {
                ended_early = Some(e);
                break;
            }
        }
        if got == 0 {
            break;
        }
    }
    drop(buf);
    if cloud.pos.is_empty() {
        return Err(ended_early.unwrap_or_else(|| "LAS: the file has no points.".into()));
    }
    let n = cloud.pos.len();
    // unclassified cloud (all points 0 / 1): automatic classification - ground, vegetation, buildings
    // MB_AUTOCLASS=1: ignore the classes in the file (to compare with the automatic classification)
    let auto = n > 1000 && (classes.iter().all(|c| *c <= 1) || std::env::var_os("MB_AUTOCLASS").is_some());
    if auto {
        progress(0.9, "Classifying points (ground / vegetation / buildings)");
        classes = auto_classify(&cloud.pos, &cloud.col, rgb_at.is_some());
        stats.clear();
        for (p, c) in cloud.pos.iter().zip(&classes) {
            stats.entry(*c).or_default().add(0, 1, 1, None, p[2] as f64 + base.z);
        }
    }
    // the points grouped by classification (one element in the tree per class: Ground, Building, Vegetation...),
    // shuffled within each class (density = the first N% of each)
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&k| classes[k]);
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut groups: Vec<(u8, usize, usize)> = Vec::new();
    let mut s = 0;
    while s < n {
        let c = classes[order[s]];
        let mut e = s;
        while e < n && classes[order[e]] == c {
            e += 1;
        }
        for k in (s + 1..e).rev() {
            let j = s + (rng.next() % ((k - s) as u64 + 1)) as usize;
            order.swap(k, j);
        }
        groups.push((c, s, e - s));
        s = e;
    }
    cloud.pos = order.iter().map(|&k| cloud.pos[k]).collect();
    cloud.col = order.iter().map(|&k| cloud.col[k]).collect();
    let mut raw = RawModel { lines: None, elements: Vec::new(), info: Vec::new(), warnings: Vec::new() };
    let pc = |n: &str, v: String| Prop { group: "Point cloud".into(), name: n.into(), value: v.into() };
    for (gi, (cls, first, cnt)) in groups.iter().enumerate() {
        let st = stats.get(cls).cloned().unwrap_or_default();
        let mut props = vec![
            pc("Classification", format!("{cls} - {}", asprs_class(*cls))),
            pc("Points", cnt.to_string()),
            pc("LAS version", format!("{maj}.{min}")),
            pc("Point format", fmt.to_string()),
            pc("Colour", if rgb_at.is_some() { "RGB".into() } else { "Intensity".into() }),
            pc("Elevation min / max", format!("{:.2} / {:.2} m", st.zmin, st.zmax)),
        ];
        if auto {
            props.push(pc("Classification source", "automatic (ManageBIM: ground surface + height + colour)".into()));
        } else if st.n > 0 {
            props.push(pc("Intensity min / mean / max", format!("{} / {:.0} / {}", st.imin, st.isum as f64 / st.n as f64, st.imax)));
            props.push(pc("Single returns", format!("{:.1} %", 100.0 * st.single as f64 / st.n as f64)));
            props.push(pc("First / last returns", format!("{} / {}", st.first, st.last)));
            props.push(pc("Max returns per pulse", st.max_returns.to_string()));
        }
        if st.gps_min.is_finite() {
            props.push(pc("GPS time min / max", format!("{:.3} / {:.3}", st.gps_min, st.gps_max)));
        }
        if gi == 0 {
            props.push(pc("Points in file", count.to_string()));
            props.push(pc("Size X × Y × Z", format!("{:.2} × {:.2} × {:.2} m", hi.x - lo.x, hi.y - lo.y, hi.z - lo.z)));
        }
        let name = if groups.len() == 1 && *cls <= 1 { "Points".to_string() } else { asprs_class(*cls).to_string() };
        raw.elements.push(RawElement { name, ifc_type: "PointCloudScan".into(), guid: String::new(), storey: String::new(), props, tris: Vec::new(), colors: Vec::new(), default_hidden: false });
        cloud.scans.push((gi as u32, *first as u32, *cnt as u32));
    }
    if groups.len() > 1 {
        raw.info.push(("Classes".into(), groups.iter().map(|(c, _, k)| format!("{} {}", k, asprs_class(*c))).collect::<Vec<_>>().join(", ")));
    }
    raw.info.push(("Format".into(), format!("LAS {maj}.{min} point cloud (format {fmt})")));
    raw.info.push(("Points".into(), n.to_string()));
    if stride > 1 {
        raw.warnings.push(thinned_note(count as u64, stride, n));
    }
    if let Some(e) = ended_early {
        raw.warnings.push(format!("The file ended early ({e}): the points read so far are shown."));
    }
    progress(0.95, "Point cloud read");
    Ok((raw, cloud))
}

/// Automatic classification of a cloud without classes (ASPRS classes): 2 ground, 3/4/5 low / medium /
/// high vegetation, 6 buildings, 1 the rest.
/// 1. the ground surface: the lowest point per grid cell, then a morphological "opening"
///    (min then max over a ~16 m window, like the PMF filter) that removes roofs and trees;
/// 2. the height of each point above the ground;
/// 3. ground below 0.3 m; above: vegetation if greenish (2G - R - B), building if higher than 2.5 m
///    and not green, otherwise unclassified. Without colours (intensity only): ground / unclassified.
pub fn auto_classify(pos: &[[f32; 3]], col: &[[u8; 4]], has_rgb: bool) -> Vec<u8> {
    let n = pos.len();
    if n == 0 {
        return Vec::new();
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pos {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    // 1 m cell (bigger on very large areas, max ~4000 x 4000 cells)
    let cell = (((x1 - x0).max(y1 - y0)) / 4000.0).max(1.0);
    let (nx, ny) = ((((x1 - x0) / cell) as usize + 1).max(1), (((y1 - y0) / cell) as usize + 1).max(1));
    let idx = |p: &[f32; 3]| -> usize {
        let i = (((p[0] - x0) / cell) as usize).min(nx - 1);
        let j = (((p[1] - y0) / cell) as usize).min(ny - 1);
        j * nx + i
    };
    let mut g = vec![f32::INFINITY; nx * ny];
    for p in pos {
        let k = idx(p);
        if p[2] < g[k] {
            g[k] = p[2];
        }
    }
    // empty cells: filled from neighbours (a few passes), the rest with the global minimum
    let gmin = g.iter().copied().filter(|v| v.is_finite()).fold(f32::INFINITY, f32::min);
    for _ in 0..40 {
        let mut any = false;
        let src = g.clone();
        for j in 0..ny {
            for i in 0..nx {
                if src[j * nx + i].is_finite() {
                    continue;
                }
                let mut best = f32::INFINITY;
                for (di, dj) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (a, b) = (i as i32 + di, j as i32 + dj);
                    if a >= 0 && b >= 0 && (a as usize) < nx && (b as usize) < ny {
                        best = best.min(src[b as usize * nx + a as usize]);
                    }
                }
                if best.is_finite() {
                    g[j * nx + i] = best;
                    any = true;
                }
            }
        }
        if !any {
            break;
        }
    }
    for v in g.iter_mut() {
        if !v.is_finite() {
            *v = gmin;
        }
    }
    // separable morphological opening: erosion (min) then dilation (max) over a 2r+1 window
    let r = ((8.0 / cell).ceil() as usize).max(1);
    let filt = |src: &[f32], take_min: bool| -> Vec<f32> {
        let pick = |a: f32, b: f32| if take_min { a.min(b) } else { a.max(b) };
        let mut tmp = src.to_vec();
        for j in 0..ny {
            for i in 0..nx {
                let (a, b) = (i.saturating_sub(r), (i + r).min(nx - 1));
                tmp[j * nx + i] = (a..=b).map(|k| src[j * nx + k]).fold(if take_min { f32::INFINITY } else { f32::NEG_INFINITY }, pick);
            }
        }
        let mut out = tmp.clone();
        for j in 0..ny {
            for i in 0..nx {
                let (a, b) = (j.saturating_sub(r), (j + r).min(ny - 1));
                out[j * nx + i] = (a..=b).map(|k| tmp[k * nx + i]).fold(if take_min { f32::INFINITY } else { f32::NEG_INFINITY }, pick);
            }
        }
        out
    };
    let opened = filt(&filt(&g, true), false);
    // as in PMF: a cell is ground if its lowest point is close to the "opened" surface - the tolerance
    // grows with the local slope (the opening lowers the ground on slopes by slope * radius)
    let span = r as f32 * cell;
    let mut ground = opened.clone();
    for j in 0..ny {
        for i in 0..nx {
            let k = j * nx + i;
            let at = |a: usize, b: usize| opened[b * nx + a];
            let sx = (at((i + 1).min(nx - 1), j) - at(i.saturating_sub(1), j)).abs() / (2.0 * cell);
            let sy = (at(i, (j + 1).min(ny - 1)) - at(i, j.saturating_sub(1))).abs() / (2.0 * cell);
            let slope = sx.max(sy);
            if g[k] - opened[k] < 0.5 + slope * span {
                ground[k] = g[k];
            } else {
                ground[k] = opened[k] + slope * span * 0.5;
            }
        }
    }
    // per-cell roughness of the high points (above 2.5 m): roofs are flat (small variation within
    // a cell), tree crowns are "rough" (points at many heights in the same cell)
    let mut lo = vec![f32::INFINITY; nx * ny];
    let mut hi = vec![f32::NEG_INFINITY; nx * ny];
    for p in pos {
        let k = idx(p);
        if p[2] - ground[k] > 2.5 {
            lo[k] = lo[k].min(p[2]);
            hi[k] = hi[k].max(p[2]);
        }
    }
    // green relative to brightness (also the leaves in the shade, dark)
    let greenish = |c: &[u8; 4]| -> bool {
        let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
        let s = (r + g + b).max(1.0);
        (2.0 * g - r - b) / s > 0.06 && g >= r * 0.95
    };
    // typical roof: red / brick or grey / white (neutral, bright)
    let roofish = |c: &[u8; 4]| -> bool {
        let (r, g, b) = (c[0] as f32, c[1] as f32, c[2] as f32);
        let reddish = r > g * 1.15 && r > b * 1.15;
        let neutral = (r - g).abs() < 18.0 && (g - b).abs() < 22.0 && r + g + b > 300.0;
        reddish || neutral
    };
    pos.iter()
        .zip(col)
        .map(|(p, c)| {
            let k = idx(p);
            let h = p[2] - ground[k];
            if h < 0.3 {
                return 2;
            }
            let green = has_rgb && greenish(c);
            if h > 2.5 {
                let rough = hi[k] - lo[k] > 1.2;
                if (green || rough) && !(has_rgb && roofish(c) && !rough) {
                    return 5;
                }
                if has_rgb || !rough {
                    return 6;
                }
                return 1;
            }
            if green {
                if h < 0.5 {
                    3
                } else {
                    4
                }
            } else {
                1
            }
        })
        .collect()
}

/// Statistics of the LAS attributes for one class.
#[derive(Clone)]
struct ClassStats {
    n: u64,
    isum: u64,
    imin: u32,
    imax: u32,
    single: u64,
    first: u64,
    last: u64,
    max_returns: u8,
    gps_min: f64,
    gps_max: f64,
    zmin: f64,
    zmax: f64,
}

impl Default for ClassStats {
    fn default() -> Self {
        ClassStats { n: 0, isum: 0, imin: u32::MAX, imax: 0, single: 0, first: 0, last: 0, max_returns: 0, gps_min: f64::INFINITY, gps_max: f64::NEG_INFINITY, zmin: f64::INFINITY, zmax: f64::NEG_INFINITY }
    }
}

impl ClassStats {
    fn add(&mut self, intensity: u32, rn: u8, nr: u8, gps: Option<f64>, z: f64) {
        self.n += 1;
        self.isum += intensity as u64;
        self.imin = self.imin.min(intensity);
        self.imax = self.imax.max(intensity);
        if nr <= 1 {
            self.single += 1;
        }
        if rn <= 1 {
            self.first += 1;
        }
        if rn >= nr && nr > 0 {
            self.last += 1;
        }
        self.max_returns = self.max_returns.max(nr);
        if let Some(t) = gps.filter(|t| t.is_finite()) {
            self.gps_min = self.gps_min.min(t);
            self.gps_max = self.gps_max.max(t);
        }
        self.zmin = self.zmin.min(z);
        self.zmax = self.zmax.max(z);
    }
}

/// The ASPRS class name (LAS 1.4, R15).
pub fn asprs_class(c: u8) -> &'static str {
    match c {
        0 => "Never classified",
        1 => "Unclassified",
        2 => "Ground",
        3 => "Low vegetation",
        4 => "Medium vegetation",
        5 => "High vegetation",
        6 => "Building",
        7 => "Low noise",
        8 => "Model key-point",
        9 => "Water",
        10 => "Rail",
        11 => "Road surface",
        12 => "Overlap",
        13 => "Wire - guard",
        14 => "Wire - conductor",
        15 => "Transmission tower",
        16 => "Wire - connector",
        17 => "Bridge deck",
        18 => "High noise",
        19 => "Overhead structure",
        20 => "Ignored ground",
        21 => "Snow",
        22 => "Temporal exclusion",
        _ => "User class",
    }
}

#[cfg(test)]
mod las_tests {
    use super::*;

    /// LAZ: compressed with LASzip (crate `laz`), then opened as LAS - the same points and colours.
    #[test]
    fn laz_roundtrip() {
        use laz::{LasZipCompressor, LazItemRecordBuilder, LazVlr};
        let n = 500u32;
        let mut pts = Vec::new();
        for i in 0..n as i32 {
            let mut r = vec![0u8; 26];
            r[0..4].copy_from_slice(&(i * 10).to_le_bytes());
            r[4..8].copy_from_slice(&(i * 20).to_le_bytes());
            r[8..12].copy_from_slice(&(i * 5).to_le_bytes());
            r[12..14].copy_from_slice(&(i as u16 * 3).to_le_bytes());
            r[15] = (i % 7) as u8; // classification
            r[20..22].copy_from_slice(&65535u16.to_le_bytes());
            pts.extend_from_slice(&r);
        }
        let vlr = LazVlr::from_laz_items(LazItemRecordBuilder::default_for_point_format_id(2, 0).unwrap());
        let mut vlr_data = Vec::new();
        vlr.write_to(&mut vlr_data).unwrap();
        // like a real LAZ writer: the compressor starts at the data position in the file (the chunk table is absolute)
        let pre = 227 + 54 + vlr_data.len();
        let mut cur = std::io::Cursor::new(vec![0u8; pre]);
        cur.set_position(pre as u64);
        let mut comp = LasZipCompressor::new(cur, vlr.clone()).unwrap();
        comp.compress_many(&pts).unwrap();
        comp.done().unwrap();
        let data = comp.into_inner().into_inner()[pre..].to_vec();
        let mut b = vec![0u8; 227];
        b[..4].copy_from_slice(b"LASF");
        b[24] = 1;
        b[25] = 2;
        b[94..96].copy_from_slice(&227u16.to_le_bytes());
        let offset = 227 + 54 + vlr_data.len();
        b[96..100].copy_from_slice(&(offset as u32).to_le_bytes());
        b[100..104].copy_from_slice(&1u32.to_le_bytes());
        b[104] = 2 | 0x80;
        b[105..107].copy_from_slice(&26u16.to_le_bytes());
        b[107..111].copy_from_slice(&n.to_le_bytes());
        for (k, v) in [0.001f64, 0.001, 0.001, 0.0, 0.0, 0.0].iter().enumerate() {
            b[131 + k * 8..139 + k * 8].copy_from_slice(&v.to_le_bytes());
        }
        let mut h = vec![0u8; 54];
        h[2..16].copy_from_slice(b"laszip encoded");
        h[18..20].copy_from_slice(&22204u16.to_le_bytes());
        h[20..22].copy_from_slice(&(vlr_data.len() as u16).to_le_bytes());
        b.extend_from_slice(&h);
        b.extend_from_slice(&vlr_data);
        b.extend_from_slice(&data);
        let plain = laz_to_las(&b).unwrap();
        assert_eq!(plain[104], 2);
        assert_eq!(&plain[offset..offset + pts.len()], &pts[..]);
        let (m, c) = parse_las(&plain, &|_, _| {}).unwrap();
        assert_eq!(c.pos.len(), n as usize);
        // class i % 7 -> 7 elements (Never classified .. Low noise), one per class
        assert_eq!(m.elements.len(), 7);
        assert_eq!(c.scans.len(), 7);
        assert_eq!(m.elements[2].name, "Ground");
        assert!(m.elements[2].props.iter().any(|p| &*p.name == "Intensity min / mean / max"));
        assert_eq!(c.scans.iter().map(|s| s.2).sum::<u32>(), n);

        // the file reader streams the points in blocks: the same cloud as from memory, for the LAZ and the plain LAS
        let dir = std::env::temp_dir().join(format!("mb_las_stream_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (laz_p, las_p) = (dir.join("a.laz"), dir.join("a.las"));
        std::fs::write(&laz_p, &b).unwrap();
        std::fs::write(&las_p, &plain).unwrap();
        for p in [&laz_p, &las_p] {
            let (m2, c2) = read_las(&p.to_string_lossy(), &|_, _| {}).unwrap();
            assert_eq!(c2.pos, c.pos, "{p:?}: positions");
            assert_eq!(c2.col, c.col, "{p:?}: colours");
            assert_eq!(c2.scans, c.scans, "{p:?}: scans");
            assert_eq!(m2.elements.len(), m.elements.len());
        }
        // a file cut in the middle of the points: an error or the points read so far - never a crash
        let cut = dir.join("cut.laz");
        for keep in [offset + 3, offset + data.len() / 2, b.len() - 1] {
            std::fs::write(&cut, &b[..keep]).unwrap();
            let _ = read_las(&cut.to_string_lossy(), &|_, _| {});
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ground (on a gentle slope) + a 6 m building (grey) + a green tree -> ground / building / high vegetation.
    #[test]
    fn auto_classification_ground_building_tree() {
        let mut pos = Vec::new();
        let mut col = Vec::new();
        for i in 0..60 {
            for j in 0..60 {
                let (x, y) = (i as f32, j as f32);
                let z = 0.05 * x; // 5% slope
                pos.push([x, y, z]);
                col.push([120, 110, 90, 255]);
            }
        }
        // 10 x 10 m building, roof 6 m above the ground
        for i in 0..20 {
            for j in 0..20 {
                let (x, y) = (20.0 + i as f32 * 0.5, 20.0 + j as f32 * 0.5);
                pos.push([x, y, 0.05 * x + 6.0]);
                col.push([150, 150, 155, 255]);
            }
        }
        // the crown of a tree (green) at 4-5 m
        for k in 0..200 {
            let a = k as f32 * 0.7;
            pos.push([45.0 + a.cos() * 1.5, 45.0 + a.sin() * 1.5, 0.05 * 45.0 + 4.0 + (k % 10) as f32 * 0.1]);
            col.push([60, 140, 50, 255]);
        }
        let c = auto_classify(&pos, &col, true);
        let count = |k: u8, r: std::ops::Range<usize>| c[r].iter().filter(|x| **x == k).count();
        assert!(count(2, 0..3600) > 3500, "ground on the slope");
        assert_eq!(count(6, 3600..4000), 400, "building roof");
        assert_eq!(count(5, 4000..4200), 200, "tree = high vegetation");
    }

    /// E57: two scans -> each becomes a group (level) with the elements per class; the points stay in their scan.
    #[test]
    fn e57_scans_split_by_class() {
        let mut pos = Vec::new();
        let mut col = Vec::new();
        // scan 1: ground 40 x 40; scan 2: ground + an 8 x 8 building at 5 m
        for i in 0..40 {
            for j in 0..40 {
                pos.push([i as f32, j as f32, 0.0]);
                col.push([120, 110, 90, 255]);
            }
        }
        let n1 = pos.len();
        for i in 0..40 {
            for j in 0..40 {
                pos.push([i as f32 + 0.5, j as f32 + 0.5, 0.0]);
                col.push([120, 110, 90, 255]);
            }
        }
        for i in 0..16 {
            for j in 0..16 {
                pos.push([10.0 + i as f32 * 0.5, 10.0 + j as f32 * 0.5, 5.0]);
                col.push([200, 70, 50, 255]);
            }
        }
        let n2 = pos.len() - n1;
        let mut cloud = RawCloud { base: DVec3::ZERO, pos, col, scans: vec![(0, 0, n1 as u32), (1, n1 as u32, n2 as u32)] };
        let el = |n: &str| RawElement { name: n.into(), ifc_type: "PointCloudScan".into(), guid: String::new(), storey: String::new(), props: vec![Prop { group: "Point cloud".into(), name: "Points".into(), value: "0".into() }], tris: Vec::new(), colors: Vec::new(), default_hidden: false };
        let mut raw = RawModel { lines: None, elements: vec![el("Scan A"), el("Scan B")], info: Vec::new(), warnings: Vec::new() };
        classify_scans(&mut raw, &mut cloud, true);
        let names: Vec<(String, String)> = raw.elements.iter().map(|e| (e.storey.clone(), e.name.clone())).collect();
        assert!(names.contains(&("Scan A".into(), "Ground".into())), "{names:?}");
        assert!(names.contains(&("Scan B".into(), "Building".into())), "{names:?}");
        assert!(!names.contains(&("Scan A".into(), "Building".into())));
        assert_eq!(cloud.scans.iter().map(|s| s.2 as usize).sum::<usize>(), n1 + n2);
        // each range stays in its scan
        for (e, first, n) in &cloud.scans {
            let scan = &raw.elements[*e as usize].storey;
            assert!(if scan == "Scan A" { (*first + *n) as usize <= n1 } else { *first as usize >= n1 });
        }
    }

    #[test]
    fn las_points_with_scale_offset_and_rgb() {
        // LAS 1.2 header, format 2 (XYZ + intensity + ... + RGB), 3 points
        let mut b = vec![0u8; 227];
        b[..4].copy_from_slice(b"LASF");
        b[24] = 1;
        b[25] = 2;
        b[94..96].copy_from_slice(&227u16.to_le_bytes());
        b[96..100].copy_from_slice(&227u32.to_le_bytes());
        b[104] = 2;
        b[105..107].copy_from_slice(&26u16.to_le_bytes());
        b[107..111].copy_from_slice(&3u32.to_le_bytes());
        for (k, v) in [0.001f64, 0.001, 0.001, 500000.0, 4000000.0, 100.0].iter().enumerate() {
            b[131 + k * 8..139 + k * 8].copy_from_slice(&v.to_le_bytes());
        }
        for i in 0..3i32 {
            let mut r = vec![0u8; 26];
            r[0..4].copy_from_slice(&(i * 1000).to_le_bytes());
            r[4..8].copy_from_slice(&(i * 2000).to_le_bytes());
            r[8..12].copy_from_slice(&(i * 500).to_le_bytes());
            r[20..22].copy_from_slice(&65535u16.to_le_bytes());
            b.extend_from_slice(&r);
        }
        let (raw, c) = parse_las(&b, &|_, _| {}).unwrap();
        assert_eq!(raw.elements.len(), 1);
        assert_eq!(c.pos.len(), 3);
        assert_eq!(c.base, DVec3::new(500000.0, 4000000.0, 100.0));
        // the (shuffled) points cover 0..2 m on X, 0..4 m on Y
        let maxx = c.pos.iter().map(|p| p[0]).fold(0.0f32, f32::max);
        let maxy = c.pos.iter().map(|p| p[1]).fold(0.0f32, f32::max);
        assert!((maxx - 2.0).abs() < 1e-4 && (maxy - 4.0).abs() < 1e-4);
        assert!(c.col.iter().all(|k| k[0] == 255 && k[1] == 0));
        b[104] |= 0x80;
        assert!(parse_las(&b, &|_, _| {}).err().unwrap_or_default().contains("LAZ"));
    }
}

/// The decompressed size (bytes) the header asks for, or an error when it cannot be right: LASzip
/// compresses about 7-10 times, so 20x the file size is generous; 3 GiB is a hard ceiling (a 33 M point
/// scan of 34-byte records is 1.1 GB, which the old 1 GiB ceiling rejected).
fn laz_points_bytes(file_len: usize, count: usize, rec: usize) -> Result<usize, String> {
    const MAX_LAZ_BYTES: usize = 3 * 1024 * 1024 * 1024;
    let bad = || "LAZ: the point count does not match the file (damaged header).".to_string();
    let max_points = file_len.saturating_mul(20).min(MAX_LAZ_BYTES) / rec.max(1);
    if count > max_points {
        return Err(bad());
    }
    count.checked_mul(rec).ok_or_else(bad)
}

#[cfg(test)]
mod laz_budget_tests {
    use super::laz_points_bytes;

    #[test]
    fn a_big_real_scan_is_accepted() {
        // G_Sw_Anny.laz: 218 MB, 33 066 000 points of 34 bytes = 1.12 GB decompressed
        assert_eq!(laz_points_bytes(218_636_181, 33_066_000, 34), Ok(33_066_000 * 34));
    }

    #[test]
    fn a_damaged_chunk_count_is_rejected_before_the_table_is_reserved() {
        // point data at 0: the table offset (16), then at 16 the version and the number of chunks
        let mut b = vec![0u8; 1000];
        b[..8].copy_from_slice(&16i64.to_le_bytes());
        let check = |b: &[u8]| super::laz_check_chunk_table(&mut std::io::Cursor::new(b), 0, b.len() as u64, 26);
        b[20..24].copy_from_slice(&3u32.to_le_bytes());
        assert!(check(&b).is_ok());
        b[20..24].copy_from_slice(&3_734_096_560u32.to_le_bytes());
        assert!(check(&b).is_err());
    }

    #[test]
    fn a_damaged_header_is_rejected_without_a_huge_allocation() {
        // a 100 MB file cannot hold 10 GB of points
        assert!(laz_points_bytes(100_000_000, 300_000_000, 34).is_err());
        // above the hard ceiling even for a big file
        assert!(laz_points_bytes(usize::MAX / 64, 200_000_000, 34).is_err());
        assert!(laz_points_bytes(1000, usize::MAX, 34).is_err());
    }
}
