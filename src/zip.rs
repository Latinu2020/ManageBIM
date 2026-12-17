//! ZIP archives (stored + deflate): the reader behind .bimd, FCStd, ifcZIP, 3MF, BCF and .xlsx, and the writer behind
//! .bimd, BCF, .docx and .xlsx. Both work on memory or on a file, so a project of gigabytes is not held in RAM.
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom, Write};

/// Where an archive is read from.
pub trait Source {
    fn size(&self) -> u64;
    /// `len` bytes from `off`, None past the end or on a read error.
    fn bytes(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>>;
}

impl Source for Vec<u8> {
    fn size(&self) -> u64 {
        self.len() as u64
    }
    fn bytes(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>> {
        let a = usize::try_from(off).ok()?;
        self.get(a..a.checked_add(len)?).map(Cow::Borrowed)
    }
}

/// A file read piece by piece (an archive, a point cloud): only what is asked for is in memory.
pub struct FileSource {
    file: RefCell<std::fs::File>,
    size: u64,
}

impl FileSource {
    pub fn open(path: &str) -> io::Result<FileSource> {
        let file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        Ok(FileSource {
            file: RefCell::new(file),
            size,
        })
    }
}

impl Source for FileSource {
    fn size(&self) -> u64 {
        self.size
    }
    fn bytes(&self, off: u64, len: usize) -> Option<Cow<'_, [u8]>> {
        if off.checked_add(len as u64)? > self.size {
            return None;
        }
        let mut f = self.file.borrow_mut();
        f.seek(SeekFrom::Start(off)).ok()?;
        let mut b = vec![0; len];
        f.read_exact(&mut b).ok()?;
        Some(Cow::Owned(b))
    }
}

fn u16_at(b: &[u8], o: usize) -> Option<usize> {
    b.get(o..o + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]) as usize)
}
pub(crate) fn u32_at(b: &[u8], o: usize) -> Option<usize> {
    b.get(o..o + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}
fn u64_at(b: &[u8], o: usize) -> Option<usize> {
    b.get(o..o + 8)
        .map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]) as usize)
}

/// The entries of a ZIP archive (only what we need: stored + deflate, no encryption).
pub struct Archive<S: Source = Vec<u8>> {
    src: S,
    entries: HashMap<String, (u16, u64, usize, usize)>, // name -> (method, data offset, compressed size, size)
}

const BAD: &str = "Not a valid ZIP archive.";

impl Archive<Vec<u8>> {
    pub fn parse(data: Vec<u8>) -> Result<Self, String> {
        Archive::from_source(data)
    }
}

impl Archive<FileSource> {
    pub fn open(path: &str) -> Result<Self, String> {
        Archive::from_source(
            FileSource::open(path).map_err(|e| format!("Cannot read {path}: {e}"))?,
        )
    }
}

impl<S: Source> Archive<S> {
    fn from_source(src: S) -> Result<Self, String> {
        let bad = || BAD.to_string();
        // End Of Central Directory: the last 22 bytes + a comment of at most 64 KB
        let min = src.size().saturating_sub(22 + 65535);
        let (eocd, mut count, mut p) = {
            let tail = src
                .bytes(min, (src.size() - min) as usize)
                .ok_or_else(bad)?;
            let i = (0..tail.len().saturating_sub(21))
                .rev()
                .find(|&i| tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
                .ok_or_else(bad)?;
            (
                min + i as u64,
                u16_at(&tail, i + 10).ok_or_else(bad)?,
                u32_at(&tail, i + 16).ok_or_else(bad)?,
            )
        };
        // ZIP64 (large archives, or written by some programs even when small): EOCD64 through the locator
        if (count == 0xFFFF || p == 0xFFFF_FFFF) && eocd >= 20 {
            let loc = src.bytes(eocd - 20, 20).ok_or_else(bad)?;
            if u32_at(&loc, 0) == Some(0x0706_4b50) {
                let e64 = u64_at(&loc, 8).ok_or_else(bad)? as u64;
                if let Some(r) = src
                    .bytes(e64, 56)
                    .filter(|r| u32_at(r, 0) == Some(0x0606_4b50))
                {
                    count = u64_at(&r, 32).ok_or_else(bad)?;
                    p = u64_at(&r, 48).ok_or_else(bad)?;
                }
            }
        }
        let mut entries = HashMap::new();
        {
            let len = eocd.checked_sub(p as u64).ok_or_else(bad)? as usize;
            let dir = src.bytes(p as u64, len).ok_or_else(bad)?;
            let mut p = 0usize;
            for _ in 0..count {
                if u32_at(&dir, p) != Some(0x0201_4b50) {
                    return Err(bad());
                }
                let method = u16_at(&dir, p + 10).ok_or_else(bad)? as u16;
                let mut csize = u32_at(&dir, p + 20).ok_or_else(bad)?;
                let usize32 = u32_at(&dir, p + 24).ok_or_else(bad)?;
                let mut full = usize32;
                let (nl, el, cl) = (
                    u16_at(&dir, p + 28).ok_or_else(bad)?,
                    u16_at(&dir, p + 30).ok_or_else(bad)?,
                    u16_at(&dir, p + 32).ok_or_else(bad)?,
                );
                let mut local = u32_at(&dir, p + 42).ok_or_else(bad)?;
                let name = String::from_utf8_lossy(dir.get(p + 46..p + 46 + nl).ok_or_else(bad)?)
                    .to_string();
                // the ZIP64 extra field (0x0001): the 8-byte sizes / offset, only the ones marked 0xFFFFFFFF
                if csize == 0xFFFF_FFFF || local == 0xFFFF_FFFF || usize32 == 0xFFFF_FFFF {
                    let mut x = p + 46 + nl;
                    let end = x + el;
                    while x + 4 <= end {
                        let (id, len) = (
                            u16_at(&dir, x).unwrap_or(0),
                            u16_at(&dir, x + 2).unwrap_or(0),
                        );
                        if id == 1 {
                            let mut q = x + 4;
                            if usize32 == 0xFFFF_FFFF {
                                full = u64_at(&dir, q).ok_or_else(bad)?;
                                q += 8;
                            }
                            if csize == 0xFFFF_FFFF {
                                csize = u64_at(&dir, q).ok_or_else(bad)?;
                                q += 8;
                            }
                            if local == 0xFFFF_FFFF {
                                local = u64_at(&dir, q).ok_or_else(bad)?;
                            }
                            break;
                        }
                        x += 4 + len;
                    }
                }
                if let Some(h) = src
                    .bytes(local as u64, 30)
                    .filter(|h| u32_at(h, 0) == Some(0x0403_4b50))
                {
                    let (lnl, lel) = (
                        u16_at(&h, 26).ok_or_else(bad)?,
                        u16_at(&h, 28).ok_or_else(bad)?,
                    );
                    entries.insert(name, (method, (local + 30 + lnl + lel) as u64, csize, full));
                }
                p += 46 + nl + el + cl;
            }
        }
        Ok(Archive { src, entries })
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.entries.keys()
    }

    /// The unpacked size the archive declares for an entry (without unpacking it).
    pub fn size(&self, name: &str) -> Option<usize> {
        self.entries.get(name).map(|e| e.3)
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let &(method, off, size, full) = self.entries.get(name)?;
        let raw = self.src.bytes(off, size)?;
        match method {
            0 => Some(raw.into_owned()),
            // never more than the declared size: an archive sent by someone else cannot unpack into all the memory
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&raw, full).ok(),
            _ => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.read(name)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for i in 0..256u32 {
        let mut c = i;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        table[i as usize] = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// Writes an archive entry by entry: each one goes out at once, only the directory is kept until the end.
pub struct Writer<W: Write = Vec<u8>> {
    out: W,
    central: Vec<u8>,
    n: u16,
    written: u64,
    error: Option<io::Error>,
}

/// An archive built in memory (reports, BCF, spreadsheets).
impl Default for Writer<Vec<u8>> {
    fn default() -> Self {
        Writer::new(Vec::new())
    }
}

impl Writer<Vec<u8>> {
    pub fn finish(self) -> Vec<u8> {
        // writing into memory cannot fail
        self.finish_into().map(|(out, _)| out).unwrap_or_default()
    }
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Writer {
            out,
            central: Vec::new(),
            n: 0,
            written: 0,
            error: None,
        }
    }

    fn put(&mut self, b: &[u8]) {
        if self.error.is_none() {
            match self.out.write_all(b) {
                Ok(()) => self.written += b.len() as u64,
                Err(e) => self.error = Some(e),
            }
        }
    }

    /// A write error is kept and returned by `finish_into`.
    pub fn add(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let comp = miniz_oxide::deflate::compress_to_vec(data, 6);
        let (method, body): (u16, &[u8]) = if comp.len() < data.len() {
            (8, &comp)
        } else {
            (0, data)
        };
        let off = self.written as u32;
        let nb = name.as_bytes();
        let le16 = |v: u16| v.to_le_bytes();
        let le32 = |v: u32| v.to_le_bytes();
        // version needed, flags (UTF-8 names), method, time, date, crc, sizes, name length
        let mut common = Vec::with_capacity(24);
        common.extend_from_slice(&le16(20));
        common.extend_from_slice(&le16(0x0800));
        common.extend_from_slice(&le16(method));
        common.extend_from_slice(&le16(0));
        common.extend_from_slice(&le16(0x5821));
        common.extend_from_slice(&le32(crc));
        common.extend_from_slice(&le32(body.len() as u32));
        common.extend_from_slice(&le32(data.len() as u32));
        common.extend_from_slice(&le16(nb.len() as u16));
        // local header
        self.put(&le32(0x04034b50));
        self.put(&common);
        self.put(&le16(0));
        self.put(nb);
        self.put(body);
        // central directory: made by, the same fields, extra, comment, disk, attributes, offset
        let c = &mut self.central;
        c.extend_from_slice(&le32(0x02014b50));
        c.extend_from_slice(&le16(20));
        c.extend_from_slice(&common);
        c.extend_from_slice(&[0; 12]);
        c.extend_from_slice(&le32(off));
        c.extend_from_slice(nb);
        self.n += 1;
    }

    /// Writes the directory; returns the output and the size of the archive.
    pub fn finish_into(mut self) -> io::Result<(W, u64)> {
        let start = self.written as u32;
        let central = std::mem::take(&mut self.central);
        self.put(&central);
        let mut end = Vec::with_capacity(22);
        end.extend_from_slice(&0x06054b50u32.to_le_bytes());
        end.extend_from_slice(&[0; 4]);
        end.extend_from_slice(&self.n.to_le_bytes());
        end.extend_from_slice(&self.n.to_le_bytes());
        end.extend_from_slice(&(central.len() as u32).to_le_bytes());
        end.extend_from_slice(&start.to_le_bytes());
        end.extend_from_slice(&[0; 2]);
        self.put(&end);
        match self.error.take() {
            Some(e) => Err(e),
            None => {
                self.out.flush()?;
                Ok((self.out, self.written))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut w = Writer::default();
        w.add("project.bimr", b"{}");
        w.add("models/\u{103}.bimc", &[7u8; 5000]);
        w.finish()
    }

    #[test]
    fn what_is_written_is_read_back_from_memory_and_from_a_file() {
        let bytes = sample();
        let mem = Archive::parse(bytes.clone()).unwrap();
        let path = std::env::temp_dir().join(format!("mb_zip_{}.zip", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let file = Archive::open(&path.to_string_lossy()).unwrap();
        for name in ["project.bimr", "models/\u{103}.bimc"] {
            assert_eq!(mem.read(name), file.read(name));
        }
        assert_eq!(file.read("models/\u{103}.bimc").unwrap(), vec![7u8; 5000]);
        assert_eq!(file.names().count(), 2);
        assert!(file.read("missing").is_none());
        drop(file);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_entry_leaves_the_writer_as_soon_as_it_is_added() {
        let mut w = Writer::new(Vec::new());
        w.add("a", b"hello");
        assert!(w.out.windows(5).any(|x| x == b"hello"));
    }

    #[test]
    fn a_write_error_comes_back_at_the_end() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut w = Writer::new(Full);
        w.add("a", b"hello");
        assert_eq!(w.finish_into().err().unwrap().to_string(), "disk full");
    }

    #[test]
    fn an_entry_larger_than_it_declares_is_refused() {
        let mut bytes = sample();
        let name = "models/\u{103}.bimc".as_bytes();
        // the declared size (offset 24 of the central record) of the 5000-byte entry, set to 100
        let at = bytes.windows(4).rposition(|w| w == [0x50, 0x4b, 0x01, 0x02]).filter(|&p| bytes[p + 46..].starts_with(name)).unwrap();
        bytes[at + 24..at + 28].copy_from_slice(&100u32.to_le_bytes());
        let a = Archive::parse(bytes).unwrap();
        assert_eq!(a.size("models/\u{103}.bimc"), Some(100));
        assert!(a.read("models/\u{103}.bimc").is_none());
        assert_eq!(a.read("project.bimr").unwrap(), b"{}");
    }

    #[test]
    fn damaged_archives_are_refused_without_a_panic() {
        let bytes = sample();
        for cut in [0, 10, bytes.len() / 2, bytes.len() - 5] {
            assert!(
                Archive::parse(bytes[..cut].to_vec()).is_err(),
                "cut at {cut}"
            );
        }
    }
}
