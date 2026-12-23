//! "Web viewer" export: a single .html file containing the geometry, colours and properties
//! of the model and its own WebGL 2 viewer (orbit / pan / zoom, selection, properties, tree, search,
//! hide / isolate, X-ray). It opens in any modern browser, with no internet and no installation.

use crate::model::{Element, Model};
use base64::Engine;

const TEMPLATE: &str = include_str!("web_viewer.html");

pub struct WebStats {
    pub elements: usize,
    pub triangles: usize,
    pub bytes: usize,
    /// the triangles before the simplification for phones (0 = not simplified)
    pub simplified_from: usize,
}

/// The light version for phones: at most this many triangles (a mid-range phone turns it smoothly).
pub const PHONE_TRIANGLES: usize = 1_500_000;

/// A viewpoint / issue in the web viewer: the camera as an eye and a target (local coordinates, metres), the
/// elements as indexes into `items`, and the data of the issue.
#[derive(Clone, Debug, Default)]
pub struct WebView {
    pub guid: String,
    pub name: String,
    pub status: String,
    pub priority: String,
    pub assigned: String,
    pub author: String,
    pub created: String,
    pub comment: String,
    pub comments: Vec<(String, String, String)>,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub selected: Vec<usize>,
    pub hidden: Vec<usize>,
    /// the vertical field of view of the viewpoint (degrees): the markups line up with the model only with it
    pub fov: f32,
    /// the markups drawn on the viewpoint (the Review tools): kind, points in viewport units, colour, width, text
    pub reds: Vec<crate::markup::Redline>,
}

/// A clash in the web viewer: the test, the result, the status, the depth, the point and the two elements (indexes
/// into the exported items; None when the element is not exported).
#[derive(Clone, Debug, Default)]
pub struct WebClash {
    pub test: String,
    pub name: String,
    pub status: String,
    pub severity: String,
    /// penetration (mm, hard clashes) or the clearance distance
    pub depth_mm: f32,
    pub point: [f32; 3],
    pub a: Option<usize>,
    pub b: Option<usize>,
    pub a_name: String,
    pub b_name: String,
    pub assigned: String,
    pub comment: String,
    pub group: String,
    /// the headroom / egress zone of the result
    pub zone: Option<usize>,
}

/// `items`: the elements to export (model, element); `origin` is not needed - the positions are already local.
pub fn html(items: &[(&Model, &Element)], title: &str, date: &str) -> (String, WebStats) {
    html_with_views(items, title, date, &[])
}

/// Like `html`, with the issues and viewpoints of the project (the "Issues" tab of the viewer, with field notes).
pub fn html_with_views(items: &[(&Model, &Element)], title: &str, date: &str, views: &[WebView]) -> (String, WebStats) {
    html_full(items, title, date, views, &[], None)
}

/// The triangles (local positions) and their colours of an element; with a cap, simplified to at most that many.
fn element_tris(m: &Model, e: &Element, cap: Option<usize>) -> (Vec<[glam::Vec3; 3]>, Vec<[u8; 4]>) {
    let range = e.tri_start as usize..(e.tri_start + e.tri_count) as usize;
    let tri = |t: usize| [0, 1, 2].map(|v| m.pos.get(t * 3 + v).copied().unwrap_or_default());
    let col = |t: usize| m.tri_color.get(t).copied().unwrap_or([200, 200, 200, 255]);
    match cap {
        Some(cap) if cap < e.tri_count as usize => {
            let mut raw = crate::model::RawElement {
                name: String::new(),
                ifc_type: String::new(),
                guid: String::new(),
                storey: String::new(),
                props: Vec::new(),
                tris: range.clone().map(|t| tri(t).map(|p| p.as_dvec3())).collect(),
                colors: range.map(col).collect(),
                default_hidden: false,
            };
            crate::bimc::simplify_element(&mut raw, cap);
            (raw.tris.iter().map(|t| t.map(|p| p.as_vec3())).collect(), raw.colors)
        }
        _ => (range.clone().map(tri).collect(), range.map(col).collect()),
    }
}

/// Like `html_with_views`, with the clashes too (the "Clashes" tab). `max_tris`: the light version for phones -
/// over that many triangles every element is simplified (the same shapes, fewer triangles).
pub fn html_full(items: &[(&Model, &Element)], title: &str, date: &str, views: &[WebView], clashes: &[WebClash], max_tris: Option<usize>) -> (String, WebStats) {
    // the models, in order of appearance
    let mut models: Vec<*const Model> = Vec::new();
    let mut model_names: Vec<String> = Vec::new();
    let mut tris = 0usize;
    for (m, e) in items {
        if !models.contains(&(*m as *const Model)) {
            models.push(*m as *const Model);
            model_names.push(crate::app::model_label(&m.name));
        }
        tris += e.tri_count as usize;
    }
    // the light version: how many triangles each element may keep (by its size), as for very large models
    let caps: Option<Vec<usize>> = max_tris.filter(|&b| tris > b).map(|budget| {
        let els: Vec<(usize, f64)> = items
            .iter()
            .map(|(m, e)| {
                let (t, _) = element_tris(m, e, None);
                let area: f32 = t.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5).sum();
                (e.tri_count as usize, (area as f64).sqrt())
            })
            .collect();
        crate::bimc::element_caps(&els, budget)
    });
    let simplified_from = if caps.is_some() { tris } else { 0 };
    let geo: Vec<_> = items.iter().enumerate().map(|(k, (m, e))| element_tris(m, e, caps.as_ref().map(|c| c[k]))).collect();
    let tris: usize = geo.iter().map(|g| g.0.len()).sum();
    let vc = tris * 3;
    let mut pos: Vec<u8> = Vec::with_capacity(vc * 12);
    let mut col: Vec<u8> = Vec::with_capacity(vc * 4);
    let mut ids: Vec<u8> = Vec::with_capacity(vc * 4);
    let mut elems: Vec<serde_json::Value> = Vec::with_capacity(items.len());
    for (k, (m, e)) in items.iter().enumerate() {
        let mi = models.iter().position(|p| std::ptr::eq(*p, *m)).unwrap_or(0);
        let (ts, cs) = &geo[k];
        for (t, c) in ts.iter().zip(cs) {
            for p in t {
                for x in [p.x, p.y, p.z] {
                    pos.extend_from_slice(&x.to_le_bytes());
                }
                col.extend_from_slice(c);
                ids.extend_from_slice(&(k as u32).to_le_bytes());
            }
        }
        let props: Vec<[&str; 3]> = e.props.iter().map(|p| [&*p.group, &*p.name, &*p.value]).collect();
        // 1 = a zone (coordination object, headroom, egress): it stays transparent, also when X-ray fades the rest
        let zone = (m.path == crate::coord_objects::COORD_PATH || m.path == crate::app::ZONE_PATH) as u8;
        elems.push(serde_json::json!([e.name, e.ifc_type, e.guid, e.storey, mi, props, zone]));
    }
    let vjson: Vec<serde_json::Value> = views
        .iter()
        .map(|v| {
            serde_json::json!({
                "guid": v.guid, "name": v.name, "status": v.status, "priority": v.priority, "assigned": v.assigned,
                "author": v.author, "created": v.created, "comment": v.comment,
                "comments": v.comments.iter().map(|c| serde_json::json!([c.0, c.1, c.2])).collect::<Vec<_>>(),
                "eye": v.eye, "target": v.target, "selected": v.selected, "hidden": v.hidden, "fov": v.fov,
                "reds": v.reds.iter().map(|r| serde_json::json!({
                    "k": r.kind.label(), "p": r.pts, "c": r.color, "w": r.width, "t": r.text
                })).collect::<Vec<_>>()
            })
        })
        .collect();
    let cjson: Vec<serde_json::Value> = clashes
        .iter()
        .map(|c| {
            serde_json::json!({
                "test": c.test, "name": c.name, "status": c.status, "severity": c.severity, "depth": c.depth_mm,
                "p": c.point, "a": c.a, "b": c.b, "an": c.a_name, "bn": c.b_name, "assigned": c.assigned,
                "comment": c.comment, "group": c.group, "z": c.zone
            })
        })
        .collect();
    let meta = serde_json::json!({ "title": title, "date": date, "models": model_names, "elems": elems, "views": vjson, "clashes": cjson }).to_string();
    let mut blob: Vec<u8> = Vec::with_capacity(12 + vc * 20 + meta.len());
    blob.extend_from_slice(&(vc as u32).to_le_bytes());
    blob.extend_from_slice(&(items.len() as u32).to_le_bytes());
    blob.extend_from_slice(&pos);
    blob.extend_from_slice(&col);
    blob.extend_from_slice(&ids);
    blob.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    blob.extend_from_slice(meta.as_bytes());
    drop((pos, col, ids));
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&blob, 6);
    let b64 = base64::engine::general_purpose::STANDARD.encode(&z);
    let t = esc(title);
    let out = TEMPLATE.replace("__TITLE__", &t).replacen("__DATA__", &b64, 1);
    let bytes = out.len();
    (out, WebStats { elements: items.len(), triangles: tris, bytes, simplified_from })
}

/// the compressed data from the exported file (for tests): (number of vertices, number of elements, JSON metadata)
pub fn read_back(html: &str) -> Option<(u32, u32, serde_json::Value)> {
    let start = html.find("const DATA=\"")? + 12;
    let end = start + html[start..].find('"')?;
    let z = base64::engine::general_purpose::STANDARD.decode(&html[start..end]).ok()?;
    let b = miniz_oxide::inflate::decompress_to_vec_zlib(&z).ok()?;
    let u = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let vc = u(0);
    let ec = u(4);
    let off = 8 + vc as usize * 20;
    let jl = u(off) as usize;
    let meta = serde_json::from_slice(&b[off + 4..off + 4 + jl]).ok()?;
    Some((vc, ec, meta))
}

/// A note written on a clash in the web viewer: the test and the result by name, a status and / or a text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClashNote {
    pub test: String,
    pub result: String,
    pub status: String,
    pub author: String,
    pub date: String,
    pub text: String,
    /// a photo: JPEG, base64 (empty = none)
    pub photo: String,
    /// the id of the note in the web viewer ("" = a file from an older viewer) and whether it was deleted there
    pub id: String,
    pub deleted: bool,
}

/// The photo of a note: the JPEG of a `data:image/jpeg;base64,` address, checked (anything else is dropped).
fn note_photo(n: &serde_json::Value) -> String {
    let s = n.get("photo").and_then(|t| t.as_str()).unwrap_or("");
    let Some(b64) = s.strip_prefix("data:image/jpeg;base64,") else { return String::new() };
    match base64::engine::general_purpose::STANDARD.decode(b64) {
        // a JPEG starts with FF D8; at most 8 MB, a photo made smaller by the viewer is a few hundred KB
        Ok(b) if b.starts_with(&[0xFF, 0xD8]) && b.len() < 8 << 20 => b64.to_string(),
        _ => String::new(),
    }
}

/// Where the text of a note starts in a comment line written "author YYYY-MM-DD HH:MM: text" (None: no such head).
pub fn note_head(line: &str) -> Option<usize> {
    line.match_indices(": ").find_map(|(i, _)| {
        let head = &line.as_bytes()[..i];
        let dated = head.len() >= 16 && head[head.len() - 16..].iter().zip(b"0000-00-00 00:00").all(|(c, p)| if *p == b'0' { c.is_ascii_digit() } else { c == p });
        dated.then_some(i + 2)
    })
}

/// The last note of a clash comment (the notes from the site are added one under another, each with its head); a
/// comment written by hand, without such lines, is returned whole.
pub fn last_note(comment: &str) -> &str {
    let mut at = 0;
    let mut last = 0;
    for line in comment.split_inclusive('\n') {
        if note_head(line).is_some() {
            last = at;
        }
        at += line.len();
    }
    &comment[last..]
}

/// The notes of a page saved with "Save HTML" (they are inside it, as JSON); any other text is returned as it is.
fn notes_text(file: &str) -> &str {
    let mark = "<script type=\"application/json\" id=\"siteNotes\">";
    let Some(at) = file.find(mark) else { return file };
    let rest = &file[at + mark.len()..];
    rest.split("</script>").next().unwrap_or(rest)
}

/// When the page or notes file was written ("" = it does not say): the same name written again is a new file.
pub fn notes_exported(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(notes_text(text)).ok().and_then(|v| v.get("exported")?.as_str().map(str::to_string)).unwrap_or_default()
}

/// The clash notes of a notes file (the entries with "clash": {"test", "result"}).
pub fn parse_clash_notes(text: &str) -> Vec<ClashNote> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(notes_text(text)) else { return Vec::new() };
    if v.get("managebim_notes").and_then(|x| x.as_u64()) != Some(1) {
        return Vec::new();
    }
    let s = |x: &serde_json::Value, k: &str| x.get(k).and_then(|t| t.as_str()).unwrap_or("").to_string();
    let who = s(&v, "author");
    v.get("notes")
        .and_then(|n| n.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    let c = n.get("clash")?;
                    Some(ClashNote { test: s(c, "test"), result: s(c, "result"), status: s(n, "status"), author: if s(n, "author").is_empty() { who.clone() } else { s(n, "author") }, date: s(n, "date"), text: s(n, "text"), photo: note_photo(n), id: s(n, "id"), deleted: n.get("deleted").and_then(|d| d.as_bool()) == Some(true) })
                })
                .filter(|c| !c.test.is_empty() && !c.result.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The field notes written in the web viewer ("Download notes", a .json file, or the page itself after "Save HTML"): one update per note, to be applied to
/// the issues of the project (by the issue guid). Returns `None` when the text is not a notes file.
pub fn parse_notes(text: &str) -> Option<Vec<crate::app::IssueUpdate>> {
    let v: serde_json::Value = serde_json::from_str(notes_text(text)).ok()?;
    if v.get("managebim_notes")?.as_u64()? != 1 {
        return None;
    }
    let s = |x: &serde_json::Value, k: &str| x.get(k).and_then(|t| t.as_str()).unwrap_or("").to_string();
    let who = s(&v, "author");
    Some(
        v.get("notes")?
            .as_array()?
            .iter()
            .filter(|n| !s(n, "guid").is_empty())
            .map(|n| crate::app::IssueUpdate {
                guid: s(n, "guid"),
                status: s(n, "status"),
                author: if s(n, "author").is_empty() { who.clone() } else { s(n, "author") },
                date: s(n, "date"),
                source: "the web viewer".into(),
                text: s(n, "text"),
                photo: note_photo(n),
                id: s(n, "id"),
                deleted: n.get("deleted").and_then(|d| d.as_bool()) == Some(true),
            })
            .collect(),
    )
}

fn esc(s: &str) -> String {
    crate::xml::escape(s)
}
