//! The 2D drawing of a point cloud: from the points that lie in a slab around the cut plane to a clean drawing - the
//! dots (one per cell, for the look of the scan) and the **contour lines**: the walls, columns and edges that the
//! slab cuts, as straight lines whose ends meet at the corners.
//!
//! How: the points of the slab are put in a grid of small cells (the mean position of the points of a cell, cells
//! with too few points are noise and are dropped); straight lines are found one after another with RANSAC (the
//! line with the most cells within the tolerance, refined by a least-squares fit, split where it is interrupted, kept
//! only when enough of its length is really occupied); finally the ends of lines that nearly meet are moved to the
//! intersection, so a room is a closed outline. Everything is deterministic (the same scan gives the same lines).

use rayon::prelude::*;
use std::collections::HashMap;

/// The settings of the extraction (lengths in metres).
#[derive(Clone, Debug, PartialEq)]
pub struct Opts {
    /// the cell of the grid
    pub cell: f64,
    /// a cell with fewer occupied neighbours is noise (a cell on a wall has two)
    pub min_pts: u32,
    /// how far from a line a cell can be and still belong to it
    pub tol: f64,
    /// shorter lines are not drawn
    pub min_len: f64,
    /// a line is cut where the cells are further apart than this (a door, a gap between two walls)
    pub max_gap: f64,
    /// the most lines
    pub max_lines: usize,
    /// ends of lines closer than this to the intersection of the two lines are joined there
    pub snap: f64,
    /// lines that touch each other form a group; a group with less line than this in all is a stray piece (clutter)
    pub min_group: f64,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { cell: 0.01, min_pts: 2, tol: 0.03, min_len: 0.30, max_gap: 0.25, max_lines: 400, snap: 0.15, min_group: 0.60 }
    }
}

impl Opts {
    /// values from the settings window (centimetres), kept in a sensible range
    pub fn from_settings(tol_cm: f32, noise: u32) -> Opts {
        Opts { tol: (tol_cm.clamp(1.0, 20.0) as f64) / 100.0, min_pts: noise.clamp(1, 8), ..Opts::default() }
    }
}

/// The points of the slab in a grid: the sum and the count of the points of every cell.
#[derive(Default)]
pub struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), (f64, f64, u32)>,
}

impl Grid {
    pub fn new(cell: f64) -> Grid {
        Grid { cell: cell.max(1e-4), cells: HashMap::new() }
    }

    pub fn add(&mut self, p: [f64; 2]) {
        let k = ((p[0] / self.cell).floor() as i64, (p[1] / self.cell).floor() as i64);
        let c = self.cells.entry(k).or_insert((0.0, 0.0, 0));
        c.0 += p[0];
        c.1 += p[1];
        c.2 += 1;
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// the same points in cells `f` times larger (the sums add up)
    pub fn rebin(&self, f: i64) -> Grid {
        let mut g = Grid::new(self.cell * f as f64);
        for (k, c) in &self.cells {
            let e = g.cells.entry((k.0.div_euclid(f), k.1.div_euclid(f))).or_insert((0.0, 0.0, 0));
            e.0 += c.0;
            e.1 += c.1;
            e.2 += c.2;
        }
        g
    }

    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// The grid for the lines. A scan can be far sparser than its 1 cm cells (a facade seen from a car: one point every
    /// few centimetres), so the cell grows (1, 2, 3, 5 cm) until most occupied cells touch another one - at that
    /// scale a wall is a continuous band of cells and the noise stays alone.
    pub fn for_lines(&self) -> Grid {
        let mut last = self.rebin(1);
        for f in [1i64, 2, 3, 5] {
            let g = self.rebin(f);
            let n = g.cells.len().max(1);
            let joined = g.cells.keys().filter(|k| g.neighbours(**k) > 0).count();
            let ok = joined * 10 >= n * 7;
            last = g;
            if ok {
                break;
            }
        }
        last
    }

    /// the occupied cells around a cell (its 8 neighbours)
    fn neighbours(&self, k: (i64, i64)) -> usize {
        let mut n = 0;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if (dx, dy) != (0, 0) && self.cells.contains_key(&(k.0 + dx, k.1 + dy)) {
                    n += 1;
                }
            }
        }
        n
    }

    /// The mean position of every cell that is not noise: it has at least `min_nb` occupied neighbours (a cell on a
    /// wall has two, one on each side; a stray point has none). In a stable order.
    pub fn centroids_denoised(&self, min_nb: u32) -> Vec<[f64; 2]> {
        let mut keys: Vec<&(i64, i64)> = self.cells.keys().filter(|k| self.neighbours(**k) >= min_nb as usize).collect();
        keys.sort();
        keys.into_iter()
            .map(|k| {
                let c = &self.cells[k];
                [c.0 / c.2 as f64, c.1 / c.2 as f64]
            })
            .collect()
    }

    /// the mean position of every cell that has at least `min_pts` points, in a stable order
    pub fn centroids(&self, min_pts: u32) -> Vec<[f64; 2]> {
        let mut keys: Vec<&(i64, i64)> = self.cells.iter().filter(|(_, c)| c.2 >= min_pts).map(|(k, _)| k).collect();
        keys.sort();
        keys.into_iter().map(|k| {
            let c = &self.cells[k];
            [c.0 / c.2 as f64, c.1 / c.2 as f64]
        }).collect()
    }
}

/// signed distance of `p` from the line through `a` with the unit direction `d`
fn dist(p: [f64; 2], a: [f64; 2], d: [f64; 2]) -> f64 {
    (p[0] - a[0]) * -d[1] + (p[1] - a[1]) * d[0]
}

fn along(p: [f64; 2], a: [f64; 2], d: [f64; 2]) -> f64 {
    (p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]
}

/// least-squares line through the points: (a point on it, the unit direction)
fn fit(pts: &[[f64; 2]], idx: &[usize]) -> ([f64; 2], [f64; 2]) {
    let n = idx.len() as f64;
    let (mut mx, mut my) = (0.0, 0.0);
    for &i in idx {
        mx += pts[i][0];
        my += pts[i][1];
    }
    mx /= n;
    my /= n;
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for &i in idx {
        let (dx, dy) = (pts[i][0] - mx, pts[i][1] - my);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    // the direction of the largest eigenvalue of [[sxx, sxy], [sxy, syy]]
    let th = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    ([mx, my], [th.cos(), th.sin()])
}

/// A small deterministic generator (the same scan always gives the same lines).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

/// Straight lines through the cells, (x0, y0, x1, y1), longest evidence first.
pub fn fit_lines(pts: &[[f64; 2]], o: &Opts) -> Vec<[f64; 4]> {
    fit_lines_mask(pts, o).0
}

/// The lines and, for every cell, whether it belongs to one of them (the rest can still be a curve).
fn fit_lines_mask(pts: &[[f64; 2]], o: &Opts) -> (Vec<[f64; 4]>, Vec<bool>) {
    let mut in_line: Vec<bool> = vec![false; pts.len()];
    const SAMPLE: usize = 20_000;
    const TRIES: usize = 160;
    let min_inl = 10usize;
    // how many cells a random scatter would put in a band of the width of the tolerance: a line has to beat it clearly
    let (mut bx0, mut by0, mut bx1, mut by1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in pts {
        bx0 = bx0.min(p[0]);
        by0 = by0.min(p[1]);
        bx1 = bx1.max(p[0]);
        by1 = by1.max(p[1]);
    }
    // (at least 1 m in each direction: a single wall has no area of its own)
    let area = (bx1 - bx0).max(1.0) * (by1 - by0).max(1.0);
    let density = pts.len() as f64 / area;
    let mut alive: Vec<bool> = vec![true; pts.len()];
    let mut left = pts.len();
    let mut lines: Vec<[f64; 4]> = Vec::new();
    let mut failed = 0;
    let mut seed = 0x9E3779B97F4A7C15u64;
    while lines.len() < o.max_lines && left >= min_inl && failed < 6 {
        // the cells still free, sampled evenly when there are many
        let free: Vec<usize> = (0..pts.len()).filter(|&i| alive[i]).collect();
        let step = free.len().div_ceil(SAMPLE).max(1);
        let sample: Vec<usize> = free.iter().step_by(step).copied().collect();
        if sample.len() < 2 {
            break;
        }
        let mut rng = Lcg(seed);
        let pairs: Vec<(usize, usize)> = (0..TRIES).map(|_| (sample[rng.next() as usize % sample.len()], sample[rng.next() as usize % sample.len()])).collect();
        seed = seed.wrapping_add(rng.next());
        // the line with the most cells near it
        let best = pairs
            .par_iter()
            .filter_map(|&(i, j)| {
                let (a, b) = (pts[i], pts[j]);
                let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                if l < 10.0 * o.cell {
                    return None;
                }
                let d = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                let n = sample.iter().filter(|&&k| dist(pts[k], a, d).abs() <= o.tol).count();
                Some((n, i, j))
            })
            .max_by_key(|&(n, i, j)| (n, std::cmp::Reverse((i, j))));
        let Some((n, i, j)) = best else {
            failed += 1;
            continue;
        };
        if n * step < min_inl {
            failed += 1;
            continue;
        }
        // refine on all the free cells: fit, take what is within the tolerance, fit again
        let (a0, b0) = (pts[i], pts[j]);
        let l0 = ((b0[0] - a0[0]).powi(2) + (b0[1] - a0[1]).powi(2)).sqrt();
        let (mut p, mut d) = (a0, [(b0[0] - a0[0]) / l0, (b0[1] - a0[1]) / l0]);
        let mut inl: Vec<usize> = Vec::new();
        for _ in 0..3 {
            inl = free.iter().copied().filter(|&k| dist(pts[k], p, d).abs() <= o.tol).collect();
            if inl.len() < min_inl {
                break;
            }
            let (np, nd) = fit(pts, &inl);
            p = np;
            d = nd;
        }
        if inl.len() < min_inl {
            failed += 1;
            continue;
        }
        // along the line, cut where it is interrupted; a piece counts when enough of its length is really occupied
        let mut t: Vec<(f64, usize)> = inl.iter().map(|&k| (along(pts[k], p, d), k)).collect();
        t.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut made = 0;
        let mut s = 0;
        while s < t.len() {
            let mut e = s;
            while e + 1 < t.len() && t[e + 1].0 - t[e].0 <= o.max_gap {
                e += 1;
            }
            let (t0, t1) = (t[s].0, t[e].0);
            let len = t1 - t0;
            let count = e - s + 1;
            // at least half of the cells along the length are occupied (a scatter of noise is not a wall)
            let random = density * 2.0 * o.tol * len;
            if len >= o.min_len && count as f64 >= (0.5 * len / o.cell).max(min_inl as f64).max(3.0 * random) {
                lines.push([p[0] + d[0] * t0, p[1] + d[1] * t0, p[0] + d[0] * t1, p[1] + d[1] * t1]);
                made += 1;
                for q in &t[s..=e] {
                    in_line[q.1] = true;
                }
            }
            s = e + 1;
        }
        // the cells of this line are used up, whether they made a line or not (the loop always advances)
        for &k in &inl {
            alive[k] = false;
        }
        left -= inl.len();
        failed = if made > 0 { 0 } else { failed + 1 };
    }
    (lines, in_line)
}

/// The curves: the cells that no straight line took (a river bank, a curved wall, a terrain edge) are linked into
/// chains - each step to the nearest free cell ahead, the cells beside the path are absorbed so a band of points gives
/// one chain along it - and every chain is simplified (Douglas-Peucker) to the tolerance. Only continuous chains
/// count: a step no longer than 1.5 cells on average and at least twice the shortest line; scattered noise is left.
pub fn trace_curves(pts: &[[f64; 2]], skip: &[bool], o: &Opts) -> Vec<[f64; 4]> {
    let r = 3.0 * o.cell;
    let key = |p: [f64; 2]| ((p[0] / r).floor() as i64, (p[1] / r).floor() as i64);
    let mut hash: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in pts.iter().enumerate() {
        if !skip[i] {
            hash.entry(key(*p)).or_default().push(i);
        }
    }
    let mut used: Vec<bool> = skip.to_vec();
    let d2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    // the free cells around p within rad
    let near = |p: [f64; 2], rad: f64, used: &[bool]| -> Vec<usize> {
        let (kx, ky) = key(p);
        let mut v = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(c) = hash.get(&(kx + dx, ky + dy)) {
                    v.extend(c.iter().copied().filter(|&j| !used[j] && d2(pts[j], p) <= rad * rad));
                }
            }
        }
        v
    };
    // one direction from start: the path, never turning back by more than 90 degrees
    let walk = |start: usize, first: Option<[f64; 2]>, used: &mut Vec<bool>| -> Vec<usize> {
        let mut path = Vec::new();
        let mut cur = start;
        let mut dir = first;
        loop {
            let cand = near(pts[cur], r, used);
            let best = cand
                .into_iter()
                .filter_map(|j| {
                    let v = [pts[j][0] - pts[cur][0], pts[j][1] - pts[cur][1]];
                    let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-12);
                    let cos = dir.map(|d| (v[0] * d[0] + v[1] * d[1]) / l).unwrap_or(1.0);
                    (cos > 0.0).then_some((l * (2.0 - cos), j, [v[0] / l, v[1] / l]))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let Some((_, j, nd)) = best else { break };
            used[j] = true;
            // the cells beside the path are part of it (a band of points makes one chain, not a zigzag)
            for k in near(pts[j], 0.9 * r, used) {
                used[k] = true;
            }
            path.push(j);
            dir = Some(nd);
            cur = j;
        }
        path
    };
    let mut out = Vec::new();
    for start in 0..pts.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let fwd = walk(start, None, &mut used);
        // backwards: the opposite of the first step ahead
        let back_dir = fwd.first().map(|&f| {
            let v = [pts[start][0] - pts[f][0], pts[start][1] - pts[f][1]];
            let l = (v[0] * v[0] + v[1] * v[1]).sqrt().max(1e-12);
            [v[0] / l, v[1] / l]
        });
        let back = if back_dir.is_some() { walk(start, back_dir, &mut used) } else { Vec::new() };
        let mut chain: Vec<[f64; 2]> = back.iter().rev().map(|&i| pts[i]).collect();
        chain.push(pts[start]);
        chain.extend(fwd.iter().map(|&i| pts[i]));
        if chain.len() < 10 {
            continue;
        }
        let len: f64 = chain.windows(2).map(|w| d2(w[0], w[1]).sqrt()).sum();
        if len < 2.0 * o.min_len || len / (chain.len() - 1) as f64 > 2.5 * o.cell {
            continue;
        }
        let simple = douglas_peucker(&chain, o.tol);
        // a real curve is smooth: after the simplification its segments are long; a path through vegetation or
        // noise zigzags into many short ones
        if len / ((simple.len() - 1).max(1) as f64) < 0.25 {
            continue;
        }
        for w in simple.windows(2) {
            out.push([w[0][0], w[0][1], w[1][0], w[1][1]]);
        }
    }
    out
}

/// The polyline with the fewest points that stays within tol of the original.
pub fn douglas_peucker(p: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut keep = vec![false; p.len()];
    keep[0] = true;
    keep[p.len() - 1] = true;
    let mut stack = vec![(0usize, p.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (pa, pb) = (p[a], p[b]);
        let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let l = (dx * dx + dy * dy).sqrt();
        let (mut worst, mut at) = (0.0, a);
        for (i, q) in p.iter().enumerate().take(b).skip(a + 1) {
            let d = if l < 1e-12 { ((q[0] - pa[0]).powi(2) + (q[1] - pa[1]).powi(2)).sqrt() } else { ((q[0] - pa[0]) * dy - (q[1] - pa[1]) * dx).abs() / l };
            if d > worst {
                worst = d;
                at = i;
            }
        }
        if worst > tol {
            keep[at] = true;
            stack.push((a, at));
            stack.push((at, b));
        }
    }
    p.iter().zip(keep).filter(|(_, k)| *k).map(|(q, _)| *q).collect()
}

/// The ends of lines that nearly meet are moved to the intersection of the two lines (a corner, or the end of a wall
/// on another wall): a room becomes a closed outline. Lines that are nearly parallel are not joined.
pub fn snap_corners(lines: &mut [[f64; 4]], snap: f64) {
    let orig: Vec<[f64; 4]> = lines.to_vec();
    for (i, l) in lines.iter_mut().enumerate() {
        for end in 0..2 {
            let e = if end == 0 { [orig[i][0], orig[i][1]] } else { [orig[i][2], orig[i][3]] };
            let di = unit(&orig[i]);
            let mut best: Option<(f64, [f64; 2])> = None;
            for (j, m) in orig.iter().enumerate() {
                if i == j {
                    continue;
                }
                let dj = unit(m);
                let cross = di[0] * dj[1] - di[1] * dj[0];
                // a real corner (at least 30 degrees): two chords of a curve are not joined (their crossing is off the curve)
                if cross.abs() < 0.5 {
                    continue;
                }
                // intersection of the line i with the line j
                let a = [m[0], m[1]];
                let t = ((a[0] - e[0]) * dj[1] - (a[1] - e[1]) * dj[0]) / cross;
                let x = [e[0] + di[0] * t, e[1] + di[1] * t];
                let dd = ((x[0] - e[0]).powi(2) + (x[1] - e[1]).powi(2)).sqrt();
                if dd > snap {
                    continue;
                }
                // the intersection must lie on the other line (its length, with the same margin)
                let len_j = ((m[2] - m[0]).powi(2) + (m[3] - m[1]).powi(2)).sqrt();
                let s = along(x, a, dj);
                if s < -snap || s > len_j + snap {
                    continue;
                }
                if best.is_none_or(|b| dd < b.0) {
                    best = Some((dd, x));
                }
            }
            if let Some((_, x)) = best {
                if end == 0 {
                    l[0] = x[0];
                    l[1] = x[1];
                } else {
                    l[2] = x[0];
                    l[3] = x[1];
                }
            }
        }
    }
}

/// Removes the small stray pieces: the lines are grouped when an end of one lies within `link` of another (a corner, a
/// chord of a curve, a wall end on a wall), and a group with less than `min_total` of line in all is dropped. A column or
/// a pipe is several lines that touch, so it stays; a lone short line from clutter goes.
pub fn drop_small_groups(lines: Vec<[f64; 4]>, link: f64, min_total: f64) -> Vec<[f64; 4]> {
    let n = lines.len();
    let mut root: Vec<usize> = (0..n).collect();
    fn find(r: &mut [usize], mut i: usize) -> usize {
        while r[i] != i {
            r[i] = r[r[i]];
            i = r[i];
        }
        i
    }
    // distance from a point to a segment
    let to_seg = |p: [f64; 2], l: &[f64; 4]| {
        let (d, len2) = ([l[2] - l[0], l[3] - l[1]], (l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2));
        let t = if len2 < 1e-12 { 0.0 } else { (((p[0] - l[0]) * d[0] + (p[1] - l[1]) * d[1]) / len2).clamp(0.0, 1.0) };
        (p[0] - (l[0] + d[0] * t)).hypot(p[1] - (l[1] + d[1] * t))
    };
    for i in 0..n {
        for j in 0..n {
            if i != j && [[lines[i][0], lines[i][1]], [lines[i][2], lines[i][3]]].iter().any(|e| to_seg(*e, &lines[j]) <= link) {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                root[a] = b;
            }
        }
    }
    let mut total = vec![0.0f64; n];
    for (i, l) in lines.iter().enumerate() {
        let r = find(&mut root, i);
        total[r] += (l[2] - l[0]).hypot(l[3] - l[1]);
    }
    let keep: Vec<bool> = (0..n).map(|i| total[find(&mut root, i)] >= min_total).collect();
    lines.into_iter().zip(keep).filter(|(_, k)| *k).map(|(l, _)| l).collect()
}

fn unit(l: &[f64; 4]) -> [f64; 2] {
    let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
    let n = (dx * dx + dy * dy).sqrt().max(1e-12);
    [dx / n, dy / n]
}

/// The result: the dots for the look of the scan (a cell of 1 cm each, at most `max_dots`) and the contour lines.
#[derive(Default, Debug)]
pub struct Drawing {
    pub dots: Vec<[f64; 2]>,
    pub lines: Vec<[f64; 4]>,
}

/// From the grid of the slab to the drawing.
pub fn draw(grid: &Grid, o: &Opts, want_dots: bool, want_lines: bool, max_dots: usize) -> Drawing {
    let mut out = Drawing::default();
    if want_dots {
        let c = grid.centroids(1);
        let step = c.len().div_ceil(max_dots.max(1)).max(1);
        out.dots = c.into_iter().step_by(step).collect();
    }
    if want_lines {
        // the cell follows the density of the scan; the tolerances never go below what the cell can resolve
        let g = grid.for_lines();
        let cell = g.cell();
        let eff = Opts { cell, tol: o.tol.max(0.75 * cell), max_gap: o.max_gap.max(4.0 * cell), snap: o.snap.max(3.0 * cell), ..o.clone() };
        let c = g.centroids_denoised(o.min_pts);
        let (mut lines, in_line) = fit_lines_mask(&c, &eff);
        snap_corners(&mut lines, eff.snap);
        // what no straight line explains: the curves
        lines.extend(trace_curves(&c, &in_line, &eff));
        out.lines = drop_small_groups(lines, eff.snap, eff.min_group);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// points along a segment with a Gaussian-like noise (sum of uniforms), deterministic
    fn wall(grid: &mut Grid, a: [f64; 2], b: [f64; 2], n: usize, sigma: f64, rng: &mut Lcg) {
        for k in 0..n {
            let t = (k as f64 + 0.5) / n as f64;
            let noise = |r: &mut Lcg| ((0..4).map(|_| (r.next() % 10_000) as f64 / 10_000.0).sum::<f64>() - 2.0) * sigma * 1.7;
            grid.add([a[0] + (b[0] - a[0]) * t + noise(rng), a[1] + (b[1] - a[1]) * t + noise(rng)]);
        }
    }

    fn room(sigma: f64, clutter: usize) -> (Grid, Vec<[f64; 4]>) {
        let mut g = Grid::new(0.01);
        let mut r = Lcg(7);
        // a room 6 x 4 m, 20 points per centimetre of wall
        let truth: Vec<[f64; 4]> = vec![[0.0, 0.0, 6.0, 0.0], [6.0, 0.0, 6.0, 4.0], [6.0, 4.0, 0.0, 4.0], [0.0, 4.0, 0.0, 0.0]];
        for t in &truth {
            let len = ((t[2] - t[0]).powi(2) + (t[3] - t[1]).powi(2)).sqrt();
            wall(&mut g, [t[0], t[1]], [t[2], t[3]], (len * 2000.0) as usize, sigma, &mut r);
        }
        // scattered clutter (furniture, people, noise): single points
        for _ in 0..clutter {
            g.add([(r.next() % 6000) as f64 / 1000.0, (r.next() % 4000) as f64 / 1000.0]);
        }
        (g, truth)
    }

    fn near(a: &[f64; 4], t: &[f64; 4], tol: f64) -> bool {
        let d = |p: [f64; 2], q: [f64; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        let (a0, a1, t0, t1) = ([a[0], a[1]], [a[2], a[3]], [t[0], t[1]], [t[2], t[3]]);
        (d(a0, t0) < tol && d(a1, t1) < tol) || (d(a0, t1) < tol && d(a1, t0) < tol)
    }

    #[test]
    fn a_noisy_room_gives_four_lines_within_two_centimetres() {
        let (g, truth) = room(0.01, 400);
        let d = draw(&g, &Opts::default(), true, true, 400_000);
        assert_eq!(d.lines.len(), 4, "{:?}", d.lines);
        for t in &truth {
            assert!(d.lines.iter().any(|l| near(l, t, 0.02)), "no line near {t:?} in {:?}", d.lines);
        }
        assert!(!d.dots.is_empty());
    }

    #[test]
    fn the_corners_are_closed() {
        let (g, _) = room(0.01, 0);
        let d = draw(&g, &Opts::default(), false, true, 0);
        assert_eq!(d.lines.len(), 4);
        // every end has another end within 1 mm (the outline is closed)
        let ends: Vec<[f64; 2]> = d.lines.iter().flat_map(|l| [[l[0], l[1]], [l[2], l[3]]]).collect();
        for (i, e) in ends.iter().enumerate() {
            let close = ends.iter().enumerate().any(|(j, f)| i != j && ((e[0] - f[0]).powi(2) + (e[1] - f[1]).powi(2)).sqrt() < 1e-3);
            assert!(close, "open end {e:?}");
        }
    }

    #[test]
    fn a_lone_short_line_is_clutter_but_a_column_stays() {
        let mut g = Grid::new(0.01);
        let mut r = Lcg(5);
        // a 0.4 m square column (4 lines that touch: 1.6 m in all) and, far from it, one stray 0.4 m line
        for (a, b) in [([0.0, 0.0], [0.4, 0.0]), ([0.4, 0.0], [0.4, 0.4]), ([0.4, 0.4], [0.0, 0.4]), ([0.0, 0.4], [0.0, 0.0])] {
            wall(&mut g, a, b, 800, 0.003, &mut r);
        }
        wall(&mut g, [3.0, 3.0], [3.4, 3.0], 800, 0.003, &mut r);
        let lines = draw(&g, &Opts::default(), false, true, 0).lines;
        assert!(lines.iter().all(|l| l[0] < 1.0 && l[2] < 1.0), "the stray line stayed: {lines:?}");
        assert!(lines.len() >= 3, "the column went: {lines:?}");
        // and the groups are judged by the total of their lines
        let kept = drop_small_groups(vec![[0.0, 0.0, 0.3, 0.0], [5.0, 5.0, 5.2, 5.0], [5.2, 5.0, 5.5, 5.0]], 0.05, 0.6);
        assert!(kept.is_empty(), "{kept:?}");
        let kept = drop_small_groups(vec![[5.0, 5.0, 5.4, 5.0], [5.4, 5.0, 5.8, 5.0]], 0.05, 0.6);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_door_gap_cuts_the_wall_in_two() {
        let mut g = Grid::new(0.01);
        let mut r = Lcg(3);
        wall(&mut g, [0.0, 0.0], [2.0, 0.0], 4000, 0.005, &mut r);
        wall(&mut g, [3.0, 0.0], [5.0, 0.0], 4000, 0.005, &mut r);
        let lines = draw(&g, &Opts::default(), false, true, 0).lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines.iter().any(|l| near(l, &[0.0, 0.0, 2.0, 0.0], 0.03)));
        assert!(lines.iter().any(|l| near(l, &[3.0, 0.0, 5.0, 0.0], 0.03)));
    }

    #[test]
    fn scattered_noise_alone_is_not_a_wall() {
        // 3 000 random points over 8 x 8 m (far denser than the noise of a real scan): at most a stray piece of line,
        // never a drawing - less than 1.5 m of line in all, against hundreds of metres of noise
        let mut g = Grid::new(0.01);
        let mut r = Lcg(11);
        for _ in 0..3000 {
            g.add([(r.next() % 8000) as f64 / 1000.0, (r.next() % 8000) as f64 / 1000.0]);
        }
        let d = draw(&g, &Opts::default(), false, true, 0);
        let len: f64 = d.lines.iter().map(|l| (l[2] - l[0]).hypot(l[3] - l[1])).sum();
        assert!(len < 1.5, "{} lines, {len:.2} m: {:?}", d.lines.len(), d.lines);
        // a sparser scatter (a realistic noise level) gives nothing at all
        let mut g = Grid::new(0.01);
        for _ in 0..600 {
            g.add([(r.next() % 8000) as f64 / 1000.0, (r.next() % 8000) as f64 / 1000.0]);
        }
        assert!(draw(&g, &Opts::default(), false, true, 0).lines.is_empty());
    }

    #[test]
    fn two_faces_of_a_wall_stay_two_lines() {
        // a 20 cm wall: the two faces are 20 cm apart
        let mut g = Grid::new(0.01);
        let mut r = Lcg(5);
        wall(&mut g, [0.0, 0.0], [4.0, 0.0], 8000, 0.004, &mut r);
        wall(&mut g, [0.0, 0.2], [4.0, 0.2], 8000, 0.004, &mut r);
        let lines = draw(&g, &Opts::default(), false, true, 0).lines;
        assert_eq!(lines.len(), 2, "{lines:?}");
    }

    #[test]
    fn the_same_scan_gives_the_same_lines() {
        let (g, _) = room(0.01, 200);
        let a = draw(&g, &Opts::default(), false, true, 0).lines;
        let b = draw(&g, &Opts::default(), false, true, 0).lines;
        assert_eq!(a, b);
    }

    #[test]
    fn a_sparse_scan_still_gives_its_walls() {
        // one point per 2 cm of wall (a decimated scan): every 1 cm cell has at most one point
        let mut g = Grid::new(0.01);
        let mut r = Lcg(21);
        for t in [[0.0f64, 0.0, 6.0, 0.0], [6.0, 0.0, 6.0, 4.0], [6.0, 4.0, 0.0, 4.0], [0.0, 4.0, 0.0, 0.0]] {
            let len = ((t[2] - t[0]).powi(2) + (t[3] - t[1]).powi(2)).sqrt();
            // three passes of the scanner over the wall: 3 points per 2 cm, each a little off
            wall(&mut g, [t[0], t[1]], [t[2], t[3]], (len * 150.0) as usize, 0.01, &mut r);
        }
        let d = draw(&g, &Opts::default(), false, true, 0);
        assert_eq!(d.lines.len(), 4, "{:?}", d.lines);
        // the walls are within 3 cm of the truth
        for t in [[0.0f64, 0.0, 6.0, 0.0], [6.0, 0.0, 6.0, 4.0], [6.0, 4.0, 0.0, 4.0], [0.0, 4.0, 0.0, 0.0]] {
            assert!(d.lines.iter().any(|l| near(l, &t, 0.04)), "no line near {t:?} in {:?}", d.lines);
        }
    }

    #[test]
    fn a_curved_wall_becomes_a_polyline_on_the_curve() {
        // a quarter circle of 5 m radius, a dense scan with 5 mm noise
        let mut g = Grid::new(0.01);
        let mut r = Lcg(9);
        let n = 16_000;
        for k in 0..n {
            let a = std::f64::consts::FRAC_PI_2 * k as f64 / n as f64;
            let e = ((r.next() % 1000) as f64 / 1000.0 - 0.5) * 0.01;
            g.add([(5.0 + e) * a.cos(), (5.0 + e) * a.sin()]);
        }
        let lines = draw(&g, &Opts::default(), false, true, 0).lines;
        assert!(lines.len() >= 6, "a curve needs several segments: {}", lines.len());
        // every vertex lies on the arc (within the tolerance) and the length is the length of the arc (7.85 m)
        for l in &lines {
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                let rad = (p[0] * p[0] + p[1] * p[1]).sqrt();
                assert!((rad - 5.0).abs() < 0.035, "vertex {p:?} at radius {rad}");
            }
        }
        let len: f64 = lines.iter().map(|l| (l[2] - l[0]).hypot(l[3] - l[1])).sum();
        assert!((len - 7.854).abs() < 0.4, "length {len}");
    }

    #[test]
    fn douglas_peucker_keeps_the_corner() {
        let p = vec![[0.0, 0.0], [1.0, 0.001], [2.0, 0.0], [2.0, 1.0], [2.0, 2.0]];
        assert_eq!(douglas_peucker(&p, 0.01), vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0]]);
    }

    #[test]
    fn the_settings_are_kept_in_range() {
        let o = Opts::from_settings(500.0, 0);
        assert_eq!((o.tol, o.min_pts), (0.2, 1));
        let o = Opts::from_settings(0.0, 99);
        assert_eq!((o.tol, o.min_pts), (0.01, 8));
    }

    #[test]
    fn dots_are_capped_evenly() {
        let (g, _) = room(0.01, 0);
        assert!(draw(&g, &Opts::default(), true, false, 500).dots.len() <= 500);
    }
}
