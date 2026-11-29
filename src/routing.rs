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
    fn vertical_fallback_goes_over() {
        let a = bb(0.0, 0.0, 0.0, 1.0, 1.0, 1.0);
        let b = bb(0.0, 0.0, 0.0, 100.0, 100.0, 1.0);
        let h = suggest_move_vertical(&a, &b, 0.5, 2.0).unwrap();
        assert!(h.to.z > 0.0);
        assert_eq!(h.dir_label, "↑ over");
    }
}
