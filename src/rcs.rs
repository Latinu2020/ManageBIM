//! Autodesk ReCap scans (`.rcs`): one scan per file, points kept in the leaves of an octree, coloured or not.
//!
//! The layout and this reader follow EPCC (<https://github.com/EPCCdev/EPCC>), Copyright (c) 2026 EPCC Developers,
//! MIT licence: see THIRD_PARTY.md. Ported from Pointloom.

use crate::e57::{classify_scans, point_budget, thinned_note, RawCloud, Rng};
use crate::model::{Prop, RawElement, RawModel};
use glam::DVec3;
use std::io::{Read, Seek, SeekFrom};

const SECTIONS: usize = 0x129;
const LEAF: usize = 368;
const POINT: usize = 16;

struct Leaf {
    /// lower corner of the leaf's cube, from the scan's centre
    min: DVec3,
    points: u64,
    at: u64,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u32_at(b, at) as u64 | (u32_at(b, at + 4) as u64) << 32
}

fn vec_at(b: &[u8], at: usize) -> DVec3 {
    DVec3::from_array([0, 1, 2].map(|k| f64::from_bits(u64_at(b, at + 8 * k))))
}

/// The scans of a ReCap project (`.rcp`: a ZIP with one XML): the `.rcs` files to open, and the number not found.
/// The paths in the project are those of the computer that wrote it, so each scan is looked for next to the project
/// first. The points of an `.rcs` are already in project coordinates (the node's translation is their centre).
pub fn project_scans(path: &str) -> Result<(Vec<String>, usize), String> {
    let zip = crate::zip::Archive::open(path).map_err(|e| format!("RCP: {e}"))?;
    let xml = zip
        .names()
        .find(|n| n.ends_with(".xml"))
        .and_then(|n| zip.text(n))
        .ok_or("RCP: no project description inside.")?;
    let root = crate::e57::parse_xml(&xml)?;
    let rcp = std::path::Path::new(path);
    let dir = rcp.parent().unwrap_or(std::path::Path::new("."));
    let support = dir.join(format!(
        "{} Support",
        rcp.file_stem().unwrap_or_default().to_string_lossy()
    ));
    let (mut found, mut missing) = (Vec::new(), 0);
    let mut stack = vec![&root];
    while let Some(n) = stack.pop() {
        stack.extend(n.kids.iter().rev());
        if n.name != "VoxelTreeRunTime" {
            continue;
        }
        let value = |k: &str| {
            n.kids
                .iter()
                .find(|c| c.name == k)
                .and_then(|c| c.attr("Value"))
                .unwrap_or("")
        };
        // a network path (\\server\share) is never tried: looking at it sends the Windows sign-in to that server
        let local = |p: &str| !p.starts_with("\\\\") && !p.starts_with("//");
        let (full, relative) = (value("Path"), value("RelativePath"));
        // the separators of Windows, whatever system reads the file
        let name = full.rsplit(['\\', '/']).next().unwrap_or("");
        if !name.to_lowercase().ends_with(".rcs") {
            continue;
        }
        let relative = (local(relative) && relative.to_lowercase().ends_with(".rcs"))
            .then(|| dir.join(relative.replace('\\', "/")));
        let full = local(full).then(|| full.into());
        match relative
            .into_iter()
            .chain([support.join(name), dir.join(name)])
            .chain(full)
            .find(|p| p.is_file())
        {
            Some(p) => found.push(p.to_string_lossy().to_string()),
            None => missing += 1,
        }
    }
    if found.is_empty() {
        return Err(if missing > 0 {
            format!("RCP: none of the {missing} scans of the project was found next to it.")
        } else {
            "RCP: the project has no scans.".into()
        });
    }
    Ok((found, missing))
}

pub fn read(path: &str, progress: &dyn Fn(f32, &str)) -> Result<(RawModel, RawCloud), String> {
    let bad = || "Unknown or damaged RCS file.".to_string();
    let io = |e: std::io::Error| format!("Cannot read the file: {e}");
    let mut file = std::fs::File::open(path).map_err(io)?;
    let size = file.metadata().map_err(io)?.len();
    let mut head = vec![0u8; SECTIONS + 4];
    file.read_exact(&mut head).map_err(|_| bad())?;
    let sections = u32_at(&head, SECTIONS) as usize;
    let centre = vec_at(&head, 0x10);
    if !head.starts_with(b"ADOCT") || sections > 64 || !centre.is_finite() {
        return Err(bad());
    }
    let mut table = vec![0u8; sections * 24];
    file.read_exact(&mut table).map_err(|_| bad())?;
    // (offset, length) of a section, only when it lies inside the file
    let section = |kind: u64| {
        table
            .as_chunks::<24>()
            .0
            .iter()
            .find(|e| u64_at(*e, 0) == kind)
            .map(|e| (u64_at(e, 8), u64_at(e, 16)))
            .filter(|&(at, len)| at.checked_add(len).is_some_and(|end| end <= size))
    };
    let (Some((leaves_at, leaves_len)), Some((points_at, points_len))) = (section(2), section(1))
    else {
        return Err(bad());
    };
    let mut records = vec![0u8; leaves_len as usize];
    file.seek(SeekFrom::Start(leaves_at)).map_err(io)?;
    file.read_exact(&mut records).map_err(|_| bad())?;
    if records.len() < 8 {
        return Err(bad());
    }
    let count = u32_at(&records, 0) as usize;
    if count
        .checked_mul(LEAF)
        .is_none_or(|n| n + 8 > records.len())
    {
        return Err(bad());
    }
    let mut at = points_at;
    let mut leaves = Vec::with_capacity(count);
    // a leaf's block: the words of its own octree (at least one a point), then the points
    for r in records[8..8 + count * LEAF].as_chunks::<LEAF>().0 {
        let (points, block) = (u32_at(r, 100) as u64, u32_at(r, 104) as u64);
        let words = block
            .checked_sub(points * POINT as u64)
            .filter(|w| *w >= 4 * points)
            .ok_or_else(bad)?;
        leaves.push(Leaf {
            min: vec_at(r, 0),
            points,
            at: at + words,
        });
        at += block;
    }
    if at != points_at + points_len {
        return Err(bad());
    }
    let total: u64 = leaves.iter().map(|l| l.points).sum();
    if total == 0 {
        return Err("RCS: the file has no points.".into());
    }
    let colour = head[0xE0] != 0;
    let stride = total.div_ceil(point_budget() as u64).max(1);
    let cap = (total / stride) as usize + 1;
    let mut cloud = RawCloud {
        base: centre,
        pos: Vec::new(),
        col: Vec::new(),
        scans: Vec::new(),
    };
    let mem = |_| "Not enough memory to read the point cloud.".to_string();
    cloud.pos.try_reserve_exact(cap).map_err(mem)?;
    cloud.col.try_reserve_exact(cap).map_err(mem)?;
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    let (mut buf, mut i) = (Vec::new(), 0u64);
    for leaf in leaves.iter().filter(|l| l.points > 0) {
        buf.resize(leaf.points as usize * POINT, 0);
        file.seek(SeekFrom::Start(leaf.at)).map_err(io)?;
        file.read_exact(&mut buf).map_err(|_| bad())?;
        for r in buf.as_chunks::<POINT>().0 {
            if i % stride == 0 {
                // x, y, z: 18 bits each, on a 1 mm grid from the leaf's corner
                let packed = u64_at(r, 0);
                let p = leaf.min
                    + DVec3::from_array(
                        [0, 1, 2].map(|k| ((packed >> (18 * k)) & 0x3FFFF) as f64 * 0.001),
                    );
                if p.is_finite() {
                    lo = lo.min(p);
                    hi = hi.max(p);
                    cloud.pos.push([p.x as f32, p.y as f32, p.z as f32]);
                    cloud.col.push(if colour {
                        [r[11], r[10], r[9], 255]
                    } else {
                        [r[8], r[8], r[8], 255]
                    });
                }
            }
            i += 1;
        }
        progress(0.05 + 0.8 * (i as f32 / total as f32), "Reading points");
    }
    let kept = cloud.pos.len();
    if kept == 0 {
        return Err("RCS: no points could be read.".into());
    }
    // the file is ordered by place: shuffled, the first N% (the density) is a thinner scan, not a slab of it
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for k in (1..kept).rev() {
        let j = (rng.next() % (k as u64 + 1)) as usize;
        cloud.pos.swap(k, j);
        cloud.col.swap(k, j);
    }
    cloud.scans.push((0, 0, kept as u32));
    let pc = |n: &str, v: String| Prop {
        group: "Point cloud".into(),
        name: n.into(),
        value: v.into(),
    };
    let size = hi - lo;
    let props = vec![
        pc("Points", kept.to_string()),
        pc("Points in file", total.to_string()),
        pc(
            "Colour",
            if colour {
                "RGB".into()
            } else {
                "Intensity".into()
            },
        ),
        pc(
            "Size X × Y × Z",
            format!("{:.2} × {:.2} × {:.2} m", size.x, size.y, size.z),
        ),
    ];
    let name = std::path::Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Scan".into());
    let mut raw = RawModel {
        lines: None,
        elements: Vec::new(),
        info: Vec::new(),
        warnings: Vec::new(),
    };
    raw.elements.push(RawElement {
        name,
        ifc_type: "PointCloudScan".into(),
        guid: String::new(),
        storey: String::new(),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: false,
    });
    raw.info
        .push(("Format".into(), "Autodesk ReCap scan (RCS)".into()));
    raw.info.push(("Points".into(), kept.to_string()));
    if stride > 1 {
        raw.warnings
            .push(thinned_note(total, stride as usize, kept));
    }
    // like E57: no classification in the file, so ground / vegetation / buildings are found here
    if kept > 1000 && std::env::var_os("MB_NOAUTOCLASS").is_none() {
        progress(0.9, "Classifying points (ground / vegetation / buildings)");
        classify_scans(&mut raw, &mut cloud, colour);
    }
    Ok((raw, cloud))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// two leaves of one point each
    fn file(colour: u8) -> Vec<u8> {
        let mut b = vec![0u8; SECTIONS + 4];
        b[..5].copy_from_slice(b"ADOCT");
        for (k, v) in [100.0f64, 200.0, 10.0].iter().enumerate() {
            b[0x10 + 8 * k..0x18 + 8 * k].copy_from_slice(&v.to_le_bytes());
        }
        b[0xE0] = colour;
        b[SECTIONS..].copy_from_slice(&2u32.to_le_bytes());
        let leaves_at = (b.len() + 48) as u64;
        let leaves_len = (8 + 2 * LEAF) as u64;
        let points_at = leaves_at + leaves_len;
        for v in [2, leaves_at, leaves_len, 1, points_at, 40u64] {
            b.extend(v.to_le_bytes());
        }
        let mut leaves = vec![0u8; leaves_len as usize];
        leaves[..4].copy_from_slice(&2u32.to_le_bytes());
        for n in 0..2 {
            let at = 8 + n * LEAF;
            leaves[at..at + 8].copy_from_slice(&(n as f64).to_le_bytes());
            leaves[at + 100..at + 104].copy_from_slice(&1u32.to_le_bytes());
            leaves[at + 104..at + 108].copy_from_slice(&20u32.to_le_bytes());
        }
        b.extend(leaves);
        for n in 0..2u64 {
            b.extend([0u8; 4]); // the octree words
            b.extend((500 | (250 << 18) | ((n + 1) << 36)).to_le_bytes());
            b.extend([77, 30, 20, 10, 0, 0, 0, 0]); // intensity, B, G, R
        }
        b
    }

    fn open(data: &[u8], name: &str) -> Result<(RawModel, RawCloud), String> {
        let path =
            std::env::temp_dir().join(format!("managebim_{}_{name}.rcs", std::process::id()));
        std::fs::write(&path, data).unwrap();
        let r = read(&path.to_string_lossy(), &|_, _| {});
        std::fs::remove_file(path).ok();
        r
    }

    #[test]
    fn a_project_finds_its_scans_next_to_it() {
        let dir = std::env::temp_dir().join(format!("managebim_rcp_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("site Support")).unwrap();
        std::fs::write(dir.join("site Support").join("a.rcs"), file(1)).unwrap();
        // paths of another computer: one scan is here, one is not
        let node = |f: &str| {
            format!("<VoxelTreeRunTime><Path Value=\"C:\\other\\pc\\{f}\"/><RelativePath Value=\"\"/></VoxelTreeRunTime>")
        };
        let far = "<VoxelTreeRunTime><Path Value=\"\\\\server\\share\\far.rcs\"/><RelativePath Value=\"..\\site.rcp\"/></VoxelTreeRunTime>";
        let xml = format!(
            "<?xml version=\"1.0\"?><Autodesk><Nodes>{}{}{far}</Nodes></Autodesk>",
            node("a.rcs"),
            node("gone.rcs")
        );
        let mut zip = crate::zip::Writer::new(Vec::new());
        zip.add("p.xml", xml.as_bytes());
        std::fs::write(dir.join("site.rcp"), zip.finish()).unwrap();
        let (found, missing) = project_scans(&dir.join("site.rcp").to_string_lossy()).unwrap();
        // the network scan is not looked for, and a relative path to something else than a scan is ignored
        assert_eq!((found.len(), missing), (1, 2));
        assert!(found[0].ends_with("a.rcs"), "{found:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn points_colours_and_intensity_are_read() {
        let (raw, cloud) = open(&file(1), "colour").unwrap();
        assert_eq!((raw.elements.len(), cloud.pos.len()), (1, 2));
        assert_eq!(cloud.base, DVec3::new(100.0, 200.0, 10.0));
        let mut pos = cloud.pos.clone();
        pos.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(pos, [[0.5, 0.25, 0.001], [1.5, 0.25, 0.002]]);
        assert_eq!(cloud.col[0], [10, 20, 30, 255]);
        assert_eq!(open(&file(0), "grey").unwrap().1.col[0], [77, 77, 77, 255]);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let good = file(1);
        for cut in [0, 100, SECTIONS + 4, good.len() - 1] {
            assert!(open(&good[..cut], "cut").is_err(), "{cut}");
        }
        let mut huge = good.clone();
        huge[SECTIONS + 4 + 16..SECTIONS + 4 + 24].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(open(&huge, "huge").is_err());
        // every byte damaged in turn: an error or a cloud, never a panic
        for at in 0..good.len() {
            let mut b = good.clone();
            b[at] ^= 0xFF;
            let _ = open(&b, "flip");
        }
    }
}
