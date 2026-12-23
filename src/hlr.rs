//! Visible / hidden lines (Hidden Line Removal) for the 2D drawing from the section box,
//! like the drawing views in Inventor: the real edges of the shape (not the diagonals of the triangle
//! mesh), the visible ones with a solid line, the covered ones with a dashed line.
//!
//! Method: (1) characteristic edges per element - free edges, edges where the neighbouring faces form
//! an angle > `CREASE_DEG` and silhouettes (one face towards the viewer, the other not); (2) orthographic
//! depth buffer on the box face, rasterised from the triangles beyond the cut plane; (3) each
//! edge is sampled on the buffer and split into visible / hidden pieces.
use glam::Vec3;
use std::collections::HashMap;

/// the minimum angle between neighbouring faces for a drawn edge (below it, the surface is "smooth")
pub const CREASE_DEG: f32 = 28.0;

#[derive(Clone, Copy, Debug)]
pub struct HlrView {
    /// view axis (0 = X, 1 = Y, 2 = Z)
    pub axis: usize,
    /// the position of the cut plane on the axis
    pub plane: f32,
    /// +1: what is "behind" the plane has a larger coordinate; -1: smaller
    pub sign: f32,
    /// the drawn area (the section box or the scene)
    pub bmin: Vec3,
    pub bmax: Vec3,
    /// the depth buffer resolution on the long side (pixels)
    pub res: usize,
}

impl HlrView {
    fn uv(&self, p: Vec3) -> (f32, f32) {
        match self.axis {
            0 => (p.y, p.z),
            1 => (p.x, p.z),
            _ => (p.x, p.y),
        }
    }
    fn uv_range(&self) -> ((f32, f32), (f32, f32)) {
        (self.uv(self.bmin), self.uv(self.bmax))
    }
    /// the depth from the cut plane, in the view direction (>= 0 = beyond the plane)
    fn depth(&self, p: Vec3) -> f32 {
        self.sign * (p[self.axis] - self.plane)
    }
    fn far(&self) -> f32 {
        let f = if self.sign > 0.0 { self.bmax[self.axis] } else { self.bmin[self.axis] };
        self.depth(Vec3::splat(f)).max(0.0) + 1e-3
    }
    fn view_dir(&self) -> Vec3 {
        let mut v = Vec3::ZERO;
        v[self.axis] = self.sign;
        v
    }
}

struct ZBuf {
    w: usize,
    h: usize,
    u0: f32,
    v0: f32,
    cell: f32,
    z: Vec<f32>,
}

impl ZBuf {
    fn new(view: &HlrView) -> Self {
        let ((u0, v0), (u1, v1)) = view.uv_range();
        let (du, dv) = ((u1 - u0).max(1e-3), (v1 - v0).max(1e-3));
        let cell = du.max(dv) / view.res.max(64) as f32;
        let w = ((du / cell).ceil() as usize + 1).min(8192);
        let h = ((dv / cell).ceil() as usize + 1).min(8192);
        ZBuf { w, h, u0, v0, cell, z: vec![f32::INFINITY; w * h] }
    }
    fn raster(&mut self, view: &HlrView, t: [Vec3; 3]) {
        let far = view.far();
        let p: Vec<(f32, f32, f32)> = t
            .iter()
            .map(|q| {
                let (u, v) = view.uv(*q);
                ((u - self.u0) / self.cell, (v - self.v0) / self.cell, view.depth(*q))
            })
            .collect();
        // fully in front of the plane or beyond the area: covers nothing
        if p.iter().all(|q| q.2 < 0.0) || p.iter().all(|q| q.2 > far) {
            return;
        }
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
        if area.abs() < 1e-6 {
            return; // seen edge-on
        }
        let x0 = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let x1 = (p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil() as isize).min(self.w as isize - 1);
        let y0 = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let y1 = (p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil() as isize).min(self.h as isize - 1);
        if x1 < 0 || y1 < 0 {
            return;
        }
        let inv = 1.0 / area;
        for y in y0..=y1 as usize {
            let py = y as f32 + 0.5;
            for x in x0..=x1 as usize {
                let px = x as f32 + 0.5;
                let w0 = ((p[1].0 - px) * (p[2].1 - py) - (p[2].0 - px) * (p[1].1 - py)) * inv;
                let w1 = ((p[2].0 - px) * (p[0].1 - py) - (p[0].0 - px) * (p[2].1 - py)) * inv;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let d = w0 * p[0].2 + w1 * p[1].2 + w2 * p[2].2;
                // the part in front of the plane is cut away (section); what is beyond the area does not matter
                if !(0.0..=far).contains(&d) {
                    continue;
                }
                let k = y * self.w + x;
                if d < self.z[k] {
                    self.z[k] = d;
                }
            }
        }
    }
    /// the minimum depth around the point (3x3), so that the edges on the face borders do not flicker
    fn at(&self, u: f32, v: f32) -> f32 {
        let x = ((u - self.u0) / self.cell) as isize;
        let y = ((v - self.v0) / self.cell) as isize;
        let mut best = f32::NEG_INFINITY;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (xx, yy) = (x + dx, y + dy);
                if xx >= 0 && yy >= 0 && (xx as usize) < self.w && (yy as usize) < self.h {
                    best = best.max(self.z[yy as usize * self.w + xx as usize]);
                }
            }
        }
        // the maximum of the neighbours: an edge is hidden only if the WHOLE neighbourhood is closer to the viewer
        best
    }
}

/// The characteristic edges of a mesh (triangles of a single element).
pub fn feature_edges(tris: &[[Vec3; 3]], view_dir: Vec3) -> Vec<(Vec3, Vec3)> {
    let key = |p: Vec3| [(p.x * 2000.0).round() as i32, (p.y * 2000.0).round() as i32, (p.z * 2000.0).round() as i32];
    // edge -> (ends, normal of the first face, normal of the second, number of faces)
    type EdgeMap = HashMap<([i32; 3], [i32; 3]), (Vec3, Vec3, Vec3, Option<Vec3>, u32)>;
    let mut map: EdgeMap = HashMap::new();
    for t in tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        if n.length_squared() < 1e-14 {
            continue;
        }
        let n = n.normalize();
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (ka, kb) = (key(a), key(b));
            if ka == kb {
                continue;
            }
            let k = if ka < kb { (ka, kb) } else { (kb, ka) };
            map.entry(k)
                .and_modify(|e| {
                    if e.3.is_none() {
                        e.3 = Some(n);
                    }
                    e.4 += 1;
                })
                .or_insert((a, b, n, None, 1));
        }
    }
    let cos_crease = CREASE_DEG.to_radians().cos();
    // edge (angle between faces) or silhouette (one face towards the viewer, the other not)
    let drawn = |n1: Vec3, n2: Vec3| n1.dot(n2) < cos_crease || (n1.dot(view_dir) * n2.dot(view_dir)) < -1e-6;
    let mut out = Vec::new();
    let mut free: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    for (_, (a, b, n1, n2, count)) in map {
        match (count, n2) {
            (1, _) => free.push((a, b, n1)),
            (_, Some(n2)) if drawn(n1, n2) => out.push((a, b)),
            _ => {}
        }
    }
    // An edge with a single face is free - or it only looks so: where a wall is cut for a door, a long edge on one side
    // meets several short ones on the other. Split at the corners which lie on it, the pieces find their other face.
    type Pieces = HashMap<([i32; 3], [i32; 3]), (Vec3, Vec3, Vec3, Option<Vec3>)>;
    let mut pieces: Pieces = HashMap::new();
    for (a, b, n) in split_at_corners(&free) {
        let (ka, kb) = (key(a), key(b));
        if ka == kb {
            continue;
        }
        let k = if ka < kb { (ka, kb) } else { (kb, ka) };
        pieces.entry(k).and_modify(|e| e.3 = e.3.or(Some(n))).or_insert((a, b, n, None));
    }
    out.extend(pieces.into_values().filter(|(_, _, n1, n2)| n2.is_none_or(|n2| drawn(*n1, n2))).map(|(a, b, _, _)| (a, b)));
    out
}

/// Cuts each edge at the ends of the other edges which lie on it (within 0.5 mm).
fn split_at_corners(edges: &[(Vec3, Vec3, Vec3)]) -> Vec<(Vec3, Vec3, Vec3)> {
    const TOL: f32 = 5e-4;
    /// a longer walk than this means a bad cell size: the edge stays whole
    const MAX_STEPS: f32 = 4096.0;
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (a, b, _) in edges {
        lo = lo.min(*a).min(*b);
        hi = hi.max(*a).max(*b);
    }
    if edges.is_empty() || !lo.is_finite() || !hi.is_finite() {
        return edges.to_vec();
    }
    // the corners in a grid of cells: an edge looks only at the cells it goes through
    let cell = ((hi - lo).max_element() / 256.0).max(0.02);
    let cell_of = |p: Vec3| ((p - lo) / cell).floor().as_ivec3();
    let mut corners: HashMap<glam::IVec3, Vec<Vec3>> = HashMap::new();
    let mut seen: std::collections::HashSet<[i32; 3]> = Default::default();
    for p in edges.iter().flat_map(|e| [e.0, e.1]) {
        if seen.insert([(p.x * 2000.0).round() as i32, (p.y * 2000.0).round() as i32, (p.z * 2000.0).round() as i32]) {
            corners.entry(cell_of(p)).or_default().push(p);
        }
    }
    let mut out = Vec::with_capacity(edges.len());
    let mut cells: Vec<glam::IVec3> = Vec::new();
    for &(a, b, n) in edges {
        let (d, len) = (b - a, (b - a).length());
        let steps = (len / cell).ceil().max(1.0);
        if steps > MAX_STEPS || len <= 2.0 * TOL {
            out.push((a, b, n));
            continue;
        }
        cells.clear();
        for i in 0..steps as usize {
            let (p, q) = (a + d * (i as f32 / steps), a + d * ((i + 1) as f32 / steps));
            let (c0, c1) = (cell_of(p.min(q) - TOL), cell_of(p.max(q) + TOL));
            for x in c0.x..=c1.x {
                for y in c0.y..=c1.y {
                    for z in c0.z..=c1.z {
                        cells.push(glam::IVec3::new(x, y, z));
                    }
                }
            }
        }
        cells.sort_unstable_by_key(|c| c.to_array());
        cells.dedup();
        let mut cuts: Vec<(f32, Vec3)> = Vec::new();
        for p in cells.iter().filter_map(|c| corners.get(c)).flatten() {
            let t = (*p - a).dot(d) / (len * len);
            if t * len > TOL && (1.0 - t) * len > TOL && (a + d * t).distance_squared(*p) < TOL * TOL {
                cuts.push((t, *p));
            }
        }
        cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut from = a;
        for (_, p) in cuts {
            out.push((from, p, n));
            from = p;
        }
        out.push((from, b, n));
    }
    out
}

/// clips the segment to the box [bmin, bmax] and to the half-space beyond the plane (slab method)
fn clip(view: &HlrView, p: Vec3, q: Vec3) -> Option<(Vec3, Vec3)> {
    let d = q - p;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for ax in 0..3 {
        let (a, b) = (view.bmin[ax] - 1e-3, view.bmax[ax] + 1e-3);
        if d[ax].abs() < 1e-9 {
            if p[ax] < a || p[ax] > b {
                return None;
            }
        } else {
            let (mut lo, mut hi) = ((a - p[ax]) / d[ax], (b - p[ax]) / d[ax]);
            if lo > hi {
                std::mem::swap(&mut lo, &mut hi);
            }
            t0 = t0.max(lo);
            t1 = t1.min(hi);
        }
    }
    // beyond the cut plane: depth(p + d t) >= 0
    let (dp, dd) = (view.depth(p), view.sign * d[view.axis]);
    if dd.abs() < 1e-9 {
        if dp < -1e-4 {
            return None;
        }
    } else {
        let t = -dp / dd;
        if dd > 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    (t0 < t1).then(|| (p + d * t0, p + d * t1))
}

/// The result: visible and hidden 3D segments (scene coordinates).
pub struct HlrResult {
    pub visible: Vec<(Vec3, Vec3)>,
    pub hidden: Vec<(Vec3, Vec3)>,
}

/// `elements`: the triangles of each element (one list per element, so the edges do not mix).
pub fn compute(view: &HlrView, elements: &[Vec<[Vec3; 3]>], want_hidden: bool, max_segs: usize) -> HlrResult {
    let mut zb = ZBuf::new(view);
    for tris in elements {
        for t in tris {
            zb.raster(view, *t);
        }
    }
    let vd = view.view_dir();
    let eps_base = zb.cell * 2.5 + 0.004;
    let mut res = HlrResult { visible: Vec::new(), hidden: Vec::new() };
    for tris in elements {
        for (a, b) in feature_edges(tris, vd) {
            let Some((p, q)) = clip(view, a, b) else { continue };
            let (pu, pv) = view.uv(p);
            let (qu, qv) = view.uv(q);
            let len_px = ((qu - pu).hypot(qv - pv)) / zb.cell;
            if len_px < 0.5 {
                continue; // edge parallel to the view direction: it projects to a point
            }
            // slope in depth: slanted edges need a larger tolerance
            let slope = (view.depth(q) - view.depth(p)).abs() / len_px.max(1.0);
            let eps = eps_base + slope * 1.5;
            let steps = (len_px.ceil() as usize).clamp(2, 4000);
            let mut run_start = 0usize;
            let mut run_vis: Option<bool> = None;
            let at = |k: usize| p + (q - p) * (k as f32 / steps as f32);
            for k in 0..=steps {
                let s = at(k);
                let (u, v) = view.uv(s);
                let vis = view.depth(s) <= zb.at(u, v) + eps;
                match run_vis {
                    None => {
                        run_vis = Some(vis);
                        run_start = k;
                    }
                    Some(rv) if rv != vis => {
                        let seg = (at(run_start), at(k));
                        if rv {
                            res.visible.push(seg);
                        } else if want_hidden {
                            res.hidden.push(seg);
                        }
                        run_vis = Some(vis);
                        run_start = k;
                    }
                    _ => {}
                }
            }
            if let Some(rv) = run_vis {
                if run_start < steps {
                    let seg = (at(run_start), q);
                    if rv {
                        res.visible.push(seg);
                    } else if want_hidden {
                        res.hidden.push(seg);
                    }
                }
            }
            if res.visible.len() + res.hidden.len() >= max_segs {
                return res;
            }
        }
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    /// unit cube [0,1]^3 as 12 triangles
    fn cube(o: Vec3) -> Vec<[Vec3; 3]> {
        let c = |x: f32, y: f32, z: f32| o + Vec3::new(x, y, z);
        let q = |a: Vec3, b: Vec3, cc: Vec3, d: Vec3| [[a, b, cc], [a, cc, d]];
        let mut t = Vec::new();
        t.extend(q(c(0., 0., 0.), c(1., 0., 0.), c(1., 1., 0.), c(0., 1., 0.)));
        t.extend(q(c(0., 0., 1.), c(1., 0., 1.), c(1., 1., 1.), c(0., 1., 1.)));
        t.extend(q(c(0., 0., 0.), c(1., 0., 0.), c(1., 0., 1.), c(0., 0., 1.)));
        t.extend(q(c(0., 1., 0.), c(1., 1., 0.), c(1., 1., 1.), c(0., 1., 1.)));
        t.extend(q(c(0., 0., 0.), c(0., 1., 0.), c(0., 1., 1.), c(0., 0., 1.)));
        t.extend(q(c(1., 0., 0.), c(1., 1., 0.), c(1., 1., 1.), c(1., 0., 1.)));
        t
    }

    #[test]
    fn cube_has_12_feature_edges_and_no_diagonals() {
        let e = feature_edges(&cube(Vec3::ZERO), -Vec3::Z);
        assert_eq!(e.len(), 12, "{e:?}");
    }

    /// A wall face cut for a door: two pieces beside it and one above, whose long lower edge meets their upper
    /// edges and the head of the door. Only the outline and the door are edges.
    #[test]
    fn no_line_at_the_head_of_a_door_across_the_wall() {
        let rect = |x0: f32, z0: f32, x1: f32, z1: f32| {
            let v = |x: f32, z: f32| Vec3::new(x, 0.0, z);
            [[v(x0, z0), v(x1, z0), v(x1, z1)], [v(x0, z0), v(x1, z1), v(x0, z1)]]
        };
        let tris: Vec<[Vec3; 3]> = [rect(0.0, 0.0, 2.0, 2.1), rect(3.0, 0.0, 6.0, 2.1), rect(0.0, 2.1, 6.0, 3.0)].concat();
        let len = |on: &dyn Fn(Vec3) -> bool| feature_edges(&tris, Vec3::Y).iter().filter(|(a, b)| on((*a + *b) * 0.5) && (a.z - b.z).abs() < 1e-4).map(|(a, b)| (*a - *b).length()).sum::<f32>();
        assert!((len(&|p| (p.z - 2.1).abs() < 1e-3) - 1.0).abs() < 1e-3, "only the head of the door, 1 m wide");
        assert!((len(&|p| (p.z - 3.0).abs() < 1e-3) - 6.0).abs() < 1e-3, "the top of the wall stays");
        assert!((len(&|p| p.z.abs() < 1e-3) - 5.0).abs() < 1e-3, "the foot of the wall stays, without the door");
    }

    #[test]
    fn top_view_hides_the_lower_cube() {
        // small cube under a big cube, seen from above: the small cube is fully hidden
        let big = cube(Vec3::new(0.0, 0.0, 2.0)).iter().map(|t| t.map(|p| Vec3::new(p.x * 4.0 - 1.5, p.y * 4.0 - 1.5, p.z))).collect::<Vec<_>>();
        let small = cube(Vec3::ZERO);
        let view = HlrView { axis: 2, plane: 5.0, sign: -1.0, bmin: Vec3::splat(-3.0), bmax: Vec3::splat(5.0), res: 400 };
        let r = compute(&view, &[big, small], true, 100_000);
        let vis_len: f32 = r.visible.iter().map(|(a, b)| (*a - *b).length()).sum();
        let hid_len: f32 = r.hidden.iter().map(|(a, b)| (*a - *b).length()).sum();
        // the outline of the big cube (4 x 4 m) is visible, the small cube (4 x 1 m of outline) is hidden
        assert!(vis_len > 14.0 && vis_len < 40.0, "visible {vis_len}");
        assert!(hid_len > 3.0, "hidden {hid_len}");
    }

    #[test]
    fn cut_plane_removes_geometry_in_front() {
        let view = HlrView { axis: 2, plane: 0.5, sign: -1.0, bmin: Vec3::splat(-1.0), bmax: Vec3::splat(2.0), res: 200 };
        let r = compute(&view, &[cube(Vec3::ZERO)], true, 10_000);
        // no edge is above the cut plane
        assert!(r.visible.iter().chain(r.hidden.iter()).all(|(a, b)| a.z <= 0.5 + 1e-3 && b.z <= 0.5 + 1e-3));
        assert!(!r.visible.is_empty());
    }
}
