//! Navisworks NWD / NWC read directly, without Navisworks: the selection tree, the properties, the triangles and the
//! colours. The file layout follows the format notes of NwcIO (https://github.com/IOExtend/NwcIO, MIT), see
//! THIRD_PARTY.md.
//!
//! The geometry is read in 64 KB pieces, at random, by all cores: a 1.3 GB file does not have to fit in memory, and a
//! model over the triangle budget is simplified element by element while it is read.
//!
//! Every check that fails is an error: the caller then opens the file through the installed Navisworks, so a layout
//! this reader does not know never shows up as wrong geometry.
use crate::model::{shared_text, Prop, RawElement, RawModel};
use glam::DVec3;
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::File;

const NONE: u32 = u32::MAX;
/// an object with more geometry nodes than this is split into them (the same rule as the Navisworks add-in)
const SPLIT_ABOVE: usize = 50;
/// the tree is walked and parsed recursively
const MAX_DEPTH: usize = 256;

// ------------------------------------------------------------------ container
/// one named segment of the file
struct Seg {
    name: String,
    off: u64,
    len: u64,
    /// the compressed length of the last stream of a segment made of several
    last: u64,
}

struct Nwd {
    file: File,
    segs: Vec<Seg>,
}

fn read_at(f: &File, off: u64, buf: &mut [u8]) -> Result<(), String> {
    let mut done = 0;
    while done < buf.len() {
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(f, &mut buf[done..], off + done as u64);
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(f, &mut buf[done..], off + done as u64);
        match n {
            Ok(0) => return Err("the file is truncated".into()),
            Ok(n) => done += n,
            Err(e) => return Err(format!("cannot read the file: {e}")),
        }
    }
    Ok(())
}

/// The bytes of a segment, `limit` guards the allocation against a damaged directory.
fn read_vec(f: &File, off: u64, len: u64) -> Result<Vec<u8>, String> {
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    if off.checked_add(len).is_none_or(|e| e > size) {
        return Err("a segment passes the end of the file".into());
    }
    let mut v = vec![0u8; len as usize];
    read_at(f, off, &mut v)?;
    Ok(v)
}

fn inflate(b: &[u8]) -> Result<Vec<u8>, String> {
    // 4 GB: far above the largest stream met (400 MB in a 1.3 GB file), below what a damaged file could ask for
    miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(b, u32::MAX as usize)
        .map_err(|e| format!("damaged stream: {e:?}"))
}

fn le32(b: &[u8], p: usize) -> Result<i32, String> {
    b.get(p..p + 4)
        .map(|s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "unexpected end of data".into())
}

impl Nwd {
    fn open(path: &str) -> Result<Nwd, String> {
        let file = File::open(path).map_err(|e| format!("cannot open the file: {e}"))?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        let head = read_vec(&file, 0, size.min(80))?;
        let line = String::from_utf8_lossy(&head);
        if line.starts_with("#LcUStream") && !line.contains("lichunk-008") {
            return Err("saved by an old Navisworks (only the 2016 and newer layouts are read); save it again from Navisworks".into());
        }
        let tail = size.min(512);
        let t = read_vec(&file, size - tail, tail)?;
        // the end of the file: directory checksum (8), offset of the directory (8), the first header line again
        let at = t
            .windows(10)
            .rposition(|w| w == b"#LcUStream")
            .ok_or("not a Navisworks file")?;
        let dir = at
            .checked_sub(8)
            .and_then(|p| t.get(p..p + 8))
            .ok_or("no directory")?;
        let dir = u64::from_le_bytes(dir.try_into().map_err(|_| "no directory")?);
        let end = size - tail + at as u64 - 16;
        if dir >= end {
            return Err("bad directory offset".into());
        }
        let d = read_vec(&file, dir, end - dir)?;
        let nl = d
            .iter()
            .position(|&c| c == b'\n')
            .ok_or("bad directory header")?;
        let z = d.get(nl + 8..).ok_or("bad directory header")?;
        let d = inflate(z)?;
        if le32(&d, 0)? != -1 {
            return Err("bad directory".into());
        }
        let n = le32(&d, 4)?;
        let mut p = 8;
        let mut segs = Vec::new();
        for _ in 0..n {
            let l = le32(&d, p)? as usize;
            let name = String::from_utf8_lossy(
                d.get(p + 4..p.saturating_add(4).saturating_add(l))
                    .ok_or("bad directory")?,
            )
            .into_owned();
            p += 4 + l.div_ceil(4) * 4;
            p += 4; // flags
            p += p % 8;
            let g = |o: usize| {
                d.get(o..o + 8)
                    .map(|s| u64::from_le_bytes(s.try_into().unwrap_or_default()))
                    .ok_or("bad directory")
            };
            let (off, len) = (g(p)?, g(p + 8)?);
            let last = le32(&d, p + 20)? as u64;
            p += 24;
            segs.push(Seg {
                name: name.rsplit('\\').next().unwrap_or("").to_string(),
                off,
                len,
                last,
            });
        }
        Ok(Nwd { file, segs })
    }

    fn seg(&self, name: &str) -> Result<Option<&Seg>, String> {
        let mut it = self.segs.iter().filter(|s| s.name == name);
        let first = it.next();
        match it.next() {
            Some(_) => Err(format!("more than one {name}")),
            None => Ok(first),
        }
    }

    /// a segment of one stream, inflated
    fn stream(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        match self.seg(name)? {
            Some(s) => Ok(Some(inflate(&read_vec(&self.file, s.off, s.len)?)?)),
            None => Ok(None),
        }
    }

    /// The last stream (the table of contents) of a segment of several.
    fn toc(&self, s: &Seg) -> Result<Vec<u8>, String> {
        let off = (s.off + s.len)
            .checked_sub(s.last)
            .filter(|o| *o >= s.off + 4)
            .ok_or_else(|| format!("bad {}", s.name))?;
        inflate(&read_vec(&self.file, off, s.last)?)
    }
}

// ------------------------------------------------------------------ object stream
/// A stream of objects: numbers are little-endian, f64 / i64 aligned to 8, an object is written once (id, class, body)
/// and then referred to by its id.
struct Rd {
    b: Vec<u8>,
    p: usize,
    seg: &'static str,
    /// class and index of every object met, NONE = not finished; the first has the id 100
    objs: Vec<(u16, u32)>,
    depth: usize,
}

enum Ptr {
    Null,
    Back(u16, u32),
    New(u16),
}

impl Rd {
    fn new(b: Vec<u8>, seg: &'static str) -> Rd {
        Rd {
            b,
            p: 0,
            seg,
            objs: Vec::new(),
            depth: 0,
        }
    }
    fn fail<T>(&self, what: impl std::fmt::Display) -> Result<T, String> {
        Err(format!("{} at byte {}: {what}", self.seg, self.p))
    }
    fn peek(&self, words: usize) -> Option<i32> {
        le32(&self.b, self.p + words * 4).ok()
    }
    fn i32(&mut self) -> Result<i32, String> {
        let Ok(v) = le32(&self.b, self.p) else {
            return self.fail("the end of the data");
        };
        self.p += 4;
        Ok(v)
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.i32()? as u32))
    }
    fn i64(&mut self) -> Result<i64, String> {
        if self.p % 8 == 4 && self.i32()? != 0 {
            return self.fail("alignment");
        }
        let Some(s) = self.b.get(self.p..self.p + 8) else {
            return self.fail("the end of the data");
        };
        let v = i64::from_le_bytes(s.try_into().unwrap_or_default());
        self.p += 8;
        Ok(v)
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_bits(self.i64()? as u64))
    }
    fn f64s(&mut self, n: usize) -> Result<(), String> {
        for _ in 0..n {
            self.f64()?;
        }
        Ok(())
    }
    /// a count of items of at least `min` bytes each
    fn count(&mut self, min: usize) -> Result<usize, String> {
        let n = self.i32()?;
        if n < 0 || (n as usize).saturating_mul(min) > self.b.len() - self.p {
            return self.fail(format!("bad count {n}"));
        }
        Ok(n as usize)
    }
    fn skip_padded(&mut self, n: i64) -> Result<std::ops::Range<usize>, String> {
        let left = self.b.len() - self.p;
        if n < 0 || n > left as i64 || (n as usize).div_ceil(4) * 4 > left {
            return self.fail("a text passes the end of the data");
        }
        let r = self.p..self.p + n as usize;
        self.p += (n as usize).div_ceil(4) * 4;
        Ok(r)
    }
    fn str(&mut self) -> Result<Option<std::ops::Range<usize>>, String> {
        match self.i32()? {
            -1 => Ok(None),
            n => Ok(Some(self.skip_padded(n as i64)?)),
        }
    }
    fn next(&self) -> i32 {
        100 + self.objs.len() as i32
    }
    fn obj(&self, id: i32) -> Option<(u16, u32)> {
        self.objs
            .get(usize::try_from(id.checked_sub(100)?).ok()?)
            .copied()
            .filter(|o| o.1 != NONE)
    }
    /// the next slot is a pointer to an object of this class
    fn next_is(&self, class: u16) -> bool {
        match (self.peek(0), self.peek(1)) {
            (Some(l), Some(c)) if l == self.next() => c == class as i32,
            (Some(1), Some(id)) => self.obj(id).is_some_and(|o| o.0 == class),
            _ => false,
        }
    }
    fn words_are(&self, w: &[i32]) -> bool {
        w.iter().enumerate().all(|(i, v)| self.peek(i) == Some(*v))
    }
    fn ptr(&mut self, allowed: &[u16]) -> Result<Ptr, String> {
        let lead = self.i32()?;
        if lead == 0 {
            return Ok(Ptr::Null);
        }
        let r = if lead == 1 {
            let id = self.i32()?;
            match self.obj(id) {
                Some((c, i)) => Ptr::Back(c, i),
                None => return self.fail(format!("reference to the unknown object {id}")),
            }
        } else if lead == self.next() {
            Ptr::New(self.i32()? as u16)
        } else {
            return self.fail(format!("bad pointer {lead}"));
        };
        let (Ptr::Back(c, _) | Ptr::New(c)) = &r else {
            return Ok(r);
        };
        if !allowed.contains(c) {
            return self.fail(format!("unexpected class {c}"));
        }
        Ok(r)
    }
    /// registers a new object; `close` gives it its index once its body is read
    fn begin(&mut self, class: u16) -> Result<usize, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.fail("too deep");
        }
        self.objs.push((class, NONE));
        Ok(self.objs.len() - 1)
    }
    fn close(&mut self, slot: usize, idx: u32) {
        self.depth -= 1;
        self.objs[slot].1 = idx;
    }
    /// only zeros up to the next multiple of 8, then the end
    fn end(&self) -> Result<(), String> {
        if self.b.len() - self.p >= 8 || self.b[self.p..].iter().any(|&c| c != 0) {
            return self.fail("data after the end");
        }
        Ok(())
    }
}

/// Class 185, the appearance as JSON with embedded files: skipped.
fn skip_asset(r: &mut Rd) -> Result<(), String> {
    r.str()?;
    r.str()?;
    for _ in 0..r.count(12)? {
        r.str()?;
        let embedded = r.i32()?;
        r.str()?;
        match embedded {
            0 => {}
            1 => {
                r.str()?;
                let n = r.i64()?;
                r.skip_padded(n)?;
            }
            _ => return r.fail("bad appearance file"),
        }
    }
    Ok(())
}

/// Class 182 / 183, the older appearance: skipped.
fn skip_old_asset(r: &mut Rd, class: u16) -> Result<(), String> {
    fn sub(r: &mut Rd, class: u16) -> Result<(), String> {
        if let Ptr::New(c) = r.ptr(&[class])? {
            let s = r.begin(c)?;
            skip_old_asset(r, c)?;
            r.close(s, 0);
        }
        Ok(())
    }
    if class == 183 {
        for _ in 0..3 {
            r.str()?;
        }
        return sub(r, 183);
    }
    r.str()?;
    r.str()?;
    for _ in 0..r.count(24)? {
        let ty = r.i32()?;
        r.i32()?;
        r.str()?;
        let choices = r.count(if ty == 9 || ty == 15 { 8 } else { 0 })?;
        r.i32()?;
        for _ in 0..r.count(8)? {
            sub(r, 182)?;
        }
        match ty {
            2 | 6 => {
                r.i32()?;
            }
            4 => r.f64s(4)?,
            8 => r.f64s(1)?,
            9 => r.f64s(choices)?,
            10 | 12 => {
                r.str()?;
            }
            11 => {}
            15 => {
                r.i32()?;
                for _ in 0..choices {
                    r.i32()?;
                    r.str()?;
                }
            }
            _ => return r.fail(format!("appearance value of type {ty}")),
        }
    }
    sub(r, 183)?;
    r.skip_padded(16)?;
    for _ in 0..3 {
        for _ in 0..r.count(4)? {
            r.str()?;
        }
    }
    for _ in 0..3 {
        r.str()?;
    }
    Ok(())
}

/// An appearance slot: an object here, or the number of one in the shared stream of `shared` objects.
fn skip_appearance(r: &mut Rd, shared: i32) -> Result<(), String> {
    let lead = r.peek(0).unwrap_or(0);
    let by_number =
        lead >= 2 && !r.next_is(185) && !r.next_is(182) && (lead < 100 || lead < shared);
    if by_number {
        if lead >= shared {
            return r.fail(format!("shared appearance {lead} of {shared}"));
        }
        r.i32()?;
        return Ok(());
    }
    if let Ptr::New(c) = r.ptr(&[182, 185])? {
        let s = r.begin(c)?;
        if c == 185 {
            skip_asset(r)?;
        } else {
            skip_old_asset(r, c)?;
        }
        r.close(s, 0);
    }
    Ok(())
}

// ------------------------------------------------------------------ the tree
#[derive(Default)]
struct Node {
    /// 22 = leaf (geometry), 53 = group, 32 = file
    class: u16,
    name: u32,
    /// class name shown to the user, and the internal one
    user: u32,
    flags: i32,
    /// 1-based index in the GUID table, 0 = none
    guid: u32,
    /// range in `Tree::node_tabs`
    tabs: std::ops::Range<u32>,
    /// range in `Tree::kids`
    kids: std::ops::Range<u32>,
    material: u32,
    /// metres per length unit (files), 0 = unknown
    unit: f64,
}

struct Tab {
    name: u32,
    /// range in `Tree::items`
    items: std::ops::Range<u32>,
}

#[derive(Default)]
struct Tree {
    /// shared with the properties of the model: a text of the file is kept once
    strs: Vec<crate::model::Txt>,
    ids: HashMap<Box<str>, u32>,
    /// (shown name, internal name)
    users: Vec<(u32, u32)>,
    tabs: Vec<Tab>,
    /// name, value, and the kind of number: 6 length, 7 angle, 10 area, 11 volume (0 = text)
    items: Vec<(u32, u32, i32)>,
    mats: Vec<u32>,
    nodes: Vec<Node>,
    node_tabs: Vec<u32>,
    kids: Vec<u32>,
    top: Vec<u32>,
    guids: usize,
    shared: i32,
    /// length unit of the files in the tree (metres per unit), from the last one read
    unit: Option<f64>,
    /// the properties used by one node only, in streams of their own: (number of roots, data)
    roots: Vec<(usize, Vec<u8>)>,
    root: Option<(Rd, usize)>,
}

fn unit_scale(code: i32) -> Option<f64> {
    Some(match code {
        0 => 1.0,
        1 => 0.01,
        2 => 0.001,
        3 => 0.3048,
        4 => 0.0254,
        5 => 0.9144,
        6 => 1000.0,
        7 => 1609.344,
        8 => 1e-6,
        9 => 0.0254e-3,
        10 => 0.0254e-6,
        _ => return None,
    })
}

/// days since 1970-01-01 -> year, month, day
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        yoe + era * 400 + i64::from(m <= 2),
        m,
        doy - (153 * mp + 2) / 5 + 1,
    )
}

fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

impl Tree {
    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&i) = self.ids.get(s) {
            return i;
        }
        let i = self.strs.len() as u32;
        self.strs.push(s.into());
        self.ids.insert(s.into(), i);
        i
    }
    /// the text itself, to be kept by a property
    fn arc(&self, i: u32) -> crate::model::Txt {
        self.strs.get(i as usize).cloned().unwrap_or_else(|| "".into())
    }
    fn text(&self, i: u32) -> &str {
        self.strs.get(i as usize).map_or("", |s| s)
    }
    /// NONE = no text
    fn str(&mut self, r: &mut Rd) -> Result<u32, String> {
        match r.str()? {
            Some(g) => {
                let s = String::from_utf8_lossy(&r.b[g]);
                Ok(self.intern(&s))
            }
            None => Ok(NONE),
        }
    }
    fn obj(&mut self, r: &mut Rd, allowed: &[u16]) -> Result<Option<(u16, u32)>, String> {
        match r.ptr(allowed)? {
            Ptr::Null => Ok(None),
            Ptr::Back(c, i) => Ok(Some((c, i))),
            Ptr::New(c) => {
                let s = r.begin(c)?;
                let i = self.body(r, c, s)?;
                r.close(s, i);
                Ok(Some((c, i)))
            }
        }
    }
    /// a name; NONE when the slot is empty
    fn user(&mut self, r: &mut Rd) -> Result<u32, String> {
        Ok(self.obj(r, &[52])?.map_or(NONE, |o| o.1))
    }
    fn shown(&self, user: u32) -> u32 {
        self.users.get(user as usize).map_or(NONE, |u| u.0)
    }
    fn one(&mut self, key: u32, label: u32, value: u32) -> u32 {
        let name = if label != NONE {
            label
        } else {
            self.shown(key)
        };
        let a = self.items.len() as u32;
        let shown = self.intern("Value");
        self.items.push((shown, value, 0));
        self.tabs.push(Tab {
            name,
            items: a..a + 1,
        });
        self.tabs.len() as u32 - 1
    }

    fn body(&mut self, r: &mut Rd, class: u16, slot: usize) -> Result<u32, String> {
        match class {
            22 | 32 | 53 => return self.node(r, class, slot),
            52 => {
                let u = (self.str(r)?, self.str(r)?);
                self.users.push(u);
                return Ok(self.users.len() as u32 - 1);
            }
            86 => return self.tab(r),
            31 => {
                let name = self.str(r)?;
                if r.next_is(52) {
                    self.user(r)?;
                    if r.i32()? != 0 {
                        return r.fail("material");
                    }
                    r.f64s(14)?;
                } else {
                    r.f64s(15)?;
                }
                self.mats.push(name);
                return Ok(self.mats.len() as u32 - 1);
            }
            39..=41 => {
                // a placement of the node: the fragments already hold theirs
                let name = r.str()?;
                if name.is_none() && r.next_is(52) {
                    self.user(r)?;
                } else {
                    r.i32()?;
                }
                r.i32()?;
                r.f64s(match class {
                    40 => 3,
                    41 => 7,
                    _ => 12,
                })?;
                if class == 39 {
                    r.i32()?;
                }
            }
            66 => {
                r.str()?;
                let key = self.user(r)?;
                r.i32()?;
                let v = r.i64()?.to_string();
                let v = self.intern(&v);
                return Ok(self.one(key, NONE, v));
            }
            70 => {
                let v = self.str(r)?;
                let key = self.user(r)?;
                r.i32()?;
                return Ok(self.one(key, NONE, v));
            }
            76 => {
                let label = self.str(r)?;
                let key = self.user(r)?;
                r.i32()?;
                let v = self.str(r)?;
                return Ok(self.one(key, label, v));
            }
            79 => {
                // links
                r.str()?;
                r.i32()?;
                r.i32()?;
                for _ in 0..r.count(16)? {
                    r.str()?;
                    r.str()?;
                    self.user(r)?;
                    let n = r.count(24)?;
                    r.f64s(n * 3)?;
                }
            }
            92 => {
                // who published the file
                r.str()?;
                self.user(r)?;
                r.i32()?;
                r.i32()?;
                for _ in 0..4 {
                    r.str()?;
                }
                r.i64()?;
                // published with a last day: Navisworks refuses the file after it, and so do we
                let last = r.i64()?;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                if last > 0 && last < now {
                    return Err(
                        "the author set an expiry date for this file and it has passed".into(),
                    );
                }
                for _ in 0..4 {
                    r.str()?;
                }
            }
            97 => {
                r.str()?;
                if r.i32()? != 0 || r.i32()? != 0 {
                    return r.fail("appearance");
                }
                for _ in 0..5 {
                    for _ in 0..r.count(8)? {
                        r.str()?;
                        for _ in 0..r.count(12)? {
                            r.str()?;
                            match r.i32()? {
                                3 => r.f64s(1)?,
                                7 => r.f64s(3)?,
                                10 => {
                                    r.str()?;
                                }
                                t => return r.fail(format!("appearance value of type {t}")),
                            }
                        }
                    }
                }
            }
            98 => {
                if r.str()?.is_some() || !r.words_are(&[0, 0, 1]) {
                    return r.fail("plane");
                }
                r.p += 12;
                r.str()?;
                for _ in 0..r.count(32)? {
                    r.str()?;
                    r.i32()?;
                    r.f64s(3)?;
                }
            }
            182 | 183 => skip_old_asset(r, class)?,
            185 => skip_asset(r)?,
            200 => {
                r.str()?;
                let (x, y) = (r.i32()?, r.i32()?);
                if x == 0 && y == 0 && (r.peek(0) == Some(0) || r.words_are(&[1, 0])) {
                    r.i32()?;
                } else {
                    skip_appearance(r, self.shared)?;
                }
            }
            27 => {
                // a light of a file
                if r.i32()? != 1 {
                    return r.fail("light");
                }
                skip_appearance(r, self.shared)?;
                r.i32()?;
                r.f64s(12)?;
            }
            c => return r.fail(format!("unknown class {c}")),
        }
        Ok(0)
    }

    /// a property tab
    fn tab(&mut self, r: &mut Rd) -> Result<u32, String> {
        let name = self.str(r)?;
        let user = self.user(r)?;
        r.i32()?;
        let a = self.items.len() as u32;
        for _ in 0..r.count(12)? {
            let key = self.user(r)?;
            let ty = r.i32()?;
            let v = match ty {
                0 => NONE,
                6 | 7 | 10 | 11 => {
                    // with all its digits: the unit is put by `describe`
                    let v = r.f64()?.to_string();
                    self.intern(&v)
                }
                1 => {
                    let v = num(r.f64()?);
                    self.intern(&v)
                }
                2 => {
                    let v = r.i32()?.to_string();
                    self.intern(&v)
                }
                3 => {
                    let v = if r.i32()? != 0 { "Yes" } else { "No" };
                    self.intern(v)
                }
                4 | 9 => self.str(r)?,
                5 => {
                    let t = r.i64()?;
                    let (y, m, d) = civil(t.div_euclid(86_400));
                    let s = t.rem_euclid(86_400);
                    let v = format!(
                        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
                        s / 3600,
                        s / 60 % 60,
                        s % 60
                    );
                    self.intern(&v)
                }
                8 => {
                    let u = self.user(r)?;
                    self.shown(u)
                }
                12 | 13 => {
                    let mut v = Vec::new();
                    for _ in 0..if ty == 12 { 3 } else { 2 } {
                        v.push(num(r.f64()?));
                    }
                    let v = v.join(", ");
                    self.intern(&v)
                }
                15 => {
                    let v = r.i64()?.to_string();
                    self.intern(&v)
                }
                t => return r.fail(format!("property of type {t}")),
            };
            let key = self.shown(key);
            if key != NONE && v != NONE && !self.text(v).is_empty() {
                self.items
                    .push((key, v, if matches!(ty, 6 | 7 | 10 | 11) { ty } else { 0 }));
            }
        }
        let name = if name != NONE { name } else { self.shown(user) };
        self.tabs.push(Tab {
            name,
            items: a..self.items.len() as u32,
        });
        Ok(self.tabs.len() as u32 - 1)
    }

    /// the next property tab from the streams of the properties used once
    fn take_root(&mut self) -> Result<u32, String> {
        loop {
            match self.root.take() {
                Some((r, 0)) => r.end()?,
                Some((mut r, n)) => {
                    let Ptr::New(c) = r.ptr(&[66, 70, 76, 79, 86, 92, 98])? else {
                        return r.fail("not a new object");
                    };
                    let s = r.begin(c)?;
                    let i = self.body(&mut r, c, s)?;
                    r.close(s, i);
                    self.root = Some((r, n - 1));
                    return Ok(if matches!(c, 79 | 92 | 98) { NONE } else { i });
                }
                None => match self.roots.pop() {
                    // the streams are kept in reverse order
                    Some((n, z)) => {
                        self.root = Some((Rd::new(inflate(&z)?, "LcOaPartitionProps"), n))
                    }
                    None => return Err("a property is missing".into()),
                },
            }
        }
    }

    fn node(&mut self, r: &mut Rd, class: u16, slot: usize) -> Result<u32, String> {
        if class == 32 {
            r.str()?;
        }
        let name = self.str(r)?;
        let user = self.user(r)?;
        let flags = r.i32()?;
        let guid = r.i32()?;
        if guid < 0 || guid as usize > self.guids {
            return r.fail("bad GUID index");
        }
        let mut tabs: Vec<u32> = Vec::new();
        let mut material = NONE;
        for _ in 0..r.count(4)? {
            match self.obj(r, &[31, 39, 40, 41, 66, 70, 76, 79, 86, 92, 97, 98, 200])? {
                Some((66 | 70 | 76 | 86, i)) => tabs.push(i),
                Some((31, i)) if material == NONE => material = self.mats[i as usize],
                Some(_) => {}
                None => match self.take_root()? {
                    NONE => {}
                    i => tabs.push(i),
                },
            }
        }
        let t0 = self.node_tabs.len() as u32;
        self.node_tabs.extend(&tabs);
        let mut kids = Vec::new();
        if class != 22 {
            for _ in 0..r.count(8)? {
                match self.obj(r, &[22, 32, 53])? {
                    Some((_, i)) => kids.push(i),
                    None => return r.fail("empty node"),
                }
            }
        }
        let unit = if class == 32 {
            self.file_trailer(r, 100 + slot as i32)?.unwrap_or(0.0)
        } else {
            0.0
        };
        let k0 = self.kids.len() as u32;
        self.kids.extend(&kids);
        self.nodes.push(Node {
            class,
            name,
            user,
            flags,
            guid: guid as u32,
            tabs: t0..t0 + tabs.len() as u32,
            kids: k0..k0 + kids.len() as u32,
            material,
            unit,
        });
        Ok(self.nodes.len() as u32 - 1)
    }

    fn file_trailer(&mut self, r: &mut Rd, id: i32) -> Result<Option<f64>, String> {
        if r.i32()? != 2 {
            return r.fail("file");
        }
        for _ in 0..r.count(8)? {
            self.obj(r, &[27])?;
        }
        r.f64s(3)?;
        r.i32()?;
        let (unit, _) = file_source(r)?;
        self.unit = unit.or(self.unit);
        if r.i32()? == 0
            && (r.next_is(32)
                || r.words_are(&[1, id])
                || (r.peek(0) == Some(1) && r.b.len() - r.p <= 8))
        {
            return Ok(unit);
        }
        r.i32()?;
        Ok(unit)
    }

    fn read(&mut self, b: Vec<u8>, has_props: bool) -> Result<(), String> {
        let mut r = Rd::new(b, "LcOpNwdLogicalHierarchy");
        let old = r.words_are(&[100])
            && r.peek(1).is_some_and(|n| n > 0)
            && r.words_are(&[100, r.peek(1).unwrap_or(0), 101, 32]);
        let k = if old && !has_props { 0 } else { r.count(4)? };
        let counts: Vec<usize> = (0..k).map(|_| r.count(0)).collect::<Result<_, _>>()?;
        if k != self.roots.len() {
            return r.fail(format!(
                "{k} property streams, {} in the file",
                self.roots.len()
            ));
        }
        for (s, n) in self.roots.iter_mut().zip(&counts) {
            s.0 = *n;
        }
        self.roots.reverse();
        if r.i32()? != 100 {
            return r.fail("no root");
        }
        r.objs.push((0, NONE));
        for _ in 0..r.count(8)? {
            match self.obj(&mut r, &[22, 32, 53])? {
                Some((_, i)) => self.top.push(i),
                None => return r.fail("empty node"),
            }
        }
        if r.i32()? != 1 {
            return r.fail("no end mark");
        }
        r.end()?;
        // every property found its node
        while let Some((rr, n)) = self.root.take().or_else(|| {
            self.roots
                .pop()
                .filter(|s| s.0 > 0)
                .map(|(n, _)| (Rd::new(Vec::new(), ""), n))
        }) {
            if n > 0 {
                return Err(format!("{n} properties without a node"));
            }
            rr.end()?;
        }
        self.ids = HashMap::new();
        Ok(())
    }
}

/// The source of a file in the tree: loader, version, units ... -> metres per unit, and the up and front
/// directions of the file.
fn file_source(r: &mut Rd) -> Result<(Option<f64>, [f64; 6]), String> {
    r.str()?;
    r.i32()?;
    let unit = unit_scale(r.i32()?);
    r.i32()?;
    let mut dirs = [0.0; 6];
    for d in dirs.iter_mut() {
        *d = r.f64()?;
    }
    r.i32()?;
    r.str()?;
    r.i32()?;
    r.str()?;
    r.f64s(7)?;
    Ok((unit, dirs))
}

/// The turn that puts a model with another axis up (Y in many CAD programs) on its feet; None = Z is up already.
fn upright(dirs: [f64; 6]) -> Option<glam::DMat3> {
    let (up, front) = (DVec3::from_slice(&dirs[..3]), DVec3::from_slice(&dirs[3..]));
    let unit = |v: DVec3| (v.length() - 1.0).abs() < 1e-6;
    if !unit(up) || !unit(front) || up.dot(front).abs() > 1e-6 || up.z > 1.0 - 1e-9 {
        return None;
    }
    Some(glam::DMat3::from_cols(front.cross(up), front, up).transpose())
}

/// The length unit of the whole file: the record at the end of `LcOpNwdPartition`. The record starts with the name of
/// the loader; what comes before it changes with the version, so the only place where it parses to the end is searched.
fn partition_unit(b: Vec<u8>) -> Option<(f64, [f64; 6])> {
    let n = b.len();
    let mut r = Rd::new(b, "LcOpNwdPartition");
    let mut found = None;
    for p in (n.saturating_sub(65_536) / 4 * 4..n).step_by(4) {
        // the name of the loader, -1 = none
        let len = le32(&r.b, p).ok()?;
        let name = usize::try_from(len)
            .ok()
            .filter(|l| (4..64).contains(l))
            .and_then(|l| r.b.get(p + 4..p + 4 + l));
        if len != -1 && !name.is_some_and(|s| s.iter().all(|c| c.is_ascii_graphic())) {
            continue;
        }
        if len == -1
            && !(le32(&r.b, p + 4).is_ok_and(|v| v > 0)
                && le32(&r.b, p + 12).is_ok_and(|a| matches!(a, 0 | 1)))
        {
            continue;
        }
        r.p = p;
        let Ok((Some(u), dirs)) = file_source(&mut r) else {
            continue;
        };
        if r.i32().is_ok() && r.i32().is_ok() && r.end().is_ok() {
            if found.is_some() {
                return None;
            }
            found = Some((u, dirs));
        }
    }
    found
}

// ------------------------------------------------------------------ fragments
/// One piece of geometry placed in the model.
struct Frag {
    /// the leaf it belongs to (its number in the walk of the tree)
    seq: u32,
    /// geometry record, 0-based
    rec: u32,
    prims: u32,
    place: u32,
    look: u32,
}

/// the images of the X, Y, Z axes and the translation
struct Place {
    m: [f32; 9],
    t: [f64; 3],
}

const UNIT: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Default)]
struct Frags {
    list: Vec<Frag>,
    places: Vec<Place>,
    looks: Vec<[u8; 4]>,
    /// record and centre
    geos: Vec<(u32, [f64; 3])>,
}

impl Frags {
    fn obj(&mut self, r: &mut Rd, allowed: &[u16], shared: i32) -> Result<Option<u32>, String> {
        match r.ptr(allowed)? {
            Ptr::Null => Ok(None),
            Ptr::Back(_, i) => Ok(Some(i)),
            Ptr::New(c) => {
                let s = r.begin(c)?;
                let i = self.body(r, c, shared)?;
                r.close(s, i);
                Ok(Some(i))
            }
        }
    }
    fn body(&mut self, r: &mut Rd, class: u16, shared: i32) -> Result<u32, String> {
        let t3 = |r: &mut Rd| -> Result<[f64; 3], String> {
            let t = [r.f64()?, r.f64()?, r.f64()?];
            if t.iter().all(|v| v.is_finite()) {
                Ok(t)
            } else {
                r.fail("bad placement")
            }
        };
        match class {
            14..=16 => {
                let t = t3(r)?;
                let mut m = UNIT;
                if class > 14 {
                    let q = glam::DQuat::from_xyzw(r.f64()?, r.f64()?, r.f64()?, r.f64()?);
                    let s = if class == 16 { r.f64()? } else { 1.0 };
                    let q = q.normalize();
                    if !q.is_finite() || !s.is_finite() || s == 0.0 {
                        return r.fail("bad placement");
                    }
                    m = (glam::DMat3::from_quat(q) * s)
                        .to_cols_array()
                        .map(|v| v as f32);
                }
                self.places.push(Place { m, t });
                Ok(self.places.len() as u32 - 1)
            }
            17 => {
                let mut m = [0f32; 9];
                for row in m.as_chunks_mut::<3>().0 {
                    for v in row.iter_mut() {
                        *v = r.f32()?;
                    }
                    if r.f32()? != 0.0 {
                        return r.fail("bad matrix");
                    }
                }
                if r.f32()? != 1.0 || m.iter().any(|v| !v.is_finite()) {
                    return r.fail("bad matrix");
                }
                let t = t3(r)?;
                self.places.push(Place { m, t });
                Ok(self.places.len() as u32 - 1)
            }
            55 => {
                let flags = r.i32()?;
                let Some(look) = self.obj(r, &[54], shared)? else {
                    return r.fail("no colour");
                };
                if flags & 32 != 0 {
                    let inline = r.peek(0) == Some(r.next());
                    skip_appearance(r, shared)?;
                    let n = r.next();
                    if flags & 64 != 0 {
                        if !matches!(r.i32()?, 0 | 1) {
                            return r.fail("appearance");
                        }
                    } else if inline && r.words_are(&[0, n, 93]) {
                        r.i32()?;
                    }
                }
                Ok(look)
            }
            54 => {
                let mut v = [0f32; 14];
                for x in v.iter_mut() {
                    *x = r.f32()?;
                }
                let c = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
                // at least 15 % opaque, like the add-ins: Revit glass is 100 % transparent and would vanish
                self.looks
                    .push([c(v[3]), c(v[4]), c(v[5]), c((1.0 - v[13]).max(0.15))]);
                Ok(self.looks.len() as u32 - 1)
            }
            93 => {
                for _ in 0..6 {
                    r.f32()?;
                }
                let c = t3(r)?;
                r.f32()?;
                r.i32()?;
                let rec = r.i32()?;
                if rec < 1 {
                    return r.fail("bad geometry number");
                }
                self.geos.push((rec as u32 - 1, c));
                Ok(self.geos.len() as u32 - 1)
            }
            c => r.fail(format!("unknown class {c}")),
        }
    }
    fn read(b: Vec<u8>, shared: i32, records: usize) -> Result<Frags, String> {
        let mut r = Rd::new(b, "LcOpNwdFragments");
        let mut f = Frags::default();
        let n = r.count(40)?;
        if r.words_are(&[0, 100, 13]) {
            r.i32()?;
        }
        f.list.reserve_exact(n);
        for _ in 0..n {
            let Ptr::New(13) = r.ptr(&[13])? else {
                return r.fail("not a new fragment");
            };
            let s = r.begin(13)?;
            r.f64()?;
            let prims = r.i32()? as u32;
            r.i32()?;
            r.i32()?;
            let seq = r.i32()? as u32;
            let place = f.obj(&mut r, &[14, 15, 16, 17], shared)?;
            let Some(look) = f.obj(&mut r, &[55], shared)? else {
                return r.fail("no appearance");
            };
            let Some(geo) = f.obj(&mut r, &[93], shared)? else {
                return r.fail("no geometry");
            };
            r.close(s, 0);
            let (rec, centre) = f.geos[geo as usize];
            let place = place.unwrap_or_else(|| {
                f.places.push(Place { m: UNIT, t: centre });
                f.places.len() as u32 - 1
            });
            if rec as usize >= records || f.list.last().is_some_and(|p| p.seq > seq) {
                return r.fail("bad fragment");
            }
            f.list.push(Frag {
                seq,
                rec,
                prims,
                place,
                look,
            });
        }
        r.end()?;
        f.geos = Vec::new();
        Ok(f)
    }
}

// ------------------------------------------------------------------ geometry
/// The geometry records, cut out of 64 KB chunks that are read when needed.
struct Geo<'a> {
    file: &'a File,
    /// offset in the file of every chunk, plus the end of the last
    chunks: Vec<u64>,
    chunk: usize,
    /// offset of every record in the inflated chunks, plus the end of the last
    recs: Vec<u64>,
    /// bits of a normal (16 in a NWC, 8 in a NWD)
    normal_bits: usize,
}

/// the last chunks read by a thread, and the mesh of the record read last
#[derive(Default)]
struct Scratch {
    chunks: Vec<(usize, Vec<u8>)>,
    turn: usize,
    rec: Vec<u8>,
    verts: Vec<[f32; 3]>,
    tris: Vec<[u32; 3]>,
    map: Vec<i32>,
    lens: Vec<i32>,
    corners: Vec<i32>,
}

impl<'a> Geo<'a> {
    fn open(nwd: &'a Nwd, seg: &Seg) -> Result<Geo<'a>, String> {
        let head = read_vec(&nwd.file, seg.off, 4)?;
        let chunk = le32(&head, 0)? as usize;
        let t = nwd.toc(seg)?;
        let (n, ch) = (le32(&t, 0)?, le32(&t, 4)?);
        if n < 0
            || ch < 0
            || t.len() < 8 + 4 * (n as usize + ch as usize)
            || !(1..=1 << 24).contains(&chunk)
        {
            return Err("bad geometry index".into());
        }
        let mut chunks = vec![seg.off + 4];
        for i in 0..ch as usize {
            chunks.push(chunks[i] + le32(&t, 8 + 4 * i)? as u32 as u64);
        }
        let mut recs = vec![0u64];
        for i in 0..n as usize {
            recs.push(recs[i] + le32(&t, 8 + 4 * (ch as usize + i))? as u32 as u64);
        }
        if chunks[ch as usize] != seg.off + seg.len - seg.last
            || recs[n as usize].div_ceil(chunk as u64) != ch as u64
        {
            return Err("the geometry index does not match the geometry".into());
        }
        let mut g = Geo {
            file: &nwd.file,
            chunks,
            chunk,
            recs,
            normal_bits: 16,
        };
        // the width of the normals is not written anywhere: the one that reads the records to their end
        let some = g.count().min(400);
        let mut s = Scratch::default();
        let good = |g: &Geo, s: &mut Scratch| {
            (0..some)
                .filter(|i| g.mesh(i * g.count() / some.max(1), s).is_ok())
                .count()
        };
        let wide = good(&g, &mut s);
        if wide < some {
            g.normal_bits = 8;
            if good(&g, &mut s) < wide {
                g.normal_bits = 16;
            }
        }
        Ok(g)
    }

    fn count(&self) -> usize {
        self.recs.len() - 1
    }

    /// the bytes of a record, in `s.rec`
    fn bytes(&self, i: usize, s: &mut Scratch) -> Result<(), String> {
        let (mut p, end) = (self.recs[i], self.recs[i + 1]);
        s.rec.clear();
        while p < end {
            let c = (p / self.chunk as u64) as usize;
            let at = match s.chunks.iter().position(|x| x.0 == c) {
                Some(k) => k,
                None => {
                    let z = read_vec(
                        self.file,
                        self.chunks[c],
                        self.chunks[c + 1] - self.chunks[c],
                    )?;
                    let d = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&z, self.chunk)
                        .map_err(|e| format!("damaged geometry: {e:?}"))?;
                    if c + 2 < self.chunks.len() && d.len() != self.chunk {
                        return Err("unexpected geometry chunk size".into());
                    }
                    if s.chunks.len() < 16 {
                        s.chunks.push((c, d));
                        s.chunks.len() - 1
                    } else {
                        s.turn = (s.turn + 1) % 16;
                        s.chunks[s.turn] = (c, d);
                        s.turn
                    }
                }
            };
            let d = &s.chunks[at].1;
            let a = (p % self.chunk as u64) as usize;
            let n = (d.len().saturating_sub(a)).min((end - p) as usize);
            if n == 0 {
                return Err("damaged geometry chunk".into());
            }
            s.rec.extend_from_slice(&d[a..a + n]);
            p += n as u64;
        }
        Ok(())
    }

    /// Reads a record into `s.verts` / `s.tris` (none for lines, points and texts).
    fn mesh(&self, i: usize, s: &mut Scratch) -> Result<(), String> {
        self.bytes(i, s)?;
        let rec = std::mem::take(&mut s.rec);
        s.verts.clear();
        s.tris.clear();
        let r = record(&rec, self.normal_bits, s);
        s.rec = rec;
        r.map_err(|e| format!("geometry record {i}: {e}"))
    }
}

/// `n` values coded as runs, copies and literals (the maps of a record); `fresh` = how many different ones.
fn tokens(
    b: &[u8],
    p: &mut usize,
    n: usize,
    fresh: usize,
    axis: bool,
    out: &mut Vec<i32>,
) -> Result<(), &'static str> {
    out.clear();
    let mut next = 0i32;
    let byte = |p: &mut usize| -> Result<usize, &'static str> {
        *p += 1;
        b.get(*p - 1)
            .map(|v| *v as usize)
            .ok_or("the end of the record")
    };
    while out.len() < n {
        let c = byte(p)?;
        let copy = |out: &mut Vec<i32>, d: usize| match out.len().checked_sub(d) {
            Some(k) if d > 0 => {
                out.push(out[k]);
                Ok(())
            }
            _ => Err("bad copy"),
        };
        match c {
            0..=0x3f => {
                out.extend(next..next + c as i32 + 1);
                next += c as i32 + 1;
            }
            0x40..=0x7f => copy(out, c - 0x40)?,
            0x80..=0xbf => {
                let v = *out.last().ok_or("bad repeat")?;
                out.extend(std::iter::repeat_n(v, c - 0x7f));
            }
            0xd0..=0xd5 if axis => out.push(-1),
            0xe0..=0xef => {
                let d = (c & 15) << 8 | byte(p)?;
                copy(out, d)?;
            }
            0xf0 => {
                let v = (byte(p)? << 8 | byte(p)?) as i32;
                if v >= next {
                    return Err("bad literal");
                }
                out.push(v);
            }
            _ => return Err("bad code"),
        }
    }
    if out.len() != n || next as usize != fresh {
        return Err("bad map");
    }
    *p = p.next_multiple_of(4);
    Ok(())
}

/// `n` values of `w` bits, the most significant bit first in 32-bit words
fn packed(
    b: &[u8],
    p: &mut usize,
    n: usize,
    w: usize,
    out: &mut Vec<i32>,
) -> Result<(), &'static str> {
    out.clear();
    let words = n.checked_mul(w).ok_or("bad count")?.div_ceil(32);
    let d = p
        .checked_add(words.saturating_mul(4))
        .and_then(|e| b.get(*p..e))
        .ok_or("the end of the record")?;
    *p += words * 4;
    let word = |i: usize| {
        d.get(i * 4..i * 4 + 4)
            .map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) as u64
    };
    for k in 0..n {
        let bit = k * w;
        let v = word(bit / 32) << 32 | word(bit / 32 + 1);
        out.push((v << (bit % 32) >> (64 - w)) as i32);
    }
    Ok(())
}

fn record(b: &[u8], normal_bits: usize, s: &mut Scratch) -> Result<(), &'static str> {
    let mut p = 0usize;
    let int = |p: &mut usize| {
        let v = le32(b, *p).map_err(|_| "the end of the record");
        *p += 4;
        v
    };
    let size = |p: &mut usize| int(p).and_then(|v| usize::try_from(v).map_err(|_| "bad count"));
    let expect = |p: &mut usize, v: i32| {
        if int(p)? == v {
            Ok(())
        } else {
            Err("unexpected layout")
        }
    };
    let real = |p: &mut usize| {
        let v = f32::from_bits(int(p)? as u32);
        if v.is_finite() {
            Ok(v)
        } else {
            Err("bad number")
        }
    };
    expect(&mut p, 100)?;
    let class = int(&mut p)?;
    match class {
        // text: the letters are not in the file
        103 => return Ok(()),
        104 | 105 => {
            // a disk, or the side of a cylinder
            let side = class == 105;
            expect(&mut p, if side { 0x0003_0003 } else { 3 })?;
            let mut v3 = || -> Result<glam::Vec3, &'static str> {
                Ok(glam::Vec3::new(real(&mut p)?, real(&mut p)?, real(&mut p)?))
            };
            let a = v3()?;
            let z = if side { v3()? } else { a };
            let (u, mut v) = (v3()?, v3()?);
            let radius = real(&mut p)?;
            if side && u.cross(v).dot(z - a) < 0.0 {
                v = -v;
            }
            const N: u32 = 32;
            for i in 0..N {
                let (sn, cs) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
                let o = (u * cs + v * sn) * radius;
                s.verts.push((a + o).to_array());
                s.verts.push((z + o).to_array());
            }
            s.verts.push(a.to_array());
            for i in 0..N {
                let n = (i + 1) % N;
                if side {
                    s.tris.push([2 * i, 2 * n, 2 * i + 1]);
                    s.tris.push([2 * n, 2 * n + 1, 2 * i + 1]);
                } else {
                    s.tris.push([2 * N, 2 * i, 2 * n]);
                }
            }
            return Ok(());
        }
        94 => {}
        // lines and points
        95 | 96 => return Ok(()),
        _ => return Err("unknown kind of geometry"),
    }
    expect(&mut p, 101)?;
    expect(&mut p, 60)?;
    let p1 = int(&mut p)?;
    if p1 <= 0 {
        return Err("compressed positions are not read");
    }
    let p1 = p1 as usize;
    let floats = size(&mut p)?;
    if floats == 0 || floats % 3 != 0 || floats > b.len() / 4 || p1 < floats / 3 || p1 > b.len() {
        return Err("bad vertex count");
    }
    for _ in 0..floats / 3 {
        let v = [real(&mut p)?, real(&mut p)?, real(&mut p)?];
        s.verts.push(v);
    }
    let mut map = std::mem::take(&mut s.map);
    let mapped = p1 != floats / 3;
    if mapped {
        tokens(b, &mut p, p1, floats / 3, false, &mut map)?;
    }
    let mut id = 102;
    let mut slot = |v: i32| {
        if v == 0 {
            return Ok(false);
        }
        id += 1;
        if v == id - 1 {
            Ok(true)
        } else {
            Err("unexpected layout")
        }
    };
    if slot(int(&mut p)?)? {
        // texture coordinates: skipped
        expect(&mut p, 61)?;
        let n = int(&mut p)?;
        let pairs = if n == p1 as i32 {
            let f = size(&mut p)?;
            p = p.saturating_add(f.saturating_mul(4));
            f / 2
        } else if n == -(p1 as i32) {
            p += 16;
            let w = int(&mut p)? as usize;
            let m = size(&mut p)?;
            p = p.saturating_add(
                m.saturating_mul((w & 255) + (w >> 8 & 255))
                    .div_ceil(32)
                    .saturating_mul(4),
            );
            m
        } else {
            return Err("unexpected layout");
        };
        if p > b.len() {
            return Err("the end of the record");
        }
        if pairs != p1 {
            tokens(b, &mut p, p1, pairs, false, &mut s.corners)?;
        }
    }
    if !slot(int(&mut p)?)? {
        return Err("no normals");
    }
    expect(&mut p, 100)?;
    expect(&mut p, -(p1 as i32))?;
    let pal = size(&mut p)?;
    p = p.saturating_add(
        pal.saturating_mul(3 * normal_bits)
            .div_ceil(32)
            .saturating_mul(4),
    );
    if p > b.len() {
        return Err("the end of the record");
    }
    if pal != p1 {
        tokens(b, &mut p, p1, pal, true, &mut s.corners)?;
    }
    if slot(int(&mut p)?)? {
        // colours of the vertices: skipped
        expect(&mut p, 58)?;
        expect(&mut p, 5634)?;
        expect(&mut p, -(p1 as i32))?;
        let n = size(&mut p)?;
        p = p.saturating_add(n.saturating_mul(4));
        if n != p1 {
            tokens(b, &mut p, p1, n, false, &mut s.corners)?;
        }
    }
    let n = size(&mut p)?;
    let bits = size(&mut p)?;
    expect(&mut p, n as i32)?;
    if !(1..=31).contains(&bits) || n > b.len() {
        return Err("bad strips");
    }
    packed(b, &mut p, n, bits, &mut s.lens)?;
    let sc = size(&mut p)?;
    let total = if sc > 0 { sc } else { p1 };
    if total > b.len()
        || s.lens.iter().any(|l| *l < 1)
        || s.lens.iter().map(|l| *l as usize).sum::<usize>() != total
    {
        return Err("bad strips");
    }
    if sc > 0 {
        tokens(b, &mut p, sc, p1, false, &mut s.corners)?;
    } else {
        s.corners.clear();
        s.corners.extend(0..p1 as i32);
    }
    if p.next_multiple_of(8) != b.len() {
        return Err("the record is longer than its data");
    }
    let mut at = 0;
    for l in &s.lens {
        let c = &s.corners[at..at + *l as usize];
        at += *l as usize;
        for (k, w) in c.windows(3).enumerate() {
            let t = if k % 2 == 0 {
                [w[0], w[1], w[2]]
            } else {
                [w[1], w[0], w[2]]
            };
            s.tris.push(t.map(|i| {
                if mapped {
                    map[i as usize] as u32
                } else {
                    i as u32
                }
            }));
        }
    }
    s.map = map;
    Ok(())
}

// ------------------------------------------------------------------ elements
/// An element to build: the node it shows, its path in the tree and the range of its fragments.
struct Item {
    node: u32,
    /// the object it was split from (NONE = it is the object)
    parent: u32,
    /// the geometry nodes, for the properties they have on top of the node's
    leaves: Vec<u32>,
    path: u32,
    layer: u32,
    /// metres per length unit of its file, for its properties
    unit: f64,
    frags: std::ops::Range<u32>,
}

/// The icon of a node (1 = insert, 2 = layer, 3 = collection).
fn icon(n: &Node) -> i32 {
    n.flags >> 18 & 7
}

/// A file, a layer or a collection: what is under it are the elements.
fn is_container(t: &Tree, n: &Node) -> bool {
    n.class == 32 || icon(n) == 3 || is_layer(t, n)
}

fn is_layer(t: &Tree, n: &Node) -> bool {
    // ArchiCAD storeys have no layer icon
    icon(n) == 2
        || t.users
            .get(n.user as usize)
            .is_some_and(|u| t.text(u.1) == "LcArFloor")
}

struct Walk<'a> {
    t: &'a Tree,
    f: &'a [Frag],
    /// number of the node in the walk, position in the fragments
    seq: u32,
    at: usize,
    items: Vec<Item>,
    /// metres per length unit of the file being walked
    unit: f64,
    /// (path of the parent, name)
    paths: Vec<(u32, u32)>,
}

impl Walk<'_> {
    fn node(
        &mut self,
        i: u32,
        path: u32,
        layer: u32,
        depth: usize,
        leaves: &mut Vec<(u32, u32, std::ops::Range<u32>)>,
        inside: bool,
    ) -> Result<(), String> {
        if depth > MAX_DEPTH || self.seq == u32::MAX {
            return Err("the tree is too deep".into());
        }
        let n = &self.t.nodes[i as usize];
        let seq = self.seq;
        self.seq += 1;
        if n.class == 22 {
            let a = self.at;
            while self.f.get(self.at).is_some_and(|f| f.seq == seq) {
                self.at += 1;
            }
            if self.at > a {
                leaves.push((i, path, a as u32..self.at as u32));
            }
        } else if self.f.get(self.at).is_some_and(|f| f.seq == seq) {
            return Err("geometry on a group".into());
        }
        let container = !inside && n.class != 22 && is_container(self.t, n);
        let here = if n.name != NONE && !self.t.text(n.name).is_empty() {
            self.paths.push((path, n.name));
            self.paths.len() as u32 - 1
        } else {
            path
        };
        let under = if is_layer(self.t, n) { n.name } else { layer };
        let outer = self.unit;
        if n.unit > 0.0 {
            self.unit = n.unit;
        }
        for k in n.kids.clone() {
            let kid = self.t.kids[k as usize];
            self.node(kid, here, under, depth + 1, leaves, inside || !container)?;
        }
        let unit = std::mem::replace(&mut self.unit, outer);
        if inside || container {
            return Ok(());
        }
        // an object: one element, or one for every geometry node of a large group
        let all = std::mem::take(leaves);
        if all.is_empty() {
            return Ok(());
        }
        if all.len() > SPLIT_ABOVE {
            for (leaf, path, frags) in all {
                self.items.push(Item {
                    node: leaf,
                    parent: i,
                    leaves: Vec::new(),
                    path,
                    layer,
                    unit,
                    frags,
                });
            }
        } else {
            let frags = all[0].2.start..all[all.len() - 1].2.end;
            self.items.push(Item {
                node: i,
                parent: NONE,
                leaves: all.iter().map(|l| l.0).filter(|l| *l != i).collect(),
                path,
                layer,
                unit,
                frags,
            });
        }
        Ok(())
    }
}

fn guid_text(b: &[u8]) -> String {
    let u = |r: std::ops::Range<usize>| {
        b[r].iter()
            .rev()
            .map(|v| format!("{v:02x}"))
            .collect::<String>()
    };
    let h = |r: std::ops::Range<usize>| b[r].iter().map(|v| format!("{v:02x}")).collect::<String>();
    format!(
        "{}-{}-{}-{}-{}",
        u(0..4),
        u(4..6),
        u(6..8),
        h(8..10),
        h(10..16)
    )
}

/// A number with its unit, as Navisworks shows it.
fn quantity(v: &str, kind: i32, unit: f64) -> Option<String> {
    let v: f64 = v.parse().ok()?;
    Some(match kind {
        6 => format!("{} mm", num(v * unit * 1000.0)),
        7 => format!("{} deg", num(v.to_degrees())),
        10 => format!("{} m²", num(v * unit * unit)),
        _ => format!("{} m³", num(v * unit * unit * unit)),
    })
}

/// The name, the type and the properties of an element.
fn describe(t: &Tree, it: &Item, paths: &[(u32, u32)], guids: &[u8]) -> RawElement {
    let node = &t.nodes[it.node as usize];
    let class = match t.text(t.shown(node.user)).trim() {
        "" => t.users.get(node.user as usize).map_or("", |u| t.text(u.1)),
        c => c,
    }
    .to_string();
    let name = match t.text(node.name) {
        "" => class.clone(),
        n => n.to_string(),
    };
    let mut props: Vec<Prop> = Vec::new();
    let (mut guid, mut level, mut category) = (String::new(), None, None);
    let mut seen: Vec<u32> = Vec::new();
    let mut material = node.material;
    let sources = std::iter::once(it.node)
        .chain((it.parent != NONE).then_some(it.parent))
        .chain(it.leaves.iter().copied());
    for src in sources {
        let n = &t.nodes[src as usize];
        if material == NONE {
            material = n.material;
        }
        for k in n.tabs.clone() {
            let tab = &t.tabs[t.node_tabs[k as usize] as usize];
            // the same tab on the object and on its geometry: the object's
            if seen.contains(&tab.name) {
                continue;
            }
            seen.push(tab.name);
            let group = t.text(tab.name);
            for (key, v, kind) in &t.items[tab.items.start as usize..tab.items.end as usize] {
                let id = *v;
                let (key, v) = (t.text(*key), t.text(*v));
                let sized = if *kind == 0 {
                    None
                } else {
                    quantity(v, *kind, it.unit)
                };
                let v = sized.as_deref().unwrap_or(v);
                if guid.is_empty()
                    && matches!(
                        key,
                        "IfcGUID" | "IFC GUID" | "GlobalId" | "IfcGlobalId" | "Ifc GUID"
                    )
                {
                    guid = v.to_string();
                }
                if level.is_none()
                    && matches!(
                        key,
                        "Level" | "Base Constraint" | "Reference Level" | "Building Storey"
                    )
                {
                    // a reference to a Revit level: Level "L1", #123
                    level = Some(
                        v.strip_prefix("Level \"")
                            .and_then(|v| v.rsplit_once('"'))
                            .map_or(v, |x| x.0)
                            .to_string(),
                    );
                }
                if category.is_none() && key == "Category" && group != "Item" {
                    category = Some(v.to_string());
                }
                if group == "Item" && matches!(key, "Layer" | "Material") {
                    continue;
                }
                props.push(Prop {
                    group: shared_text(group),
                    name: shared_text(key),
                    value: match &sized {
                        Some(x) => shared_text(x),
                        None => t.arc(id),
                    },
                });
            }
        }
    }
    let mut add = |g: &str, n: &str, v: String| {
        if !v.is_empty() {
            props.push(Prop {
                group: shared_text(g),
                name: shared_text(n),
                value: shared_text(&v),
            });
        }
    };
    add("Item", "Layer", t.text(it.layer).to_string());
    add("Item", "Material", t.text(material).to_string());
    let mut path = Vec::new();
    let mut p = it.path;
    while let Some((up, n)) = paths.get(p as usize) {
        path.push(t.text(*n));
        p = *up;
    }
    path.reverse();
    add("Navisworks", "Tree path", path.join(" > "));
    add("Navisworks", "Class", class.clone());
    let inst = [it.node, it.parent]
        .iter()
        .filter_map(|i| t.nodes.get(*i as usize))
        .find(|n| n.guid > 0)
        .map(|n| (n.guid as usize - 1) * 16);
    if let Some(b) = inst.and_then(|o| guids.get(o..o + 16)) {
        let g = guid_text(b);
        add("Navisworks", "Instance GUID", g.clone());
        if guid.is_empty() {
            guid = g;
        }
    }
    // the list grew by doubling: with 40 million properties the unused room is hundreds of MB
    props.shrink_to_fit();
    RawElement {
        name,
        ifc_type: category.unwrap_or(class),
        guid,
        storey: level.unwrap_or_else(|| t.text(it.layer).to_string()),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: [it.node, it.parent]
            .iter()
            .filter_map(|i| t.nodes.get(*i as usize))
            .any(|n| n.flags & 1 != 0),
    }
}

/// Reads a NWD / NWC. `budget` = the most triangles to keep (None = all).
pub fn load(
    path: &str,
    budget: Option<usize>,
    progress: &dyn Fn(f32, &str),
) -> Result<RawModel, String> {
    let nwd = Nwd::open(path)?;
    progress(0.02, "Reading the model structure");
    let shared = match nwd.stream("LcOpNwdSharedNodes")? {
        Some(b) => le32(&b, 0).unwrap_or(0),
        None => 0,
    };
    let guids = nwd
        .stream("LcOpGuidStore")?
        .map_or(Vec::new(), |b| b.get(8..).unwrap_or(&[]).to_vec());
    let mut t = Tree {
        guids: guids.len() / 16,
        shared,
        ..Default::default()
    };
    let props = nwd.seg("LcOaPartitionProps")?;
    if let Some(s) = props {
        let toc = nwd.toc(s)?;
        let mut off = s.off + 4;
        for i in 0..le32(&toc, 0)? as usize {
            let n = le32(&toc, 4 + 4 * i)? as u32 as u64;
            t.roots.push((0, read_vec(&nwd.file, off, n)?));
            off += n;
        }
    }
    let tree = nwd
        .stream("LcOpNwdLogicalHierarchy")?
        .ok_or("no selection tree in the file")?;
    let parse = std::thread::Builder::new().stack_size(64 << 20);
    // the tree is parsed recursively, on a stack of its own
    let has_props = !t.roots.is_empty();
    let mut t = std::thread::scope(|sc| {
        let h = parse
            .spawn_scoped(sc, || t.read(tree, has_props).map(|_| t))
            .map_err(|e| e.to_string())?;
        h.join()
            .map_err(|_| "the model structure cannot be read".to_string())?
    })?;
    progress(0.10, "Reading the geometry index");
    let seg = nwd
        .seg("LcOpNwdGeometry")?
        .ok_or("no geometry in the file")?;
    let geo = Geo::open(&nwd, seg)?;
    let frags = Frags::read(
        nwd.stream("LcOpNwdFragments")?
            .ok_or("no geometry in the file")?,
        shared,
        geo.count(),
    )?;
    let mut unit_known = true;
    let source = nwd.stream("LcOpNwdPartition")?.and_then(partition_unit);
    let turn = source.and_then(|s| upright(s.1));
    let unit = source.map(|s| s.0).or(t.unit).unwrap_or_else(|| {
        unit_known = false;
        1.0
    });
    // the path starts with the file itself, as in the Selection Tree
    let title = t.intern(&crate::file_name(path));
    let mut w = Walk {
        t: &t,
        f: &frags.list,
        seq: 1,
        at: 0,
        items: Vec::new(),
        unit,
        paths: vec![(NONE, title)],
    };
    for i in &t.top {
        let mut leaves = Vec::new();
        w.node(*i, 0, NONE, 0, &mut leaves, false)?;
        // geometry right under a file or a layer: each one an element
        for (leaf, path, frags) in leaves {
            w.items.push(Item {
                node: leaf,
                parent: NONE,
                leaves: Vec::new(),
                path,
                layer: NONE,
                unit,
                frags,
            });
        }
    }
    if w.at != frags.list.len() {
        return Err("some geometry has no place in the tree".into());
    }
    let (items, paths) = (w.items, w.paths);
    if items.is_empty() {
        return Err("the file has no 3D geometry".into());
    }

    // pass 1, only for a model over the budget: the surface of every record -> how many triangles an element may keep
    let total: u64 = frags.list.iter().map(|f| f.prims as u64).sum();
    let caps = match budget.filter(|b| total > *b as u64) {
        Some(bud) => {
            progress(0.15, "Measuring the elements");
            let area: Vec<(u32, f32)> = (0..geo.count())
                .into_par_iter()
                .with_min_len(256)
                .map_init(Scratch::default, |s, i| match geo.mesh(i, s) {
                    Ok(()) => {
                        let v = |k: u32| glam::Vec3::from(s.verts[k as usize]);
                        (
                            s.tris.len() as u32,
                            s.tris
                                .iter()
                                .map(|t| {
                                    (v(t[1]) - v(t[0])).cross(v(t[2]) - v(t[0])).length() * 0.5
                                })
                                .sum(),
                        )
                    }
                    Err(_) => (0, 0.0),
                })
                .collect();
            let sizes: Vec<(usize, f64)> = items
                .iter()
                .map(|it| {
                    let (mut n, mut a) = (0usize, 0.0f64);
                    for f in &frags.list[it.frags.start as usize..it.frags.end as usize] {
                        let (t, s) = area[f.rec as usize];
                        let k = glam::Mat3::from_cols_array(&frags.places[f.place as usize].m)
                            .determinant()
                            .abs()
                            .powf(2.0 / 3.0);
                        n += t as usize;
                        a += s as f64 * k as f64;
                    }
                    (n, a.sqrt() * unit)
                })
                .collect();
            Some(crate::bimc::element_caps(&sizes, bud))
        }
        None => None,
    };

    // pass 2: the elements, all in one parallel pass (a pass in batches made every core wait for the heaviest element of
    // each batch: 67 % of the cores were busy). The progress and the Cancel are handled here, while a thread of its own
    // does the work; a Cancel (the progress callback panics) stops the work at the next element.
    let bad = std::sync::atomic::AtomicUsize::new(0);
    let why = std::sync::Mutex::new(String::new());
    let done = std::sync::atomic::AtomicUsize::new(0);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let relaxed = std::sync::atomic::Ordering::Relaxed;
    let (made, cancelled) = std::thread::scope(|sc| {
        let worker = sc.spawn(|| {
            items
                .par_iter()
                .enumerate()
                .map_init(Scratch::default, |s, (k, it)| {
                    if stop.load(relaxed) {
                        return None;
                    }
                    let mut e = describe(&t, it, &paths, &guids);
                    for f in &frags.list[it.frags.start as usize..it.frags.end as usize] {
                        if let Err(x) = geo.mesh(f.rec as usize, s) {
                            if bad.fetch_add(1, relaxed) == 0 {
                                *why.lock().unwrap_or_else(|e| e.into_inner()) = x;
                            }
                            continue;
                        }
                        let pl = &frags.places[f.place as usize];
                        let m = glam::DMat3::from_cols_array(&pl.m.map(|v| v as f64));
                        let o = DVec3::from(pl.t);
                        let at = |k: u32| {
                            let p = (m * glam::Vec3::from(s.verts[k as usize]).as_dvec3() + o) * unit;
                            turn.map_or(p, |w| w * p)
                        };
                        let mirror = m.determinant() < 0.0;
                        e.tris.extend(s.tris.iter().map(|t| {
                            if mirror {
                                [at(t[1]), at(t[0]), at(t[2])]
                            } else {
                                [at(t[0]), at(t[1]), at(t[2])]
                            }
                        }));
                        e.colors.resize(e.tris.len(), frags.looks[f.look as usize]);
                    }
                    if let Some(c) = &caps {
                        crate::bimc::simplify_element(&mut e, c[k]);
                    }
                    e.tris.shrink_to_fit();
                    e.colors.shrink_to_fit();
                    done.fetch_add(1, relaxed);
                    Some(e)
                })
                .collect::<Option<Vec<RawElement>>>()
        });
        let mut cancelled = None;
        while !worker.is_finished() {
            if cancelled.is_none() {
                let n = done.load(relaxed);
                let shown = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    progress(0.25 + 0.7 * n as f32 / items.len() as f32, &format!("Reading {} of {} elements", n, items.len()))
                }));
                if let Err(payload) = shown {
                    stop.store(true, relaxed);
                    cancelled = Some(payload);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        (worker.join(), cancelled)
    });
    if let Some(payload) = cancelled {
        std::panic::resume_unwind(payload);
    }
    let mut elements: Vec<RawElement> = match made {
        Ok(Some(v)) => v,
        Ok(None) => return Err("the read was stopped".into()),
        Err(payload) => std::panic::resume_unwind(payload),
    };
    elements.retain(|e| !e.tris.is_empty());
    let bad = bad.into_inner();
    let why = why.into_inner().unwrap_or_default();
    // a few records of a kind not met before are only reported; many mean that the layout is not understood
    if bad * 100 > frags.list.len() || elements.is_empty() {
        return Err(format!(
            "{bad} of {} pieces of geometry cannot be read ({why})",
            frags.list.len()
        ));
    }
    let mut warnings = Vec::new();
    if bad > 0 {
        warnings.push(format!(
            "{bad} of {} pieces of geometry could not be read and are missing ({why}).",
            frags.list.len()
        ));
    }
    if !unit_known {
        warnings.push(
            "The length unit of the file is not known: metres are assumed. Check a dimension."
                .into(),
        );
    }
    let mut info = vec![
        ("Source".to_string(), path.to_string()),
        ("Read by".into(), "ManageBIM, without Navisworks".into()),
    ];
    if caps.is_some() {
        let kept: usize = elements.iter().map(|e| e.tris.len()).sum();
        info.push(("Simplified".into(), format!("{total} -> {kept} triangles")));
        warnings.push(crate::bimc::simplified_warning(total, kept as u64));
    }
    Ok(RawModel {
        elements,
        info,
        warnings,
        lines: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_runs_copies_and_literals() {
        // run 0..=3, copy 2 back, repeat twice, literal 1
        let b = [0x03, 0x42, 0x81, 0xf0, 0, 1, 0, 0];
        let (mut p, mut out) = (0, Vec::new());
        tokens(&b, &mut p, 8, 4, false, &mut out).unwrap();
        assert_eq!(out, [0, 1, 2, 3, 2, 2, 2, 1]);
        assert_eq!(p, 8);
        assert!(
            tokens(&b, &mut 0, 8, 5, false, &mut out).is_err(),
            "a value is never introduced"
        );
        assert!(
            tokens(&[0x80], &mut 0, 1, 0, false, &mut out).is_err(),
            "repeat of nothing"
        );
        assert!(
            tokens(&[0x41], &mut 0, 1, 0, false, &mut out).is_err(),
            "copy from before the start"
        );
    }

    #[test]
    fn packed_values_cross_words() {
        let b = [0xab_cd_ef_01u32, 0x23_45_67_89]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect::<Vec<_>>();
        let mut out = Vec::new();
        packed(&b, &mut 0, 3, 20, &mut out).unwrap();
        assert_eq!(out, [0xabcde, 0xf0123, 0x45678]);
        assert!(packed(&b, &mut 0, 9, 8, &mut out).is_err());
    }

    /// a triangle strip of 4 vertices
    fn strip() -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        let mut i = |v: &[i32]| v.iter().for_each(|x| b.extend(x.to_le_bytes()));
        i(&[100, 94, 101, 60, 4, 12]);
        for v in [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]] {
            i(&v.map(|x| x.to_bits() as i32));
        }
        // no texture; normals: one palette entry of 3 x 8 bits, all vertices use it; no colours
        i(&[
            0,
            102,
            100,
            -4,
            1,
            0x7f,
            i32::from_le_bytes([0x00, 0x82, 0, 0]),
        ]);
        // one strip of 4 corners, in order
        i(&[0, 1, 3, 1, (4u32 << 29) as i32, 0]);
        while !b.len().is_multiple_of(8) {
            b.push(0);
        }
        b
    }

    #[test]
    fn a_strip_keeps_its_orientation() {
        let mut s = Scratch::default();
        record(&strip(), 8, &mut s).unwrap();
        assert_eq!(s.verts.len(), 4);
        assert_eq!(s.tris, [[0, 1, 2], [2, 1, 3]]);
        // cut anywhere, it is an error, never a panic
        let b = strip();
        for n in 0..b.len() {
            s.verts.clear();
            s.tris.clear();
            assert!(record(&b[..n], 8, &mut s).is_err(), "{n}");
        }
    }

    #[test]
    fn damaged_files_are_errors() {
        let dir = std::env::temp_dir().join(format!("mb_nwd_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.nwd").to_string_lossy().into_owned();
        for b in [
            &b""[..],
            b"not a model",
            b"#LcUStream-V1.1 binary double release C lichunk-007\n",
            b"0123456789abcdef#LcUStream-V1.1 binary double release C lichunk-008\n",
        ] {
            std::fs::write(&p, b).unwrap();
            assert!(load(&p, None, &|_, _| {}).is_err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_with_y_up_is_turned() {
        let w = upright([0., 1., 0., 0., 0., -1.]).unwrap();
        assert_eq!(w * DVec3::Y, DVec3::Z);
        assert_eq!(w * DVec3::X, DVec3::X);
        assert_eq!(w.determinant(), 1.0);
        assert!(
            upright([0., 0., 1., 0., 1., 0.]).is_none(),
            "Z is up already"
        );
        assert!(upright([0.; 6]).is_none());
    }

    #[test]
    fn dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_000), (2024, 10, 4));
    }
}
