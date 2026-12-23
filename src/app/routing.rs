//! Application-side helper for the clash "move suggestion" overlay (0.30.0).
//! Purely informative: it computes where element A could go to clear the clash,
//! without changing the model. The user decides what to do in the authoring tool.

use super::*;

impl App {
    /// The facts the technical advice needs about one element (type, name, box, properties).
    pub fn clash_facts(&self, id: ElemId) -> Option<crate::clash_advice::Facts> {
        let (_, e) = self.elem(id)?;
        Some(crate::clash_advice::Facts::new(&e.ifc_type, &e.name, e.aabb, e.props.iter().map(|p| (&*p.name, &*p.value))))
    }

    /// A clash point in project coordinates (the model origin added back), for the details
    /// panel and the reports: "X 12.345  Y 6.789  Z 3.200 m".
    pub fn clash_coords(&self, p: Vec3) -> String {
        let o = self.origin_f64();
        format!("X {:.3}  Y {:.3}  Z {:.3} m", p.x as f64 + o.x, p.y as f64 + o.y, p.z as f64 + o.z)
    }

    /// The technical recommendation for a clash: reroute / offset / penetration with sizes, in the language
    /// of the interface.
    pub fn clash_advice(&self, ti: usize, i: usize) -> Option<crate::clash_advice::Advice> {
        let r = self.clash.tests.get(ti)?.results.get(i)?;
        if r.b_is_scan {
            return None;
        }
        Some(crate::clash_advice::advise_in(&self.clash_facts(r.a)?, &self.clash_facts(r.b)?, &self.clash_clearances, crate::i18n::is_romanian()))
    }

    /// Nearby bounding boxes of every loaded element except `skip`, within `radius`
    /// of a clash point.
    fn nearby_obstacles(&self, point: Vec3, radius: f32, skip: ElemId) -> Vec<Aabb> {
        let region = Aabb {
            min: point - Vec3::splat(radius),
            max: point + Vec3::splat(radius),
        };
        let mut out = Vec::new();
        for (mi, m) in self.loaded_models() {
            for (e, el) in m.elements.iter().enumerate() {
                let id = ElemId { m: mi as u32, e: e as u32 };
                if id == skip || !el.aabb.is_valid() { continue; }
                if el.aabb.overlaps(&region, 0.0) {
                    out.push(el.aabb);
                }
            }
        }
        out
    }

    /// Focus the camera on the selected clash and put a section box around it,
    /// so the two clashing elements are isolated in the 3D view.
    pub fn focus_clash_with_section(&mut self, ti: usize, i: usize) {
        self.apply(crate::app::Action::FocusClash(ti, i));
        // after FocusClash the selection holds both elements; wrap them in a section box
        let ids: Vec<ElemId> = self.selected.iter().copied().collect();
        let bb = self.ids_aabb(&ids);
        if bb.is_valid() {
            let pad = Vec3::splat((bb.size().length() * 0.02).max(0.05));
            self.section.enabled = true;
            self.section.mode = crate::app::SectionMode::Box;
            self.section.bmin = (bb.min - pad).to_array();
            self.section.bmax = (bb.max + pad).to_array();
            self.colors_dirty = true;
        }
    }

    /// Compute (and cache) the suggestion for the clash currently selected in
    /// Clash Detective. Works for EVERY clash: when the selection changes, the
    /// cache key changes and the suggestion is recomputed once. Within a frame
    /// the cached value is reused, so the whole model is not rescanned 60x/second.
    /// The safety margin comes from Settings › Clash (default 0.3 m).
    pub fn current_move_hint(&self) -> Option<crate::routing::MoveHint> {
        let i = self.cur_result.or_else(|| self.sel_results.iter().next().copied())?;
        let margin = self.settings.clash_ui.move_margin.clamp(0.05, 2.0);
        let msig = self.model_sig();
        if let Some((ci, cm, csig, cached)) = &self.clash.move_hint_cache {
            if *ci == i && (*cm - margin).abs() < 1e-6 && *csig == msig {
                return cached.clone();
            }
        }

        let hint = self.compute_move_hint(i, margin);
        // `self` is borrowed immutably by this method; the caller updates the cache
        // through update_hint_cache() on the next mutable borrow. Store the key here
        // via interior mutability is not needed: see update_hint_cache().
        hint
    }

    /// Recompute and store the cache. Called once per frame from the UI, before drawing.
    /// Computed whenever a clash is selected — the 2D map needs it even when the 3D
    /// overlay is off, so it must not depend on `show_move_hint`.
    pub fn update_hint_cache(&mut self) {
        let Some(i) = self.cur_result.or_else(|| self.sel_results.iter().next().copied()) else { return };
        let margin = self.settings.clash_ui.move_margin.clamp(0.05, 2.0);
        let msig = self.model_sig();
        if let Some((ci, cm, csig, _)) = &self.clash.move_hint_cache {
            if *ci == i && (*cm - margin).abs() < 1e-6 && *csig == msig { return; }
        }
        let hint = self.compute_move_hint(i, margin);
        self.clash.move_hint_cache = Some((i, margin, msig, hint));
    }

    fn compute_move_hint(&self, i: usize, margin: f32) -> Option<crate::routing::MoveHint> {
        let test = self.clash.tests.get(self.cur_test)?;
        let found = test.results.get(i)?;
        let (_, ea) = self.elem(found.a)?;
        let (_, eb) = self.elem(found.b)?;
        if !ea.aabb.is_valid() || !eb.aabb.is_valid() { return None; }

        let obstacles = self.nearby_obstacles(Vec3::from(found.point), 4.0, found.a);
        let mut hint = crate::routing::suggest_move_among(&ea.aabb, &obstacles, margin, 3.0);
        if hint.is_none() {
            hint = crate::routing::suggest_move_vertical_among(&ea.aabb, &obstacles, margin, 3.0);
        }
        let mut hint = hint?;
        hint.id = found.a;
        Some(hint)
    }
}
