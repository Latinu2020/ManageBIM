//! Additional 3D design formats.
//!
//! Native readers: OBJ (+MTL), STL (ascii / binary), PLY (ascii / binary little endian), DXF (3D faces,
//! polyface / polygon meshes, MESH, extruded lines and polylines, blocks).
//! STEP / IGES / BREP: built-in OpenCascade reader (`crate::occt`, DLLs in `occt\` next to the exe).
//! FreeCAD .FCStd: built-in reader (`crate::fcstd`, ZIP + BREP through OpenCascade) - FreeCAD is not needed.
//! DWG / DXF, RVT and NWD / NWC have built-in readers; NWF, and what those cannot read, go through the installed Navisworks.
//! (OBJ comments `#@...` carry element metadata written by ManageBIM exporters.)
use crate::model::{Prop, RawElement, RawModel};
use glam::{DMat4, DVec3};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

pub(crate) type Tri = ([DVec3; 3], [u8; 4]);

fn stem(path: &str) -> String {
    Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Model".into())
}

pub(crate) fn elem(name: String, ty: &str, level: &str, props: Vec<Prop>, tris: Vec<Tri>) -> RawElement {
    let (t, c): (Vec<[DVec3; 3]>, Vec<[u8; 4]>) = tris.into_iter().unzip();
    RawElement { name, ifc_type: ty.to_string(), guid: String::new(), storey: level.to_string(), props, tris: t, colors: c, default_hidden: false }
}

pub(crate) fn prop(g: &str, n: &str, v: impl Into<String>) -> Prop {
    Prop { group: crate::model::shared_text(g), name: crate::model::shared_text(n), value: v.into().into() }
}

pub(crate) fn valid(t: &[DVec3; 3]) -> bool {
    t.iter().all(|p| p.is_finite()) && (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 1e-18
}

/// Scale guess for unitless meshes: very large extents are almost always millimetres.
pub(crate) fn unit_guess(tris: &[[DVec3; 3]], warnings: &mut Vec<String>) -> f64 {
    let mut mn = DVec3::splat(f64::INFINITY);
    let mut mx = DVec3::splat(f64::NEG_INFINITY);
    for t in tris {
        for p in t {
            mn = mn.min(*p);
            mx = mx.max(*p);
        }
    }
    let size = (mx - mn).max_element();
    if size.is_finite() && size > 2000.0 {
        warnings.push(format!("No units in the file - assumed millimetres (model is {size:.0} units wide)."));
        0.001
    } else {
        1.0
    }
}

pub(crate) fn finish(path: &str, mut elements: Vec<RawElement>, mut info: Vec<(String, String)>, warnings: Vec<String>, format: &str) -> Result<RawModel, String> {
    elements.retain(|e| !e.tris.is_empty());
    if elements.is_empty() {
        return Err(format!("{}: no 3D geometry found (only 2D or unsupported objects?).", crate::file_name(path)));
    }
    info.insert(0, ("Format".into(), format.into()));
    Ok(RawModel { lines: None, elements, info, warnings })
}

// ====================================================================== OBJ
fn parse_mtl(path: &Path) -> HashMap<String, [u8; 4]> {
    let mut out = HashMap::new();
    let Ok(text) = std::fs::read(path) else { return out };
    let text = String::from_utf8_lossy(&text);
    let mut cur = String::new();
    let mut col = [200u8, 200, 200, 255];
    for l in text.lines() {
        let l = l.trim();
        let mut it = l.split_whitespace();
        match it.next() {
            Some("newmtl") => {
                if !cur.is_empty() {
                    out.insert(cur.clone(), col);
                }
                cur = l[6..].trim().to_string();
                col = [200, 200, 200, 255];
            }
            Some("Kd") => {
                let v: Vec<f64> = it.filter_map(|x| x.parse().ok()).collect();
                if v.len() >= 3 {
                    col[0] = (v[0].clamp(0.0, 1.0) * 255.0) as u8;
                    col[1] = (v[1].clamp(0.0, 1.0) * 255.0) as u8;
                    col[2] = (v[2].clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
            Some("d") => {
                if let Some(a) = it.next().and_then(|x| x.parse::<f64>().ok()) {
                    col[3] = (a.clamp(0.15, 1.0) * 255.0) as u8;
                }
            }
            Some("Tr") => {
                if let Some(a) = it.next().and_then(|x| x.parse::<f64>().ok()) {
                    col[3] = ((1.0 - a).clamp(0.15, 1.0) * 255.0) as u8;
                }
            }
            _ => {}
        }
    }
    if !cur.is_empty() {
        out.insert(cur, col);
    }
    out
}

/// OBJ reader. ManageBIM extensions in comments (written by ManageBIM exporters / scripts):
/// `#@bimrust zup`, `#@scale s`, `#@type t`, `#@level l`, `#@guid g`, `#@prop group|name|value`, `#@rgba r g b a`.
pub fn load_obj(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.05, "Reading OBJ");
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let dir = Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut zup = false;
    let mut scale: Option<f64> = None;
    let mut source = String::new();
    let mut verts: Vec<DVec3> = Vec::new();
    let mut mats: HashMap<String, [u8; 4]> = HashMap::new();
    let mut color = [200u8, 200, 200, 255];
    let mut elements: Vec<RawElement> = Vec::new();
    let mut cur = elem(stem(path), "OBJ Object", "", Vec::new(), Vec::new());
    let mut cur_tris: Vec<Tri> = Vec::new();
    let mut named = false;
    let mut faces = 0usize;
    let total = text.len().max(1);
    let mut done = 0usize;
    for line in text.lines() {
        done += line.len() + 1;
        if faces.is_multiple_of(200_000) {
            progress(0.05 + 0.85 * done as f32 / total as f32, "Reading OBJ");
        }
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if let Some(rest) = l.strip_prefix("#@") {
            let (k, v) = rest.split_once(' ').unwrap_or((rest, ""));
            let v = v.trim();
            match k {
                "bimrust" => zup = v.contains("zup"),
                "scale" => scale = v.parse().ok(),
                "source" => source = v.to_string(),
                "type" => cur.ifc_type = v.to_string(),
                "level" => cur.storey = v.to_string(),
                "guid" => cur.guid = v.to_string(),
                "hidden" => cur.default_hidden = true,
                "prop" => {
                    let p: Vec<&str> = v.splitn(3, '|').collect();
                    if p.len() == 3 && !p[2].is_empty() {
                        cur.props.push(prop(p[0], p[1], p[2]));
                    }
                }
                "rgba" => {
                    let c: Vec<u8> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if c.len() == 4 {
                        color = [c[0], c[1], c[2], c[3].max(38)];
                    }
                }
                _ => {}
            }
            continue;
        }
        if l.starts_with('#') {
            continue;
        }
        let mut it = l.split_whitespace();
        match it.next() {
            Some("v") => {
                let c: Vec<f64> = it.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() == 3 {
                    verts.push(DVec3::new(c[0], c[1], c[2]));
                } else {
                    verts.push(DVec3::ZERO);
                }
            }
            Some("f") => {
                let n = verts.len() as i64;
                let idx: Vec<usize> = it
                    .filter_map(|tok| {
                        let i: i64 = tok.split('/').next()?.parse().ok()?;
                        let k = if i < 0 { n + i } else { i - 1 };
                        (k >= 0 && k < n).then_some(k as usize)
                    })
                    .collect();
                for k in 1..idx.len().saturating_sub(1) {
                    cur_tris.push(([verts[idx[0]], verts[idx[k]], verts[idx[k + 1]]], color));
                }
                faces += 1;
            }
            Some("o") | Some("g") => {
                let name = l[1..].trim().to_string();
                if !cur_tris.is_empty() {
                    let mut e = std::mem::replace(&mut cur, elem(name.clone(), "OBJ Object", "", Vec::new(), Vec::new()));
                    let (t, c): (Vec<_>, Vec<_>) = std::mem::take(&mut cur_tris).into_iter().unzip();
                    e.tris = t;
                    e.colors = c;
                    elements.push(e);
                } else if !name.is_empty() {
                    cur.name = name;
                }
                named = true;
            }
            Some("usemtl") => {
                let n = l[6..].trim();
                if let Some(c) = mats.get(n) {
                    color = *c;
                }
            }
            Some("mtllib") => {
                let f = l[6..].trim();
                mats.extend(parse_mtl(&dir.join(f)));
            }
            _ => {}
        }
    }
    if !cur_tris.is_empty() {
        let (t, c): (Vec<_>, Vec<_>) = cur_tris.into_iter().unzip();
        cur.tris = t;
        cur.colors = c;
        elements.push(cur);
    }
    let mut warnings = Vec::new();
    if !zup {
        warnings.push("OBJ assumed Y-up (standard) and converted to Z-up.".into());
    }
    let all: Vec<[DVec3; 3]> = elements.iter().flat_map(|e| e.tris.iter().copied()).collect();
    let s = match scale {
        Some(s) => s,
        None => unit_guess(&all, &mut warnings),
    };
    for e in elements.iter_mut() {
        let mut keep_t = Vec::with_capacity(e.tris.len());
        let mut keep_c = Vec::with_capacity(e.tris.len());
        for (t, c) in e.tris.iter().zip(e.colors.iter()) {
            let t2 = t.map(|p| {
                let p = if zup { p } else { DVec3::new(p.x, -p.z, p.y) };
                p * s
            });
            if valid(&t2) {
                keep_t.push(t2);
                keep_c.push(*c);
            }
        }
        e.tris = keep_t;
        e.colors = keep_c;
        if e.ifc_type == "OBJ Object" && !named {
            e.ifc_type = "Mesh".into();
        }
        let mut p = vec![prop("Element", "Name", e.name.clone()), prop("Element", "Type", e.ifc_type.clone())];
        p.append(&mut e.props);
        e.props = p;
    }
    let mut info = vec![("Vertices".to_string(), verts.len().to_string()), ("Faces".to_string(), faces.to_string())];
    if !source.is_empty() {
        info.push(("Converted from".into(), source));
    }
    finish(path, elements, info, warnings, if zup { "OBJ (ManageBIM export)" } else { "Wavefront OBJ" })
}

// ====================================================================== STL
pub fn load_stl(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.05, "Reading STL");
    let d = std::fs::read(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let gray = [190u8, 190, 195, 255];
    let mut solids: Vec<(String, Vec<[DVec3; 3]>)> = Vec::new();
    let binary = d.len() >= 84 && {
        let n = u32::from_le_bytes([d[80], d[81], d[82], d[83]]) as usize;
        84 + n * 50 == d.len()
    };
    if binary {
        let n = u32::from_le_bytes([d[80], d[81], d[82], d[83]]) as usize;
        let f = |o: usize| f32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as f64;
        let mut tris = Vec::with_capacity(n);
        for i in 0..n {
            let o = 84 + i * 50 + 12;
            let p = |k: usize| DVec3::new(f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8));
            tris.push([p(0), p(1), p(2)]);
        }
        solids.push((stem(path), tris));
    } else {
        let text = String::from_utf8_lossy(&d);
        let mut cur: Option<(String, Vec<[DVec3; 3]>)> = None;
        let mut pts: Vec<DVec3> = Vec::new();
        for l in text.lines() {
            let l = l.trim();
            if let Some(n) = l.strip_prefix("solid") {
                let name = n.trim();
                cur = Some((if name.is_empty() { stem(path) } else { name.to_string() }, Vec::new()));
            } else if let Some(v) = l.strip_prefix("vertex") {
                let c: Vec<f64> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if c.len() == 3 {
                    pts.push(DVec3::new(c[0], c[1], c[2]));
                }
                if pts.len() == 3 {
                    let t = [pts[0], pts[1], pts[2]];
                    pts.clear();
                    cur.get_or_insert_with(|| (stem(path), Vec::new())).1.push(t);
                }
            } else if l.starts_with("endsolid") {
                if let Some(s) = cur.take() {
                    solids.push(s);
                }
            }
        }
        if let Some(s) = cur.take() {
            solids.push(s);
        }
    }
    let mut warnings = Vec::new();
    let all: Vec<[DVec3; 3]> = solids.iter().flat_map(|s| s.1.iter().copied()).collect();
    let s = unit_guess(&all, &mut warnings);
    let elements = solids
        .into_iter()
        .map(|(n, t)| {
            let tris: Vec<Tri> = t.into_iter().map(|t| (t.map(|p| p * s), gray)).filter(|t| valid(&t.0)).collect();
            elem(n.clone(), "STL Solid", "", vec![prop("Element", "Name", n)], tris)
        })
        .collect();
    finish(path, elements, vec![("Encoding".into(), if binary { "binary".into() } else { "ASCII".into() })], warnings, "STL")
}

// ====================================================================== PLY
pub fn load_ply(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.05, "Reading PLY");
    let d = std::fs::read(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let hend = d.windows(10).position(|w| w == b"end_header").ok_or("Not a PLY file (no end_header).")?;
    let mut body = hend + 10;
    while body < d.len() && (d[body] == b'\r' || d[body] == b'\n') {
        body += 1;
        if d[body - 1] == b'\n' {
            break;
        }
    }
    let header = String::from_utf8_lossy(&d[..hend]);
    let mut fmt = "ascii".to_string();
    // (element name, count, properties: (name, type, list count type))
    type ElemRows = Vec<(String, usize, Vec<(String, String, Option<String>)>)>;
    let mut elems: ElemRows = Vec::new();
    for l in header.lines() {
        let t: Vec<&str> = l.split_whitespace().collect();
        match t.first().copied() {
            Some("format") => fmt = t.get(1).unwrap_or(&"ascii").to_string(),
            Some("element") if t.len() >= 3 => elems.push((t[1].to_string(), t[2].parse().unwrap_or(0), Vec::new())),
            Some("property") if t.len() >= 3 => {
                if let Some(e) = elems.last_mut() {
                    if t[1] == "list" && t.len() >= 5 {
                        e.2.push((t[4].to_string(), t[3].to_string(), Some(t[2].to_string())));
                    } else {
                        e.2.push((t[2].to_string(), t[1].to_string(), None));
                    }
                }
            }
            _ => {}
        }
    }
    if fmt == "binary_big_endian" {
        return Err("Big-endian binary PLY is not supported - re-save as ASCII or little endian.".into());
    }
    let size = |ty: &str| match ty {
        "char" | "uchar" | "int8" | "uint8" => 1,
        "short" | "ushort" | "int16" | "uint16" => 2,
        "int" | "uint" | "int32" | "uint32" | "float" | "float32" => 4,
        "double" | "float64" => 8,
        _ => 4,
    };
    let rd = |ty: &str, b: &[u8]| -> f64 {
        match ty {
            "char" | "int8" => b[0] as i8 as f64,
            "uchar" | "uint8" => b[0] as f64,
            "short" | "int16" => i16::from_le_bytes([b[0], b[1]]) as f64,
            "ushort" | "uint16" => u16::from_le_bytes([b[0], b[1]]) as f64,
            "int" | "int32" => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            "uint" | "uint32" => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            "double" | "float64" => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
        }
    };
    let mut verts: Vec<DVec3> = Vec::new();
    let mut vcol: Vec<[u8; 4]> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    // the scalar properties of faces (segment, label, object_id, material_index, colour...) and of vertices
    let mut face_vals: Vec<Vec<(String, f64)>> = Vec::new();
    let mut vstats: std::collections::BTreeMap<String, (f64, f64, f64, usize)> = std::collections::BTreeMap::new();
    let mut other: Vec<(String, usize)> = Vec::new();
    let ascii = fmt == "ascii";
    let text = if ascii { String::from_utf8_lossy(&d[body..]).to_string() } else { String::new() };
    let mut toks = text.split_ascii_whitespace();
    let mut pos = body;
    for (name, count, props) in &elems {
        for _ in 0..*count {
            let mut vals: HashMap<&str, f64> = HashMap::new();
            let mut list: Vec<usize> = Vec::new();
            for (pn, ty, lt) in props {
                if let Some(lt) = lt {
                    let n = if ascii {
                        toks.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0) as usize
                    } else {
                        let s = size(lt);
                        let v = rd(lt, d.get(pos..pos + s).ok_or("PLY truncated")?) as usize;
                        pos += s;
                        v
                    };
                    for _ in 0..n {
                        let v = if ascii {
                            toks.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0)
                        } else {
                            let s = size(ty);
                            let v = rd(ty, d.get(pos..pos + s).ok_or("PLY truncated")?);
                            pos += s;
                            v
                        };
                        if pn.contains("vertex") {
                            list.push(v as usize);
                        }
                    }
                } else {
                    let v = if ascii {
                        toks.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0)
                    } else {
                        let s = size(ty);
                        let v = rd(ty, d.get(pos..pos + s).ok_or("PLY truncated")?);
                        pos += s;
                        v
                    };
                    vals.insert(pn.as_str(), v);
                }
            }
            if name == "vertex" {
                verts.push(DVec3::new(*vals.get("x").unwrap_or(&0.0), *vals.get("y").unwrap_or(&0.0), *vals.get("z").unwrap_or(&0.0)));
                let c = |k: &str, k2: &str| vals.get(k).or(vals.get(k2)).copied();
                vcol.push(match (c("red", "r"), c("green", "g"), c("blue", "b")) {
                    (Some(r), Some(g), Some(b)) => [r as u8, g as u8, b as u8, 255],
                    _ => [190, 190, 195, 255],
                });
                for (k, v) in &vals {
                    if !["x", "y", "z", "nx", "ny", "nz", "red", "green", "blue", "alpha", "r", "g", "b", "a", "s", "t", "u", "v", "texture_u", "texture_v"].contains(k) {
                        let e = vstats.entry(k.to_string()).or_insert((f64::INFINITY, f64::NEG_INFINITY, 0.0, 0));
                        e.0 = e.0.min(*v);
                        e.1 = e.1.max(*v);
                        e.2 += *v;
                        e.3 += 1;
                    }
                }
            } else if name == "face" && list.len() >= 3 {
                faces.push(list);
                let mut fv: Vec<(String, f64)> = vals.iter().map(|(k, v)| (k.to_string(), *v)).collect();
                fv.sort_by(|a, b| a.0.cmp(&b.0));
                face_vals.push(fv);
            }
        }
        if name == "vertex" {
            progress(0.4, "Reading PLY faces");
        } else if name != "face" {
            other.push((name.clone(), *count));
        }
    }
    let mut warnings = Vec::new();
    if faces.is_empty() && !verts.is_empty() {
        return Err("This PLY is a point cloud (no faces). Point clouds are not supported yet.".into());
    }
    // faces are split into elements by the first identifying attribute found (as in segmented scans,
    // classified photogrammetry models or exports with objects)
    const IDS: [&str; 10] = ["object_id", "objectid", "instance", "instance_id", "segment", "segment_id", "label", "class", "category", "material_index"];
    let id_key = IDS.iter().find(|k| face_vals.first().is_some_and(|fv| fv.iter().any(|(n, _)| n.eq_ignore_ascii_case(k)))).map(|s| s.to_string());
    let fval = |fv: &[(String, f64)], k: &str| fv.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|x| x.1);
    type ColorGroups = std::collections::BTreeMap<i64, (Vec<Tri>, std::collections::BTreeMap<String, (f64, f64, usize)>)>;
    let mut groups: ColorGroups = std::collections::BTreeMap::new();
    for (fi, f) in faces.iter().enumerate() {
        let fv = face_vals.get(fi).map(|v| v.as_slice()).unwrap_or(&[]);
        let gid = id_key.as_deref().and_then(|k| fval(fv, k)).map(|v| v as i64).unwrap_or(i64::MIN);
        // the face colour (if present) takes priority over the vertex colour
        let fcol = match (fval(fv, "red"), fval(fv, "green"), fval(fv, "blue")) {
            (Some(r), Some(g), Some(b)) => Some([r as u8, g as u8, b as u8, 255]),
            _ => None,
        };
        let g = groups.entry(gid).or_default();
        for k in 1..f.len() - 1 {
            let (a, b, c) = (f[0], f[k], f[k + 1]);
            if a < verts.len() && b < verts.len() && c < verts.len() {
                g.0.push(([verts[a], verts[b], verts[c]], fcol.unwrap_or(vcol[a])));
            }
        }
        for (n, v) in fv {
            if ["red", "green", "blue", "alpha"].contains(&n.as_str()) || Some(n) == id_key.as_ref() {
                continue;
            }
            let e = g.1.entry(n.clone()).or_insert((f64::INFINITY, f64::NEG_INFINITY, 0));
            e.0 = e.0.min(*v);
            e.1 = e.1.max(*v);
            e.2 += 1;
        }
    }
    let all: Vec<[DVec3; 3]> = groups.values().flat_map(|g| g.0.iter().map(|t| t.0)).collect();
    let s = unit_guess(&all, &mut warnings);
    let num = |v: f64| if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v:.4}") };
    let n = stem(path);
    let mut els = Vec::new();
    for (gid, (tris, st)) in groups {
        let tris: Vec<Tri> = tris.into_iter().map(|(t, c)| (t.map(|p| p * s), c)).filter(|t| valid(&t.0)).collect();
        if tris.is_empty() {
            continue;
        }
        let name = match (&id_key, gid) {
            (Some(k), g) if g != i64::MIN => format!("{n} {k} {g}"),
            _ => n.clone(),
        };
        let mut props = vec![prop("Element", "Name", name.clone()), prop("Element", "Faces", (tris.len()).to_string())];
        if let (Some(k), true) = (&id_key, gid != i64::MIN) {
            props.push(prop("PLY", k, gid.to_string()));
        }
        for (k, (lo, hi, _)) in &st {
            props.push(prop("PLY face", k, if lo == hi { num(*lo) } else { format!("{} … {}", num(*lo), num(*hi)) }));
        }
        els.push(elem(name, "PLY Mesh", "", props, tris));
    }
    // vertex attributes (quality, intensity, confidence...) and the header comments - on all elements
    let mut shared: Vec<Prop> = vstats.iter().map(|(k, (lo, hi, sum, c))| prop("PLY vertex", k, format!("{} … {} (mean {})", num(*lo), num(*hi), num(sum / (*c).max(1) as f64)))).collect();
    for l in header.lines() {
        let l = l.trim();
        if let Some(c) = l.strip_prefix("comment ").or_else(|| l.strip_prefix("obj_info ")) {
            let c = c.trim();
            match c.split_once(' ').filter(|(k, _)| k.len() <= 30 && !k.contains(':')) {
                Some((k, v)) if ["author", "generated", "created", "software", "unit", "units", "textureFile", "date", "source"].iter().any(|x| k.eq_ignore_ascii_case(x)) => shared.push(prop("PLY header", k, v.trim().to_string())),
                _ => shared.push(prop("PLY header", &format!("Comment {}", shared.iter().filter(|p| &*p.group == "PLY header").count() + 1), c.to_string())),
            }
        }
    }
    for (en, c) in &other {
        shared.push(prop("PLY header", &format!("Element {en}"), c.to_string()));
    }
    for e in &mut els {
        e.props.extend(shared.iter().cloned());
    }
    finish(path, els, vec![("Encoding".into(), fmt)], warnings, "PLY")
}

// ====================================================================== DXF

/// The object coordinate system (OCS) for normal `n` - the AutoCAD "arbitrary axis" algorithm.
pub(crate) fn ocs_matrix(n: DVec3) -> DMat4 {
    let n = n.normalize_or(DVec3::Z);
    if n.abs_diff_eq(DVec3::Z, 1e-12) {
        return DMat4::IDENTITY;
    }
    let ax = if n.x.abs() < 1.0 / 64.0 && n.y.abs() < 1.0 / 64.0 { DVec3::Y.cross(n) } else { DVec3::Z.cross(n) }.normalize();
    let ay = n.cross(ax).normalize();
    DMat4::from_cols(ax.extend(0.0), ay.extend(0.0), n.extend(0.0), glam::DVec4::W)
}

/// The plane a drawing was cut from: (axis, value, mirrored, origin at export time).
pub type CutPlane = (usize, f32, bool, glam::DVec3);

/// The marker line left in a drawing by „Cut to DWG” (`MB_CUT_PLANE axis=… value=…`): the tiny text on layer
/// MB_CUT_PLANE. Read from the document that is already open, so a drawing is never read a second time for it.
pub fn cut_plane_line_in_doc(doc: &acadrust::CadDocument) -> Option<String> {
    doc.model_space_entities().find_map(|e| {
        let v = match e {
            acadrust::EntityType::Text(t) => t.value.trim(),
            acadrust::EntityType::MText(t) => t.value.trim(),
            _ => return None,
        };
        v.starts_with("MB_CUT_PLANE").then(|| v.to_string())
    })
}

/// The cut plane of a loaded drawing: the `.mbplane` sidecar, then the marker the reader found in the drawing
/// (`~cut_plane` in the model info), then - DXF only, a cheap scan of the text - the comment in the header.
pub fn cut_plane_for_model(path: &str, m: &crate::model::RawModel) -> Option<CutPlane> {
    if let Some(c) = std::fs::read_to_string(format!("{path}.mbplane")).ok().and_then(|s| parse_cut_plane(s.lines().next().unwrap_or(""))) {
        return Some(c);
    }
    if let Some(c) = m.info.iter().find(|(k, _)| k == "~cut_plane").and_then(|(_, v)| parse_cut_plane(v)) {
        return Some(c);
    }
    if path.to_ascii_lowercase().ends_with(".dxf") {
        let d = std::fs::read(path).ok()?;
        return String::from_utf8_lossy(&d).lines().map(|l| l.trim()).find_map(parse_cut_plane);
    }
    None
}

/// `MB_CUT_PLANE axis=1 value=12.5 mirror=0 origin=x,y,z` -> the plane (None for any other text).
pub fn parse_cut_plane(line: &str) -> Option<CutPlane> {
    {
        let parse = |line: &str| -> Option<CutPlane> {
        if !line.starts_with("MB_CUT_PLANE") { return None; }
        let (mut axis, mut value, mut mirror, mut origin) = (None, None, false, glam::DVec3::ZERO);
        for part in line.split_whitespace().skip(1) {
            if let Some(v) = part.strip_prefix("axis=") { axis = v.parse::<usize>().ok(); }
            else if let Some(v) = part.strip_prefix("value=") { value = v.parse::<f32>().ok(); }
            else if let Some(v) = part.strip_prefix("mirror=") { mirror = v == "1"; }
            else if let Some(v) = part.strip_prefix("origin=") {
                let c: Vec<f64> = v.split(',').filter_map(|x| x.parse().ok()).collect();
                if c.len() == 3 { origin = glam::DVec3::new(c[0], c[1], c[2]); }
            }
        }
        Some((axis?, value?, mirror, origin))
    };
        parse(line.trim())
    }
}

/// Reads the metadata left by „Cut to DWG” from a drawing on disk (used when a drawing is added as an overlay):
/// the `.mbplane` sidecar, then the marker in the drawing.
pub fn read_cut_plane_meta(path: &str) -> Option<CutPlane> {
    if let Some(c) = std::fs::read_to_string(format!("{path}.mbplane")).ok().and_then(|s| parse_cut_plane(s.lines().next().unwrap_or(""))) {
        return Some(c);
    }
    // the hidden text in the drawing (layer MB_CUT_PLANE), then - DXF only - the comment in the header
    if let Some(c) = open_cad_document(path).ok().and_then(|d| cut_plane_line_in_doc(&d)).and_then(|l| parse_cut_plane(&l)) {
        return Some(c);
    }
    if path.to_ascii_lowercase().ends_with(".dxf") {
        let d = std::fs::read(path).ok()?;
        return String::from_utf8_lossy(&d).lines().map(|l| l.trim()).find_map(parse_cut_plane);
    }
    None
}

pub fn load_dxf(path: &str, progress: &dyn Fn(f32, &str), layer_filter: Option<&[String]>) -> Result<RawModel, String> {
    // the same reader as DWG (acadrust): blocks, attributes, XDATA, ACIS, Plant 3D, without parsing text here
    progress(0.05, "Reading DXF");
    match acadrust::DxfReader::from_file(path).and_then(|r| r.read()) {
        Ok(doc) => {
            let acis = crate::acis::mesh_document(&doc, &|f, s| progress(0.1 + f * 0.3, s));
            let plant = crate::plant3d::collect(&doc);
            crate::cad3d::to_model(&doc, &crate::file_name(path), progress, acis, plant, layer_filter).map(|mut m| {
                if let Some(f) = m.info.iter_mut().find(|(k, _)| k == "Format") {
                    f.1 = "DXF".into();
                }
                m
            })
        }
        Err(e) => Err(format!("{}: this DXF cannot be read ({e}). Save it again from AutoCAD (ASCII DXF 2000 or newer) or as DWG.", crate::file_name(path))),
    }
}

// ====================================================================== external converters
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tools {
    /// nwd2bimc.exe (ManageBIM for Navisworks): opens NWD / NWC / NWF / RVT through the installed Navisworks
    #[serde(default)]
    pub navisworks: String,
    /// preferred Navisworks version for opening NWD / NWC / RVT (0 = automatic: the newest supported)
    #[serde(default)]
    pub navis_year: u32,
}

static TOOLS: RwLock<Option<Tools>> = RwLock::new(None);

pub fn set_tools(t: Tools) {
    *TOOLS.write().unwrap_or_else(|e| e.into_inner()) = Some(t);
}

fn tools() -> Tools {
    TOOLS.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

pub fn detect_tools() -> Tools {
    Tools {
        navisworks: find_nwd2bimc().unwrap_or_default(),
        navis_year: 0,
    }
}

/// nwd2bimc.exe next to ManageBIM.exe (AddIns\Navisworks\, AddIns\ or the same folder) - only if Navisworks is installed.
pub fn find_nwd2bimc() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let navis_installed = ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os).any(|pf| {
        std::fs::read_dir(PathBuf::from(pf).join("Autodesk"))
            .map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with("Navisworks") && e.path().join("Autodesk.Navisworks.Automation.dll").is_file()))
            .unwrap_or(false)
    });
    if !navis_installed {
        return None;
    }
    [dir.join("AddIns").join("Navisworks").join("nwd2bimc.exe"), dir.join("AddIns").join("nwd2bimc.exe"), dir.join("nwd2bimc.exe")]
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

pub const NAVIS_EXT: [&str; 4] = ["nwd", "nwc", "nwf", "rvt"];

/// Can this computer convert through Navisworks (the program and the ManageBIM converter are installed)?
pub fn navisworks_ready() -> bool {
    Path::new(&tools().navisworks).is_file() || find_nwd2bimc().is_some()
}

/// NWD / NWC / NWF / RVT: closed Autodesk formats. We open them through the installed Navisworks
/// (the official API, the ManageBIM add-in) - converted to .bimc and read from there.
pub fn convert_navisworks(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    let ext = ext_of(path).to_uppercase();
    let mut exe = tools().navisworks;
    if exe.is_empty() || !Path::new(&exe).is_file() {
        exe = find_nwd2bimc().unwrap_or_default();
    }
    if exe.is_empty() {
        return Err(format!(
            "{ext} is a closed Autodesk format. ManageBIM opens it through Autodesk Navisworks Manage / Simulate installed on this PC, with the ManageBIM add-in \
             (run AddIns\\ManageBIM-Navisworks-AddIn.exe). Without Navisworks: export the model to IFC or, in Navisworks, Tool add-ins > Export to ManageBIM (.bimc)."
        ));
    }
    // the installed versions, in trial order; if one fails (e.g. 2027, not yet supported) we move on to the next
    let years = navis_years();
    let mut errors: Vec<String> = Vec::new();
    let tries: Vec<Option<u32>> = if years.is_empty() { vec![None] } else { years.iter().map(|y| Some(*y)).collect() };
    for y in tries {
        match run_nwd2bimc(&exe, path, y, progress) {
            Ok(m) => {
                if let Some(y) = y {
                    *NAVIS_GOOD.write().unwrap_or_else(|e| e.into_inner()) = Some(y);
                }
                return Ok(m);
            }
            Err(e) => errors.push(match y {
                Some(y) => format!("Navisworks {y}: {e}"),
                None => e,
            }),
        }
    }
    Err(format!("Navisworks could not convert {}: {}", file_name_of(path), errors.join(" | ")))
}

/// the Navisworks version that worked last time (tried first)
static NAVIS_GOOD: RwLock<Option<u32>> = RwLock::new(None);

/// The installed Navisworks Manage / Simulate versions, in trial order: the one chosen in settings,
/// the one that worked last time, the supported ones (2026 -> 2022), then the newer ones (2027+).
pub fn navis_years() -> Vec<u32> {
    let mut found: Vec<u32> = Vec::new();
    for pf in ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os) {
        if let Ok(rd) = std::fs::read_dir(PathBuf::from(pf).join("Autodesk")) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if let Some(y) = n.strip_prefix("Navisworks Manage ").or_else(|| n.strip_prefix("Navisworks Simulate ")).and_then(|y| y.trim().parse::<u32>().ok()) {
                    if e.path().join("Autodesk.Navisworks.Automation.dll").is_file() && !found.contains(&y) {
                        found.push(y);
                    }
                }
            }
        }
    }
    order_years(&found, tools().navis_year, *NAVIS_GOOD.read().unwrap_or_else(|e| e.into_inner()))
}

/// the trial order (separate, for tests)
pub fn order_years(found: &[u32], preferred: u32, good: Option<u32>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for y in [Some(preferred).filter(|y| *y > 0), good].into_iter().flatten() {
        if found.contains(&y) && !out.contains(&y) {
            out.push(y);
        }
    }
    let mut sup: Vec<u32> = found.iter().copied().filter(|y| *y <= LAST_SUPPORTED_NAVIS && !out.contains(y)).collect();
    sup.sort_unstable_by(|a, b| b.cmp(a));
    let mut newer: Vec<u32> = found.iter().copied().filter(|y| *y > LAST_SUPPORTED_NAVIS && !out.contains(y)).collect();
    newer.sort_unstable();
    out.extend(sup);
    out.extend(newer);
    out
}

/// the latest Navisworks version for which the ManageBIM add-in exists
pub const LAST_SUPPORTED_NAVIS: u32 = 2026;

/// Timeout for nwd2bimc (seconds). Large models can take a long time; this is a safety net.
const NWD2BIMC_TIMEOUT_SECS: u64 = 3600; // 1 hour

fn run_nwd2bimc(exe: &str, path: &str, year: Option<u32>, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    let ext = ext_of(path).to_uppercase();
    progress(0.02, &match year {
        Some(y) => format!("Starting Navisworks {y} (background) - the first open converts the model, next time it opens from the cache"),
        None => "Starting Navisworks (background) - the first open converts the model, next time it opens from the cache".to_string(),
    });
    let dir = temp_dir("navis")?;
    let out = dir.join("model.bimc");
    let mut c = cmd(exe);
    if let Some(y) = year {
        c.arg("--year").arg(y.to_string());
    }
    c.arg(path).arg(&out).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    // Cancel or a read error unwinds past this point: Drop ends the hidden Navisworks that would otherwise keep running.
    let mut guard = KillOnDrop(c.spawn().map_err(|e| format!("Navisworks converter could not be started: {e}"))?);
    let child = &mut guard.0;
    // errors on a separate thread (otherwise a full stderr buffer can block the process)
    let err_pipe = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = err_pipe {
            use std::io::Read;
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    // real progress: "PROGRESS <0..1>\t<text>" from nwd2bimc (read from the Navisworks add-in)
    let (tx, rx) = std::sync::mpsc::channel();
    let stdout_pipe = child.stdout.take();
    let stdout_thread = std::thread::spawn(move || {
        if let Some(o) = stdout_pipe {
            use std::io::BufRead;
            for line in std::io::BufReader::new(o).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        }
    });

    let mut log = String::new();
    let start_wait = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(NWD2BIMC_TIMEOUT_SECS);

    loop {
        if start_wait.elapsed() >= timeout {
            let _ = guard.0.kill();
            let _ = guard.0.wait();
            let _ = stdout_thread.join();
            let _ = err_thread.join();
            let _ = std::fs::remove_dir_all(&dir);
            return Err(format!("Navisworks converter timed out after {} seconds", NWD2BIMC_TIMEOUT_SECS));
        }

        match rx.recv_timeout(std::time::Duration::from_millis(200)) {
            Ok(line) => {
                if let Some(rest) = line.strip_prefix("PROGRESS ") {
                    let (f, msg) = rest.split_once('\t').unwrap_or((rest, ""));
                    let f: f32 = f.trim().parse().unwrap_or(0.0);
                    let msg = if msg.is_empty() { "Converting in Navisworks".to_string() } else { format!("Navisworks: {msg}") };
                    progress(0.05 + 0.8 * f.clamp(0.0, 1.0), &msg);
                } else {
                    log.push_str(&line);
                    log.push('\n');
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                // Check if process has exited
                if let Ok(Some(_)) = guard.0.try_wait() {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                // stdout closed, wait for process exit
                break;
            }
        }
    }
    let _ = stdout_thread.join();

    // Wait with timeout using try_wait loop
    let status: std::process::ExitStatus;
    loop {
        match guard.0.try_wait() {
            Ok(Some(s)) => {
                status = s;
                break;
            }
            Ok(None) => { // still running
                if start_wait.elapsed() >= timeout {
                    // Timeout: kill
                    let _ = guard.0.kill();
                    let _ = guard.0.wait();
                    let _ = err_thread.join();
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(format!("Navisworks converter timed out after {} seconds", NWD2BIMC_TIMEOUT_SECS));
                }
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => return Err(format!("Navisworks converter wait error: {e}")),
        }
    }
    log.push_str(&err_thread.join().unwrap_or_default());
    if !out.is_file() || !status.success() {
        let _ = std::fs::remove_dir_all(&dir);
        let msg: Vec<&str> = log.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("Opening") && !l.starts_with("Starting")).collect();
        let detail = if msg.is_empty() { format!("exit code {:?}", status.code()) } else { msg.join(" ") };
        return Err(detail);
    }
    progress(0.86, "Reading converted model");
    // The converted model is the full-detail cache next to the source (the next open reads it instead of converting
    // again - 35 minutes for a 1.3 GB NWD). A huge model is simplified in memory while it is read, never on disk.
    let cache = crate::bimc::cache_path(path);
    let _ = std::fs::copy(&out, &cache);
    let _ = crate::bimc::write_meta(&cache, path);
    let r = crate::bimc::read(&out.to_string_lossy());
    let _ = std::fs::remove_dir_all(&dir);
    r.map(|mut m| {
        m.info.insert(0, ("Converted from".into(), format!("{ext} (Autodesk Navisworks)")));
        m
    })
}

/// The hidden Navisworks converter: killed and reaped when the load is cancelled or fails.
struct KillOnDrop(std::process::Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn cmd(exe: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut c = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

fn temp_dir(tag: &str) -> Result<PathBuf, String> {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let d = std::env::temp_dir().join(format!("bimrust_{tag}_{n}"));
    std::fs::create_dir_all(&d).map_err(|e| format!("Cannot create a temp folder: {e}"))?;
    Ok(d)
}

/// STEP / IGES / BREP: the built-in OpenCascade reader (no external programs).
pub fn load_cad(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    let ext = ext_of(path);
    let kind = crate::occt::CadKind::from_ext(&ext).ok_or_else(|| format!("Not a CAD exchange format: .{ext}"))?;
    crate::occt::load(path, kind, crate::occt::MeshQuality::default(), progress)
}

pub fn ext_of(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn file_name_of(path: &str) -> String {
    Path::new(path).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string())
}

pub fn convert_dwg(path: &str, progress: &dyn Fn(f32, &str), layer_filter: Option<&[String]>) -> Result<RawModel, String> {
    let t = tools();
    // order: the built-in reader -> Navisworks (object enablers; also when the built-in model has non-Plant 3D
    // custom entities without geometry, the model with more triangles is kept) -> ODA File Converter
    let navis = if !t.navisworks.is_empty() && Path::new(&t.navisworks).is_file() { Some(t.navisworks.clone()) } else { find_nwd2bimc() };
    let mut notes = Vec::new();
    // 1. the built-in reader: ACIS solids + Plant 3D objects (the catalog blocks) - more complete than
    //    Navisworks on Plant 3D models (which shows only the pipes). Navisworks / ODA remain the fallback.
    let tris = |m: &RawModel| m.elements.iter().map(|e| e.tris.len()).sum::<usize>();
    let native = convert_dwg_native(path, progress, layer_filter);
    match &native {
        Ok(m) => {
            // non-Plant 3D custom entities without geometry (e.g. AutoCAD Architecture / MEP objects): Navisworks
            // can draw them through object enablers -> we try it and keep the more complete model
            let foreign = m.info.iter().any(|(k, v)| k == "Custom objects without 3D geometry" && v.split(", ").any(|c| !c.split_once(' ').map(|(_, n)| n.starts_with("ACPP")).unwrap_or(true)));
            if !(foreign && navis.is_some()) {
                return native;
            }
        }
        Err(e) => notes.push(e.clone()),
    }
    let with_note = |mut m: RawModel, notes: &[String]| {
        for n in notes {
            m.warnings.insert(0, format!("The built-in DWG reader could not open it: {n}"));
        }
        m
    };
    if navis.is_some() {
        match convert_navisworks(path, progress) {
            Ok(n) => {
                return Ok(match native {
                    Ok(m) if tris(&m) >= tris(&n) => m,
                    Ok(_) => n,
                    Err(_) => with_note(n, &notes),
                })
            }
            Err(_) => {
                if let Ok(m) = native {
                    return Ok(m);
                }
            }
        }
    }
    native
}

/// The built-in DWG reader (acadrust, pure Rust, MPL-2.0): DWG -> DXF in memory -> the DXF loader.
/// 3D faces, meshes, polyface, blocks, layers. ACIS solids (3DSOLID / REGION / BODY / surfaces)
/// are translated to OpenCascade B-rep and triangulated (`crate::acis`); only those that fail are reported.
/// Autodesk Plant 3D objects (custom entities, "UNKNOWN" in acadrust) are placed from their proxy graphics
/// and from the references to the catalog blocks (`crate::plant3d`).
/// Opens a DWG with the built-in reader. Damaged / unknown records (e.g. some large Plant 3D DWGs): read again in
/// recovery mode, which skips what cannot be decoded instead of giving up the whole file - the second value is then
/// the reason.
pub fn open_dwg(path: &str) -> Result<(acadrust::CadDocument, Option<String>), String> {
    use acadrust::DwgReader;
    let mut reader = DwgReader::from_mmap(path).map_err(|e| format!("Cannot open the DWG: {e}"))?;
    match reader.read() {
        Ok(d) => Ok((d, None)),
        Err(e) => {
            let mut r = DwgReader::from_mmap(path).map_err(|e| format!("Cannot open the DWG: {e}"))?;
            r.options.failsafe = true;
            let d = r.read().map_err(|e2| format!("Cannot read the DWG: {e} (recovery: {e2})"))?;
            Ok((d, Some(e.to_string())))
        }
    }
}

pub fn convert_dwg_native(path: &str, progress: &dyn Fn(f32, &str), layer_filter: Option<&[String]>) -> Result<RawModel, String> {
    progress(0.05, "Reading DWG (built-in reader)");
    let (doc, recovered) = open_dwg(path)?;
    let mut m = convert_dwg_doc(doc, &file_name_of(path), progress, layer_filter)?;
    attach_plant_db(&mut m, Path::new(path), progress);
    if let Some(e) = recovered {
        m.warnings.insert(0, format!("The DWG has damaged or unsupported records and was read in recovery mode; objects that could not be decoded are missing ({e})."));
    }
    Ok(m)
}

/// The Plant 3D engineering properties (Line Number, Size, Spec, Tag...) from the project database (Piping.dcf,
/// found by walking up from the DWG folder), read only. Without the database: the model stays as it is.
pub fn attach_plant_db(m: &mut RawModel, dwg: &Path, progress: &dyn Fn(f32, &str)) {
    if !m.elements.iter().any(|e| e.props.iter().any(|p| &*p.name == "Entity" && p.value.starts_with("ACPP"))) {
        return;
    }
    progress(0.96, "Reading Plant 3D project properties");
    match crate::plant3d_db::attach(m, dwg) {
        Ok(Some((db, hit, total))) => m.info.push(("Plant 3D project".into(), format!("{}: properties for {hit} of {total} objects", db.display()))),
        Ok(None) => {}
        Err(e) => m.warnings.push(format!("Plant 3D project database could not be read ({e}) - objects are shown without engineering properties.")),
    }
}

/// Custom entities (Plant 3D and others) in model space that did not become elements: (total, per class).
fn custom_not_shown(doc: &acadrust::CadDocument, shown: &std::collections::HashSet<String>) -> (usize, Vec<(String, usize)>) {
    let mut by: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for e in doc.model_space_entities() {
        if let acadrust::EntityType::Unknown(u) = e {
            if !shown.contains(&format!("{:X}", u.common.handle.value())) {
                *by.entry(u.dxf_name.clone()).or_default() += 1;
            }
        }
    }
    (by.values().sum(), by.into_iter().collect())
}

/// Like `convert_dwg_native`, for an acadrust document already read (or built in memory, in tests).
/// `name` = the file name, used in messages.
pub fn convert_dwg_doc(doc: acadrust::CadDocument, name: &str, progress: &dyn Fn(f32, &str), layer_filter: Option<&[String]>) -> Result<RawModel, String> {
    let acis = crate::acis::mesh_document(&doc, &|f, s| progress(0.2 + f * 0.2, s));
    let plant = crate::plant3d::collect(&doc);
    let shown: std::collections::HashSet<String> = plant.iter().map(|o| o.handle.clone()).collect();
    let (hidden, hidden_by) = custom_not_shown(&doc, &shown);
    progress(0.4, "Building the 3D model");
    // straight from the document: no converter, no DXF text in between
    let r = crate::cad3d::to_model(&doc, "model.dxf", &|f, s| progress(0.45 + f * 0.5, s), acis, plant, layer_filter);
    drop(doc);
    // the DXF loader messages refer to the temporary file: we put them under the DWG name
    let mut m = r.map_err(|e| {
        let e = e.replace("model.dxf", name);
        if e.contains("no 3D geometry") {
            format!("{name}: no 3D model in this DWG (2D drawing). ManageBIM shows 3D models - open the 3D DWG / NWC of the project.")
        } else {
            e
        }
    })?;
    m.info.insert(0, ("Converted from".into(), "DWG (built-in reader)".into()));
    if hidden > 0 {
        // e.g. welds (ACPPCONNECTOR without a block), grids, isometric symbols: no 3D geometry in the proxy
        let list: Vec<String> = hidden_by.iter().map(|(c, n)| format!("{n} {c}")).collect();
        m.info.push(("Custom objects without 3D geometry".into(), list.join(", ")));
    }
    Ok(m)
}

/// DXF -> DWG with the built-in DWG writer (acadrust, AutoCAD 2018 / AC1032), no other program. Returns the DWG
/// path; the written DWG is re-read as a check.
pub fn dxf_to_dwg(dxf: &str) -> Result<String, String> {
    dxf_to_dwg_native(dxf)
}

/// the built-in DWG writer; checks the result by re-reading it (the same number of entities)
pub fn dxf_to_dwg_native(dxf: &str) -> Result<String, String> {
    let mut doc = acadrust::DxfReader::from_file(dxf).and_then(|r| r.read()).map_err(|e| format!("cannot read the DXF ({e})"))?;
    let n = doc.entities().count();
    doc.version = acadrust::types::DxfVersion::AC1032;
    let out = Path::new(dxf).with_extension("dwg");
    acadrust::DwgWriter::write_to_file(&out, &doc).map_err(|e| format!("built-in DWG writer failed ({e})"))?;
    let back = acadrust::DwgReader::from_mmap(&out).and_then(|mut r| r.read()).map_err(|e| format!("the written DWG could not be read back ({e})"))?;
    let m = back.entities().count();
    if m < n {
        return Err(format!("the written DWG has {m} of {n} entities"));
    }
    Ok(out.to_string_lossy().to_string())
}

// ====================================================================== grids from DWG / DXF
/// Grids found in a drawing: (label, end 1, end 2) in metres, plus the layers with lines (to choose from).
pub struct CadGrids {
    pub grids: Vec<(String, [f64; 2], [f64; 2])>,
    pub layer: String,
    /// (layer, number of lines), the most likely ones for grids first
    pub layers: Vec<(String, usize)>,
    pub scale: f64,
}

/// Opens a DWG or DXF with the built-in reader (acadrust). The document is what every 2D / 3D reader works on:
/// nothing is converted to DXF text.
pub fn open_cad_document(path: &str) -> Result<acadrust::CadDocument, String> {
    if path.to_lowercase().ends_with(".dwg") {
        return open_dwg(path).map(|(d, _)| d);
    }
    let mut head = [0u8; 18];
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let _ = f.read(&mut head);
    }
    if head.starts_with(b"AutoCAD Binary DXF") {
        return Err("Binary DXF is not supported - save as ASCII DXF.".into());
    }
    acadrust::DxfReader::from_file(path)
        .map_err(|e| format!("Cannot open the DXF: {e}"))?
        .read()
        .map_err(|e| format!("Cannot read the DXF: {e}"))
}

/// Drawing units -> metres: $INSUNITS, or (unknown units) a guess from the size of the drawing: architectural
/// drawings with lines over 1000 units long are in mm.
fn cad_scale(insunits: i16, longest: f64) -> f64 {
    match crate::plant3d::unit_m(insunits) {
        Some(u) => u,
        None if longest > 1000.0 => 0.001,
        None => 1.0,
    }
}

/// 2D drawing (DWG / DXF) as lines in metres - the lines, polylines, arcs, circles, ellipses, splines and blocks of
/// the 2D reader (`cad2d`), on the layers that are on. Returns (layer, x1, y1, x2, y2) and the applied scale.
pub fn cad_lines(path: &str) -> Result<(crate::model::CadSegs, f64), String> {
    let doc = open_cad_document(path)?;
    Ok(cad_lines_from_doc(&doc))
}

pub fn cad_lines_from_doc(doc: &acadrust::CadDocument) -> (crate::model::CadSegs, f64) {
    let d = crate::cad2d::from_document(doc, "");
    let (ox, oy) = (d.origin[0], d.origin[1]);
    let mut out: crate::model::CadSegs = d
        .segs
        .iter()
        .filter_map(|s| {
            let l = d.layers.get(s.layer as usize)?;
            l.on.then(|| (l.name.clone(), [s.a[0] as f64 + ox, s.a[1] as f64 + oy, s.b[0] as f64 + ox, s.b[1] as f64 + oy]))
        })
        .collect();
    let longest = out.iter().map(|s| (s.1[0] - s.1[2]).abs().max((s.1[1] - s.1[3]).abs())).fold(0.0, f64::max);
    let scale = cad_scale(doc.header.insertion_units, longest);
    for s in &mut out {
        for v in &mut s.1 {
            *v *= scale;
        }
    }
    (out, scale)
}

/// An overlay read with ONE opening of the drawing: its lines (metres) and the plane it was cut from, if any.
pub fn read_overlay(path: &str) -> Result<(crate::model::CadSegs, Option<CutPlane>), String> {
    let doc = open_cad_document(path)?;
    let sidecar = std::fs::read_to_string(format!("{path}.mbplane")).ok().and_then(|s| parse_cut_plane(s.lines().next().unwrap_or("")));
    let cut = sidecar.or_else(|| cut_plane_line_in_doc(&doc).and_then(|l| parse_cut_plane(&l)));
    Ok((cad_lines_from_doc(&doc).0, cut))
}

/// Reads the grids from a DWG / DXF: the lines of the grid layer (guessed by name, or `layer`) and the label at
/// the end of each line (the text / attribute in the nearest bubble). Segments with the same label are joined.
pub fn grids_from_cad(path: &str, layer: Option<&str>) -> Result<CadGrids, String> {
    let doc = open_cad_document(path)?;
    grids_from_doc(&doc, layer)
}

pub fn grids_from_doc(doc: &acadrust::CadDocument, layer: Option<&str>) -> Result<CadGrids, String> {
    use acadrust::EntityType as E;
    use glam::DVec2;
    let v2 = |p: &acadrust::types::Vector3| DVec2::new(p.x, p.y);
    // a TEXT that is aligned (not left / baseline) is placed by its alignment point: the centre of the label
    let text_pos = |t: &acadrust::entities::Text| {
        let aligned = !matches!(t.horizontal_alignment, acadrust::entities::TextHorizontalAlignment::Left) || !matches!(t.vertical_alignment, acadrust::entities::TextVerticalAlignment::Baseline);
        match (aligned, t.alignment_point) {
            (true, Some(p)) => v2(&p),
            _ => v2(&t.insertion_point),
        }
    };
    // lines (LINE, LWPOLYLINE with 2 vertices) on the layer; labels: TEXT / MTEXT / ATTRIB and TEXT from blocks (bubbles)
    let mut segs: Vec<(String, DVec2, DVec2)> = Vec::new();
    let mut tags: Vec<(String, DVec2)> = Vec::new();
    let mut circles: Vec<f64> = Vec::new();
    for e in doc.model_space_entities() {
        let lay = e.common().layer.clone();
        match e {
            E::Line(l) => segs.push((lay, v2(&l.start), v2(&l.end))),
            E::LwPolyline(p) if p.vertices.len() == 2 => {
                let (a, b) = (&p.vertices[0].location, &p.vertices[1].location);
                segs.push((lay, DVec2::new(a.x, a.y), DVec2::new(b.x, b.y)));
            }
            E::Text(t) => {
                let s = t.value.trim();
                if !s.is_empty() {
                    tags.push((s.to_string(), text_pos(t)));
                }
            }
            E::MText(t) => {
                let s = crate::cad2d::clean_mtext(&t.value).replace('\n', " ").trim().to_string();
                if !s.is_empty() {
                    tags.push((s, v2(&t.insertion_point)));
                }
            }
            E::Circle(c) => circles.push(c.radius),
            E::Insert(ins) => {
                // the attributes of the bubble (ATTRIB)
                for a in &ins.attributes {
                    let s = a.value.trim();
                    if !s.is_empty() {
                        let aligned = a.horizontal_alignment != Default::default() || a.vertical_alignment != Default::default();
                        tags.push((s.to_string(), if aligned { v2(&a.alignment_point) } else { v2(&a.insertion_point) }));
                    }
                }
                // the texts and circles drawn inside the block
                let base = doc.block_records.get(&ins.block_name).and_then(|br| match doc.get_entity(br.block_entity_handle) {
                    Some(E::Block(b)) => Some(v2(&b.base_point)),
                    _ => None,
                });
                let Some(base) = base else { continue };
                let ip = v2(&ins.insert_point);
                let (sx, sy) = (ins.x_scale(), ins.y_scale());
                let (s, c) = ins.rotation.sin_cos();
                let xf = |p: DVec2| {
                    let q = DVec2::new((p.x - base.x) * sx, (p.y - base.y) * sy);
                    DVec2::new(ip.x + q.x * c - q.y * s, ip.y + q.x * s + q.y * c)
                };
                for b in doc.entities_in_block(&ins.block_name) {
                    match b {
                        E::Text(t) => {
                            let s = t.value.trim();
                            if !s.is_empty() {
                                tags.push((s.to_string(), xf(text_pos(t))));
                            }
                        }
                        E::Circle(ci) => circles.push(ci.radius * sx.abs()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    // the layers with lines; those with grid names first
    let mut count: HashMap<String, usize> = HashMap::new();
    for s in &segs {
        *count.entry(s.0.clone()).or_default() += 1;
    }
    let looks = |l: &str| {
        let u = l.to_uppercase();
        ["GRID", "AXE", "AXA", "AXIS", "AXES", "-AX", "AX_", "RASTER"].iter().any(|k| u.contains(k)) || u == "AX"
    };
    let mut layers: Vec<(String, usize)> = count.into_iter().collect();
    layers.sort_by(|a, b| looks(&b.0).cmp(&looks(&a.0)).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0)));
    let chosen = match layer {
        Some(l) => l.to_string(),
        // no layer with grid names: the list of layers, so the user can pick one
        None => match layers.iter().find(|(l, _)| looks(l)) {
            Some((l, _)) => l.clone(),
            None => return Ok(CadGrids { grids: Vec::new(), layer: String::new(), layers, scale: 1.0 }),
        },
    };
    // unknown units: architectural drawings are usually in mm
    let scale = cad_scale(doc.header.insertion_units, segs.iter().map(|s| (s.2 - s.1).length()).fold(0.0, f64::max));
    let gsegs: Vec<(glam::DVec2, glam::DVec2)> = segs.iter().filter(|s| s.0 == chosen).map(|s| (s.1, s.2)).filter(|(a, b)| (*b - *a).length() > 1e-6).collect();
    if gsegs.is_empty() {
        return Err(format!("No lines on the layer {chosen}."));
    }
    // search distance of the label from the end: ~2 x the bubble radius, or 3% of the longest grid line
    let mut rs: Vec<f64> = circles.iter().copied().filter(|r| *r > 0.0).collect();
    rs.sort_by(|a, b| a.total_cmp(b));
    let longest = gsegs.iter().map(|(a, b)| (*b - *a).length()).fold(0.0, f64::max);
    let reach = rs.get(rs.len() / 2).map(|r| r * 2.2).unwrap_or(0.0).max(longest * 0.03);
    let mut by_tag: Vec<(String, glam::DVec2, glam::DVec2)> = Vec::new();
    let mut untagged = 0;
    for (a, b) in gsegs {
        let near = |p: glam::DVec2| tags.iter().map(|(t, q)| (t, (*q - p).length())).filter(|x| x.1 <= reach).min_by(|x, y| x.1.total_cmp(&y.1));
        let tag = match (near(a), near(b)) {
            (Some(x), Some(y)) => Some(if x.1 <= y.1 { x.0.clone() } else { y.0.clone() }),
            (Some(x), None) | (None, Some(x)) => Some(x.0.clone()),
            _ => None,
        };
        let tag = tag.unwrap_or_else(|| {
            untagged += 1;
            format!("G{untagged}")
        });
        // same label and same direction: the segments are joined (the farthest ends)
        let d = (b - a).normalize();
        if let Some(g) = by_tag.iter_mut().find(|g| g.0 == tag && ((g.2 - g.1).normalize().perp_dot(d)).abs() < 0.02) {
            let pts = [g.1, g.2, a, b];
            let mut best = (g.1, g.2, (g.2 - g.1).length());
            for i in 0..4 {
                for j in i + 1..4 {
                    let l = (pts[j] - pts[i]).length();
                    if l > best.2 {
                        best = (pts[i], pts[j], l);
                    }
                }
            }
            g.1 = best.0;
            g.2 = best.1;
        } else {
            by_tag.push((tag, a, b));
        }
    }
    let grids = by_tag.into_iter().map(|(t, a, b)| (t, (a * scale).to_array(), (b * scale).to_array())).collect();
    Ok(CadGrids { grids, layer: chosen, layers, scale })
}

// ====================================================================== portability (Windows / Linux / FreeBSD)

/// Native file dialogs: always on Windows; on Linux / FreeBSD through xdg-desktop-portal (D-Bus).
pub fn native_dialogs() -> bool {
    if cfg!(windows) {
        return true;
    }
    std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
}

/// The empty file dialog that belongs to the main window; set once, when the window is created.
#[cfg(any(windows, unix))]
pub static WINDOW_DIALOG: std::sync::OnceLock<rfd::FileDialog> = std::sync::OnceLock::new();

/// A new file dialog, owned by the main window: without an owner Windows may leave it behind the other windows.
#[cfg(any(windows, unix))]
pub fn file_dialog() -> rfd::FileDialog {
    WINDOW_DIALOG.get().cloned().unwrap_or_default()
}

/// Opens a file / folder with the default program (Explorer, xdg-open).
pub fn open_with_system(path: &std::path::Path) {
    // tests export files without opening a browser or a viewer for each one
    if std::env::var_os("MANAGEBIM_NO_OPEN").is_some() {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

/// The settings folder: %APPDATA% (Windows) or $XDG_CONFIG_HOME / ~/.config (Linux, FreeBSD).
pub fn config_root() -> Option<std::path::PathBuf> {
    if let Some(a) = std::env::var_os("APPDATA") {
        return Some(std::path::PathBuf::from(a));
    }
    std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
}

/// The local data folder: %LOCALAPPDATA% (Windows) or $XDG_DATA_HOME / ~/.local/share (Linux, FreeBSD).
pub fn data_root() -> Option<std::path::PathBuf> {
    if let Some(a) = std::env::var_os("LOCALAPPDATA") {
        return Some(std::path::PathBuf::from(a));
    }
    std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local").join("share")))
}

/// Safe write: the content goes to a temporary file (synced to disk), the old version becomes
/// `<file>.bak`, then the temporary file takes the place of the file. A crash / power cut during saving leaves
/// either the old file or the new one intact - never a half-written one.
pub fn write_atomic(path: &Path, data: &[u8], backup: bool) -> std::io::Result<()> {
    use std::io::Write;
    // the process id: two windows may save the same file (the settings) at the same time
    let tmp = path.with_extension(format!("{}.{}.tmp", path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default(), std::process::id()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    // the backup is a copy: the file stays in its place until the new one replaces it (a failed save leaves it as it was)
    if backup && path.is_file() {
        let _ = std::fs::copy(path, backup_path(path));
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// `proiect.bimr` -> `proiect.bimr.bak`
pub fn backup_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}


#[cfg(test)]
mod cut_plane_meta_tests {
    #[test]
    fn meta_is_read_from_the_hidden_text_inside_the_drawing() {
        // without the .mbplane sidecar file and without the comment in the HEADER: only the text on layer MB_CUT_PLANE
        let dir = std::env::temp_dir().join(format!("mb_meta_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("cut.dxf");
        let dxf = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n30\n0.0\n11\n1.0\n21\n0.0\n31\n0.0\n0\nTEXT\n8\nMB_CUT_PLANE\n10\n0.0\n20\n0.0\n30\n0.0\n40\n0.002\n1\nMB_CUT_PLANE axis=1 value=12.5000 mirror=1 origin=100.0000,200.0000,0.0000\n0\nENDSEC\n0\nEOF\n";
        std::fs::write(&p, dxf).unwrap();
        let (ax, v, mir, o) = super::read_cut_plane_meta(&p.to_string_lossy()).expect("meta");
        assert_eq!(ax, 1);
        assert!((v - 12.5).abs() < 1e-4);
        assert!(mir);
        assert_eq!(o, glam::DVec3::new(100.0, 200.0, 0.0));
        // the same marker, found in the document the reader already opened (no second reading of the file)
        let doc = acadrust::DxfReader::from_file(&p).unwrap().read().unwrap();
        let line = super::cut_plane_line_in_doc(&doc).expect("marker in the document");
        assert_eq!(super::parse_cut_plane(&line), Some((1, 12.5, true, glam::DVec3::new(100.0, 200.0, 0.0))));
        // and opening the drawing puts it back on its plane, from that marker
        let m = crate::load_any(&p.to_string_lossy(), &|_, _| {}, None).expect("load");
        assert!(m.info.iter().any(|(k, _)| k == "~cut_plane"), "the reader keeps the marker");
        assert!(m.info.iter().any(|(k, v)| k == "Cut plane" && v.contains("axis 1")), "placed on its plane: {:?}", m.info);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// the same marker inside a DWG (not DXF): read from the open document, not from DXF text
    #[test]
    fn meta_is_read_from_a_dwg_through_the_document() {
        let dir = std::env::temp_dir().join(format!("mb_meta_dwg_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dxf = dir.join("cut.dxf");
        std::fs::write(&dxf, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n30\n0.0\n11\n1.0\n21\n0.0\n31\n0.0\n0\nTEXT\n8\nMB_CUT_PLANE\n10\n0.0\n20\n0.0\n30\n0.0\n40\n0.002\n1\nMB_CUT_PLANE axis=0 value=3.5 mirror=0 origin=10.0000,20.0000,0.0000\n0\nENDSEC\n0\nEOF\n").unwrap();
        let dwg = super::dxf_to_dwg_native(&dxf.to_string_lossy()).expect("write dwg");
        assert_eq!(super::read_cut_plane_meta(&dwg), Some((0, 3.5, false, glam::DVec3::new(10.0, 20.0, 0.0))), "overlay reads the DWG marker");
        let m = crate::load_any(&dwg, &|_, _| {}, None).expect("load");
        assert!(m.info.iter().any(|(k, v)| k == "Cut plane" && v.contains("axis 0")), "placed on its plane: {:?}", m.info);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_texts_are_not_a_cut_plane() {
        assert_eq!(super::parse_cut_plane("MB_CUT_PLANE value=2"), None, "no axis");
        assert_eq!(super::parse_cut_plane("Level 1"), None);
        assert_eq!(super::parse_cut_plane("  MB_CUT_PLANE axis=2 value=3.0 mirror=0  ").map(|c| c.0), Some(2));
    }
}

#[cfg(all(test, windows))]
mod nwd2bimc_tests {
    use super::*;

    #[test]
    fn cancelling_a_conversion_ends_the_converter() {
        let dir = std::env::temp_dir().join(format!("mb_fake_navis_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join("finished.txt");
        let _ = std::fs::remove_file(&marker);
        // a stand-in for nwd2bimc.exe: reports progress, "works" for 3 s, then leaves a trace
        let fake = dir.join("fake.cmd");
        std::fs::write(&fake, format!("@echo off\r\necho PROGRESS 0.5\tworking\r\nping -n 4 127.0.0.1 >nul\r\necho done > \"{}\"\r\n", marker.display())).unwrap();
        let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // the application cancels by unwinding from the progress callback
            let _ = run_nwd2bimc(&fake.to_string_lossy(), "model.nwd", None, &|f, _| {
                if f > 0.1 {
                    std::panic::resume_unwind(Box::new("CANCELLED"));
                }
            });
        }));
        assert!(cancelled.is_err(), "the progress line never arrived");
        std::thread::sleep(std::time::Duration::from_secs(5));
        assert!(!marker.exists(), "the converter ran on after Cancel");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
