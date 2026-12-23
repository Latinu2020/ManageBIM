//! DWG / DXF drawings to the 3D model straight from the `acadrust` document - no converter, no DXF text in between.
//! The rules are those of the DXF loader in `formats.rs` (which remains for DXF files acadrust cannot read):
//! 3D faces, solids / traces, meshes, polyface and polygon meshes, lines / polylines / circles with a thickness
//! (walls), ACIS solids (already triangulated by `crate::acis`), blocks (nested, in the OCS of their normal, with
//! arrays), Plant 3D objects; one element per block reference and per ACIS solid, the rest grouped by layer.
use crate::formats::{elem, finish, ocs_matrix, prop, unit_guess, valid, Tri};
use crate::model::{Prop, RawElement, RawLines, RawModel, RawText3};
use acadrust::types::Color;
use acadrust::xdata::XDataValue;
use acadrust::{CadDocument, EntityType};
use glam::{DMat4, DVec3};
use std::collections::HashMap;

/// adds one triangle (transformed and checked) to the list
type PushTri<'p> = dyn FnMut(DVec3, DVec3, DVec3, &mut Vec<Tri>) + 'p;

struct Ctx<'a> {
    doc: &'a CadDocument,
    layer_col: HashMap<String, [u8; 4]>,
    /// block name -> base point
    bases: HashMap<String, DVec3>,
    unsupported: HashMap<String, usize>,
    acis: crate::acis::AcisMeshes,
    /// only these layers (None = all)
    only: Option<&'a [String]>,
}

fn v3(v: &acadrust::types::Vector3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

/// The AutoCAD Color Index with the same table as the 2D window. Index 7 is the pen that is white on black and black
/// on white: here a light grey, which shows on every 3D background.
fn aci_rgba(i: u8) -> [u8; 4] {
    match Color::Index(i).rgb() {
        Some((r, g, b)) if i != 7 => [r, g, b, 255],
        _ => [215, 215, 215, 255],
    }
}

impl Ctx<'_> {
    fn color(
        &self,
        c: &Color,
        layer: &str,
        inherited: [u8; 4],
        on_layer0_in_block: bool,
    ) -> [u8; 4] {
        match c {
            Color::Rgb { r, g, b } => [*r, *g, *b, 255],
            Color::ByBlock => inherited,
            // layer "0" inside a block takes the properties of the insert (AutoCAD rule)
            Color::ByLayer | Color::None if on_layer0_in_block => inherited,
            Color::ByLayer | Color::None => self.layer_col.get(layer).copied().unwrap_or(inherited),
            Color::Index(i) => aci_rgba(*i),
        }
    }

    fn base(&mut self, name: &str) -> DVec3 {
        if let Some(b) = self.bases.get(name) {
            return *b;
        }
        let b = self
            .doc
            .block_records
            .get(name)
            .and_then(|br| match self.doc.get_entity(br.block_entity_handle) {
                Some(EntityType::Block(b)) => Some(v3(&b.base_point)),
                _ => None,
            })
            .unwrap_or(DVec3::ZERO);
        self.bases.insert(name.to_string(), b);
        b
    }

    fn tris(
        &mut self,
        e: &EntityType,
        xf: &DMat4,
        inh_col: [u8; 4],
        inh_layer: &str,
        depth: u32,
        out: &mut Vec<Tri>,
    ) {
        let common = e.common();
        if common.invisible {
            return;
        }
        let mut layer = if common.layer.is_empty() {
            "0".to_string()
        } else {
            common.layer.clone()
        };
        let l0 = layer == "0" && depth > 0;
        if l0 {
            layer = inh_layer.to_string();
        }
        // a layer that was not chosen; a block goes on: its parts have layers of their own
        if !matches!(e, EntityType::Insert(_)) && self.only.is_some_and(|f| !f.contains(&layer)) {
            return;
        }
        let col = self.color(&common.color, &layer, inh_col, l0);
        let mut push = |a: DVec3, b: DVec3, c: DVec3, out: &mut Vec<Tri>| {
            let t = [
                xf.transform_point3(a),
                xf.transform_point3(b),
                xf.transform_point3(c),
            ];
            if valid(&t) {
                out.push((t, col));
            }
        };
        // a wall: the segment a-b raised by the thickness along the extrusion direction
        let wall = |a: DVec3, b: DVec3, up: DVec3, out: &mut Vec<Tri>, push: &mut PushTri| {
            push(a, b, b + up, out);
            push(a, b + up, a + up, out);
        };
        let ext = |n: &acadrust::types::Vector3| v3(n).normalize_or(DVec3::Z);
        match e {
            EntityType::Face3D(f) => {
                let (a, b, c, d) = (
                    v3(&f.first_corner),
                    v3(&f.second_corner),
                    v3(&f.third_corner),
                    v3(&f.fourth_corner),
                );
                push(a, b, c, out);
                if (d - c).length_squared() > 1e-12 {
                    push(a, c, d, out);
                }
            }
            EntityType::Solid(s) => {
                // the corners are in the OCS, at the elevation of the first one
                let z = s.first_corner.z;
                let q = |p: &acadrust::types::Vector3| DVec3::new(p.x, p.y, z);
                let (a, b, c, d) = (
                    q(&s.first_corner),
                    q(&s.second_corner),
                    q(&s.third_corner),
                    q(&s.fourth_corner),
                );
                push(a, b, c, out);
                push(b, d, c, out);
            }
            EntityType::Line(l) if l.thickness.abs() > 1e-9 => wall(
                v3(&l.start),
                v3(&l.end),
                ext(&l.normal) * l.thickness,
                out,
                &mut push,
            ),
            EntityType::LwPolyline(p) if p.thickness.abs() > 1e-9 => {
                let pts: Vec<DVec3> = p
                    .vertices
                    .iter()
                    .map(|v| DVec3::new(v.location.x, v.location.y, p.elevation))
                    .collect();
                let n = pts.len();
                let up = ext(&p.normal) * p.thickness;
                for i in 0..n.saturating_sub(if p.is_closed { 0 } else { 1 }) {
                    wall(pts[i], pts[(i + 1) % n], up, out, &mut push);
                }
            }
            EntityType::Circle(c) if c.thickness.abs() > 1e-9 => {
                let (o, r) = (v3(&c.center), c.radius);
                let up = ext(&c.normal) * c.thickness;
                let n = 24;
                for i in 0..n {
                    let a0 = std::f64::consts::TAU * i as f64 / n as f64;
                    let a1 = std::f64::consts::TAU * (i + 1) as f64 / n as f64;
                    wall(
                        o + DVec3::new(r * a0.cos(), r * a0.sin(), 0.0),
                        o + DVec3::new(r * a1.cos(), r * a1.sin(), 0.0),
                        up,
                        out,
                        &mut push,
                    );
                }
            }
            EntityType::Polyline2D(p) if p.thickness.abs() > 1e-9 => {
                let vs: Vec<DVec3> = p.vertices.iter().map(|v| v3(&v.location)).collect();
                let n = vs.len();
                let up = ext(&p.normal) * p.thickness;
                for i in 0..n.saturating_sub(if p.is_closed() { 0 } else { 1 }) {
                    wall(vs[i], vs[(i + 1) % n], up, out, &mut push);
                }
            }
            EntityType::PolyfaceMesh(m) => {
                let vs: Vec<DVec3> = m.vertices.iter().map(|v| v3(&v.location)).collect();
                for f in &m.faces {
                    let idx: Vec<usize> = [f.index1, f.index2, f.index3, f.index4]
                        .iter()
                        .filter(|i| **i != 0)
                        .map(|i| i.unsigned_abs() as usize - 1)
                        .filter(|i| *i < vs.len())
                        .collect();
                    for k in 1..idx.len().saturating_sub(1) {
                        push(vs[idx[0]], vs[idx[k]], vs[idx[k + 1]], out);
                    }
                }
            }
            EntityType::PolygonMesh(m) => {
                let (mm, nn) = (
                    m.m_vertex_count.max(0) as usize,
                    m.n_vertex_count.max(0) as usize,
                );
                let vs: Vec<DVec3> = m.vertices.iter().map(|v| v3(&v.location)).collect();
                if mm * nn <= vs.len() {
                    for i in 0..mm.saturating_sub(1) {
                        for j in 0..nn.saturating_sub(1) {
                            let (a, b, c, d) = (
                                vs[i * nn + j],
                                vs[i * nn + j + 1],
                                vs[(i + 1) * nn + j + 1],
                                vs[(i + 1) * nn + j],
                            );
                            push(a, b, c, out);
                            push(a, c, d, out);
                        }
                    }
                }
            }
            EntityType::Mesh(m) => {
                let vs: Vec<DVec3> = m.vertices.iter().map(v3).collect();
                for f in &m.faces {
                    let idx: Vec<usize> = f
                        .vertices
                        .iter()
                        .copied()
                        .filter(|i| *i < vs.len())
                        .collect();
                    for k in 1..idx.len().saturating_sub(1) {
                        push(vs[idx[0]], vs[idx[k]], vs[idx[k + 1]], out);
                    }
                }
            }
            EntityType::Insert(ins) => {
                if depth > 16 {
                    return;
                }
                let doc = self.doc;
                if doc.block_records.get(&ins.block_name).is_none() {
                    return;
                }
                let base = self.base(&ins.block_name);
                let s = DVec3::new(ins.x_scale(), ins.y_scale(), ins.z_scale());
                let (cols, rows) = (
                    ins.column_count.max(1) as usize,
                    ins.row_count.max(1) as usize,
                );
                for r in 0..rows {
                    for c in 0..cols {
                        // the insertion point is in the OCS of the normal (lying Plant 3D nozzles); arrays (MINSERT)
                        // step along the rotated axes
                        let step = DVec3::new(
                            c as f64 * ins.column_spacing,
                            r as f64 * ins.row_spacing,
                            0.0,
                        );
                        let m = *xf
                            * ocs_matrix(ext(&ins.normal))
                            * DMat4::from_translation(v3(&ins.insert_point))
                            * DMat4::from_rotation_z(ins.rotation)
                            * DMat4::from_translation(step)
                            * DMat4::from_scale(s)
                            * DMat4::from_translation(-base);
                        let ents: Vec<&EntityType> =
                            doc.entities_in_block(&ins.block_name).collect();
                        for sub in ents {
                            self.tris(sub, &m, col, &layer, depth + 1, out);
                        }
                    }
                }
            }
            EntityType::Solid3D(_)
            | EntityType::Region(_)
            | EntityType::Body(_)
            | EntityType::Surface(_) => {
                let h = crate::acis::handle_key(e);
                match self.acis.meshes.get(&h) {
                    Some(m) => {
                        // mirrored insert: we keep the normals pointing outwards
                        let flip = xf.determinant() < 0.0;
                        for t in &m.tris {
                            if flip {
                                push(t[0], t[2], t[1], out);
                            } else {
                                push(t[0], t[1], t[2], out);
                            }
                        }
                    }
                    None => {
                        *self
                            .unsupported
                            .entry(acis_name(e).to_string())
                            .or_default() += 1
                    }
                }
            }
            _ => {}
        }
    }
}

fn acis_name(e: &EntityType) -> &'static str {
    match e {
        EntityType::Solid3D(_) => "3DSOLID",
        EntityType::Region(_) => "REGION",
        EntityType::Body(_) => "BODY",
        _ => "SURFACE",
    }
}

/// XDATA as properties: group "XData <application>", values in order; "Name=Value" / "Name: Value" strings
/// become named properties (the same as the DXF loader)
fn xdata_props(xd: &acadrust::xdata::ExtendedData) -> Vec<Prop> {
    let mut out = Vec::new();
    for r in xd.records() {
        let g = format!("XData {}", r.application_name);
        let mut k = 0;
        for v in &r.values {
            if out.len() >= 200 {
                return out;
            }
            let text = match v {
                XDataValue::String(s) => {
                    let s = s.trim();
                    if let Some((n, val)) = s
                        .split_once('=')
                        .or_else(|| s.split_once(": "))
                        .filter(|(n, _)| !n.trim().is_empty() && n.len() <= 40)
                    {
                        out.push(prop(&g, n.trim(), val.trim().to_string()));
                        continue;
                    }
                    s.to_string()
                }
                XDataValue::LayerName(s) => s.clone(),
                XDataValue::Handle(h) => format!("{:X}", h.value()),
                XDataValue::Real(x) | XDataValue::Distance(x) | XDataValue::ScaleFactor(x) => {
                    x.to_string()
                }
                XDataValue::Integer16(i) => i.to_string(),
                XDataValue::Integer32(i) => i.to_string(),
                XDataValue::Point3D(p)
                | XDataValue::Position3D(p)
                | XDataValue::Displacement3D(p)
                | XDataValue::Direction3D(p) => {
                    k += 1;
                    out.push(prop(
                        &g,
                        &format!("Point {k}"),
                        format!("{}, {}, {}", p.x, p.y, p.z),
                    ));
                    continue;
                }
                XDataValue::ControlString(_) | XDataValue::BinaryData(_) => continue,
            };
            if text.is_empty() {
                continue;
            }
            k += 1;
            out.push(prop(&g, &format!("Value {k}"), text));
        }
    }
    out
}

/// More 2D entities than this are grouped by layer (one element per layer) instead of one element each
const MAX_2D_ELEMENTS: usize = 150_000;

/// The lines and texts of the drawing (from `crate::cad2d`), indexed by the model-space entity they come from
struct Lines2d {
    d: crate::cad2d::Drawing,
    /// (owner, segment index), sorted
    segs: Vec<(u32, u32)>,
    /// (owner, text index), sorted
    texts: Vec<(u32, u32)>,
    out: RawLines,
}

impl Lines2d {
    fn new(doc: &CadDocument, name: &str) -> Lines2d {
        let d = crate::cad2d::from_document_3d(doc, name);
        let mut segs: Vec<(u32, u32)> = d
            .owner
            .iter()
            .enumerate()
            .map(|(i, o)| (*o, i as u32))
            .collect();
        segs.sort_unstable();
        let mut texts: Vec<(u32, u32)> = d
            .texts
            .iter()
            .enumerate()
            .map(|(i, t)| (t.owner, i as u32))
            .collect();
        texts.sort_unstable();
        Lines2d {
            d,
            segs,
            texts,
            out: RawLines::default(),
        }
    }

    #[allow(dead_code)]
    fn new_with_filter(doc: &CadDocument, name: &str, layer_filter: Option<&[String]>) -> Lines2d {
        let d = crate::cad2d::from_document_3d_with_filter(doc, name, layer_filter);
        let mut segs: Vec<(u32, u32)> = d
            .owner
            .iter()
            .enumerate()
            .map(|(i, o)| (*o, i as u32))
            .collect();
        segs.sort_unstable();
        let mut texts: Vec<(u32, u32)> = d
            .texts
            .iter()
            .enumerate()
            .map(|(i, t)| (t.owner, i as u32))
            .collect();
        texts.sort_unstable();
        Lines2d {
            d,
            segs,
            texts,
            out: RawLines::default(),
        }
    }
    fn range(v: &[(u32, u32)], owner: u32) -> &[(u32, u32)] {
        let a = v.partition_point(|x| x.0 < owner);
        let b = v.partition_point(|x| x.0 <= owner);
        &v[a..b]
    }
    fn has(&self, owner: u32) -> bool {
        !Self::range(&self.segs, owner).is_empty() || !Self::range(&self.texts, owner).is_empty()
    }
    /// the lines and texts of `owner` go to element `elem`, on the plane Z = 0, in drawing units
    fn attach(&mut self, owner: u32, elem: usize) {
        let o = self.d.origin;
        let first = self.out.segs.len() as u32;
        for &(_, i) in Self::range(&self.segs, owner) {
            let sg = &self.d.segs[i as usize];
            let p = |q: [f32; 2]| DVec3::new(q[0] as f64 + o[0], q[1] as f64 + o[1], 0.0);
            self.out.segs.push([p(sg.a), p(sg.b)]);
            self.out.col.push([sg.rgb[0], sg.rgb[1], sg.rgb[2], 255]);
        }
        let n = self.out.segs.len() as u32 - first;
        if n > 0 {
            self.out.groups.push((elem as u32, first, n));
        }
        for &(_, i) in Self::range(&self.texts, owner) {
            let t = &self.d.texts[i as usize];
            self.out.texts.push(RawText3 {
                pos: DVec3::new(t.p[0] as f64 + o[0], t.p[1] as f64 + o[1], 0.0),
                height: t.height as f64,
                rot: t.rot as f64,
                text: t.text.clone(),
                elem: elem as u32,
                col: [t.rgb[0], t.rgb[1], t.rgb[2], 255],
            });
        }
    }
}

/// the DXF name of an entity (what Navisworks / AutoCAD call it)
fn kind_of(e: &EntityType) -> &'static str {
    match e {
        EntityType::Line(_) => "Line",
        EntityType::Arc(_) => "Arc",
        EntityType::Circle(_) => "Circle",
        EntityType::Ellipse(_) => "Ellipse",
        EntityType::LwPolyline(_)
        | EntityType::Polyline2D(_)
        | EntityType::Polyline3D(_)
        | EntityType::Polyline(_) => "Polyline",
        EntityType::Spline(_) => "Spline",
        EntityType::Text(_) => "Text",
        EntityType::MText(_) => "MText",
        EntityType::Hatch(_) => "Hatch",
        EntityType::Dimension(_) => "Dimension",
        EntityType::Insert(_) => "Block reference",
        EntityType::Leader(_) | EntityType::MultiLeader(_) => "Leader",
        EntityType::Unknown(_) | EntityType::Extended(_) => "Custom object",
        _ => "Entity",
    }
}

fn color_text(c: &Color) -> String {
    match c {
        Color::ByLayer => "ByLayer".into(),
        Color::ByBlock => "ByBlock".into(),
        Color::None => "None".into(),
        Color::Index(i) => format!("Index {i}"),
        Color::Rgb { r, g, b } => format!("RGB {r},{g},{b}"),
    }
}

/// the properties of a 2D entity (layer, type, handle, colour, linetype and what it is: length, radius, text...)
fn entity_props(e: &EntityType, layer: &str, handle: &str) -> Vec<Prop> {
    let c = e.common();
    let mut p = vec![
        prop("Element", "Name", kind_of(e).to_string()),
        prop("Element", "Layer", layer.to_string()),
        prop("Element", "Handle", handle.to_string()),
        prop("Element", "Entity", kind_of(e).to_string()),
        prop("Element", "Color", color_text(&c.color)),
    ];
    if !c.linetype.is_empty() {
        p.push(prop("Element", "Linetype", c.linetype.clone()));
    }
    let f = |v: f64| format!("{:.3}", v);
    match e {
        EntityType::Line(l) => p.push(prop(
            "Geometry",
            "Length",
            f((v3(&l.end) - v3(&l.start)).length()),
        )),
        EntityType::Circle(ci) => p.push(prop("Geometry", "Radius", f(ci.radius))),
        EntityType::Arc(a) => {
            p.push(prop("Geometry", "Radius", f(a.radius)));
            p.push(prop(
                "Geometry",
                "Angle",
                format!(
                    "{:.2}°",
                    (a.end_angle - a.start_angle)
                        .rem_euclid(std::f64::consts::TAU)
                        .to_degrees()
                ),
            ));
        }
        EntityType::LwPolyline(pl) => {
            p.push(prop("Geometry", "Vertices", pl.vertices.len().to_string()));
            p.push(prop(
                "Geometry",
                "Closed",
                if pl.is_closed { "Yes" } else { "No" }.to_string(),
            ));
        }
        EntityType::Text(t) => {
            p.push(prop("Text", "Value", t.value.clone()));
            p.push(prop("Text", "Height", f(t.height)));
        }
        EntityType::MText(t) => {
            p.push(prop("Text", "Value", crate::cad2d::clean_mtext(&t.value)));
            p.push(prop("Text", "Height", f(t.height)));
        }
        EntityType::Hatch(h) => p.push(prop("Hatch", "Pattern", h.pattern.name.clone())),
        _ => {}
    }
    p.extend(xdata_props(&c.extended_data));
    p
}

/// The 3D model of a drawing. `acis`: its ACIS solids, already triangulated; `plant`: its Plant 3D objects.
/// The 3D model of a drawing. `acis`: its ACIS solids, already triangulated; `plant`: its Plant 3D objects.
/// `layer_filter`: when set, only entities on the listed layers are included.
pub fn to_model(
    doc: &CadDocument,
    name: &str,
    progress: &dyn Fn(f32, &str),
    acis: crate::acis::AcisMeshes,
    plant: Vec<crate::plant3d::PlantObject>,
    layer_filter: Option<&[String]>,
) -> Result<RawModel, String> {
    progress(0.5, "Generating geometry");
    let mut ctx = Ctx {
        doc,
        layer_col: HashMap::new(),
        bases: HashMap::new(),
        unsupported: HashMap::new(),
        acis,
        only: layer_filter,
    };
    for l in doc.layers.iter() {
        let c = match &l.color {
            Color::Rgb { r, g, b } => [*r, *g, *b, 255],
            Color::Index(i) => aci_rgba(*i),
            _ => aci_rgba(7),
        };
        ctx.layer_col.insert(l.name.clone(), c);
    }
    let scale = crate::plant3d::unit_m(doc.header.insertion_units).unwrap_or(0.0);
    let entities: Vec<&EntityType> = doc.model_space_entities().collect();
    let n = entities.len().max(1);
    let mut layers: HashMap<String, Vec<Tri>> = HashMap::new();
    let mut elements: Vec<RawElement> = Vec::new();
    let xf = DMat4::IDENTITY;
    // the 2D content (lines, arcs, texts, hatches, dimensions...) on the plane Z = 0, as in Navisworks
    progress(0.45, "Reading the 2D content");
    let mut l2 = match layer_filter {
        Some(f) => Lines2d::new_with_filter(doc, name, Some(f)),
        None => Lines2d::new(doc, name),
    };
    let n2d = (0..entities.len() as u32).filter(|k| l2.has(*k)).count();
    let one_each = n2d <= MAX_2D_ELEMENTS;
    let mut by_layer_2d: std::collections::BTreeMap<String, Vec<u32>> = Default::default();
    for (k, e) in entities.iter().enumerate() {
        if k % 5000 == 0 {
            progress(0.5 + 0.45 * k as f32 / n as f32, "Generating geometry");
        }
        let c = e.common();
        let layer = if c.layer.is_empty() {
            "0".to_string()
        } else {
            c.layer.clone()
        };
        let mut out = Vec::new();
        ctx.tris(e, &xf, [215, 215, 215, 255], &layer, 0, &mut out);
        let has2d = l2.has(k as u32);
        if out.is_empty() && !has2d {
            continue;
        }
        let handle = format!("{:X}", c.handle.value());
        match e {
            EntityType::Insert(ins) => {
                let bn = ins.block_name.clone();
                let p = &ins.insert_point;
                let mut props = vec![
                    prop("Element", "Name", bn.clone()),
                    prop("Element", "Block", bn.clone()),
                    prop("Element", "Layer", layer.clone()),
                    prop("Element", "Handle", handle.clone()),
                    prop(
                        "Element",
                        "Insertion point",
                        format!("{:.3}, {:.3}, {:.3}", p.x, p.y, p.z),
                    ),
                    prop(
                        "Element",
                        "Rotation",
                        format!("{}°", ins.rotation.to_degrees()),
                    ),
                ];
                // block attributes: tag = value; a NAME / TAG / MARK... gives the element its name
                let mut title: Option<String> = None;
                for a in &ins.attributes {
                    let (tag, val) = (a.tag.trim(), a.value.trim());
                    if tag.is_empty() {
                        continue;
                    }
                    if title.is_none()
                        && !val.is_empty()
                        && ["NAME", "TAG", "NUME", "ID", "MARK", "NUMBER"]
                            .contains(&tag.to_ascii_uppercase().as_str())
                    {
                        title = Some(val.to_string());
                    }
                    props.push(prop("Attributes", tag, val.to_string()));
                }
                props.extend(xdata_props(&c.extended_data));
                let label = title
                    .map(|t| format!("{bn} {t}"))
                    .unwrap_or_else(|| bn.clone());
                let mut el = elem(label, "Block", &layer, props, out);
                el.guid = handle;
                elements.push(el);
                if has2d {
                    l2.attach(k as u32, elements.len() - 1);
                }
            }
            EntityType::Solid3D(_)
            | EntityType::Region(_)
            | EntityType::Body(_)
            | EntityType::Surface(_) => {
                let kind = match e {
                    EntityType::Solid3D(_) => "3D Solid",
                    EntityType::Region(_) => "Region",
                    EntityType::Body(_) => "Body",
                    _ => "Surface",
                };
                let name = format!("{kind} {handle}");
                let mut props = vec![
                    prop("Element", "Name", name.clone()),
                    prop("Element", "Layer", layer.clone()),
                    prop("Element", "Handle", handle.clone()),
                    prop("Element", "Entity", acis_name(e).to_string()),
                ];
                props.extend(xdata_props(&c.extended_data));
                if let Some(m) = ctx.acis.meshes.get(&handle) {
                    props.push(prop("ACIS", "Faces", m.faces.to_string()));
                    props.push(prop("ACIS", "Closed solids", m.solids.to_string()));
                    if m.faces_failed > 0 {
                        props.push(prop(
                            "ACIS",
                            "Faces not translated",
                            m.faces_failed.to_string(),
                        ));
                    }
                }
                let mut el = elem(name, kind, &layer, props, out);
                el.guid = handle;
                elements.push(el);
                if has2d {
                    l2.attach(k as u32, elements.len() - 1);
                }
            }
            // triangles (3D faces, walls): grouped by layer
            _ if !out.is_empty() => layers.entry(layer).or_default().extend(out),
            // a 2D entity: an element of its own, with its properties (or, in a huge drawing, one per layer)
            _ if one_each => {
                let mut el = elem(
                    kind_of(e).to_string(),
                    kind_of(e),
                    &layer,
                    entity_props(e, &layer, &handle),
                    Vec::new(),
                );
                el.guid = handle;
                elements.push(el);
                l2.attach(k as u32, elements.len() - 1);
            }
            _ => by_layer_2d.entry(layer).or_default().push(k as u32),
        }
    }
    for (l, owners) in by_layer_2d {
        elements.push(elem(
            format!("Layer {l} (2D)"),
            "Layer lines",
            &l,
            vec![
                prop("Element", "Name", format!("Layer {l} (2D)")),
                prop("Element", "Layer", l.clone()),
            ],
            Vec::new(),
        ));
        let ei = elements.len() - 1;
        for k in owners {
            l2.attach(k, ei);
        }
    }
    let mut lines = std::mem::take(&mut l2.out);
    drop(l2);
    // Plant 3D objects: the catalog blocks placed with the transforms of their proxy graphics + the proxy faces
    let (mut plant_shown, mut plant_missing, mut plant_unplaced) = (0usize, 0usize, 0usize);
    let plant_total = plant.len();
    let by_handle: HashMap<String, String> = doc
        .block_records
        .iter()
        .map(|b| (format!("{:X}", b.handle.value()), b.name.clone()))
        .collect();
    for o in plant {
        let col = ctx.color(&o.color, &o.layer, [215, 215, 215, 255], false);
        let mut out: Vec<Tri> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for pb in &o.blocks {
            let bn = by_handle
                .get(&pb.record)
                .cloned()
                .unwrap_or_else(|| pb.name.clone());
            if doc.block_records.get(&bn).is_none() {
                plant_missing += 1;
                continue;
            }
            let base = ctx.base(&bn);
            let m = pb.xf * DMat4::from_translation(-base);
            let ents: Vec<&EntityType> = doc.entities_in_block(&bn).collect();
            for c in ents {
                ctx.tris(c, &m, col, &o.layer, 1, &mut out);
            }
            if !names.contains(&pb.name) {
                names.push(pb.name.clone());
            }
        }
        out.extend(o.tris.iter().filter(|t| valid(t)).map(|t| (*t, col)));
        plant_unplaced += o.unplaced;
        if out.is_empty() {
            continue;
        }
        plant_shown += 1;
        let label = crate::plant3d::class_label(&o.class);
        let name = format!("{label} {}", o.handle);
        let mut props = vec![
            prop("Element", "Name", name.clone()),
            prop("Element", "Layer", o.layer.clone()),
            prop("Element", "Handle", o.handle.clone()),
            prop("Element", "Entity", o.class.clone()),
        ];
        if o.blocks.is_empty() && crate::plant3d::is_line_structure(&o.class) {
            props.push(prop(
                "Plant 3D",
                "Geometry",
                "Approximated: tubes along the proxy-graphics lines".to_string(),
            ));
        }
        if !names.is_empty() {
            props.push(prop("Plant 3D", "Catalog blocks", names.join(", ")));
            props.push(prop("Plant 3D", "Placed parts", o.blocks.len().to_string()));
        }
        let mut el = elem(name, &label, &o.layer, props, out);
        el.guid = o.handle;
        elements.push(el);
    }
    let mut lk: Vec<String> = layers.keys().cloned().collect();
    lk.sort();
    for l in lk {
        let Some(t) = layers.remove(&l) else { continue };
        elements.push(elem(
            format!("Layer {l}"),
            "Layer geometry",
            &l,
            vec![
                prop("Element", "Name", format!("Layer {l}")),
                prop("Element", "Layer", l.clone()),
            ],
            t,
        ));
    }
    let mut warnings = Vec::new();
    let mut skipped: Vec<(&String, &usize)> = ctx.unsupported.iter().collect();
    skipped.sort_by(|a, b| a.0.cmp(b.0));
    let why = ctx.acis.failure_summary();
    for (t, c) in skipped {
        warnings.push(format!("{c} × {t} (ACIS) could not be translated{} - in AutoCAD use EXPORT to IFC or convert them to meshes (MESHSMOOTH).", if why.is_empty() { String::new() } else { format!(": {why}") }));
    }
    if ctx.acis.partial > 0 {
        let types: Vec<&str> = ctx.acis.unsupported.keys().map(|s| s.as_str()).collect();
        warnings.push(format!(
            "{} ACIS solid(s) shown partially: {} face(s) not translated{}.",
            ctx.acis.partial,
            ctx.acis.faces_failed,
            if types.is_empty() {
                String::new()
            } else {
                format!(" ({})", types.join(", "))
            }
        ));
    }
    let s = if scale > 0.0 {
        scale
    } else {
        let mut all: Vec<[DVec3; 3]> = elements
            .iter()
            .flat_map(|e| e.tris.iter().copied())
            .collect();
        // a drawing with only lines: their ends decide
        all.extend(lines.segs.iter().map(|g| [g[0], g[1], g[1]]));
        unit_guess(&all, &mut warnings)
    };
    if s != 1.0 {
        for e in elements.iter_mut() {
            for t in e.tris.iter_mut() {
                *t = t.map(|p| p * s);
            }
        }
        for g in lines.segs.iter_mut() {
            *g = g.map(|p| p * s);
        }
        for t in lines.texts.iter_mut() {
            t.pos *= s;
            t.height *= s;
        }
    }
    let mut info = vec![
        ("Units".into(), format!("{s} m")),
        (
            "Blocks".into(),
            doc.block_records
                .iter()
                .filter(|b| !b.name.starts_with('*'))
                .count()
                .to_string(),
        ),
        ("Layers".into(), ctx.layer_col.len().to_string()),
    ];
    // the „Cut to DWG” marker, found in the document already open: load_any places the drawing back on its plane
    // without reading the file a second time
    if let Some(line) = crate::formats::cut_plane_line_in_doc(doc) {
        info.push(("~cut_plane".into(), line));
    }
    if ctx.acis.total > 0 {
        info.push((
            "ACIS solids".into(),
            format!(
                "{} of {} translated (built-in reader, OpenCascade)",
                ctx.acis.translated_count(),
                ctx.acis.total
            ),
        ));
    }
    if plant_total > 0 {
        info.push((
            "Plant 3D objects".into(),
            format!("{plant_shown} shown (catalog blocks placed from proxy graphics)"),
        ));
    }
    if plant_missing + plant_unplaced > 0 {
        warnings.push(format!("{} Plant 3D part(s) could not be placed (catalog block missing or without a transform).", plant_missing + plant_unplaced));
    }
    if !lines.segs.is_empty() || !lines.texts.is_empty() {
        info.push((
            "2D content".into(),
            format!(
                "{} line segments, {} texts on the plane Z = 0",
                lines.segs.len(),
                lines.texts.len()
            ),
        ));
        // the elements keep their indices: the line groups point at them
        let mut out = RawModel {
            elements,
            info,
            warnings,
            lines: Some(lines),
        };
        out.info.insert(0, ("Format".into(), "DWG".into()));
        return Ok(out);
    }
    match finish(name, elements, info, warnings, "DWG") {
        Err(_) if !ctx.unsupported.is_empty() => Err(format!(
            "The drawing only contains ACIS solids ({}) that could not be translated{}. Export to IFC from AutoCAD / Civil 3D, or convert them to meshes.",
            ctx.unsupported.keys().cloned().collect::<Vec<_>>().join(", "),
            if why.is_empty() { String::new() } else { format!(" ({why})") }
        )),
        o => o,
    }
}

#[cfg(test)]
mod colour_tests {
    use super::*;

    #[test]
    fn a_colour_index_looks_the_same_in_2d_and_3d() {
        for i in (1..=255u8).filter(|i| *i != 7) {
            let (r, g, b) = Color::Index(i).rgb().unwrap();
            assert_eq!(aci_rgba(i), [r, g, b, 255], "index {i}");
        }
        assert_eq!(aci_rgba(7), [215, 215, 215, 255]);
    }
}
