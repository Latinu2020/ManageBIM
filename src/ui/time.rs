//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    pub(super) fn timeliner_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("➕ Task")).clicked() {
                let start = self.sim_range().map(|r| r.1 + 1).unwrap_or_else(timeline::today);
                let n = self.tasks.len() + 1;
                self.tasks.push(timeline::Task { name: format!("Task {n}"), start, end: start + 13, kind: TaskKind::Construct, rule: String::new(), elems: Vec::new() });
                self.cur_task = Some(self.tasks.len() - 1);
                self.invalidate_sim();
            }
            if ui.add_enabled(self.cur_task.is_some() && !self.selected.is_empty(), egui::Button::new(crate::i18n::tr("Attach selection"))).clicked() {
                self.attach_selection();
            }
            if ui.add_enabled(self.cur_task.is_some(), egui::Button::new(crate::i18n::tr("Detach all"))).clicked() {
                if let Some(t) = self.cur_task.and_then(|t| self.tasks.get_mut(t)) {
                    t.elems.clear();
                }
                self.invalidate_sim();
            }
            if ui.button(crate::i18n::tr("Auto-attach using rules")).on_hover_text(crate::i18n::tr("Rule: “set:SetName”, “Level=Ground Floor; IFC Type=IfcWall” or free text")).clicked() {
                let mut tot = 0;
                for i in 0..self.tasks.len() {
                    let e = self.rule_elems(&self.tasks[i].rule.clone());
                    if !e.is_empty() {
                        tot += e.len();
                        self.tasks[i].elems = e;
                    }
                }
                self.invalidate_sim();
                self.toast(format!("Auto-attach: {tot} attachments."));
            }
            if ui.add_enabled(self.cur_task.is_some(), egui::Button::new(crate::i18n::tr("🗑 Delete"))).clicked() {
                if let Some(t) = self.cur_task.take() {
                    if t < self.tasks.len() {
                        self.tasks.remove(t);
                    }
                }
                self.invalidate_sim();
            }
            ui.separator();
            if ui.button(crate::i18n::tr("Import…")).on_hover_text(crate::i18n::tr("CSV (Name;Start;End;Type;Rule - dates YYYY-MM-DD or DD.MM.YYYY), MS Project XML or Primavera P6 XML.
In MS Project / P6, link a task with [Level=Level 1;Type=IfcSlab] at the end of its name.")).clicked() {
                self.request_path(Purpose::ImportTasksCsv);
            }
            if ui.button(crate::i18n::tr("Export CSV")).clicked() {
                self.request_path(Purpose::ExportTasksCsv);
            }
        });
        ui.separator();
        let avail = ui.available_size();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(EV::new(avail.x * 0.52, avail.y), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_max_width(avail.x * 0.52);
                let mut clicked = None;
                let mut changed = false;
                // right click > Rename: the row being renamed, kept between frames
                let rename_key = egui::Id::unique("mb_tasks_rename");
                let mut renaming: Option<usize> = ui.data(|d| d.get_temp(rename_key));
                let cur = self.cur_task;
                let tasks = &mut self.tasks;
                let mh = (ui.available_height() - 30.0).max(60.0);
                super::table::table(ui)
                    .id_salt("tasks")
                    .max_scroll_height(mh)
                    .auto_shrink([false, true])
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(super::table::text(140.0))
                    .column(super::table::num(84.0))
                    .column(super::table::num(84.0))
                    .column(super::table::num(100.0))
                    .column(super::table::text(140.0))
                    .column(Column::remainder().at_least(50.0))
                    .header(20.0, |mut h| {
                        for n in ["Name", "Start", "End", "Type", "Rule", "Items"] {
                            h.col(|ui| {
                                ui.strong(crate::i18n::tr(n));
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(24.0, tasks.len(), |mut row| {
                            let i = row.index();
                            row.set_selected(cur == Some(i));
                            let t = &mut tasks[i];
                            row.col(|ui| {
                                if let Some(new) = super::table::name_cell(ui, egui::Id::unique("mb_tasks"), i, &mut renaming, &t.name) {
                                    t.name = new;
                                    changed = true;
                                }
                            });
                            row.col(|ui| {
                                changed |= date_edit(ui, egui::Id::unique(("ts", i)), &mut t.start);
                            });
                            row.col(|ui| {
                                changed |= date_edit(ui, egui::Id::unique(("te", i)), &mut t.end);
                            });
                            row.col(|ui| {
                                egui::ComboBox::from_id_salt(("tk", i)).width(90.0).selected_text(crate::i18n::tr(t.kind.label())).show_ui(ui, |ui| {
                                    for k in [TaskKind::Construct, TaskKind::Demolish, TaskKind::Temporary] {
                                        changed |= ui.selectable_value(&mut t.kind, k, crate::i18n::tr(k.label())).changed();
                                    }
                                });
                            });
                            row.col(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut t.rule).desired_width(f32::INFINITY).hint_text(crate::i18n::tr("e.g. Level=Ground Floor")));
                            });
                            row.col(|ui| {
                                ui.label(t.elems.len().to_string());
                            });
                            let r = row.response();
                            if r.clicked() {
                                clicked = Some(i);
                            }
                            // mouse: right click > Rename
                            r.context_menu(|ui| {
                                super::table::rename_item(ui, &mut renaming, i);
                            });
                        });
                    });
                // the rename state must carry over between frames (the context menu
                // opens in a later layer, the cell reads it on the next frame)
                ui.data_mut(|d| match renaming {
                    Some(r) => {
                        d.insert_temp(rename_key, r);
                    }
                    None => {
                        d.remove::<usize>(rename_key);
                    }
                });
                if changed {
                    for t in self.tasks.iter_mut() {
                        t.end = t.end.max(t.start);
                    }
                    self.invalidate_sim();
                }
                if let Some(i) = clicked {
                    self.cur_task = Some(i);
                    let e = self.tasks[i].elems.clone();
                    if !e.is_empty() {
                        self.apply(Action::Select(e, false));
                    }
                }
                if self.tasks.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("Add tasks or import a CSV schedule, attach elements (selection or rules) and start the simulation.")).weak());
                }
            });
            ui.separator();
            ui.vertical(|ui| self.simulation_ui(ui));
        });
    }

    pub(super) fn simulation_ui(&mut self, ui: &mut egui::Ui) {
        let range = self.sim_range();
        ui.horizontal_wrapped(|ui| {
            let was = self.sim.active;
            ui.checkbox(&mut self.sim.active, RichText::new(crate::i18n::tr("4D Simulation")).strong());
            if self.sim.active && !was {
                if let Some((s, e)) = range {
                    if self.sim.day < s as f32 - 1.0 || self.sim.day > e as f32 + 1.0 {
                        self.sim.day = s as f32;
                    }
                }
                self.invalidate_sim();
            }
            if ui.checkbox(&mut self.sim.only_linked, crate::i18n::tr("Show only scheduled elements")).on_hover_text(crate::i18n::tr("Hide everything that is not attached to a task - you see only what is being built")).clicked() {
                self.colors_dirty = true;
            }
            // the buttons are enabled only with a schedule range
            let (r0, r1) = range.unwrap_or_default();
            ui.add_enabled_ui(self.sim.active && range.is_some(), |ui| {
                if ui.button("⏮").clicked() {
                    self.sim.day = r0 as f32 - 0.5;
                    self.sim.play = false;
                }
                let pl = if self.sim.play { "⏸ Pause" } else { "▶ Play" };
                if ui.button(crate::i18n::tr(pl)).clicked() {
                    if !self.sim.play && self.sim.day >= r1 as f32 + 0.99 {
                        self.sim.day = r0 as f32 - 0.5;
                    }
                    self.sim.play = !self.sim.play;
                }
                if ui.button("⏭").clicked() {
                    self.sim.day = r1 as f32 + 1.0;
                    self.sim.play = false;
                }
                ui.add(egui::DragValue::new(&mut self.sim.speed).range(0.5..=365.0).speed(0.5).suffix(crate::i18n::tr(" days/s")));
            });
        });
        let Some((s, e)) = range else {
            ui.label(RichText::new(crate::i18n::tr("No tasks.")).weak());
            return;
        };
        ui.add_enabled_ui(self.sim.active, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 120.0).max(100.0);
            ui.add(egui::Slider::new(&mut self.sim.day, (s as f32 - 1.0)..=(e as f32 + 1.0)).show_value(false));
        });
        ui.label(RichText::new(crate::trf!("Date: {}   (range {} – {})", timeline::fmt_date(self.sim.day.floor() as i32), timeline::fmt_date(s), timeline::fmt_date(e))).strong());
        // ---- Gantt
        let h = (self.tasks.len() as f32 * 18.0 + 24.0).max(60.0);
        egui::ScrollArea::vertical().id_salt("gantt").auto_shrink([false, false]).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(EV::new(ui.available_width(), h), Sense::click());
            let p = ui.painter_at(rect);
            let pal = self.pal();
            p.rect_filled(rect, 4.0, pal.gantt_bg);
            let span = (e - s + 1).max(1) as f32;
            let x = |d: f32| rect.left() + 6.0 + (d - s as f32) / span * (rect.width() - 12.0);
            // monthly grid
            let (mut y0, mut m0, _) = timeline::civil_from_days(s);
            loop {
                let d = timeline::days_from_civil(y0, m0, 1);
                if d > e {
                    break;
                }
                if d >= s {
                    let xx = x(d as f32);
                    p.line_segment([Pos2::new(xx, rect.top()), Pos2::new(xx, rect.bottom())], Stroke::new(1.0_f32, pal.gantt_grid));
                    p.text(Pos2::new(xx + 2.0, rect.top() + 2.0), Align2::LEFT_TOP, format!("{y0}-{m0:02}"), FontId::proportional(10.0), pal.gantt_text.gamma_multiply(0.7));
                }
                m0 += 1;
                if m0 > 12 {
                    m0 = 1;
                    y0 += 1;
                }
            }
            for (i, t) in self.tasks.iter().enumerate() {
                let yy = rect.top() + 18.0 + i as f32 * 18.0;
                let col = match t.kind {
                    TaskKind::Construct => timeline::COL_CONSTRUCT,
                    TaskKind::Demolish => timeline::COL_DEMOLISH,
                    TaskKind::Temporary => timeline::COL_TEMP,
                };
                let r = Rect::from_min_max(Pos2::new(x(t.start as f32), yy + 2.0), Pos2::new(x(t.end as f32 + 1.0).max(x(t.start as f32) + 3.0), yy + 15.0));
                let mut c = Color32::from_rgb(col[0], col[1], col[2]);
                if self.cur_task == Some(i) {
                    p.rect_stroke(r.expand(1.5), 3.0, Stroke::new(1.5_f32, pal.gantt_text), egui::StrokeKind::Middle);
                } else {
                    c = c.gamma_multiply(0.8);
                }
                p.rect_filled(r, 2.0, c);
                let g = p.layout_no_wrap(t.name.clone(), FontId::proportional(11.0), Color32::WHITE);
                let tp = if g.size().x + 6.0 < r.width() { Pos2::new(r.left() + 3.0, r.center().y - g.size().y / 2.0) } else { Pos2::new(r.right() + 4.0, r.center().y - g.size().y / 2.0) };
                let fg = if g.size().x + 6.0 < r.width() { Color32::from_rgb(15, 20, 25) } else { pal.gantt_text };
                p.galley_with_override_text_color(tp, g, fg);
            }
            let cx = x(self.sim.day);
            p.line_segment([Pos2::new(cx, rect.top()), Pos2::new(cx, rect.bottom())], Stroke::new(2.0_f32, Color32::from_rgb(255, 70, 70)));
            if resp.clicked() {
                if let Some(pp) = resp.interact_pointer_pos() {
                    let i = ((pp.y - rect.top() - 18.0) / 18.0).floor();
                    if i >= 0.0 && (i as usize) < self.tasks.len() {
                        self.cur_task = Some(i as usize);
                    }
                    if self.sim_view() {
                        self.sim.day = s as f32 + (pp.x - rect.left() - 6.0) / (rect.width() - 12.0) * span;
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------------ viewpoints
    pub(super) fn viewpoints_ui(&mut self, ui: &mut egui::Ui) {
        use crate::markup::{PRIORITIES, STATUSES};
        // Professional toolbar: compact, grouped cards, with visible Phosphor glyphs.
        let card = |ui: &mut egui::Ui, ic: &str, label: &str, tip: &str, enabled: bool| -> bool {
            let txt = crate::theme::icon_job(ic, crate::i18n::tr(label), 12.0, ui.visuals().text_color());
            let btn = egui::Button::new(txt).frame(false).corner_radius(6.0_f32).min_size(egui::vec2(0.0, 24.0));
            ui.add_enabled(enabled, btn).on_hover_text(crate::i18n::tr(tip)).clicked()
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // --- Save / Folders
            if card(ui, "📷", "Save view", "Save the current camera, section, hidden items and redlines as a viewpoint", true) {
                self.save_viewpoint();
            }
            if card(ui, "📁", "Folder", "A folder for viewpoints / markups. Drag viewpoints onto it; its … menu exports only its content.", true) {
                self.vp_new_folder();
            }
            ui.separator();
            // --- Export
            let can = !self.viewpoints.is_empty();
            if card(ui, "📄", "HTML", "Export the viewpoint report as HTML", can) { self.request_path(Purpose::ExportVpHtml); }
            if card(ui, "📊", "Excel", "Export the viewpoints and issues as an Excel workbook", can) { self.request_path(Purpose::ExportVpXlsx); }
            if card(ui, "📄", "PDF", "One A3-A0 PDF sheet per viewpoint, with the title block", can) { self.request_path(Purpose::ExportVpPdf); }
            if card(ui, "📤", "BCF", "Export issues as BCF 2.1 (Revit, ACC, Solibri, BIMcollab...)", can) { self.request_path(Purpose::ExportBcf); }
            if card(ui, "🧭", "Navis", "Export viewpoints as Navisworks XML (Saved Viewpoints > right-click > Import Viewpoints)", can) { self.request_path(Purpose::ExportNavisXml); }
            if card(ui, "📦", "Batch", "Export all to a folder: PDF sheets, HTML + Excel report, BCF issues", can) { self.request_path(Purpose::ExportBatch); }
            ui.separator();
            // --- Import
            if card(ui, "📥", "BCF", "Import BCF 2.1 / 3.0: camera, status, comments, selected elements", true) { self.request_path(Purpose::ImportBcf); }
            if card(ui, "📥", "Navis", "Import Navisworks viewpoints: camera, section box, comments, redlines", true) { self.request_path(Purpose::ImportNavisXml); }
        });
        ui.separator();
        if self.viewpoints.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("No saved viewpoints. Save one, or just draw a redline (Review tab) - a viewpoint is created automatically.")).weak());
            return;
        }
        if self.vp_sel >= self.viewpoints.len() {
            self.vp_sel = self.viewpoints.len() - 1;
        }
        let mut restore = None;
        let mut del = None;
        let mut update = false;
        let (mut show_view, mut add_view) = (None, false);
        let w = ui.available_width();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(EV::new((w * 0.36).max(220.0), ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                self.vp_tree_ui(ui, &mut restore);
            });
            ui.separator();
            ui.vertical(|ui| {
                let i = self.vp_sel;
                let who = crate::markup::user_name();
                let v = &mut self.viewpoints[i];
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut v.name).desired_width(240.0).font(egui::TextStyle::Heading));
                    let go = egui::Button::new(crate::theme::icon_job("▶", crate::i18n::tr("Go to"), 12.0, accent())).frame(false).corner_radius(6.0_f32);
                    if ui.add(go).on_hover_text(crate::i18n::tr("Restore the camera, section and hidden items of this viewpoint")).clicked() {
                        restore = Some(i);
                    }
                    let upd = egui::Button::new(crate::theme::icon_job("⟳", crate::i18n::tr("Update"), 12.0, ui.visuals().text_color())).frame(false).corner_radius(6.0_f32);
                    if ui.add(upd).on_hover_text(crate::i18n::tr("Store the current camera, section, hidden items and selection")).clicked() {
                        update = true;
                    }
                    let clear = egui::Button::new(crate::theme::icon_job("✖", crate::i18n::tr("Clear"), 12.0, ui.visuals().weak_text_color())).frame(false).corner_radius(6.0_f32);
                    if ui.add_enabled(!v.redlines.is_empty(), clear).on_hover_text(crate::i18n::tr("Remove the redlines of this viewpoint")).clicked() {
                        v.redlines.clear();
                    }
                    let trash = egui::Button::new(crate::theme::icon_job("🗑", "", 13.0, Color32::from_rgb(248, 113, 113))).frame(false).corner_radius(6.0_f32);
                    if ui.add(trash).on_hover_text(crate::i18n::tr("Delete viewpoint")).clicked() {
                        del = Some(i);
                    }
                });
                // the views of the issue: the first is the viewpoint itself
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::i18n::tr("Views"));
                    if ui.small_button("1").on_hover_text(crate::i18n::tr("Show this view")).clicked() {
                        restore = Some(i);
                    }
                    let mut gone = None;
                    for k in 0..v.views.len() {
                        let b = ui.small_button((k + 2).to_string()).on_hover_text(crate::i18n::tr("Click: show this view · right-click: remove it"));
                        if b.clicked() {
                            show_view = Some(k);
                        }
                        if b.secondary_clicked() {
                            gone = Some(k);
                        }
                    }
                    if let Some(k) = gone {
                        v.views.remove(k);
                    }
                    if ui.small_button("➕").on_hover_text(crate::i18n::tr("Add what is on screen as one more view of this issue (exported in BCF)")).clicked() {
                        add_view = true;
                    }
                });
                egui::Grid::new("vp_issue").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Status"));
                    let scol = match v.issue.status.as_str() {
                        "Open" => Color32::from_rgb(248, 113, 113),
                        "In Progress" => Color32::from_rgb(251, 146, 60),
                        "Resolved" => Color32::from_rgb(74, 222, 128),
                        _ => ui.visuals().weak_text_color(),
                    };
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, ui.spacing().interact_size.y), egui::Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.5, scol);
                        egui::ComboBox::from_id_salt("vp_status").width(110.0).selected_text(crate::i18n::tr(&v.issue.status)).show_ui(ui, |ui| {
                            for st in STATUSES {
                                ui.selectable_value(&mut v.issue.status, st.to_string(), crate::i18n::tr(st));
                            }
                        });
                    });
                    ui.label(crate::i18n::tr("Priority"));
                    egui::ComboBox::from_id_salt("vp_prio").selected_text(crate::i18n::tr(&v.issue.priority)).show_ui(ui, |ui| {
                        for p in PRIORITIES {
                            ui.selectable_value(&mut v.issue.priority, p.to_string(), crate::i18n::tr(p));
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Assigned to"));
                    ui.add(egui::TextEdit::singleline(&mut v.issue.assigned).desired_width(160.0));
                    ui.label(crate::i18n::tr("Author"));
                    ui.label(format!("{} · {}", v.issue.author, crate::markup::pretty_date(&v.issue.created)));
                    ui.end_row();
                });
                ui.label(crate::i18n::tr("Description"));
                ui.add(egui::TextEdit::multiline(&mut v.comment).desired_rows(2).desired_width(f32::INFINITY));
                ui.label(RichText::new(crate::trf!("Comments ({})", v.comments.len())).strong());
                egui::ScrollArea::vertical().id_salt("vp_comments").max_height(if v.comments.iter().any(|c| !c.photo.is_empty()) { 320.0 } else { 110.0 }).show(ui, |ui| {
                    let mut rm = None;
                    for (k, c) in v.comments.iter().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&c.author).strong());
                            ui.label(RichText::new(crate::markup::pretty_date(&c.date)).weak().small());
                            ui.label(&c.text);
                            if ui.small_button("✖").clicked() {
                                rm = Some(k);
                            }
                        });
                        if !c.photo.is_empty() {
                            super::site_photo(ui, &c.photo, 220.0);
                        }
                    }
                    if let Some(k) = rm {
                        v.comments.remove(k);
                    }
                });
                let id = ui.scope_id().with("new_comment");
                let mut txt: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
                ui.horizontal(|ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut txt).hint_text(crate::i18n::tr("add a comment…")).desired_width(320.0));
                    let send = ui.button(crate::i18n::tr("Add")).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
                    if send && !txt.trim().is_empty() {
                        v.comments.push(crate::markup::VpComment { id: String::new(), photo: String::new(), author: who.clone(), date: crate::markup::now_iso(), text: txt.trim().to_string() });
                        txt.clear();
                    }
                });
                ui.data_mut(|d| d.insert_temp(id, txt));
            });
        });
        if let Some(i) = restore {
            self.restore_viewpoint(i);
        }
        if let Some(k) = show_view {
            self.restore_vp_view(self.vp_sel, k);
        }
        if add_view {
            self.add_vp_view(self.vp_sel);
        }
        if update {
            let i = self.vp_sel;
            let mut hidden: Vec<ElemId> = self.hidden.iter().copied().collect();
            hidden.sort();
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            // "Update" must store the same state as "Save": otherwise Go to restores the old
            // style, cut plane, dimensions and colour overrides. Read everything before taking
            // the mutable borrow of the viewpoint.
            let cad_view = self.settings.cad_view;
            let cad_view_pos = self.settings.cad_view_pos;
            let measures = self.measures.clone();
            let look = self.current_look();
            let v = &mut self.viewpoints[i];
            v.cam = self.cam;
            v.section = self.section.clone();
            v.hidden = hidden;
            v.selected = sel;
            v.cad_view = cad_view;
            v.cad_view_pos = cad_view_pos;
            v.measures = measures;
            v.look = Some(look);
            self.active_vp = Some(i);
        }
        if let Some(i) = del {
            self.viewpoints.remove(i);
            self.active_vp = None;
            self.vp_sel = i.saturating_sub(1);
        }
    }

    // ------------------------------------------------------------------ render / animation
    /// Animator: the animated object sets (colour, transparency, visibility) with their keyframes.
    pub(super) fn anim_sets_ui(&mut self, ui: &mut egui::Ui, ai: usize) {
        use crate::anim::{AnimSet, ObjKey};
        let n_sets = self.animations[ai].sets.len();
        egui::CollapsingHeader::new(RichText::new(crate::trf!("Animation sets - objects ({n_sets})")).strong()).id_salt(("animsets", ai)).default_open(n_sets > 0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let sel: Vec<ElemId> = self.selected.iter().copied().collect();
                if ui.add_enabled(!sel.is_empty(), egui::Button::new(crate::trf!("➕ From selection ({})", sel.len()))).on_hover_text(crate::i18n::tr("Animate the selected items (Navisworks: Add Animation Set > From current selection)")).clicked() {
                    let n = self.animations[ai].sets.len() + 1;
                    self.animations[ai].sets.push(AnimSet { name: format!("Set {n}"), target: Selector { kind: SelKind::All, value: String::new() }, items: sel, keys: vec![ObjKey { t: self.anim_time, visible: true, color: None, transparency: 0.0 }], enabled: true });
                }
                ui.menu_button(crate::i18n::tr("➕ From set ⏷"), |ui| {
                    if self.sets.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("No selection / search sets")).weak());
                    }
                    for st in self.sets.clone() {
                        if ui.button(&st.name).clicked() {
                            self.animations[ai].sets.push(AnimSet { name: st.name.clone(), target: Selector { kind: SelKind::Set, value: st.name.clone() }, items: Vec::new(), keys: vec![ObjKey { t: self.anim_time, visible: true, color: None, transparency: 0.0 }], enabled: true });
                            ui.close();
                        }
                    }
                });
            });
            let mut del_set = None;
            let mut goto = None;
            let now = self.anim_time;
            for si in 0..self.animations[ai].sets.len() {
                ui.separator();
                let mut changed = false;
                {
                    let st = &mut self.animations[ai].sets[si];
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut st.enabled, "").on_hover_text(crate::i18n::tr("Active")).changed();
                        ui.add(egui::TextEdit::singleline(&mut st.name).desired_width(120.0));
                        let what = if st.items.is_empty() { st.target.shown() } else { crate::trf!("{} items", st.items.len()) };
                        ui.label(RichText::new(what).weak().small());
                        if ui.small_button(crate::i18n::tr("📷 Capture keyframe")).on_hover_text(crate::i18n::tr("Adds a keyframe at the current time, copying the state at this moment - then change colour, transparency or visibility")).clicked() {
                            let k = st.sample(now).unwrap_or(ObjKey { t: now, visible: true, color: None, transparency: 0.0 });
                            st.keys.retain(|x| (x.t - now).abs() > 1e-3);
                            st.keys.push(ObjKey { t: now, ..k });
                            st.sort();
                            changed = true;
                        }
                        if ui.small_button("🗑").clicked() {
                            del_set = Some(si);
                        }
                    });
                    let mut kdel = None;
                    egui::Grid::new(("objkeys", ai, si)).num_columns(6).striped(true).spacing([6.0, 2.0]).show(ui, |ui| {
                        for (k, key) in st.keys.iter_mut().enumerate() {
                            changed |= ui.add(egui::DragValue::new(&mut key.t).range(0.0..=3600.0).speed(0.05).fixed_decimals(2).suffix(" s")).changed();
                            changed |= ui.checkbox(&mut key.visible, crate::i18n::tr("Visible")).changed();
                            let mut has_c = key.color.is_some();
                            if ui.checkbox(&mut has_c, crate::i18n::tr("Colour")).changed() {
                                key.color = if has_c { Some([230, 60, 50]) } else { None };
                                changed = true;
                            }
                            if let Some(c) = key.color.as_mut() {
                                changed |= ui.color_edit_button_srgb(c).changed();
                            } else {
                                ui.label("");
                            }
                            let mut tr = key.transparency * 100.0;
                            if ui.add(egui::DragValue::new(&mut tr).range(0.0..=100.0).speed(1.0).suffix(crate::i18n::tr(" % transp."))).changed() {
                                key.transparency = tr / 100.0;
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button(crate::i18n::tr("Go to")).clicked() {
                                    goto = Some(key.t);
                                }
                                if ui.small_button("✖").clicked() {
                                    kdel = Some(k);
                                }
                            });
                            ui.end_row();
                        }
                    });
                    if let Some(k) = kdel {
                        st.keys.remove(k);
                        changed = true;
                    }
                    if changed && !ui.ctx().egui_is_using_pointer() {
                        st.sort();
                    }
                }
                if changed {
                    self.anim_objects(ai, self.anim_time);
                }
            }
            if let Some(i) = del_set {
                self.animations[ai].sets.remove(i);
                self.anim_objects(ai, self.anim_time);
            }
            if let Some(t) = goto {
                self.anim_play = None;
                self.goto_anim_time(t);
            }
            if n_sets == 0 {
                ui.label(RichText::new(crate::i18n::tr("Animate objects like in Navisworks Animator: add a set from the selection, capture keyframes at different times and change colour, transparency or visibility (e.g. a crane appearing, a phase fading in).")).weak().small());
            }
        });
    }

    pub(super) fn render_ui(&mut self, ui: &mut egui::Ui) {
        // at a side there is no room for the button at the right end: it wraps under the tabs
        let side = if ui.available_width() < 480.0 { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.render_subtab, 0, crate::i18n::tr("🖼 Image"));
            ui.selectable_value(&mut self.render_subtab, 1, crate::trf!("🎨 Materials ({})", self.mats.assign.len()));
            ui.selectable_value(&mut self.render_subtab, 2, crate::trf!("💡 Lighting ({})", self.lights.len()));
            if side.main_dir() == egui::Direction::LeftToRight {
                ui.end_row();
            }
            ui.with_layout(side, |ui| {
                if ui.button(crate::i18n::tr("🎞 Animations…")).on_hover_text(crate::i18n::tr("Camera animations, 4D and video export are in their own window")).clicked() {
                    self.open_panel(Panel::Animation);
                }
            });
        });
        ui.separator();
        if self.render_subtab == 1 {
            // scrolling inside the panel: the material editor no longer pushes the bottom panel over the 3D view
            // no outer scrolling: the list, the editor and the assignments each have their own scrolling, over the full panel height
            self.materials_ui(ui);
            return;
        }
        if self.render_subtab == 2 {
            // scrolling inside the panel: the light list no longer needs the bottom panel to be enlarged over the 3D view
            egui::ScrollArea::vertical().id_salt("lighting_scroll").auto_shrink([false, false]).show(ui, |ui| self.lighting_ui(ui));
            return;
        }
        egui::ScrollArea::vertical().id_salt("render_img_scroll").auto_shrink([false, false]).show(ui, |ui| self.render_image_tab(ui));
    }

    fn render_image_tab(&mut self, ui: &mut egui::Ui) {
        columns_or_stack(ui, 2, 300.0, |cols| {
            let ui = &mut cols[0];
            ui.label(RichText::new(crate::i18n::tr("IMAGE SETTINGS")).small().strong().color(ui.visuals().weak_text_color()));
            self.output_settings_grid(ui, false);
            let ui = &mut cols[1];
            ui.label(RichText::new(crate::i18n::tr("RENDER THE CURRENT VIEW")).small().strong().color(ui.visuals().weak_text_color()));
            let style = if self.render.with_materials { crate::i18n::tr("Realistic with materials").to_string() } else { crate::i18n::tr(self.settings.visual_style.label()).to_string() };
            ui.label(crate::trf!("{}×{} PNG of what you see in the 3D view ({style}).", self.render.width, self.render.height));
            ui.checkbox(&mut self.render.with_materials, crate::i18n::tr("🎨 Render with materials"))
                .on_hover_text(crate::i18n::tr("The image (and the video) uses the Realistic style with materials, textures, gloss and shadows - the 3D view goes back to how it was afterwards. With no materials assigned yet, they are added automatically by IFC type."));
            ui.add_space(4.0);
            if ui.add(egui::Button::new(RichText::new(crate::i18n::tr("🖼 Render Image…")).strong().color(crate::theme::on_accent())).fill(accent()).min_size(EV::new(180.0, 30.0))).clicked() {
                self.request_path(Purpose::RenderImage);
            }
            if ui.button(crate::i18n::tr("Path trace image…")).on_hover_text(crate::i18n::tr("Progressive CPU path tracing with cancel and PNG export")).clicked() {
                self.pt.open = true;
            }
            ui.label(RichText::new(crate::i18n::tr("Path trace: preview builds up sample by sample; export any time.")).weak().small());
            ui.add_space(4.0);
            ui.checkbox(&mut self.render.show_frame, crate::i18n::tr("Show the image frame in the 3D view")).on_hover_text(crate::i18n::tr("Compose the shot: shows the frame of the chosen resolution"));
            ui.checkbox(&mut self.render.overlay_4d, crate::i18n::tr("4D date & legend on images"));
            ui.checkbox(&mut self.render.legend_on_images, crate::i18n::tr("Colour legend (Appearance Profiler) on images"));
        });
    }

    /// The output settings (resolution, frames, format, quality, background, anti-aliasing). `video` = also the frames / format.
    pub(super) fn output_settings_grid(&mut self, ui: &mut egui::Ui, video: bool) {
        if self.ffmpeg.is_none() {
            let ok = crate::video::ffmpeg_available();
            self.ffmpeg = Some(ok);
            if !ok && self.render.format == VideoFormat::Mp4 {
                self.render.format = VideoFormat::Avi;
            }
        }
        let ff = self.ffmpeg.unwrap_or(false);
        let busy = self.render_job.is_some();
        ui.add_enabled_ui(!busy, |ui| {
                egui::Grid::new(("outgrid", video)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Resolution"));
                    ui.horizontal(|ui| {
                        let cur = crate::anim::RESOLUTIONS.iter().find(|r| r.0 == self.render.width && r.1 == self.render.height).map(|r| r.2).unwrap_or("Custom");
                        egui::ComboBox::from_id_salt("res").width(130.0).selected_text(crate::i18n::tr(cur)).show_ui(ui, |ui| {
                            for (w, h, n) in crate::anim::RESOLUTIONS {
                                if ui.selectable_label(cur == n, format!("{n}  ({w}×{h})")).clicked() {
                                    self.render.width = w;
                                    self.render.height = h;
                                    // at 4K+ supersampling would render at 7680×4320 (4-8 times slower); we turn it off
                                    if w >= 3840 {
                                        self.render.supersample = false;
                                    }
                                }
                            }
                        });
                        ui.add(egui::DragValue::new(&mut self.render.width).range(64..=7680));
                        ui.label("×");
                        ui.add(egui::DragValue::new(&mut self.render.height).range(64..=4320));
                    });
                    ui.end_row();
                    if video {
                    ui.label(crate::i18n::tr("Frame rate"));
                    ui.horizontal(|ui| {
                        for f in [24, 25, 30, 60] {
                            ui.selectable_value(&mut self.render.fps, f, format!("{f}"));
                        }
                        ui.label("fps");
                    });
                    ui.end_row();
                    }
                    if video {
                    ui.label(crate::i18n::tr("Format"));
                    egui::ComboBox::from_id_salt("fmt").width(260.0).selected_text(crate::i18n::tr(self.render.format.label())).show_ui(ui, |ui| {
                        for f in VideoFormat::ALL {
                            let en = f != VideoFormat::Mp4 || ff;
                            ui.add_enabled_ui(en, |ui| {
                                ui.selectable_value(&mut self.render.format, f, crate::i18n::tr(f.label()));
                            });
                        }
                    });
                    ui.end_row();
                    }
                    ui.label(crate::i18n::tr("Quality"));
                    ui.add(egui::Slider::new(&mut self.render.quality, 50..=100));
                    ui.end_row();
                    ui.label(crate::i18n::tr("Background"));
                    egui::ComboBox::from_id_salt("bg").selected_text(crate::i18n::tr(self.render.background.label())).show_ui(ui, |ui| {
                        for b in [Background::Theme, Background::White, Background::Dark] {
                            ui.selectable_value(&mut self.render.background, b, crate::i18n::tr(b.label()));
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Anti-aliasing"));
                    ui.checkbox(&mut self.render.supersample, crate::i18n::tr("2× supersampling")).on_hover_text(crate::i18n::tr("Sharper edges, but renders the frame at double size - about 3-4x slower. Off is usually enough at 2K and above."));
                    ui.end_row();
                });
            if video && !ff {
                ui.label(RichText::new(crate::i18n::tr("MP4 needs ffmpeg on the PATH (ffmpeg.org). AVI plays in Windows, PowerPoint and VLC.")).weak().small());
            }
        });
    }

    /// The camera keyframe editor (advanced; hidden by default in the Animations window).
    pub(super) fn anim_keys_ui(&mut self, ui: &mut egui::Ui, ai: usize) {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::i18n::tr("📷 Capture keyframe")).on_hover_text(crate::i18n::tr("Adds the current 3D view")).clicked() {
                        let a = &mut self.animations[ai];
                        let t = if a.keys.is_empty() { 0.0 } else { a.duration() + self.key_step };
                        a.keys.push(crate::anim::Keyframe { t, cam: self.cam });
                    }
                    ui.menu_button(crate::i18n::tr("➕ Viewpoint ⏷"), |ui| {
                        for v in self.viewpoints.clone() {
                            if ui.button(&v.name).clicked() {
                                let a = &mut self.animations[ai];
                                let t = if a.keys.is_empty() { 0.0 } else { a.duration() + self.key_step };
                                a.keys.push(crate::anim::Keyframe { t, cam: v.cam });
                                ui.close();
                            }
                        }
                        if self.viewpoints.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("No viewpoints")).weak());
                        }
                    });
                });
                let mut goto = None;
                let mut kdel = None;
                let mut kupd = None;
                let mut resort = false;
                egui::ScrollArea::vertical().id_salt("keys").max_height((ui.available_height() - 110.0).max(60.0)).show(ui, |ui| {
                    egui::Grid::new("keygrid").num_columns(4).striped(true).spacing([8.0, 3.0]).show(ui, |ui| {
                        for (k, key) in self.animations[ai].keys.iter_mut().enumerate() {
                            ui.label(format!("#{}", k + 1));
                            if ui.add(egui::DragValue::new(&mut key.t).range(0.0..=3600.0).speed(0.05).fixed_decimals(2).suffix(" s")).changed() {
                                resort = true;
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button(crate::i18n::tr("Go to")).clicked() {
                                    goto = Some(key.t);
                                }
                                if ui.small_button(crate::i18n::tr("Update")).on_hover_text(crate::i18n::tr("Replace with the current view")).clicked() {
                                    kupd = Some(k);
                                }
                            });
                            if ui.small_button("✖").clicked() {
                                kdel = Some(k);
                            }
                            ui.end_row();
                        }
                    });
                });
                if resort && !ui.ctx().egui_is_using_pointer() {
                    self.animations[ai].sort();
                }
                if let Some(k) = kupd {
                    self.animations[ai].keys[k].cam = self.cam;
                }
                if let Some(k) = kdel {
                    self.animations[ai].keys.remove(k);
                }
                if let Some(t) = goto {
                    self.stop_anim();
                    self.goto_anim_time(t);
                }
    }

    /// The Animations window: the list of animations with Play on each, the player, the video export.
    pub(super) fn animations_ui(&mut self, ui: &mut egui::Ui) {
        if self.cur_anim >= self.animations.len() {
            self.cur_anim = self.animations.len().saturating_sub(1);
        }
        let busy = self.render_job.is_some();
        let weak = ui.visuals().weak_text_color();
        let head = |ui: &mut egui::Ui, t: &str| {
            ui.label(RichText::new(crate::i18n::tr(t)).small().strong().color(weak));
        };
        columns_or_stack(ui, 3, 260.0, |cols| {
            // ================= 1. the list of animations
            let ui = &mut cols[0];
            head(ui, "CREATE");
            ui.horizontal_wrapped(|ui| {
                let rec = self.anim_rec.is_some();
                let rb = egui::Button::new(RichText::new(if rec { crate::i18n::tr("⏹ Stop recording") } else { crate::i18n::tr("⏺ Record") }).color(if rec { Color32::WHITE } else { Color32::from_rgb(225, 75, 75) })).fill(if rec { Color32::from_rgb(200, 50, 50) } else { ui.visuals().widgets.inactive.weak_bg_fill });
                if ui.add_enabled(!busy, rb).on_hover_text(crate::i18n::tr("Record your navigation in the 3D view (orbit, walk, zoom) as a new animation")).clicked() {
                    self.toggle_record();
                }
                if ui.add_enabled(!busy, egui::Button::new(crate::i18n::tr("🔄 Orbit 360°"))).on_hover_text(crate::i18n::tr("A full turn around the model, at the current height and distance")).clicked() {
                    let bb = self.scene_aabb();
                    let a = Animation::orbit(format!("Orbit {}", self.animations.len() + 1), &self.cam, &bb, self.orbit_secs);
                    self.animations.push(a);
                    self.cur_anim = self.animations.len() - 1;
                    self.anim_time = 0.0;
                }
                if ui.add_enabled(!busy && !self.viewpoints.is_empty(), egui::Button::new(crate::i18n::tr("📷 From viewpoints"))).on_hover_text(if self.viewpoints.is_empty() { crate::i18n::tr("Save some viewpoints first (Viewpoint › Save View)") } else { crate::i18n::tr("Fly through all saved viewpoints, in order") }).clicked() {
                    self.anim_from_viewpoints();
                }
                let has_path = self.walk_path.len() >= 2;
                if ui.add_enabled(!busy && has_path, egui::Button::new(crate::i18n::tr("🚶 Walk path"))).on_hover_text(if has_path { crate::i18n::tr("The walk path you drew (Viewpoint › Walk Path › Draw) as an animation") } else { crate::i18n::tr("Draw a walk path first: Viewpoint › Walk Path › Draw") }).clicked() {
                    self.walk_path_to_animation();
                }
                if ui.add_enabled(!busy, egui::Button::new(crate::i18n::tr("📅 Import 4D"))).on_hover_text(crate::i18n::tr("The TimeLiner 4D construction sequence as an animation (imports a schedule first if there is none)")).clicked() {
                    self.import_4d_animation();
                }
            });
            if let Some((start, keys)) = &self.anim_rec {
                egui::Frame::new().fill(Color32::from_rgb(200, 50, 50)).corner_radius(6.0).inner_margin(6.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(crate::trf!("⏺ Recording {:.1} s ({} keys) - move around in the 3D view, then press Stop recording.", start.elapsed().as_secs_f32(), keys.len())).color(Color32::WHITE));
                });
                ui.ctx().request_repaint();
            }
            ui.add_space(6.0);
            head(ui, "ANIMATIONS");
            let mut del = None;
            let mut play_row: Option<usize> = None;
            egui::ScrollArea::vertical().id_salt("anim_list").auto_shrink([false, false]).show(ui, |ui| {
                if self.animations.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("No animations yet. Create one above: Record your navigation, an Orbit 360°, a walkthrough of your viewpoints, your walk path, or the 4D construction sequence.")).color(weak));
                }
                for i in 0..self.animations.len() {
                    let cur = i == self.cur_anim;
                    let playing = cur && self.anim_play.is_some();
                    let fill = if cur { accent().gamma_multiply(0.18) } else { ui.visuals().faint_bg_color };
                    egui::Frame::new().fill(fill).corner_radius(6.0).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let b = egui::Button::new(RichText::new(if playing { "⏸" } else { "▶" }).size(16.0).color(if playing { Color32::WHITE } else { crate::theme::on_accent() })).fill(if playing { Color32::from_rgb(230, 150, 40) } else { accent() }).min_size(EV::new(34.0, 28.0)).corner_radius(14.0);
                            if ui.add_enabled(!busy && self.animations[i].duration() > 0.0, b).on_hover_text(if playing { crate::i18n::tr("Pause") } else { crate::i18n::tr("Play this animation in the 3D view") }).clicked() {
                                play_row = Some(i);
                            }
                            let (a_icon, a_name, a_kind, d) = { let a = &self.animations[i]; (a.kind.icon(), a.name.clone(), a.kind.label(), a.duration()) };
                            ui.vertical(|ui| {
                                let r = ui.add(egui::Label::new(RichText::new(format!("{a_icon} {a_name}")).strong()).sense(Sense::click())).on_hover_text(crate::i18n::tr("Select"));
                                if r.clicked() && !cur {
                                    self.stop_anim();
                                    self.cur_anim = i;
                                    self.anim_time = 0.0;
                                }
                                let t = if cur { self.anim_time } else { 0.0 };
                                ui.label(RichText::new(format!("{a_kind} · {:.1} / {:.1} s", t.min(d), d)).small().color(weak));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add_enabled(!busy, egui::Button::new("🗑").small()).on_hover_text(crate::i18n::tr("Delete this animation")).clicked() {
                                    del = Some(i);
                                }
                            });
                        });
                        if cur {
                            let d = self.animations[i].duration().max(1e-3);
                            ui.add(egui::ProgressBar::new((self.anim_time / d).clamp(0.0, 1.0)).desired_height(4.0));
                        }
                    });
                    ui.add_space(4.0);
                }
            });
            if let Some(i) = play_row {
                if i == self.cur_anim && self.anim_play.is_some() {
                    self.anim_play = None;
                } else {
                    if i != self.cur_anim {
                        self.stop_anim();
                        self.cur_anim = i;
                        self.anim_time = 0.0;
                    }
                    self.play_anim(1.0);
                }
            }
            if let Some(i) = del {
                self.stop_anim();
                self.animations.remove(i);
                self.cur_anim = self.cur_anim.min(self.animations.len().saturating_sub(1));
                self.anim_time = 0.0;
            }

            // ================= 2. the player
            let ui = &mut cols[1];
            let ai = self.cur_anim;
            if ai >= self.animations.len() {
                head(ui, "PLAYER");
                ui.label(RichText::new(crate::i18n::tr("Create or select an animation on the left.")).color(weak));
            } else {
                head(ui, "PLAYER");
                let dur = self.animations[ai].duration();
                ui.label(RichText::new(format!("{} {}", self.animations[ai].kind.icon(), self.animations[ai].name)).strong().size(15.0));
                ui.label(RichText::new(format!("{:.1} s  /  {:.1} s", self.anim_time.min(dur), dur)).size(18.0).monospace());
                let can = !busy && dur > 0.0;
                ui.horizontal(|ui| {
                    let mut t = self.anim_time;
                    ui.spacing_mut().slider_width = (ui.available_width() - 10.0).max(80.0);
                    if ui.add_enabled(can, egui::Slider::new(&mut t, 0.0..=dur.max(0.01)).show_value(false)).changed() {
                        self.anim_play = None;
                        self.goto_anim_time(t);
                    }
                });
                ui.horizontal(|ui| {
                    let playing = self.anim_play.is_some();
                    let fwd = playing && self.anim_dir > 0.0;
                    let back = playing && self.anim_dir < 0.0;
                    let base = ui.visuals().widgets.inactive.weak_bg_fill;
                    let tb = |icon: &str, on: bool| egui::Button::new(RichText::new(icon).size(15.0)).min_size(EV::new(34.0, 28.0)).fill(if on { accent().gamma_multiply(0.5) } else { base });
                    if ui.add_enabled(can, tb("⏮", false)).on_hover_text(crate::i18n::tr("Back to the start")).clicked() {
                        self.anim_play = None;
                        self.goto_anim_time(0.0);
                    }
                    if ui.add_enabled(can, tb("⏪", false)).on_hover_text(crate::i18n::tr("Previous keyframe")).clicked() {
                        self.step_anim(-1);
                    }
                    if ui.add_enabled(can, tb("◀", back)).on_hover_text(crate::i18n::tr("Play backwards")).clicked() {
                        self.play_anim(-1.0);
                    }
                    if ui.add_enabled(can && playing, tb("⏸", false)).on_hover_text(crate::i18n::tr("Pause")).clicked() {
                        self.anim_play = None;
                    }
                    if ui.add_enabled(!busy, tb("⏹", false)).on_hover_text(crate::i18n::tr("Stop: back to the start")).clicked() {
                        self.stop_anim();
                        self.goto_anim_time(0.0);
                        self.stop_anim();
                    }
                    let pb = egui::Button::new(RichText::new("▶").size(17.0).color(if fwd { Color32::WHITE } else { crate::theme::on_accent() })).min_size(EV::new(44.0, 28.0)).fill(if fwd { Color32::from_rgb(230, 150, 40) } else { accent() });
                    if ui.add_enabled(can, pb).on_hover_text(crate::i18n::tr("Play")).clicked() {
                        self.play_anim(1.0);
                    }
                    if ui.add_enabled(can, tb("⏩", false)).on_hover_text(crate::i18n::tr("Next keyframe")).clicked() {
                        self.step_anim(1);
                    }
                    if ui.add_enabled(can, tb("⏭", false)).on_hover_text(crate::i18n::tr("Go to the end")).clicked() {
                        self.anim_play = None;
                        self.goto_anim_time(dur);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut self.anim_loop, crate::i18n::tr("Loop")).on_hover_text(crate::i18n::tr("Start again at the end")).changed() && self.anim_loop {
                        self.anim_pp = false;
                    }
                    if ui.checkbox(&mut self.anim_pp, crate::i18n::tr("Ping-pong")).on_hover_text(crate::i18n::tr("At the end, play backwards, then forwards again")).changed() && self.anim_pp {
                        self.anim_loop = false;
                    }
                    ui.checkbox(&mut self.animations[ai].ease, crate::i18n::tr("Smooth start / end"));
                    let has_tasks = !self.tasks.is_empty();
                    ui.add_enabled(has_tasks, egui::Checkbox::new(&mut self.animations[ai].sim_4d, crate::i18n::tr("Play 4D"))).on_hover_text(if has_tasks { crate::i18n::tr("The TimeLiner construction sequence runs from start to end during the animation") } else { crate::i18n::tr("No TimeLiner schedule - use Import 4D") });
                });
                ui.add_space(6.0);
                egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("✏ Edit keyframes and object animation (advanced)")).color(weak)).id_salt(("anim_adv", ai)).default_open(false).show(ui, |ui| {
                    egui::ScrollArea::vertical().id_salt("anim_adv_scroll").max_height(260.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Orbit length"));
                            ui.add(egui::DragValue::new(&mut self.orbit_secs).range(2.0..=600.0).suffix(" s"));
                            ui.label(crate::i18n::tr("Key step"));
                            ui.add(egui::DragValue::new(&mut self.key_step).range(0.5..=60.0).speed(0.1).suffix(" s"));
                        });
                        self.anim_keys_ui(ui, ai);
                        self.anim_sets_ui(ui, ai);
                    });
                });
            }

            // ================= 3. the video export
            let ui = &mut cols[2];
            head(ui, "EXPORT VIDEO");
            if let Some(j) = &self.render_job {
                let f = j.frame as f32 / j.frames.max(1) as f32;
                let txt = if j.frame >= j.frames { crate::i18n::tr("Finishing…").to_string() } else { crate::trf!("Frame {} / {}", j.frame, j.frames) };
                ui.label(RichText::new(crate::i18n::tr("Exporting - the 3D view shows each frame.")).strong());
                ui.add(egui::ProgressBar::new(f).text(txt).desired_width(ui.available_width()));
                if ui.button(crate::i18n::tr("Cancel")).clicked() {
                    self.cancel_render();
                }
                return;
            }
            let info = self.animations.get(self.cur_anim).map(|a| (a.name.clone(), a.duration(), a.keys.len(), a.sets.iter().filter(|s| s.enabled).count(), a.sim_4d));
            let fps = self.render.fps.max(1);
            let can = info.as_ref().is_some_and(|i| i.1 > 0.0 && i.2 >= 1) && self.anim_rec.is_none();
            egui::Frame::group(ui.style()).corner_radius(6.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                match &info {
                    None => {
                        ui.label(RichText::new(crate::i18n::tr("No animation to export yet.")).color(crate::theme::status_warn()));
                    }
                    Some((name, dur, _nk, ns, sim)) => {
                        let frames = (dur * fps as f32).ceil() as u32 + 1;
                        ui.label(RichText::new(format!("🎬 {name}")).strong().size(14.0));
                        let fmt = match self.render.format {
                            VideoFormat::PngSequence => crate::i18n::tr("PNG images").to_string(),
                            f => f.ext().to_uppercase(),
                        };
                        ui.label(crate::trf!("{dur:.1} s · {frames} frames · {}×{} · {fps} fps · {fmt}", self.render.width, self.render.height));
                        let mut extra = Vec::new();
                        if *sim {
                            extra.push(crate::i18n::tr("4D sequence").to_string());
                        }
                        if *ns > 0 {
                            extra.push(crate::trf!("{ns} animated object sets"));
                        }
                        if !extra.is_empty() {
                            ui.label(RichText::new(crate::trf!("with {}", extra.join(", "))).small());
                        }
                    }
                }
            });
            ui.add_space(4.0);
            ui.checkbox(&mut self.render.with_materials, crate::i18n::tr("🎨 Render with materials")).on_hover_text(crate::i18n::tr("Realistic style for the video: materials and textures, reflections, sun shadows.\nThe 3D view goes back to your style after the export."));
            ui.add_space(4.0);
            let label = match &info {
                Some((name, ..)) => crate::trf!("🎞 Export \"{name}\"…"),
                None => crate::i18n::tr("🎞 Export video…").into(),
            };
            if ui.add_enabled(can, egui::Button::new(RichText::new(label).strong().color(crate::theme::on_accent())).fill(accent()).min_size(EV::new(ui.available_width().min(260.0), 32.0))).on_hover_text(crate::i18n::tr("Choose where to save the video")).clicked() {
                self.stop_anim();
                self.request_path(Purpose::ExportVideo);
            }
            if self.anim_rec.is_some() {
                ui.label(RichText::new(crate::i18n::tr("Stop the recording first.")).color(crate::theme::status_warn()));
            }
            ui.add_space(4.0);
            egui::CollapsingHeader::new(crate::i18n::tr("⚙ Video settings")).id_salt("vid_settings").default_open(false).show(ui, |ui| {
                self.output_settings_grid(ui, true);
                ui.checkbox(&mut self.render.overlay_4d, crate::i18n::tr("4D date & legend on the video"));
                ui.checkbox(&mut self.render.legend_on_images, crate::i18n::tr("Colour legend (Appearance Profiler)"));
            });
        });
    }
}
