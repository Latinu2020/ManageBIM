//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    /// ViewCube Home: saved home view, otherwise the whole model in isometric
    pub fn go_home(&mut self) {
        match self.home {
            Some(h) => {
                let mut t = h;
                t.ortho = self.cam.ortho;
                self.fly_to(t);
            }
            None => {
                let bb = self.scene_aabb();
                let mut t = self.cam;
                t.set_view(std::f32::consts::FRAC_PI_4, -0.6, &bb);
                self.fly_to(t);
            }
        }
    }

    pub fn open_panel(&mut self, p: Panel) {
        self.settings.layout.open(p);
    }

    pub fn panel_shown(&self, p: Panel) -> bool {
        self.settings.layout.shown(p)
    }

    /// Focus a panel area: raises it if auto-hidden, switches to the active tab.
    pub fn focus_panel(&mut self, dock: Dock) {
        let layout = &mut self.settings.layout;
        if layout.autohide[dock.idx()] {
            layout.autohide[dock.idx()] = false;
        }
        if dock == Dock::Bottom {
            layout.bottom_open = true;
        }
        // Focus the active tab in this area
        if let Some(p) = layout.active[dock.idx()] {
            layout.open(p);
        }
    }

    // ------------------------------------------------------------------ viewpoints
    pub fn save_viewpoint(&mut self) {
        let n = self.viewpoints.len() + 1;
        let mut hidden: Vec<ElemId> = self.hidden.iter().copied().collect();
        hidden.sort();
        let selected: Vec<ElemId> = self.selected.iter().copied().collect();
        self.viewpoints.push(Viewpoint {
            name: format!("Viewpoint {n}"),
            cam: self.cam,
            section: self.section.clone(),
            cad_view: self.settings.cad_view,
            cad_view_pos: self.settings.cad_view_pos,
            hidden,
            comment: String::new(),
            redlines: Vec::new(),
            issue: Default::default(),
            comments: Vec::new(),
            selected,
            // linked to a template only if one was applied explicitly (before: always template #1)
            template: if self.vt_applied { self.view_templates.get(self.vt_current).map(|t| t.name.clone()).unwrap_or_default() } else { String::new() },
            measures: self.measures.clone(),
            // new viewpoints go into the folder chosen in the panel
            folder: self.vp.folder_cur.clone(),
            look: Some(self.current_look()),
            at: None,
            views: Vec::new(),
        });
        self.active_vp = Some(self.viewpoints.len() - 1);
        self.vp_sel = self.viewpoints.len() - 1;
    }

    /// Shows what a viewpoint saved - its camera, its markup with the text and its elements - in the 3D view, without
    /// touching the viewpoint, the section box or the Clash Map section (read-only; the Clash Map flag click).
    pub fn show_viewpoint_markup(&mut self, i: usize) {
        let Some(v) = self.viewpoints.get(i) else { return };
        let (cam, sel) = (v.cam, v.selected.clone());
        self.cam_anim = None;
        self.cam = cam;
        self.vp_sel = i;
        // the markup is drawn while the camera is at the viewpoint: no animation, the camera IS the saved one
        self.active_vp = Some(i);
        if !sel.is_empty() {
            self.selected = sel.into_iter().collect();
            self.colors_dirty = true;
        }
    }

    /// redlines are shown only while the camera is still at the viewpoint they belong to
    pub fn vp_matches(&self, i: usize) -> bool {
        match self.viewpoints.get(i) {
            Some(v) => {
                let a = &v.cam;
                let b = &self.cam;
                (a.eye() - b.eye()).length() < 1e-3 * (1.0 + a.focus) && (a.yaw - b.yaw).abs() < 1e-4 && (a.pitch - b.pitch).abs() < 1e-4 && a.ortho == b.ortho && (a.focus - b.focus).abs() < 1e-3 * (1.0 + a.focus)
            }
            None => false,
        }
    }

    /// the id an element has in a BCF file: the IFC GUID, or the one of the program it comes from
    fn bcf_guid(&self, id: ElemId) -> Option<String> {
        self.elem(id).map(|(_, e)| e.guid.clone()).filter(|g| !g.is_empty())
    }

    /// A saved view as a BCF viewpoint, in world coordinates.
    fn bcf_view(&self, v: &crate::app::VpView) -> crate::markup::BcfView {
        let c = v.cam;
        let guids = |ids: &[ElemId], max: usize| ids.iter().filter_map(|id| self.bcf_guid(*id)).take(max).collect::<Vec<_>>();
        let mut colors: std::collections::BTreeMap<[u8; 4], Vec<String>> = Default::default();
        for (id, rgba) in v.look.iter().flat_map(|l| &l.overrides) {
            if let Some(g) = self.bcf_guid(*id) {
                colors.entry(*rgba).or_default().push(g);
            }
        }
        crate::markup::BcfView {
            camera: Some((self.world(c.eye()).to_array(), c.fwd().as_dvec3().to_array(), c.up().as_dvec3().to_array(), (!c.ortho).then_some(c.fov_deg), 2.0 * c.ortho_half() as f64)),
            selected: guids(&v.selected, usize::MAX),
            hidden: guids(&v.hidden, 5000),
            isolate: false,
            // our planes keep n·p <= w, so n points to the side that is cut away, as BCF asks
            clips: v.section.gpu_planes().iter().map(|p| (self.world(p.truncate() * p.w).to_array(), p.truncate().as_dvec3().to_array())).collect(),
            colors: colors.into_iter().collect(),
        }
    }

    /// What is on screen now, as one more view of the viewpoint `i`.
    pub fn add_vp_view(&mut self, i: usize) {
        let mut hidden: Vec<ElemId> = self.hidden.iter().copied().collect();
        hidden.sort();
        let mut selected: Vec<ElemId> = self.selected.iter().copied().collect();
        selected.sort();
        let view = crate::app::VpView { cam: self.cam, section: self.section.clone(), hidden, selected, look: Some(self.current_look()) };
        if let Some(v) = self.viewpoints.get_mut(i) {
            v.views.push(view);
        }
    }

    /// Shows the view `k` of the viewpoint `i` (the views after the first one, which `restore_viewpoint` shows).
    pub fn restore_vp_view(&mut self, i: usize, k: usize) {
        let Some(v) = self.viewpoints.get(i).and_then(|v| v.views.get(k)).cloned() else { return };
        self.cam_anim = None;
        // the redlines belong to the first view: `vp_matches` hides them here
        self.active_vp = Some(i);
        self.vp_sel = i;
        self.cam = v.cam;
        self.section = v.section;
        self.hidden = v.hidden.into_iter().collect();
        self.selected = v.selected.into_iter().collect();
        if let Some(l) = v.look {
            self.apply_look(&l);
        }
        self.clash.focus = None;
        self.colors_dirty = true;
    }

    /// None = the viewpoint was deleted in the meantime (the report runs over several frames)
    pub fn report_item(&self, i: usize, image: Vec<u8>, w: u32, h: u32) -> Option<crate::markup::ReportItem> {
        let v = self.viewpoints.get(i)?;
        let c = v.cam;
        let eye = self.world(c.eye());
        let d = c.fwd();
        let u = c.up();
        let first = self.bcf_view(&crate::app::VpView { cam: v.cam, section: v.section.clone(), hidden: v.hidden.clone(), selected: v.selected.clone(), look: v.look.clone() });
        Some(crate::markup::ReportItem {
            index: i + 1,
            name: v.name.clone(),
            description: v.comment.clone(),
            issue: v.issue.clone(),
            comments: v.comments.clone(),
            redlines: v.redlines.len(),
            eye: eye.to_array(),
            dir: [d.x as f64, d.y as f64, d.z as f64],
            up: [u.x as f64, u.y as f64, u.z as f64],
            fov_deg: c.fov_deg,
            ortho_height: if c.ortho { Some(2.0 * c.ortho_half() as f64) } else { None },
            selected_guids: first.selected,
            hidden_guids: first.hidden,
            clips: first.clips,
            colors: first.colors,
            views: v.views.iter().map(|v| self.bcf_view(v)).collect(),
            image,
            image_w: w,
            image_h: h,
        })
    }

    /// is the viewpoint in the current export? (all, or only the chosen folder and its subfolders)
    pub fn vp_in_scope(&self, i: usize) -> bool {
        let Some(v) = self.viewpoints.get(i) else { return false };
        match &self.vp.filter {
            None => true,
            Some(f) => v.folder == *f || v.folder.starts_with(&format!("{f}/")),
        }
    }

    /// all folders (the ones with viewpoints and the ones created empty), sorted
    pub fn vp_all_folders(&self) -> Vec<String> {
        let mut f: Vec<String> = self.vp.folders.clone();
        for v in &self.viewpoints {
            // and the parent folders ("A/B" -> "A")
            let mut p = String::new();
            for seg in v.folder.split('/').filter(|s| !s.is_empty()) {
                if !p.is_empty() {
                    p.push('/');
                }
                p.push_str(seg);
                if !f.contains(&p) {
                    f.push(p.clone());
                }
            }
        }
        f.sort();
        f.dedup();
        f
    }

    pub fn start_report(&mut self, kind: u8, path: &str) {
        if self.viewpoints.is_empty() {
            self.error("No viewpoints to export - save a viewpoint (with markups) first.");
            return;
        }
        let list: Vec<usize> = (0..self.viewpoints.len()).filter(|i| self.vp_in_scope(*i)).collect();
        if list.is_empty() {
            self.vp.filter = None;
            self.error("The folder has no viewpoints.");
            return;
        }
        let hidden = self.hidden.clone();
        self.report_job = Some(ReportJob { kind, path: path.to_string(), idx: 0, phase: 0, wait: 0, items: Vec::new(), saved_cam: self.cam, saved_section: self.section.clone(), saved_hidden: hidden, saved_vp: self.active_vp, list, shot_wait: 0 });
        self.vp.filter = None;
        self.toast("Capturing viewpoints for the report…");
    }

    pub fn finish_report(&mut self) {
        let Some(job) = self.report_job.take() else { return };
        self.cam = job.saved_cam;
        self.section = job.saved_section.clone();
        self.hidden = job.saved_hidden.clone();
        self.active_vp = job.saved_vp.filter(|&i| i < self.viewpoints.len());
        self.colors_dirty = true;
        let project = self.project_path.as_ref().map(|p| crate::file_name(p)).unwrap_or_else(|| "ManageBIM project".into());
        let mut path = job.path.clone();
        let ext = match job.kind {
            0 => ".html",
            1 => ".xlsx",
            3 => ".pdf",
            _ => ".bcf",
        };
        if !path.to_lowercase().ends_with(ext) && !(job.kind == 2 && path.to_lowercase().ends_with(".bcfzip")) {
            path.push_str(ext);
        }
        let data: Vec<u8> = match job.kind {
            0 => crate::markup::html_report(&project, &job.items).into_bytes(),
            1 => {
                let thumbs: Vec<(Vec<u8>, u32, u32)> = job
                    .items
                    .iter()
                    .map(|it| match png_rgb(&it.image) {
                        Some((rgb, w, h)) => {
                            let (t, tw, th) = crate::markup::downscale_rgb(&rgb, w, h, 240);
                            (crate::markup::encode_png(&t, tw, th), tw, th)
                        }
                        None => (Vec::new(), 0, 0),
                    })
                    .collect();
                crate::markup::xlsx_report(&project, &job.items, &thumbs)
            }
            3 => crate::pdf::sheets(&project, &job.items, &now_string(), &self.title_block),
            _ => crate::markup::bcf_zip_version(&project, &job.items, self.settings.bcf_version),
        };
        match std::fs::write(&path, data) {
            Ok(()) => self.toast(format!("{} viewpoints exported to {}", job.items.len(), crate::file_name(&path))),
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
        // continues the batch export: starts the next report in the queue
        if !self.batch_queue.is_empty() {
            let (kind, p) = self.batch_queue.remove(0);
            self.start_report(kind, &p);
        }
    }

    pub fn restore_viewpoint(&mut self, i: usize) {
        self.cam_anim = None;
        self.active_vp = Some(i);
        self.vp_sel = i;
        if let Some(v) = self.viewpoints.get(i).cloned() {
            self.cam = v.cam;
            self.section = v.section;
            // and the cut plane comes back with the viewpoint (like in Navisworks)
            self.settings.cad_view = v.cad_view;
            self.settings.cad_view_pos = v.cad_view_pos;
            self.hidden = v.hidden.into_iter().collect();
            // the selection saved with the viewpoint (the Update button promises to store it)
            self.selected = v.selected.into_iter().collect();
            // the dimensions saved with the viewpoint (old viewpoints, without dimensions, keep the current measurements)
            if !v.measures.is_empty() {
                self.measures = v.measures;
            }
            // the look: new viewpoints have it saved (exactly as they were); old ones use the linked
            // template, but only the parts ticked under „Applies" (before, the template style + colors were forced)
            let tpl = (!v.template.is_empty()).then(|| self.view_templates.iter().position(|t| t.name == v.template)).flatten();
            if let Some(l) = v.look {
                self.apply_look(&l);
            } else if let Some(ti) = tpl {
                let t = self.view_templates[ti].clone();
                let [_, _, _, style, col] = t.include;
                if style {
                    self.apply_style_only(t.visual_style);
                    self.show_grids = t.show_grids;
                    self.level.show_lines = t.show_levels;
                    self.sec.caps = t.section_caps;
                }
                if col {
                    self.overrides = t.overrides.into_iter().collect();
                }
            }
            // the pill under the cube shows the linked template (without applying it anymore)
            if let Some(ti) = tpl {
                self.vt_current = ti;
            }
            self.vt_applied = tpl.is_some();
            self.clash.focus = None;
            self.colors_dirty = true;
        }
    }

    /// cheap signature of the view state (selection, hidden, section, camera stopped)
    pub(super) fn view_sig(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mix = |acc: u64, id: &ElemId| acc ^ ((id.m as u64) << 32 | id.e as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let sel = self.selected.iter().fold(0u64, mix);
        let hid = self.hidden.iter().fold(0u64, mix);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (self.selected.len(), sel, self.hidden.len(), hid).hash(&mut h);
        (self.section.enabled, self.section.mode == SectionMode::Box).hash(&mut h);
        for v in self.section.bmin.iter().chain(self.section.bmax.iter()) {
            ((v * 100.0).round() as i64).hash(&mut h);
        }
        for p in &self.section.planes {
            (p.enabled, p.dir, (p.offset * 100.0).round() as i64).hash(&mut h);
        }
        let e = self.cam.eye();
        for v in [e.x, e.y, e.z, self.cam.yaw * 100.0, self.cam.pitch * 100.0, self.cam.focus] {
            ((v * 20.0).round() as i64).hash(&mut h);
        }
        self.cam.ortho.hash(&mut h);
        h.finish()
    }

    /// the signature of the model data changed by the user: properties, forced colors, materials, assignments
    pub(super) fn model_sig(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.user_params.len().hash(&mut h);
        for p in &self.user_params {
            (&p.model, &p.key, &p.group, &p.name, &p.value).hash(&mut h);
        }
        // HashMap: the order is arbitrary, so the (commutative) sum of the per-entry signatures
        let ov = self.overrides.iter().fold(0u64, |acc, (id, c)| {
            let mut e = std::collections::hash_map::DefaultHasher::new();
            (id, c).hash(&mut e);
            acc.wrapping_add(e.finish())
        });
        (self.overrides.len(), ov).hash(&mut h);
        for m in &self.materials {
            (&m.name, m.color, m.transparency, m.gloss, m.metal, &m.texture, &m.normal_map, &m.roughness_map, m.coat, m.sheen).hash(&mut h);
            ((m.scale * 1000.0) as i64, (m.ior * 1000.0) as i64).hash(&mut h);
        }
        for a in &self.mats.assign {
            (&a.material, a.enabled, a.target.label()).hash(&mut h);
        }
        h.finish()
    }

    /// True when the coordination data equal `s` (cheap fields first, the clash results last).
    fn coord_same(&self, s: &CoordSnap) -> bool {
        self.measures == s.measures
            && self.sets == s.sets
            && self.user_grids == s.user_grids
            && self.use_user_grids == s.use_user_grids
            && self.level.user == s.user_levels
            && self.level.zero == s.level_zero
            && self.level.custom == s.use_user_levels
            && self.model_xf == s.model_xf
            && self.elem_offsets == s.elem_offsets
            && self.elem_scale == s.elem_scale
            && self.viewpoints == s.viewpoints
            && self.clash.tests == s.clash_tests
    }

    fn coord_snap(&self) -> CoordSnap {
        CoordSnap {
            measures: self.measures.clone(),
            sets: self.sets.clone(),
            user_grids: self.user_grids.clone(),
            use_user_grids: self.use_user_grids,
            user_levels: self.level.user.clone(),
            level_zero: self.level.zero,
            use_user_levels: self.level.custom,
            model_xf: self.model_xf.clone(),
            elem_offsets: self.elem_offsets.clone(),
            elem_scale: self.elem_scale.clone(),
            viewpoints: self.viewpoints.clone(),
            clash_tests: self.clash.tests.clone(),
        }
    }

    /// Called on every frame: when the state changed and the camera stopped, it puts it in the history.
    pub fn history_tick(&mut self, pointer_down: bool) {
        // a clash run writes its results over several frames: one step when it ends, not one per frame
        if pointer_down || self.cam_anim.is_some() || self.lod_moved.elapsed().as_secs_f32() < 0.35 || self.clash.job.is_some() {
            return;
        }
        let msig = self.model_sig();
        let sig = self.view_sig() ^ msig.rotate_left(17);
        let coord_same = self.hist.get(self.hist_pos).is_some_and(|p| self.coord_same(&p.coord));
        if sig == self.hist_sig && coord_same {
            return;
        }
        self.hist_sig = sig;
        // the model data: reused from the current snapshot if they did not change (no useless copies)
        let model = match self.hist.get(self.hist_pos) {
            Some(prev) if prev.model.sig == msig => prev.model.clone(),
            _ => Arc::new(ModelSnap { sig: msig, user_params: self.user_params.clone(), overrides: self.overrides.clone(), materials: self.materials.clone(), mat_assign: self.mats.assign.clone() }),
        };
        let coord = match self.hist.get(self.hist_pos) {
            Some(prev) if coord_same => prev.coord.clone(),
            _ => Arc::new(self.coord_snap()),
        };
        let snap = ViewSnap { selected: self.selected.clone(), hidden: Arc::new(self.hidden.clone()), section: self.section.clone(), cam: self.cam, model, coord };
        self.hist.truncate(self.hist_pos + 1);
        self.hist.push(snap);
        if self.hist.len() > 60 {
            self.hist.remove(0);
        }
        self.hist_pos = self.hist.len() - 1;
    }

    pub fn can_undo(&self) -> bool {
        self.hist_pos > 0 && !self.hist.is_empty() && self.clash.job.is_none()
    }

    pub fn can_redo(&self) -> bool {
        self.hist_pos + 1 < self.hist.len() && self.clash.job.is_none()
    }

    /// Ctrl+Z: the previous state (selection, visibility, section, camera)
    pub fn undo_view(&mut self) {
        if self.can_undo() {
            self.hist_pos -= 1;
            self.restore_snap();
        }
    }

    /// Ctrl+Y: forward
    pub fn redo_view(&mut self) {
        if self.can_redo() {
            self.hist_pos += 1;
            self.restore_snap();
        }
    }

    pub(super) fn restore_snap(&mut self) {
        let Some(s) = self.hist.get(self.hist_pos).cloned() else { return };
        self.selected = s.selected;
        self.primary = self.selected.iter().next().copied();
        self.hidden = (*s.hidden).clone();
        self.section = s.section;
        // the model data (properties, colors, materials) come back too, if they differ
        if s.model.sig != self.model_sig() {
            let m = &*s.model;
            let params_changed = self.user_params != m.user_params;
            self.user_params = m.user_params.clone();
            self.overrides = m.overrides.clone();
            self.materials = m.materials.clone();
            self.mats.assign = m.mat_assign.clone();
            if params_changed {
                let slots: Vec<usize> = self.loaded_models().map(|(i, _)| i).collect();
                for slot in slots {
                    self.refresh_user_params(slot);
                }
            }
            self.materials_changed();
        }
        if !self.coord_same(&s.coord) {
            self.restore_coord(&s.coord);
        }
        self.fly_to(s.cam);
        self.colors_dirty = true;
        // the restored state is not recorded once more
        let mut tmp = self.cam;
        std::mem::swap(&mut tmp, &mut self.cam);
        self.cam = s.cam;
        self.hist_sig = self.view_sig() ^ self.model_sig().rotate_left(17);
        self.cam = tmp;
    }

    /// Puts the coordination data of a history step back; the models whose position differs are rebuilt.
    fn restore_coord(&mut self, c: &CoordSnap) {
        let moved: BTreeSet<usize> = (0..self.models.len())
            .filter(|&slot| {
                let ids_of = |m: &HashMap<ElemId, [f32; 3]>| m.iter().filter(|(k, _)| k.m as usize == slot).map(|(k, v)| (*k, *v)).collect::<Vec<_>>();
                let sorted = |mut v: Vec<(ElemId, [f32; 3])>| {
                    v.sort_by_key(|(k, _)| *k);
                    v
                };
                self.model_xf.get(slot) != c.model_xf.get(slot)
                    || sorted(ids_of(&self.elem_offsets)) != sorted(ids_of(&c.elem_offsets))
                    || sorted(ids_of(&self.elem_scale)) != sorted(ids_of(&c.elem_scale))
            })
            .collect();
        self.measures = c.measures.clone();
        self.sets = c.sets.clone();
        self.editing_set = None;
        self.user_grids = c.user_grids.clone();
        self.use_user_grids = c.use_user_grids;
        self.level.user = c.user_levels.clone();
        self.level.zero = c.level_zero;
        self.level.custom = c.use_user_levels;
        self.model_xf = c.model_xf.clone();
        self.elem_offsets = c.elem_offsets.clone();
        self.elem_scale = c.elem_scale.clone();
        for slot in moved {
            self.apply_transform(slot);
        }
        if self.viewpoints != c.viewpoints {
            self.viewpoints = c.viewpoints.clone();
            if self.active_vp.is_some_and(|i| i >= self.viewpoints.len()) {
                self.active_vp = None;
            }
            self.vp_sel = self.vp_sel.min(self.viewpoints.len().saturating_sub(1));
        }
        if self.clash.tests != c.clash_tests {
            self.clash.tests = c.clash_tests.clone();
            self.clash.focus = None;
            self.cur_test = self.cur_test.min(self.clash.tests.len().saturating_sub(1));
        }
    }

    /// Shaded / Realistic / Concept / Wireframe (kept in the settings).
    /// the current look of the view (for viewpoints)
    pub fn current_look(&self) -> crate::app::VpLook {
        let mut overrides: Vec<(ElemId, [u8; 4])> = self.overrides.iter().map(|(k, v)| (*k, *v)).collect();
        overrides.sort_by_key(|(k, _)| *k);
        crate::app::VpLook { visual_style: self.settings.visual_style, show_grids: self.show_grids, show_levels: self.level.show_lines, section_caps: self.sec.caps, overrides }
    }

    pub fn apply_look(&mut self, l: &crate::app::VpLook) {
        self.apply_style_only(l.visual_style);
        self.show_grids = l.show_grids;
        self.level.show_lines = l.show_levels;
        self.sec.caps = l.section_caps;
        self.overrides = l.overrides.iter().copied().collect();
        self.colors_dirty = true;
    }

    /// the visual style without toast / saving the settings (viewpoints, templates); Realistic turns on the materials
    pub fn apply_style_only(&mut self, s: crate::render::VisualStyle) {
        if self.settings.visual_style == s {
            return;
        }
        self.settings.visual_style = s;
        if s == crate::render::VisualStyle::Realistic && !self.materials_on && !self.mats.assign.is_empty() {
            self.materials_on = true;
            self.materials_changed();
        }
    }

    pub fn set_visual_style(&mut self, s: crate::render::VisualStyle) {
        self.settings.visual_style = s;
        self.settings.save();
        if s == crate::render::VisualStyle::Realistic {
            // realistic = with materials / textures; no assignments yet: automatic by IFC type (walls, glass, concrete...)
            if self.mats.assign.is_empty() && self.loaded_models().next().is_some() {
                self.auto_materials();
            } else if !self.materials_on {
                self.materials_on = true;
                self.materials_changed();
            }
        }
        self.toast(format!("Visual style: {}", s.label()));
    }
}
