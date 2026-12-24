//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    /// Grids / levels of the model in the given slot: from IFC (IfcGrid, IfcBuildingStorey) or, with no levels in the
    /// file, derived from the elements (lowest elevation of each level's elements). Computed once per model.
    pub fn grid_data(&self, slot: usize) -> Arc<GridData> {
        let Some(m) = self.models.get(slot).cloned().flatten() else { return Arc::new(GridData::default()) };
        let key = Arc::as_ptr(&m) as usize;
        if let Some((k, g)) = self.grid_cache.borrow().get(&slot) {
            if *k == key {
                return g.clone();
            }
        }
        let o = self.origin_f64();
        let xf = self.base_models.get(slot).cloned().flatten().map(|b| {
            let x = self.model_xf.get(slot).copied().unwrap_or_default();
            if x.is_identity() { Mat4::IDENTITY } else { self.xf_matrix(&b, &x) }
        });
        let xf = xf.unwrap_or(Mat4::IDENTITY);
        let loc = |p: [f64; 3]| xf.transform_point3((DVec3::from_array(p) - o).as_vec3());
        let mut g = GridData::default();
        if let Some((_, v)) = m.info.iter().find(|(k, _)| k == "~grids") {
            for (t, a, b) in crate::grid_info::parse_grids(v) {
                g.grids.push((t, loc(a), loc(b)));
            }
        }
        if let Some((_, v)) = m.info.iter().find(|(k, _)| k == "~levels") {
            for (n, z) in crate::grid_info::parse_levels(v) {
                g.levels.push((n, loc([o.x, o.y, z]).z));
            }
        }
        if g.levels.is_empty() {
            let mut by: HashMap<&str, f32> = HashMap::new();
            for e in &m.elements {
                if !e.storey.is_empty() && e.aabb.is_valid() {
                    let z = by.entry(e.storey.as_str()).or_insert(f32::INFINITY);
                    *z = z.min(e.aabb.min.z);
                }
            }
            g.levels = by.into_iter().filter(|(_, z)| z.is_finite()).map(|(n, z)| (n.to_string(), z)).collect();
        }
        g.levels.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        let g = Arc::new(g);
        self.grid_cache.borrow_mut().insert(slot, (key, g.clone()));
        g
    }

    /// Grids and levels of all models (levels with the same name only once, identical grids once).
    pub fn scene_grids(&self) -> GridData {
        let mut all = GridData::default();
        // "Use my levels / grids" wins even when the list is empty: an empty list means the user removed them all
        let custom = self.level.custom;
        let my_grids = self.use_user_grids;
        if my_grids {
            let o = self.origin_f64();
            all.grids = self.user_grids.iter().map(|g| (g.name.clone(), Vec3::new((g.a[0] - o.x) as f32, (g.a[1] - o.y) as f32, 0.0), Vec3::new((g.b[0] - o.x) as f32, (g.b[1] - o.y) as f32, 0.0))).collect();
        }
        if custom {
            let oz = self.origin_f64().z;
            all.levels = self.level.user.iter().map(|l| (l.name.clone(), (self.level.zero + l.elev - oz) as f32)).collect();
        }
        for (slot, _) in self.loaded_models() {
            let g = self.grid_data(slot);
            for x in g.grids.iter().filter(|_| !my_grids) {
                if !all.grids.iter().any(|y| y.0 == x.0 && (y.1 - x.1).length() < 0.05 && (y.2 - x.2).length() < 0.05) {
                    all.grids.push(x.clone());
                }
            }
            for l in g.levels.iter().filter(|_| !custom) {
                if !all.levels.iter().any(|y| y.0 == l.0) {
                    all.levels.push(l.clone());
                }
            }
        }
        all.levels.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        all
    }

    /// Location of a point (local coordinates): the nearest grid intersection and the level, e.g. "C-4 / Level 2".
    pub fn grid_location(&self, p: Vec3) -> String {
        let g = self.scene_grids();
        grid_location_in(&g, p)
    }

    /// Grids and levels from the models (without the user's levels).
    pub fn scene_grids_models(&self) -> GridData {
        let mut all = GridData::default();
        for (slot, _) in self.loaded_models() {
            let g = self.grid_data(slot);
            for l in &g.levels {
                if !all.levels.iter().any(|y| y.0 == l.0) {
                    all.levels.push(l.clone());
                }
            }
            all.grids.extend(g.grids.iter().cloned());
        }
        all.levels.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        all
    }

    /// Grids in use now (yours or from the models), in real coordinates - for the editor / export.
    pub fn grids_world(&self) -> Vec<UserGrid> {
        if self.use_user_grids {
            return self.user_grids.clone();
        }
        let o = self.origin_f64();
        self.scene_grids_models().grids.iter().map(|(n, a, b)| UserGrid { name: n.clone(), a: [a.x as f64 + o.x, a.y as f64 + o.y], b: [b.x as f64 + o.x, b.y as f64 + o.y] }).collect()
    }

    /// The axes in plan, as drawn on a grid drawing: north up, a bubble with the tag at both ends, the models' outline.
    pub(crate) fn grids_plan(&self, ui: &mut eframe::egui::Ui) {
        use eframe::egui;
        let size = ui.available_size().max(egui::vec2(260.0, 280.0));
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
        let grids = self.grids_world();
        let o = self.origin_f64();
        let bb = self.scene_aabb();
        let model = bb.is_valid().then(|| (glam::DVec2::new(bb.min.x as f64 + o.x, bb.min.y as f64 + o.y), glam::DVec2::new(bb.max.x as f64 + o.x, bb.max.y as f64 + o.y)));
        let mut points: Vec<glam::DVec2> = grids.iter().flat_map(|g| [glam::DVec2::from(g.a), glam::DVec2::from(g.b)]).collect();
        points.extend(model.iter().flat_map(|m| [m.0, m.1]));
        let Some(first) = points.first().copied() else {
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "No grids yet.", egui::FontId::proportional(13.0), ui.visuals().weak_text_color());
            return;
        };
        let (lo, hi) = points.iter().fold((first, first), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        let span = (hi - lo).max(glam::DVec2::splat(1.0));
        let room = rect.shrink(34.0);
        let k = (room.width() as f64 / span.x).min(room.height() as f64 / span.y);
        let mid = (lo + hi) / 2.0;
        let at = |v: glam::DVec2| room.center() + egui::vec2(((v.x - mid.x) * k) as f32, (-(v.y - mid.y) * k) as f32);
        if let Some((a, b)) = model {
            p.rect_filled(egui::Rect::from_two_pos(at(a), at(b)), 2.0, ui.visuals().faint_bg_color);
        }
        let line = egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(70, 140, 230));
        if grids.is_empty() {
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "No grids yet.", egui::FontId::proportional(13.0), ui.visuals().weak_text_color());
        }
        for g in &grids {
            let (a, b) = (at(glam::DVec2::from(g.a)), at(glam::DVec2::from(g.b)));
            p.extend(egui::Shape::dashed_line(&[a, b], line, 12.0, 4.0));
            let d = (b - a).normalized();
            for c in [a - d * 11.0, b + d * 11.0] {
                p.circle(c, 11.0, ui.visuals().extreme_bg_color, line);
                p.text(c, egui::Align2::CENTER_CENTER, &g.name, egui::FontId::proportional(11.0), ui.visuals().text_color());
            }
        }
    }

    /// The cut plane for the DWG / PDF export when the direction is not "Current".
    /// LOCAL coordinates, as in the camera and the viewport (without origin).
    /// The nearest grid line / level for the cut plane.
    /// Top / Bottom snap to levels; Front / Back / Left / Right to the
    /// grid lines (axes). The plane thus „follows" the grid: move the grid and the plane moves too.
    pub fn snap_cut(&self, axis: usize, v: f32) -> f32 {
        if !self.settings.snap_cut_to_grid {
            return v;
        }
        let g = self.scene_grids();
        let mut cands: Vec<f32> = Vec::new();
        if axis == 2 {
            cands.extend(g.levels.iter().map(|(_, z)| *z));
        } else {
            for (_, a, b) in &g.grids {
                if axis == 0 && (a.x - b.x).abs() < 0.01 {
                    cands.push(a.x); // vertical line in plan (constant X)
                }
                if axis == 1 && (a.y - b.y).abs() < 0.01 {
                    cands.push(a.y); // horizontal line (constant Y)
                }
            }
        }
        cands.into_iter().min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v)
    }

    pub fn cad_cut_plane(&self) -> Option<(usize, f32)> {
        use crate::app::CadView;
        let view = self.settings.cad_view;
        // In "Current" mode, if the section is a Box, the cut plane used for
        // export is the horizontal plane at level + 1.2 m (as in Revit plans).
        if view == crate::app::CadView::Current {
            if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
                let (a, b) = (self.section.bmin, self.section.bmax);
                // NO grid snapping in box mode: the plane stays EXACTLY where the
                // user put it (even on the box face), and the export cuts exactly there.
                let z = (a[2] + self.settings.section_cut_offset.max(0.01)).min(b[2] - 0.01).max(a[2] + 0.01);
                return Some((2, z));
            }
            return None;
        }
        let a = view.axis()?;
        let bb = self.scene_aabb();
        if !bb.is_valid() {
            return None;
        }
        let t = self.settings.cad_view_pos.clamp(0.0, 1.0);
        // WHEN THE SECTION BOX IS ACTIVE, the named views are positioned on the
        // BOX FACES (not on the scene): Top = the top face of the box, Front = the
        // front face etc. Drag the box face with the arrow -> the plane follows it.
        let (lo, hi) = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
            (self.section.bmin[a], self.section.bmax[a])
        } else {
            (bb.min[a], bb.max[a])
        };
        // Opposite directions must give DIFFERENT planes; then the plane
        // snaps to the nearest grid line / level.
        let raw = match view {
            CadView::Front => lo + (hi - lo) * t,
            CadView::Back => hi - (hi - lo) * t,
            CadView::Left => lo + (hi - lo) * t,
            CadView::Right => hi - (hi - lo) * t,
            CadView::Top => hi - (hi - lo) * t,
            CadView::Bottom => lo + (hi - lo) * t,
            CadView::Current => unreachable!(),
        };
        // When the box is active, the plane is exactly a FACE of the box: exactly where the
        // user put the box, with no grid snapping. Without a box, it snaps.
        let value = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box { raw } else { self.snap_cut(a, raw) };
        Some((a, value))
    }

    /// Computes the actual SECTION: the intersection of the triangles with the plane,
    /// strictly limited to the box. Returns the 3D segments on the plane (the same ones
    /// the DWG export writes), so we can draw them in the viewport.
    pub fn section_cut_lines(&self, axis: usize, value: f32) -> Vec<(Vec3, Vec3)> {
        if !self.section.enabled || self.section.mode != crate::app::SectionMode::Box {
            return Vec::new();
        }
        let (bmin, bmax) = (self.section.bmin, self.section.bmax);
        let mut out = Vec::new();
        for (_, m) in self.loaded_models() {
            for e in &m.elements {
                if e.tri_count == 0 {
                    continue;
                }
                if (0..3).any(|d| e.aabb.min[d] > bmax[d] || e.aabb.max[d] < bmin[d]) {
                    continue;
                }
                for t in e.tri_start..e.tri_start + e.tri_count {
                    let i = t as usize * 3;
                    let (Some(a), Some(b), Some(c)) = (m.pos.get(i).copied(), m.pos.get(i + 1).copied(), m.pos.get(i + 2).copied()) else { continue };
                    let d = [a[axis] - value, b[axis] - value, c[axis] - value];
                    let mut pts: Vec<Vec3> = Vec::with_capacity(2);
                    for (p, q, dp, dq) in [(a, b, d[0], d[1]), (b, c, d[1], d[2]), (c, a, d[2], d[0])] {
                        if (dp < 0.0) != (dq < 0.0) {
                            let k = dp / (dp - dq);
                            pts.push(p + (q - p) * k);
                        }
                    }
                    if pts.len() == 2 && (pts[0] - pts[1]).length_squared() > 1e-8
                        && (0..3).all(|ax| pts.iter().all(|p| p[ax] >= bmin[ax] - 1e-3 && p[ax] <= bmax[ax] + 1e-3)) {
                            out.push((pts[0], pts[1]));
                        }
                    if out.len() >= 60000 {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// The geometry edges lying BEHIND the cut plane, between the plane and
    /// the opposite wall of the box, projected ONTO the plane. Drawn dotted in 3D
    /// and written on the BEHIND layer (HIDDEN linetype) in DWG.
    /// `sign`: +1 if „behind" means a larger coordinate on the cut axis.
    pub fn section_behind_edges(&self, axis: usize, value: f32, sign: f32) -> Vec<(Vec3, Vec3)> {
        if !self.section.enabled || self.section.mode != crate::app::SectionMode::Box {
            return Vec::new();
        }
        let (bmin, bmax) = (self.section.bmin, self.section.bmax);
        let mut out: Vec<(Vec3, Vec3)> = Vec::new();
        let mut seen: std::collections::HashSet<[i32; 6]> = std::collections::HashSet::new();
        for (_, m) in self.loaded_models() {
            for e in &m.elements {
                if e.tri_count == 0 {
                    continue;
                }
                if (0..3).any(|d| e.aabb.min[d] > bmax[d] || e.aabb.max[d] < bmin[d]) {
                    continue;
                }
                for t in e.tri_start..e.tri_start + e.tri_count {
                    let i = t as usize * 3;
                    let (Some(a), Some(b), Some(c)) = (m.pos.get(i).copied(), m.pos.get(i + 1).copied(), m.pos.get(i + 2).copied()) else { continue };
                    for (p, q) in [(a, b), (b, c), (c, a)] {
                        let dp = sign * (p[axis] - value);
                        let dq = sign * (q[axis] - value);
                        if dp <= 1e-4 && dq <= 1e-4 {
                            continue;
                        }
                        // the rear part of the edge (if it crosses the plane, we clip it at the plane)
                        let (pp0, qq0) = if dp > 1e-4 && dq > 1e-4 {
                            (p, q)
                        } else if dp > 1e-4 {
                            let t = dp / (dp - dq);
                            (p, p + (q - p) * t)
                        } else {
                            let t = dp / (dp - dq);
                            (q + (p - q) * t, q)
                        };
                        let (mut pp, mut qq) = (pp0, qq0);
                        pp[axis] = value;
                        qq[axis] = value;
                        // STRICT: both ends must be inside the box (all 3 axes)
                        if (0..3).any(|d| pp[d] < bmin[d] - 1e-3 || pp[d] > bmax[d] + 1e-3 || qq[d] < bmin[d] - 1e-3 || qq[d] > bmax[d] + 1e-3) {
                            continue;
                        }
                        let key = [
                            (pp.x * 1000.0).round() as i32, (pp.y * 1000.0).round() as i32, (pp.z * 1000.0).round() as i32,
                            (qq.x * 1000.0).round() as i32, (qq.y * 1000.0).round() as i32, (qq.z * 1000.0).round() as i32,
                        ];
                        if seen.insert(key) {
                            out.push((pp, qq));
                        }
                        if out.len() >= 40000 {
                            return out;
                        }
                    }
                }
            }
        }
        out
    }

    /// The cut of the current section (plan / level) as 2D lines in DWG (built-in writer) or DXF:
    /// one layer per element type (Walls, Doors, IfcColumn...), real coordinates in metres.
    /// Builds EXACTLY the 2D drawing of the cut: segments (layer, x1,y1,x2,y2) + texts.
    /// Used both by the DWG / PDF export and by the preview window; only the labels depend on the scale (the window
    /// and the PDF: that of the sheet, model space: 1:100).
    pub fn section_drawing(&self) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        self.section_drawing_view(self.settings.cad_view, false, None, true)
    }

    /// The 2D View window: the same drawing, but a change of the box does not wait for the edges beyond the cut
    /// (~0.5 s on a large model): they are computed on a thread and the previous ones stay until then.
    /// The window asks for it on every frame, so the drawing is kept until something in it changes.
    pub fn section_drawing_live(&self) -> Option<Arc<LiveDrawing>> {
        use std::hash::{Hash, Hasher};
        let hash = |h: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
            let mut s = std::collections::hash_map::DefaultHasher::new();
            h(&mut s);
            s.finish()
        };
        // the order of a set changes from run to run: the sum does not depend on it
        let hidden = self.hidden.iter().fold(0u64, |a, id| a.wrapping_add(hash(&|s| id.hash(s))));
        // the edges come from a thread: when they arrive (another result in the slot) the drawing is made again
        let edges_now = self.hlr_cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|(k, r)| (hash(&|s| k.hash(s)), Arc::as_ptr(r) as usize));
        let key = format!(
            "{:?}|{:?}|{:?}|{hidden}|{edges_now:?}|{:?}|{}|{:?}|{:?}|{}",
            (self.section.enabled, self.section.mode, self.section.bmin, self.section.bmax, &self.section.planes),
            (self.cad_visible_edges, self.cad_hidden_edges, self.cad_hatch, self.cad_dims, self.cad_levels, self.cad_annotate, self.cad_sheet, self.cad_u),
            self.loaded_models().map(|(i, m)| (i, Arc::as_ptr(m) as usize)).collect::<Vec<_>>(),
            self.title_block,
            serde_json::to_string(&self.settings).unwrap_or_default(),
            self.grids_world(),
            self.scene_grids().levels,
            self.origin_f64(),
        );
        if let Some((k, d)) = self.live_cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *k == key {
                return d.clone();
            }
        }
        let edges = Edges { visible: self.cad_visible_edges, hidden: self.cad_hidden_edges, depth_below: 0.0, cloud_lines: true, live: true };
        let d = self.section_drawing_view_with(self.settings.cad_view, false, None, edges).map(Arc::new);
        *self.live_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, d.clone()));
        d
    }

    /// True while the edges of the 2D View or the Clash Map are computed on a thread (the window repaints until they arrive).
    pub fn section_edges_busy(&self) -> bool {
        [&self.hlr_busy, &self.hlr_busy_map].iter().any(|b| b.lock().unwrap_or_else(|e| e.into_inner()).is_some())
    }

    /// The same cut for the Multi-view: a point cloud stays as dots there (the contour lines are for the 2D section).
    pub fn section_drawing_dots(&self) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        self.section_drawing_view(self.settings.cad_view, false, None, false)
    }

    /// The Clash Map sheet: always a TOP plan, cut at the plan height above the floor
    /// of the section box. It neither reads nor changes Settings > 2D view, so the 2D
    /// Drawing Preview keeps its own direction and position while the Clash Map is open.
    /// If the configured height misses the model (a very small offset, or a box that
    /// starts below the model), try a proper plan height before giving up.
    /// Opening the Clash Map (or selecting a clash on another storey): a section box over the
    /// storey of clash `i` - the whole floor plan, from the level up to the top plane just above
    /// the clash. The top plane is the plan cut, so the 3D view and the 2D sheet agree; the
    /// slider moves it. The user's own section is saved once and restored on close.
    pub fn clash_map_setup(&mut self, ti: usize, i: usize) {
        let Some(p) = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| Vec3::from(r.point)) else { return };
        let bb = self.scene_aabb();
        if !bb.is_valid() || !p.is_finite() {
            return;
        }
        if self.clash_map_saved_section.is_none() {
            self.clash_map_saved_section = Some(self.section.clone());
        }
        let levels = self.scene_grids().levels;
        let (floor, ceil, _) = level_band(&levels, p.z, bb.min.z, bb.max.z);
        let floor = floor - 0.01;
        // the cut plane like a floor plan (1.2 m above the level), but always above the clash so the
        // clash is on the plan; never above the storey (the slab above would cover everything)
        let top = (p.z + 0.15).max(floor + 1.2).min(ceil - 0.02).max(floor + 0.3);
        self.clash_map_band = Some((floor, ceil));
        // the cut plane IS the top face of the cube (green); the cube's top arrow and the slider move it
        self.section.enabled = true;
        self.section.mode = crate::app::SectionMode::Box;
        self.section.bmin = [bb.min.x - 0.5, bb.min.y - 0.5, floor];
        self.section.bmax = [bb.max.x + 0.5, bb.max.y + 0.5, top];
        // the 2D View settings (Settings > 2D view, section_cut_offset) are NOT touched: the Clash Map
        // keeps its cut in its own section box
        self.colors_dirty = true;
    }

    /// The slider: moves the TOP of the cube (= the cut plane, green) - height above the cube bottom.
    pub fn clash_map_set_top(&mut self, height_above_floor: f32) {
        if self.clash_map_band.is_none() {
            return;
        }
        let h = height_above_floor.clamp(0.05, self.clash_map_max_height());
        self.section.bmax[2] = self.section.bmin[2] + h;
        self.colors_dirty = true;
    }

    /// How high the cube top can go above its bottom: up to the top of the model, not only to the next
    /// level - split-level models (mezzanines, "TOS" levels) have storeys of 1.5 m, and the cut must
    /// still reach any height (the slider stopped at the storey top).
    pub fn clash_map_max_height(&self) -> f32 {
        let bb = self.scene_aabb();
        let top = if bb.is_valid() { bb.max.z.max(self.section.bmax[2]) } else { self.section.bmax[2] };
        (top + 0.05 - self.section.bmin[2]).max(0.05)
    }

    /// The cut plane (local z): the top face of the cube, just under it.
    pub fn clash_map_cut_z(&self) -> Option<f32> {
        self.clash_map_band?;
        let (lo, hi) = (self.section.bmin[2], self.section.bmax[2]);
        Some((hi - 0.005).max(lo + 0.05))
    }

    /// The height of the cube top above its bottom (the slider value), read from the cube itself, so
    /// dragging the cube's top arrow in 3D and the slider always agree.
    pub fn clash_map_top_height(&self) -> Option<f32> {
        self.clash_map_band?;
        Some((self.section.bmax[2] - self.section.bmin[2]).max(0.0))
    }

    /// Closing the Clash Map gives the user's section back.
    pub fn clash_map_teardown(&mut self) {
        if self.clash_map_band.take().is_some() {
            if let Some(s) = self.clash_map_saved_section.take() {
                self.section = s;
            }
            self.colors_dirty = true;
        }
        self.clash_map_saved_section = None;
    }

    /// The z range in which clashes are shown on the map: the whole storey while the Clash
    /// Map owns the section (clashes above the top plane are still on this storey), otherwise
    /// the user's section box.
    pub fn clash_map_zrange(&self) -> Option<(f32, f32)> {
        if self.clash_map_band.is_some() {
            // top-down: the clashes between the cube bottom and its top face (what the plan shows)
            return Some((self.section.bmin[2], self.section.bmax[2]));
        }
        (self.section.enabled && self.section.mode == crate::app::SectionMode::Box).then_some((self.section.bmin[2], self.section.bmax[2]))
    }

    pub fn clash_map_drawing(&mut self) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        self.clash_map_drawing_with(PLAN_EDGES)
    }

    /// The Clash Map window: a moved cut does not wait for the edges of the plan (~0.4 s on a large model),
    /// they come from a thread and the previous ones stay until then.
    pub fn clash_map_drawing_live(&mut self) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        self.clash_map_drawing_with(Edges { live: true, ..PLAN_EDGES })
    }

    fn clash_map_drawing_with(&mut self, edges: Edges) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        let (floor, ceil) = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
            (self.section.bmin[2], self.section.bmax[2])
        } else {
            let bb = self.scene_aabb();
            if bb.is_valid() { (bb.min.z, bb.max.z) } else { (0.0, 10.0) }
        };
        let span = (ceil - floor).max(0.0);
        let box_rect = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
            let o = self.origin_f64();
            Some([self.section.bmin[0] as f64 + o.x, self.section.bmin[1] as f64 + o.y,
                  self.section.bmax[0] as f64 + o.x, self.section.bmax[1] as f64 + o.y])
        } else {
            None
        };
        // the cut plane is the top of the Clash Map box (its slider); the other heights are fallbacks
        // when nothing is cut there
        let mut candidates = vec![
            self.clash_map_cut_z().unwrap_or(floor + (span * 0.12).clamp(0.4, 1.2)),
            floor + (span * 0.12).clamp(0.4, 1.2),
            floor + span * 0.4,
            ceil - 0.01,
        ];
        candidates.dedup_by(|a, b| (*a - *b).abs() < 0.02);
        for z in candidates {
            if let Some((segs, texts, axis, value)) = self.section_drawing_view_with(crate::app::CadView::Top, true, Some(z), edges) {
                if let Some(r) = box_rect {
                    // only what is inside the section-box cube (grids and dimensions included)
                    let clipped = clip_cad_segs_to_rect(segs.clone(), r);
                    let pad = 1e-3;
                    let clipped_texts: Vec<_> = texts.iter().filter(|t| {
                        t.x >= r[0] - pad && t.x <= r[2] + pad && t.y >= r[1] - pad && t.y <= r[3] + pad
                    }).cloned().collect();
                    // fall back to the full (unclipped) plan when the cut misses the box,
                    // so the sheet is never empty of geometry
                    if !clipped.is_empty() {
                        return Some((clipped, clipped_texts, axis, value));
                    }
                    return Some((segs, texts, axis, value));
                }
                return Some((segs, texts, axis, value));
            }
        }
        // last resort: a full plan ignoring the section box, so the sheet is never empty
        let was_enabled = self.section.enabled;
        self.section.enabled = false;
        let res = self.section_drawing_view_with(crate::app::CadView::Top, true, None, edges);
        self.section.enabled = was_enabled;
        res
    }

    /// The 2D View drawing: its own edge settings (Settings > 2D view), unchanged.
    fn section_drawing_view(&self, view: crate::app::CadView, plan: bool, z_override: Option<f32>, cloud_lines: bool) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        self.section_drawing_view_with(view, plan, z_override, Edges { visible: self.cad_visible_edges, hidden: self.cad_hidden_edges, depth_below: 0.0, cloud_lines, live: false })
    }

    fn section_drawing_view_with(&self, view: crate::app::CadView, plan: bool, z_override: Option<f32>, edges: Edges) -> Option<(CadSegs, Vec<CadText>, usize, f32)> {
        if !plan && view == crate::app::CadView::Current && !self.section.enabled {
            return None;
        }
        // the cut plane: the axis (0 = X, 1 = Y, 2 = Z), the value (local coordinates) and the zone (box only)
        type SectionCut = (usize, f32, Option<([f32; 3], [f32; 3])>);
        let (axis, value, clip): SectionCut = if plan {
            // Clash Map: a real plan cut through the section box (bottom + offset), not the
            // top face of the box. "Top" only selects the projection direction below.
            let box_clip = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
                Some((self.section.bmin, self.section.bmax))
            } else {
                None
            };
            let z = z_override.unwrap_or_else(|| match box_clip {
                Some((a, b)) => (a[2] + self.settings.section_cut_offset.max(0.01)).min(b[2] - 0.01).max(a[2] + 0.01),
                None => {
                    let bb = self.scene_aabb();
                    if bb.is_valid() { bb.min.z + self.settings.section_cut_offset.max(0.01) } else { self.settings.section_cut_offset.max(0.01) }
                }
            });
            (2, z, box_clip)
        } else if view.axis().is_some() {
            let (a, v) = self.cad_cut_plane()?;
            let box_clip = if self.section.enabled && self.section.mode == crate::app::SectionMode::Box {
                Some((self.section.bmin, self.section.bmax))
            } else {
                None
            };
            (a, v, box_clip)
        } else {
            match self.section.mode {
            SectionMode::Box => {
                let (a, b) = (self.section.bmin, self.section.bmax);
                let z = self.cad_cut_plane().map(|(_, v)| v).unwrap_or(a[2] + 1.2);
                (2, z, Some((a, b)))
            }
            SectionMode::Planes => {
                let p = self.section.planes.iter().find(|p| p.enabled)?;
                let axis = match p.dir { 0 | 1 => 2, 2 | 3 => 0, _ => 1 };
                (axis, p.offset, None)
            }
            }
        };
        let o = self.origin_f64();
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().map(|(i, m)| (i, m.clone())).collect();
        // (layer, x1, y1, x2, y2) in sheet coordinates
        let mut segs: CadSegs = Vec::new();
        // the cut elements: (first segment, past the last, hatched, label)
        let mut cut_elems: Vec<(usize, usize, bool, Option<String>)> = Vec::new();
        // from the back / right the horizontal axis is flipped (as in the view from that direction)
        let mirror = view.mirrored();
        let to2d = |p: Vec3| -> [f64; 2] {
            let w = [p.x as f64 + o.x, p.y as f64 + o.y, p.z as f64 + o.z];
            let mut r = match axis {
                2 => [w[0], w[1]],
                0 => [w[1], w[2]],
                _ => [w[0], w[2]],
            };
            if mirror {
                r[0] = -r[0];
            }
            r
        };
        // an element enters the section only if its AABB touches the box AND the plane
        let in_box = |e: &crate::model::Element| match clip {
            Some((a, b)) => (0..3).all(|d| e.aabb.min[d] <= b[d] + 1e-3 && e.aabb.max[d] >= a[d] - 1e-3),
            None => true,
        };
        // exact clipping of each segment at the box boundary (slab method):
        // we do not reject the segment if it is outside, we shorten it up to the wall
        let clip_seg = |p: Vec3, q: Vec3| -> Option<(Vec3, Vec3)> {
            let (a, b) = clip?;
            let d = q - p;
            let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
            for ax in 0..3 {
                if d[ax].abs() < 1e-9 {
                    if p[ax] < a[ax] - 1e-3 || p[ax] > b[ax] + 1e-3 {
                        return None;
                    }
                } else {
                    let mut lo = (a[ax] - 1e-3 - p[ax]) / d[ax];
                    let mut hi = (b[ax] + 1e-3 - p[ax]) / d[ax];
                    if lo > hi {
                        std::mem::swap(&mut lo, &mut hi);
                    }
                    t0 = t0.max(lo);
                    t1 = t1.min(hi);
                    if t0 > t1 {
                        return None;
                    }
                }
            }
            Some((p + d * t0, p + d * t1))
        };
        for (mi, m) in &models {
            if m.cloud.is_some() {
                continue;
            }
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: *mi as u32, e: ei as u32 };
                if e.tri_count == 0 || e.default_hidden || self.hidden.contains(&id) || !in_box(e) {
                    continue;
                }
                if e.aabb.min[axis] > value || e.aabb.max[axis] < value {
                    continue;
                }
                let layer = cad_layer(if e.ifc_type.is_empty() { "Model" } else { &e.ifc_type });
                let first = segs.len();
                for t in e.tri_start..e.tri_start + e.tri_count {
                    let i = t as usize * 3;
                    let (Some(a), Some(b), Some(c)) = (m.pos.get(i).copied(), m.pos.get(i + 1).copied(), m.pos.get(i + 2).copied()) else { continue };
                    let d = [a[axis] - value, b[axis] - value, c[axis] - value];
                    let mut pts: Vec<Vec3> = Vec::with_capacity(2);
                    for (p, q, dp, dq) in [(a, b, d[0], d[1]), (b, c, d[1], d[2]), (c, a, d[2], d[0])] {
                        if (dp < 0.0) != (dq < 0.0) {
                            let t = dp / (dp - dq);
                            pts.push(p + (q - p) * t);
                        }
                    }
                    if pts.len() == 2 && (pts[0] - pts[1]).length_squared() > 1e-8 {
                        let (c0, c1) = match clip_seg(pts[0], pts[1]) {
                            Some(v) => v,
                            None => continue,
                        };
                        if (c0 - c1).length_squared() <= 1e-8 {
                            continue;
                        }
                        let (p, q) = (to2d(c0), to2d(c1));
                        segs.push((layer.clone(), [p[0], p[1], q[0], q[1]]));
                    }
                }
                if segs.len() > first {
                    let tag = if axis == 2 { cut_tag(e) } else { None };
                    cut_elems.push((first, segs.len(), cut_is_hatched(&e.ifc_type), tag));
                }
            }
        }
        // The projection beyond the cut plane, like a drawing view in Inventor: the real edges of the
        // shape (without the mesh diagonals), visible ones with a solid line, hidden ones with a dashed line.
        if edges.visible || edges.hidden {
            // the plan looks down past the box floor (depth_below), so the slab the storey stands on
            // is drawn even when the level line sits above its top face
            let pclip = clip.map(|(a, mut b)| {
                let mut a = a;
                a[2] -= edges.depth_below;
                b[2] = b[2].max(a[2]);
                (a, b)
            });
            segs.extend(self.section_projection(view, axis, value, pclip, &models, &to2d, edges));
        }
        // point clouds: contour dots on their own layer, added after everything above (nothing there is changed)
        if !plan {
            segs.extend(self.cloud_contour(axis, value, clip, &models, &to2d, edges.cloud_lines));
        }
        if segs.is_empty() {
            return None;
        }
        // the full plan: hatching on the cut elements, labels (doors, windows, walls), grids with dimensions, levels on sections.
        // Text / bubble sizes are in paper mm: u = metres per mm (sheet scale, or 1:100 in Model space).
        let mut texts: Vec<CadText> = Vec::new();
        if self.cad_annotate {
            // doors / windows first (their numbers matter), then the walls
            let mut cut_elems = cut_elems;
            cut_elems.sort_by_key(|c| c.3.as_ref().map(|_| 0).unwrap_or(1) + if c.2 { 1 } else { 0 });
            // `few`: more labels than the sheet has room for - only those with free paper next to their element
            let annotate = |u: f64, few: bool| -> (CadSegs, Vec<CadText>) {
            let mut texts: Vec<CadText> = Vec::new();
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for (_, p) in &segs {
                x0 = x0.min(p[0]).min(p[2]);
                y0 = y0.min(p[1]).min(p[3]);
                x1 = x1.max(p[0]).max(p[2]);
                y1 = y1.max(p[1]).max(p[3]);
            }
            let mut extra: CadSegs = Vec::new();
            let mut labels = crate::app::LabelPlacer::new(&segs, 3.2 * u);
            // the grids first: their bubbles have a fixed place, the labels go around them
            let grids = self.grids_world();
            if axis == 2 {
                plan_grid_annotations(&grids, u, &mut extra, &mut texts);
                for t in &texts {
                    if t.layer == "GRID_TEXT" {
                        let (cx, cy) = (t.x + text_w(&t.s, t.mm, u) / 2.0, t.y + 1.25 * u);
                        let half = (text_w(&t.s, t.mm, u) * 0.35).max(4.5 * u);
                        labels.keep_free([cx - half, cy - 4.5 * u, cx + half, cy + 4.5 * u]);
                    }
                }
            }
            for (a, b, hatch, tag) in &cut_elems {
                let own: Vec<[f64; 4]> = segs[*a..*b].iter().map(|s| s.1).collect();
                if *hatch && self.cad_hatch {
                    extra.extend(hatch_lines(&own, 1.5 * u).into_iter().map(|h| ("HATCH".to_string(), h)));
                }
                if let Some(tag) = tag {
                    if own.is_empty() {
                        continue;
                    }
                    // outside the element, on free paper, with an arrow to it
                    // the shelf under the text: a proportional font is narrower than the width kept free by `text_w`
                    let w = text_w(tag, 2.5, u) * 0.75;
                    let place = if few { labels.try_place(&own, w, 3.2 * u, 8) } else { Some(labels.place(&own, w, 3.2 * u)) };
                    let Some((at, leader)) = place else { continue };
                    extra.extend(leader.into_iter().map(|l| ("LEADERS".to_string(), l)));
                    texts.push(CadText::new("TAGS", at[0], at[1], 2.5, 0.0, tag.clone()));
                }
            }
            if axis != 2 {
                let oz = self.origin_f64().z;
                let levels: Vec<(String, f64)> = self.scene_grids().levels.iter().map(|(n, z)| (n.clone(), *z as f64 + oz)).collect();
                let o = self.origin_f64();
                let world = value as f64 + if axis == 0 { o.x } else { o.y };
                section_annotations(&levels, &grids, axis, world, [x0, y0, x1, y1], u, self.cad_dims, self.cad_levels, &mut extra, &mut texts);
            }
            (extra, texts)
            };
            // on a sheet the labels are sized for its scale, and the scale must leave room for the labels: from the
            // scale of the lines alone, then again with the labels until it stops changing (a step or two)
            let (extra, t) = if self.cad_sheet || (edges.live && !plan) {
                let extent = segs.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (_, p)| [b[0].min(p[0]).min(p[2]), b[1].min(p[1]).min(p[3]), b[2].max(p[0]).max(p[2]), b[3].max(p[1]).max(p[3])]);
                let extent = [(String::new(), extent)];
                let mut scale = crate::app::sheet_fit(&extent, &[], &self.title_block).0;
                // the labels may make the drawing smaller, but not a dot in the middle of them: the next round scale
                // (1:200 -> 1:500 is the largest step)
                let most = scale.saturating_mul(5) / 2;
                // labels which would take over a quarter of the sheet (a whole block of flats on an A3): the ones that fit
                let (sw, sh) = crate::pdf::paper_mm(&self.title_block.paper);
                let area: f64 = cut_elems.iter().filter_map(|c| c.3.as_ref()).map(|t| text_w(t, 2.5, 1.0) * 5.0).sum();
                let (base, mut few) = (scale, area > sw * sh * 0.25);
                let mut r = annotate(scale as f64 / 1000.0, few);
                for _ in 0..4 {
                    // only the extent of the lines matters for the scale: one diagonal stands for all of them
                    let all: CadSegs = extent.iter().chain(r.0.iter()).cloned().collect();
                    let next = crate::app::sheet_fit(&all, &r.1, &self.title_block).0;
                    if next == scale {
                        break;
                    }
                    if next >= 2 * base && !few {
                        few = true;
                        r = annotate(scale as f64 / 1000.0, few);
                        continue;
                    }
                    if next > most {
                        break;
                    }
                    scale = next;
                    r = annotate(scale as f64 / 1000.0, few);
                }
                r
            } else {
                annotate(self.cad_u, false)
            };
            segs.extend(extra);
            texts = t;
        }
        Some((segs, texts, axis, value))
    }

    /// The point clouds in the 2D drawings: the points that lie in a slab around the cut plane, as dots on the CLOUD
    /// layer. In the 2D section (`lines`) they also become the contour lines of what the plane cuts - straight lines
    /// with closed corners, from `crate::cloud2d` - on the CLOUD_LINES layer; the slab (thickness), the tolerance and the
    /// noise filter are set in Settings. The Multi-view and the Clash Map keep the plain dots. No hidden lines: a scan
    /// has no surfaces to hide behind. Models without a point cloud add nothing, so the mesh drawing (cut lines, edges,
    /// hatch) is exactly what it was.
    fn cloud_contour(&self, axis: usize, value: f32, clip: Option<([f32; 3], [f32; 3])>, models: &[(usize, Arc<Model>)], to2d: &dyn Fn(Vec3) -> [f64; 2], lines: bool) -> CadSegs {
        /// the cell of the dots: one dot per 1 cm
        const CELL: f64 = 0.01;
        const MAX_DOTS: usize = 400_000;
        /// a scan of a whole building has far more cells than the drawing can use: the grid stops here
        const MAX_CELLS: usize = 6_000_000;
        /// the length of a dot (m): a tiny dash, a point in the 2D view and in the DWG
        const DOT: f64 = 0.004;
        let s = &self.settings;
        // the same cut and settings as the last time: the same drawing (a frame must not redo the lines)
        let key = format!(
            "{axis}|{value:.4}|{clip:?}|{lines}|{}|{}|{}|{}|{}|{}|{}",
            s.cloud_slab_cm,
            s.cloud_lines,
            s.cloud_dots,
            s.cloud_tol_cm,
            s.cloud_noise,
            self.hidden.len(),
            models.iter().map(|(i, m)| format!("{i}:{:p}", Arc::as_ptr(m))).collect::<Vec<_>>().join(",")
        );
        if let Some((k, v)) = self.cloud_cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            if *k == key {
                return v.clone();
            }
        }
        // half the thickness of the slab around the cut plane (m); the other drawings keep 5 cm
        let slab = if lines { (s.cloud_slab_cm.clamp(1.0, 300.0) / 200.0).max(0.005) } else { 0.05 };
        let want_dots = !lines || s.cloud_dots;
        let want_lines = lines && s.cloud_lines;
        let mut grid = crate::cloud2d::Grid::new(CELL);
        for (mi, m) in models {
            let Some(pc) = &m.cloud else { continue };
            for &(ei, start, n) in &pc.scans {
                let id = ElemId { m: *mi as u32, e: ei };
                if self.hidden.contains(&id) || m.elements.get(ei as usize).is_none_or(|e| e.default_hidden) {
                    continue;
                }
                let end = ((start + n) as usize).min(pc.pos.len());
                for p in &pc.pos[(start as usize).min(end)..end] {
                    if (p[axis] - value).abs() > slab {
                        continue;
                    }
                    if let Some((a, b)) = clip {
                        if (0..3).any(|d| p[d] < a[d] - 1e-3 || p[d] > b[d] + 1e-3) {
                            continue;
                        }
                    }
                    grid.add(to2d(*p));
                    if grid.len() >= MAX_CELLS {
                        break;
                    }
                }
            }
        }
        if grid.is_empty() {
            return Vec::new();
        }
        let opts = crate::cloud2d::Opts::from_settings(s.cloud_tol_cm, s.cloud_noise);
        let d = crate::cloud2d::draw(&grid, &opts, want_dots, want_lines, MAX_DOTS);
        let mut out: CadSegs = Vec::with_capacity(d.dots.len() + d.lines.len());
        for q in &d.dots {
            out.push(("CLOUD".to_string(), [q[0], q[1], q[0] + DOT, q[1]]));
        }
        for l in &d.lines {
            out.push(("CLOUD_LINES".to_string(), *l));
        }
        *self.cloud_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, out.clone()));
        out
    }

    /// Visible / hidden lines beyond the cut plane (VISIBLE / HIDDEN layers), with a cache:
    /// the computation (depth buffer + edges) is redone only when the view or the models change.
    #[allow(clippy::too_many_arguments)]
    fn section_projection(
        &self,
        view: crate::app::CadView,
        axis: usize,
        value: f32,
        clip: Option<([f32; 3], [f32; 3])>,
        models: &[(usize, Arc<Model>)],
        to2d: &dyn Fn(Vec3) -> [f64; 2],
        edges: Edges,
    ) -> CadSegs {
        use crate::app::CadView;
        // viewing direction: what is "beyond" the plane (the chosen box face looks toward its interior)
        let sign = match view {
            CadView::Top => -1.0,
            CadView::Bottom => 1.0,
            CadView::Front | CadView::Left => 1.0,
            CadView::Back | CadView::Right => -1.0,
            CadView::Current => if axis == 2 { -1.0 } else { 1.0 },
        };
        let (bmin, bmax) = match clip {
            Some((a, b)) => (Vec3::from(a), Vec3::from(b)),
            None => {
                let bb = self.scene_aabb();
                if !bb.is_valid() {
                    return Vec::new();
                }
                (bb.min, bb.max)
            }
        };
        let key = format!(
            "{axis}|{value:.4}|{sign}|{bmin:?}|{bmax:?}|{}|{}|{}|{}",
            edges.visible,
            edges.hidden,
            self.hidden.len(),
            models.iter().map(|(i, m)| format!("{i}:{:p}", Arc::as_ptr(m))).collect::<Vec<_>>().join(",")
        );
        // the Clash Map plan (the only drawing that looks below the box floor) has its own cache slot
        let (cache, busy) = if edges.depth_below > 0.0 { (&self.hlr_cache_map, &self.hlr_busy_map) } else { (&self.hlr_cache, &self.hlr_busy) };
        let cached = cache.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let hv = crate::hlr::HlrView { axis, plane: value, sign, bmin, bmax, res: 1600 };
        // the triangles of the elements in the zone beyond the plane (one list per element)
        let (lo, hi) = if sign > 0.0 { (value, bmax[axis]) } else { (bmin[axis], value) };
        let (models_c, hidden, want_hidden) = (models.to_vec(), self.hidden.clone(), edges.hidden);
        let run = move || {
            let mut elements: Vec<Vec<[Vec3; 3]>> = Vec::new();
            let mut total = 0usize;
            for (mi, m) in &models_c {
                if m.cloud.is_some() {
                    continue;
                }
                for (ei, e) in m.elements.iter().enumerate() {
                    let id = ElemId { m: *mi as u32, e: ei as u32 };
                    if e.tri_count == 0 || e.default_hidden || hidden.contains(&id) {
                        continue;
                    }
                    if (0..3).any(|d| e.aabb.min[d] > bmax[d] || e.aabb.max[d] < bmin[d]) || e.aabb.max[axis] < lo || e.aabb.min[axis] > hi {
                        continue;
                    }
                    let mut tris = Vec::with_capacity(e.tri_count as usize);
                    for t in e.tri_start..e.tri_start + e.tri_count {
                        let i = t as usize * 3;
                        if let (Some(a), Some(b), Some(c)) = (m.pos.get(i), m.pos.get(i + 1), m.pos.get(i + 2)) {
                            tris.push([(*a), (*b), (*c)]);
                        }
                    }
                    total += tris.len();
                    elements.push(tris);
                    // huge models: a limit, so the preview stays fluid (a smaller box = more detail)
                    if total > 3_000_000 {
                        break;
                    }
                }
            }
            Arc::new(crate::hlr::compute(&hv, &elements, want_hidden, 250_000))
        };
        let r = match cached {
            Some((k, r)) if k == key => r,
            stale if edges.live => {
                // one thread at a time; a newer box waits for it and is started on a later frame
                let mut running = busy.lock().unwrap_or_else(|e| e.into_inner());
                if running.is_none() {
                    *running = Some(key.clone());
                    let (cache, busy_c) = (cache.clone(), busy.clone());
                    std::thread::spawn(move || {
                        let r = run();
                        *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, r));
                        *busy_c.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    });
                }
                match stale {
                    Some((_, r)) => r,
                    None => return Vec::new(),
                }
            }
            _ => {
                let r = run();
                *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, r.clone()));
                r
            }
        };
        let mut out = Vec::with_capacity(r.visible.len() + r.hidden.len());
        let mut push = |layer: &str, a: Vec3, b: Vec3| {
            let (p, q) = (to2d(a), to2d(b));
            if (p[0] - q[0]).abs() + (p[1] - q[1]).abs() > 1e-5 {
                out.push((layer.to_string(), [p[0], p[1], q[0], q[1]]));
            }
        };
        if edges.visible {
            for (a, b) in &r.visible {
                push("VISIBLE", *a, *b);
            }
        }
        for (a, b) in &r.hidden {
            push("HIDDEN", *a, *b);
        }
        out
    }

    /// Sheet with several views from the section box, as in Inventor: the elevations (Front, Right, Back,
    /// Left) in one row, Top above Front, Bottom below it. Only the ticked views (`mv_views`), with
    /// a distance of `mv_gap` between them (0 = automatic). Front stays in its REAL coordinates (1:1, metres),
    /// the others are placed next to it at their real size. The result is cached (fluid preview).
    pub fn multiview_layout(&mut self) -> Result<Arc<crate::app::MultiViewSheet>, String> {
        use crate::app::CadView;
        if !(self.section.enabled && self.section.mode == crate::app::SectionMode::Box) {
            return Err("Turn on the section box first (Sections › Model box): the views are made from its faces.".into());
        }
        let key = format!(
            "{:?}|{:.3}|{:?}|{:?}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.mv_views,
            self.mv_gap,
            self.section.bmin,
            self.section.bmax,
            self.hidden.len(),
            self.cad_visible_edges,
            self.cad_hidden_edges,
            self.cad_hatch,
            self.cad_dims,
            self.loaded_models().count(),
            self.mv_titles,
            self.cad_u
        );
        if let Some((k, v)) = &self.mv_cache {
            if *k == key {
                return Ok(v.clone());
            }
        }
        let order = [CadView::Front, CadView::Right, CadView::Back, CadView::Left, CadView::Top, CadView::Bottom];
        let (old_view, old_pos) = (self.settings.cad_view, self.settings.cad_view_pos);
        let mut views: Vec<(CadView, CadSegs, Vec<CadText>)> = Vec::new();
        for (k, v) in order.iter().enumerate() {
            if !self.mv_views[k] {
                continue;
            }
            self.settings.cad_view = *v;
            self.settings.cad_view_pos = 0.0;
            if let Some((segs, texts, _, _)) = self.section_drawing_dots() {
                if !segs.is_empty() {
                    views.push((*v, segs, texts));
                }
            }
        }
        self.settings.cad_view = old_view;
        self.settings.cad_view_pos = old_pos;
        if views.is_empty() {
            return Err(if self.mv_views.iter().any(|b| *b) { "Nothing to draw: move the section box over the model.".into() } else { "Tick at least one view.".into() });
        }
        // the bounds of a view: its lines AND texts (the level labels stick out of the drawing;
        // the distance between views is measured from them, so they do not enter the neighbouring view)
        let u = self.cad_u;
        let bbox_full = |segs: &[(String, [f64; 4])], texts: &[CadText]| {
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for (_, s) in segs {
                x0 = x0.min(s[0]).min(s[2]);
                y0 = y0.min(s[1]).min(s[3]);
                x1 = x1.max(s[0]).max(s[2]);
                y1 = y1.max(s[1]).max(s[3]);
            }
            for t in texts {
                let w = text_w(&t.s, t.mm, u);
                let h = t.mm * u;
                let (ex, ey) = if (t.rot - 90.0).abs() < 1.0 { (h, w) } else { (w, h) };
                x0 = x0.min(t.x - if (t.rot - 90.0).abs() < 1.0 { h } else { 0.0 });
                y0 = y0.min(t.y);
                x1 = x1.max(t.x + ex);
                y1 = y1.max(t.y + ey);
            }
            [x0, y0, x1, y1]
        };
        let views: Vec<(CadView, CadSegs, Vec<CadText>, [f64; 4])> = views.into_iter().map(|(v, s, t)| { let b = bbox_full(&s, &t); (v, s, t, b) }).collect();
        // the spacing between views: chosen by the user, or 15% of the largest width (minimum 2 m)
        let maxw = views.iter().map(|v| { let b = v.3; (b[2] - b[0]).max(b[3] - b[1]) }).fold(0.0, f64::max);
        let gap = if self.mv_gap > 0.0 { self.mv_gap as f64 } else { (maxw * 0.15).max(2.0) };
        // the reference view (stays in place): Front, otherwise the first elevation, otherwise the first view
        let is_plan = |v: &CadView| matches!(v, CadView::Top | CadView::Bottom);
        let anchor = views.iter().position(|v| v.0 == CadView::Front).or_else(|| views.iter().position(|v| !is_plan(&v.0))).unwrap_or(0);
        let front = views[anchor].3;
        let elev_h = views.iter().filter(|v| !is_plan(&v.0)).map(|v| v.3[3] - v.3[1]).fold(0.0, f64::max);
        let has_elev = views.iter().any(|v| !is_plan(&v.0));
        let title_h = if self.mv_titles { (gap * 0.35).max(0.5) } else { 0.0 };
        let mut sheet = crate::app::MultiViewSheet::default();
        // the elevations: we start with the reference view, then the others to its right
        let mut x_cursor = front[2] + gap;
        for (i, (v, segs, tx, b)) in views.iter().enumerate() {
            let b = *b;
            let (dx, dy) = if i == anchor {
                (0.0, 0.0)
            } else if has_elev && *v == CadView::Top {
                // Top above the row of elevations, aligned with Front
                (front[0] - b[0], front[1] + elev_h + gap - b[1])
            } else if has_elev && *v == CadView::Bottom {
                // Bottom below Front (below its title)
                (front[0] - b[0], front[1] - gap - title_h - b[3])
            } else {
                let d = (x_cursor - b[0], front[1] - b[1]);
                x_cursor = b[2] + d.0 + gap;
                d
            };
            for (l, s) in segs {
                sheet.segs.push((l.clone(), [s[0] + dx, s[1] + dy, s[2] + dx, s[3] + dy]));
            }
            for t in tx {
                let mut t = t.clone();
                t.x += dx;
                t.y += dy;
                sheet.texts.push(t);
            }
            let fr = [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy];
            // the view title below it, as in Inventor
            if self.mv_titles {
                sheet.texts.push(CadText::new("VIEW_TITLES", fr[0], fr[1] - title_h, 5.0, 0.0, format!("{} VIEW", v.label().to_uppercase())));
            }
            sheet.frames.push((v.label().to_string(), fr));
        }
        sheet.gap = gap;
        let sheet = Arc::new(sheet);
        self.mv_cache = Some((key, sheet.clone()));
        Ok(sheet)
    }

    /// Export of the multi-view sheet: DWG / DXF 1:1 in model space, or PDF with a title block.
    pub fn export_multiview(&mut self, path: &str) {
        let mut sheet = self.multiview_layout();
        if path.to_lowercase().ends_with(".pdf") {
            // the labels are placed for the scale the sheet gets on paper (the labels take room, so a few rounds)
            for _ in 0..3 {
                let Ok(s) = &sheet else { break };
                let u = crate::app::sheet_fit(&s.segs, &s.texts, &self.title_block).0 as f64 / 1000.0;
                if u == self.cad_u {
                    break;
                }
                self.cad_u = u;
                sheet = self.multiview_layout();
            }
            self.cad_u = crate::app::MODEL_U;
        }
        let sheet = match sheet {
            Ok(s) => s,
            Err(e) => return self.error(e),
        };
        let n = sheet.frames.len();
        if path.to_lowercase().ends_with(".pdf") {
            let project = self.project_path.as_ref().map(|p| model_label(&crate::file_name(p))).unwrap_or_else(|| "ManageBIM".into());
            let bytes = crate::pdf::section_sheet(&sheet.segs, &sheet.texts, &self.title_block, &project, "Views from the section box", &now_string());
            return match std::fs::write(path, bytes) {
                Ok(()) => self.toast(format!("{n} views exported as PDF: {}", crate::file_name(path))),
                Err(e) => self.error(format!("Cannot write {path}: {e}")),
            };
        }
        let dwg = path.to_lowercase().ends_with(".dwg");
        let dxf_path = if dwg { std::path::Path::new(path).with_extension("dxf").to_string_lossy().to_string() } else { with_ext(path, "dxf") };
        let content = cut_dxf_annot(&sheet.segs, &sheet.texts, 0.1);
        if let Err(e) = std::fs::write(&dxf_path, content) {
            return self.error(format!("Cannot write {dxf_path}: {e}"));
        }
        if !dwg {
            return self.toast(format!("{n} views exported at 1:1 in model space (Front in real coordinates): {}", crate::file_name(&dxf_path)));
        }
        match crate::formats::dxf_to_dwg(&dxf_path) {
            Ok(out) => {
                let _ = std::fs::remove_file(&dxf_path);
                self.toast(format!("{n} views exported at 1:1 in model space (Front in real coordinates): {}", crate::file_name(&out)))
            }
            Err(e) => self.toast(format!("Saved as DXF ({}) - {e}", crate::file_name(&dxf_path))),
        }
    }

    /// DWG / DXF / PDF export of the cut. The same drawing as the preview (in model space the labels are for 1:100).
    pub fn export_section_cad(&mut self, path: &str) {
        let view = self.settings.cad_view;
        // on paper the labels are placed for the scale of the sheet, in model space for 1:100
        let on_sheet = self.cad_sheet;
        self.cad_sheet |= path.to_lowercase().ends_with(".pdf");
        let drawing = self.section_drawing();
        self.cad_sheet = on_sheet;
        let Some((segs, texts, axis, value)) = drawing else {
            return self.error("Turn on a section first, or choose Front / Back / Left / Right in Settings › Export.");
        };
        let _ = value;
        // PDF: the same cut, a vector drawing on the sheet with a title block and the same annotations
        if path.to_lowercase().ends_with(".pdf") {
            let n = segs.len();
            let level = self.sec.level.and_then(|i| self.scene_grids().levels.get(i).map(|l| l.0.clone()));
            let title = if view != crate::app::CadView::Current {
                format!("{} section", view.label())
            } else {
                match (axis, level) {
                    (2, Some(l)) => format!("Plan - {l}"),
                    (2, None) => "Plan".to_string(),
                    _ => "Section".to_string(),
                }
            };
            let project = self.project_path.as_ref().map(|p| model_label(&crate::file_name(p))).unwrap_or_else(|| "ManageBIM".into());
            let bytes = crate::pdf::section_sheet(&segs, &texts, &self.title_block, &project, &title, &now_string());
            return match std::fs::write(path, bytes) {
                Ok(()) => self.toast(format!("Section exported as PDF ({n} lines): {}", crate::file_name(path))),
                Err(e) => self.error(format!("Cannot write {path}: {e}")),
            };
        }
        let dwg = path.to_lowercase().ends_with(".dwg");
        let dxf_path = if dwg { std::path::Path::new(path).with_extension("dxf").to_string_lossy().to_string() } else { with_ext(path, "dxf") };
        let n = segs.len();
        // default: 2D in Model space, real coordinates (m); optional: on an A3 sheet with a title block, to scale
        let mut content = if self.cad_sheet {
            let level = self.sec.level.and_then(|i| self.scene_grids().levels.get(i).map(|l| l.0.clone()));
            let title = if view != crate::app::CadView::Current {
                format!("{} section", view.label())
            } else {
                match (axis, level) {
                    (2, Some(l)) => format!("Plan - {l}"),
                    (2, None) => "Plan".to_string(),
                    _ => "Section".to_string(),
                }
            };
            let project = self.project_path.as_ref().map(|p| model_label(&crate::file_name(p))).unwrap_or_else(|| "ManageBIM".into());
            cut_sheet_dxf_annot(&segs, &texts, &self.title_block, &project, &title, &now_string()).0
        } else {
            cut_dxf_annot(&segs, &texts, 0.1)
        };
        // the cut metadata for ALL exports in model space (including from the box),
        // so that on import we put the drawing EXACTLY back where it was extracted from
        if !self.cad_sheet {
            let o = self.origin_f64();
            let mirror = view.mirrored();
            let meta = format!("999\nMB_CUT_PLANE axis={axis} value={value:.4} mirror={} origin={:.4},{:.4},{:.4}\n", if mirror { 1 } else { 0 }, o.x, o.y, o.z);
            content = content.replacen("2\nHEADER\n", &format!("2\nHEADER\n{meta}"), 1);
            // ...and as tiny text IN the drawing (layer MB_CUT_PLANE): it survives the conversion to DWG,
            // renaming the file and saving from AutoCAD - the DXF comment and the sidecar file do not
            let line = meta.lines().nth(1).unwrap_or("").to_string();
            let (mut x0, mut y0) = (f64::MAX, f64::MAX);
            for (_, s) in &segs {
                x0 = x0.min(s[0]).min(s[2]);
                y0 = y0.min(s[1]).min(s[3]);
            }
            let text = format!("0\nTEXT\n8\nMB_CUT_PLANE\n62\n8\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n40\n0.002\n1\n{line}\n", if x0.is_finite() { x0 } else { 0.0 }, if y0.is_finite() { y0 } else { 0.0 });
            if let Some(p) = content.rfind("0\nENDSEC\n0\nEOF") {
                content.insert_str(p, &text);
            }
            // sidecar for DWG (fallback for drawings exported by older versions)
            let _ = std::fs::write(format!("{path}.mbplane"), line);
        }
        if let Err(e) = std::fs::write(&dxf_path, content) {
            return self.error(format!("Cannot write {dxf_path}: {e}"));
        }
        let what = if view != crate::app::CadView::Current {
            format!("{} section", view.label())
        } else {
            match axis {
                2 => "plan".to_string(),
                _ => "section".to_string(),
            }
        };
        if !dwg {
            return self.toast(format!("Section cut exported ({what}, {n} lines): {}", crate::file_name(&dxf_path)));
        }
        match crate::formats::dxf_to_dwg(&dxf_path) {
            Ok(out) => {
                // the DXF was only an intermediate
                let _ = std::fs::remove_file(&dxf_path);
                self.toast(format!("Section cut exported ({what}, {n} lines): {}", crate::file_name(&out)))
            }
            Err(e) => self.toast(format!("Saved as DXF ({}) - {e}", crate::file_name(&dxf_path))),
        }
    }

    /// Exports the Clash Map sheet: the same 2D TOP drawing as the on-screen map, coloured
    /// clash markers with numbers, and a legend with the counts of each status.
    /// PDF for coordination meetings, DWG / DXF at 1:1 in model space for CAD.
    pub fn export_clash_map(&mut self, path: &str) {
        let ti = self.cur_test.min(self.clash.tests.len().saturating_sub(1));
        // the exported sheet is exactly the map the user saw: a TOP plan at the plan
        // height, without touching the 2D Drawing Preview direction
        let drawing = self.clash_map_drawing();
        let Some((mut segs, mut texts, _, _)) = drawing else {
            return self.error("Turn on a section, or load a model, before exporting the Clash Map.");
        };
        let o = self.origin_f64();
        let sec_on = self.section.enabled && self.section.mode == crate::app::SectionMode::Box;
        let (bmin, bmax) = (self.section.bmin, self.section.bmax);
        let flt = self.clash.filter;
        let level_filter = self.clash.level_filter.clone();
        let zr = self.clash_map_zrange().unwrap_or((f32::NEG_INFINITY, f32::INFINITY));
        let mut counts = [0usize; 5];
        let mut markers: Vec<(usize, f64, f64, ClashStatus, bool)> = Vec::new();
        if let Some(t) = self.clash.tests.get(ti) {
            for (i, r) in t.results.iter().enumerate() {
                if flt.is_some_and(|f| r.status != f) { continue; }
                if level_filter.as_deref().is_some_and(|lv| self.clash_level_name(r) != lv) { continue; }
                if sec_on && (r.point[0] < bmin[0] || r.point[0] > bmax[0]
                    || r.point[1] < bmin[1] || r.point[1] > bmax[1]) { continue; }
                if r.point[2] < zr.0 || r.point[2] > zr.1 { continue; }
                let k = ClashStatus::ALL.iter().position(|s| *s == r.status).unwrap_or(0);
                counts[k] += 1;
                // clash points are local; the 2D drawing is in project coordinates
                markers.push((i, r.point[0] as f64 + o.x, r.point[1] as f64 + o.y, r.status, self.cur_result == Some(i)));
            }
        }
        // markers: a 12-sided circle in the status layer + the number when zoomed in,
        // a second ring for the selected clash. Layers carry the status colour in both
        // PDF and DWG (see pdf::section_sheet and cut_dxf_layers).
        let rad = 0.22_f64;
        for (i, x, y, st, selected) in &markers {
            let layer = format!("CLASH_{}", st.label().to_ascii_uppercase());
            for j in 0..12 {
                let a = j as f64 * std::f64::consts::TAU / 12.0;
                let b = (j + 1) as f64 * std::f64::consts::TAU / 12.0;
                segs.push((layer.clone(), [x + rad * a.cos(), y + rad * a.sin(), x + rad * b.cos(), y + rad * b.sin()]));
            }
            texts.push(CadText::new("CLASH_LABEL", x + rad * 1.6, y + rad * 1.6, 2.4, 0.0, format!("{}", i + 1)));
            if *selected {
                let r2 = rad * 1.9;
                for j in 0..12 {
                    let a = j as f64 * std::f64::consts::TAU / 12.0;
                    let b = (j + 1) as f64 * std::f64::consts::TAU / 12.0;
                    segs.push(("CLASH_SELECTED".into(), [x + r2 * a.cos(), y + r2 * a.sin(), x + r2 * b.cos(), y + r2 * b.sin()]));
                }
            }
        }
        // legend: placed inside the lower-left of the drawing, with a colour swatch per status
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (_, s) in &segs {
            x0 = x0.min(s[0]).min(s[2]); x1 = x1.max(s[0]).max(s[2]);
            y0 = y0.min(s[1]).min(s[3]); y1 = y1.max(s[1]).max(s[3]);
        }
        if x0.is_finite() {
            let lx = x0 + (x1 - x0) * 0.03;
            let ly = y0 + (y1 - y0) * 0.07;
            let step = (y1 - y0).max(1.0) * 0.022;
            texts.push(CadText::new("CLASH_LEGEND", lx, ly + step * 1.6, 3.2, 0.0, format!("CLASHES  {}", markers.len())));
            for (k, st) in ClashStatus::ALL.iter().enumerate() {
                if counts[k] == 0 { continue; }
                let yy = ly - step * k as f64;
                let layer = format!("CLASH_{}", st.label().to_ascii_uppercase());
                segs.push((layer.clone(), [lx, yy, lx + step * 0.7, yy]));
                texts.push(CadText::new("CLASH_LEGEND", lx + step, yy, 2.6, 0.0, format!("{}  {}", st.label(), counts[k])));
            }
        }
        let test = self.clash.tests.get(ti).map(|t| t.name.clone()).unwrap_or_else(|| "Clashes".into());
        let title = format!("Clash Map - {test}");
        let project = self.project_path.as_ref().map(|p| model_label(&crate::file_name(p))).unwrap_or_else(|| "ManageBIM".into());
        if path.to_lowercase().ends_with(".pdf") {
            let bytes = crate::pdf::section_sheet(&segs, &texts, &self.title_block, &project, &title, &now_string());
            return match std::fs::write(path, bytes) {
                Ok(()) => self.toast(format!("Clash Map exported as PDF ({} clashes): {}", markers.len(), crate::file_name(path))),
                Err(e) => self.error(format!("Cannot write {path}: {e}")),
            };
        }
        let dwg = path.to_lowercase().ends_with(".dwg");
        let dxf_path = if dwg { std::path::Path::new(path).with_extension("dxf").to_string_lossy().to_string() } else { with_ext(path, "dxf") };
        let content = cut_dxf_annot(&segs, &texts, 0.1);
        if let Err(e) = std::fs::write(&dxf_path, content) {
            return self.error(format!("Cannot write {dxf_path}: {e}"));
        }
        if !dwg {
            return self.toast(format!("Clash Map exported at 1:1 in model space ({} clashes): {}", markers.len(), crate::file_name(&dxf_path)));
        }
        match crate::formats::dxf_to_dwg(&dxf_path) {
            Ok(out) => {
                let _ = std::fs::remove_file(&dxf_path);
                self.toast(format!("Clash Map exported at 1:1 in model space ({} clashes): {}", markers.len(), crate::file_name(&out)))
            }
            Err(e) => self.toast(format!("Saved as DXF ({}) - {e}", crate::file_name(&dxf_path))),
        }
    }

    /// DXF export; if the extension is .dwg, the DXF is converted to DWG (built-in writer).
    pub fn export_grids(&mut self, path: &str) {
        let grids = self.grids_world();
        if grids.is_empty() {
            return self.error("No grid axes: create them in View > Edit Grids, or open a model with grids.");
        }
        let dwg = path.to_lowercase().ends_with(".dwg");
        let dxf_path = if dwg { std::path::Path::new(path).with_extension("dxf").to_string_lossy().to_string() } else { with_ext(path, "dxf") };
        if let Err(e) = std::fs::write(&dxf_path, grid_dxf(&grids, 0.5)) {
            return self.error(format!("Cannot write {dxf_path}: {e}"));
        }
        if !dwg {
            return self.toast(format!("{} grid axes exported: {}", grids.len(), crate::file_name(&dxf_path)));
        }
        match crate::formats::dxf_to_dwg(&dxf_path) {
            Ok(out) => {
                let _ = std::fs::remove_file(&dxf_path);
                self.toast(format!("{} grid axes exported: {}", grids.len(), crate::file_name(&out)))
            }
            Err(e) => self.toast(format!("Saved as DXF ({}) - {e}", crate::file_name(&dxf_path))),
        }
    }

    /// Section by level: a box from the level up to the next level (the whole XY plane of the scene).
    pub fn section_level_box(&mut self, li: usize) {
        let g = self.scene_grids();
        let bb = self.scene_aabb();
        let Some(l) = g.levels.get(li).cloned() else { return };
        if !bb.is_valid() {
            return;
        }
        let top = g.levels.get(li + 1).map(|n| n.1).unwrap_or(bb.max.z + 0.01);
        self.section.enabled = true;
        self.section.mode = SectionMode::Box;
        // the margins: below the level (e.g. the slab below) and below the next level (e.g. without the slab above)
        self.section.bmin = [bb.min.x - 0.5, bb.min.y - 0.5, l.1 - self.sec.level_below.max(0.0) - 0.01];
        self.section.bmax = [bb.max.x + 0.5, bb.max.y + 0.5, top + self.sec.level_above - 0.02];
        self.sec.level = Some(li);
        self.colors_dirty = true;
        self.toast(format!("Section: {} (to {})", l.0, g.levels.get(li + 1).map(|n| n.0.clone()).unwrap_or_else(|| "the top".into())));
    }

    /// The level above / below (PgUp / PgDn or ◀ ▶), keeping the section type (level box or plane).
    pub fn section_level_step(&mut self, delta: i32) {
        let n = self.scene_grids().levels.len();
        if n == 0 {
            return;
        }
        let cur = self.sec.level.unwrap_or(0) as i32;
        let li = (cur + delta).clamp(0, n as i32 - 1) as usize;
        if self.section.enabled && self.section.mode == SectionMode::Planes {
            self.section_plan_cut(li, self.sec.plan_cut_h);
        } else {
            self.section_level_box(li);
        }
    }

    /// Only the elements of the level (by the level name in the model; otherwise by height), the rest hidden.
    pub fn isolate_level(&mut self, li: usize) {
        let g = self.scene_grids();
        let Some(l) = g.levels.get(li).cloned() else { return };
        let top = g.levels.get(li + 1).map(|n| n.1).unwrap_or(f32::INFINITY);
        let by_name = self.loaded_models().any(|(_, m)| m.elements.iter().any(|e| e.storey == l.0));
        let mut keep = Vec::new();
        for (mi, m) in self.loaded_models() {
            for (ei, e) in m.elements.iter().enumerate() {
                let ok = if by_name { e.storey == l.0 } else { e.aabb.is_valid() && { let z = (e.aabb.min.z + e.aabb.max.z) * 0.5; z >= l.1 - 0.01 && z < top } };
                if ok {
                    keep.push(ElemId { m: mi as u32, e: ei as u32 });
                }
            }
        }
        let n = keep.len();
        self.apply(Action::Isolate(keep));
        self.sec.level = Some(li);
        self.toast(format!("{}: {n} items shown, the rest hidden (Unhide All to undo)", l.0));
    }

    /// Plane-type section: everything above it (level + h) is cut away.
    pub fn section_plan_cut(&mut self, li: usize, h: f32) {
        let g = self.scene_grids();
        let Some(l) = g.levels.get(li) else { return };
        self.section.enabled = true;
        self.section.mode = SectionMode::Planes;
        self.section.planes = vec![PlaneDef { enabled: true, dir: 0, offset: l.1 + h }];
        self.sec.level = Some(li);
        self.sec.plan_cut_h = h;
        self.colors_dirty = true;
        self.toast(format!("Plan cut: {} + {h:.2} m", l.0));
    }

    /// Generates the grid from `grid_gen` (with rotation) as the user's grids.
    pub fn generate_user_grid(&mut self) {
        let g = self.grid_gen.clone();
        let (xs, ys) = match (crate::app::parse_axes(&g.sx), crate::app::parse_axes(&g.sy)) {
            (Ok(x), Ok(y)) => (x, y),
            (Err(e), _) | (_, Err(e)) => return self.toast(format!("Grid not generated: {e}")),
        };
        let mut out = crate::app::generate_grid_axes(g.origin, &xs, &g.fx, &ys, &g.fy, self.grid_ext as f64);
        transform_grids(&mut out, g.origin, g.angle_deg, [0.0, 0.0]);
        self.user_grids = out;
        self.use_user_grids = true;
        self.show_grids = true;
    }

    /// Click in 3D while picking: 1 = the origin (then the direction), 2 = the direction -> the grid is regenerated.
    pub fn grid_pick_point(&mut self, local: Vec3) {
        let o = self.origin_f64();
        let w = [local.x as f64 + o.x, local.y as f64 + o.y];
        match self.grid_pick {
            1 => {
                self.grid_gen.origin = [(w[0] * 1000.0).round() / 1000.0, (w[1] * 1000.0).round() / 1000.0];
                self.grid_pick = 2;
                self.toast("Grid origin set. Now click a point along the first axis direction (Esc: keep the current angle).");
            }
            2 => {
                let (dx, dy) = (w[0] - self.grid_gen.origin[0], w[1] - self.grid_gen.origin[1]);
                if dx.hypot(dy) > 0.01 {
                    self.grid_gen.angle_deg = (dy.atan2(dx).to_degrees() * 100.0).round() / 100.0;
                }
                self.grid_pick = 0;
                self.generate_user_grid();
                self.toast(format!("Grid aligned: origin {:.3}, {:.3} · angle {:.2}°", self.grid_gen.origin[0], self.grid_gen.origin[1], self.grid_gen.angle_deg));
            }
            _ => {}
        }
    }

    /// Grids from DWG / DXF: they become my grids (they can be moved / rotated / edited afterwards). `layer` = a layer other than the guessed one.
    /// The drawing is read on a background thread, so the UI stays responsive on large files (`cad_import_step` picks the result up).
    pub fn import_grids_cad(&mut self, path: &str, layer: Option<&str>) {
        self.start_cad_import(path.to_string(), crate::app::CadImportKind::Grids { layer: layer.map(|s| s.to_string()) });
        self.toast(format!("Reading grids from {}...", crate::file_name(path)));
    }

    /// Applies the grids a background job just produced (called by `cad_import_step`).
    pub(crate) fn apply_grids_cad(&mut self, path: &str, r: Result<crate::formats::CadGrids, String>) {
        match r {
            Ok(g) if g.grids.is_empty() => {
                // the grid layer could not be guessed: it is chosen from the list in the Grids window
                self.grid_import = Some((path.to_string(), g.layers, String::new()));
                self.show_grids_editor = true;
                self.toast("No layer named GRID / AXE / AX in the drawing - choose the layer with the grid lines in the Grids window.");
            }
            Ok(g) => {
                let n = g.grids.len();
                self.user_grids = g.grids.into_iter().map(|(name, a, b)| UserGrid { name, a, b }).collect();
                self.use_user_grids = true;
                self.show_grids = true;
                self.grid_import = Some((path.to_string(), g.layers, g.layer.clone()));
                self.toast(format!("{n} grid axes imported from {} (layer {}, units x{})", crate::file_name(path), g.layer, g.scale));
            }
            Err(e) => self.error(e),
        }
    }

    /// Adds a 2D drawing over the model. If it is a cut exported from ManageBIM,
    /// it returns EXACTLY to the plane and the coordinates it was extracted from.
    /// The drawing is read on a background thread so the UI stays responsive on large files (`cad_import_step` picks the result up).
    pub fn import_overlay(&mut self, path: &str) {
        self.start_cad_import(path.to_string(), crate::app::CadImportKind::Overlay);
        self.toast(format!("Reading {}...", crate::file_name(path)));
    }

    /// Applies an overlay a background job just produced (called by `cad_import_step`).
    pub(crate) fn apply_overlay_cad(&mut self, path: &str, r: Result<(crate::model::CadSegs, Option<crate::formats::CutPlane>), String>) {
        let (lines, cut) = match r {
            Ok(r) => r,
            Err(e) => return self.error(format!("{}: {e}", crate::file_name(path))),
        };
        let mut ov = CadOverlay {
            name: crate::file_name(path), path: path.to_string(), z: 0.0, dx: 0.0, dy: 0.0,
            rot_deg: 0.0, vert: None, mirror: false, visible: true,
            color: [255, 120, 60], opacity: 0.85, segs: Default::default(),
        };
        let mut note = String::from("2D overlay");
        if let Some((ax, val, mir, old)) = cut {
            let cur = self.origin_f64();
            // the saved plane is in the local coordinates at export time; the 2D lines are in REAL
            // (world) coordinates, so they map to the current coordinates on their own - we correct only the plane, once
            // (previously an offset was added as well, and the drawing moved away when the origin was different)
            let shift = (old[ax.min(2)] - cur[ax.min(2)]) as f32;
            ov.z = val + if old == glam::DVec3::ZERO { 0.0 } else { shift };
            ov.mirror = mir;
            ov.vert = match ax { 0 => Some(1), 1 => Some(0), _ => None };
            ov.dx = 0.0;
            ov.dy = 0.0;
            note = format!("section cut restored at {:+.3} m", ov.z);
        }
        match self.set_overlay_lines(&mut ov, &lines) {
            Ok(n) => {
                let z = ov.z;
                // the 3D view draws at most OVERLAY_DRAW_LIMIT overlay lines in a frame: say so, never cut silently
                let total: usize = n + self.overlays.iter().filter(|o| o.visible).map(|o| o.segs.len()).sum::<usize>();
                let limit = if total > crate::app::OVERLAY_DRAW_LIMIT {
                    format!(" - zoomed out, only {} lines are drawn at once; zoom in or turn off layers in the drawing to see the rest", crate::app::OVERLAY_DRAW_LIMIT)
                } else {
                    String::new()
                };
                self.toast(format!("{} added: {n} lines, {note} (Sections › DWG Overlay){limit}", ov.name));
                let _ = z;
                self.overlays.push(ov);
                self.overlay_open = true;
            }
            Err(e) => self.error(format!("{}: {e}", crate::file_name(path))),
        }
    }

    /// Spawns a thread that reads a DWG / DXF for an overlay or a grid import. The result is picked up next frame by
    /// `cad_import_step`. Only one import runs at a time: a new request replaces the previous one.
    pub(crate) fn start_cad_import(&mut self, path: String, kind: crate::app::CadImportKind) {
        let (tx, rx) = std::sync::mpsc::channel();
        let path_for_thread = path.clone();
        let kind_for_thread = match &kind {
            crate::app::CadImportKind::Overlay => crate::app::CadImportKind::Overlay,
            crate::app::CadImportKind::Grids { layer } => crate::app::CadImportKind::Grids { layer: layer.clone() },
        };
        std::thread::spawn(move || {
            let r = match kind_for_thread {
                crate::app::CadImportKind::Overlay => {
                    let r = std::panic::catch_unwind(|| crate::formats::read_overlay(&path_for_thread))
                        .unwrap_or_else(|_| Err(format!("{} could not be read (damaged drawing).", crate::file_name(&path_for_thread))));
                    crate::app::CadImportResult::Overlay(r)
                }
                crate::app::CadImportKind::Grids { layer } => {
                    let r = std::panic::catch_unwind(|| crate::formats::grids_from_cad(&path_for_thread, layer.as_deref()))
                        .unwrap_or_else(|_| Err(format!("{} could not be read (damaged drawing).", crate::file_name(&path_for_thread))));
                    crate::app::CadImportResult::Grids(r)
                }
            };
            let _ = tx.send(r);
        });
        self.cad_import = Some(crate::app::CadImportJob { path, kind, rx, started: std::time::Instant::now() });
    }

    /// Picks the result of a background DWG / DXF import, if ready. Called every frame.
    pub fn cad_import_step(&mut self) {
        let Some(job) = &self.cad_import else { return };
        match job.rx.try_recv() {
            Ok(result) => {
                let Some(job) = self.cad_import.take() else { return };
                match result {
                    crate::app::CadImportResult::Overlay(r) => self.apply_overlay_cad(&job.path, r),
                    crate::app::CadImportResult::Grids(r) => self.apply_grids_cad(&job.path, r),
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                let Some(job) = self.cad_import.take() else { return };
                self.error(format!("{}: the drawing reader stopped without a result.", crate::file_name(&job.path)));
            }
        }
    }

    /// (re)reads the drawing's lines, in scene coordinates (relative to the origin)
    pub fn load_overlay_segs(&self, ov: &mut CadOverlay) -> Result<usize, String> {
        // the DWG / DXF reader may crash on a damaged drawing: it becomes an error, it does not close the application
        let path = ov.path.clone();
        let (lines, _) = std::panic::catch_unwind(|| crate::formats::cad_lines(&path)).unwrap_or_else(|_| Err(format!("{} could not be read (damaged drawing).", crate::file_name(&path))))?;
        self.set_overlay_lines(ov, &lines)
    }

    /// The overlay's 2D segments from the drawing's lines (metres, world coordinates), in the current origin.
    pub fn set_overlay_lines(&self, ov: &mut CadOverlay, lines: &crate::model::CadSegs) -> Result<usize, String> {
        if lines.is_empty() {
            return Err("no lines in the drawing".into());
        }
        let o = self.origin_f64();
        let (sx, sy) = match ov.vert {
            Some(0) => (o.x, o.z), // YZ: 2D = (x, z)
            Some(1) => (o.y, o.z), // XZ: 2D = (y, z)
            _ => (o.x, o.y),       // XY: plan at Z
        };
        // the Back / Right views are exported mirrored (x = -world): drawing flips x back, so
        // here the origin is added instead of subtracted (otherwise the drawing ended up on the opposite side of the origin)
        let ox = if ov.mirror { -sx } else { sx };
        let segs: Vec<[f32; 4]> = lines
            .iter()
            .filter(|(l, _)| !l.eq_ignore_ascii_case("MB_CUT_PLANE"))
            .map(|(_, p)| [(p[0] - ox) as f32, (p[1] - sy) as f32, (p[2] - ox) as f32, (p[3] - sy) as f32])
            .collect();
        let n = segs.len();
        ov.segs = Arc::new(segs);
        Ok(n)
    }
}

impl App {
    /// The levels for Plant 3D / AutoCAD (MBLEVELS command) and Navisworks (ManageBIM › Levels):
    /// `Outbox\levels.txt`, real elevations in metres (the same coordinates as the models sent).
    pub fn send_levels_outbox(&mut self) {
        let oz = self.origin_f64().z;
        let levels: Vec<(String, f64)> = self.scene_grids().levels.iter().map(|(n, z)| (n.clone(), *z as f64 + oz)).collect();
        if levels.is_empty() {
            return self.error("No levels in the project - they come from IFC / Revit / DWG models, or create them in View › Edit Levels.");
        }
        let Some(dir) = crate::formats::data_root().map(|d| d.join("ManageBIM").join("Outbox")) else { return };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.error(format!("Cannot create {}: {e}", dir.display()));
        }
        let p = dir.join("levels.txt");
        match crate::formats::write_atomic(&p, levels_text(&levels).as_bytes(), false) {
            Ok(()) => self.toast(format!("{} levels sent - AutoCAD / Plant 3D: command MBLEVELS · Navisworks: ManageBIM › Levels · Revit: ManageBIM › Coordinate › Levels.", levels.len())),
            Err(e) => self.error(format!("Cannot write {}: {e}", p.display())),
        }
    }
}

/// Liang-Barsky clip of 2D drawing segments to a rectangle (model coordinates).
/// Used by the Clash Map so nothing from outside the section box is drawn.
fn clip_cad_segs_to_rect(segs: CadSegs, r: [f64; 4]) -> CadSegs {
    let (rx0, ry0, rx1, ry1) = (r[0], r[1], r[2], r[3]);
    let mut out = Vec::with_capacity(segs.len());
    for (layer, p) in segs {
        let (x, y, dx, dy) = (p[0], p[1], p[2] - p[0], p[3] - p[1]);
        let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
        let mut ok = true;
        for (a, b) in [(-dx, x - rx0), (dx, rx1 - x), (-dy, y - ry0), (dy, ry1 - y)] {
            if a.abs() < 1e-12 {
                if b < 0.0 {
                    ok = false;
                    break;
                }
                continue;
            }
            let t = b / a;
            if a < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
        }
        if !ok || t0 > t1 {
            continue;
        }
        let c = [x + t0 * dx, y + t0 * dy, x + t1 * dx, y + t1 * dy];
        if (c[2] - c[0]).abs() + (c[3] - c[1]).abs() > 1e-6 {
            out.push((layer, c));
        }
    }
    out
}

/// The MBLEVELS 1 format: one row L <tab> name <tab> elevation (m), sorted ascending by elevation.
pub fn levels_text(levels: &[(String, f64)]) -> String {
    let mut v: Vec<&(String, f64)> = levels.iter().collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut s = String::from("MBLEVELS 1\n");
    for (n, z) in v {
        s.push_str(&format!("L\t{}\t{z:.4}\n", n.replace(['\t', '\n', '\r'], " ")));
    }
    s
}

/// Which projected edges a drawing shows beyond its cut plane.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Edges {
    visible: bool,
    hidden: bool,
    /// how far below the box floor the projection looks (m)
    depth_below: f32,
    /// the point cloud as contour lines (2D section only; the Multi-view and the Clash Map keep the dots)
    cloud_lines: bool,
    /// the 2D View window: the edges are computed on a thread, the previous ones are shown meanwhile
    live: bool,
}

/// The Clash Map plan: always the visible edges below the cut (a real floor plan), whatever the
/// 2D View window is set to, and 1 m below the storey floor so the floor slab is on the plan.
const PLAN_EDGES: Edges = Edges { visible: true, hidden: false, depth_below: 1.0, cloud_lines: false, live: false };

/// The storey band that contains height `z` (local): (floor, ceiling, level name).
/// Levels closer than 1.5 m above the floor (e.g. "L2 TOS" under "L2") do not end the band;
/// without levels the whole scene height is used.
pub fn level_band(levels: &[(String, f32)], z: f32, scene_min: f32, scene_max: f32) -> (f32, f32, String) {
    let floor = levels.iter().filter(|(_, lz)| *lz <= z + 0.01).max_by(|a, b| a.1.total_cmp(&b.1));
    let (fz, name) = match floor {
        Some((n, lz)) => (*lz, n.clone()),
        None => (scene_min.min(z - 0.5), String::new()),
    };
    // above a real level the next storey starts at least 1.5 m higher; below every level
    // (basement / foundations) the band ends at the first level above the clash
    let next = if floor.is_some() { fz + 1.5 } else { z };
    let ceil = levels.iter().map(|l| l.1).filter(|lz| *lz > next).fold(f32::INFINITY, f32::min);
    let ceil = if ceil.is_finite() { ceil } else { scene_max.max(z + 0.5) };
    (fz, ceil.max(fz + 0.5), name)
}

#[cfg(test)]
mod level_band_tests {
    use super::level_band;
    fn lv(v: &[(&str, f32)]) -> Vec<(String, f32)> {
        v.iter().map(|(n, z)| (n.to_string(), *z)).collect()
    }
    #[test]
    fn band_is_the_storey_of_the_clash() {
        let l = lv(&[("Ground", 0.0), ("Level 1", 3.3), ("Level 2", 6.6)]);
        assert_eq!(level_band(&l, 4.2, -1.0, 10.0), (3.3, 6.6, "Level 1".into()));
        // top storey: up to the top of the model
        assert_eq!(level_band(&l, 7.0, -1.0, 10.0), (6.6, 10.0, "Level 2".into()));
        // below every level: from the model bottom up to the first level
        assert_eq!(level_band(&l, -0.5, -1.0, 10.0), (-1.0, 0.0, String::new()));
        // no levels at all: the whole model
        assert_eq!(level_band(&[], 2.0, 0.0, 9.0), (0.0, 9.0, String::new()));
    }
    #[test]
    fn structural_top_of_slab_levels_do_not_cut_the_storey() {
        // Snowdon-like: "L2 TOS" 15 cm under "L2"; a clash just above L2 TOS belongs to L2 TOS..L3
        let l = lv(&[("L2 TOS", 2.31), ("L2", 2.46), ("L3 TOS", 5.59), ("L3", 5.74)]);
        let (f, c, n) = level_band(&l, 2.4, 0.0, 20.0);
        assert_eq!((f, n.as_str()), (2.31, "L2 TOS"));
        assert_eq!(c, 5.59);
    }
}

#[cfg(test)]
mod levels_text_tests {
    #[test]
    fn levels_file_is_sorted() {
        let t = super::levels_text(&[("Level 1".into(), 3.3), ("Ground Floor".into(), 0.0)]);
        assert_eq!(t, "MBLEVELS 1\nL\tGround Floor\t0.0000\nL\tLevel 1\t3.3000\n");
    }
}

#[cfg(test)]
mod grid_label_tests {
    use crate::app::{add_storeys, generate_grid_axes, parse_axes, plan_grid_annotations, section_annotations, slide_apart, stagger, CadSegs, CadText, UserGrid, UserLevel};

    #[test]
    fn spacing_written_short_gives_the_axis_offsets() {
        assert_eq!(parse_axes("3x6, 7.5"), Ok(vec![0.0, 6.0, 12.0, 18.0, 25.5]));
        assert_eq!(parse_axes("2*5 ;4 3×1"), Ok(vec![0.0, 5.0, 10.0, 14.0, 15.0, 16.0, 17.0]));
        assert_eq!(parse_axes("  "), Ok(vec![]));
        assert_eq!(parse_axes("2 x 6 , 3"), Ok(vec![0.0, 6.0, 12.0, 15.0]));
        assert!(parse_axes("6,5").unwrap() == vec![0.0, 6.0, 11.0], "a comma separates bays");
        assert!(parse_axes("abc").is_err());
        assert!(parse_axes("0").is_err() && parse_axes("-3").is_err() && parse_axes("0x6").is_err());
        let g = generate_grid_axes([10.0, 20.0], &[0.0, 6.0, 13.5], "1", &[0.0, 4.0], "A", 1.0);
        assert_eq!(g.len(), 5);
        assert_eq!((g[2].name.as_str(), g[2].a), ("3", [23.5, 19.0]));
        assert_eq!((g[4].name.as_str(), g[4].a, g[4].b), ("B", [9.0, 24.0], [24.5, 24.0]));
    }

    #[test]
    fn storeys_are_added_above_the_highest_level() {
        let mut l = Vec::new();
        add_storeys(&mut l, 3, 3.5);
        let v: Vec<(&str, f64)> = l.iter().map(|x: &UserLevel| (x.name.as_str(), x.elev)).collect();
        assert_eq!(v, vec![("Ground Floor", 0.0), ("Level 1", 3.5), ("Level 2", 7.0)]);
        add_storeys(&mut l, 2, 3.333);
        assert_eq!((l[3].name.as_str(), l[3].elev, l[4].elev), ("Level 3", 10.333, 13.666));
        add_storeys(&mut l, 0, 3.0);
        assert_eq!(l.len(), 5);
    }

    #[test]
    fn close_bubbles_go_on_two_rows_and_labels_slide_apart() {
        // bubbles 2 wide: the lowest row where the neighbour is far enough
        assert_eq!(stagger(&[1.0, 0.0, 9.0, 2.5], 2.0), vec![1, 0, 0, 0]);
        assert_eq!(stagger(&[0.0, 0.5, 1.0], 2.0), vec![0, 1, 2]);
        assert_eq!(stagger(&[], 2.0), Vec::<u32>::new());
        // never more than four rows
        assert!(stagger(&(0..50).map(|k| k as f64 * 0.1).collect::<Vec<_>>(), 2.0).iter().all(|r| *r < 4));
        // labels 1 high: the order stays, none closer than 1, the first never moves
        assert_eq!(slide_apart(&[5.0, 0.0, 0.3, 0.4], 1.0), vec![5.0, 0.0, 1.0, 2.0]);
        assert_eq!(slide_apart(&[0.0, 3.0], 1.0), vec![0.0, 3.0]);
    }

    fn boxes(t: &[CadText], layer: &str, u: f64) -> Vec<[f64; 4]> {
        t.iter().filter(|x| x.layer == layer).map(|x| [x.x, x.y, x.x + x.s.chars().count() as f64 * x.mm * u * 0.8, x.y + x.mm * u]).collect()
    }
    fn overlap(b: &[[f64; 4]]) -> bool {
        (0..b.len()).any(|i| (i + 1..b.len()).any(|j| b[i][0] < b[j][2] && b[j][0] < b[i][2] && b[i][1] < b[j][3] && b[j][1] < b[i][3]))
    }

    #[test]
    fn plan_bubbles_at_both_ends_without_overlap() {
        let u = 0.1;
        // grids 0.1 m apart (bubbles are 0.9 m wide at 1:100) and one far away
        let g = |n: &str, x: f64| UserGrid { name: n.into(), a: [x, 0.0], b: [x, 20.0] };
        let grids = vec![g("1", 0.0), g("2", 0.1), g("3", 0.2), g("4", 8.0)];
        let (mut s, mut t): (CadSegs, Vec<CadText>) = (Vec::new(), Vec::new());
        plan_grid_annotations(&grids, u, &mut s, &mut t);
        assert_eq!(t.iter().filter(|x| x.layer == "GRID_TEXT").count(), 8, "a bubble at each end");
        assert!(!overlap(&boxes(&t, "GRID_TEXT", u)), "no two bubble labels on top of each other");
        // the dimensions stay clear of the bubbles: every dimension text above the highest bubble
        let top_bubble = t.iter().filter(|x| x.layer == "GRID_TEXT").map(|x| x.y).fold(f64::MIN, f64::max);
        assert!(t.iter().filter(|x| x.layer == "DIMS_TEXT").all(|x| x.y > top_bubble + 0.45), "dimensions beyond the bubbles");
    }

    #[test]
    fn the_dwg_sheet_is_to_scale_with_its_labels_inside_the_frame() {
        // 30 x 18 m with a long label to the right: 1:100 would leave the label outside, so a smaller scale is taken
        let segs = vec![("Walls".to_string(), [0.0, 0.0, 30.0, 0.0]), ("Walls".to_string(), [30.0, 0.0, 30.0, 18.0])];
        let texts = vec![CadText::new("LEVELS_TEXT", 31.0, 9.0, 2.5, 0.0, "Level 1  +3.500 with a long name for the test")];
        let tb = crate::pdf::TitleBlock::default();
        let (d, scale) = crate::app::cut_sheet_dxf_annot(&segs, &texts, &tb, "P", "T", "2026-12-15");
        assert!(scale > 100, "{scale}");
        // the wall of 30 m is 30 000 / scale mm long on the paper
        let first = d.split("0\nLINE\n8\nWalls\n").nth(1).unwrap();
        let g: Vec<&str> = first.lines().collect();
        let val = |code: &str| -> f64 { g.chunks(2).find(|c| c[0].trim() == code).unwrap()[1].trim().parse().unwrap() };
        assert!(((val("11") - val("10")) - 30_000.0 / scale as f64).abs() < 0.01, "at 1:{scale}");
        // the label ends inside the frame (A3: 420 mm, margin 10)
        let t = d.split("0\nTEXT\n8\nLEVELS_TEXT\n").nth(1).unwrap();
        let x: f64 = t.lines().nth(1).unwrap().trim().parse().unwrap();
        assert!(x + texts[0].s.chars().count() as f64 * 2.5 * 0.8 <= 410.0, "label from {x}");
    }

    #[test]
    fn level_lines_are_dashed_and_green_in_dxf() {
        let segs = vec![("LEVELS".to_string(), [0.0, 0.0, 10.0, 0.0]), ("LEVEL_MARKS".to_string(), [10.0, 0.0, 10.2, 0.25])];
        let d = crate::app::cut_dxf(&segs);
        assert!(d.contains("2\nLEVELS\n70\n0\n62\n94\n6\nHIDDEN\n"), "{d}");
        assert!(d.contains("2\nLEVEL_MARKS\n70\n0\n62\n94\n6\nCONTINUOUS\n"));
    }

    #[test]
    fn the_fit_makes_room_for_the_texts() {
        // a 10 m line and a label 50 px wide right of it, in a 100 px wide area: everything fits in 100 px
        let segs = vec![("L".to_string(), [0.0, 0.0, 10.0, 0.0])];
        let texts = vec![CadText::new("LEVELS_TEXT", 10.0, 0.0, 2.5, 0.0, "Level 1")];
        let (b, sc) = crate::app::fit_with_texts(&segs, &texts, |_| (50.0, 10.0), |w, _| 100.0 / w);
        assert!(((b[2] - b[0]) * sc - 100.0).abs() < 1.0, "{b:?} {sc}");
        assert!((10.0 * sc - 50.0).abs() < 1.0, "the line takes the other half: {sc}");
        // turned 90°: the text goes up, not right
        let texts = vec![CadText::new("TAGS", 10.0, 0.0, 2.5, 90.0, "Level 1")];
        let (b, _) = crate::app::fit_with_texts(&segs, &texts, |_| (50.0, 10.0), |w, h| (100.0 / w).min(100.0 / h));
        assert!(b[2] <= 10.0 + 1e-9 && b[3] > 0.0);
    }

    #[test]
    fn section_level_labels_and_bubbles_do_not_overlap() {
        let u = 0.1;
        let levels: Vec<(String, f64)> = vec![("L1_35_Low".into(), 3.35), ("L1_37_Med".into(), 3.37), ("L1_43_High".into(), 3.43), ("L2".into(), 7.0)];
        let g = |n: &str, x: f64| UserGrid { name: n.into(), a: [x, -5.0], b: [x, 5.0] };
        let grids = vec![g("A", 0.0), g("B", 0.1), g("C", 6.0)];
        let (mut s, mut t): (CadSegs, Vec<CadText>) = (Vec::new(), Vec::new());
        section_annotations(&levels, &grids, 1, 0.0, [-1.0, 0.0, 7.0, 8.0], u, true, true, &mut s, &mut t);
        let lv = boxes(&t, "LEVELS_TEXT", u);
        assert_eq!(lv.len(), 4);
        assert!(!overlap(&lv), "level labels slide apart");
        assert!(t.iter().any(|x| x.layer == "LEVELS_TEXT" && x.s.starts_with("L1_35_Low") && (x.y - 3.40).abs() < 1e-9), "the lowest stays at its level");
        assert!(!overlap(&boxes(&t, "GRID_TEXT", u)), "grid bubbles staggered");
    }
}

// ---- grid data and the generators of axes, levels and DXF

/// A grid created in ManageBIM: the label and the ends in real coordinates (meters, XY).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserGrid {
    pub name: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

pub fn grid_bubble_default() -> f32 {
    11.0
}

pub fn grid_ext_default() -> f32 {
    2.0
}

/// Labels number `i` (0..) in the style A, B, … Z, AA, AB … or 1, 2, 3 …
pub fn grid_label(first: &str, i: usize) -> String {
    let f = first.trim();
    if let Ok(n) = f.parse::<i64>() {
        return (n + i as i64).to_string();
    }
    let start = f.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase() as usize - 'A' as usize).unwrap_or(0);
    let mut k = start + i;
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (k % 26) as u8) as char);
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    s
}

/// Grid system: `nx` vertical grids (along Y) at spacing `dx`, labels from `fx`; `ny` horizontal grids
/// (along X) at `dy`, labels from `fy`. Origin = intersection of the first grids; `ext` = how far the lines extend.
#[allow(clippy::too_many_arguments)]
pub fn generate_grid(origin: [f64; 2], nx: usize, dx: f64, fx: &str, ny: usize, dy: f64, fy: &str, ext: f64) -> Vec<UserGrid> {
    let xs: Vec<f64> = (0..nx).map(|i| dx * i as f64).collect();
    let ys: Vec<f64> = (0..ny).map(|j| dy * j as f64).collect();
    generate_grid_axes(origin, &xs, fx, &ys, fy, ext)
}

/// Like `generate_grid`, with the offset of each axis from the origin (from `parse_axes`).
pub fn generate_grid_axes(origin: [f64; 2], xs: &[f64], fx: &str, ys: &[f64], fy: &str, ext: f64) -> Vec<UserGrid> {
    let (lx, ly) = (xs.last().copied().unwrap_or(0.0), ys.last().copied().unwrap_or(0.0));
    let mut out = Vec::new();
    for (i, &x) in xs.iter().enumerate() {
        let x = origin[0] + x;
        out.push(UserGrid { name: grid_label(fx, i), a: [x, origin[1] - ext], b: [x, origin[1] + ly + ext] });
    }
    for (j, &y) in ys.iter().enumerate() {
        let y = origin[1] + y;
        out.push(UserGrid { name: grid_label(fy, j), a: [origin[0] - ext, y], b: [origin[0] + lx + ext, y] });
    }
    out
}

/// The bays written short - `3x6, 7.5` = three of 6 m then one of 7.5 m - as the offsets of the axes from the
/// first one: [0, 6, 12, 18, 25.5]. `x`, `*`, `×` repeat; `,` `;` or spaces separate. Empty = no axes.
pub fn parse_axes(s: &str) -> Result<Vec<f64>, String> {
    // "3 x 6" -> "3x6" before splitting at the spaces
    let mut s = s.replace(['X', '*', '×'], "x");
    while s.contains(" x") || s.contains("x ") {
        s = s.replace(" x", "x").replace("x ", "x");
    }
    let mut out = Vec::new();
    for part in s.split([',', ';', ' ']).filter(|p| !p.trim().is_empty()) {
        let part = part.trim();
        let (n, d) = match part.split_once('x') {
            Some((n, d)) => (n.trim().parse::<usize>().map_err(|_| format!("\"{part}\": the count before x must be a whole number"))?, d),
            None => (1, part),
        };
        let d: f64 = d.trim().parse().map_err(|_| format!("\"{part}\" is not a distance in m (use . for decimals)"))?;
        if d.is_nan() || d <= 0.0 || n == 0 {
            return Err(format!("\"{part}\": the bays must be more than 0"));
        }
        for _ in 0..n {
            out.push(d);
        }
    }
    if out.is_empty() {
        return Ok(out);
    }
    let mut acc = 0.0;
    let mut axes = vec![0.0];
    for d in out {
        acc += d;
        axes.push((acc * 1e6_f64).round() / 1e6);
    }
    Ok(axes)
}

/// Adds `n` levels of `h` m above the highest one (from ±0.00 when there are none), named like the ➕ button.
pub fn add_storeys(levels: &mut Vec<UserLevel>, n: usize, h: f64) {
    let top = levels.iter().map(|l| l.elev).fold(f64::NEG_INFINITY, f64::max);
    for k in 0..n {
        let i = levels.len();
        let elev = if top.is_finite() { top + h * (k + 1) as f64 } else { h * k as f64 };
        let name = if i == 0 { "Ground Floor".to_string() } else { format!("Level {i}") };
        levels.push(UserLevel { name, elev: (elev * 1000.0).round() / 1000.0 });
    }
}

/// The most rows of grid bubbles at one end of the grids.
const STAGGER_ROWS: usize = 4;

/// For labels at the positions `pos` along a line, each `gap` wide: the row of each one (0 = at the line, 1 = one
/// further out, …) so that no two in the same row are closer than `gap`. At most `STAGGER_ROWS` rows: with more of
/// them the bubbles would cover the sheet, the scale would shrink to make room, the bubbles would grow with it (in
/// metres) and ask for still more rows, until the building is a dot. Past that a label goes in the row where its
/// neighbour is the furthest.
pub fn stagger(pos: &[f64], gap: f64) -> Vec<u32> {
    let mut order: Vec<usize> = (0..pos.len()).collect();
    order.sort_by(|&a, &b| pos[a].total_cmp(&pos[b]));
    let mut last: Vec<f64> = Vec::new();
    let mut rows = vec![0u32; pos.len()];
    for i in order {
        let r = last.iter().position(|&l| pos[i] - l >= gap - 1e-9).unwrap_or_else(|| {
            if last.len() < STAGGER_ROWS {
                last.len()
            } else {
                (0..last.len()).min_by(|&a, &b| last[a].total_cmp(&last[b])).unwrap_or(0)
            }
        });
        if r == last.len() {
            last.push(pos[i]);
        } else {
            last[r] = pos[i];
        }
        rows[i] = r as u32;
    }
    rows
}

/// Labels `h` high at the heights `ys`: each one moved up only as much as needed so none overlap (order kept,
/// the lowest never moves). Same order as `ys`.
pub fn slide_apart(ys: &[f64], h: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..ys.len()).collect();
    order.sort_by(|&a, &b| ys[a].total_cmp(&ys[b]));
    let mut out = ys.to_vec();
    let mut prev = f64::NEG_INFINITY;
    for i in order {
        out[i] = ys[i].max(prev + h);
        prev = out[i];
    }
    out
}

/// The grids as DXF (R12, meters): lines on the GRID layer, the bubbles (circle + text) on the GRID_TAGS layer.
pub fn grid_dxf(grids: &[UserGrid], bubble_r: f64) -> String {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n2\n");
    for (name, col) in [("GRID", 1), ("GRID_TAGS", 7)] {
        s.push_str(&format!("0\nLAYER\n2\n{name}\n70\n0\n62\n{col}\n6\nCONTINUOUS\n"));
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for g in grids {
        let (a, b) = (glam::DVec2::from(g.a), glam::DVec2::from(g.b));
        let d = (b - a).normalize_or_zero();
        // as on the drawing: the line between the ends, the bubbles in extension (tangent at the ends)
        s.push_str(&format!("0\nLINE\n8\nGRID\n10\n{}\n20\n{}\n30\n0.0\n11\n{}\n21\n{}\n31\n0.0\n", a.x, a.y, b.x, b.y));
        for c in [a - d * bubble_r, b + d * bubble_r] {
            s.push_str(&format!("0\nCIRCLE\n8\nGRID_TAGS\n10\n{}\n20\n{}\n30\n0.0\n40\n{}\n", c.x, c.y, bubble_r));
            // text centered in the bubble (72=1 center, 73=2 middle)
            s.push_str(&format!("0\nTEXT\n8\nGRID_TAGS\n10\n{x}\n20\n{y}\n30\n0.0\n40\n{h}\n1\n{t}\n72\n1\n73\n2\n11\n{x}\n21\n{y}\n31\n0.0\n", x = c.x, y = c.y, h = bubble_r * 0.9, t = g.name));
        }
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// The grid generator parameters: origin (real, m), rotation, bays written short (`parse_axes`) / first label in
/// each direction.
#[derive(Clone, Debug)]
pub struct GridGen {
    pub origin: [f64; 2],
    pub angle_deg: f64,
    pub sx: String,
    pub fx: String,
    pub sy: String,
    pub fy: String,
}

impl Default for GridGen {
    fn default() -> Self {
        GridGen { origin: [0.0, 0.0], angle_deg: 0.0, sx: "4x6".into(), fx: "1".into(), sy: "3x6".into(), fy: "A".into() }
    }
}

/// Rotates the grids by `deg` around point `c` and moves them by `d` (real, m).
pub fn transform_grids(grids: &mut [UserGrid], c: [f64; 2], deg: f64, d: [f64; 2]) {
    let (s, co) = deg.to_radians().sin_cos();
    let rot = |p: [f64; 2]| {
        let (x, y) = (p[0] - c[0], p[1] - c[1]);
        [c[0] + x * co - y * s + d[0], c[1] + x * s + y * co + d[1]]
    };
    for g in grids {
        g.a = rot(g.a);
        g.b = rot(g.b);
    }
}

/// The grids and levels of a model, in local (scene) coordinates.
#[derive(Default, Clone)]
pub struct GridData {
    /// (label, end 1, end 2)
    pub grids: Vec<(String, Vec3, Vec3)>,
    /// (name, local Z elevation), sorted by elevation
    pub levels: Vec<(String, f32)>,
}

/// The grid location (the two closest non-parallel grids in plan) + the level below the point.
pub fn grid_location_in(g: &GridData, p: Vec3) -> String {
    let dist = |a: Vec3, b: Vec3| {
        let (a2, b2, p2) = (a.truncate(), b.truncate(), p.truncate());
        let d = b2 - a2;
        let l = d.length().max(1e-6);
        ((p2 - a2).perp_dot(d) / l).abs()
    };
    let mut lines: Vec<(f32, &String, glam::Vec2)> = g.grids.iter().map(|(t, a, b)| (dist(*a, *b), t, (*b - *a).truncate().normalize_or_zero())).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut grid = String::new();
    if let Some(first) = lines.first() {
        // the second grid: the closest one that is not (nearly) parallel to the first
        match lines.iter().skip(1).find(|l| l.2.dot(first.2).abs() < 0.87) {
            Some(second) => {
                // letter before the digit, as on the drawings (C-4, not 4-C)
                let (x, y) = if first.1.chars().next().is_some_and(|c| c.is_ascii_digit()) && !second.1.chars().next().is_some_and(|c| c.is_ascii_digit()) { (second.1, first.1) } else { (first.1, second.1) };
                grid = format!("{x}-{y}");
            }
            None => grid = first.1.clone(),
        }
    }
    let level = g.levels.iter().rev().find(|l| l.1 <= p.z + 0.05).or(g.levels.first()).map(|l| l.0.clone()).unwrap_or_default();
    match (grid.is_empty(), level.is_empty()) {
        (false, false) => format!("{grid} / {level}"),
        (false, true) => grid,
        (true, false) => level,
        (true, true) => "-".into(),
    }
}
