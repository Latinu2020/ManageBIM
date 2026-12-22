//! The "Coordination objects" window: the list of maintenance zones, proposed openings and reserved
//! volumes, with dimensions, position, status, host and the link to Clash Detective.
use super::*;
use crate::coord_objects::{CoordKind, STATUSES};
use crate::model::Aabb;

impl App {
    /// The group in the Coordination tab (ribbon).
    pub(super) fn coord_ribbon(&mut self, ui: &mut egui::Ui) {
        let has = self.loaded_models().next().is_some();
        rgroup(ui, "Coordination objects", |ui| {
            for k in CoordKind::ALL {
                let short = match k {
                    CoordKind::Clearance => "Clearance",
                    CoordKind::ProvisionForVoid => "Void",
                    CoordKind::Placeholder => "Placeholder",
                };
                // opens the window with the type prepared; the object is created only when you press Create
                let on = self.coord_open && self.coord_pending == Some(k);
                if rbtn(ui, k.icon(), short, &format!("{} - {} {}", crate::i18n::tr(k.label()), crate::i18n::tr(k.tip()), crate::i18n::tr("Opens the Coordination objects window; press Create there to add one around the selection, or at the centre of the view.")), on, has).clicked() {
                    if on {
                        self.coord_pending = None;
                    } else {
                        self.coord_pending = Some(k);
                        self.coord_open = true;
                    }
                }
            }
            if rbtn(ui, "⚡", "Auto voids", "Propose a provision for void wherever a pipe, duct or cable tray crosses a wall or slab (only the selected services, when something is selected)", false, has).clicked() {
                self.auto_voids();
            }
            if rbtn(ui, "📋", "Objects", "Coordination objects window: sizes, position, status, host element, visibility", self.coord_open, true).clicked() {
                self.coord_open = !self.coord_open;
            }
        });
        rgroup(ui, "Space checks", |ui| {
            let busy = self.clash.job.is_some();
            if rbtn(ui, "↕", "Headroom", "Clear height check (beams, ducts, pipes, trays, stairs under the minimum height above floor slabs). Adds the test to Clash Detective - or opens it - at its settings: set the height and grid step, then press Run Test. Add more from Clash Detective › Templates (e.g. 2.10 m and 2.40 m).", false, has && !busy).clicked() {
                self.run_space_check(crate::egress::Check::Headroom);
            }
            if rbtn(ui, "🚪", "Egress", "Escape route check (walking distance to the nearest exit, floors without an exit). Adds the test to Clash Detective - or opens it - at its settings: set the maximum distance, then press Run Test.", false, has && !busy).clicked() {
                self.run_space_check(crate::egress::Check::Egress);
            }
        });
    }

    /// The Headroom / Egress buttons: the special test (created once, with its parameters), run and shown.
    fn run_space_check(&mut self, check: crate::egress::Check) {
        let idx = match self.clash.tests.iter().position(|t| t.special.map(|s| s.0) == Some(check)) {
            Some(i) => i,
            None => {
                let want = match check {
                    crate::egress::Check::Headroom => "Headroom",
                    crate::egress::Check::Egress => "Egress",
                };
                let Some((_, _, t)) = crate::app::ClashTest::templates().into_iter().find(|(n, _, _)| n.starts_with(want)) else { return };
                self.clash.tests.push(t);
                self.clash.tests.len() - 1
            }
        };
        // the test opens at the parameters (Select): the height / distance / step are adjusted, then Run Test
        self.cur_test = idx;
        self.cur_result = None;
        self.sel_results.clear();
        self.clash.subtab = 2;
        self.open_panel(Panel::Clash);
        self.toast(format!("\"{}\": adjust the settings, then press Run Test.", self.clash.tests[idx].name));
    }

    pub(super) fn coord_objects_window(&mut self, ctx: &egui::Context) {
        if !self.coord_open {
            return;
        }
        let mut open = true;
        let mut rebuild = false;
        let mut remove: Option<usize> = None;
        let mut select: Option<usize> = None;
        let mut zoom: Option<usize> = None;
        egui::Window::new(crate::theme::icon_job("🛡", crate::i18n::tr("Coordination objects"), 14.0, ctx.global_style().visuals.text_color()))
            .id(egui::Id::unique("coord_win"))
            .open(&mut open)
            // in the bottom-left corner, not over the centre of the view where the object and its gizmo are
            .default_size([560.0, 420.0])
            .default_pos(ctx.content_rect().left_bottom() + EV::new(330.0, -470.0))
            .min_width(480.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.menu_button(RichText::new(crate::i18n::tr("➕ Add ⏷")).strong(), |ui| {
                        for k in CoordKind::ALL {
                            if ui.button(format!("{}  {}", k.icon(), crate::i18n::tr(k.label()))).on_hover_text(crate::i18n::tr(k.tip())).clicked() {
                                self.add_coord_object(k);
                                ui.close();
                            }
                        }
                    });
                    if ui.button(crate::i18n::tr("⚡ Auto voids")).on_hover_text(crate::i18n::tr("A void wherever a pipe / duct / cable tray crosses a wall or slab")).clicked() {
                        self.auto_voids();
                    }
                    if ui.button(crate::i18n::tr("➡ Send to Revit / Navisworks")).on_hover_text(crate::i18n::tr("Show the visible clearance zones, voids and placeholders in Revit or Navisworks (display only, nothing is changed): press ManageBIM › Coordination there")).clicked() {
                        self.send_coord_to_revit();
                    }
                    if ui.button(crate::i18n::tr("⚠ Clash test")).on_hover_text(crate::i18n::tr("New Clash Detective test: coordination objects vs all models (what enters a clearance zone, what a void hits...)")).clicked() {
                        self.coord_clash_test();
                    }
                    ui.menu_button(crate::i18n::tr("🎨 Colours ⏷"), |ui| {
                        let mut p = self.settings.clash_ui.clone();
                        super::coordination::zone_colors_ui(ui, &mut p);
                        if p != self.settings.clash_ui {
                            self.settings.clash_ui = p;
                            self.settings.save();
                            self.colors_dirty = true;
                        }
                    });
                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Margins")).small().weak());
                    ui.add(egui::DragValue::new(&mut self.coord_margin).range(0.0..=5.0).speed(0.01).max_decimals(2).suffix(" m")).on_hover_text(crate::i18n::tr("Clearance zone: distance around the selected equipment"));
                    ui.add(egui::DragValue::new(&mut self.void_margin).range(0.0..=1.0).speed(0.005).max_decimals(3).suffix(" m")).on_hover_text(crate::i18n::tr("Auto voids: gap around the service on each side"));
                });
                ui.separator();
                // type chosen from the ribbon: a confirmation bar (nothing is created until you press Create)
                if let Some(k) = self.coord_pending {
                    let nsel = self.selected.iter().filter(|id| Some(id.m as usize) != self.coord_slot).count();
                    let where_ = if nsel > 0 {
                        crate::trf!("around the {nsel} selected item(s){}", if k == CoordKind::Clearance { crate::trf!(" + {:.2} m margin", self.coord_margin) } else { String::new() })
                    } else {
                        crate::i18n::tr("at the centre of the view (select elements first to wrap them)").to_string()
                    };
                    let c = self.coord_color(k);
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 34))
                        .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(c[0], c[1], c[2])))
                        .corner_radius(4.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(crate::trf!("{} New {}", k.icon(), crate::i18n::tr(k.label()))).strong());
                                ui.label(RichText::new(where_).small().weak());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(crate::i18n::tr("Cancel")).clicked() {
                                        self.coord_pending = None;
                                    }
                                    if ui.button(RichText::new(crate::i18n::tr("➕ Create")).strong()).clicked() {
                                        self.coord_pending = None;
                                        self.add_coord_object(k);
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
                if self.coord_objects.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(crate::i18n::tr("No coordination objects yet.")).strong());
                    ui.label(RichText::new(crate::i18n::tr("• Clearance zone: select equipment (AHU, boiler, panel) and press Clearance - a zone with the margin above appears around it.\n• Provision for void: Auto voids finds every pipe / duct / tray crossing a wall or slab; or select one and press Void.\n• Placeholder: reserve space for equipment that is not modelled yet, or a corridor for a route.\nAll of them take part in Clash Detective and are exported to IFC.")).small().weak());
                    return;
                }
                let counts: Vec<usize> = CoordKind::ALL.iter().map(|k| self.coord_objects.iter().filter(|o| o.kind == *k).count()).collect();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::trf!("{} clearance · {} voids · {} placeholders", counts[0], counts[1], counts[2])).small().weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // the 3D gizmo for the chosen object (as for lights)
                        for (m, label, tip) in [(2u8, "⟳ Rotate", "Drag the blue circle to turn the object around the vertical axis (Shift: 15° steps)"), (1, "✋ Move", "Drag the X / Y / Z arrows to move the object"), (0, "↔ Resize", "Drag the arrows on the faces to change the size")] {
                            if ui.selectable_label(self.coord_mode == m, crate::i18n::tr(label)).on_hover_text(crate::i18n::tr(tip)).clicked() {
                                self.coord_mode = m;
                            }
                        }
                        ui.label(RichText::new(crate::i18n::tr("Gizmo")).small().weak());
                    });
                });
                let list_h = (ui.available_height() * 0.5).clamp(120.0, 300.0);
                egui::ScrollArea::vertical().id_salt("coord_list").max_height(list_h).auto_shrink([false, true]).show(ui, |ui| {
                    for i in 0..self.coord_objects.len() {
                        let sel = self.coord_sel == Some(i);
                        let c = self.coord_color(self.coord_objects[i].kind);
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(EV::new(10.0, 16.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
                            let mut vis = self.coord_objects[i].visible;
                            if ui.checkbox(&mut vis, "").on_hover_text(crate::i18n::tr("Show / hide in 3D")).changed() {
                                self.coord_objects[i].visible = vis;
                                rebuild = true;
                            }
                            let o = &self.coord_objects[i];
                            let s = o.size();
                            if ui.selectable_label(sel, format!("{} {}", o.kind.icon(), o.name)).clicked() {
                                select = Some(i);
                            }
                            ui.label(RichText::new(format!("{:.0}×{:.0}×{:.0} mm", s.x * 1000.0, s.y * 1000.0, s.z * 1000.0)).small().monospace().weak());
                            ui.label(RichText::new(&o.status).small());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("🗑").on_hover_text(crate::i18n::tr("Delete")).clicked() {
                                    remove = Some(i);
                                }
                                if ui.small_button("🔍").on_hover_text(crate::i18n::tr("Select and zoom to it")).clicked() {
                                    zoom = Some(i);
                                }
                            });
                        });
                    }
                });
                ui.separator();
                // ---- the editor of the chosen object
                let Some(i) = self.coord_sel.filter(|&i| i < self.coord_objects.len()) else {
                    ui.label(RichText::new(crate::i18n::tr("Click an object to edit it.")).small().weak());
                    return;
                };
                let mut changed = false;
                egui::Grid::new("coord_edit").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                    let o = &mut self.coord_objects[i];
                    ui.label(crate::i18n::tr("Name"));
                    changed |= ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(300.0)).lost_focus();
                    ui.end_row();
                    ui.label(crate::i18n::tr("Kind"));
                    egui::ComboBox::from_id_salt("coord_kind").selected_text(crate::i18n::tr(o.kind.label())).show_ui(ui, |ui| {
                        for k in CoordKind::ALL {
                            changed |= ui.selectable_value(&mut o.kind, k, crate::i18n::tr(k.label())).on_hover_text(crate::i18n::tr(k.tip())).changed();
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Status"));
                    egui::ComboBox::from_id_salt("coord_status").selected_text(o.status.clone()).show_ui(ui, |ui| {
                        for s in STATUSES {
                            if ui.selectable_label(o.status == s, s).clicked() {
                                o.status = s.into();
                                changed = true;
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Size W × D × H"));
                    ui.horizontal(|ui| {
                        let mut s = o.size() * 1000.0;
                        let mut any = false;
                        for (k, sfx) in [(0usize, " mm W"), (1, " mm D"), (2, " mm H")] {
                            any |= ui.add(egui::DragValue::new(&mut s[k]).range(10.0..=100_000.0).speed(5.0).max_decimals(0).suffix(sfx)).changed();
                        }
                        if any {
                            o.set_size(s / 1000.0);
                            changed = true;
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Centre X / Y / Z"));
                    ui.horizontal(|ui| {
                        let mut c = o.center();
                        let mut any = false;
                        for k in 0..3 {
                            any |= ui.add(egui::DragValue::new(&mut c[k]).speed(0.01).max_decimals(3).suffix(" m")).changed();
                        }
                        if any {
                            o.set_center(c);
                            changed = true;
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Rotation"));
                    ui.horizontal(|ui| {
                        changed |= ui.add(egui::DragValue::new(&mut o.rot_deg).range(-360.0..=360.0).speed(0.5).max_decimals(1).suffix("°")).on_hover_text(crate::i18n::tr("Turn around the vertical axis through the centre")).changed();
                        if ui.small_button("0°").clicked() { o.rot_deg = 0.0; changed = true; }
                        if ui.small_button("+90°").clicked() { o.rot_deg = (o.rot_deg + 90.0) % 360.0; changed = true; }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Discipline"));
                    changed |= ui.add(egui::TextEdit::singleline(&mut o.discipline).hint_text(crate::i18n::tr("MEP - HVAC, Structure…")).desired_width(300.0)).lost_focus();
                    ui.end_row();
                    if o.kind == CoordKind::ProvisionForVoid {
                        ui.label(crate::i18n::tr("Host"));
                        changed |= ui.add(egui::TextEdit::singleline(&mut o.host).hint_text(crate::i18n::tr("wall / slab name or GUID")).desired_width(300.0)).lost_focus();
                        ui.end_row();
                    }
                    ui.label(crate::i18n::tr("Note"));
                    changed |= ui.add(egui::TextEdit::multiline(&mut o.note).desired_rows(2).desired_width(300.0)).lost_focus();
                    ui.end_row();
                });
                if ui.button(crate::i18n::tr("🎯 Fit to selection")).on_hover_text(crate::i18n::tr("Resize this object to the box of the selected elements (plus the clearance margin for clearance zones)")).clicked() {
                    let m = if self.coord_objects[i].kind == CoordKind::Clearance { self.coord_margin } else { 0.0 };
                    let mut bb = Aabb::EMPTY;
                    for id in &self.selected {
                        if Some(id.m as usize) == self.coord_slot {
                            continue;
                        }
                        if let Some((_, e)) = self.elem(*id) {
                            bb.union(&e.aabb);
                        }
                    }
                    if bb.is_valid() {
                        self.coord_objects[i].min = (bb.min - Vec3::splat(m)).to_array();
                        self.coord_objects[i].max = (bb.max + Vec3::splat(m)).to_array();
                        changed = true;
                    }
                }
                if changed {
                    rebuild = true;
                }
            });
        self.coord_open = open;
        if !open {
            self.coord_pending = None;
        }
        if let Some(i) = remove {
            self.remove_coord_object(i);
        } else if rebuild {
            self.rebuild_coord_model();
        }
        if let Some(i) = select.or(zoom) {
            self.coord_sel = Some(i);
            if let Some(s) = self.coord_slot {
                let id = ElemId { m: s as u32, e: i as u32 };
                self.apply(Action::Select(vec![id], false));
                if zoom.is_some() {
                    self.apply(Action::Focus(vec![id]));
                }
            }
        }
    }
}
