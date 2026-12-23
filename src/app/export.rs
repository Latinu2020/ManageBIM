//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    /// The unit in which we write the Navisworks XML: from the settings, or (auto) the unit of the Navisworks document the
    /// model comes from ("Source units" in the .bimc exported by the add-in), otherwise meters.
    pub fn navis_units(&self) -> String {
        let s = self.settings.navis_units.trim().to_lowercase();
        if s != "auto" && !s.is_empty() && crate::markup::NW_UNITS.iter().any(|u| u.0 == s) {
            return s;
        }
        for (_, m) in self.loaded_models() {
            if let Some((_, v)) = m.info.iter().find(|(k, _)| k == "Source units") {
                if let Some(u) = crate::markup::nw_unit_code(v) {
                    return u.to_string();
                }
            }
        }
        "m".into()
    }

    /// Viewpoints + markups + comments + section box -> Navisworks XML (Viewpoints > Import Viewpoints).
    /// It needs no screenshots: it is written directly.
    pub fn export_navis_xml(&mut self, path: &str) {
        if self.viewpoints.is_empty() {
            self.error("No viewpoints to export - save a viewpoint (with markups) first.");
            return;
        }
        let mut path = path.to_string();
        if !path.to_lowercase().ends_with(".xml") {
            path.push_str(".xml");
        }
        let bb = self.scene_aabb();
        let (smin, smax) = if bb.is_valid() { (self.world(bb.min).to_array(), self.world(bb.max).to_array()) } else { ([-1.0; 3], [1.0; 3]) };
        let aspect = if self.vp_rect[3] > 1.0 { self.vp_rect[2] / self.vp_rect[3] } else { 16.0 / 9.0 };
        let views: Vec<crate::markup::NwView> = self
            .viewpoints
            .iter()
            .enumerate()
            .filter(|(i, _)| self.vp_in_scope(*i))
            .map(|(_, v)| v)
            .map(|v| {
                let c = v.cam;
                let (near, far) = c.clip(&bb);
                let st = crate::markup::nw_status(&v.issue.status);
                let mut comments = Vec::new();
                if !v.comment.trim().is_empty() {
                    comments.push((v.issue.author.clone(), v.comment.clone(), v.issue.created.clone(), st));
                }
                let mut issue = format!("Issue: {} | Priority: {}", v.issue.status, v.issue.priority);
                if !v.issue.assigned.is_empty() {
                    issue.push_str(&format!(" | Assigned to: {}", v.issue.assigned));
                }
                comments.push((v.issue.author.clone(), issue, v.issue.created.clone(), st));
                for k in &v.comments {
                    comments.push((k.author.clone(), k.text.clone(), k.date.clone(), st));
                }
                let section_box = (v.section.enabled && v.section.mode == SectionMode::Box)
                    .then(|| (self.world(Vec3::from(v.section.bmin)).to_array(), self.world(Vec3::from(v.section.bmax)).to_array()));
                crate::markup::NwView {
                    name: v.name.clone(),
                    guid: v.issue.guid.clone(),
                    eye: self.world(c.eye()).to_array(),
                    fwd: c.fwd().as_dvec3().to_array(),
                    up: c.up().as_dvec3().to_array(),
                    fov_deg: c.fov_deg,
                    ortho_height: c.ortho.then(|| 2.0 * c.ortho_half() as f64),
                    aspect,
                    focal: c.focus as f64,
                    near: near as f64,
                    far: far as f64,
                    scene_min: smin,
                    scene_max: smax,
                    section_box,
                    comments,
                    redlines: v.redlines.clone(),
                    folder: v.folder.clone(),
                }
            })
            .collect();
        self.vp.filter = None;
        let n_red: usize = views.iter().map(|v| v.redlines.len()).sum();
        let units = self.navis_units();
        match std::fs::write(&path, crate::markup::navis_viewpoints_xml(&views, &units)) {
            Ok(()) => self.toast(format!("{} viewpoints ({n_red} markups) exported for Navisworks in {units}: {} - in Navisworks: Saved Viewpoints > right-click > Import Viewpoints.", views.len(), crate::file_name(&path))),
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }

    /// The sets as Navisworks `<selectionsets>`: search sets -> findspec conditions (Item / Name, Type, GUID,
    /// or the category / property from the model), explicit sets -> Item / GUID = ... (OR between them).
    /// Returns (xml, warnings).
    pub fn navis_selectionsets_xml(&self) -> (String, Vec<String>) {
        self.navis_selectionsets_xml_with(&[])
    }

    /// like `navis_selectionsets_xml`, plus the `extra` sets (e.g. those generated from the clash test selections)
    pub fn navis_selectionsets_xml_with(&self, extra: &[SelSet]) -> (String, Vec<String>) {
        use crate::markup::esc;
        let mut warn = Vec::new();
        let cond = |cat: &str, prop: &str, test: &str, value: &str, or: bool| -> String {
            // Navisworks internal names for the Item category (the rest match by display name)
            let (ci, pi) = match (cat, prop) {
                ("Item", "Name") => (" internal=\"LcOaNode\"", " internal=\"LcOaSceneBaseUserName\""),
                ("Item", "Type") => (" internal=\"LcOaNode\"", " internal=\"LcOaSceneBaseClassUserName\""),
                ("Item", "GUID") => (" internal=\"LcOaNode\"", " internal=\"LcOaNodeGuid\""),
                ("Item", "Layer") => (" internal=\"LcOaNode\"", " internal=\"LcOaNodeLayer\""),
                ("Item", "Source File") => (" internal=\"LcOaNode\"", " internal=\"LcOaNodeSourceFile\""),
                _ => ("", ""),
            };
            let flags = if or { 74 } else { 10 };
            let val = if test == "prop" || test == "no_prop" { String::new() } else { format!("<data type=\"wstring\">{}</data>", esc(value)) };
            format!("<condition test=\"{test}\" flags=\"{flags}\"><category><name{ci}>{}</name></category><property><name{pi}>{}</name></property><value>{val}</value></condition>", esc(cat), esc(prop))
        };
        let mut s = String::from("<selectionsets>\n");
        for set in self.sets.iter().chain(extra.iter().filter(|x| !self.sets.iter().any(|y| y.name == x.name))) {
            let mut conds = String::new();
            match &set.kind {
                SetKind::Search(rules) => {
                    for (i, r) in rules.iter().enumerate() {
                        let test = match r.op {
                            SearchOp::Equals => "equals",
                            SearchOp::NotEquals => "not_equals",
                            SearchOp::Contains => "contains",
                            SearchOp::Greater => "greater_than",
                            SearchOp::Less => "less_than",
                            SearchOp::Defined => "prop",
                            SearchOp::Undefined => "no_prop",
                            SearchOp::NotContains => {
                                warn.push(format!("{}: 'does not contain' has no Navisworks equivalent - condition skipped", set.name));
                                continue;
                            }
                        };
                        // ManageBIM fields -> Navisworks
                        let (cat, prop) = match (r.group.as_str(), r.field.as_str()) {
                            ("", "Name") | (ITEM_CAT, "Name") => ("Item", "Name"),
                            ("", "IFC Type") | (ITEM_CAT, "IFC Type") => ("Item", "Type"),
                            ("", "GlobalId") | (ITEM_CAT, "GlobalId") => ("Item", "GUID"),
                            ("", "Level") | (ITEM_CAT, "Level") => ("Item", "Layer"),
                            ("", "Model") | (ITEM_CAT, "Model") => ("Item", "Source File"),
                            ("", "Any") => {
                                warn.push(format!("{}: 'Any property' search exported as Item / Name", set.name));
                                ("Item", "Name")
                            }
                            (g, f) => (g, f),
                        };
                        conds.push_str(&cond(cat, prop, test, &r.value, r.or && i > 0));
                    }
                }
                SetKind::Explicit(ids) => {
                    let guids: Vec<String> = ids.iter().filter_map(|id| self.elem(*id).map(|(_, e)| e.guid.clone())).filter(|g| !g.is_empty()).collect();
                    if guids.len() > 2000 {
                        warn.push(format!("{}: {} elements - only the first 2000 exported", set.name, guids.len()));
                    }
                    for (i, g) in guids.iter().take(2000).enumerate() {
                        // the GUIDs from .bimc / NWC (Navisworks) match Item / GUID
                        let g = g.rsplit(':').next().unwrap_or(g);
                        conds.push_str(&cond("Item", "GUID", "equals", g, i > 0));
                    }
                }
            }
            s.push_str(&format!(
                "<selectionset name=\"{}\" guid=\"{}\"><findspec mode=\"all\" disjoint=\"0\"><conditions>{conds}</conditions><locator>/</locator></findspec></selectionset>\n",
                esc(&set.name),
                crate::markup::new_guid()
            ));
        }
        s.push_str("</selectionsets>\n");
        (s, warn)
    }

    /// Selection sets -> Navisworks XML (Sets > Import Search Sets).
    pub fn export_navis_sets(&mut self, path: &str) {
        if self.sets.is_empty() {
            return self.error("No selection or search sets to export.");
        }
        let (sets, warn) = self.navis_selectionsets_xml();
        let path = if path.to_lowercase().ends_with(".xml") { path.to_string() } else { format!("{path}.xml") };
        match std::fs::write(&path, format!("{}{sets}</exchange>\n", Self::NW_HEAD)) {
            Ok(()) => {
                self.toast(format!("{} sets exported for Navisworks: {} - in Navisworks: Sets > Import Search Sets.", self.sets.len(), crate::file_name(&path)));
                for w in warn.iter().take(5) {
                    self.toast(w.clone());
                }
            }
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }

    /// IFC4 export: the selection, or (with no selection) all visible elements in the project.
    pub fn export_ifc(&mut self, path: &str) {
        let path = with_ext(path, "ifc");
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().map(|(i, m)| (i, m.clone())).collect();
        let use_sel = self.ifc_selection && !self.selected.is_empty();
        let mut items: Vec<(&Model, &crate::model::Element)> = Vec::new();
        let mut ids: Vec<ElemId> = Vec::new();
        for (mi, m) in &models {
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: *mi as u32, e: ei as u32 };
                let take = if use_sel { self.selected.contains(&id) } else { !self.hidden.contains(&id) && !e.default_hidden };
                if take && e.tri_count > 0 {
                    items.push((m.as_ref(), e));
                    ids.push(id);
                }
            }
        }
        if items.is_empty() {
            return self.error("Nothing to export: no visible items with geometry.");
        }
        let project = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "ManageBIM".into());
        // what the sets give their elements (class, name, properties)
        let over = if self.set_ifc.iter().any(|r| r.enabled) {
            crate::ifc_sets::build(&self.set_ifc, &items, &ids, &|name| self.sets.iter().find(|s| s.name == name).map(|s| self.resolve_set(s).into_iter().collect()).unwrap_or_default())
        } else {
            Vec::new()
        };
        let (text, st) = crate::ifc_export::write_ifc_sets(&items, self.origin_f64(), &project, &now_string(), self.settings.ifc_mvd, &self.settings.ifc_map, &over, &self.settings.user_tab_map);
        match std::fs::write(&path, text) {
            Ok(()) => self.toast(format!(
                "IFC4 exported: {} items ({} closed solids, {} reused geometries), {} properties → {}",
                st.elements,
                st.closed,
                st.instances,
                st.properties,
                crate::file_name(&path)
            )),
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }

    /// Binary glTF export (.glb) for Blender, Rhino, Twinmotion, Unreal, Enscape: what is visible (colors /
    /// materials as in the 3D view), with the Model › Level › Element hierarchy and the BIM properties.
    pub fn export_glb(&mut self, path: &str) {
        let path = with_ext(path, "glb");
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().map(|(i, m)| (i, m.clone())).collect();
        let use_sel = self.ifc_selection && !self.selected.is_empty();
        let mut items: Vec<crate::gltf_export::Item> = Vec::new();
        for (mi, m) in &models {
            let looks = self.looks.get(mi).filter(|l| l.len() == m.elements.len());
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: *mi as u32, e: ei as u32 };
                let look = looks.map(|l| l[ei]);
                let visible = !e.default_hidden && look.map_or(self.is_visible(id), |l| !l.hidden);
                let take = if use_sel { self.selected.contains(&id) } else { visible };
                if !take || e.tri_count == 0 {
                    continue;
                }
                let (t0, t1) = (e.tri_start as usize, (e.tri_start + e.tri_count) as usize);
                let Some(tris) = m.pos.get(t0 * 3..t1 * 3) else { continue };
                let colors: Vec<[u8; 4]> = (t0..t1).map(|t| look.and_then(|l| l.col).unwrap_or_else(|| m.tri_color.get(t).copied().unwrap_or([200, 200, 200, 255]))).collect();
                let gm = look.map_or([0, 0], |l| [l.gpu[1], l.gpu[2]]);
                items.push(crate::gltf_export::Item {
                    model: &m.name,
                    level: &e.storey,
                    name: &e.name,
                    guid: &e.guid,
                    ifc_type: &e.ifc_type,
                    props: e.props.iter().map(|p| (&*p.group, &*p.name, &*p.value)).collect(),
                    tris,
                    gloss_metal: vec![gm; t1 - t0],
                    colors,
                });
            }
        }
        if items.is_empty() {
            return self.error("Nothing to export: no visible items with geometry.");
        }
        let (glb, st) = crate::gltf_export::write_glb(&items, &format!("ManageBIM {}", env!("CARGO_PKG_VERSION")));
        drop(items);
        match crate::formats::write_atomic(std::path::Path::new(&path), &glb, false) {
            Ok(()) => self.toast(format!("GLB exported: {} items, {} triangles, {} materials ({:.1} MB) → {}", st.elements, st.triangles, st.materials, glb.len() as f64 / 1e6, crate::file_name(&path))),
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }

    /// BCF issues (2.1 / 3.0) from Revit, ACC, Solibri, BIMcollab... -> ManageBIM viewpoints: camera, title,
    /// status, priority, assignee, description, comments and the selected elements (by GUID).
    pub fn import_bcf(&mut self, path: &str) {
        let topics = match std::fs::read(path).map_err(|e| e.to_string()).and_then(crate::markup::parse_bcf) {
            Ok(t) => t,
            Err(e) => return self.error(format!("{}: {e}", crate::file_name(path))),
        };
        // GUID -> element (IFC GlobalId, Revit UniqueId, Navisworks GUID...; and by the part after ':')
        let mut by_guid: HashMap<String, ElemId> = HashMap::new();
        for (mi, m) in self.loaded_models() {
            for (ei, e) in m.elements.iter().enumerate() {
                if !e.guid.is_empty() {
                    let id = ElemId { m: mi as u32, e: ei as u32 };
                    by_guid.insert(e.guid.clone(), id);
                    if let Some(tail) = e.guid.rsplit(':').next() {
                        by_guid.entry(tail.to_string()).or_insert(id);
                    }
                }
            }
        }
        let origin = self.origin_f64();
        let (mut n, mut found, mut wanted, mut oblique) = (0, 0, 0, 0);
        for t in topics {
            let mut views: Vec<crate::app::VpView> = Vec::new();
            for v in &t.views {
                let mut cam = self.cam;
                if let Some((e, d, _u, fov, h)) = v.camera {
                    let f = DVec3::from_array(d).normalize_or(DVec3::X);
                    cam.eye = (DVec3::from_array(e) - origin).as_vec3().into();
                    cam.yaw = f.y.atan2(f.x) as f32;
                    cam.pitch = (f.z.clamp(-1.0, 1.0).asin() as f32).clamp(-1.55, 1.55);
                    match fov {
                        Some(fd) => {
                            cam.ortho = false;
                            cam.fov_deg = fd.clamp(10.0, 120.0);
                            cam.focus = 10.0;
                        }
                        None => {
                            cam.ortho = true;
                            cam.focus = (h as f32 * 0.5 / (cam.fov_deg.to_radians() * 0.5).tan()).max(0.05);
                        }
                    }
                }
                let ids = |g: &[String]| -> Vec<ElemId> { g.iter().filter_map(|g| by_guid.get(g.as_str()).copied()).collect() };
                let selected = ids(&v.selected);
                wanted += v.selected.len();
                found += selected.len();
                // "only these are shown" counts only when some of them are in the open models
                let mut hidden = ids(&v.hidden);
                if v.isolate {
                    let shown: HashSet<ElemId> = hidden.drain(..).collect();
                    if !shown.is_empty() {
                        hidden = self.all_ids().into_iter().filter(|i| !shown.contains(i)).collect();
                    }
                }
                hidden.sort();
                let planes: Vec<glam::Vec4> = v
                    .clips
                    .iter()
                    .map(|(p, d)| {
                        let n = DVec3::from_array(*d).normalize_or_zero();
                        n.as_vec3().extend(n.dot(DVec3::from_array(*p) - origin) as f32)
                    })
                    .collect();
                let (section, left_out) = Section::from_planes(&planes);
                oblique += left_out;
                let overrides: Vec<(ElemId, [u8; 4])> = v.colors.iter().flat_map(|(c, g)| ids(g).into_iter().map(|i| (i, *c))).collect();
                let look = (!overrides.is_empty()).then(|| crate::app::VpLook { overrides, ..self.current_look() });
                views.push(crate::app::VpView { cam, section, hidden, selected, look });
            }
            let first = if views.is_empty() { crate::app::VpView { cam: self.cam, section: Section::default(), hidden: Vec::new(), selected: Vec::new(), look: None } } else { views.remove(0) };
            let mut issue = crate::markup::Issue {
                guid: t.guid.clone(),
                ..Default::default()
            };
            if !t.status.is_empty() {
                issue.status = t.status.clone();
            }
            if !t.priority.is_empty() {
                issue.priority = t.priority.clone();
            }
            issue.assigned = t.assigned.clone();
            if !t.author.is_empty() {
                issue.author = t.author.clone();
            }
            if !t.created.is_empty() {
                issue.created = t.created.clone();
            }
            self.viewpoints.push(Viewpoint {
                name: if t.title.is_empty() { format!("BCF {}", n + 1) } else { t.title },
                cam: first.cam,
                section: first.section,
                cad_view: crate::app::CadView::Current,
                cad_view_pos: 0.0,
                hidden: first.hidden,
                comment: t.description,
                redlines: Vec::new(),
                issue,
                comments: t.comments,
                selected: first.selected,
                template: String::new(),
                measures: Vec::new(),
                folder: "BCF".into(),
                look: first.look,
                at: None,
                views,
            });
            n += 1;
        }
        self.open_panel(crate::layout::Panel::Viewpoints);
        let sel = if wanted > 0 { format!(", {found} of {wanted} referenced elements found in the open models") } else { String::new() };
        self.toast(format!("{n} BCF issues imported from {}{sel}.", crate::file_name(path)));
        if oblique > 0 {
            self.toast(format!("{oblique} section plane(s) of the BCF file were left out: only planes across an axis can be shown, at most 6 in a view."));
        }
    }

    /// Viewpoints from a Navisworks XML (Saved Viewpoints > Export Viewpoints, or the ManageBIM export):
    /// camera, section box, comments and markups are added to the existing viewpoints.
    pub fn import_navis_xml(&mut self, path: &str) {
        let text = match std::fs::read(path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) => return self.error(format!("Cannot read {path}: {e}")),
        };
        let aspect = if self.vp_rect[3] > 1.0 { self.vp_rect[2] / self.vp_rect[3] } else { 16.0 / 9.0 };
        let views = match crate::markup::parse_navis_viewpoints(&text, aspect) {
            Ok(v) => v,
            Err(e) => return self.error(format!("{}: {e}", crate::file_name(path))),
        };
        let origin = self.origin_f64();
        let local = |p: [f64; 3]| (DVec3::from_array(p) - origin).as_vec3();
        let (mut n, mut nred) = (0, 0);
        for v in views {
            let f = DVec3::from_array(v.fwd).normalize_or(DVec3::X);
            let mut cam = self.cam;
            cam.eye = local(v.eye).into();
            cam.yaw = f.y.atan2(f.x) as f32;
            cam.pitch = (f.z.clamp(-1.0, 1.0).asin() as f32).clamp(-1.55, 1.55);
            cam.fov_deg = v.fov_deg.clamp(10.0, 120.0);
            cam.ortho = v.ortho_height.is_some();
            cam.focus = match v.ortho_height {
                // ortho: view height = 2 * focus * tan(fov / 2)
                Some(h) => (h as f32 * 0.5 / (cam.fov_deg.to_radians() * 0.5).tan()).max(0.05),
                None => (v.focal as f32).max(0.05),
            };
            let mut section = Section::default();
            if let Some((mn, mx)) = v.section_box {
                let (a, b) = (local(mn), local(mx));
                section.enabled = true;
                section.mode = SectionMode::Box;
                section.bmin = a.min(b).to_array();
                section.bmax = a.max(b).to_array();
            }
            let mut issue = crate::markup::Issue::default();
            let mut comment = String::new();
            let mut comments = Vec::new();
            for (user, body, date, st) in &v.comments {
                if let Some(rest) = body.strip_prefix("Issue: ") {
                    // the status comment written by the ManageBIM export
                    for part in rest.split(['|', '·']).map(str::trim) {
                        if let Some(p) = part.strip_prefix("Priority: ") {
                            issue.priority = p.to_string();
                        } else if let Some(a) = part.strip_prefix("Assigned to: ") {
                            issue.assigned = a.to_string();
                        } else if !part.contains(':') {
                            issue.status = part.to_string();
                        }
                    }
                    continue;
                }
                if comments.is_empty() && comment.is_empty() {
                    issue.status = match *st {
                        "active" => "In Progress",
                        "resolved" => "Resolved",
                        "approved" => "Closed",
                        _ => "Open",
                    }
                    .into();
                    if !user.is_empty() {
                        issue.author = user.clone();
                    }
                    issue.created = date.clone();
                }
                comments.push(crate::markup::VpComment { id: String::new(), photo: String::new(), author: user.clone(), date: date.clone(), text: body.clone() });
            }
            if let Some(first) = comments.first() {
                if comments.len() == 1 {
                    comment = first.text.clone();
                    comments.clear();
                }
            }
            if !v.guid.is_empty() {
                issue.guid = v.guid.clone();
            }
            nred += v.redlines.len();
            self.viewpoints.push(Viewpoint { name: v.name, cam, section, cad_view: crate::app::CadView::Current, cad_view_pos: 0.0, hidden: Vec::new(), comment, redlines: v.redlines, issue, comments, selected: Vec::new(), template: String::new(), measures: Vec::new(), folder: v.folder, look: None, at: None, views: Vec::new() });
            n += 1;
        }
        self.open_panel(crate::layout::Panel::Viewpoints);
        let warn = if self.loaded_models().next().is_none() { " Open the model first so the cameras land in the right place." } else { "" };
        self.toast(format!("{n} viewpoints imported from {} ({nred} markups).{warn}", crate::file_name(path)));
    }

    /// Writes a loaded model to the native .bimc format.
    pub fn export_cache(&mut self, slot: usize, path: &str) {
        let Some(m) = self.models.get(slot).and_then(|m| m.clone()) else { return };
        let mut path = path.to_string();
        if !path.to_lowercase().ends_with(".bimc") {
            path.push_str(".bimc");
        }
        let origin = self.origin.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or(DVec3::ZERO);
        let raw = crate::bimc::from_model(&m, origin);
        match crate::bimc::write(&raw, &path) {
            Ok(n) => {
                let src = std::fs::metadata(&m.path).map(|x| x.len()).unwrap_or(0);
                let ratio = if src > 0 { format!(", {:.1}x smaller than the source", src as f64 / n as f64) } else { String::new() };
                self.toast(format!("Exported {} ({:.2} MB{ratio})", crate::file_name(&path), n as f64 / 1e6));
            }
            Err(e) => self.error(e),
        }
    }

    /// Exports every loaded model as `<source>.bimc` next to its source file.
    pub fn export_all_caches(&mut self) {
        let slots: Vec<(usize, String)> = self.loaded_models().filter(|(_, m)| !m.path.to_lowercase().ends_with(".bimc")).map(|(i, m)| (i, crate::bimc::cache_path(&m.path))).collect();
        if slots.is_empty() {
            self.error("No IFC / glTF models loaded.");
        }
        for (i, p) in slots {
            self.export_cache(i, &p);
        }
    }

    pub fn import_tasks_csv(&mut self, path: &str) {
        match std::fs::read(path) {
            Ok(b) => {
                let text = String::from_utf8_lossy(&b).to_string();
                // MS Project / Primavera P6 (XML) or CSV
                let (mut tasks, errs, what) = if text.trim_start_matches('\u{feff}').trim_start().starts_with('<') {
                    match timeline::parse_schedule_xml(&text) {
                        Ok(r) => r,
                        Err(e) => return self.error(e),
                    }
                } else {
                    let (t, e) = timeline::parse_csv(&text);
                    (t, e, "CSV")
                };
                let n = tasks.len();
                for t in tasks.iter_mut() {
                    t.elems = self.rule_elems(&t.rule);
                }
                let tasks_linked = tasks.iter().filter(|t| !t.elems.is_empty()).count();
                self.tasks.extend(tasks);
                if let Some((s, _)) = self.sim_range() {
                    self.sim.day = s as f32;
                }
                self.invalidate_sim();
                let linked = tasks_linked;
                self.toast(format!("Imported {n} tasks from {what} ({linked} linked to elements)."));
                for e in errs {
                    self.log.push(e);
                }
            }
            Err(e) => self.error(format!("Cannot read the schedule: {e}")),
        }
    }

    pub fn export_tasks_csv(&self) -> String {
        let mut s = String::from("Name;Start;End;Type;Rule\n");
        for t in &self.tasks {
            s.push_str(&format!("{};{};{};{};{}\n", t.name, timeline::fmt_date(t.start), timeline::fmt_date(t.end), t.kind.label(), t.rule));
        }
        s
    }

    /// Web viewer: a single .html with the model (the visible elements, or the selection) - can be sent to anyone,
    /// opens in the browser with no install and no internet.
    pub fn export_web(&mut self, path: &str) {
        let path = with_ext(path, "html");
        // the colours of the coordination objects changed since their model was made
        let stale = self.coord_slot.and_then(|s| self.models.get(s)?.clone()).is_some_and(|m| {
            m.elements.iter().zip(&self.coord_objects).any(|(e, o)| m.tri_color.get(e.tri_start as usize) != Some(&self.coord_color(o.kind)))
        });
        if stale {
            self.rebuild_coord_model();
        }
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().map(|(i, m)| (i, m.clone())).collect();
        let use_sel = self.web_selection && !self.selected.is_empty();
        let mut items: Vec<(&Model, &crate::model::Element)> = Vec::new();
        for (mi, m) in &models {
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: *mi as u32, e: ei as u32 };
                let take = if use_sel { self.selected.contains(&id) } else { !self.hidden.contains(&id) && !e.default_hidden };
                if take && e.tri_count > 0 {
                    items.push((m.as_ref(), e));
                }
            }
        }
        if items.is_empty() {
            return self.error("Nothing to export: no visible items with geometry.");
        }
        let title = self.project_path.as_ref().map(|p| model_label(&crate::file_name(p))).or_else(|| models.first().map(|(_, m)| model_label(&m.name))).unwrap_or_else(|| "ManageBIM model".into());
        // the viewpoints / issues, with their elements as indexes into the exported items
        let mut index: HashMap<ElemId, usize> = HashMap::new();
        {
            let mut k = 0;
            for (mi, m) in &models {
                for (ei, e) in m.elements.iter().enumerate() {
                    let id = ElemId { m: *mi as u32, e: ei as u32 };
                    let take = if use_sel { self.selected.contains(&id) } else { !self.hidden.contains(&id) && !e.default_hidden };
                    if take && e.tri_count > 0 {
                        index.insert(id, k);
                        k += 1;
                    }
                }
            }
        }
        let views: Vec<crate::web::WebView> = self
            .viewpoints
            .iter()
            .map(|v| crate::web::WebView {
                guid: v.issue.guid.clone(),
                name: v.name.clone(),
                status: v.issue.status.clone(),
                priority: v.issue.priority.clone(),
                assigned: v.issue.assigned.clone(),
                author: v.issue.author.clone(),
                created: v.issue.created.clone(),
                comment: v.comment.clone(),
                comments: v.comments.iter().skip(v.comments.len().saturating_sub(1)).map(|c| (c.author.clone(), c.date.clone(), c.text.clone())).collect(),
                eye: v.cam.eye().to_array(),
                target: v.cam.target().to_array(),
                selected: v.selected.iter().filter_map(|i| index.get(i).copied()).collect(),
                hidden: v.hidden.iter().filter_map(|i| index.get(i).copied()).collect(),
                fov: v.cam.fov_deg,
                reds: v.redlines.clone(),
            })
            .collect();
        // the headroom / egress zones, after the items of the models
        let mut zones = if use_sel { Vec::new() } else { self.open_zones(None) };
        zones.retain(|(ti, ri)| self.clash.tests[*ti].results[*ri].zone.as_ref().is_some_and(|z| !z.rects.is_empty()));
        let zone_model = self.zone_model(&zones);
        let first_zone = items.len();
        items.extend(zone_model.elements.iter().map(|e| (&zone_model, e)));
        // the clashes of every test (all statuses: the viewer filters them)
        let mut clashes: Vec<crate::web::WebClash> = Vec::new();
        for (ti, t) in self.clash.tests.iter().enumerate() {
            for (ri, r) in t.results.iter().enumerate() {
                let nm = |id: ElemId| self.elem(id).map(|(_, e)| e.name.clone()).unwrap_or_default();
                clashes.push(crate::web::WebClash {
                    test: t.name.clone(),
                    name: r.name.clone(),
                    status: format!("{:?}", r.status),
                    severity: format!("{:?}", t.severity(r.dist)),
                    depth_mm: (r.dist * -1000.0).round(),
                    point: r.point,
                    a: index.get(&r.a).copied(),
                    b: if r.b_is_scan { None } else { index.get(&r.b).copied() },
                    a_name: nm(r.a),
                    b_name: if r.b_is_scan { "Point cloud".into() } else { nm(r.b) },
                    assigned: r.assigned.clone(),
                    comment: crate::web::last_note(&r.comment).to_string(),
                    group: r.group.clone(),
                    zone: zones.iter().position(|z| *z == (ti, ri)).map(|k| first_zone + k),
                });
            }
        }
        let light = std::mem::take(&mut self.web_light).then_some(crate::web::PHONE_TRIANGLES);
        let (html, st) = crate::web::html_full(&items, &title, &now_string(), &views, &clashes, light);
        match std::fs::write(&path, html) {
            Ok(()) => {
                let light = if st.simplified_from > 0 { format!(", simplified for phones from {} triangles", st.simplified_from) } else { String::new() };
                self.toast(format!("Web viewer saved: {} ({} items, {} triangles{light}, {:.1} MB) - open it in any browser", crate::file_name(&path), st.elements, st.triangles, st.bytes as f64 / 1e6));
                crate::formats::open_with_system(std::path::Path::new(&path));
            }
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }

    /// Reference for Revit / AutoCAD / Plant 3D: the selection, or everything visible.
    pub fn export_reference(&mut self, path: &str) {
        let path = with_ext(path, "mbref");
        let use_sel = !self.selected.is_empty();
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().map(|(i, m)| (i, m.clone())).collect();
        let mut items: Vec<(&Model, &crate::model::Element)> = Vec::new();
        for (mi, m) in &models {
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: *mi as u32, e: ei as u32 };
                let take = if use_sel { self.selected.contains(&id) } else { !self.hidden.contains(&id) && !e.default_hidden };
                if take && e.tri_count > 0 {
                    items.push((m.as_ref(), e));
                }
            }
        }
        if items.is_empty() {
            return self.error("Nothing to export: no visible items with geometry.");
        }
        let n = items.len();
        let data = write_mbref(&items, self.origin_f64());
        match std::fs::write(&path, &data) {
            Ok(()) => self.toast(format!("Reference saved: {} ({n} items, {:.1} MB). Revit: ManageBIM › Reference; AutoCAD / Plant 3D: command MBREFERENCE.", crate::file_name(&path), data.len() as f64 / 1e6)),
            Err(e) => self.error(format!("Cannot write {path}: {e}")),
        }
    }
}
