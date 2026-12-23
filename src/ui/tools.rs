//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    // ------------------------------------------------------------------ section
    pub(super) fn init_section_defaults(&mut self) {
        let bb = self.scene_aabb();
        if !bb.is_valid() {
            return;
        }
        if self.section.bmin == [-1.0; 3] && self.section.bmax == [1.0; 3] {
            self.section.bmin = bb.min.to_array();
            self.section.bmax = bb.max.to_array();
            for p in &mut self.section.planes {
                p.offset = if p.dir < 2 { bb.center().z } else if p.dir < 4 { bb.center().x } else { bb.center().y };
            }
        }
    }

    pub(super) fn section_to_selection(&mut self) {
        if let Some(bb) = self.section_box_on_selection() {
            let mut t = self.cam;
            t.fit(&bb);
            self.fly_to(t);
        }
    }

    /// Section box around the selection (with a small margin); returns the box of the elements.
    pub(super) fn section_box_on_selection(&mut self) -> Option<crate::model::Aabb> {
        let s: Vec<ElemId> = self.selected.iter().copied().collect();
        let bb = self.ids_aabb(&s);
        if !bb.is_valid() {
            return None;
        }
        // margin: 2% of the selection size, minimum 5 cm
        let pad = Vec3::splat((bb.size().length() * 0.02).max(0.05));
        self.section.enabled = true;
        self.section.mode = SectionMode::Box;
        self.section.bmin = (bb.min - pad).to_array();
        self.section.bmax = (bb.max + pad).to_array();
        Some(bb)
    }

    /// "Follow": the box follows the selection (only when the selection changes; the camera stays in place).
    pub(super) fn section_follow_tick(&mut self) {
        if !self.section_follow || self.selected.is_empty() {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for id in &self.selected {
            id.hash(&mut h);
        }
        let sig = h.finish() | 1;
        if sig != self.section_sel_sig {
            self.section_sel_sig = sig;
            self.section_box_on_selection();
        }
    }

    pub(super) fn section_ui(&mut self, ui: &mut egui::Ui) {
        let bb = self.scene_aabb();
        let (lo, hi) = if bb.is_valid() { (bb.min - Vec3::splat(0.5), bb.max + Vec3::splat(0.5)) } else { (Vec3::splat(-10.0), Vec3::splat(10.0)) };
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut self.section.enabled, RichText::new(crate::i18n::tr("Sectioning enabled")).strong()).changed() && self.section.enabled {
                self.init_section_defaults();
            }
            ui.radio_value(&mut self.section.mode, SectionMode::Planes, crate::i18n::tr("Planes"));
            ui.radio_value(&mut self.section.mode, SectionMode::Box, crate::i18n::tr("Box"));
            ui.separator();
            if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(crate::i18n::tr("Box around selection"))).clicked() {
                self.section_to_selection();
            }
            if ui.button(crate::i18n::tr("Reset")).clicked() {
                self.section = Section::default();
                self.section.enabled = true;
                self.init_section_defaults();
            }
            ui.separator();
            ui.checkbox(&mut self.sec.caps, crate::i18n::tr("Filled cuts")).on_hover_text(crate::i18n::tr("Cut faces drawn solid and hatched (closed solids), instead of seeing inside the elements"));
            ui.checkbox(&mut self.sec.show_plane, crate::i18n::tr("Show plane")).on_hover_text(crate::i18n::tr("Draw the section plane as a transparent green surface"));
        });
        // section by level: a whole level (with margins below / above), a plane cut or only the elements of the level
        let levels = self.scene_grids().levels;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(crate::i18n::tr("By level")).strong());
            if levels.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("no levels in the models - add them in View › Edit Levels")).weak());
                return;
            }
            let mut li = self.sec.level.unwrap_or(0).min(levels.len() - 1);
            egui::ComboBox::from_id_salt("seclev").width(150.0).selected_text(format!("{}  {:+.2}", levels[li].0, levels[li].1)).show_ui(ui, |ui| {
                for (i, l) in levels.iter().enumerate().rev() {
                    ui.selectable_value(&mut li, i, format!("{}  {:+.2}", l.0, l.1));
                }
            });
            if Some(li) != self.sec.level {
                self.sec.level = Some(li);
            }
            if ui.small_button("▼").on_hover_text(crate::i18n::tr("Level below (PgDn)")).clicked() {
                self.section_level_step(-1);
            }
            if ui.small_button("▲").on_hover_text(crate::i18n::tr("Level above (PgUp)")).clicked() {
                self.section_level_step(1);
            }
            if ui.button(crate::i18n::tr("▣ Level box")).on_hover_text(crate::i18n::tr("Section box from this level to the next one")).clicked() {
                self.section_level_box(li);
            }
            if ui.button(crate::i18n::tr("✂ Plan cut")).on_hover_text(crate::i18n::tr("Cut everything above the height below (like a floor plan)")).clicked() {
                self.section_plan_cut(li, self.sec.plan_cut_h);
            }
            if ui.button(crate::i18n::tr("👁 Only this level")).on_hover_text(crate::i18n::tr("Show only the items of this level (by the level name in the models, otherwise by height); Unhide All to undo")).clicked() {
                self.isolate_level(li);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Plan cut height")).weak());
            ui.add(egui::DragValue::new(&mut self.sec.plan_cut_h).speed(0.05).range(-5.0..=20.0).fixed_decimals(2).suffix(" m"));
            ui.label(RichText::new(crate::i18n::tr("Level box: below the level")).weak());
            ui.add(egui::DragValue::new(&mut self.sec.level_below).speed(0.02).range(0.0..=5.0).fixed_decimals(2).suffix(" m")).on_hover_text(crate::i18n::tr("e.g. 0.30 to include the slab under the floor"));
            ui.label(RichText::new(crate::i18n::tr("past the next level")).weak());
            ui.add(egui::DragValue::new(&mut self.sec.level_above).speed(0.02).range(-5.0..=5.0).fixed_decimals(2).suffix(" m")).on_hover_text(crate::i18n::tr("negative = stop under the next slab, positive = include it"));
        });
        ui.separator();
        ui.spacing_mut().slider_width = (ui.available_width() - 330.0).clamp(120.0, 700.0);
        match self.section.mode {
            SectionMode::Planes => {
                let mut del = None;
                for (i, p) in self.section.planes.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut p.enabled, crate::trf!("Plane {}", i + 1));
                        egui::ComboBox::from_id_salt(("pd", i)).width(150.0).selected_text(crate::i18n::tr(PLANE_DIRS[p.dir as usize])).show_ui(ui, |ui| {
                            for (k, n) in PLANE_DIRS.iter().enumerate() {
                                ui.selectable_value(&mut p.dir, k as u8, crate::i18n::tr(n));
                            }
                        });
                        if ui.available_width() < 260.0 {
                            ui.end_row(); // a narrow panel: the slider on its own row
                        }
                        let ax = if p.dir < 2 { 2 } else if p.dir < 4 { 0 } else { 1 };
                        ui.add(egui::Slider::new(&mut p.offset, lo[ax]..=hi[ax]).suffix(" m").fixed_decimals(2));
                        if ui.small_button("🗑").clicked() {
                            del = Some(i);
                        }
                    });
                }
                if let Some(i) = del {
                    self.section.planes.remove(i);
                }
                if self.section.planes.len() < 6 && ui.button(crate::i18n::tr("➕ Plane")).clicked() {
                    self.section.planes.push(PlaneDef { enabled: true, dir: 2, offset: bb.center().x });
                }
            }
            SectionMode::Box => {
                for (ax, n) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{n} min"));
                        ui.add(egui::Slider::new(&mut self.section.bmin[ax], lo[ax]..=hi[ax]).fixed_decimals(2));
                    });
                    ui.horizontal(|ui| {
                        ui.label(format!("{n} max"));
                        ui.add(egui::Slider::new(&mut self.section.bmax[ax], lo[ax]..=hi[ax]).fixed_decimals(2));
                    });
                    if self.section.bmax[ax] < self.section.bmin[ax] {
                        self.section.bmax[ax] = self.section.bmin[ax];
                    }
                }
                let h = (self.section.bmax[2] - self.section.bmin[2]).max(0.02);
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Cut height in box"));
                    if ui.add(egui::Slider::new(&mut self.settings.section_cut_offset, 0.05..=h).suffix(" m").fixed_decimals(2)).changed() {
                        self.settings.save();
                    }
                })
                .response
                .on_hover_text(crate::i18n::tr("The orange highlighted plane AND the DWG/PDF cut are taken from here. Stretch the Z faces of the box and the section follows."));
            }
        }
    }

    // ------------------------------------------------------------------ measurements
    pub(super) fn measure_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut t = self.tool;
            ui.selectable_value(&mut t, Tool::Select, crate::i18n::tr("Select"));
            for k in [MeasureKind::PointToPoint, MeasureKind::Polyline, MeasureKind::Angle, MeasureKind::Area] {
                ui.selectable_value(&mut t, Tool::Measure(k), crate::i18n::tr(k.label()));
            }
            if t != self.tool {
                self.cur_measure.clear();
                self.tool = t;
            }
            ui.separator();
            if ui.add_enabled(!self.cur_measure.is_empty(), egui::Button::new(crate::i18n::tr("Finish"))).clicked() {
                self.finish_measure();
            }
            if ui.button(crate::i18n::tr("Clear all")).clicked() {
                self.measures.clear();
                self.cur_measure.clear();
                self.min_dist_result = None;
            }
            if ui.add_enabled(self.selected.len() == 2, egui::Button::new(crate::i18n::tr("Shortest distance between 2 selected elements"))).clicked() {
                self.min_distance_selected();
            }
        });
        ui.label(RichText::new(crate::i18n::tr("Points snap to nearby vertices. Units: metres.")).weak());
        ui.separator();
        let mut del = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (i, m) in self.measures.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}.", i + 1)).weak());
                    ui.label(crate::i18n::tr(m.kind.label()));
                    ui.strong(m.value());
                    if ui.small_button(crate::i18n::tr("Copy")).clicked() {
                        ui.ctx().copy_text(m.value());
                    }
                    if ui.small_button("🗑").clicked() {
                        del = Some(i);
                    }
                });
            }
        });
        if let Some(i) = del {
            self.measures.remove(i);
        }
    }

    // ------------------------------------------------------------------ models
    // ------------------------------------------------------------------ project (NWF-style)
    pub(super) fn fmt_time(t: std::time::SystemTime) -> String {
        let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
        let (y, m, d) = timeline::civil_from_days((secs / 86400) as i32);
        let s = secs % 86400;
        format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", s / 3600, (s % 3600) / 60)
    }

    pub(super) fn fmt_xyz(v: glam::DVec3) -> String {
        format!("{:.3}, {:.3}, {:.3}", v.x, v.y, v.z)
    }

    pub(super) fn open_folder(path: &str) {
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", path)).spawn();
        }
        #[cfg(not(windows))]
        {
            if let Some(dir) = std::path::Path::new(path).parent() {
                crate::formats::open_with_system(dir);
            }
        }
    }

    pub(super) fn models_ui(&mut self, ui: &mut egui::Ui) {
        let mut remove = None;
        let mut reload = None;
        let mut rebuild = None;
        let mut export = None;
        let mut coords = None;
        let mut place = None;
        columns_or_stack(ui, 3, 240.0, |cols| {
            // ---- project + models
            let ui = &mut cols[0];
            let pname = self.project_path.as_ref().map(|p| crate::file_name(p)).unwrap_or_else(|| crate::i18n::tr("(unsaved project)").into());
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Project")).strong());
                ui.label(RichText::new(&pname).color(accent()));
            });
            if let Some(p) = &self.project_path {
                ui.label(RichText::new(p).weak().small());
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("➕ Append")).on_hover_text(crate::i18n::tr("Add a model to the project (like Navisworks Append)")).clicked() {
                    self.request_path(Purpose::OpenModel { append: true });
                }
                if ui.button(crate::i18n::tr("💾 Save")).clicked() {
                    self.save_now();
                }
                if ui.button(crate::i18n::tr("Save As…")).clicked() {
                    self.request_path(Purpose::SaveProject);
                }
                if ui.button(crate::i18n::tr("Open…")).clicked() {
                    self.request_path(Purpose::OpenProject);
                }
            });
            ui.label(RichText::new(crate::i18n::tr("A .bimr project references the model files (like a Navisworks NWF) and stores clash tests, viewpoints, sets, TimeLiner, transforms and animations.")).weak().small());
            ui.separator();
            let rows: Vec<(usize, String, usize, bool)> = self
                .loaded_models()
                .map(|(i, m)| {
                    let moved = !self.model_xf.get(i).is_none_or(|x| x.is_identity()) || self.elem_offsets.keys().any(|k| k.m as usize == i);
                    (i, m.name.clone(), m.elements.len(), moved)
                })
                .collect();
            egui::ScrollArea::vertical().id_salt("projmods").auto_shrink([false, false]).show(ui, |ui| {
                for (i, name, n, moved) in &rows {
                    let sel = self.proj_sel == Some(*i);
                    let mut t = format!("📂 {name}   ({n})");
                    if *moved {
                        t.push_str("   📍 moved");
                    }
                    if ui.selectable_label(sel, t).clicked() {
                        self.proj_sel = Some(*i);
                    }
                }
                for j in &self.loads {
                    ui.label(RichText::new(format!("⏳ {} - {:.0}%", crate::file_name(&j.path), j.progress * 100.0)).weak());
                }
                let mut forget = None;
                for (i, (path, _)) in self.missing.iter().filter(|(i, _)| !self.loads.iter().any(|j| j.slot == **i)) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::trf!("⚠ {} - not loaded", crate::file_name(path))).weak()).on_hover_text(path);
                        if ui.small_button("🗑").on_hover_text(crate::i18n::tr("Remove from the project")).clicked() {
                            forget = Some(*i);
                        }
                    });
                }
                if let Some(i) = forget {
                    self.remove_model(i);
                }
                if rows.is_empty() && self.loads.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("No models. Use ➕ Append.")).weak());
                }
            });

            // ---- model properties
            let ui = &mut cols[1];
            ui.label(RichText::new(crate::i18n::tr("Model Properties")).strong());
            let sel = self.proj_sel.filter(|i| self.models.get(*i).is_some_and(|m| m.is_some())).or(rows.first().map(|r| r.0));
            if let Some((i, m)) = sel.and_then(|i| self.models.get(i).cloned().flatten().map(|m| (i, m))) {
                let meta = std::fs::metadata(&m.path).ok();
                let cache = crate::bimc::cache_status(&m.path);
                let cache_state = if m.path.to_lowercase().ends_with(".bimc") {
                    crate::i18n::tr("this is a cache file").to_string()
                } else if cache.fresh {
                    crate::trf!("up to date (reader v{}, {})", cache.reader.unwrap_or(crate::bimc::READER_VERSION), crate::file_name(&cache.path))
                } else if cache.exists {
                    format!("{} - {}", cache.reason.unwrap_or_else(|| "outdated".into()), crate::file_name(&cache.path))
                } else {
                    crate::i18n::tr("none (written on the next open)").into()
                };
                let o = self.origin_f64();
                let bmin = self.world(m.aabb.min);
                let bmax = self.world(m.aabb.max);
                let levels: HashSet<&str> = m.elements.iter().map(|e| e.storey.as_str()).collect();
                let types: HashSet<&str> = m.elements.iter().map(|e| e.ifc_type.as_str()).collect();
                let xf = self.model_xf.get(i).copied().unwrap_or_default();
                let moved_items = self.elem_offsets.keys().filter(|k| k.m as usize == i).count();
                let mut rows: Vec<(&str, Vec<(String, String)>)> = vec![
                    (
                        "File",
                        vec![
                            ("Name".into(), m.name.clone()),
                            ("Location".into(), std::path::Path::new(&m.path).parent().map(|p| p.display().to_string()).unwrap_or_default()),
                            ("Full path".into(), m.path.clone()),
                            ("Size".into(), meta.as_ref().map(|x| format!("{:.2} MB", x.len() as f64 / 1e6)).unwrap_or_else(|| crate::i18n::tr("file not found").into())),
                            ("Modified".into(), meta.as_ref().and_then(|x| x.modified().ok()).map(Self::fmt_time).unwrap_or_default()),
                            ("BIMC cache".into(), cache_state),
                        ],
                    ),
                    ("Model", {
                        // the "~..." keys are internal data (grids, levels); show only their count
                        let mut v: Vec<(String, String)> = m.info.iter().filter(|(k, _)| !k.starts_with('~')).cloned().collect();
                        let ga = self.grid_data(i);
                        if !ga.grids.is_empty() {
                            v.push(("Grid axes".into(), ga.grids.iter().map(|g| g.0.clone()).collect::<Vec<_>>().join(", ")));
                        }
                        if !ga.levels.is_empty() {
                            v.push(("Levels".into(), ga.levels.iter().map(|l| format!("{} ({:+.3} m)", l.0, l.1)).collect::<Vec<_>>().join(", ")));
                        }
                        v
                    }),
                    (
                        "Contents",
                        vec![
                            ("Elements".into(), m.elements.len().to_string()),
                            ("Triangles".into(), m.tri_total().to_string()),
                            ("Levels".into(), levels.len().to_string()),
                            ("Types".into(), types.len().to_string()),
                        ],
                    ),
                    (
                        "Location (world coordinates, m)",
                        vec![
                            ("Min X, Y, Z".into(), Self::fmt_xyz(bmin)),
                            ("Max X, Y, Z".into(), Self::fmt_xyz(bmax)),
                            ("Centre".into(), Self::fmt_xyz((bmin + bmax) * 0.5)),
                            ("Size X × Y × Z".into(), format!("{:.3} × {:.3} × {:.3}", bmax.x - bmin.x, bmax.y - bmin.y, bmax.z - bmin.z)),
                            ("Scene origin offset".into(), Self::fmt_xyz(o)),
                        ],
                    ),
                    (
                        "Transform",
                        vec![
                            ("Translation".into(), format!("{:.3}, {:.3}, {:.3}", xf.translate[0], xf.translate[1], xf.translate[2])),
                            ("Rotation Z".into(), format!("{:.3}°", xf.rot_z)),
                            ("Scale".into(), format!("{}", xf.scale)),
                            ("Pivot".into(), if xf.pivot_origin { crate::i18n::tr("world origin").into() } else { crate::i18n::tr("model centre").into() }),
                            ("Moved items".into(), moved_items.to_string()),
                        ],
                    ),
                ];
                if !m.warnings.is_empty() {
                    rows.push(("Warnings", m.warnings.iter().map(|w| ("⚠".to_string(), w.clone())).collect()));
                }
                // actions first: they stay visible when the panel is short (the properties scroll below)
                ui.horizontal_wrapped(|ui| {
                    if cfg!(windows) && ui.small_button(crate::i18n::tr("📁 Show in folder")).clicked() {
                        Self::open_folder(&m.path);
                    }
                    if ui.small_button(crate::i18n::tr("📐 Edit coordinates")).clicked() {
                        coords = Some(i);
                    }
                    if m.placement_offset.is_some() && ui.small_button(crate::i18n::tr("↩ File coordinates")).on_hover_text(crate::i18n::tr("This model was placed at the project origin (another coordinate system): put it back where its file says, to line up with the other models")).clicked() {
                        place = Some(i);
                    }
                    if ui.small_button(crate::i18n::tr("📦 Export .bimc…")).clicked() {
                        export = Some(i);
                    }
                    if !m.path.to_lowercase().ends_with(".bimc")
                        && ui
                            .small_button(crate::i18n::tr("🔄 Rebuild cache"))
                            .on_hover_text(crate::i18n::tr("Read the model from the source again and write a new .bimc cache next to it (the old one is deleted first). Use it when the model changed on disk or the cache was written by an older release."))
                            .clicked()
                    {
                        rebuild = Some(i);
                    }
                    if ui.small_button(crate::i18n::tr("Reload")).clicked() {
                        reload = Some(i);
                    }
                    if ui.small_button(crate::i18n::tr("Remove")).clicked() {
                        remove = Some(i);
                    }
                });
                ui.add_space(2.0);
                egui::ScrollArea::vertical().id_salt("mprops").auto_shrink([false, false]).max_height(ui.available_height() - 34.0).show(ui, |ui| {
                    for (gi, (g, r)) in rows.iter().enumerate() {
                        egui::CollapsingHeader::new(RichText::new(crate::i18n::tr(g)).strong()).id_salt(("mp", gi)).default_open(true).show(ui, |ui| {
                            egui::Grid::new(("mpg", gi)).num_columns(2).striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                                for (k, v) in r {
                                    ui.label(RichText::new(crate::i18n::tr(k)).weak());
                                    ui.add(egui::Label::new(v).wrap());
                                    ui.end_row();
                                }
                            });
                        });
                    }
                });
            } else {
                ui.label(RichText::new(crate::i18n::tr("Select a model.")).weak());
            }

            // ---- log
            let ui = &mut cols[2];
            ui.strong(crate::i18n::tr("Log"));
            egui::ScrollArea::vertical().id_salt("log").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                for l in &self.log {
                    ui.label(RichText::new(l).small().monospace());
                }
            });
        });
        if let Some(i) = coords {
            self.proj_sel = Some(i);
            self.open_panel(Panel::Coords);
        }
        if let Some(i) = place {
            self.place_at_file_coordinates(i);
        }
        if let Some(i) = export {
            self.request_path(Purpose::ExportCache(i));
        }
        if let Some(i) = remove {
            self.remove_model(i);
            self.refresh_caches();
        }
        if let Some(i) = reload {
            if let Some(m) = self.models[i].clone() {
                self.reload_model(i, m.path.clone());
            }
        }
    }

    // ------------------------------------------------------------------ coordinates
    pub(super) fn coords_ui(&mut self, ui: &mut egui::Ui) {
        let models: Vec<(usize, String)> = self.loaded_models().map(|(i, m)| (i, m.name.clone())).collect();
        if models.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("No models loaded.")).weak());
            return;
        }
        let slot = self.proj_sel.filter(|i| models.iter().any(|m| m.0 == *i)).unwrap_or(models[0].0);
        self.proj_sel = Some(slot);
        columns_or_stack(ui, 2, 300.0, |cols| {
            // ---- model transform
            let ui = &mut cols[0];
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Model transform")).strong());
                let cur = models.iter().find(|m| m.0 == slot).map(|m| m.1.clone()).unwrap_or_default();
                egui::ComboBox::from_id_salt("xfmodel").width(260.0_f32.min(ui.available_width() - 20.0).max(120.0)).selected_text(cur).show_ui(ui, |ui| {
                    for (i, n) in &models {
                        if ui.selectable_label(*i == slot, n).clicked() {
                            self.proj_sel = Some(*i);
                        }
                    }
                });
            });
            if let Some(m) = self.models.get(slot).cloned().flatten() {
                let (a, b) = (self.world(m.aabb.min), self.world(m.aabb.max));
                ui.label(RichText::new(crate::trf!("Current extents: min {}   max {}", Self::fmt_xyz(a), Self::fmt_xyz(b))).weak().small());
            }
            let applied = self.model_xf.get(slot).copied().unwrap_or_default();
            let mut d = self.xf_draft.get(&slot).copied().unwrap_or(applied);
            egui::Grid::new("xfgrid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(crate::i18n::tr("Translation X / Y / Z"));
                ui.horizontal(|ui| {
                    for v in d.translate.iter_mut() {
                        ui.add(egui::DragValue::new(v).speed(0.01).fixed_decimals(3).suffix(" m"));
                    }
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Rotation about Z"));
                ui.add(egui::DragValue::new(&mut d.rot_z).speed(0.1).fixed_decimals(3).suffix(" °"));
                ui.end_row();
                ui.label(crate::i18n::tr("Scale"));
                ui.add(egui::DragValue::new(&mut d.scale).speed(0.001).range(0.001..=1000.0).fixed_decimals(4));
                ui.end_row();
                ui.label(crate::i18n::tr("Rotate / scale about"));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.pivot_origin, false, crate::i18n::tr("model centre"));
                    ui.radio_value(&mut d.pivot_origin, true, crate::i18n::tr("world origin"));
                });
                ui.end_row();
            });
            if d != applied {
                self.xf_draft.insert(slot, d);
            } else {
                self.xf_draft.remove(&slot);
            }
            ui.horizontal_wrapped(|ui| {
                let changed = d != applied;
                if ui.add_enabled(changed, egui::Button::new(RichText::new(crate::i18n::tr("✔ Apply")).strong())).clicked() {
                    self.xf_draft.remove(&slot);
                    self.set_model_xf(slot, d);
                    self.toast("Model transform applied. Re-run clash tests to update the results.");
                }
                if ui.add_enabled(changed, egui::Button::new(crate::i18n::tr("Discard"))).clicked() {
                    self.xf_draft.remove(&slot);
                }
                if ui.add_enabled(!applied.is_identity(), egui::Button::new(crate::i18n::tr("↺ Reset model"))).on_hover_text(crate::i18n::tr("Back to the original coordinates from the file")).clicked() {
                    self.xf_draft.remove(&slot);
                    self.set_model_xf(slot, ModelXf::default());
                }
                if ui.button(crate::i18n::tr("↺ Reset everything")).on_hover_text(crate::i18n::tr("All models and all moved items back to their original coordinates")).clicked() {
                    self.reset_all_transforms();
                    self.toast("All coordinates reset to the original files.");
                }
            });
            ui.label(RichText::new(crate::i18n::tr("The model files are never modified - transforms are stored in the .bimr project.")).weak().small());

            // ---- selected items
            let ui = &mut cols[1];
            ui.label(RichText::new(crate::i18n::tr("Selected items")).strong());
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            let moved_total = self.elem_offsets.len();
            if sel.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("Select items in the 3D view, tree or with Find Items to move them.")).weak());
            } else {
                let bb = self.ids_aabb(&sel);
                let c = self.world(bb.center());
                ui.label(crate::trf!("{} items · centre {} · bottom Z {:.3}", sel.len(), Self::fmt_xyz(c), self.world(bb.min).z));
                let moved_sel: Vec<ElemId> = sel.iter().copied().filter(|i| self.elem_offsets.contains_key(i)).collect();
                if let Some(o) = moved_sel.first().and_then(|i| self.elem_offsets.get(i)) {
                    ui.label(RichText::new(crate::trf!("Moved by {}, {}, {} from the original position", crate::app::fmt_len(o[0] as f64), crate::app::fmt_len(o[1] as f64), crate::app::fmt_len(o[2] as f64))).color(accent()));
                }
                egui::Grid::new("movegrid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Move by ΔX / ΔY / ΔZ"));
                    ui.horizontal(|ui| {
                        for v in self.move_delta.iter_mut() {
                            ui.add(egui::DragValue::new(v).speed(0.01).fixed_decimals(3).suffix(" m"));
                        }
                        if ui.button(crate::i18n::tr("Move")).clicked() {
                            let d = Vec3::new(self.move_delta[0] as f32, self.move_delta[1] as f32, self.move_delta[2] as f32);
                            self.move_selected(d);
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Move centre to X / Y / Z"));
                    ui.horizontal(|ui| {
                        let mut t = self.move_target.unwrap_or([c.x, c.y, c.z]);
                        for v in t.iter_mut() {
                            ui.add(egui::DragValue::new(v).speed(0.01).fixed_decimals(3));
                        }
                        self.move_target = Some(t);
                        if ui.button(crate::i18n::tr("Move")).clicked() {
                            let d = Vec3::new((t[0] - c.x) as f32, (t[1] - c.y) as f32, (t[2] - c.z) as f32);
                            self.move_selected(d);
                            self.move_target = None;
                        }
                        if ui.small_button("⟳").on_hover_text(crate::i18n::tr("Take the current centre")).clicked() {
                            self.move_target = None;
                        }
                    });
                    ui.end_row();
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!moved_sel.is_empty(), egui::Button::new(crate::trf!("↺ Reset selected ({})", moved_sel.len()))).clicked() {
                        self.reset_items(&moved_sel);
                    }
                });
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::trf!("Moved items in the project: {moved_total}"));
                if ui.add_enabled(moved_total > 0, egui::Button::new(crate::i18n::tr("Select moved"))).clicked() {
                    let v: Vec<ElemId> = self.elem_offsets.keys().copied().collect();
                    self.apply(Action::Select(v, false));
                }
                if ui.add_enabled(moved_total > 0, egui::Button::new(crate::i18n::tr("↺ Reset all items"))).clicked() {
                    let v: Vec<ElemId> = self.elem_offsets.keys().copied().collect();
                    self.reset_items(&v);
                }
            });
        });
    }

    pub(super) fn tools_window(&mut self, ctx: &egui::Context) {
        if !self.show_tools {
            return;
        }
        let mut open = true;
        let mut t = self.settings.tools.clone();
        let mut save = false;
        egui::Window::new(crate::i18n::tr("External converters")).open(&mut open).collapsible(false).default_width(640.0).show(ctx, |ui| {
            ui.label(crate::i18n::tr("Optional - ManageBIM uses this program only if it is installed:"));
            ui.add_space(4.0);
            egui::Grid::new("tools").num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
                {
                    let (name, formats, url, path) = ("Navisworks (nwd2bimc.exe)", ".nwd .nwc .nwf .rvt - needs Navisworks Manage / Simulate", "https://www.autodesk.com/products/navisworks", &mut t.navisworks);
                    let ok = !path.is_empty() && std::path::Path::new(path.as_str()).exists();
                    ui.label(RichText::new(if ok { "✔" } else { "✖" }).color(if ok { Color32::from_rgb(60, 170, 80) } else { Color32::from_rgb(210, 70, 60) }));
                    ui.vertical(|ui| {
                        ui.strong(name);
                        ui.label(RichText::new(crate::i18n::tr(formats)).weak().small());
                    });
                    ui.add(egui::TextEdit::singleline(path).desired_width(330.0).hint_text(crate::i18n::tr("path to the program (.exe)")));
                    ui.horizontal(|ui| {
                        #[cfg(windows)]
                        if ui.small_button(crate::i18n::tr("Browse…")).clicked() {
                            if let Some(p) = rfd::FileDialog::new().add_filter("Program", &["exe"]).pick_file() {
                                *path = p.to_string_lossy().to_string();
                            }
                        }
                        ui.hyperlink_to(crate::i18n::tr("Download"), url);
                    });
                    ui.end_row();
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(crate::i18n::tr("Built in (no extra program): IFC, BIMC, glTF / GLB, OBJ + MTL, STL, PLY, DXF, DWG (incl. ACIS solids), STEP, IGES, BREP, FreeCAD .FCStd. Blender, SketchUp, Rhino: export to glTF / OBJ / STEP. DGN: export to IFC or DWG.")).weak().small());
            match crate::occt::status() {
                Ok(v) => ui.label(RichText::new(format!("✔ OpenCascade (STEP / IGES / BREP / FCStd / DWG solids): {v}")).small()),
                Err(e) => ui.label(RichText::new(crate::trf!("✖ OpenCascade runtime unavailable ({e}) - reinstall ManageBIM (the occt folder is missing).")).small().color(Color32::from_rgb(210, 140, 60))),
            };
            // the Navisworks version used for NWD / NWC / RVT (when several are installed)
            let years = crate::formats::navis_years();
            if !years.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Navisworks version"));
                    let cur = if t.navis_year == 0 { crate::trf!("Automatic ({})", years.first().map(|y| y.to_string()).unwrap_or_default()) } else { t.navis_year.to_string() };
                    egui::ComboBox::from_id_salt("navis_year").selected_text(cur).show_ui(ui, |ui| {
                        ui.selectable_value(&mut t.navis_year, 0, crate::i18n::tr("Automatic (newest supported, then the others)"));
                        let mut sorted = years.clone();
                        sorted.sort_unstable();
                        for y in sorted {
                            let label = if y > crate::formats::LAST_SUPPORTED_NAVIS { crate::trf!("{y} (not supported yet)") } else { y.to_string() };
                            ui.selectable_value(&mut t.navis_year, y, label);
                        }
                    });
                })
                .response
                .on_hover_text(crate::i18n::tr("Used to open NWD / NWC / NWF / RVT. If it fails, the other installed versions are tried automatically."));
            }
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Detect automatically")).clicked() {
                    let d = crate::formats::detect_tools();
                    if !d.navisworks.is_empty() {
                        t.navisworks = d.navisworks;
                    }
                }
                if ui.button(RichText::new(crate::i18n::tr("Save")).strong()).clicked() {
                    save = true;
                }
            });
        });
        if t != self.settings.tools || save {
            self.settings.tools = t;
            crate::formats::set_tools(self.settings.tools.clone());
            self.settings.save();
        }
        if !open || save {
            self.show_tools = false;
        }
    }

    // ================================================================== windows
    /// The "As-built check" window: the model versus the point cloud.
    pub(super) fn asbuilt_window(&mut self, ctx: &egui::Context) {
        use crate::asbuilt::Status;
        if !self.asbuilt_open {
            return;
        }
        let mut open = true;
        let mut acts: Vec<Action> = Vec::new();
        let mut run = false;
        let mut colors: Option<bool> = None;
        egui::Window::new(crate::theme::icon_job("☁", crate::i18n::tr("As-built check  (model vs point cloud)"), 14.0, ctx.global_style().visuals.text_color()))
            .id(egui::Id::unique("asbuilt_win"))
            .open(&mut open)
            .default_size([520.0, 440.0])
            .resizable(true)
            .show(ctx, |ui| {
                let clouds = self.loaded_models().filter(|(_, m)| m.cloud.is_some()).count();
                let designs = self.loaded_models().filter(|(_, m)| m.cloud.is_none()).count();
                ui.label(RichText::new(crate::trf!("{clouds} point cloud(s) · {designs} model(s). Every visible element is sampled on its surface; it counts as built when scan points cover enough of it.")).small().weak());
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Tolerance"));
                    let mut mm = self.asbuilt_params.tol * 1000.0;
                    if ui.add(egui::DragValue::new(&mut mm).range(5.0..=500.0).speed(1.0).suffix(" mm")).on_hover_text(crate::i18n::tr("Maximum distance between the scan points and the model surface")).changed() {
                        self.asbuilt_params.tol = mm / 1000.0;
                    }
                    ui.label(crate::i18n::tr("Built ≥"));
                    let mut b = self.asbuilt_params.built * 100.0;
                    if ui.add(egui::DragValue::new(&mut b).range(5.0..=100.0).speed(1.0).suffix(" %")).on_hover_text(crate::i18n::tr("Coverage for 'Built' (hidden faces are never scanned, so this is low)")).changed() {
                        self.asbuilt_params.built = b / 100.0;
                    }
                    ui.label(crate::i18n::tr("Partial ≥"));
                    let mut pp = self.asbuilt_params.partial * 100.0;
                    if ui.add(egui::DragValue::new(&mut pp).range(1.0..=100.0).speed(1.0).suffix(" %")).changed() {
                        self.asbuilt_params.partial = pp / 100.0;
                    }
                });
                ui.horizontal(|ui| {
                    run = ui.add_enabled(clouds > 0 && designs > 0, egui::Button::new(RichText::new(crate::i18n::tr("▶ Run check")).strong().color(crate::theme::on_accent())).fill(accent())).clicked();
                    let has = self.asbuilt.is_some();
                    let mut show = self.asbuilt_show;
                    if ui.add_enabled(has, egui::Checkbox::new(&mut show, crate::i18n::tr("Colour the model"))).changed() {
                        colors = Some(show);
                    }
                    if ui.add_enabled(has, egui::Button::new("📊 Excel…")).clicked() {
                        self.request_path(Purpose::ExportAsBuilt);
                    }
                    if ui.add_enabled(has, egui::Button::new(crate::i18n::tr("⚠ Add scan clashes"))).on_hover_text(crate::i18n::tr("Send Missing / Partial items to Clash Detective as a 'Scan vs Model' test")).clicked() {
                        self.add_scan_clashes();
                    }
                });
                let Some(res) = &self.asbuilt else {
                    if clouds == 0 {
                        ui.label(RichText::new(crate::i18n::tr("Open the scan (E57 / LAS) and Append the design model (or the other way round), then Run check.")).weak());
                    }
                    return;
                };
                ui.separator();
                // summary by status: click = filter, select / isolate buttons
                ui.horizontal_wrapped(|ui| {
                    for s in Status::ALL {
                        let n = res.iter().filter(|r| r.status == s).count();
                        let c = s.color();
                        let on = self.asbuilt_filter == Some(s);
                        let (dr, _) = ui.allocate_exact_size(EV::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 4.5, Color32::from_rgb(c[0], c[1], c[2]));
                        if ui.selectable_label(on, format!("{} {}", crate::i18n::tr(s.label()), n)).clicked() {
                            self.asbuilt_filter = if on { None } else { Some(s) };
                        }
                    }
                });
                let shown: Vec<&crate::asbuilt::ElemResult> = res.iter().filter(|r| self.asbuilt_filter.map(|f| f == r.status).unwrap_or(true)).collect();
                let ids: Vec<ElemId> = shown.iter().map(|r| r.id).collect();
                ui.horizontal(|ui| {
                    if ui.small_button(crate::i18n::tr("Select")).clicked() {
                        acts.push(Action::Select(ids.clone(), false));
                    }
                    if ui.small_button(crate::i18n::tr("Isolate")).clicked() {
                        acts.push(Action::Isolate(ids.clone()));
                    }
                    ui.label(RichText::new(crate::trf!("{} elements", shown.len())).small().weak());
                });
                egui::ScrollArea::vertical().id_salt("asb_list").auto_shrink([false, false]).show_rows(ui, 21.0, shown.len().min(5000), |ui, range| {
                    for r in &shown[range] {
                        let (name, ty) = self.elem(r.id).map(|(_, e)| (e.name.clone(), e.ifc_type.clone())).unwrap_or_default();
                        let c = r.status.color();
                        let label = format!("{name}  ·  {ty}  ·  {:.0}%", r.coverage * 100.0);
                        let resp = tree_row(ui, &label, None, Some(Color32::from_rgb(c[0], c[1], c[2])), self.selected.contains(&r.id), false, false);
                        if resp.clicked() {
                            acts.push(Action::Select(vec![r.id], ui.input(|i| i.modifiers.ctrl)));
                        }
                        if resp.double_clicked() {
                            acts.push(Action::Focus(vec![r.id]));
                        }
                    }
                });
            });
        if !open {
            self.asbuilt_open = false;
        }
        if let Some(on) = colors {
            self.asbuilt_colors(on);
        }
        if run {
            self.run_asbuilt();
        }
        for a in acts {
            self.apply(a);
        }
    }
}
