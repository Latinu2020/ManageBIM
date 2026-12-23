//! Visual "move suggestion" for a clash: find a nearby free spot for element A
//! and expose it as an arrow + ghost outline in the 3D view. No pathfinding, no
//! 3D grid - just a small local search around the element's current position.
//!
//! The feature is opt-in (`show_move_hint`), so it never clutters the 3D view by
//! default. It is computed on demand for the clash currently selected.

use crate::model::{Aabb, ElemId};
use glam::Vec3;

/// A suggested move for one clashing element.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveHint {
    /// the element that would be moved (clash item A)
    pub id: ElemId,
    /// which side of the clash was chosen (0 = item A, 1 = item B)
    pub side: u8,
    /// why this side was chosen (e.g. "easy to reroute (MEP)")
    pub reason: &'static str,
    /// current centre of the element
    pub from: Vec3,
    /// suggested centre (first collision-free position found)
    pub to: Vec3,
    /// distance of the move, in model units (metres)
    pub distance: f32,
    /// minimum clearance to the other element after the move
    pub clearance: f32,
    /// direction, as a short arrow label (e.g. "↖", "→")
    pub dir_label: &'static str,
}

/// How easy it is to move an element to resolve a clash (lower = easier / preferred).
/// Pipes, ducts and cables are routed around structure; walls and slabs are usually
/// fixed. Used by the Clash Map to recommend which side of a clash to move.
pub fn move_difficulty(ifc_type: &str) -> u8 {
    let t = ifc_type.to_ascii_lowercase();
    if t.contains("pipe") || t.contains("duct") || t.contains("cable") || t.contains("conduit") || t.contains("flowterminal") || t.contains("flowsegment") { 0 }
    else if t.contains("covering") || t.contains("plate") || t.contains("member") { 1 }
    else if t.contains("door") || t.contains("window") || t.contains("furnishing") { 2 }
    else if t.contains("beam") || t.contains("column") || t.contains("wall") || t.contains("slab") || t.contains("footing") || t.contains("pile") { 4 }
    else { 3 }
}

pub fn difficulty_label(ifc_type: &str) -> &'static str {
    match move_difficulty(ifc_type) {
        0 => "easy to reroute (MEP)",
        1 => "moderate (covering / plate)",
        2 => "moderate (door / window)",
        3 => "review",
        _ => "structural — avoid moving",
    }
}

/// Choose the side of a clash that is easier to move. Returns (element index 0/1, reason).
pub fn preferred_side(type_a: &str, type_b: &str) -> (u8, &'static str) {
    let da = move_difficulty(type_a);
    let db = move_difficulty(type_b);
    if da < db { (0, difficulty_label(type_a)) }
    else if db < da { (1, difficulty_label(type_b)) }
    else { (0, "both similar — review") }
}

/// A simple orthogonal (90° elbow) alternative route in 2D, in the style of
/// Plant 3D: from the clash point, step sideways around the obstacle, then
/// forward past it, then back toward the original direction. Returns the
/// waypoints (X/Y) of the detour, or an empty vector if no route is needed.
///
/// `obstacle` is the AABB of the element we must avoid; `dir` is the intended
/// route direction (unit X/Y); `clearance` is the margin around the obstacle.
pub fn orthogonal_detour(from: Vec3, dir: (f32, f32), obstacle: &Aabb, clearance: f32, extent: f32) -> Vec<(f32, f32)> {
    if !obstacle.is_valid() { return Vec::new(); }
    let c = obstacle.center();
    let half = obstacle.size() * 0.5;
    // pick the side (left / right of `dir`) with more free room
    let normal = (-dir.1, dir.0);
    let to_obs = Vec3::new(c.x - from.x, c.y - from.y, 0.0);
    let side = if to_obs.x * normal.0 + to_obs.y * normal.1 >= 0.0 { 1.0 } else { -1.0 };
    let off = half.x.max(half.y) + clearance;
    let back = extent;
    let p1 = (from.x + normal.0 * off * side, from.y + normal.1 * off * side);
    let p2 = (p1.0 + dir.0 * back, p1.1 + dir.1 * back);
    let p3 = (p2.0 - normal.0 * off * side, p2.1 - normal.1 * off * side);
    vec![(from.x, from.y), p1, p2, p3]
}

/// A 2D route: waypoints + optional penetration rectangle (x, y, w, h).
pub type Route = (Vec<(f32, f32)>, Option<(f32, f32, f32, f32)>);

/// A smooth 2D route around an obstacle (not only 90° elbows): it goes to the
/// nearest corner of the obstacle, skirts it with a short diagonal, and exits.
/// Returns (waypoints, penetration rectangle) where the rectangle marks where
/// the route crosses the wall — the sleeve / opening to cut in the wall.
pub fn detour_route(from: Vec3, to: Vec3, obstacle: &Aabb, clearance: f32) -> Route {
    if !obstacle.is_valid() { return (vec![(from.x, from.y), (to.x, to.y)], None); }
    let c = obstacle.center();
    let h = obstacle.size() * 0.5;
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let along = (dx * dx + dy * dy).sqrt().max(1e-6);
    let ux = dx / along;
    let uy = dy / along;
    let nx = -uy;
    let ny = ux;
    // project the obstacle centre on the route line to know where the crossing is
    let t = ((c.x - from.x) * ux + (c.y - from.y) * uy).clamp(0.0, along);
    let cross = Vec3::new(from.x + ux * t, from.y + uy * t, from.z);
    // choose the side of the obstacle with more room
    let side = if (c.x - cross.x) * nx + (c.y - cross.y) * ny >= 0.0 { 1.0 } else { -1.0 };
    let off = h.x.max(h.y) + clearance;
    let apex = (cross.x + nx * off * side, cross.y + ny * off * side);
    // penetration rectangle: a sleeve through the wall at the crossing point
    let sleeve = Some((cross.x - clearance, cross.y - clearance, clearance * 2.0, clearance * 2.0));
    let pts = vec![
        (from.x, from.y),
        ((from.x + apex.0) * 0.5, (from.y + apex.1) * 0.5),
        apex,
        ((apex.0 + to.x) * 0.5, (apex.1 + to.y) * 0.5),
        (to.x, to.y),
    ];
    (pts, sleeve)
}

pub fn is_mep(ifc_type: &str) -> bool {
    move_difficulty(ifc_type) == 0
}

/// Human-readable, actionable advice for resolving a clash, given the two IFC
/// types and the suggested direction / distance. Shown in the Clash Map window.
pub fn resolution_advice(type_a: &str, type_b: &str, dir: &str, distance: f32) -> String {
    resolution_advice_in(type_a, type_b, dir, distance, false)
}

/// The same advice in the language of the interface (`ro` = Romanian); the reports use the English one.
pub fn resolution_advice_in(type_a: &str, type_b: &str, dir: &str, distance: f32, ro: bool) -> String {
    let (side, reason) = preferred_side(type_a, type_b);
    let what = if side == 0 { type_a } else { type_b };
    let fixed = if side == 0 { type_b } else { type_a };
    if ro {
        let reason = match reason {
            "easy to reroute (MEP)" => "ușor de deviat (instalații)",
            "moderate (covering / plate)" => "moderat (finisaj / placă metalică)",
            "moderate (door / window)" => "moderat (ușă / fereastră)",
            "review" => "de verificat",
            "structural — avoid moving" => "structural — evită mutarea",
            _ => "ambele la fel — de verificat",
        };
        return if is_mep(what) {
            format!("Mută {what} cu {distance:.2} m {dir} ({reason}) — conducta / tubulatura poate fi deviată; {fixed} rămâne pe loc.")
        } else if move_difficulty(what) <= 2 {
            format!("Mută {what} cu {distance:.2} m {dir} ({reason}). Verifică să nu apară o coliziune nouă; {fixed} rămâne pe loc.")
        } else {
            format!("{what} este structural ({reason}) — nu îl muta. Mută în schimb {fixed} cu {distance:.2} m {dir} și verifică noua poziție.")
        };
    }
    if is_mep(what) {
        format!("Move {} by {:.2} m {} ({}) — the pipe/duct can be rerouted; keep {} in place.",
            what, distance, dir, reason, fixed)
    } else if move_difficulty(what) <= 2 {
        format!("Move {} by {:.2} m {} ({}). Check that no new clash appears; keep {} in place.",
            what, distance, dir, reason, fixed)
    } else {
        format!("{} is structural ({}) — do not move it. Move {} by {:.2} m {} instead and verify the new position.",
            what, reason, fixed, distance, dir)
    }
}

/// The 8 horizontal directions, with an arrow glyph for the hint label.
const DIRS: [(f32, f32, &str); 8] = [
    (1.0, 0.0, "→"),
    (0.707, 0.707, "↗"),
    (0.0, 1.0, "↑"),
    (-0.707, 0.707, "↖"),
    (-1.0, 0.0, "←"),
    (-0.707, -0.707, "↙"),
    (0.0, -1.0, "↓"),
    (0.707, -0.707, "↘"),
];

/// Try to move `a` away from `b` so that their bounding boxes no longer overlap.
///
/// `step` is the clearance we want around the moved element; `max_dist` is how far
/// we are willing to look. Returns the *closest* free position found (shortest
/// move that resolves the clash), or `None` if no free spot was found nearby.
pub fn suggest_move(
    a_bb: &Aabb,
    b_bb: &Aabb,
    step: f32,
    max_dist: f32,
) -> Option<MoveHint> {
    if !a_bb.is_valid() || !b_bb.is_valid() {
        return None;
    }
    let from = a_bb.center();
    let size = a_bb.size();
    let mut best: Option<MoveHint> = None;

    // increasing radii: prefer the shortest move that clears the clash
    let mut r = step;
    while r <= max_dist {
        for (dx, dy, label) in DIRS {
            let to = Vec3::new(from.x + dx * r, from.y + dy * r, from.z);
            let moved = Aabb {
                min: to - size * 0.5,
                max: to + size * 0.5,
            };
            if !moved.overlaps(b_bb, 0.0) {
                let clearance = moved.dist(b_bb);
                let d = (to - from).length();
                if best.as_ref().is_none_or(|b| d < b.distance) {
                    best = Some(MoveHint {
                        id: ElemId { m: 0, e: 0 }, // filled in by the caller
                        side: 0, reason: "", // filled in by compute_move_hint
                        from,
                        to,
                        distance: d,
                        clearance,
                        dir_label: label,
                    });
                }
            }
        }
        r += step;
    }
    best
}

/// Like `suggest_move`, but checks the candidate against *all* nearby obstacles.
/// Avoids "solving" a clash by moving an element into a third, unrelated wall.
pub fn suggest_move_among(a_bb: &Aabb, obstacles: &[Aabb], step: f32, max_dist: f32) -> Option<MoveHint> {
    if !a_bb.is_valid() { return None; }
    let from = a_bb.center();
    let size = a_bb.size();
    let mut best: Option<MoveHint> = None;
    let mut r = step;
    while r <= max_dist {
        for (dx, dy, label) in DIRS {
            let to = Vec3::new(from.x + dx * r, from.y + dy * r, from.z);
            let moved = Aabb { min: to - size * 0.5, max: to + size * 0.5 };
            if obstacles.iter().all(|o| !moved.overlaps(o, 0.0)) {
                let clearance = obstacles.iter().map(|o| moved.dist(o)).fold(f32::INFINITY, f32::min);
                let d = (to - from).length();
                if best.as_ref().is_none_or(|b| d < b.distance) {
                    best = Some(MoveHint { id: ElemId { m: 0, e: 0 }, side: 0, reason: "", from, to, distance: d, clearance, dir_label: label });
                }
            }
        }
        r += step;
    }
    best
}

/// Vertical fallback checked against all obstacles.
pub fn suggest_move_vertical_among(a_bb: &Aabb, obstacles: &[Aabb], step: f32, max_dist: f32) -> Option<MoveHint> {
    if !a_bb.is_valid() { return None; }
    let from = a_bb.center();
    let size = a_bb.size();
    let mut r = step;
    while r <= max_dist {
        for (dz, label) in [(1.0_f32, "↑ over"), (-1.0_f32, "↓ under")] {
            let to = Vec3::new(from.x, from.y, from.z + dz * r);
            let moved = Aabb { min: to - size * 0.5, max: to + size * 0.5 };
            if obstacles.iter().all(|o| !moved.overlaps(o, 0.0)) {
                let clearance = obstacles.iter().map(|o| moved.dist(o)).fold(f32::INFINITY, f32::min);
                return Some(MoveHint { id: ElemId { m: 0, e: 0 }, side: 0, reason: "", from, to, distance: (to - from).length(), clearance, dir_label: label });
            }
        }
        r += step;
    }
    None
}

/// Vertical fallback: try moving up (over) or down (under) the obstacle. Used
/// when no horizontal position within `max_dist` was free.
pub fn suggest_move_vertical(a_bb: &Aabb, b_bb: &Aabb, step: f32, max_dist: f32) -> Option<MoveHint> {
    if !a_bb.is_valid() || !b_bb.is_valid() {
        return None;
    }
    let from = a_bb.center();
    let size = a_bb.size();
    let mut r = step;
    while r <= max_dist {
        for (dz, label) in [(1.0_f32, "↑ over"), (-1.0_f32, "↓ under")] {
            let to = Vec3::new(from.x, from.y, from.z + dz * r);
            let moved = Aabb { min: to - size * 0.5, max: to + size * 0.5 };
            if !moved.overlaps(b_bb, 0.0) {
                let clearance = moved.dist(b_bb);
                let d = (to - from).length();
                return Some(MoveHint {
                    id: ElemId { m: 0, e: 0 },
                    side: 0, reason: "",
                    from,
                    to,
                    distance: d,
                    clearance,
                    dir_label: label,
                });
            }
        }
        r += step;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bb(cx: f32, cy: f32, cz: f32, sx: f32, sy: f32, sz: f32) -> Aabb {
        let c = Vec3::new(cx, cy, cz);
        let h = Vec3::new(sx, sy, sz) * 0.5;
        Aabb { min: c - h, max: c + h }
    }

    #[test]
    fn finds_the_shortest_horizontal_move() {
        let a = bb(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = bb(1.0, 0.0, 0.0, 1.0, 1.0, 2.0); // touching on +x
        let h = suggest_move(&a, &b, 0.5, 4.0).unwrap();
        // the shortest move clears the clash at the first radius (0.5 m) and goes away from the obstacle (-x)
        assert!((h.distance - 0.5).abs() < 1e-4, "d={}", h.distance);
        assert!(h.to.x < 0.0, "to={:?}", h.to);
        assert!(matches!(h.dir_label, "←" | "↖" | "↙"));
    }

    #[test]
    fn no_free_spot_within_range_returns_none() {
        let a = bb(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = bb(0.0, 0.0, 0.0, 100.0, 100.0, 100.0);
        assert!(suggest_move(&a, &b, 0.5, 4.0).is_none());
    }

    #[test]
    fn avoids_a_third_unrelated_obstacle() {
        let a = bb(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = bb(1.0, 0.0, 0.0, 1.0, 1.0, 2.0);
        let third = bb(-1.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let h = suggest_move_among(&a, &[b, third], 0.5, 4.0).unwrap();
        let moved = bb(h.to.x, h.to.y, h.to.z, 1.0, 1.0, 1.0);
        assert!(!moved.overlaps(&third, 0.0), "moved into a third element: {:?}", h.to);
        assert!(!moved.overlaps(&b, 0.0), "still clashes with B: {:?}", h.to);
    }

    #[test]
    fn vertical_fallback_goes_over() {
        let a = bb(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = bb(0.0, 0.0, 0.0, 100.0, 100.0, 1.0);
        let h = suggest_move_vertical(&a, &b, 0.5, 2.0).unwrap();
        assert!(h.to.z > 0.0);
        assert_eq!(h.dir_label, "↑ over");
    }
}
