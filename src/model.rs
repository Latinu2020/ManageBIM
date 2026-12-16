//! The shared data structures: federated model, elements, BVH.
use glam::{DVec3, Vec3};

/// 2D drawing lines: (layer, [x0, y0, x1, y1]) - plans, sections, sheets and DXF exports.
pub type CadSegs = Vec<(String, [f64; 4])>;

#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub const EMPTY: Aabb = Aabb { min: Vec3::splat(f32::INFINITY), max: Vec3::splat(f32::NEG_INFINITY) };
    pub fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }
    pub fn union(&mut self, o: &Aabb) {
        self.min = self.min.min(o.min);
        self.max = self.max.max(o.max);
    }
    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x
    }
    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
    pub fn size(&self) -> Vec3 {
        self.max - self.min
    }
    pub fn overlaps(&self, o: &Aabb, tol: f32) -> bool {
        self.min.x <= o.max.x + tol
            && self.max.x + tol >= o.min.x
            && self.min.y <= o.max.y + tol
            && self.max.y + tol >= o.min.y
            && self.min.z <= o.max.z + tol
            && self.max.z + tol >= o.min.z
    }
    /// the minimum distance between two boxes (0 if they overlap)
    pub fn dist(&self, o: &Aabb) -> f32 {
        let d = (self.min - o.max).max(o.min - self.max).max(Vec3::ZERO);
        d.length()
    }
    pub fn ray(&self, o: Vec3, inv_d: Vec3, tmax: f32) -> bool {
        let t1 = (self.min - o) * inv_d;
        let t2 = (self.max - o) * inv_d;
        let tn = t1.min(t2);
        let tf = t1.max(t2);
        let near = tn.x.max(tn.y).max(tn.z).max(0.0);
        let far = tf.x.min(tf.y).min(tf.z).min(tmax);
        near <= far
    }
}

/// A shared text in 8 bytes (`Arc<str>` takes 16): a large model holds tens of millions of property texts.
/// shortcut: two allocations per distinct text (the Arc, then the str), fine since most texts are shared.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Txt(std::sync::Arc<Box<str>>);

impl Txt {
    pub fn ptr_eq(a: &Txt, b: &Txt) -> bool {
        std::sync::Arc::ptr_eq(&a.0, &b.0)
    }
}
impl std::ops::Deref for Txt {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl AsRef<str> for Txt {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
impl std::borrow::Borrow<str> for Txt {
    fn borrow(&self) -> &str {
        &self.0
    }
}
impl std::fmt::Display for Txt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}
impl std::fmt::Debug for Txt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&**self, f)
    }
}
impl From<&str> for Txt {
    fn from(s: &str) -> Txt {
        Txt(std::sync::Arc::new(s.into()))
    }
}
impl From<&String> for Txt {
    fn from(s: &String) -> Txt {
        s.as_str().into()
    }
}
impl From<String> for Txt {
    fn from(s: String) -> Txt {
        Txt(std::sync::Arc::new(s.into_boxed_str()))
    }
}
impl From<std::borrow::Cow<'_, str>> for Txt {
    fn from(s: std::borrow::Cow<'_, str>) -> Txt {
        s.into_owned().into()
    }
}
impl From<Txt> for String {
    fn from(t: Txt) -> String {
        t.to_string()
    }
}

thread_local! {
    static TEXTS: std::cell::RefCell<std::collections::HashSet<Txt>> = Default::default();
}

/// The same text, shared: a property group or name is met millions of times in a large model. One list per thread (no
/// lock while the elements are read in parallel); it starts again after 20 000 different texts, so a file with a new
/// name on every property cannot make it grow.
pub fn shared_text(s: &str) -> Txt {
    TEXTS.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(a) = c.get(s) {
            return a.clone();
        }
        if c.len() >= 20_000 {
            c.clear();
        }
        let a: Txt = s.into();
        c.insert(a.clone());
        a
    })
}

#[derive(Clone, Debug)]
pub struct Prop {
    /// the group and the name are shared texts: a model has a few hundred of each and millions of properties
    pub group: Txt,
    pub name: Txt,
    pub value: Txt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct ElemId {
    pub m: u32,
    pub e: u32,
}

/// A loaded element, in f64 coordinates (before moving to the local origin).
pub struct RawElement {
    pub name: String,
    pub ifc_type: String,
    pub guid: String,
    pub storey: String,
    pub props: Vec<Prop>,
    pub tris: Vec<[DVec3; 3]>,
    pub colors: Vec<[u8; 4]>,
    pub default_hidden: bool,
}

pub struct RawModel {
    pub elements: Vec<RawElement>,
    pub info: Vec<(String, String)>,
    pub warnings: Vec<String>,
    /// the lines and texts of a drawing (DWG / DXF), shown in the 3D view like Navisworks shows them
    pub lines: Option<RawLines>,
}

/// Lines and texts of a drawing in world coordinates (f64), each run belonging to an element of the model.
#[derive(Clone, Debug, Default)]
pub struct RawLines {
    /// two points per segment
    pub segs: Vec<[DVec3; 2]>,
    /// one colour per segment
    pub col: Vec<[u8; 4]>,
    /// (element index, first segment, number of segments)
    pub groups: Vec<(u32, u32, u32)>,
    pub texts: Vec<RawText3>,
}

#[derive(Clone, Debug)]
pub struct RawText3 {
    pub pos: DVec3,
    /// height in model units, rotation in radians (around Z)
    pub height: f64,
    pub rot: f64,
    pub text: String,
    pub elem: u32,
    pub col: [u8; 4],
}

/// The lines and texts of a drawing, in local coordinates (like the triangles).
pub struct LineSet {
    pub pos: Vec<Vec3>,
    pub col: Vec<[u8; 4]>,
    pub groups: Vec<(u32, u32, u32)>,
    pub texts: Vec<Text3>,
}

#[derive(Clone, Debug)]
pub struct Text3 {
    pub pos: Vec3,
    pub height: f32,
    pub rot: f32,
    pub text: String,
    pub elem: u32,
    pub col: [u8; 4],
}

/// A model whose centre is farther than this from the project origin cannot share its 32-bit frame: a float resolves 2 mm
/// at 20 km but 0.5 m at 6 500 km (a survey grid), so the geometry would jitter and the picking, the sections and the
/// clash points would be coarse. Such a model is another coordinate system - it is placed at the project origin.
pub const FAR_FROM_ORIGIN_M: f64 = 20_000.0;

/// The origin to build a model with. Normally the project origin; when the model's centre lies farther from it than
/// `FAR_FROM_ORIGIN_M`, the model's own centre (the model is placed at the project origin). The second value is the
/// offset of the model's centre from the project origin when it was moved.
pub fn placement_origin(model_centre: DVec3, project_origin: DVec3) -> (DVec3, Option<DVec3>) {
    let d = model_centre - project_origin;
    if d.is_finite() && d.length() > FAR_FROM_ORIGIN_M {
        (model_centre, Some(d))
    } else {
        (project_origin, None)
    }
}

impl RawModel {
    /// Puts a 2D drawing (extracted via „Cut to DWG”) back into the 3D cut plane.
    /// The 2D coordinates are in metres, in world space; the application keeps them
    /// local, so we subtract the origin (as in the rest of the model).
    pub fn place_on_cut_plane(&mut self, axis: usize, value: f32, mirror: bool, origin: glam::DVec3) {
        let v = value as f64;
        for e in &mut self.elements {
            for t in &mut e.tris {
                for p in t {
                    let (mut a, b) = (p.x, p.y);
                    if mirror { a = -a; }
                    let local = match axis {
                        // the exported 2D is in WORLD coordinates (local + origin).
                        // `value` is already local, so the origin is not subtracted from it.
                        0 => glam::DVec3::new(v, a - origin.y, b - origin.z),
                        1 => glam::DVec3::new(a - origin.x, v, b - origin.z),
                        _ => glam::DVec3::new(a - origin.x, b - origin.y, v),
                    };
                    *p = local;
                }
            }
        }
    }

    /// Flat grating (all triangles in the same plane, thickness < 1 mm): becomes a plate of `thick` metres,
    /// downward from the walking surface: the top face, the bottom face (reversed normals) and the sides along
    /// the outer contour (the edges used only once).
    pub fn thicken_flat_gratings(&mut self, thick: f64) {
        for e in &mut self.elements {
            let t = e.ifc_type.to_lowercase();
            let is_grating = t.contains("grating") || e.props.iter().any(|p| &*p.value == "ACPPSTRUCTUREGRATING");
            if !is_grating || e.tris.is_empty() || e.tris.len() > 2000 {
                continue;
            }
            // the plane normal (from the largest triangle) and the flatness
            let n = e
                .tris
                .iter()
                .map(|t| (t[1] - t[0]).cross(t[2] - t[0]))
                .max_by(|a, b| a.length().total_cmp(&b.length()))
                .unwrap_or(DVec3::ZERO);
            if n.length() < 1e-12 {
                continue;
            }
            let mut n = n.normalize();
            let d0 = n.dot(e.tris[0][0]);
            let flat = e.tris.iter().all(|t| t.iter().all(|p| (n.dot(*p) - d0).abs() < 1e-3));
            if !flat {
                continue;
            }
            // the thickness goes down (the grating is walked on its top face); for vertical planes, either side
            if n.z < 0.0 {
                n = -n;
            }
            let off = -n * thick;
            let c0 = e.colors.first().copied().unwrap_or([160, 160, 160, 255]);
            // top face oriented upward (proxy graphics mix the orientations)
            let top: Vec<[DVec3; 3]> = std::mem::take(&mut e.tris).into_iter().map(|t| if (t[1] - t[0]).cross(t[2] - t[0]).dot(n) >= 0.0 { t } else { [t[0], t[2], t[1]] }).collect();
            let cols = std::mem::take(&mut e.colors);
            // the contour edges: pairs of vertices (rounded to 0.1 mm) used only once
            let key = |p: DVec3| ((p.x * 1e4).round() as i64, (p.y * 1e4).round() as i64, (p.z * 1e4).round() as i64);
            type EdgeCount = std::collections::HashMap<((i64, i64, i64), (i64, i64, i64)), (usize, DVec3, DVec3)>;
            let mut count: EdgeCount = std::collections::HashMap::new();
            for t in &top {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let (ka, kb) = (key(a), key(b));
                    let k2 = if ka < kb { (ka, kb) } else { (kb, ka) };
                    let ent = count.entry(k2).or_insert((0, a, b));
                    ent.0 += 1;
                }
            }
            let _ = (&cols, off);
            let edges: Vec<(DVec3, DVec3)> = count.into_values().filter(|v| v.0 == 1).map(|v| (v.1, v.2)).collect();
            // the dimensions from the Plant 3D database ("L x W x thickness", in drawing units)
            let size_hint = e.props.iter().find_map(|p| {
                let v: Vec<f64> = p.value.split(['x', 'X', '×']).map(|s| s.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
                (v.len() == 3 && v.iter().all(|x| *x > 0.0)).then(|| (v[0], v[1], v[2]))
            });
            let (tris, info) = grating_bars(&edges, n, thick, size_hint);
            if tris.is_empty() {
                continue;
            }
            e.colors = vec![c0; tris.len()];
            e.tris = tris;
            e.props.push(Prop { group: "Geometry".into(), name: "Grating".into(), value: info.into() });
        }
    }

    pub fn center(&self) -> DVec3 {
        let mut mn = DVec3::splat(f64::INFINITY);
        let mut mx = DVec3::splat(f64::NEG_INFINITY);
        for e in &self.elements {
            for t in &e.tris {
                for p in t {
                    mn = mn.min(*p);
                    mx = mx.max(*p);
                }
            }
        }
        // a drawing with only lines: their centre
        for s in self.lines.iter().flat_map(|l| l.segs.iter()) {
            for p in s {
                mn = mn.min(*p);
                mx = mx.max(*p);
            }
        }
        if mn.x > mx.x {
            DVec3::ZERO
        } else {
            // X/Y centred (large georeferencing coordinates), Z kept real for elevations
            let c = ((mn + mx) * 0.5).round();
            DVec3::new(c.x, c.y, if c.z.abs() > 5000.0 { c.z } else { 0.0 })
        }
    }
}

/// Closed box (12 triangles, facing outward) from a corner and three axes.
fn push_box(out: &mut Vec<[DVec3; 3]>, o: DVec3, ax: DVec3, ay: DVec3, az: DVec3) {
    let c = o + (ax + ay + az) * 0.5;
    let p = |i: u8| o + if i & 1 != 0 { ax } else { DVec3::ZERO } + if i & 2 != 0 { ay } else { DVec3::ZERO } + if i & 4 != 0 { az } else { DVec3::ZERO };
    for f in [[0u8, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]] {
        let (a, b, cc, d) = (p(f[0]), p(f[1]), p(f[2]), p(f[3]));
        let fc = (a + b + cc + d) * 0.25;
        let outward = (b - a).cross(cc - a).dot(fc - c) >= 0.0;
        if outward {
            out.push([a, b, cc]);
            out.push([a, cc, d]);
        } else {
            out.push([a, cc, b]);
            out.push([a, d, cc]);
        }
    }
}

/// Pressed grating as in Plant 3D: a frame along the contour, dense bearing bars across the short span (30 mm pitch,
/// 30 x 3 mm) and cross bars along the length (100 mm pitch, 6 x 6 mm), below the walking surface.
/// `edges` = the contour (in the grating plane), `n` = the upward normal, `h` = the bar height.
fn grating_bars(edges: &[(DVec3, DVec3)], n: DVec3, h_default: f64, size_hint: Option<(f64, f64, f64)>) -> (Vec<[DVec3; 3]>, String) {
    let mut h = h_default;
    let mut out = Vec::new();
    let Some(longest) = edges.iter().max_by(|a, b| (a.1 - a.0).length().total_cmp(&(b.1 - b.0).length())) else { return (out, String::new()) };
    let o = longest.0;
    let mut u = (longest.1 - longest.0).reject_from(n).normalize_or_zero();
    if u == DVec3::ZERO {
        return (out, String::new());
    }
    let mut v = n.cross(u);
    let to2 = |p: DVec3| ((p - o).dot(u), (p - o).dot(v));
    let e2: Vec<((f64, f64), (f64, f64))> = edges.iter().map(|(a, b)| (to2(*a), to2(*b))).collect();
    let (mut umin, mut umax, mut vmin, mut vmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for (a, b) in &e2 {
        for p in [a, b] {
            umin = umin.min(p.0);
            umax = umax.max(p.0);
            vmin = vmin.min(p.1);
            vmax = vmax.max(p.1);
        }
    }
    // the bearing bars cover the SHORT span: laid along the long side, with a 30 mm pitch
    let swap = (vmax - vmin) > (umax - umin);
    if swap {
        std::mem::swap(&mut u, &mut v);
    }
    let e2: Vec<((f64, f64), (f64, f64))> = if swap { e2.iter().map(|(a, b)| ((a.1, a.0), (b.1, b.0))).collect() } else { e2 };
    let (lo_u, hi_u, lo_v, hi_v) = if swap { (vmin, vmax, umin, umax) } else { (umin, umax, vmin, vmax) };
    let (lu, lv) = (hi_u - lo_u, hi_v - lo_v);
    if lu < 0.01 || lv < 0.01 {
        return (out, String::new());
    }
    // the real thickness: the drawing unit is deduced from L x W compared with the contour (inch, mm... - any)
    let mut from_db = false;
    if let Some((a, b, c)) = size_hint {
        let (big, small) = (a.max(b), a.min(b));
        let scale = lu.max(lv) / big;
        if (lu.min(lv) - small * scale).abs() <= 0.1 * lu.min(lv) + 0.01 {
            let t = c * scale;
            if (0.005..=0.2).contains(&t) {
                h = t;
                from_db = true;
            }
        }
    }
    // the contour interval on a line u = s (or v = s): intersections with the edges
    let span = |s: f64, along_v: bool| -> Option<(f64, f64)> {
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for (a, b) in &e2 {
            let (a_s, a_t, b_s, b_t) = if along_v { (a.0, a.1, b.0, b.1) } else { (a.1, a.0, b.1, b.0) };
            if (a_s - s) * (b_s - s) > 0.0 || (a_s - b_s).abs() < 1e-12 {
                continue;
            }
            let t = a_t + (b_t - a_t) * (s - a_s) / (b_s - a_s);
            lo = lo.min(t);
            hi = hi.max(t);
        }
        (hi > lo + 1e-3).then_some((lo, hi))
    };
    let pt = |s: f64, t: f64, along_v: bool| if along_v { o + u * s + v * t } else { o + u * t + v * s };
    let down = -n * h;
    // the bearing bar pitch: 30 mm (sparser only on very large gratings, so it stays light to display)
    let mut pitch = 0.03;
    while lu / pitch > 1500.0 {
        pitch *= 2.0;
    }
    let tb = 0.003;
    let nb = (lu / pitch).floor() as usize;
    let first = lo_u + (lu - nb as f64 * pitch) * 0.5;
    for i in 0..=nb {
        let s = first + i as f64 * pitch;
        if let Some((a, b)) = span(s, true) {
            let p0 = pt(s, a, true) - u * (tb * 0.5);
            push_box(&mut out, p0 + down, u * tb, v * (b - a), n * h);
        }
    }
    // cross bars (on top, 6 x 6 mm), 100 mm pitch
    let tc = 0.006;
    let mut cpitch = 0.1;
    while lv / cpitch > 300.0 {
        cpitch *= 2.0;
    }
    let nc = (lv / cpitch).floor() as usize;
    let firstc = lo_v + (lv - nc as f64 * cpitch) * 0.5;
    for i in 0..=nc {
        let s = firstc + i as f64 * cpitch;
        if let Some((a, b)) = span(s, false) {
            let p0 = pt(s, a, false) - v * (tc * 0.5);
            push_box(&mut out, p0 - n * tc, u * (b - a), v * tc, n * tc);
        }
    }
    // the frame (edge bar) along the whole contour
    for (a, b) in edges {
        let d = (*b - *a).reject_from(n);
        let len = d.length();
        if len < 1e-4 {
            continue;
        }
        let dir = d / len;
        let side = n.cross(dir) * 0.005;
        push_box(&mut out, *a - side * 0.5 + down, d, side, n * h);
    }
    let info = format!(
        "{:.0} x {:.0} mm, bearing bars {:.0} x {:.0} mm at {:.0} mm, cross bars every {:.0} mm ({})",
        lv.max(lu) * 1000.0,
        lv.min(lu) * 1000.0,
        h * 1000.0,
        tb * 1000.0,
        pitch * 1000.0,
        cpitch * 1000.0,
        if from_db { "thickness from the Plant 3D project; bars drawn" } else { "standard thickness; the drawing stores only the outline" }
    );
    (out, info)
}

#[derive(Clone)]
pub struct Element {
    pub name: String,
    pub ifc_type: String,
    pub guid: String,
    pub storey: String,
    pub props: Vec<Prop>,
    pub tri_start: u32,
    pub tri_count: u32,
    pub aabb: Aabb,
    pub default_hidden: bool,
    pub bvh: Bvh,
}

pub struct Model {
    pub name: String,
    pub path: String,
    pub elements: Vec<Element>,
    /// 3 vertices per triangle
    pub pos: Vec<Vec3>,
    pub tri_color: Vec<[u8; 4]>,
    pub aabb: Aabb,
    pub info: Vec<(String, String)>,
    pub warnings: Vec<String>,
    /// point cloud (E57): the points of the scans, in local coordinates
    pub cloud: Option<std::sync::Arc<PointCloud>>,
    /// the lines and texts of a drawing (DWG / DXF), in local coordinates
    pub lines: Option<std::sync::Arc<LineSet>>,
    /// where the model's centre was in its file when it was placed at the project origin (another coordinate system)
    pub placement_offset: Option<DVec3>,
}

/// The points of a cloud, randomly shuffled within each scan (density = the first N% of the scan).
pub struct PointCloud {
    pub pos: Vec<Vec3>,
    pub col: Vec<[u8; 4]>,
    /// (element index, first point, number of points)
    pub scans: Vec<(u32, u32, u32)>,
}

impl Model {
    /// Full copy (geometry included) - only when the model is also used elsewhere and must be modified.
    pub fn clone_model(&self) -> Model {
        Model { name: self.name.clone(), path: self.path.clone(), elements: self.elements.clone(), pos: self.pos.clone(), tri_color: self.tri_color.clone(), aabb: self.aabb, info: self.info.clone(), warnings: self.warnings.clone(), cloud: self.cloud.clone(), lines: self.lines.clone(), placement_offset: self.placement_offset }
    }

    /// A few elements far from the rest of the model (stray geometry that stretches the whole model): fewer than a
    /// quarter of them, farther than 1 km and 10x the 75th percentile distance from the median centre.
    /// Returns (how many, the farthest in metres).
    pub fn stray_elements(&self) -> Option<(usize, f64)> {
        let centres: Vec<Vec3> = self.elements.iter().filter(|e| e.tri_count > 0).map(|e| e.aabb.center()).collect();
        stray_from_centres(&centres)
    }
}

impl Model {
    pub fn from_raw(raw: RawModel, name: String, path: String, origin: DVec3) -> Model {
        use rayon::prelude::*;
        // The positions are written straight into their place in `pos` (each element gets its own slice, filled in
        // parallel together with its BVH): no second copy of every vertex, which on a model with 30 million
        // triangles was 1.2 GB more at the peak.
        let counts: Vec<usize> = raw.elements.iter().map(|e| e.tris.len()).collect();
        let ntri: usize = counts.iter().sum();
        let mut pos = vec![Vec3::ZERO; ntri * 3];
        let mut slices: Vec<&mut [Vec3]> = Vec::with_capacity(counts.len());
        let mut rest = pos.as_mut_slice();
        for n in &counts {
            let (head, tail) = rest.split_at_mut(n * 3);
            slices.push(head);
            rest = tail;
        }
        let parts: Vec<(RawElement, Aabb, Bvh)> = raw
            .elements
            .into_par_iter()
            .zip(slices.into_par_iter())
            .map(|(mut e, out)| {
                let mut bb = Aabb::EMPTY;
                for (slot, v) in out.iter_mut().zip(e.tris.iter().flatten()) {
                    let l = (*v - origin).as_vec3();
                    bb.grow(l);
                    *slot = l;
                }
                e.tris = Vec::new();
                dedupe_props(&mut e.props);
                let bvh = Bvh::build(out);
                (e, bb, bvh)
            })
            .collect();
        let mut tri_color = Vec::with_capacity(ntri);
        let mut elements = Vec::with_capacity(parts.len());
        let mut aabb = Aabb::EMPTY;
        let mut start = 0u32;
        for ((e, bb, bvh), count) in parts.into_iter().zip(counts) {
            for i in 0..count {
                tri_color.push(e.colors.get(i).copied().unwrap_or([200, 200, 200, 255]));
            }
            if bb.is_valid() {
                aabb.union(&bb);
            }
            elements.push(Element {
                name: e.name,
                ifc_type: e.ifc_type,
                guid: e.guid,
                storey: e.storey,
                props: e.props,
                tri_start: start,
                tri_count: count as u32,
                aabb: bb,
                default_hidden: e.default_hidden,
                bvh,
            });
            start += count as u32;
        }
        // the lines and texts of a drawing: local coordinates, and the boxes of the elements they belong to
        let lines = raw.lines.map(|l| {
            let pos: Vec<Vec3> = l.segs.iter().flat_map(|s| [(s[0] - origin).as_vec3(), (s[1] - origin).as_vec3()]).collect();
            for &(ei, first, n) in &l.groups {
                let mut bb = Aabb::EMPTY;
                for p in pos.get(first as usize * 2..(first + n) as usize * 2).unwrap_or(&[]) {
                    bb.grow(*p);
                }
                if let (Some(e), true) = (elements.get_mut(ei as usize), bb.is_valid()) {
                    let e: &mut Element = e;
                    if e.aabb.is_valid() {
                        e.aabb.union(&bb);
                    } else {
                        e.aabb = bb;
                    }
                    aabb.union(&bb);
                }
            }
            let texts = l.texts.into_iter().map(|t| Text3 { pos: (t.pos - origin).as_vec3(), height: t.height as f32, rot: t.rot as f32, text: t.text, elem: t.elem, col: t.col }).collect();
            std::sync::Arc::new(LineSet { pos, col: l.col, groups: l.groups, texts })
        });
        Model { name, path, elements, pos, tri_color, aabb, info: raw.info, warnings: raw.warnings, cloud: None, lines, placement_offset: None }
    }

    /// Attaches the points of a read cloud (E57): local coordinates relative to `origin`, the boxes of the scans and of the model.
    pub fn attach_cloud(&mut self, c: crate::e57::RawCloud, origin: DVec3) {
        let shift = (c.base - origin).as_vec3();
        let pos: Vec<Vec3> = c.pos.iter().map(|p| Vec3::from_array(*p) + shift).collect();
        for &(ei, start, n) in &c.scans {
            let mut bb = Aabb::EMPTY;
            for p in &pos[start as usize..(start + n) as usize] {
                bb.grow(*p);
            }
            if bb.is_valid() {
                if let Some(e) = self.elements.get_mut(ei as usize) {
                    e.aabb = bb;
                }
                self.aabb.union(&bb);
            }
        }
        self.cloud = Some(std::sync::Arc::new(PointCloud { pos, col: c.col, scans: c.scans }));
    }

    /// What changed between two versions of an element: a fingerprint of its geometry (the vertices to the millimetre)
    /// and of its properties. Equal fingerprints = the element is the same in both versions.
    pub fn element_fingerprint(&self, e: &Element) -> (u64, u64) {
        const FNV: u64 = 0x0000_0100_0000_01b3;
        let mut g: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, v: u64| {
            *h ^= v;
            *h = h.wrapping_mul(FNV);
        };
        feed(&mut g, e.tri_count as u64);
        for v in self.tris(e) {
            for c in v.to_array() {
                feed(&mut g, (c * 1000.0).round() as i64 as u64);
            }
        }
        let mut p: u64 = 0xcbf2_9ce4_8422_2325;
        for pr in &e.props {
            for b in pr.group.bytes().chain([0u8]).chain(pr.name.bytes()).chain([0u8]).chain(pr.value.bytes()).chain([1u8]) {
                feed(&mut p, b as u64);
            }
        }
        (g, p)
    }

    pub fn tris(&self, e: &Element) -> &[Vec3] {
        &self.pos[e.tri_start as usize * 3..(e.tri_start + e.tri_count) as usize * 3]
    }

    /// Copy of the model with a transform (local coordinates) and per-element offsets applied.
    /// Non-destructive transform: a global matrix + per-element translations and scales
    /// (SketchUp style). The scale is applied around the centre of the element's AABB.
    pub fn transformed(&self, m: glam::Mat4, offsets: &std::collections::HashMap<u32, Vec3>, scales: &std::collections::HashMap<u32, Vec3>) -> Model {
        use rayon::prelude::*;
        let parts: Vec<(Vec<Vec3>, Aabb, Bvh)> = self
            .elements
            .par_iter()
            .enumerate()
            .map(|(i, e)| {
                let ei = i as u32;
                let off = offsets.get(&ei).copied().unwrap_or(Vec3::ZERO);
                let sc = scales.get(&ei).copied().unwrap_or(Vec3::ONE);
                let pivot = if sc == Vec3::ONE { Vec3::ZERO } else { e.aabb.center() };
                let mut bb = Aabb::EMPTY;
                let p: Vec<Vec3> = self
                    .tris(e)
                    .iter()
                    .map(|v| {
                        // scale around the pivot, then the global matrix and the translation
                        let sv = if sc == Vec3::ONE { *v } else { pivot + (*v - pivot) * sc };
                        let q = m.transform_point3(sv) + off;
                        bb.grow(q);
                        q
                    })
                    .collect();
                let bvh = Bvh::build(&p);
                (p, bb, bvh)
            })
            .collect();
        let mut pos = Vec::with_capacity(self.pos.len());
        let mut elements = Vec::with_capacity(self.elements.len());
        let mut aabb = Aabb::EMPTY;
        for (e, (p, bb, bvh)) in self.elements.iter().zip(parts) {
            pos.extend_from_slice(&p);
            if bb.is_valid() {
                aabb.union(&bb);
            }
            let mut ne = e.clone();
            ne.aabb = bb;
            ne.bvh = bvh;
            elements.push(ne);
        }
        let cloud = self.cloud.as_ref().map(|c| {
            let mut pos = c.pos.clone();
            for &(ei, start, n) in &c.scans {
                let off = offsets.get(&ei).copied().unwrap_or(Vec3::ZERO);
                let mut bb = Aabb::EMPTY;
                for p in &mut pos[start as usize..(start + n) as usize] {
                    *p = m.transform_point3(*p) + off;
                    bb.grow(*p);
                }
                if bb.is_valid() {
                    if let Some(e) = elements.get_mut(ei as usize) {
                        e.aabb = bb;
                    }
                    aabb.union(&bb);
                }
            }
            std::sync::Arc::new(PointCloud { pos, col: c.col.clone(), scans: c.scans.clone() })
        });
        // the lines and texts of a drawing move with the model (and with their element's offset)
        let lines = self.lines.as_ref().map(|l| {
            let mut pos = l.pos.clone();
            for &(ei, first, n) in &l.groups {
                let off = offsets.get(&ei).copied().unwrap_or(Vec3::ZERO);
                for p in pos.get_mut(first as usize * 2..(first + n) as usize * 2).unwrap_or(&mut []) {
                    *p = m.transform_point3(*p) + off;
                }
            }
            let texts = l.texts.iter().map(|t| Text3 { pos: m.transform_point3(t.pos) + offsets.get(&t.elem).copied().unwrap_or(Vec3::ZERO), ..t.clone() }).collect();
            std::sync::Arc::new(LineSet { pos, col: l.col.clone(), groups: l.groups.clone(), texts })
        });
        Model { lines, name: self.name.clone(), path: self.path.clone(), elements, pos, tri_color: self.tri_color.clone(), aabb, info: self.info.clone(), warnings: self.warnings.clone(), cloud, placement_offset: self.placement_offset }
    }

    pub fn tri_total(&self) -> usize {
        self.pos.len() / 3
    }
}

// ---------------------------------------------------------------- BVH

#[derive(Clone)]
pub struct BvhNode {
    pub bb: Aabb,
    /// leaf: (start, count) in `order`; internal node: (left, right) with count == 0
    pub a: u32,
    pub b: u32,
    pub leaf: bool,
}

#[derive(Clone, Default)]
pub struct Bvh {
    pub nodes: Vec<BvhNode>,
    /// triangle indices (local to the element)
    pub order: Vec<u32>,
}

impl Bvh {
    pub fn build(tris: &[Vec3]) -> Bvh {
        let n = tris.len() / 3;
        let mut bvh = Bvh { nodes: Vec::new(), order: (0..n as u32).collect() };
        if n == 0 {
            return bvh;
        }
        let cent: Vec<Vec3> = (0..n).map(|i| (tris[i * 3] + tris[i * 3 + 1] + tris[i * 3 + 2]) / 3.0).collect();
        let mut order = std::mem::take(&mut bvh.order);
        bvh.build_rec(tris, &cent, &mut order, 0, n);
        bvh.order = order;
        bvh
    }

    fn build_rec(&mut self, tris: &[Vec3], cent: &[Vec3], order: &mut [u32], start: usize, end: usize) -> u32 {
        let mut bb = Aabb::EMPTY;
        let mut cb = Aabb::EMPTY;
        for &t in &order[start..end] {
            let t = t as usize;
            bb.grow(tris[t * 3]);
            bb.grow(tris[t * 3 + 1]);
            bb.grow(tris[t * 3 + 2]);
            cb.grow(cent[t]);
        }
        let idx = self.nodes.len() as u32;
        self.nodes.push(BvhNode { bb, a: start as u32, b: (end - start) as u32, leaf: true });
        if end - start <= 4 {
            return idx;
        }
        let s = cb.size();
        let axis = if s.x >= s.y && s.x >= s.z {
            0
        } else if s.y >= s.z {
            1
        } else {
            2
        };
        if s[axis] <= 1e-7 {
            return idx;
        }
        let mid = (start + end) / 2;
        order[start..end].select_nth_unstable_by(mid - start, |a, b| {
            cent[*a as usize][axis].total_cmp(&cent[*b as usize][axis])
        });
        let l = self.build_rec(tris, cent, order, start, mid);
        let r = self.build_rec(tris, cent, order, mid, end);
        let nd = &mut self.nodes[idx as usize];
        nd.leaf = false;
        nd.a = l;
        nd.b = r;
        idx
    }

    /// The nearest ray-triangle intersection. `accept` filters the points (e.g. section plane).
    pub fn raycast(&self, tris: &[Vec3], o: Vec3, d: Vec3, mut tmax: f32, accept: &dyn Fn(Vec3) -> bool) -> Option<(f32, u32)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut best = None;
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let nd = &self.nodes[ni as usize];
            if !nd.bb.ray(o, inv, tmax) {
                continue;
            }
            if nd.leaf {
                for &t in &self.order[nd.a as usize..(nd.a + nd.b) as usize] {
                    let i = t as usize * 3;
                    if let Some(tt) = ray_tri(o, d, tris[i], tris[i + 1], tris[i + 2]) {
                        if tt < tmax && accept(o + d * tt) {
                            tmax = tt;
                            best = Some((tt, t));
                        }
                    }
                }
            } else {
                stack.push(nd.a);
                stack.push(nd.b);
            }
        }
        best
    }
}

impl Bvh {
    /// The distance from point `p` to the nearest surface (triangle) of the element; the search
    /// stops at `max_d` (returns `max_d` if nothing is closer).
    pub fn nearest(&self, tris: &[Vec3], p: Vec3, max_d: f32) -> f32 {
        let mut best = max_d;
        if self.nodes.is_empty() {
            return best;
        }
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let nd = &self.nodes[ni as usize];
            // point - box distance
            let q = p.clamp(nd.bb.min, nd.bb.max);
            if (q - p).length() >= best {
                continue;
            }
            if nd.leaf {
                for &t in &self.order[nd.a as usize..(nd.a + nd.b) as usize] {
                    let i = t as usize * 3;
                    let d = point_tri_dist(p, tris[i], tris[i + 1], tris[i + 2]);
                    if d < best {
                        best = d;
                    }
                }
            } else {
                stack.push(nd.a);
                stack.push(nd.b);
            }
        }
        best
    }
}

/// Point - triangle distance (the closest point, Ericson "Real-Time Collision Detection" 5.1.5).
pub fn point_tri_dist(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.length();
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return bp.length();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (p - (a + ab * v)).length();
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return cp.length();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (p - (a + ac * w)).length();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (p - (b + (c - b) * w)).length();
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    (p - (a + ab * v + ac * w)).length()
}

pub fn ray_tri(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    if t > 1e-5 {
        Some(t)
    } else {
        None
    }
}

/// Duplicate properties in the same group, with the same name written differently and the same value
/// ("Actuator Height" / "ActuatorHeight" / "actuator_height" - Plant 3D, COM + Plant data): one remains,
/// with the most readable name (with spaces).
pub fn dedupe_props(props: &mut Vec<Prop>) {
    fn hash(p: &Prop) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        p.group.hash(&mut h);
        prop_name_key(&p.name).for_each(|c| c.hash(&mut h));
        0xffu8.hash(&mut h);
        p.value.trim().hash(&mut h);
        h.finish()
    }
    dedupe_props_by(props, hash)
}

fn prop_name_key(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase())
}

/// `dedupe_props` with the hash given, so the test can make every hash collide.
fn dedupe_props_by(props: &mut Vec<Prop>, hash: fn(&Prop) -> u64) {
    // the key: group, name without spaces / punctuation in lower case, trimmed value. Compared in place and the
    // list compacted in place: a key of three new strings per property and a new list per element took most of
    // the 99 % step on a model with 40 M properties (and nearly none of them are duplicates)
    fn same(a: &Prop, b: &Prop) -> bool {
        a.group == b.group && a.value.trim() == b.value.trim() && prop_name_key(&a.name).eq(prop_name_key(&b.name))
    }
    let n = props.len();
    if n < 2 {
        return;
    }
    // a short list is searched directly (no map to allocate); a long one through the hashes
    let mut seen: Option<std::collections::HashMap<u64, usize>> = (n > 48).then(|| std::collections::HashMap::with_capacity(n));
    // props[..kept] are the ones kept so far, in their order
    let mut kept = 0;
    for r in 0..n {
        let h = seen.as_ref().map(|_| hash(&props[r]));
        let found = match (&seen, h) {
            (Some(m), Some(h)) => match m.get(&h) {
                Some(&i) if same(&props[i], &props[r]) => Some(i),
                // two different keys with the same hash: look through the kept ones
                Some(_) => (0..kept).find(|&i| same(&props[i], &props[r])),
                None => None,
            },
            _ => (0..kept).find(|&i| same(&props[i], &props[r])),
        };
        match found {
            Some(i) => {
                // we keep the name with spaces (easier to read)
                if props[r].name.contains(' ') && !props[i].name.contains(' ') {
                    props[i].name = std::mem::take(&mut props[r].name);
                }
            }
            None => {
                if let (Some(m), Some(h)) = (seen.as_mut(), h) {
                    m.entry(h).or_insert(kept);
                }
                props.swap(kept, r);
                kept += 1;
            }
        }
    }
    props.truncate(kept);
}

/// See `Model::stray_elements`; separate for the test (no Model needed).
fn stray_from_centres(c: &[Vec3]) -> Option<(usize, f64)> {
    if c.len() < 8 {
        return None;
    }
    let median = |axis: fn(Vec3) -> f32| {
        let mut v: Vec<f32> = c.iter().map(|p| axis(*p)).collect();
        let mid = v.len() / 2;
        *v.select_nth_unstable_by(mid, f32::total_cmp).1
    };
    let med = Vec3::new(median(|p| p.x), median(|p| p.y), median(|p| p.z));
    let mut d: Vec<f32> = c.iter().map(|p| p.distance(med)).collect();
    let n = d.len();
    let i75 = ((n as f32 * 0.75) as usize).min(n - 1);
    let p75 = *d.select_nth_unstable_by(i75, f32::total_cmp).1;
    let limit = 1000.0f32.max(p75 * 10.0);
    let far: Vec<f32> = d.iter().copied().filter(|x| *x > limit).collect();
    if far.is_empty() || far.len() * 4 >= n {
        return None;
    }
    Some((far.len(), *far.iter().max_by(|a, b| a.total_cmp(b)).unwrap() as f64))
}

#[cfg(test)]
mod dedupe_tests {
    use super::*;
    #[test]
    fn near_duplicate_properties_are_merged() {
        let p = |g: &str, n: &str, v: &str| Prop { group: g.into(), name: n.into(), value: v.into() };
        let mut v = vec![p("Plant 3D", "ActuatorHeight", "15"), p("Plant 3D", "Actuator Height", "15"), p("Plant 3D", "Actuator Width", "8"), p("Other", "ActuatorHeight", "15"), p("Plant 3D", "actuator_height", "16")];
        dedupe_props(&mut v);
        let names: Vec<String> = v.iter().map(|x| format!("{}|{}={}", x.group, x.name, x.value)).collect();
        assert_eq!(names, vec!["Plant 3D|Actuator Height=15", "Plant 3D|Actuator Width=8", "Other|ActuatorHeight=15", "Plant 3D|actuator_height=16"]);
        // the value is compared trimmed, the first one is kept
        let mut v = vec![p("G", "Length", "2.5 m"), p("G", "length", " 2.5 m "), p("G", "Length", "3 m")];
        dedupe_props(&mut v);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].value, "2.5 m".into());
        // a long list goes through the hashes: the same result
        let mut v: Vec<Prop> = (0..200).map(|i| p("G", &format!("Name{}", i % 100), &(i % 100).to_string())).collect();
        v.push(p("G", "name 7", "7"));
        dedupe_props(&mut v);
        assert_eq!(v.len(), 100);
        assert_eq!(&*v[7].name, "name 7");
        assert!(v.iter().enumerate().all(|(i, x)| *x.value == *i.to_string().to_string()), "the order is kept");
        // every hash the same: different properties are not merged, real duplicates still are
        let mut w: Vec<Prop> = (0..200).map(|i| p("G", &format!("Name{}", i % 100), &(i % 100).to_string())).collect();
        w.push(p("G", "name 7", "7"));
        dedupe_props_by(&mut w, |_| 0);
        assert_eq!(w.len(), 100);
        assert_eq!(&*w[7].name, "name 7");
        assert!(w.iter().enumerate().all(|(i, x)| *x.value == *i.to_string().to_string()));
    }
}

#[cfg(test)]
mod stray_tests {
    use super::*;

    #[test]
    fn a_few_elements_far_from_the_building_are_stray() {
        // a 100 m building (spread on both axes) with 31 elements 2 km away
        let mut c: Vec<Vec3> = (0..200).map(|i| Vec3::new((i % 20) as f32 * 5.0, (i / 20) as f32 * 5.0, 0.0)).collect();
        c.extend((0..31).map(|i| Vec3::new(2000.0 + i as f32, 2000.0, 0.0)));
        let (n, far) = stray_from_centres(&c).expect("stray elements found");
        assert_eq!(n, 31);
        assert!(far > 2000.0);
    }

    #[test]
    fn a_long_site_is_not_stray() {
        // 3 km of buildings: the 75th percentile is large, so nothing counts as stray
        let c: Vec<Vec3> = (0..200).map(|i| Vec3::new(i as f32 * 15.0, 0.0, 0.0)).collect();
        assert_eq!(stray_from_centres(&c), None);
        // a clean model too
        let c: Vec<Vec3> = (0..50).map(|i| Vec3::new(i as f32, 0.0, 0.0)).collect();
        assert_eq!(stray_from_centres(&c), None);
    }
}

#[cfg(test)]
mod from_raw_tests {
    use super::*;

    fn el(name: &str, tris: Vec<[DVec3; 3]>, colors: Vec<[u8; 4]>) -> RawElement {
        RawElement { name: name.into(), ifc_type: "T".into(), guid: String::new(), storey: String::new(), props: Vec::new(), tris, colors, default_hidden: false }
    }

    /// each element gets its own range of `pos` / `tri_color`, in order, also when one in the middle has no triangles
    #[test]
    fn elements_keep_their_own_triangles_and_colours() {
        let t = |x: f64| [DVec3::new(x, 0.0, 0.0), DVec3::new(x + 1.0, 0.0, 0.0), DVec3::new(x, 1.0, 0.0)];
        let red = [255, 0, 0, 255];
        let raw = RawModel {
            elements: vec![el("a", vec![t(0.0), t(10.0)], vec![red, red]), el("empty", Vec::new(), Vec::new()), el("b", vec![t(100.0)], Vec::new())],
            info: Vec::new(),
            warnings: Vec::new(),
            lines: None,
        };
        let m = Model::from_raw(raw, "m".into(), "m".into(), DVec3::new(1000.0, 0.0, 0.0));
        let range = |i: usize| (m.elements[i].tri_start, m.elements[i].tri_count);
        assert_eq!((range(0), range(1), range(2)), ((0, 2), (2, 0), (2, 1)));
        assert_eq!(m.pos.len(), 9);
        // the origin is taken away: 0 m -> -1000, 10 m -> -990, 100 m -> -900
        assert_eq!((m.pos[0].x, m.pos[3].x, m.pos[6].x), (-1000.0, -990.0, -900.0));
        assert_eq!(m.tri_color, vec![red, red, [200, 200, 200, 255]], "a missing colour is grey");
        assert!(!m.elements[1].aabb.is_valid() && m.elements[2].aabb.is_valid());
    }
}

#[cfg(test)]
mod shared_text_tests {
    use super::*;

    #[test]
    fn a_property_takes_24_bytes() {
        assert_eq!(std::mem::size_of::<Prop>(), 24);
    }

    #[test]
    fn the_same_text_is_one_allocation_and_the_list_stays_small() {
        let a = shared_text("Pset_WallCommon");
        let b = shared_text("Pset_WallCommon");
        assert!(Txt::ptr_eq(&a, &b), "the same text is shared");
        assert!(!Txt::ptr_eq(&a, &shared_text("Pset_SlabCommon")));
        assert_eq!(&*a, "Pset_WallCommon");
        // a file with a new name on every property: the list starts again, the texts stay right
        for i in 0..50_000 {
            assert_eq!(&*shared_text(&format!("name {i}")), format!("name {i}"));
        }
        let count = TEXTS.with(|c| c.borrow().len());
        assert!(count <= 20_000, "{count}");
        assert_eq!(&*shared_text("Pset_WallCommon"), "Pset_WallCommon");
    }
}
