//! 2D CAD drawings (DWG / DXF) for the 2D CAD window: the model space of a drawing as line segments, text and
//! layers, read straight from the `acadrust` document (no DXF text in between). Blocks are expanded with their
//! transforms (arrays, nested blocks), dimensions through their anonymous blocks, hatches by their boundaries.
//!
//! Everything is flattened to straight segments in drawing units, relative to an origin close to the drawing so
//! that `f32` keeps its precision far from 0,0; a uniform grid over the segments lets the window draw only what
//! is on screen.
use acadrust::entities::hatch::BoundaryEdge;
use acadrust::types::Color;
use acadrust::{CadDocument, EntityType};
use std::f64::consts::TAU;

/// A layer of the drawing
#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub rgb: [u8; 3],
    /// off / frozen layers are listed but start hidden
    pub on: bool,
    pub segs: usize,
}

/// A straight segment (arcs, circles, curves and polylines are flattened into these)
#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub layer: u16,
    pub rgb: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct Txt {
    pub p: [f32; 2],
    pub height: f32,
    pub rot: f32,
    pub text: String,
    pub layer: u16,
    pub rgb: [u8; 3],
    /// the index of the model-space entity it comes from
    pub owner: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub name: String,
    pub layers: Vec<Layer>,
    pub segs: Vec<Seg>,
    /// for every segment: the index of the model-space entity it comes from
    pub owner: Vec<u32>,
    pub texts: Vec<Txt>,
    /// drawing units: the real coordinate = stored + origin
    pub origin: [f64; 2],
    /// min x, min y, max x, max y of the stored coordinates
    pub bounds: [f32; 4],
    pub warnings: Vec<String>,
    /// entity counts by type, for the information panel
    pub counts: Vec<(String, usize)>,
    /// uniform grid over the segments: cell -> segment indices
    pub grid: Grid,
}

#[derive(Clone, Debug, Default)]
pub struct Grid {
    pub n: usize,
    pub cell: [f32; 2],
    pub min: [f32; 2],
    pub cells: Vec<Vec<u32>>,
    /// segments longer than a few cells (kept out of the cells, always tested)
    pub long: Vec<u32>,
}

/// Affine 2D transform: x' = a x + c y + e, y' = b x + d y + f
#[derive(Clone, Copy)]
struct Xf {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Xf {
    const ID: Xf = Xf {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };
    fn pt(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
    /// self applied after `inner` (first inner, then self)
    fn then(&self, inner: &Xf) -> Xf {
        Xf {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }
    fn scale_len(&self) -> f64 {
        ((self.a * self.d - self.b * self.c).abs()).sqrt()
    }
    fn angle(&self) -> f64 {
        self.b.atan2(self.a)
    }
}

/// x, y, height, rotation, text, layer, colour, owner (the top-level entity it comes from)
type RawText = (f64, f64, f64, f64, String, u16, [u8; 3], u32);
/// x0, y0, x1, y1, layer, colour, owner
type RawSeg = ([f64; 4], u16, [u8; 3], u32);

struct Ctx<'a> {
    doc: &'a CadDocument,
    layer_ix: std::collections::HashMap<String, u16>,
    layers: Vec<Layer>,
    segs: Vec<RawSeg>,
    /// segments from proxy graphics (custom objects): filtered against the rest, some are in local coordinates
    proxy: Vec<RawSeg>,
    /// the index of the model-space entity being read (the owner of what it draws)
    owner: u32,
    /// for the 3D model: what becomes triangles there (3D faces, solids, walls of entities with a thickness) is not
    /// drawn as lines too
    for_3d: bool,
    /// an entity whose plane is tilted (its normal is not Z): its 2D points go through this OCS -> world map first
    /// (the AutoCAD arbitrary-axis rule: x axis, y axis, normal, and the elevation along the normal)
    ocs: Option<([f64; 9], f64)>,
    texts: Vec<RawText>,
    counts: std::collections::BTreeMap<String, usize>,
    warnings: Vec<String>,
    capped: bool,
    /// layer filter: if set, only entities on these layers are kept
    has_filter: bool,
    filter_set: std::collections::HashSet<String>,
}

const MAX_SEGS: usize = 30_000_000;
const MAX_DEPTH: usize = 8;

fn rgb_of(c: &Color, layer_rgb: [u8; 3], block_rgb: Option<[u8; 3]>) -> [u8; 3] {
    match c {
        Color::ByLayer | Color::None => layer_rgb,
        Color::ByBlock => block_rgb.unwrap_or(layer_rgb),
        other => other.rgb().map(|(r, g, b)| [r, g, b]).unwrap_or(layer_rgb),
    }
}

impl<'a> Ctx<'a> {
    fn layer(&mut self, name: &str) -> u16 {
        if self.has_filter && !self.filter_set.contains(name) {
            // return a special "filtered out" layer index that we'll skip
            return u16::MAX;
        }
        if let Some(i) = self.layer_ix.get(name) {
            return *i;
        }
        let i = self.layers.len().min(u16::MAX as usize - 1) as u16;
        if (i as usize) == self.layers.len() {
            self.layers.push(Layer {
                name: name.to_string(),
                rgb: [200, 200, 200],
                on: true,
                segs: 0,
            });
        }
        self.layer_ix.insert(name.to_string(), i);
        i
    }

    fn seg(&mut self, xf: &Xf, a: (f64, f64), b: (f64, f64), layer: u16, rgb: [u8; 3]) {
        if self.segs.len() >= MAX_SEGS {
            self.capped = true;
            return;
        }
        // a tilted plane: the OCS point (x, y, elevation) in world coordinates, seen from above
        let (a, b) = match self.ocs {
            Some((m, z)) => {
                let w = |p: (f64, f64)| {
                    (
                        m[0] * p.0 + m[3] * p.1 + m[6] * z,
                        m[1] * p.0 + m[4] * p.1 + m[7] * z,
                    )
                };
                (w(a), w(b))
            }
            None => (a, b),
        };
        let (a, b) = (xf.pt(a.0, a.1), xf.pt(b.0, b.1));
        if a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite() {
            self.segs
                .push(([a.0, a.1, b.0, b.1], layer, rgb, self.owner));
        }
    }

    fn poly(&mut self, xf: &Xf, pts: &[(f64, f64)], closed: bool, layer: u16, rgb: [u8; 3]) {
        for w in pts.windows(2) {
            self.seg(xf, w[0], w[1], layer, rgb);
        }
        if closed && pts.len() > 2 {
            self.seg(xf, pts[pts.len() - 1], pts[0], layer, rgb);
        }
    }

    /// arc around (cx, cy) from a0 to a1 (radians, counter-clockwise)
    #[allow(clippy::too_many_arguments)]
    fn arc(&mut self, xf: &Xf, c: (f64, f64), r: f64, a0: f64, a1: f64, layer: u16, rgb: [u8; 3]) {
        let mut span = a1 - a0;
        while span <= 0.0 {
            span += TAU;
        }
        if span > TAU {
            span = TAU;
        }
        let n = ((span / TAU
            * 96.0
            * (r * xf.scale_len())
                .max(1e-9)
                .log10()
                .clamp(0.0, 3.0)
                .max(1.0))
        .ceil() as usize)
            .clamp(4, 256);
        let mut prev = (c.0 + r * a0.cos(), c.1 + r * a0.sin());
        for i in 1..=n {
            let t = a0 + span * i as f64 / n as f64;
            let p = (c.0 + r * t.cos(), c.1 + r * t.sin());
            self.seg(xf, prev, p, layer, rgb);
            prev = p;
        }
    }

    /// a polyline vertex list with bulges (2D): arcs between vertices
    fn bulged(&mut self, xf: &Xf, v: &[(f64, f64, f64)], closed: bool, layer: u16, rgb: [u8; 3]) {
        let m = v.len();
        if m < 2 {
            return;
        }
        let last = if closed { m } else { m - 1 };
        for i in 0..last {
            let (p, q) = (v[i], v[(i + 1) % m]);
            if p.2.abs() < 1e-9 {
                self.seg(xf, (p.0, p.1), (q.0, q.1), layer, rgb);
            } else {
                // bulge = tan(angle / 4); the arc through p and q
                let theta = 4.0 * p.2.atan();
                let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                let chord = (dx * dx + dy * dy).sqrt();
                if chord < 1e-12 {
                    continue;
                }
                let r = chord / (2.0 * (theta / 2.0).sin().abs());
                let mid = ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
                let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
                let (nx, ny) = (-dy / chord, dx / chord);
                let sgn = if p.2 > 0.0 { 1.0 } else { -1.0 };
                // the centre is on the side the arc bulges away from
                let sgn_c = if theta.abs() > std::f64::consts::PI {
                    -sgn
                } else {
                    sgn
                };
                let c = (mid.0 - sgn_c * nx * h, mid.1 - sgn_c * ny * h);
                let (a0, a1) = ((p.1 - c.1).atan2(p.0 - c.0), (q.1 - c.1).atan2(q.0 - c.0));
                if p.2 > 0.0 {
                    self.arc(xf, c, r, a0, a1, layer, rgb);
                } else {
                    // clockwise: the same arc from q to p counter-clockwise
                    self.arc(xf, c, r, a1, a0, layer, rgb);
                }
            }
        }
    }

    fn entity(
        &mut self,
        e: &EntityType,
        xf: &Xf,
        block_rgb: Option<[u8; 3]>,
        block_layer: Option<u16>,
        depth: usize,
    ) {
        let common = e.common();
        if common.invisible {
            return;
        }
        let mut layer = self.layer(&common.layer);
        // layer 0 inside a block takes the layer of the insert
        if let (Some(bl), true) = (block_layer, common.layer == "0") {
            layer = bl;
        }
        // a layer that was not chosen (u16::MAX); a block goes on: its parts have layers of their own
        if layer == u16::MAX && !matches!(e, EntityType::Insert(_)) {
            return;
        }
        let layer_rgb = self.layers.get(layer as usize).map_or([200, 200, 200], |l| l.rgb);
        let rgb = rgb_of(&common.color, layer_rgb, block_rgb);
        // OCS with the normal pointing straight down: x is mirrored (a tilted normal goes through `ocs` instead)
        let flip = |n: &acadrust::types::Vector3| n.z <= -(1.0 - 1e-9);
        let mx = |x: f64, f: bool| if f { -x } else { x };
        *self.counts.entry(type_name(e).to_string()).or_default() += 1;
        if self.for_3d {
            let thick = match e {
                EntityType::Line(l) => l.thickness,
                EntityType::LwPolyline(p) => p.thickness,
                EntityType::Circle(c) => c.thickness,
                EntityType::Polyline2D(p) => p.thickness,
                _ => 0.0,
            };
            if thick.abs() > 1e-9 || matches!(e, EntityType::Solid(_) | EntityType::Face3D(_)) {
                return;
            }
        }
        // a plane that is not horizontal (a polyline drawn on a wall, a circle on a vertical face)
        let tilted = |n: &acadrust::types::Vector3| n.z.abs() < 1.0 - 1e-9;
        self.ocs = match e {
            EntityType::LwPolyline(p) if tilted(&p.normal) => {
                Some((ocs_axes(&p.normal), p.elevation))
            }
            EntityType::Polyline2D(p) if tilted(&p.normal) => Some((
                ocs_axes(&p.normal),
                p.vertices.first().map_or(p.elevation, |v| v.location.z),
            )),
            EntityType::Circle(c) if tilted(&c.normal) => Some((ocs_axes(&c.normal), c.center.z)),
            EntityType::Arc(a) if tilted(&a.normal) => Some((ocs_axes(&a.normal), a.center.z)),
            _ => None,
        };
        match e {
            EntityType::Line(l) => {
                self.seg(xf, (l.start.x, l.start.y), (l.end.x, l.end.y), layer, rgb)
            }
            EntityType::Circle(c) => {
                let f = flip(&c.normal);
                self.arc(
                    xf,
                    (mx(c.center.x, f), c.center.y),
                    c.radius,
                    0.0,
                    TAU,
                    layer,
                    rgb,
                )
            }
            EntityType::Arc(a) => {
                let f = flip(&a.normal);
                let (mut s, mut t) = (a.start_angle, a.end_angle);
                if f {
                    // mirrored in x: angles a -> pi - a, direction reverses
                    (s, t) = (
                        std::f64::consts::PI - a.end_angle,
                        std::f64::consts::PI - a.start_angle,
                    );
                }
                self.arc(
                    xf,
                    (mx(a.center.x, f), a.center.y),
                    a.radius,
                    s,
                    t,
                    layer,
                    rgb,
                )
            }
            EntityType::Ellipse(el) => {
                let (mx_, my_) = (el.major_axis.x, el.major_axis.y);
                let major = (mx_ * mx_ + my_ * my_).sqrt();
                if major < 1e-12 {
                    return;
                }
                let minor = major * el.minor_axis_ratio;
                let rot = my_.atan2(mx_);
                let (mut t0, mut t1) = (el.start_parameter, el.end_parameter);
                if (t1 - t0).abs() < 1e-9 {
                    (t0, t1) = (0.0, TAU);
                }
                while t1 <= t0 {
                    t1 += TAU;
                }
                let n = (((t1 - t0) / TAU * 128.0).ceil() as usize).clamp(8, 256);
                let mut prev = None;
                for i in 0..=n {
                    let t = t0 + (t1 - t0) * i as f64 / n as f64;
                    let (ex, ey) = (major * t.cos(), minor * t.sin());
                    let p = (
                        el.center.x + ex * rot.cos() - ey * rot.sin(),
                        el.center.y + ex * rot.sin() + ey * rot.cos(),
                    );
                    if let Some(q) = prev {
                        self.seg(xf, q, p, layer, rgb);
                    }
                    prev = Some(p);
                }
            }
            EntityType::LwPolyline(p) => {
                let f = flip(&p.normal);
                let v: Vec<(f64, f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| {
                        (
                            mx(v.location.x, f),
                            v.location.y,
                            if f { -v.bulge } else { v.bulge },
                        )
                    })
                    .collect();
                self.bulged(xf, &v, p.is_closed, layer, rgb)
            }
            EntityType::Polyline2D(p) => {
                let f = flip(&p.normal);
                let v: Vec<(f64, f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| {
                        (
                            mx(v.location.x, f),
                            v.location.y,
                            if f { -v.bulge } else { v.bulge },
                        )
                    })
                    .collect();
                self.bulged(xf, &v, p.is_closed(), layer, rgb)
            }
            EntityType::Polyline3D(p) => {
                let v: Vec<(f64, f64)> = p
                    .vertices
                    .iter()
                    .map(|v| (v.position.x, v.position.y))
                    .collect();
                self.poly(xf, &v, p.is_closed(), layer, rgb)
            }
            EntityType::Spline(s) => {
                // through the fit points when there are some, else the control polygon
                let pts: Vec<(f64, f64)> = if s.fit_points.len() >= 2 {
                    s.fit_points.iter().map(|p| (p.x, p.y)).collect()
                } else {
                    s.control_points.iter().map(|p| (p.x, p.y)).collect()
                };
                self.poly(xf, &pts, false, layer, rgb)
            }
            EntityType::Solid(s) => {
                let v = [
                    (s.first_corner.x, s.first_corner.y),
                    (s.second_corner.x, s.second_corner.y),
                    (s.fourth_corner.x, s.fourth_corner.y),
                    (s.third_corner.x, s.third_corner.y),
                ];
                self.poly(xf, &v, true, layer, rgb)
            }
            EntityType::Face3D(s) => {
                let v = [
                    (s.first_corner.x, s.first_corner.y),
                    (s.second_corner.x, s.second_corner.y),
                    (s.third_corner.x, s.third_corner.y),
                    (s.fourth_corner.x, s.fourth_corner.y),
                ];
                self.poly(xf, &v, true, layer, rgb)
            }
            EntityType::Hatch(h) => {
                for path in &h.paths {
                    for edge in &path.edges {
                        match edge {
                            BoundaryEdge::Line(l) => {
                                self.seg(xf, (l.start.x, l.start.y), (l.end.x, l.end.y), layer, rgb)
                            }
                            BoundaryEdge::CircularArc(a) => {
                                let (mut s, mut t) = (a.start_angle, a.end_angle);
                                if !a.counter_clockwise {
                                    std::mem::swap(&mut s, &mut t);
                                }
                                self.arc(xf, (a.center.x, a.center.y), a.radius, s, t, layer, rgb)
                            }
                            BoundaryEdge::EllipticArc(a) => {
                                let major = (a.major_axis_endpoint.x.powi(2)
                                    + a.major_axis_endpoint.y.powi(2))
                                .sqrt();
                                let rot = a.major_axis_endpoint.y.atan2(a.major_axis_endpoint.x);
                                let (mut t0, mut t1) = (a.start_angle, a.end_angle);
                                if !a.counter_clockwise {
                                    std::mem::swap(&mut t0, &mut t1);
                                }
                                while t1 <= t0 {
                                    t1 += TAU;
                                }
                                let minor = major * a.minor_axis_ratio;
                                let n = (((t1 - t0) / TAU * 96.0).ceil() as usize).clamp(6, 192);
                                let mut prev = None;
                                for i in 0..=n {
                                    let t = t0 + (t1 - t0) * i as f64 / n as f64;
                                    let (ex, ey) = (major * t.cos(), minor * t.sin());
                                    let p = (
                                        a.center.x + ex * rot.cos() - ey * rot.sin(),
                                        a.center.y + ex * rot.sin() + ey * rot.cos(),
                                    );
                                    if let Some(q) = prev {
                                        self.seg(xf, q, p, layer, rgb);
                                    }
                                    prev = Some(p);
                                }
                            }
                            BoundaryEdge::Polyline(p) => {
                                let v: Vec<(f64, f64)> =
                                    p.vertices.iter().map(|v| (v.x, v.y)).collect();
                                self.poly(xf, &v, p.is_closed, layer, rgb)
                            }
                            BoundaryEdge::Spline(s) => {
                                let v: Vec<(f64, f64)> = if s.fit_points.len() >= 2 {
                                    s.fit_points.iter().map(|p| (p.x, p.y)).collect()
                                } else {
                                    s.control_points.iter().map(|p| (p.x, p.y)).collect()
                                };
                                self.poly(xf, &v, false, layer, rgb)
                            }
                        }
                    }
                }
            }
            EntityType::Text(t) => {
                let (x, y) = xf.pt(
                    t.alignment_point
                        .filter(|_| true)
                        .map(|p| p.x)
                        .unwrap_or(t.insertion_point.x),
                    t.alignment_point
                        .map(|p| p.y)
                        .unwrap_or(t.insertion_point.y),
                );
                if !t.value.trim().is_empty() {
                    self.texts.push((
                        x,
                        y,
                        t.height * xf.scale_len(),
                        t.rotation + xf.angle(),
                        t.value.clone(),
                        layer,
                        rgb,
                        self.owner,
                    ));
                }
            }
            EntityType::MText(t) => {
                let (x, y) = xf.pt(t.insertion_point.x, t.insertion_point.y);
                let text = clean_mtext(&t.value);
                if !text.trim().is_empty() {
                    self.texts.push((
                        x,
                        y,
                        t.height * xf.scale_len(),
                        t.rotation + xf.angle(),
                        text,
                        layer,
                        rgb,
                        self.owner,
                    ));
                }
            }
            // in the 3D model the proxy graphics are 3D (Plant 3D objects are placed by `plant3d`): not flattened here
            EntityType::Unknown(_) | EntityType::Extended(_) if self.for_3d => {}
            EntityType::Unknown(_) | EntityType::Extended(_) => {
                // custom objects (Civil 3D, Plant 3D, Architecture...) are drawn from their proxy graphics: the
                // polylines of what the object shows (contours, pipes, alignments), in world coordinates
                if let Some(g) = common.graphic_data.as_deref() {
                    let px = crate::plant3d::parse_proxy(g);
                    let before = self.segs.len();
                    for pl in &px.polylines {
                        let v: Vec<(f64, f64)> = pl.iter().map(|p| (p.x, p.y)).collect();
                        self.poly(xf, &v, false, layer, rgb);
                    }
                    let added: Vec<_> = self.segs.drain(before..).collect();
                    self.proxy.extend(added);
                }
            }
            EntityType::Dimension(d) => {
                // the drawn dimension is an anonymous block in world coordinates
                let name = d.base().block_name.clone();
                if depth < MAX_DEPTH && !name.is_empty() {
                    let doc = self.doc;
                    for sub in doc.entities_in_block(&name) {
                        self.entity(sub, xf, Some(rgb), Some(layer), depth + 1);
                    }
                }
            }
            EntityType::Insert(ins) => {
                if depth >= MAX_DEPTH {
                    return;
                }
                let doc = self.doc;
                let Some(br) = doc.block_records.get(&ins.block_name) else {
                    return;
                };
                let base = match doc.get_entity(br.block_entity_handle) {
                    Some(EntityType::Block(b)) => (b.base_point.x, b.base_point.y),
                    _ => (0.0, 0.0),
                };
                let (sx, sy) = (ins.x_scale(), ins.y_scale());
                let f = if ins.normal.z < 0.0 { -1.0 } else { 1.0 };
                let (cos, sin) = (ins.rotation.cos(), ins.rotation.sin());
                let (cols, rows) = (
                    ins.column_count.max(1) as usize,
                    ins.row_count.max(1) as usize,
                );
                let mut n = 0usize;
                for r in 0..rows {
                    for c in 0..cols {
                        n += 1;
                        if n > 100_000 {
                            self.warnings.push(format!(
                                "Block array {} cut at 100000 copies.",
                                ins.block_name
                            ));
                            return;
                        }
                        // local -> block origin -> scale -> rotate -> place (arrays step along the rotated axes)
                        let (ox, oy) = (c as f64 * ins.column_spacing, r as f64 * ins.row_spacing);
                        let local = Xf {
                            a: sx * f,
                            b: 0.0,
                            c: 0.0,
                            d: sy,
                            e: -base.0 * sx * f,
                            f: -base.1 * sy,
                        };
                        let rot = Xf {
                            a: cos,
                            b: sin,
                            c: -sin,
                            d: cos,
                            e: ins.insert_point.x * f + ox * cos - oy * sin,
                            f: ins.insert_point.y + ox * sin + oy * cos,
                        };
                        let m = xf.then(&rot.then(&local));
                        for sub in doc.entities_in_block(&ins.block_name) {
                            self.entity(sub, &m, Some(rgb), Some(layer), depth + 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// The AutoCAD arbitrary-axis rule: the x axis, the y axis and the normal of an object coordinate system
fn ocs_axes(n: &acadrust::types::Vector3) -> [f64; 9] {
    let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt().max(1e-12);
    let n = [n.x / len, n.y / len, n.z / len];
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let norm = |a: [f64; 3]| {
        let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-12);
        [a[0] / l, a[1] / l, a[2] / l]
    };
    let ax = norm(if n[0].abs() < 1.0 / 64.0 && n[1].abs() < 1.0 / 64.0 {
        cross([0.0, 1.0, 0.0], n)
    } else {
        cross([0.0, 0.0, 1.0], n)
    });
    let ay = norm(cross(n, ax));
    [ax[0], ax[1], ax[2], ay[0], ay[1], ay[2], n[0], n[1], n[2]]
}

fn type_name(e: &EntityType) -> &'static str {
    match e {
        EntityType::Line(_) => "Line",
        EntityType::Circle(_) => "Circle",
        EntityType::Arc(_) => "Arc",
        EntityType::Ellipse(_) => "Ellipse",
        EntityType::LwPolyline(_)
        | EntityType::Polyline2D(_)
        | EntityType::Polyline3D(_)
        | EntityType::Polyline(_) => "Polyline",
        EntityType::Spline(_) => "Spline",
        EntityType::Text(_) | EntityType::MText(_) => "Text",
        EntityType::Hatch(_) => "Hatch",
        EntityType::Insert(_) => "Block reference",
        EntityType::Dimension(_) => "Dimension",
        EntityType::Solid(_) | EntityType::Face3D(_) => "Solid / 3D face",
        EntityType::Unknown(_) | EntityType::Extended(_) => "Custom object (proxy)",
        _ => "Other",
    }
}

/// MTEXT without its formatting codes (\P = new line, {\fArial;text}, \H2.5; ...)
pub fn clean_mtext(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('P') | Some('p') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                // codes with arguments end at ';'
                Some('f') | Some('F') | Some('H') | Some('h') | Some('C') | Some('c')
                | Some('T') | Some('Q') | Some('W') | Some('A') | Some('S') => {
                    for d in it.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                Some(_) | None => {}
            },
            '{' | '}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Reads the model space of an acadrust document
pub fn from_document(doc: &CadDocument, name: &str) -> Drawing {
    read(doc, name, false)
}

/// The lines and texts for the 3D model: the same reading, without what the 3D reader makes into triangles
pub fn from_document_3d(doc: &CadDocument, name: &str) -> Drawing {
    from_document_with_filter(doc, name, true, None)
}

/// The lines and texts for the 3D model, optionally filtering by layer names
pub fn from_document_3d_with_filter(doc: &CadDocument, name: &str, layer_filter: Option<&[String]>) -> Drawing {
    from_document_with_filter(doc, name, true, layer_filter)
}

/// Reads the model space of an acadrust document, optionally filtering by layer names
pub fn from_document_with_filter(doc: &CadDocument, name: &str, for_3d: bool, layer_filter: Option<&[String]>) -> Drawing {
    let filter_set: std::collections::HashSet<String> = layer_filter.map(|l| l.iter().cloned().collect()).unwrap_or_default();
    let has_filter = !filter_set.is_empty();
    read_with_filter(doc, name, for_3d, has_filter, &filter_set)
}

fn read(doc: &CadDocument, name: &str, for_3d: bool) -> Drawing {
    read_with_filter(doc, name, for_3d, false, &Default::default())
}

fn read_with_filter(doc: &CadDocument, name: &str, for_3d: bool, has_filter: bool, filter_set: &std::collections::HashSet<String>) -> Drawing {
    let mut cx = Ctx {
        doc,
        layer_ix: Default::default(),
        layers: Vec::new(),
        segs: Vec::new(),
        proxy: Vec::new(),
        texts: Vec::new(),
        counts: Default::default(),
        warnings: Vec::new(),
        capped: false,
        owner: 0,
        for_3d,
        ocs: None,
        has_filter,
        filter_set: filter_set.clone(),
    };
    // the layers first: colours and visibility
    for l in doc.layers.iter() {
        if has_filter && !filter_set.contains(&l.name) {
            continue;
        }
        let i = cx.layer(&l.name) as usize;
        let rgb = match &l.color {
            Color::Index(_) | Color::Rgb { .. } => l
                .color
                .rgb()
                .map(|(r, g, b)| [r, g, b])
                .unwrap_or([200, 200, 200]),
            _ => [200, 200, 200],
        };
        cx.layers[i].rgb = rgb;
        cx.layers[i].on = !(l.flags.off || l.flags.frozen);
    }
    for (k, e) in doc.model_space_entities().enumerate() {
        cx.owner = k as u32;
        cx.entity(e, &Xf::ID, None, None, 0);
    }
    if cx.capped {
        cx.warnings.push(format!(
            "The drawing is very large: only the first {MAX_SEGS} segments are shown."
        ));
    }
    finish(cx, name)
}

/// the proxy segments that belong to the drawing: the objects drawn in local coordinates (labels, symbols whose
/// placement is not applied) lie far from where everything else is, so they are dropped
fn keep_proxy(segs: &[RawSeg], proxy: Vec<RawSeg>, warnings: &mut Vec<String>) -> Vec<RawSeg> {
    if proxy.is_empty() {
        return proxy;
    }
    let mid = |s: &[f64; 4]| ((s[0] + s[2]) * 0.5, (s[1] + s[3]) * 0.5);
    // the reference area: what the normal entities cover, many times larger; with none, the middle of the proxies
    let q = |mut v: Vec<f64>, f: f64| {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v[((v.len() - 1) as f64 * f) as usize]
    };
    let basis: Vec<(f64, f64)> = if segs.len() >= 10 {
        segs.iter().map(|s| mid(&s.0)).collect()
    } else {
        proxy.iter().map(|s| mid(&s.0)).collect()
    };
    let basis: Vec<(f64, f64)> = basis
        .into_iter()
        .filter(|p| p.0.is_finite() && p.1.is_finite())
        .collect();
    if basis.is_empty() {
        return proxy;
    }
    let (xs, ys): (Vec<f64>, Vec<f64>) = basis.iter().cloned().unzip();
    let (x0, x1, y0, y1) = (
        q(xs.clone(), 0.02),
        q(xs, 0.98),
        q(ys.clone(), 0.02),
        q(ys, 0.98),
    );
    let (w, h) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
    let side = w.max(h);
    let (lx, hx, ly, hy) = (
        x0 - 10.0 * side,
        x1 + 10.0 * side,
        y0 - 10.0 * side,
        y1 + 10.0 * side,
    );
    let n = proxy.len();
    let kept: Vec<_> = proxy
        .into_iter()
        .filter(|s| {
            let m = mid(&s.0);
            m.0 >= lx && m.0 <= hx && m.1 >= ly && m.1 <= hy
        })
        .collect();
    if kept.len() < n {
        warnings.push(format!(
            "{} lines of custom objects (labels, symbols in local coordinates) were left out.",
            n - kept.len()
        ));
    }
    kept
}

fn finish(cx: Ctx, name: &str) -> Drawing {
    let Ctx {
        mut segs,
        proxy,
        texts,
        mut layers,
        counts,
        mut warnings,
        ..
    } = cx;
    let proxy = keep_proxy(&segs, proxy, &mut warnings);
    segs.extend(proxy);
    // origin: the middle of the drawing (the bounds of the real coordinates, ignoring nothing)
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (s, ..) in &segs {
        x0 = x0.min(s[0]).min(s[2]);
        y0 = y0.min(s[1]).min(s[3]);
        x1 = x1.max(s[0]).max(s[2]);
        y1 = y1.max(s[1]).max(s[3]);
    }
    if segs.is_empty() {
        for t in &texts {
            x0 = x0.min(t.0);
            y0 = y0.min(t.1);
            x1 = x1.max(t.0);
            y1 = y1.max(t.1);
        }
    }
    if !x0.is_finite() || x0 > x1 {
        (x0, y0, x1, y1) = (0.0, 0.0, 1.0, 1.0);
        warnings.push("There is no 2D geometry in the model space of this drawing.".into());
    }
    let origin = [(x0 + x1) * 0.5, (y0 + y1) * 0.5];
    let mut out = Drawing {
        name: name.to_string(),
        origin,
        ..Default::default()
    };
    out.segs = segs
        .iter()
        .map(|(s, l, rgb, _)| {
            layers[*l as usize].segs += 1;
            Seg {
                a: [(s[0] - origin[0]) as f32, (s[1] - origin[1]) as f32],
                b: [(s[2] - origin[0]) as f32, (s[3] - origin[1]) as f32],
                layer: *l,
                rgb: *rgb,
            }
        })
        .collect();
    out.texts = texts
        .into_iter()
        .map(|(x, y, h, r, text, layer, rgb, owner)| Txt {
            p: [(x - origin[0]) as f32, (y - origin[1]) as f32],
            height: h as f32,
            rot: r as f32,
            text,
            layer,
            rgb,
            owner,
        })
        .collect();
    out.bounds = [
        (x0 - origin[0]) as f32,
        (y0 - origin[1]) as f32,
        (x1 - origin[0]) as f32,
        (y1 - origin[1]) as f32,
    ];
    out.owner = segs.iter().map(|s| s.3).collect();
    out.layers = layers;
    out.warnings = warnings;
    out.counts = counts.into_iter().collect();
    out.counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    out.grid = build_grid(&out.segs, out.bounds);
    out
}

fn build_grid(segs: &[Seg], b: [f32; 4]) -> Grid {
    let n = ((segs.len() as f64).sqrt() / 4.0).clamp(8.0, 512.0) as usize;
    let (w, h) = ((b[2] - b[0]).max(1e-6), (b[3] - b[1]).max(1e-6));
    let cell = [w / n as f32, h / n as f32];
    let mut g = Grid {
        n,
        cell,
        min: [b[0], b[1]],
        cells: vec![Vec::new(); n * n],
        long: Vec::new(),
    };
    for (i, s) in segs.iter().enumerate() {
        let c = |v: f32, o: f32, k: f32| (((v - o) / k) as isize).clamp(0, n as isize - 1) as usize;
        let (cx0, cx1) = (
            c(s.a[0].min(s.b[0]), g.min[0], cell[0]),
            c(s.a[0].max(s.b[0]), g.min[0], cell[0]),
        );
        let (cy0, cy1) = (
            c(s.a[1].min(s.b[1]), g.min[1], cell[1]),
            c(s.a[1].max(s.b[1]), g.min[1], cell[1]),
        );
        if (cx1 - cx0 + 1) * (cy1 - cy0 + 1) > 16 {
            g.long.push(i as u32);
        } else {
            for y in cy0..=cy1 {
                for x in cx0..=cx1 {
                    g.cells[y * n + x].push(i as u32);
                }
            }
        }
    }
    g
}

impl Grid {
    /// the indices of the segments that may touch the stored-coordinate rectangle (min x, min y, max x, max y);
    /// `seen` is a scratch buffer with one entry per segment (a stamp avoids duplicates)
    pub fn visible(
        &self,
        r: [f32; 4],
        seen: &mut Vec<u32>,
        stamp: u32,
        nseg: usize,
        out: &mut Vec<u32>,
    ) {
        if seen.len() != nseg {
            seen.clear();
            seen.resize(nseg, 0);
        }
        out.clear();
        let n = self.n as isize;
        let c = |v: f32, o: f32, k: f32| (((v - o) / k).floor() as isize).clamp(0, n - 1) as usize;
        let (cx0, cx1) = (
            c(r[0], self.min[0], self.cell[0]),
            c(r[2], self.min[0], self.cell[0]),
        );
        let (cy0, cy1) = (
            c(r[1], self.min[1], self.cell[1]),
            c(r[3], self.min[1], self.cell[1]),
        );
        for y in cy0..=cy1 {
            for x in cx0..=cx1 {
                for &i in &self.cells[y * self.n + x] {
                    if seen[i as usize] != stamp {
                        seen[i as usize] = stamp;
                        out.push(i);
                    }
                }
            }
        }
        for &i in &self.long {
            if seen[i as usize] != stamp {
                seen[i as usize] = stamp;
                out.push(i);
            }
        }
    }
}

/// Opens a DWG or DXF and returns its 2D drawing
pub fn load(path: &str, progress: &dyn Fn(f32, &str)) -> Result<Drawing, String> {
    load_with_filter(path, progress, None)
}

/// Opens a DWG or DXF and returns its 2D drawing, optionally filtering by layer names
pub fn load_with_filter(path: &str, progress: &dyn Fn(f32, &str), layer_filter: Option<&[String]>) -> Result<Drawing, String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let name = path
        .replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .to_string();
    progress(0.05, "Reading the drawing");
    let doc = match ext.as_str() {
        "dwg" => {
            // every DWG starts with its version: AC10xx
            let mut head = [0u8; 6];
            let mut f =
                std::fs::File::open(path).map_err(|e| format!("Cannot open the file: {e}"))?;
            {
                use std::io::Read;
                let _ = f.read(&mut head);
            }
            if !head.starts_with(b"AC10") {
                return Err(
                    "This is not a DWG drawing (it does not start with a DWG version).".into(),
                );
            }
            let (d, recovered) = crate::formats::open_dwg(path)?;
            if let Some(e) = recovered {
                let mut dr = from_document_with_filter(&d, &name, false, layer_filter);
                dr.warnings.insert(0, format!("The DWG has damaged or unsupported records; what could not be decoded is missing ({e})."));
                return Ok(dr);
            }
            d
        }
        "dxf" => acadrust::DxfReader::from_file(path)
            .map_err(|e| format!("Cannot open the DXF: {e}"))?
            .read()
            .map_err(|e| format!("Cannot read the DXF: {e}"))?,
        _ => return Err("Only DWG and DXF drawings open here.".into()),
    };
    progress(0.5, "Building the drawing");
    Ok(from_document_with_filter(&doc, &name, false, layer_filter))
}

/// Returns the layer names from a DWG or DXF file without loading the geometry
pub fn get_layers(path: &str) -> Result<Vec<String>, String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let doc = match ext.as_str() {
        "dwg" => {
            let (d, _) = crate::formats::open_dwg(path)?;
            d
        }
        "dxf" => acadrust::DxfReader::from_file(path)
            .map_err(|e| format!("Cannot open the DXF: {e}"))?
            .read()
            .map_err(|e| format!("Cannot read the DXF: {e}"))?,
        _ => return Err("Only DWG and DXF drawings supported.".into()),
    };
    Ok(doc.layers.iter().map(|l| l.name.clone()).collect())
}

/// State of the 2D CAD window
#[derive(Default)]
pub struct State {
    pub open: bool,
    pub drawing: Option<std::sync::Arc<Drawing>>,
    pub rx: Option<std::sync::mpsc::Receiver<Result<Drawing, String>>>,
    pub loading: String,
    pub error: String,
    pub path: String,
    /// pixels per drawing unit
    pub zoom: f32,
    /// the stored coordinates in the middle of the view
    pub center: [f32; 2],
    pub fit: bool,
    pub layer_on: Vec<bool>,
    pub light: bool,
    pub show_text: bool,
    pub filter: String,
    pub(crate) seen: Vec<u32>,
    pub(crate) stamp: u32,
    pub(crate) vis: Vec<u32>,
    /// the segments drawn in the last frame and how long the frame took (ms), for the status line
    pub drawn: usize,
    pub ms: f32,
}

impl State {
    /// starts loading a drawing in the background
    pub fn start(&mut self, path: String) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.loading = path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string();
        self.error.clear();
        self.path = path.clone();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(|| load(&path, &|_, _| {}))
                .unwrap_or_else(|_| Err("The drawing reader failed unexpectedly.".into()));
            let _ = tx.send(r);
        });
    }

    /// takes the finished drawing, if any
    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(Ok(d)) => {
                self.layer_on = d.layers.iter().map(|l| l.on).collect();
                self.drawing = Some(std::sync::Arc::new(d));
                self.rx = None;
                self.loading.clear();
                self.fit = true;
                self.show_text = true;
            }
            Ok(Err(e)) => {
                self.error = e;
                self.rx = None;
                self.loading.clear();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(_) => {
                self.rx = None;
                self.loading.clear();
                self.error = "The drawing reader stopped without a result.".into();
            }
        }
    }
}
