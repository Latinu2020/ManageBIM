//! Section of `impl App` (see the parent file for the rest).
use super::*;

/// where the text of the Find box of the clash results is kept
/// The colours (with transparency) of the coordination objects and of the headroom / egress zones, and which of them
/// are shown with the clashes.
pub(super) fn zone_colors_ui(ui: &mut egui::Ui, p: &mut crate::theme::ClashUiPrefs) {
    for (i, name) in crate::theme::ZONE_NAMES.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut p.zone_on[i], "").on_hover_text(crate::i18n::tr("Show them in their colour in the clash view and in the images of the reports"));
            ui.color_edit_button_srgba_unmultiplied(&mut p.zone_col[i]).on_hover_text(crate::i18n::tr("Colour and transparency"));
            ui.label(*name);
        });
    }
}

/// The colour of a status used as text, readable on every theme (the marks and the 3D keep the plain colour).
fn status_ink(ui: &egui::Ui, s: ClashStatus) -> Color32 {
    crate::theme::ink(ui.visuals(), c32(s.color()))
}

/// From this width the Clash Detective shows the tests on the left and the current test on the right.
const CLASH_WIDE: f32 = 1200.0;

/// The right-click menu of a clash test.
fn test_menu(ui: &mut egui::Ui, i: usize, action: &mut Option<(usize, u8)>, renaming: &mut Option<usize>) {
    for (a, l) in [(0u8, "▶ Run"), (1, "Reset (remove results)"), (2, "Compact (remove resolved)"), (3, "Duplicate"), (4, "🗑 Delete")] {
        if ui.button(crate::i18n::tr(l)).clicked() {
            *action = Some((i, a));
            ui.close();
        }
    }
    ui.separator();
    super::table::rename_item(ui, renaming, i);
}

/// The status of a clash or of a group: one tinted pill that opens the list of statuses.
fn status_combo(ui: &mut egui::Ui, salt: impl std::hash::Hash + std::fmt::Debug, st: &mut ClashStatus) -> egui::Response {
    let now = *st;
    ui.scope(|ui| {
        let tint = c32(now.color());
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = tint.gamma_multiply(0.18);
        w.hovered.weak_bg_fill = tint.gamma_multiply(0.32);
        w.open.weak_bg_fill = tint.gamma_multiply(0.32);
        let text = RichText::new(crate::i18n::tr(now.label())).color(status_ink(ui, now));
        egui::ComboBox::from_id_salt(salt)
            .width(80.0)
            .selected_text(text)
            .show_ui(ui, |ui| {
                for s in ClashStatus::ALL {
                    ui.selectable_value(st, s, RichText::new(crate::i18n::tr(s.label())).color(status_ink(ui, s)));
                }
            })
            .response
    })
    .inner
}

fn clash_find_id() -> egui::Id {
    egui::Id::unique("clash_find")
}

impl App {
    pub(super) fn clash_ui(&mut self, ui: &mut egui::Ui) {
        if self.clash.tests.is_empty() {
            self.clash.tests.push(ClashTest::new("Test 1".into()));
        }
        if self.cur_test >= self.clash.tests.len() {
            self.cur_test = 0;
        }
        let ti = self.cur_test;
        if ui.available_width() >= CLASH_WIDE {
            return self.clash_ui_wide(ui);
        }
        // ---- header: the current test, the last run, the total (like in Navisworks)
        {
            let t = &self.clash.tests[ti];
            let k = crate::clash_io::status_counts(t);
            let open = k[0] + k[1];
            ui.horizontal(|ui| {
                ui.label(RichText::new(&t.name).size(15.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(crate::trf!("Clashes - Total: {}  (Open: {}  Closed: {})", t.results.len(), open, t.results.len() - open));
                    ui.add_space(12.0);
                    ui.label(crate::trf!("Last Run: {}", if t.last_run.is_empty() { crate::i18n::tr("never") } else { &t.last_run }));
                });
            });
        }
        self.clash_tests_table(ui, ti);
        // ---- the buttons under the list (Navisworks: Add Test, Reset All, Compact All, Delete All, Update All, Import / Export)
        ui.horizontal_wrapped(|ui| {
            self.clash_add_buttons(ui);
            ui.separator();
            self.clash_reset_buttons(ui);
            self.clash_delete_all_button(ui);
            ui.separator();
            self.clash_update_button(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(crate::i18n::tr("Import / Export ⏷"), |ui| self.clash_import_export_items(ui));
                if ui.selectable_label(self.show_clash_matrix, crate::i18n::tr("Matrix")).on_hover_text(crate::i18n::tr("Clash matrix: Selection A × Selection B, the results of each test")).clicked() {
                    self.show_clash_matrix = !self.show_clash_matrix;
                }
            });
        });
        self.clash_job_row(ui);
        let ti = self.cur_test.min(self.clash.tests.len() - 1);
        ui.horizontal(|ui| self.clash_tabs(ui, ti));
        ui.separator();
        match self.clash.subtab {
            1 => self.clash_rules_ui(ui, ti),
            2 => self.clash_select_ui(ui, ti),
            3 => self.clash_report_ui(ui, ti),
            _ => self.clash_results(ui, ti),
        }
    }

    /// The wide panel: the tests in a list on the left, everything about the current test on the right, so the height
    /// of the panel goes to the results.
    fn clash_ui_wide(&mut self, ui: &mut egui::Ui) {
        let h = ui.available_height();
        let h = if h.is_finite() { h.max(160.0) } else { 480.0 };
        let (area, _) = ui.allocate_exact_size(EV::new(ui.available_width(), h), Sense::hover());
        let side = (area.width() * 0.22).clamp(280.0, 360.0);
        let left = Rect::from_min_size(area.min, EV::new(side, h));
        let right = Rect::from_min_max(Pos2::new(left.max.x + 17.0, area.min.y), area.max);
        ui.painter().vline(left.max.x + 8.0, area.y_range(), ui.visuals().widgets.noninteractive.bg_stroke);
        let sub = |ui: &mut egui::Ui, r: Rect, salt: &str| {
            let mut c = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
            c.set_clip_rect(r.intersect(ui.clip_rect()));
            c
        };
        {
            let ui = &mut sub(ui, left, "clash_side");
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Tests")).font(crate::theme::semibold(13.0)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let dots = RichText::new(egui_phosphor::regular::DOTS_THREE).font(crate::theme::icon_font(15.0));
                    ui.menu_button(dots, |ui| self.clash_more_menu(ui)).response.on_hover_text(crate::i18n::tr("Import / Export"));
                    self.clash_update_button(ui);
                });
            });
            self.clash_job_row(ui);
            self.clash_tests_list(ui, 28.0);
            ui.horizontal(|ui| self.clash_add_buttons(ui));
        }
        let ui = &mut sub(ui, right, "clash_main");
        let ti = self.cur_test.min(self.clash.tests.len() - 1);
        ui.horizontal_wrapped(|ui| {
            // a button that does not fit goes whole on the next line
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            self.clash_tabs(ui, ti);
            if self.clash.subtab == 0 {
                ui.separator();
                self.clash_actions(ui, ti);
            }
        });
        if self.clash.subtab == 0 {
            self.clash_chips(ui, ti, true);
            ui.separator();
            self.clash_table(ui, ti);
        } else {
            ui.separator();
            egui::ScrollArea::vertical().id_salt(("clash_tab", self.clash.subtab)).auto_shrink([false, false]).show(ui, |ui| match self.clash.subtab {
                1 => self.clash_rules_ui(ui, ti),
                2 => self.clash_select_ui(ui, ti),
                _ => self.clash_report_ui(ui, ti),
            });
        }
    }

    /// The tabs of the current test: Rules | Select | Results | Report
    fn clash_tabs(&mut self, ui: &mut egui::Ui, ti: usize) {
        let nres = self.clash.tests[ti].results.len();
        let nrules = self.clash.tests[ti].rules.count(self.clash.tests[ti].ignore_same_file);
        ui.selectable_value(&mut self.clash.subtab, 1, crate::trf!("Rules ({nrules})"));
        ui.selectable_value(&mut self.clash.subtab, 2, crate::i18n::tr("Select"));
        ui.selectable_value(&mut self.clash.subtab, 0, crate::trf!("Results ({nres})"));
        ui.selectable_value(&mut self.clash.subtab, 3, crate::i18n::tr("Report"));
    }

    /// The commands for all the tests, in the "..." menu of the wide panel.
    fn clash_more_menu(&mut self, ui: &mut egui::Ui) {
        if ui.selectable_label(self.show_clash_matrix, crate::i18n::tr("Matrix")).on_hover_text(crate::i18n::tr("Clash matrix: Selection A × Selection B, the results of each test")).clicked() {
            self.show_clash_matrix = !self.show_clash_matrix;
            ui.close();
        }
        ui.separator();
        self.clash_import_export_items(ui);
        ui.separator();
        self.clash_reset_buttons(ui);
        // the confirmation is the submenu
        ui.add_enabled_ui(self.clash.job.is_none(), |ui| {
            ui.menu_button(crate::i18n::tr("Delete All"), |ui| {
                ui.label(crate::trf!("Delete all {} clash tests?", self.clash.tests.len()));
                if ui.button(RichText::new(crate::i18n::tr("Delete All")).color(crate::theme::status_bad())).clicked() {
                    self.clash_delete_all();
                    ui.close();
                }
            });
        });
    }

    fn clash_add_buttons(&mut self, ui: &mut egui::Ui) {
        let idle = self.clash.job.is_none();
        if ui.add_enabled(idle, egui::Button::new(crate::i18n::tr("➕ Add Test"))).clicked() {
            let mut n = self.clash.tests.len() + 1;
            while self.clash.tests.iter().any(|t| t.name == format!("Test {n}")) {
                n += 1;
            }
            self.clash.tests.push(ClashTest::new(format!("Test {n}")));
            self.cur_test = self.clash.tests.len() - 1;
            self.cur_result = None;
            self.sel_results.clear();
            self.clash.subtab = 2;
        }
        ui.menu_button(crate::i18n::tr("📋 Templates ⏷"), |ui| {
            ui.label(RichText::new(crate::i18n::tr("Add a ready-made test")).strong());
            for (name, about, t) in ClashTest::templates() {
                if ui.button(crate::i18n::tr(name)).on_hover_text(crate::i18n::tr(about)).clicked() {
                    self.clash.tests.push(t);
                    self.cur_test = self.clash.tests.len() - 1;
                    self.cur_result = None;
                    self.sel_results.clear();
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(crate::i18n::tr("All of the above")).clicked() {
                self.clash.tests.extend(ClashTest::templates().into_iter().map(|t| t.2));
                self.cur_test = self.clash.tests.len() - 1;
                self.cur_result = None;
                self.sel_results.clear();
                ui.close();
            }
        })
        .response
        .on_hover_text(crate::i18n::tr("Test templates: Structure vs MEP, clearances, duplicates - disciplines are recognised automatically"));
    }

    /// Reset All, Compact All
    fn clash_reset_buttons(&mut self, ui: &mut egui::Ui) {
        let idle = self.clash.job.is_none();
        let has_res = self.clash.tests.iter().any(|t| !t.results.is_empty());
        if ui.add_enabled(idle && has_res, egui::Button::new(crate::i18n::tr("Reset All"))).on_hover_text(crate::i18n::tr("Remove the results of every test (the tests stay, status New)")).clicked() {
            self.clash_reset_all();
        }
        if ui.add_enabled(idle && self.clash.tests.iter().any(|t| t.results.iter().any(|r| r.status == ClashStatus::Resolved)), egui::Button::new(crate::i18n::tr("Compact All"))).on_hover_text(crate::i18n::tr("Remove the Resolved clashes from every test")).clicked() {
            self.clash_compact_all();
        }
    }

    fn clash_delete_all_button(&mut self, ui: &mut egui::Ui) {
        let idle = self.clash.job.is_none();
        let del = ui.add_enabled(idle, egui::Button::new(crate::i18n::tr("Delete All"))).on_hover_text(crate::i18n::tr("Delete every clash test"));
        let pid = ui.make_persistent_id("del_all_confirm");
        if del.clicked() {
            egui::Popup::toggle_id(ui.ctx(), pid);
        }
        egui::Popup::from_response(&del).open_memory(None).id(pid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(del.rect.width()).show(|ui| {
            ui.set_min_width(200.0);
            ui.label(crate::trf!("Delete all {} clash tests?", self.clash.tests.len()));
            ui.horizontal(|ui| {
                if ui.button(RichText::new(crate::i18n::tr("Delete All")).color(Color32::from_rgb(230, 80, 70))).clicked() {
                    self.clash_delete_all();
                    egui::Popup::close_all(ui.ctx());
                }
                if ui.button(crate::i18n::tr("Cancel")).clicked() {
                    egui::Popup::close_all(ui.ctx());
                }
            });
        });
    }

    fn clash_update_button(&mut self, ui: &mut egui::Ui) {
        let idle = self.clash.job.is_none();
        if ui
            .add_enabled(idle && self.loaded_models().next().is_some(), egui::Button::new(RichText::new(crate::i18n::tr("⟳ Update All")).strong().color(crate::theme::on_accent())).fill(accent()))
            .on_hover_text(crate::i18n::tr("Run every test again. Clashes found again stay Active (or keep Reviewed / Approved), new ones are New, the ones gone are Resolved.\nA summary shows what changed."))
            .clicked()
        {
            self.clash_update_all();
        }
    }

    fn clash_import_export_items(&mut self, ui: &mut egui::Ui) {
        if ui.button(crate::i18n::tr("📥 Import Clash Tests…")).on_hover_text(crate::i18n::tr("Navisworks XML (Clash Detective > Import / Export > Export Clash Tests), CSV or Excel")).clicked() {
            self.request_path(Purpose::ImportClashTests);
            ui.close();
        }
        ui.separator();
        if ui.button(crate::i18n::tr("📤 Export Clash Tests (Navisworks XML)…")).on_hover_text(crate::i18n::tr("In Navisworks: Clash Detective > Import / Export > Import Clash Tests. The selection sets used are exported too.")).clicked() {
            self.request_path(Purpose::ExportNavisClash);
            ui.close();
        }
        if ui.button(crate::i18n::tr("📤 Export Clash Tests (CSV)…")).on_hover_text(crate::i18n::tr("One row per test - edit in Excel and import back")).clicked() {
            self.request_path(Purpose::ExportClashTestsCsv);
            ui.close();
        }
        ui.separator();
        if ui.button(crate::i18n::tr("Clash Matrix…")).clicked() {
            self.show_clash_matrix = true;
            ui.close();
        }
    }

    /// The progress of the test that runs, with Cancel.
    fn clash_job_row(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.clash.job {
            let left = self.clash.queue.len();
            ui.horizontal(|ui| {
                let name = self.clash.tests.get(job.test).map(|t| t.name.clone()).unwrap_or_default();
                ui.label(crate::trf!("Running {name}{}", if left > 0 { crate::trf!("  ({left} more)") } else { String::new() }));
                ui.add(egui::ProgressBar::new(job.prog.frac()).desired_width(220.0).show_percentage());
                if ui.button(crate::i18n::tr("Cancel")).clicked() {
                    job.prog.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
    }

    /// The list of tests with every count, over the whole width.
    fn clash_tests_table(&mut self, ui: &mut egui::Ui, ti: usize) {
        self.clash_tests(ui, ti, None);
    }

    /// The narrow list of tests of the wide panel; `below` px stay free under it.
    fn clash_tests_list(&mut self, ui: &mut egui::Ui, below: f32) {
        self.clash_tests(ui, self.cur_test, Some(below));
    }

    fn clash_tests(&mut self, ui: &mut egui::Ui, ti: usize, list: Option<f32>) {
        use crate::clash_io::{status_counts, test_state, TestState};
        // ---- the list of tests: Name | Status | Clashes | New | Active | Reviewed | Approved | Resolved
        let mut pick: Option<usize> = None;
        let mut ctx_action: Option<(usize, u8)> = None;
        // rename with right click > Rename: the row being renamed, kept between frames
        let rename_key = egui::Id::unique("mb_clash_rename");
        let mut renaming: Option<usize> = ui.data(|d| d.get_temp(rename_key));
        let mut rename_to: Option<(usize, String)> = None;
        if let Some(below) = list {
            // the list of the wide panel: state, name, the share of every status, how many
            let h = (ui.available_height() - below).max(48.0);
            super::table::table(ui)
                .id_salt("clash_tests_list")
                .resizable(false)
                .max_scroll_height(h)
                .min_scrolled_height(48.0)
                .auto_shrink([false, true])
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::exact(18.0))
                .column(Column::remainder().at_least(90.0).clip(true))
                .column(Column::exact(44.0))
                .column(Column::exact(38.0))
                .body(|body| {
                    body.rows(24.0, self.clash.tests.len(), |mut row| {
                        let i = row.index();
                        let t = &self.clash.tests[i];
                        let k = status_counts(t);
                        let running = self.clash.job.as_ref().is_some_and(|j| j.test == i);
                        row.set_selected(i == ti);
                        row.col(|ui| {
                            use egui_phosphor::regular as P;
                            let (icon, col, tip) = match test_state(t) {
                                _ if running => (P::PLAY, accent(), "Running"),
                                TestState::New => (P::CIRCLE_DASHED, ui.visuals().weak_text_color(), "Not run yet"),
                                TestState::Done => (P::CHECK, crate::theme::status_ok(), "Up to date"),
                                TestState::Old => (P::WARNING, crate::theme::status_warn(), "The test changed after the last run (selections, type, tolerance or rules) - Update"),
                            };
                            ui.label(RichText::new(icon).font(crate::theme::icon_font(14.0)).color(col)).on_hover_text(crate::i18n::tr(tip));
                        });
                        row.col(|ui| {
                            // a label with "..." (whole on hover); the text box only while the name is edited
                            let key = egui::Id::unique("mb_clash_list");
                            if renaming == Some(i) || super::table::name_cell_open(ui, key, i) {
                                if let Some(new) = super::table::name_cell(ui, key, i, &mut renaming, &t.name) {
                                    rename_to = Some((i, new));
                                }
                            } else {
                                ui.add(egui::Label::new(&t.name).truncate().selectable(false));
                            }
                        });
                        let counts = || ClashStatus::ALL.iter().zip(k).map(|(s, n)| format!("{}: {n}", crate::i18n::tr(s.label()))).collect::<Vec<_>>().join("\n");
                        row.col(|ui| {
                            let (r, resp) = ui.allocate_exact_size(EV::new(ui.available_width(), 6.0), Sense::hover());
                            ui.painter().rect_filled(r, 3.0, ui.visuals().extreme_bg_color);
                            let total = k.iter().sum::<usize>().max(1) as f32;
                            let mut x = r.min.x;
                            for (s, n) in ClashStatus::ALL.iter().zip(k) {
                                let w = r.width() * n as f32 / total;
                                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(x, r.min.y), EV::new(w, r.height())), 0.0, c32(s.color()));
                                x += w;
                            }
                            resp.on_hover_text(counts());
                        });
                        row.col(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.strong(t.results.len().to_string()).on_hover_text(counts()));
                        });
                        let r = row.response();
                        if r.clicked() {
                            pick = Some(i);
                        }
                        if r.double_clicked() {
                            renaming = Some(i);
                        }
                        r.context_menu(|ui| test_menu(ui, i, &mut ctx_action, &mut renaming));
                    });
                });
        } else {
        egui::Frame::group(ui.style()).inner_margin(2.0).show(ui, |ui| {
            let h = (24.0 + 20.0 * self.clash.tests.len() as f32).clamp(70.0, 190.0);
            super::table::table(ui)
                .id_salt("clash_tests_tbl")
                .max_scroll_height(h)
                .min_scrolled_height(h.min(70.0))
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::remainder().at_least(150.0).clip(true))
                .column(super::table::num(52.0))
                .column(super::table::num(58.0))
                .columns(super::table::num(76.0), 5)
                .header(20.0, |mut hd| {
                    hd.col(|ui| {
                        ui.strong(crate::i18n::tr("Name"));
                    });
                    hd.col(|ui| {
                        ui.strong(crate::i18n::tr("Status"));
                    });
                    hd.col(|ui| {
                        ui.strong(crate::i18n::tr("Clashes"));
                    });
                    for st in ClashStatus::ALL {
                        hd.col(|ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let (r, _) = ui.allocate_exact_size(EV::new(4.0, 14.0), egui::Sense::hover());
                                ui.painter().rect_filled(r, 0.0, c32(st.color()));
                                ui.add(egui::Label::new(RichText::new(crate::i18n::tr(st.label())).strong()).extend());
                            });
                        });
                    }
                })
                .body(|body| {
                    let n = self.clash.tests.len();
                    body.rows(20.0, n, |mut row| {
                        let i = row.index();
                        let t = &self.clash.tests[i];
                        let k = status_counts(t);
                        let state = test_state(t);
                        let running = self.clash.job.as_ref().is_some_and(|j| j.test == i);
                        row.set_selected(i == ti);
                        row.col(|ui| {
                            if let Some(new) = super::table::name_cell(ui, egui::Id::unique("mb_clash_tests"), i, &mut renaming, &t.name) {
                                rename_to = Some((i, new));
                            }
                        });
                        row.col(|ui| {
                            let (txt, col) = if running {
                                ("Running", accent())
                            } else {
                                match state {
                                    TestState::New => ("New", ui.visuals().text_color()),
                                    TestState::Done => ("Done", crate::theme::status_ok()),
                                    TestState::Old => ("Old", crate::theme::status_warn()),
                                }
                            };
                            ui.label(RichText::new(crate::i18n::tr(txt)).color(col)).on_hover_text(match state {
                                TestState::New => crate::i18n::tr("Not run yet"),
                                TestState::Done => crate::i18n::tr("Up to date"),
                                TestState::Old => crate::i18n::tr("The test changed after the last run (selections, type, tolerance or rules) - Update"),
                            });
                        });
                        row.col(|ui| {
                            ui.strong(t.results.len().to_string());
                        });
                        for v in k {
                            row.col(|ui| {
                                // the zeros step back, so the counts that matter are seen first
                                ui.label(if v == 0 { RichText::new("0").weak() } else { RichText::new(v.to_string()).strong() });
                            });
                        }
                        let r = row.response();
                        if r.clicked() {
                            pick = Some(i);
                        }
                        r.context_menu(|ui| test_menu(ui, i, &mut ctx_action, &mut renaming));
                    });
                });
        });
        }
        if let Some(i) = pick {
            if i != self.cur_test {
                self.cur_test = i;
                self.cur_result = None;
                self.sel_results.clear();
                self.clash.focus = None;
                self.colors_dirty = true;
            }
        }
        // the name is applied after the table row (inside, only `&self` was read)
        if let Some((i, name)) = rename_to {
            if let Some(t) = self.clash.tests.get_mut(i) {
                t.name = name;
            }
        }
        // the rename state must carry across frames: the context menu
        // opens in a later layer, so the cell reads it only on the next frame
        ui.data_mut(|d| match renaming {
            Some(r) => {
                d.insert_temp(rename_key, r);
            }
            None => {
                d.remove::<usize>(rename_key);
            }
        });
        // Duplicate / Delete while a test runs would shift the indices: the result would land on another test
        let ctx_action = match ctx_action {
            Some((_, a)) if a >= 3 && (self.clash.job.is_some() || !self.clash.queue.is_empty()) => {
                self.toast("A clash test is running - wait for it to finish (or Cancel) before duplicating or deleting tests.");
                None
            }
            other => other,
        };
        if let Some((i, a)) = ctx_action.filter(|(i, _)| *i < self.clash.tests.len()) {
            match a {
                0 => {
                    self.cur_test = i;
                    self.run_clash(i);
                }
                1 => {
                    let t = &mut self.clash.tests[i];
                    t.results.clear();
                    t.last_run.clear();
                    t.run_key = 0;
                    self.colors_dirty = true;
                }
                2 => self.clash.tests[i].results.retain(|r| r.status != ClashStatus::Resolved),
                3 => {
                    let mut t = self.clash.tests[i].clone();
                    t.name = format!("{} (copy)", t.name);
                    t.results.clear();
                    t.last_run.clear();
                    t.run_key = 0;
                    self.clash.tests.insert(i + 1, t);
                    self.cur_test = i + 1;
                }
                _ => {
                    self.clash.tests.remove(i);
                    if self.clash.tests.is_empty() {
                        self.clash.tests.push(ClashTest::new("Test 1".into()));
                    }
                    self.cur_test = self.cur_test.min(self.clash.tests.len() - 1);
                    self.cur_result = None;
                    self.sel_results.clear();
                    self.clash.focus = None;
                    self.colors_dirty = true;
                }
            }
        }
    }

    /// The clash matrix by tests: Selection A on rows, Selection B on columns; in each cell the tests
    /// of the pair with their states. Below: the set matrix from which the tests are created.
    pub(super) fn clash_matrix_window(&mut self, ctx: &egui::Context) {
        use crate::clash_io::{status_counts, test_matrix};
        let mut open = true;
        let m = test_matrix(&self.clash.tests);
        let vid = egui::Id::unique("cm_view");
        let mut view: usize = ctx.data(|d| d.get_temp(vid)).unwrap_or(0);
        let mut goto: Option<usize> = None;
        let mut export = false;
        type NewTest = (Vec<(Selector, Selector)>, ClashType, f32);
        let mut create: Option<NewTest> = None;
        egui::Window::new(crate::i18n::tr("Clash Matrix")).open(&mut open).default_width(720.0).default_height(520.0).show(ctx, |ui| {
            const VIEWS: [&str; 8] = ["Open (New + Active)", "Total", "New", "Active", "Reviewed", "Approved", "Resolved", "Tests"];
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Show"));
                egui::ComboBox::from_id_salt("cm_v").selected_text(crate::i18n::tr(VIEWS[view])).show_ui(ui, |ui| {
                    for (i, v) in VIEWS.iter().enumerate() {
                        ui.selectable_value(&mut view, i, crate::i18n::tr(v));
                    }
                });
                ui.label(RichText::new(crate::i18n::tr("Rows = Selection A, columns = Selection B. Click a cell to open its test.")).weak().small());
            });
            ui.add_space(4.0);
            if m.cells.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("No clash tests yet.")).weak());
            } else {
                let maxv = m.cells.keys().filter_map(|(r, c)| m.counts(&self.clash.tests, *r, *c)).map(|k| k[0] + k[1]).max().unwrap_or(1).max(1) as f32;
                egui::ScrollArea::both().id_salt("cm_scroll").max_height(300.0).show(ui, |ui| {
                    egui::Grid::new("cm_grid").spacing([4.0, 4.0]).show(ui, |ui| {
                        ui.label(RichText::new("A \\ B").weak().small());
                        for c in &m.cols {
                            ui.label(RichText::new(c).strong().small());
                        }
                        ui.label(RichText::new(crate::i18n::tr("Total")).strong().small());
                        ui.end_row();
                        for r in 0..m.rows.len() {
                            ui.label(RichText::new(&m.rows[r]).strong().small());
                            let mut row_tot = 0;
                            for c in 0..m.cols.len() {
                                let Some(ix) = m.cells.get(&(r, c)) else {
                                    egui::Frame::new().fill(Color32::from_white_alpha(6)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                                        ui.set_min_width(90.0);
                                        ui.label(RichText::new("—").weak());
                                    });
                                    continue;
                                };
                                let k = m.counts(&self.clash.tests, r, c).unwrap_or([0; 5]);
                                let open_n = k[0] + k[1];
                                let total: usize = k.iter().sum();
                                let v = match view {
                                    0 => open_n,
                                    1 => total,
                                    2..=6 => k[view - 2],
                                    _ => open_n,
                                };
                                row_tot += v;
                                let run = ix.iter().all(|&i| !self.clash.tests[i].last_run.is_empty());
                                let t = open_n as f32 / maxv;
                                let fill = if !run {
                                    Color32::from_rgba_unmultiplied(120, 120, 140, 50)
                                } else if open_n == 0 {
                                    Color32::from_rgba_unmultiplied(70, 180, 100, 90)
                                } else {
                                    Color32::from_rgba_unmultiplied(230, (170.0 - 120.0 * t) as u8, 60, (90.0 + 110.0 * t) as u8)
                                };
                                let resp = egui::Frame::new()
                                    .fill(fill)
                                    .corner_radius(4.0)
                                    .inner_margin(egui::Margin::symmetric(8, 4))
                                    .show(ui, |ui| {
                                        ui.set_min_width(90.0);
                                        ui.vertical(|ui| {
                                            let big = if !run { crate::i18n::tr("not run").to_string() } else if view == 7 { format!("{open_n} / {total}") } else { v.to_string() };
                                            ui.label(RichText::new(big).strong());
                                            for &i in ix {
                                                ui.label(RichText::new(&self.clash.tests[i].name).small());
                                            }
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                let tip: Vec<String> = ix
                                    .iter()
                                    .map(|&i| {
                                        let t = &self.clash.tests[i];
                                        let q = status_counts(t);
                                        crate::trf!("{} ({}, {} mm)\nNew {}  Active {}  Reviewed {}  Approved {}  Resolved {}  -  total {}\nLast run: {}", t.name, crate::i18n::tr(t.ty.label()), t.tol_mm, q[0], q[1], q[2], q[3], q[4], t.results.len(), if t.last_run.is_empty() { crate::i18n::tr("never") } else { &t.last_run })
                                    })
                                    .collect();
                                let resp = resp.on_hover_text(format!("{} × {}\n\n{}", m.rows[r], m.cols[c], tip.join("\n\n")));
                                if resp.clicked() {
                                    goto = ix.first().copied();
                                }
                            }
                            ui.label(RichText::new(row_tot.to_string()).strong());
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("📊 Export Excel")).on_hover_text(crate::i18n::tr("The matrix with the tests of each cell, one sheet per status, and the list of tests")).clicked() {
                        export = true;
                    }
                    if ui.add_enabled(self.clash.job.is_none() && self.loaded_models().next().is_some(), egui::Button::new(crate::i18n::tr("⟳ Update All"))).clicked() {
                        self.clash_update_all();
                    }
                });
            }
            ui.separator();
            // ---- the set matrix: you tick the pairs, the tests are created
            egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("Create tests from a sets matrix")).strong()).default_open(m.cells.is_empty() || self.clash.tests.iter().all(|t| t.results.is_empty() && t.last_run.is_empty())).show(ui, |ui| {
                let mut cands: Vec<Selector> = self.sets.iter().map(|s| Selector { kind: SelKind::Set, value: s.name.clone() }).collect();
                for d in ["Structure", "Architecture", "MEP - HVAC", "MEP - Plumbing", "MEP - Electrical"] {
                    cands.push(Selector { kind: SelKind::Discipline, value: d.into() });
                }
                for (_, md) in self.loaded_models() {
                    cands.push(Selector { kind: SelKind::Model, value: md.name.clone() });
                }
                let pid = egui::Id::unique("cm_pick");
                let mut picked: HashSet<(String, String)> = ui.data(|d| d.get_temp(pid)).unwrap_or_default();
                let tyid = egui::Id::unique("cm_ty");
                let (mut ty, mut tol): (ClashType, f32) = ui.data(|d| d.get_temp(tyid)).unwrap_or((ClashType::Hard, 10.0));
                ui.label(RichText::new(crate::i18n::tr("Tick the pairs that must be tested (row = Selection A, column = Selection B). Pairs that already have a test are marked ✔.")).weak().small());
                egui::ScrollArea::both().id_salt("cm_sets").max_height(240.0).show(ui, |ui| {
                    egui::Grid::new("cm_sets_grid").spacing([6.0, 2.0]).striped(true).show(ui, |ui| {
                        ui.label("");
                        for b in &cands {
                            ui.label(RichText::new(b.shown()).small()).on_hover_text(b.shown());
                        }
                        ui.end_row();
                        for a in &cands {
                            ui.label(RichText::new(a.shown()).small());
                            for b in &cands {
                                let exists = self.clash.tests.iter().any(|t| (&t.a, &t.b) == (a, b));
                                if exists {
                                    ui.label(RichText::new("✔").color(crate::theme::status_ok()));
                                    continue;
                                }
                                let key = (a.label(), b.label());
                                let mut on = picked.contains(&key);
                                if ui.checkbox(&mut on, "").changed() {
                                    if on {
                                        picked.insert(key);
                                    } else {
                                        picked.remove(&key);
                                    }
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Type"));
                    egui::ComboBox::from_id_salt("cm_type").selected_text(crate::i18n::tr(ty.label())).show_ui(ui, |ui| {
                        for t in [ClashType::Hard, ClashType::Clearance, ClashType::Duplicates] {
                            ui.selectable_value(&mut ty, t, crate::i18n::tr(t.label()));
                        }
                    });
                    ui.label(crate::i18n::tr("Tolerance"));
                    ui.add(egui::DragValue::new(&mut tol).range(0.0..=5000.0).speed(1.0).suffix(" mm"));
                    if ui.add_enabled(!picked.is_empty(), egui::Button::new(crate::trf!("➕ Create {} tests", picked.len()))).clicked() {
                        let pairs = picked.iter().map(|(a, b)| (crate::clash_io::selector_from_label(a), crate::clash_io::selector_from_label(b))).collect();
                        create = Some((pairs, ty, tol));
                        picked.clear();
                    }
                });
                ui.data_mut(|d| {
                    d.insert_temp(pid, picked);
                    d.insert_temp(tyid, (ty, tol));
                });
            });
        });
        ctx.data_mut(|d| d.insert_temp(vid, view));
        self.show_clash_matrix = open;
        if let Some(i) = goto {
            self.cur_test = i;
            self.cur_result = None;
            self.sel_results.clear();
            self.clash.subtab = 0;
            self.open_panel(crate::layout::Panel::Clash);
        }
        if let Some((pairs, ty, tol)) = create {
            let n = self.create_tests_from_matrix(&pairs, ty, tol);
            self.toast(format!("{n} clash tests created - press Update All to run them."));
        }
        if export {
            self.request_path(Purpose::ExportClashMatrix);
        }
    }

    /// The summary after Update All: for each test, the states now and the difference from the previous run.
    pub(super) fn update_summary_window(&mut self, ctx: &egui::Context) {
        let Some(sum) = self.update_summary.clone() else { return };
        let mut open = true;
        let mut close = false;
        let mut goto = None;
        egui::Window::new(crate::i18n::tr("⟳ Update All - what changed")).open(&mut open).collapsible(false).default_width(640.0).anchor(Align2::CENTER_CENTER, EV::ZERO).show(ctx, |ui| {
            let (mut new_n, mut act, mut res) = (0usize, 0usize, 0usize);
            for (_, _, a) in &sum {
                new_n += a[0];
                act += a[1];
                res += a[4];
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::trf!("{new_n} new")).strong().color(status_ink(ui, ClashStatus::New)));
                ui.label("·");
                ui.label(RichText::new(crate::trf!("{act} still active")).strong().color(status_ink(ui, ClashStatus::Active)));
                ui.label("·");
                ui.label(RichText::new(crate::trf!("{res} resolved")).strong().color(status_ink(ui, ClashStatus::Resolved)));
                ui.label(RichText::new(crate::trf!("in {} tests", sum.len())).weak());
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                egui::Grid::new("upd_sum").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    ui.strong(crate::i18n::tr("Test"));
                    for s in ClashStatus::ALL {
                        ui.label(RichText::new(crate::i18n::tr(s.label())).strong().color(status_ink(ui, s)));
                    }
                    ui.strong(crate::i18n::tr("Total"));
                    ui.end_row();
                    for (i, (name, b, a)) in sum.iter().enumerate() {
                        if ui.link(name).on_hover_text(crate::i18n::tr("Open this test")).clicked() {
                            goto = Some(i);
                        }
                        for j in 0..5 {
                            let d = a[j] as i64 - b[j] as i64;
                            let txt = if d == 0 { a[j].to_string() } else { format!("{} ({:+})", a[j], d) };
                            ui.label(if d != 0 { RichText::new(txt).strong() } else { RichText::new(txt) });
                        }
                        ui.label(a.iter().sum::<usize>().to_string());
                        ui.end_row();
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new(crate::i18n::tr("New = found for the first time · Active = found again · Resolved = no longer found. Reviewed / Approved keep their status.")).weak().small());
            if ui.button(crate::i18n::tr("Close")).clicked() {
                close = true;
            }
        });
        if let Some(i) = goto {
            if i < self.clash.tests.len() {
                self.cur_test = i;
                self.cur_result = None;
                self.sel_results.clear();
                self.clash.subtab = 0;
            }
        }
        if !open || close {
            self.update_summary = None;
        }
    }

    /// The Select tab: Selection A / Selection B, the test type, tolerance, Run Test.
    pub(super) fn clash_select_ui(&mut self, ui: &mut egui::Ui, ti: usize) {
        let mut test = self.clash.tests[ti].clone();
        let mut run = false;
        egui::ScrollArea::vertical().id_salt("csel").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut test.name).desired_width(220.0));
            });
            ui.add_space(4.0);
            // headroom / egress: their parameters instead of the A / B selections
            if let Some((check, p)) = test.special.as_mut() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let (title, what) = match check {
                        crate::egress::Check::Headroom => ("Headroom check", "Points on the top of every floor slab (visible items); the first beam, duct, pipe, tray or stair above that is lower than the minimum becomes a result: obstacle × slab, with how much is missing. Walls, columns and furniture standing on the floor are ignored."),
                        crate::egress::Check::Egress => ("Egress distance check", "Per level: walkable floor (walls cut at 1 m, doors pass), exits = exterior doors on the lowest level, stairs / ramps on the other levels. Points farther than the limit (walking distance, around walls) become results: space or slab × nearest exit. A level without any exit gives one result."),
                    };
                    ui.strong(crate::i18n::tr(title));
                    ui.label(RichText::new(crate::i18n::tr(what)).small().weak());
                    ui.add_space(4.0);
                    egui::Grid::new("cspecial").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        match check {
                            crate::egress::Check::Headroom => {
                                ui.label(crate::i18n::tr("Minimum clear height"));
                                ui.add(egui::DragValue::new(&mut p.min_headroom).range(1.5..=6.0).speed(0.01).suffix(" m"));
                            }
                            crate::egress::Check::Egress => {
                                ui.label(crate::i18n::tr("Maximum travel distance"));
                                ui.add(egui::DragValue::new(&mut p.max_travel).range(5.0..=200.0).speed(0.5).suffix(" m"));
                            }
                        }
                        ui.end_row();
                        ui.label(crate::i18n::tr("Grid step")).on_hover_text(crate::i18n::tr("Smaller = more precise and slower"));
                        ui.add(egui::DragValue::new(&mut p.step).range(0.1..=1.0).speed(0.01).suffix(" m"));
                        ui.end_row();
                        ui.label(crate::i18n::tr("Severity"));
                        ui.horizontal(|ui| {
                            let u = if *check == crate::egress::Check::Headroom { crate::i18n::tr(" mm too low") } else { crate::i18n::tr(" mm too far") };
                            ui.label(crate::i18n::tr("Major from"));
                            ui.add(egui::DragValue::new(&mut test.sev_mm[0]).range(0.0..=100000.0).speed(5.0).suffix(u));
                            ui.label(crate::i18n::tr("Critical from"));
                            ui.add(egui::DragValue::new(&mut test.sev_mm[1]).range(0.0..=100000.0).speed(5.0).suffix(u));
                        });
                        ui.end_row();
                    });
                    ui.label(RichText::new(crate::i18n::tr("Hidden items are left out - hide what should not count (e.g. the roof or an external stair).")).small().weak());
                    ui.add_space(6.0);
                    if ui.add_enabled(self.clash.job.is_none() && self.loaded_models().next().is_some(), egui::Button::new(RichText::new(crate::i18n::tr("▶ Run Test")).strong().color(crate::theme::on_accent())).fill(accent())).clicked() {
                        run = true;
                    }
                });
            }
            if test.special.is_none() {
            ui.columns(2, |c| {
                for (k, (lbl, sel, id)) in [("Selection A", &mut test.a, "selA"), ("Selection B", &mut test.b, "selB")].into_iter().enumerate() {
                    let ui = &mut c[k];
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.strong(crate::i18n::tr(lbl));
                        self.selector_combo(ui, id, sel);
                        // the element count: computed once per selection (Discipline / All walk the whole model)
                        // for „Current selection" we include the selection size and a fingerprint
                        // of the IDs, so the displayed count updates when you select something else.
                        let sel_sig: Vec<ElemId> = self.selected.iter().copied().take(8).collect();
                        let key = egui::Id::unique(("sel_count", sel.label(), self.loaded_models().map(|(_, m)| m.elements.len()).sum::<usize>(), self.sets.len(), self.selected.len(), sel_sig));
                        let n = match ui.data(|d| d.get_temp::<usize>(key)) {
                            Some(n) => n,
                            None => {
                                let n = self.resolve_selector(sel).len();
                                ui.data_mut(|d| d.insert_temp(key, n));
                                n
                            }
                        };
                        ui.label(RichText::new(crate::trf!("{n} items")).weak().small());
                    });
                }
            });
            ui.add_space(6.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.strong(crate::i18n::tr("Settings"));
                egui::Grid::new("csettings").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Type"));
                    egui::ComboBox::from_id_salt("ctype").selected_text(crate::i18n::tr(test.ty.label())).show_ui(ui, |ui| {
                        for t in [ClashType::Hard, ClashType::Clearance, ClashType::Duplicates] {
                            ui.selectable_value(&mut test.ty, t, crate::i18n::tr(t.label()));
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Tolerance"));
                    ui.add(egui::DragValue::new(&mut test.tol_mm).range(0.0..=5000.0).speed(1.0).suffix(" mm"));
                    ui.end_row();
                    if test.ty == ClashType::Hard {
                        ui.label(crate::i18n::tr("Severity")).on_hover_text(crate::i18n::tr("By penetration depth: under the first value = Minor, between = Major, over the second = Critical"));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Major from"));
                            ui.add(egui::DragValue::new(&mut test.sev_mm[0]).range(0.0..=1000.0).speed(1.0).suffix(" mm"));
                            ui.label(crate::i18n::tr("Critical from"));
                            ui.add(egui::DragValue::new(&mut test.sev_mm[1]).range(0.0..=5000.0).speed(1.0).suffix(" mm"));
                        });
                        test.sev_mm[1] = test.sev_mm[1].max(test.sev_mm[0]);
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                if ui.add_enabled(self.clash.job.is_none() && self.loaded_models().next().is_some(), egui::Button::new(RichText::new(crate::i18n::tr("▶ Run Test")).strong().color(crate::theme::on_accent())).fill(accent())).clicked() {
                    run = true;
                }
            });
            }
        });
        let t = &mut self.clash.tests[ti];
        t.special = test.special;
        t.name = test.name;
        t.a = test.a;
        t.b = test.b;
        t.ty = test.ty;
        t.tol_mm = test.tol_mm;
        t.sev_mm = test.sev_mm;
        if run {
            self.run_clash(ti);
            self.clash.subtab = 0;
        }
    }

    /// Separate window for the 2D Clash Map with clear suggestions.
    pub(super) fn clash_map_window(&mut self, ctx: &egui::Context) {
        if !self.show_clash_map {
            // closed from anywhere (X, ribbon toggle): give the user's section back
            if self.clash_map_band.is_some() {
                self.clash_map_teardown();
            }
            return;
        }
        let mut open = true;
        let ti = self.cur_test.min(self.clash.tests.len().saturating_sub(1));
        // just opened: a section box over the storey of the selected (or first open) clash
        if self.clash_map_band.is_none() {
            let pick = self.cur_result.or_else(|| self.clash.tests.get(ti).and_then(|t| t.results.iter().position(|r| r.status != ClashStatus::Resolved)));
            if let Some(i) = pick {
                self.cur_result = Some(i);
                self.clash_map_setup(ti, i);
            }
        }
        // The same shell as the "2D Drawing Preview" window (icon title, size from the screen,
        // resizable both ways). The content takes the space the window has - nothing is sized
        // from a saved size, so the window can be dragged smaller or larger without fighting
        // its own contents.
        let screen = ctx.content_rect();
        let size = egui::vec2(980.0f32.min(screen.width() * 0.66), 640.0f32.min(screen.height() * 0.66));
        // the export dialog is opened after the window closes (like the 2D Drawing Preview)
        let mut export: Option<Purpose> = None;
        egui::Window::new(crate::theme::icon_job(egui_phosphor::regular::MAP_TRIFOLD, crate::i18n::tr("Clash Map — top view"), 13.0, ctx.global_style().visuals.text_color()))
            .id(egui::Id::unique("clash_map_window"))
            .open(&mut open)
            .default_size(size)
            .min_width(420.0)
            .min_height(300.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| self.clash_map_ui(ui, ti, &mut export));
        self.show_clash_map = open;
        if !open {
            self.clash_map_teardown();
        }
        if let Some(p) = export {
            self.request_path(p);
        }
    }

    /// 2D Clash Map body: top view (X/Y) with all clashes and the suggestion for
    /// the selected one.
    /// 2D Clash Map: map on the left, details on the right. Clash dots, a smooth
    /// alternative route with a wall penetration, status and editable comments.
    pub(super) fn clash_map_ui(&mut self, ui: &mut egui::Ui, ti: usize, export: &mut Option<Purpose>) {
        if self.cur_result.is_none() && self.sel_results.is_empty() {
            if let Some(first) = self.clash.tests.get(ti).and_then(|t| t.results.iter().position(|r| r.status != ClashStatus::Resolved)) {
                self.cur_result = Some(first);
                self.update_hint_cache();
            }
        }
        let n = self.clash.tests.get(ti).map(|t| t.results.len()).unwrap_or(0);
        if n == 0 {
            ui.label(crate::i18n::tr("No clashes in this test yet — run the test first."));
            return;
        }
        let sel = self.cur_result.or_else(|| self.sel_results.iter().next().copied());
        // the selected clash is on another storey (clicked in the list, N, level filter):
        // move the section box there
        if let (Some(i), Some((f, c))) = (sel, self.clash_map_band) {
            let z = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| r.point[2]);
            if z.is_some_and(|z| z < f - 0.01 || z > c + 0.01) {
                self.clash_map_setup(ti, i);
            }
        }
        let cached = self.clash.move_hint_cache.clone();

        // N = jump to the next clash that still needs attention (not typing in a field)
        if !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::N)) {
            self.clash_map_next(ti);
        }
        // levels present in this test, for the map filter
        let mut levels: Vec<String> = Vec::new();
        if let Some(t) = self.clash.tests.get(ti) {
            for r in &t.results {
                let lv = self.clash_level_name(r);
                if !lv.is_empty() && !levels.contains(&lv) { levels.push(lv); }
            }
        }
        levels.sort();

        // horizontal toolbar: view controls + level filter + next clash + focus
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            use egui_phosphor::regular as P;
            let tc = ui.visuals().text_color();
            let ib = |icon: &str, text: &str| egui::Button::new(crate::theme::icon_job(icon, crate::i18n::tr(text), 12.5, tc)).small();
            if ui.add(ib(P::CORNERS_OUT, "Fit")).on_hover_text(crate::i18n::tr("Reset zoom & pan (fit all clashes) - or double-click the sheet")).clicked() {
                self.clash_map_view = (1.0, 0.0, 0.0);
            }
            if ui.add(ib(P::MAGNIFYING_GLASS_PLUS, "")).on_hover_text(crate::i18n::tr("Zoom in (mouse wheel)")).clicked() {
                self.clash_map_view.0 = (self.clash_map_view.0 * 1.2).clamp(0.5, 8.0);
            }
            if ui.add(ib(P::MAGNIFYING_GLASS_MINUS, "")).on_hover_text(crate::i18n::tr("Zoom out (mouse wheel)")).clicked() {
                self.clash_map_view.0 = (self.clash_map_view.0 / 1.2).clamp(0.5, 8.0);
            }
            ui.separator();
            if ui.add(ib(P::SKIP_FORWARD, "Next")).on_hover_text(crate::i18n::tr("Select the next unresolved clash (N)")).clicked() {
                self.clash_map_next(ti);
            }
            let before = self.clash.level_filter.clone();
            egui::ComboBox::from_id_salt("clash_map_level")
                .selected_text(self.clash.level_filter.as_deref().unwrap_or(crate::i18n::tr("All levels")))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.clash.level_filter, None, crate::i18n::tr("All levels"));
                    for lv in &levels {
                        ui.selectable_value(&mut self.clash.level_filter, Some(lv.clone()), lv);
                    }
                });
            // a level picked: jump to its first open clash (the section box follows)
            if self.clash.level_filter != before {
                if let Some(lv) = self.clash.level_filter.clone() {
                    let first = self.clash.tests.get(ti).and_then(|t| t.results.iter().position(|r| r.status != ClashStatus::Resolved && self.clash_level_name(r) == lv));
                    if let Some(i) = first {
                        self.cur_result = Some(i);
                        self.update_hint_cache();
                        self.clash_map_setup(ti, i);
                    }
                }
            }
            if let Some(i) = sel {
                if ui.add(ib(P::CROSSHAIR, "Focus + Section")).on_hover_text(crate::i18n::tr("Zoom the 3D view to this clash and put a section box around the two elements")).clicked() {
                    self.focus_clash_with_section(ti, i);
                }
            }
            ui.separator();
            // No slider: the plan is the TOP view cut at the green top face of the cube, like the 2D View but
            // with the clashes. Pull the cube's top arrow down in 3D and the plan and the clashes follow;
            // here only the height of the cut is shown.
            if let Some(h) = self.clash_map_top_height() {
                ui.label(crate::theme::icon_job(egui_phosphor::regular::ARROW_LINE_DOWN, &crate::trf!("Cut {h:.2} m"), 12.5, ui.visuals().text_color()))
                    .on_hover_text(crate::i18n::tr("The plan is cut at the green top face of the cube (height above the storey floor) and shows everything seen from it looking down.\nMove it with the top blue arrow of the cube in 3D."));
            }
            if ui.add(ib(P::FILE_PDF, "PDF")).on_hover_text(crate::i18n::tr("Export this exact sheet as PDF, with coloured clash markers and a legend")).clicked() {
                *export = Some(Purpose::ExportClashMapPdf);
            }
            if ui.add(ib(P::FILE_DASHED, "DWG")).on_hover_text(crate::i18n::tr("Export this sheet as DWG / DXF at 1:1 in model space")).clicked() {
                *export = Some(Purpose::ExportClashMapCad);
            }
        });
        ui.separator();

        // The sheet takes ALL the space the window has left (like the 2D Drawing Preview), so
        // there is no empty area and the window resizes freely in any direction.
        let avail = ui.available_size();
        let detail_w = (avail.x * 0.30).clamp(200.0, 320.0);
        ui.horizontal_top(|ui| {
            // ---------------- left: the 2D top drawing
            ui.vertical(|ui| {
                let a = ui.available_size();
                let w = (a.x - detail_w - 14.0).max(160.0);
                let h = a.y.max(120.0);
                let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click_and_drag());
                let pnt = ui.painter();
                // cream sheet, like the "2D Drawing Preview" window
                let paper = Color32::from_rgb(246, 243, 232);
                let ink = Color32::from_rgb(20, 22, 26);
                pnt.rect_filled(rect, crate::theme::RADIUS_MD, paper);
                pnt.rect_stroke(rect, crate::theme::RADIUS_MD, Stroke::new(1.0_f32, Color32::from_rgb(120, 124, 132)), egui::StrokeKind::Middle);
                let frame = rect.shrink(10.0);
                pnt.rect_stroke(frame, 0.0, Stroke::new(1.2_f32, ink), egui::StrokeKind::Middle);
                // double-click = fit, like the 2D preview window
                if resp.double_clicked() {
                    self.clash_map_view = (1.0, 0.0, 0.0);
                }

                // The REAL 2D drawing of the TOP view - the same source as the DWG / PDF export
                // and as the "2D Drawing Preview": Inventor style, thick cut outline, visible
                // edges, dashed hidden lines, hatch, dimensions.
                // Always a TOP plan at the plan height, independent of Settings > 2D view:
                // opening the Clash Map must not change the 2D Drawing Preview direction.
                let drawing = self.clash_map_drawing_live();
                if self.section_edges_busy() {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
                }
                let o = self.origin_f64();
                let draw_area = frame.shrink(6.0);
                let (segs, texts) = drawing.map(|(s, t, _, _)| (s, t)).unwrap_or_default();

                // one visibility rule for the bounds, the dots and the legend: the current
                // filters and, with a section box, only clashes inside the cube
                let sec_on = self.section.enabled && self.section.mode == crate::app::SectionMode::Box;
                let (bmin, bmax) = (self.section.bmin, self.section.bmax);
                // z: the whole storey while the Clash Map owns the section (clashes above the top plane are still on it)
                let zr = self.clash_map_zrange().unwrap_or((f32::NEG_INFINITY, f32::INFINITY));
                let flt = self.clash.filter;
                let level_filter = self.clash.level_filter.clone();
                // resolve the level names BEFORE the closure: capturing &self here would keep
                // the whole App borrowed while the zoom / pan controls below modify it.
                let level_names: Vec<String> = self.clash.tests.get(ti)
                    .map(|t| t.results.iter().map(|r| self.clash_level_name(r)).collect())
                    .unwrap_or_default();
                let visible = |i: usize, r: &crate::app::ClashResult| -> bool {
                    if flt.is_some_and(|f| r.status != f) { return false; }
                    if level_filter.as_deref().is_some_and(|lv| level_names.get(i).map(|s| s.as_str()) != Some(lv)) { return false; }
                    if sec_on && (r.point[0] < bmin[0] || r.point[0] > bmax[0]
                        || r.point[1] < bmin[1] || r.point[1] > bmax[1]) { return false; }
                    if r.point[2] < zr.0 || r.point[2] > zr.1 { return false; }
                    true
                };

                // the issue / markup flags follow the same rule as the clash dots (section box + the cut range)
                let issue_visible = |p: &[f32; 3]| -> bool {
                    !(sec_on && (p[0] < bmin[0] || p[0] > bmax[0] || p[1] < bmin[1] || p[1] > bmax[1])) && p[2] >= zr.0 && p[2] <= zr.1
                };
                let issue_pts: Vec<(usize, [f32; 3])> = self.viewpoints.iter().enumerate()
                    .filter(|(_, v)| v.issue.status != "Closed")
                    .filter_map(|(k, v)| v.map_pos().map(|p| (k, p)))
                    .filter(|(_, p)| issue_visible(p))
                    .collect();

                // bounds: the drawing AND every visible clash point, so both are always in view
                let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
                for (_, s) in &segs {
                    x0 = x0.min(s[0]).min(s[2]);
                    y0 = y0.min(s[1]).min(s[3]);
                    x1 = x1.max(s[0]).max(s[2]);
                    y1 = y1.max(s[1]).max(s[3]);
                }
                if let Some(t) = self.clash.tests.get(ti) {
                    for (i, r) in t.results.iter().enumerate() {
                        if !visible(i, r) { continue; }
                        let (wx, wy) = (r.point[0] as f64 + o.x, r.point[1] as f64 + o.y);
                        x0 = x0.min(wx); x1 = x1.max(wx);
                        y0 = y0.min(wy); y1 = y1.max(wy);
                    }
                }
                // the flags are in view too, like the clashes
                for (_, p) in &issue_pts {
                    let (wx, wy) = (p[0] as f64 + o.x, p[1] as f64 + o.y);
                    x0 = x0.min(wx); x1 = x1.max(wx);
                    y0 = y0.min(wy); y1 = y1.max(wy);
                }
                let has_drawing = x0 <= x1;

                // zoom (wheel) + pan (drag), clamped so the sheet never leaves the view
                let zoom = self.clash_map_view.0.clamp(0.5, 8.0);
                if resp.hovered() {
                    let sc = ui.input(|i| i.smooth_scroll_delta.y);
                    if sc != 0.0 {
                        let nz = (zoom * if sc > 0.0 { 1.12 } else { 1.0 / 1.12 }).clamp(0.5, 8.0);
                        self.clash_map_view.0 = nz;
                    }
                }
                if resp.dragged() {
                    let d = resp.drag_delta();
                    self.clash_map_view.1 = (self.clash_map_view.1 + d.x / rect.width().max(1.0)).clamp(-0.9, 0.9);
                    self.clash_map_view.2 = (self.clash_map_view.2 - d.y / rect.height().max(1.0)).clamp(-0.9, 0.9);
                }
                let z = self.clash_map_view.0.clamp(0.5, 8.0);
                let (bw, bh) = ((x1 - x0).max(1e-3), (y1 - y0).max(1e-3));
                let fit = ((draw_area.width() as f64 / bw).min(draw_area.height() as f64 / bh)) as f32;
                let sc = fit * z;
                let c = draw_area.center() + EV::new(self.clash_map_view.1 * draw_area.width(), -self.clash_map_view.2 * draw_area.height());
                let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
                // model coordinates (metres, with the project origin) -> sheet pixels
                let ts = |x: f64, y: f64| -> Pos2 {
                    Pos2::new(c.x + ((x - cx) as f32) * sc, c.y - ((y - cy) as f32) * sc)
                };
                // local model coordinates (a clash point) -> sheet pixels
                let tsl = |x: f32, y: f32| -> Pos2 { ts(x as f64 + o.x, y as f64 + o.y) };

                if !has_drawing {
                    pnt.text(rect.center(), Align2::CENTER_CENTER,
                        crate::i18n::tr("No drawing yet - turn on the section box (or load a model) to see the top view"),
                        FontId::proportional(13.0), Color32::from_rgb(90, 90, 90));
                } else {
                    let clip = pnt.with_clip_rect(draw_area.expand(2.0));
                    let rank = crate::app::layer_rank;
                    let mut order: Vec<usize> = (0..segs.len()).collect();
                    order.sort_by_key(|&i| rank(&segs[i].0));
                    let thick = (1.7 * z.sqrt()).clamp(1.2, 3.0);
                    for i in order {
                        let (layer, s) = &segs[i];
                        let (a, b) = (ts(s[0], s[1]), ts(s[2], s[3]));
                        if !draw_area.expand(40.0).intersects(egui::Rect::from_two_pos(a, b)) {
                            continue;
                        }
                        match rank(layer) {
                            0 => {
                                let col = if layer.eq_ignore_ascii_case("HATCH") { Color32::from_rgb(150, 150, 145) } else { Color32::from_rgb(70, 95, 140) };
                                clip.line_segment([a, b], Stroke::new(0.6_f32, col));
                            }
                            1 => {
                                clip.extend(egui::Shape::dashed_line(&[a, b], Stroke::new(0.8_f32, Color32::from_rgb(95, 98, 105)), 5.0, 3.0));
                            }
                            2 => {
                                clip.line_segment([a, b], Stroke::new(1.0_f32, ink));
                            }
                            _ => {
                                clip.line_segment([a, b], Stroke::new(thick, ink));
                            }
                        }
                    }
                    for t in &texts {
                        let size = (t.mm as f32 * 2.2 * z.sqrt()).clamp(7.0, 18.0);
                        clip.text(ts(t.x, t.y), Align2::LEFT_BOTTOM, &t.s, FontId::proportional(size), Color32::from_rgb(25, 30, 40));
                    }
                }

                // smooth alternative route + penetration rectangle (MEP only)
                let route: crate::routing::Route = sel.and_then(|i| {
                    let r = self.clash.tests.get(ti)?.results.get(i)?;
                    if !visible(i, r) { return None; }
                    let ta = self.elem(r.a).map(|(_, e)| e.ifc_type.as_str()).unwrap_or("");
                    let tb = self.elem(r.b).map(|(_, e)| e.ifc_type.as_str()).unwrap_or("");
                    if !crate::routing::is_mep(ta) && !crate::routing::is_mep(tb) { return None; }
                    let obs_id = if crate::routing::is_mep(ta) { r.b } else { r.a };
                    let bb = self.elem(obs_id)?.1.aabb;
                    let from = cached.as_ref().and_then(|(_, _, _, h)| h.as_ref()).map(|h| h.from).unwrap_or(Vec3::from(r.point));
                    let goal = Vec3::new(bb.center().x + 2.0, bb.center().y, from.z);
                    Some(crate::routing::detour_route(from, goal, &bb, 0.3))
                }).unwrap_or_default();

                // The clashes are the ones of the current test, with the same filter as the
                // results list and only inside the section box when it is on - so the sheet and
                // the Clash Detective always show the same set.
                let mut counts = [0usize; 5];
                let mut shown = 0usize;
                if let Some(t) = self.clash.tests.get(ti) {
                    for (i, r) in t.results.iter().enumerate() {
                        if !visible(i, r) { continue; }
                        let k = ClashStatus::ALL.iter().position(|s| *s == r.status).unwrap_or(0);
                        counts[k] += 1;
                        shown += 1;
                    }
                }
                // the clash markers: a small sphere at the exact position of each clash
                if let Some(t) = self.clash.tests.get(ti) {
                    for (i, r) in t.results.iter().enumerate() {
                        if !visible(i, r) { continue; }
                        let c = tsl(r.point[0], r.point[1]);
                        if !rect.contains(c) { continue; }
                        let selected = sel == Some(i);
                        let col = c32(r.status.color());
                        let rad = if selected { 8.0 } else { 5.5 };
                        pnt.circle_filled(c, rad, col);
                        pnt.circle_stroke(c, rad, Stroke::new(1.2_f32, Color32::from_rgb(20, 22, 26)));
                        // the highlight makes it read as a sphere, not a flat dot
                        pnt.circle_filled(c - EV::new(rad * 0.32, rad * 0.32), rad * 0.34, Color32::from_white_alpha(210));
                        if selected {
                            pnt.circle_stroke(c, rad + 4.5, Stroke::new(2.0_f32, Color32::from_rgb(255, 214, 0)));
                        }
                        // labels appear when zoomed in (easy to find a specific clash)
                        if z > 2.0 || selected {
                            let lbl = if selected { format!("{} ●", i + 1) } else { format!("{}", i + 1) };
                            pnt.text(c + EV::new(rad + 3.0, -rad - 3.0), Align2::LEFT_BOTTOM, lbl,
                                egui::FontId::proportional(11.0),
                                if selected { Color32::from_rgb(120, 84, 0) } else { Color32::from_rgb(60, 62, 70) });
                        }
                    }
                }

                // the issues (viewpoints with a position): a small flag, like the clash spheres - coloured by priority
                let issues: Vec<(usize, Pos2)> = issue_pts.iter()
                    .map(|(k, p)| (*k, tsl(p[0], p[1])))
                    .filter(|(_, c)| rect.contains(*c))
                    .collect();
                let hover = ui.input(|i| i.pointer.hover_pos());
                for (k, c) in &issues {
                    let v = &self.viewpoints[*k];
                    let col = match v.issue.priority.as_str() {
                        "Critical" => Color32::from_rgb(220, 38, 38),
                        "High" => Color32::from_rgb(234, 120, 20),
                        "Low" => Color32::from_rgb(110, 130, 160),
                        _ => Color32::from_rgb(37, 99, 235),
                    };
                    let on = self.active_vp == Some(*k);
                    // flag: pole + pennant, the tip of the pole is the exact position
                    let tip = *c;
                    let top = tip - EV::new(0.0, 15.0);
                    pnt.line_segment([tip, top], Stroke::new(2.0_f32, Color32::from_rgb(20, 22, 26)));
                    pnt.add(egui::Shape::convex_polygon(vec![top, top + EV::new(11.0, 4.0), top + EV::new(0.0, 8.0)], col, Stroke::new(1.0_f32, Color32::from_rgb(20, 22, 26))));
                    pnt.circle_filled(tip, 2.0, Color32::from_rgb(20, 22, 26));
                    if on {
                        pnt.circle_stroke(tip - EV::new(0.0, 7.0), 12.0, Stroke::new(2.0_f32, Color32::from_rgb(255, 214, 0)));
                    }
                    if hover.is_some_and(|h| (h - (tip - EV::new(0.0, 7.0))).length() < 12.0) {
                        let txt = format!("{}  ·  {}  ·  {}{}", v.name, v.issue.status, v.issue.priority, if v.redlines.is_empty() { String::new() } else { crate::trf!("  ·  {} markups", v.redlines.len()) });
                        pnt.text(tip + EV::new(10.0, -20.0), Align2::LEFT_BOTTOM, txt, FontId::proportional(11.0), Color32::from_rgb(20, 22, 26));
                        // a click shows what is saved in the viewpoint, in 3D: its camera, its markup with the text and
                        // its elements. Read-only: the viewpoint, its section and the Clash Map section stay as they are.
                        if resp.clicked() {
                            self.show_viewpoint_markup(*k);
                        }
                    }
                }
                let n_issues = issues.len();

                // legend + clash count, bottom-right: an exported / photographed sheet
                // explains itself without the results list beside it.
                let rows = counts.iter().filter(|&&c| c > 0).count() + usize::from(n_issues > 0);
                if rows > 0 {
                    let card = egui::Rect::from_min_max(
                        Pos2::new(rect.max.x - 158.0, rect.max.y - 16.0 - (19.0 + rows as f32 * 13.0)),
                        Pos2::new(rect.max.x - 10.0, rect.max.y - 10.0),
                    );
                    pnt.rect_filled(card, crate::theme::RADIUS_SM, Color32::from_rgba_unmultiplied(252, 250, 242, 235));
                    pnt.rect_stroke(card, crate::theme::RADIUS_SM, Stroke::new(1.0_f32, Color32::from_rgb(150, 150, 140)), egui::StrokeKind::Middle);
                    pnt.text(card.min + EV::new(8.0, 3.0), Align2::LEFT_TOP,
                        crate::trf!("CLASHES  {shown}"), FontId::proportional(10.5), ink);
                    let mut y = card.min.y + 18.0;
                    for (k, st) in ClashStatus::ALL.iter().enumerate() {
                        if counts[k] == 0 { continue; }
                        pnt.circle_filled(Pos2::new(card.min.x + 12.0, y + 5.0), 3.5, c32(st.color()));
                        pnt.text(Pos2::new(card.min.x + 21.0, y), Align2::LEFT_TOP,
                            format!("{}  {}", crate::i18n::tr(st.label()), counts[k]), FontId::proportional(9.5), ink);
                        y += 13.0;
                    }
                    if n_issues > 0 {
                        let f = Pos2::new(card.min.x + 12.0, y + 6.0);
                        pnt.line_segment([f + EV::new(-3.0, 4.0), f + EV::new(-3.0, -5.0)], Stroke::new(1.4_f32, ink));
                        pnt.add(egui::Shape::convex_polygon(vec![f + EV::new(-3.0, -5.0), f + EV::new(4.0, -2.5), f + EV::new(-3.0, 0.0)], Color32::from_rgb(37, 99, 235), Stroke::NONE));
                        pnt.text(Pos2::new(card.min.x + 21.0, y), Align2::LEFT_TOP, crate::trf!("Issues  {n_issues}"), FontId::proportional(9.5), ink);
                    }
                }

                // suggested move: from the element to the free position
                if let Some((_, _, _, Some(hint))) = &cached {
                    let from = tsl(hint.from.x, hint.from.y);
                    let to = tsl(hint.to.x, hint.to.y);
                    let d = to - from;
                    if d.length() > 2.0 {
                        pnt.line_segment([from, to], Stroke::new(3.0_f32, Color32::from_rgb(255, 214, 0)));
                        let u = d / d.length();
                        let nn = EV::new(-u.y, u.x) * 6.0;
                        pnt.line_segment([to, to - u * 12.0 + nn], Stroke::new(3.0_f32, Color32::from_rgb(255, 214, 0)));
                        pnt.line_segment([to, to - u * 12.0 - nn], Stroke::new(3.0_f32, Color32::from_rgb(255, 214, 0)));
                        pnt.rect_stroke(egui::Rect::from_center_size(to, EV::splat(10.0)), 0.0, Stroke::new(2.0_f32, Color32::from_rgb(255, 214, 0)), egui::StrokeKind::Middle);
                        let lbl = crate::trf!("move {:.2}m {}", hint.distance, crate::i18n::tr(hint.dir_label));
                        pnt.text(to + EV::new(0.0, -16.0), Align2::CENTER_BOTTOM,
                            lbl, FontId::proportional(12.0), Color32::from_rgb(255, 214, 0));
                    }
                }

                // alternative route with penetration rectangle
                if !route.0.is_empty() {
                    let cyan = Color32::from_rgb(90, 220, 255);
                    for w in route.0.windows(2) {
                        pnt.line_segment([tsl(w[0].0, w[0].1), tsl(w[1].0, w[1].1)], Stroke::new(2.5_f32, cyan));
                    }
                    if let Some((cx, cy, w, h)) = route.1 {
                        let a = tsl(cx - w * 0.5, cy - h * 0.5);
                        let b = tsl(cx + w * 0.5, cy + h * 0.5);
                        let r = egui::Rect::from_min_max(a, b);
                        pnt.rect_filled(r, 2.0, Color32::from_rgba_unmultiplied(90, 220, 255, 45));
                        pnt.rect_stroke(r, 2.0, Stroke::new(2.0_f32, cyan), egui::StrokeKind::Middle);
                        pnt.text(r.center(), Align2::CENTER_CENTER, crate::i18n::tr("penetration"), FontId::proportional(10.0), cyan);
                    }
                }

                // click a dot → select that clash and refresh the suggestion
                if let Some(pos) = resp.interact_pointer_pos() {
                    if rect.contains(pos) && !resp.dragged() {
                        let mut best: Option<(usize, f32)> = None;
                        if let Some(t) = self.clash.tests.get(ti) {
                            for (i, r) in t.results.iter().enumerate() {
                                let c = tsl(r.point[0], r.point[1]);
                                let dd = c.distance(pos);
                                if dd < 14.0 && best.map(|(_, b)| dd < b).unwrap_or(true) { best = Some((i, dd)); }
                            }
                        }
                        if let Some((i, _)) = best {
                            self.cur_result = Some(i);
                            self.update_hint_cache();
                            self.apply(crate::app::Action::FocusClash(ti, i));
                        }
                    }
                }
                // ---- sheet furniture: graphic scale bar (bottom-left) and project north (top-right)
                if has_drawing && sc.is_finite() && sc > 0.0 {
                    // the round length (m) whose bar is 60..~150 px at the current zoom
                    let len = [0.1f32, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0]
                        .into_iter().find(|l| l * sc >= 60.0).unwrap_or(500.0);
                    let px = len * sc;
                    let base = Pos2::new(frame.min.x + 12.0, frame.max.y - 30.0);
                    let half = px * 0.5;
                    let bar_h = 5.0;
                    pnt.rect_filled(egui::Rect::from_min_size(base - EV::new(0.0, bar_h), EV::new(half, bar_h)), 0.0, ink);
                    pnt.rect_stroke(egui::Rect::from_min_size(base - EV::new(0.0, bar_h), EV::new(px, bar_h)), 0.0, Stroke::new(1.0_f32, ink), egui::StrokeKind::Middle);
                    let fmt = |m: f32| if m < 1.0 { format!("{:.0} mm", m * 1000.0) } else { format!("{m:.0} m") };
                    pnt.text(base - EV::new(0.0, bar_h + 2.0), Align2::LEFT_BOTTOM, "0", FontId::proportional(9.5), ink);
                    pnt.text(base + EV::new(px, -bar_h - 2.0), Align2::CENTER_BOTTOM, fmt(len), FontId::proportional(9.5), ink);
                    // north arrow: the drawing is in project coordinates, +Y up = project north
                    let nc = Pos2::new(frame.max.x - 26.0, frame.min.y + 30.0);
                    let r = 13.0;
                    pnt.circle_stroke(nc, r, Stroke::new(1.0_f32, ink));
                    pnt.add(egui::Shape::convex_polygon(vec![nc + EV::new(0.0, -r + 1.0), nc + EV::new(5.0, 6.0), nc + EV::new(0.0, 2.5)], ink, Stroke::NONE));
                    pnt.add(egui::Shape::convex_polygon(vec![nc + EV::new(0.0, -r + 1.0), nc + EV::new(0.0, 2.5), nc + EV::new(-5.0, 6.0)], paper, Stroke::new(1.0_f32, ink)));
                    pnt.text(nc + EV::new(0.0, -r - 2.0), Align2::CENTER_BOTTOM, "N", FontId::proportional(10.5), ink);
                }

                // hovering a clash marker shows its card (no click needed to identify it)
                if let (Some(hp), Some(t)) = (resp.hover_pos(), self.clash.tests.get(ti)) {
                    let near = t.results.iter().enumerate()
                        .filter(|(i, r)| visible(*i, r))
                        .map(|(i, r)| (i, tsl(r.point[0], r.point[1]).distance(hp)))
                        .filter(|(_, d)| *d < 10.0)
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((i, _)) = near {
                        let r = &t.results[i];
                        let name = |id| self.elem(id).map(|(m, e)| format!("{} · {}", if e.name.is_empty() { &e.ifc_type } else { &e.name }, m.name)).unwrap_or_default();
                        let (a, b) = (name(r.a), if r.b_is_scan { crate::i18n::tr("Point cloud").to_string() } else { name(r.b) });
                        let lvl = level_names.get(i).cloned().unwrap_or_default();
                        let (status, col, dist, rname, sev) = (r.status.label(), c32(r.status.color()), r.dist * 1000.0, r.name.clone(), crate::i18n::tr(t.severity(r.dist).label()));
                        resp.clone().on_hover_ui_at_pointer(|ui| {
                            ui.label(RichText::new(format!("#{}  {rname}", i + 1)).strong());
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(crate::i18n::tr(status)).color(col).strong());
                                ui.label(RichText::new(format!("· {sev} · {dist:.0} mm")).weak());
                            });
                            ui.label(format!("A: {a}"));
                            ui.label(format!("B: {b}"));
                            if !lvl.is_empty() { ui.label(RichText::new(crate::trf!("Level: {lvl}")).weak()); }
                            ui.label(RichText::new(crate::i18n::tr("Click to select")).small().weak());
                        });
                    }
                }

                // the zoom indicator is painted INSIDE the sheet (like the 2D preview window):
                // a label below the sheet would add height and push the window to grow
                pnt.text(rect.min + EV::new(14.0, rect.height() - 14.0), Align2::LEFT_BOTTOM,
                    crate::trf!("TOP view  ·  {:.0}%  ·  {}/{} clashes  ·  wheel: zoom  ·  drag: pan  ·  double-click: fit",
                        self.clash_map_view.0.clamp(0.5, 8.0) * 100.0, shown, n),
                    FontId::proportional(10.0), Color32::from_rgb(110, 110, 110));
            });

            // ---------------- right: details panel
            ui.add_space(8.0);
            ui.vertical(|ui| {
                // The details take the height the window has and scroll inside it: the content
                // never asks for more, so the window does not grow by itself.
                let dh = ui.available_height().max(120.0);
                ui.allocate_ui_with_layout(EV::new(detail_w, dh), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(detail_w);
                // max_width: no text inside can widen the panel (and with it the window, which then could not shrink)
                egui::ScrollArea::vertical().auto_shrink([false, false]).max_width(detail_w).show(ui, |ui| {
                ui.set_max_width(detail_w - 4.0);
                egui::Frame::new().fill(Color32::from_rgb(22, 26, 34)).corner_radius(crate::theme::RADIUS_MD).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                    ui.label(RichText::new(crate::i18n::tr("Selected clash")).size(16.0).strong());
                    ui.separator();
                    if let Some(i) = sel {
                        let prov = self.clash_provenance(ti, i);
                        let info = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| {
                            let a = self.elem(r.a).map(|(_, e)| (e.ifc_type.clone(), e.name.clone())).unwrap_or_default();
                            let b = self.elem(r.b).map(|(_, e)| (e.ifc_type.clone(), e.name.clone())).unwrap_or_default();
                            (r.name.clone(), r.dist, a, b, r.status, r.comment.clone())
                        });
                        if let Some((name, dist, a, b, status, mut comment)) = info {
                            ui.label(RichText::new(&name).size(15.0).strong().color(Color32::from_rgb(255, 214, 0)));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(crate::i18n::tr(status.label())).size(14.0).color(status_ink(ui, status)));
                                ui.label(RichText::new(format!("· {:.0} mm", dist * 1000.0)).size(14.0).weak());
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("A: {} ({})", a.1, a.0)).size(14.0));
                            ui.label(RichText::new(format!("B: {} ({})", b.1, b.0)).size(14.0));
                            // where it is: project coordinates (copyable), grid and level
                            if let Some(pt) = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| Vec3::from(r.point)) {
                                let xyz = self.clash_coords(pt);
                                let grid = self.grid_location(pt);
                                let lvl = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| self.clash_level_name(r)).unwrap_or_default();
                                ui.add_space(4.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(crate::i18n::tr("Location")).size(12.5).strong());
                                    if ui.add(egui::Button::new(RichText::new(egui_phosphor::regular::COPY).font(crate::theme::icon_font(12.0))).small()).on_hover_text(crate::i18n::tr("Copy the coordinates")).clicked() {
                                        ui.ctx().copy_text(xyz.clone());
                                        self.toast("Clash coordinates copied");
                                    }
                                });
                                ui.label(RichText::new(&xyz).size(12.5).monospace());
                                // the grid location may already name the level: no "Level 1 · Level 1"
                                let lvl = if grid.contains(&lvl) { String::new() } else { lvl };
                                let wher = [grid, lvl].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                                if !wher.is_empty() {
                                    ui.label(RichText::new(wher).size(12.0).weak());
                                }
                            }
                            // Where it came from: test, rule, both models / GUIDs / levels,
                            // grid and coordinates. Always available, even after a model is closed.
                            if let Some(p) = &prov {
                                ui.add_space(4.0);
                                ui.collapsing(crate::i18n::tr("Source / provenance"), |ui| {
                                    ui.label(RichText::new(p.to_string()).size(12.0));
                                    ui.label(RichText::new(crate::trf!("Test: {}", p.test)).size(11.0).weak());
                                    ui.label(RichText::new(crate::trf!("Rule: {}", p.rule)).size(11.0).weak());
                                    ui.label(RichText::new(format!("A: {} · {} · GUID {}", p.model_a, p.elem_a, p.guid_a)).size(11.0).weak());
                                    ui.label(RichText::new(format!("B: {} · {} · GUID {}", p.model_b, p.elem_b, p.guid_b)).size(11.0).weak());
                                    ui.label(RichText::new(crate::trf!("Levels: {} / {} · Found: {}", p.level_a, p.level_b, p.found)).size(11.0).weak());
                                });
                            }
                            ui.add_space(4.0);
                            // technical recommendation: reroute / offset / penetration, sized from the
                            // two elements (geometry + FireRating / LoadBearing / System properties)
                            ui.label(RichText::new(crate::i18n::tr("How to fix")).size(14.0).strong().color(Color32::from_rgb(255, 214, 0)));
                            match self.clash_advice(ti, i) {
                                Some(adv) => {
                                    ui.label(RichText::new(&adv.summary).size(13.5).strong());
                                    ui.add_space(2.0);
                                    for (k, act) in adv.actions.iter().enumerate() {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            ui.label(RichText::new(format!("{}.", k + 1)).size(12.5).strong().color(Color32::from_rgb(255, 214, 0)));
                                            ui.label(RichText::new(act).size(12.5));
                                        });
                                    }
                                    if !adv.checks.is_empty() {
                                        ui.add_space(4.0);
                                        ui.label(RichText::new(crate::i18n::tr("Check")).size(12.0).strong().weak());
                                        for chk in &adv.checks {
                                            ui.label(RichText::new(format!("•  {chk}")).size(11.5).weak());
                                        }
                                    }
                                    // the clearances the advice uses: the project specification, saved with the project
                                    let c = self.clash_clearances;
                                    let changed = c != crate::clash_advice::DEFAULT;
                                    // a short header: a long one does not wrap and widened the whole window
                                    // (which then could not be made narrower than its content)
                                    egui::CollapsingHeader::new(RichText::new(if changed { crate::i18n::tr("Project clearances") } else { crate::i18n::tr("Project clearances (defaults)") }).size(11.5).weak())
                                        .id_salt("clash_clearances")
                                        .show(ui, |ui| {
                                            ui.add(egui::Label::new(RichText::new(crate::trf!(
                                                "{:.0} services · {:.0} sleeve gap · {:.0} opening gap · {:.0} above trays (mm)",
                                                c.service * 1000.0, c.sleeve_gap * 1000.0, c.opening_gap * 1000.0, c.tray_access * 1000.0)).size(10.5).weak()).wrap());
                                            let mut v = self.clash_clearances;
                                            let edit = |ui: &mut egui::Ui, label: &str, tip: &str, m: &mut f32| {
                                                let mut mm = *m * 1000.0;
                                                ui.horizontal(|ui| {
                                                    ui.add(egui::DragValue::new(&mut mm).range(0.0..=1000.0).speed(5.0).suffix(" mm"));
                                                    ui.label(RichText::new(crate::i18n::tr(label)).size(12.0)).on_hover_text(crate::i18n::tr(tip));
                                                });
                                                *m = mm / 1000.0;
                                            };
                                            edit(ui, "between services / under a soffit", "Clear gap kept between services and below beams and slabs", &mut v.service);
                                            edit(ui, "sleeve gap (each side)", "Annular gap around a pipe in its sleeve", &mut v.sleeve_gap);
                                            edit(ui, "opening gap (each side)", "Gap around a duct or tray in a wall / slab opening", &mut v.opening_gap);
                                            edit(ui, "free above cable trays", "Access space above a cable tray for pulling cables", &mut v.tray_access);
                                            ui.horizontal(|ui| {
                                                if ui.small_button(crate::i18n::tr("Defaults")).clicked() {
                                                    v = crate::clash_advice::DEFAULT;
                                                }
                                                ui.label(RichText::new(crate::i18n::tr("Saved with the project")).size(10.5).weak());
                                            });
                                            if v != self.clash_clearances {
                                                self.clash_clearances = v.sane();
                                            }
                                        });
                                }
                                None => {
                                    let (d, dd) = cached.as_ref().and_then(|(_,_,_,h)| h.as_ref()).map(|h| (h.distance, h.dir_label.to_string())).unwrap_or((0.3, "->".into()));
                                    ui.label(RichText::new(crate::routing::resolution_advice_in(&a.0, &b.0, &dd, d, crate::i18n::is_romanian())).size(14.0));
                                }
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(crate::i18n::tr("Status")).size(14.0).strong());
                            let mut st = status;
                            egui::ComboBox::from_id_salt("map_status").width(120.0).selected_text(crate::i18n::tr(st.label())).show_ui(ui, |ui| {
                                for s in ClashStatus::ALL { ui.selectable_value(&mut st, s, crate::i18n::tr(s.label())); }
                            });
                            if st != status {
                                if let Some(r) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(i)) { r.status = st; }
                                self.settings.save();
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new(crate::i18n::tr("Comment")).size(14.0).strong());
                            ui.add(egui::TextEdit::multiline(&mut comment).desired_width(detail_w - 16.0).desired_rows(3));
                            if ui.button(crate::i18n::tr("Save comment")).clicked() {
                                if let Some(r) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(i)) { r.comment = comment.clone(); }
                                self.toast("Comment saved");
                            }
                            let photos = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).map(|r| r.photos.clone()).unwrap_or_default();
                            site_photos_strip(ui, &photos, ("map_photos", ti, i));
                        }
                    } else {
                        ui.label(crate::i18n::tr("Click a dot on the map to see its details."));
                    }
                    ui.add_space(6.0);
                    if let Some(i) = sel {
                        if ui.button(crate::theme::icon_job(egui_phosphor::regular::CROSSHAIR, crate::i18n::tr("Focus + Section box"), 13.0, ui.visuals().text_color())).on_hover_text(crate::i18n::tr("Zoom the 3D view to this clash and put a section box around the two elements")).clicked() {
                            self.focus_clash_with_section(ti, i);
                        }
                    }
                    if ui.small_button(crate::i18n::tr("Reset view")).clicked() { self.clash_map_view = (1.0, 0.0, 0.0); }

                    // Preview of the selected clash in the free space under the controls:
                    // a 2D top drawing (visible / hidden edges) like the "2D view" of the section box.
                    // fixed preview height: it must not depend on the window size
                    let preview_h = 170.0_f32;
                    if let Some(i) = sel {
                        ui.add_space(6.0);
                        ui.label(RichText::new(crate::i18n::tr("Clash preview · 2D top drawing")).size(14.0).strong());
                        let sec_on = self.section.enabled && self.section.mode == crate::app::SectionMode::Box;
                        let h = preview_h;
                        let w = (detail_w - 16.0).max(80.0);
                        let (pr, _) = ui.allocate_exact_size(EV::new(w, h), Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(pr, crate::theme::RADIUS_MD, Color32::from_rgb(10, 12, 16));
                        p.rect_stroke(pr, crate::theme::RADIUS_MD, Stroke::new(1.0_f32, crate::theme::border()), egui::StrokeKind::Middle);
                        if let Some(r) = self.clash.tests.get(ti).and_then(|t| t.results.get(i)) {
                            let aa = self.elem(r.a).map(|(_, e)| e.aabb);
                            let bb = self.elem(r.b).map(|(_, e)| e.aabb);
                            if let (Some(aa), Some(bb)) = (aa, bb) {
                                // with a section box active: everything INSIDE the cube. Otherwise just
                                // the two clashing elements.
                                let box3 = if sec_on {
                                    crate::model::Aabb { min: Vec3::from(self.section.bmin), max: Vec3::from(self.section.bmax) }
                                } else {
                                    crate::model::Aabb { min: aa.min.min(bb.min), max: aa.max.max(bb.max) }
                                };
                                let pad = 0.05_f32;
                                let minx = box3.min.x - pad;
                                let maxx = box3.max.x + pad;
                                let miny = box3.min.y - pad;
                                let maxy = box3.max.y + pad;
                                let sx = (pr.width() - 16.0) / (maxx - minx).max(1e-3);
                                let sy = (pr.height() - 16.0) / (maxy - miny).max(1e-3);
                                let to = |v: Vec3| Pos2::new(
                                    pr.min.x + 8.0 + (v.x - minx) * sx,
                                    pr.max.y - 8.0 - (v.y - miny) * sy,
                                );
                                // the same hidden-line removal as the "2D view" of the section box,
                                // on all the elements inside the cube (capped for a fluid preview)
                                let mut tris: Vec<Vec<[Vec3; 3]>> = Vec::new();
                                let mut budget = 200_000usize;
                                for (mi, m) in self.loaded_models() {
                                    for (ei, e) in m.elements.iter().enumerate() {
                                        if budget == 0 { break; }
                                        if e.tri_count == 0 || e.default_hidden || self.hidden.contains(&ElemId { m: mi as u32, e: ei as u32 }) { continue; }
                                        if sec_on {
                                            if !e.aabb.overlaps(&box3, 0.0) { continue; }
                                        } else if ![(r.a), (r.b)].iter().any(|id| id.m == mi as u32 && id.e == ei as u32) {
                                            continue;
                                        }
                                        let mut t = Vec::with_capacity(e.tri_count as usize);
                                        for k in e.tri_start..e.tri_start + e.tri_count {
                                            let i = k as usize * 3;
                                            if let (Some(a), Some(b), Some(c)) = (m.pos.get(i), m.pos.get(i + 1), m.pos.get(i + 2)) {
                                                t.push([*a, *b, *c]);
                                            }
                                        }
                                        budget = budget.saturating_sub(t.len());
                                        if !t.is_empty() { tris.push(t); }
                                    }
                                }
                                let plane = if sec_on { box3.max.z } else { r.point[2] };
                                let hv = crate::hlr::HlrView {
                                    axis: 2,
                                    plane,
                                    sign: -1.0,
                                    bmin: Vec3::new(minx, miny, box3.min.z.min(plane - 0.01)),
                                    bmax: Vec3::new(maxx, maxy, plane + 0.01),
                                    res: 320,
                                };
                                let hlr = crate::hlr::compute(&hv, &tris, true, 2000);
                                let ink = Color32::from_rgb(222, 232, 245);
                                let ghost = Color32::from_rgba_unmultiplied(222, 232, 245, 110);
                                for (a, b) in &hlr.hidden {
                                    let (p0, p1) = (to(*a), to(*b));
                                    let d = (p1 - p0).normalized();
                                    let len = (p1 - p0).length();
                                    let mut t = 0.0_f32;
                                    while t < len {
                                        let e = (t + 4.0).min(len);
                                        p.line_segment([p0 + d * t, p0 + d * e], Stroke::new(1.0_f32, ghost));
                                        t = e + 3.0;
                                    }
                                }
                                for (a, b) in &hlr.visible {
                                    p.line_segment([to(*a), to(*b)], Stroke::new(1.6_f32, ink));
                                }
                                // every clash inside the cube, projected on the 2D top drawing
                                let mut shown = 0usize;
                                if let Some(t) = self.clash.tests.get(ti) {
                                    for (k, cr) in t.results.iter().enumerate() {
                                        if sec_on && (cr.point[0] < box3.min.x || cr.point[0] > box3.max.x
                                            || cr.point[1] < box3.min.y || cr.point[1] > box3.max.y
                                            || cr.point[2] < box3.min.z || cr.point[2] > box3.max.z) { continue; }
                                        let c = to(Vec3::new(cr.point[0], cr.point[1], plane));
                                        if !pr.contains(c) { continue; }
                                        let is_sel = k == i;
                                        let rad = if is_sel { 7.0 } else { 4.0 };
                                        let col = if is_sel { Color32::from_rgb(255, 214, 0) } else { c32(cr.status.color()) };
                                        p.circle_filled(c, rad + 3.0, Color32::from_rgba_unmultiplied(10, 12, 16, 170));
                                        p.circle_filled(c, rad, col);
                                        p.circle_stroke(c, rad + 1.0, Stroke::new(1.0_f32, Color32::from_white_alpha(160)));
                                        p.circle_filled(c - EV::new(1.6, 1.6), rad * 0.28, Color32::from_white_alpha(190));
                                        shown += 1;
                                    }
                                }
                                p.text(pr.min + EV::new(8.0, pr.height() - 6.0), Align2::LEFT_BOTTOM,
                                    format!("{:.0} mm · z {:+.2} m · {} {} {}", r.dist * 1000.0, r.point[2], shown,
                                        crate::i18n::tr(if shown == 1 { "clash" } else { "clashes" }), crate::i18n::tr(if sec_on { "in box" } else { "in view" })),
                                    FontId::proportional(11.0), Color32::from_white_alpha(200));
                            }
                        }
                    }
                });
                });
                });
            });
        });
    }

    /// Excel with a picture of every clash: the open ones, the selected rows or all of them.
    fn clash_excel_menu(&mut self, ui: &mut egui::Ui, ti: usize) {
        use crate::app::ClashRows;
        let res = &self.clash.tests[ti].results;
        let open = res.iter().filter(|r| matches!(r.status, ClashStatus::New | ClashStatus::Active | ClashStatus::Reviewed)).count();
        let (sel, all) = (self.sel_results.len(), res.len());
        let label = RichText::new(crate::i18n::tr("📊 Excel with images ⏷")).strong();
        // the button sits in a group of its own, which a wrapped row does not move to the next line
        let need = egui::WidgetText::from(label.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button).size().x + 2.0 * ui.spacing().button_padding.x;
        if ui.layout().main_wrap() && ui.available_size_before_wrap().x < need {
            ui.end_row();
        }
        ui.add_enabled_ui(all > 0 && self.dash_job.is_none(), |ui| {
            ui.menu_button(label, |ui| {
                for (rows, label, n) in [(ClashRows::Open, "Open clashes", open), (ClashRows::Selected, "Selected rows", sel), (ClashRows::All, "All clashes", all)] {
                    if ui.add_enabled(n > 0, egui::Button::new(format!("{} ({n})", crate::i18n::tr(label)))).clicked() {
                        self.request_path(Purpose::ExportClashExcel(rows));
                        ui.close();
                    }
                }
            })
            .response
            .on_hover_text(crate::i18n::tr("One row per clash with its picture, status, severity, elements, level and position, and a summary sheet"));
        });
    }

pub(super) fn clash_report_ui(&mut self, ui: &mut egui::Ui, ti: usize) {
        let has = !self.clash.tests[ti].results.is_empty();
        egui::Grid::new("creport").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.strong(crate::i18n::tr("Current test"));
            ui.horizontal_wrapped(|ui| {
                self.clash_excel_menu(ui, ti);
                if ui.add_enabled(has, egui::Button::new(crate::i18n::tr("HTML report"))).clicked() {
                    self.request_path(Purpose::ExportClashHtml);
                }
                if ui.add_enabled(has, egui::Button::new(crate::i18n::tr("CSV report"))).clicked() {
                    self.request_path(Purpose::ExportClashCsv);
                }
                if ui.add_enabled(has, egui::Button::new("📤 BCF")).on_hover_text(crate::i18n::tr("Open clashes as BCF topics (camera + the two elements) - Revit, ACC, Solibri, BIMcollab, Navisworks")).clicked() {
                    self.request_path(Purpose::ExportClashBcf);
                }
                if ui.add_enabled(has, egui::Button::new(crate::i18n::tr("🗺 Navisworks viewpoints"))).on_hover_text(crate::i18n::tr("Open clashes as Navisworks viewpoints with a section box around each clash (Saved Viewpoints > Import Viewpoints)")).clicked() {
                    self.request_path(Purpose::ExportClashNavis);
                }
            });
            ui.end_row();
            ui.strong(crate::i18n::tr("All tests"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("Clash matrix (Excel)")).on_hover_text(crate::i18n::tr("Selection A × Selection B with the results of each test, one sheet per status")).clicked() {
                    self.request_path(Purpose::ExportClashMatrix);
                }
                if ui.button(crate::i18n::tr("Tests (Navisworks XML)")).clicked() {
                    self.request_path(Purpose::ExportNavisClash);
                }
                if ui.button(crate::i18n::tr("Tests (CSV)")).clicked() {
                    self.request_path(Purpose::ExportClashTestsCsv);
                }
            });
            ui.end_row();
        });
    }

    pub(super) fn chips(ui: &mut egui::Ui, salt: &str, list: &mut Vec<String>, options: &[String], add_text: &str) {
        let mut del = None;
        ui.horizontal_wrapped(|ui| {
            for (i, v) in list.iter().enumerate() {
                if ui.add(egui::Button::new(format!("{v}  ✖")).small()).on_hover_text(crate::i18n::tr("Remove")).clicked() {
                    del = Some(i);
                }
            }
            let mut pick: Option<String> = None;
            egui::ComboBox::from_id_salt((salt, "add")).width(150.0).selected_text(RichText::new(crate::i18n::tr(add_text)).weak()).show_ui(ui, |ui| {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    if options.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("(none available)")).weak());
                    }
                    for o in options {
                        if !list.contains(o) && ui.selectable_label(false, o).clicked() {
                            pick = Some(o.clone());
                        }
                    }
                });
            });
            if let Some(p) = pick {
                list.push(p);
            }
        });
        if let Some(i) = del {
            list.remove(i);
        }
    }

    pub(super) fn clash_rules_ui(&mut self, ui: &mut egui::Ui, ti: usize) {
        let mut rules = self.clash.tests[ti].rules.clone();
        let mut same_file = self.clash.tests[ti].ignore_same_file;
        let set_names: Vec<String> = self.sets.iter().map(|s| s.name.clone()).collect();
        let props = self.cache_props.clone();
        let idx = std::mem::take(&mut self.prop_index);
        egui::ScrollArea::vertical().id_salt("crules").auto_shrink([false, false]).show(ui, |ui| {
            ui.columns(2, |c| {
                let ui = &mut c[0];
                ui.label(RichText::new(crate::i18n::tr("Ignore clashes between items…")).strong());
                ui.checkbox(&mut same_file, crate::i18n::tr("in the same file (model)"));
                ui.checkbox(&mut rules.same_level, crate::i18n::tr("on the same level"));
                ui.checkbox(&mut rules.same_type, crate::i18n::tr("of the same IFC type / category"));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.checkbox(&mut rules.normal_joints, crate::i18n::tr("that are normal connections")).on_hover_text(crate::i18n::tr("Wall-slab, wall-wall, beam-column, beam-slab, column-footing, door-wall, pipe / duct - fitting, pipe / duct - support or hanger, insulation - pipe / duct, terminal - duct... are joined by design: they count only when they go deeper than the limit"));
                    ui.add_enabled(rules.normal_joints, egui::DragValue::new(&mut rules.joint_mm).range(0.0..=500.0).speed(1.0).prefix(crate::i18n::tr("up to ")).suffix(" mm")).on_hover_text(crate::i18n::tr("Maximum penetration of a normal connection"));
                });
                ui.checkbox(&mut rules.auto_assign, crate::i18n::tr("Assign each new clash to the discipline that moves")).on_hover_text(crate::i18n::tr("Structure > Architecture > HVAC > Plumbing > Electrical: the lower one is responsible (the Assigned field is filled only when empty)"));
                ui.add_space(4.0);
                ui.label(crate::i18n::tr("with the same value of property (e.g. System):"));
                Self::chips(ui, "sameprop", &mut rules.same_props, &props, "➕ add property");
                ui.add_space(4.0);
                ui.label(crate::i18n::tr("that are both in the same selection set:"));
                Self::chips(ui, "sameset", &mut rules.same_sets, &set_names, "➕ add set");

                let ui = &mut c[1];
                ui.label(RichText::new(crate::i18n::tr("Exclude items from this test (they never clash)")).strong());
                ui.label(crate::i18n::tr("Items in these selection / search sets:"));
                Self::chips(ui, "exset", &mut rules.exclude_sets, &set_names, "➕ add set");
                ui.add_space(4.0);
                ui.label(crate::i18n::tr("Items matching any of these rules:"));
                Self::rule_rows(ui, "exrule", &mut rules.exclude_rules, &idx, false);
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("➕ Exclude rule")).clicked() {
                        rules.exclude_rules.push(SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false));
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(crate::i18n::tr("Examples: IFC Type = IfcSpace · Name contains Insulation · Phase = Demolition")).weak().small());
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Rules apply when the test runs. Existing results that a rule now excludes are removed.")).weak());
                if self.clash.job.is_none() && ui.button(crate::i18n::tr("▶ Re-run test with these rules")).clicked() {
                    self.clash.tests[ti].rules = rules.clone();
                    self.clash.tests[ti].ignore_same_file = same_file;
                    self.run_clash(ti);
                    self.clash.subtab = 0;
                }
            });
        });
        self.prop_index = idx;
        self.clash.tests[ti].rules = rules;
        self.clash.tests[ti].ignore_same_file = same_file;
    }

    pub(super) fn clash_results(&mut self, ui: &mut egui::Ui, ti: usize) {
        self.clash_chips(ui, ti, false);
        ui.horizontal_wrapped(|ui| self.clash_actions(ui, ti));
        ui.separator();
        self.clash_table(ui, ti);
    }

    /// The statuses with their counts (a click filters), the search and, in the wide panel, the last run.
    fn clash_chips(&mut self, ui: &mut egui::Ui, ti: usize, last_run: bool) {
        // ---- the summary: a click on a status shows only its clashes
        ui.horizontal_wrapped(|ui| {
            let before = self.clash.filter;
            let total = self.clash.tests[ti].results.len();
            if ui.selectable_label(before.is_none(), RichText::new(crate::trf!("All {total}")).strong()).clicked() {
                self.clash.filter = None;
            }
            for s in ClashStatus::ALL {
                let n = self.clash.tests[ti].count(s);
                let text = RichText::new(format!("● {} {n}", crate::i18n::tr(s.label()))).color(status_ink(ui, s));
                if ui.selectable_label(before == Some(s), text).on_hover_text(crate::i18n::tr("Show only these (click again: all)")).clicked() {
                    self.clash.filter = if before == Some(s) { None } else { Some(s) };
                }
            }
            if before != self.clash.filter {
                self.colors_dirty = true;
            }
            if self.clash.filter_sel != 0 && ui.button(crate::i18n::tr("Filtered by selection  ×")).on_hover_text(crate::i18n::tr("Only the clashes of the selected elements - click to show all")).clicked() {
                self.clash.filter_sel = 0;
                self.colors_dirty = true;
            }
            let mut find: String = ui.data(|d| d.get_temp(clash_find_id())).unwrap_or_default();
            if ui.add(egui::TextEdit::singleline(&mut find).hint_text(crate::i18n::tr("🔍 Find: element, level, person, comment")).desired_width(230.0)).changed() {
                ui.data_mut(|d| d.insert_temp(clash_find_id(), find));
            }
            if last_run {
                let lr = &self.clash.tests[ti].last_run;
                ui.label(RichText::new(crate::trf!("Last Run: {}", if lr.is_empty() { crate::i18n::tr("never") } else { lr })).small().weak());
            }
        });
    }

    /// What can be done with the results: group, view, issue, export.
    fn clash_actions(&mut self, ui: &mut egui::Ui, ti: usize) {
        ui.menu_button(crate::i18n::tr("📁 Group ⏷"), |ui| {
            let sel: Vec<usize> = self.sel_results.iter().copied().collect();
            if ui.add_enabled(!sel.is_empty(), egui::Button::new(crate::i18n::tr("📁 New Group"))).on_hover_text(crate::i18n::tr("Group the selected clashes (Ctrl / Shift + click to select several)")).clicked() {
                self.new_group(ti, &sel);
                ui.close();
            }
            if ui.add_enabled(!sel.is_empty(), egui::Button::new(crate::i18n::tr("Ungroup"))).clicked() {
                self.ungroup(ti, &sel);
                ui.close();
            }
            ui.separator();
            ui.label(RichText::new(crate::i18n::tr("Auto-group")).small().weak());
            for g in GroupBy::ALL {
                if g == GroupBy::Proximity {
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr(g.label())).clicked() {
                            self.auto_group(ti, g, self.group_cell);
                            ui.close();
                        }
                        ui.add(egui::DragValue::new(&mut self.group_cell).range(0.5..=100.0).speed(0.5).suffix(" m"));
                    });
                } else if ui.button(crate::trf!("by {}", crate::i18n::tr(g.label()))).clicked() {
                    self.auto_group(ti, g, self.group_cell);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(crate::i18n::tr("Remove all groups")).clicked() {
                let all: Vec<usize> = (0..self.clash.tests[ti].results.len()).collect();
                self.ungroup(ti, &all);
                ui.close();
            }
            ui.separator();
            if ui.button(crate::i18n::tr("Expand all")).clicked() {
                self.open_groups = self.group_names(ti).into_iter().collect();
                ui.close();
            }
            if ui.button(crate::i18n::tr("Collapse all")).clicked() {
                self.open_groups.clear();
                ui.close();
            }
        });
        ui.menu_button(crate::i18n::tr("👁 View ⏷"), |ui| {
            ui.label(RichText::new(crate::i18n::tr("Other elements")).small().weak());
            let before = (self.clash.others, self.clash.highlight_all);
            for o in [Others::Dim, Others::Hide, Others::Normal] {
                ui.selectable_value(&mut self.clash.others, o, crate::i18n::tr(o.label()));
            }
            ui.checkbox(&mut self.clash.highlight_all, crate::i18n::tr("Highlight all clashes")).on_hover_text(crate::i18n::tr("Colour the items of every open clash (A light red, B light green)"));
            ui.checkbox(&mut self.clash.auto_zoom, crate::i18n::tr("Auto-zoom"));
            let mut prefs = self.settings.clash_ui.clone();
            ui.checkbox(&mut prefs.animate, crate::i18n::tr("Animate")).on_hover_text(crate::i18n::tr("The camera flies smoothly to each clash (Animate transitions)"));
            ui.checkbox(&mut prefs.items_panel, crate::i18n::tr("Items")).on_hover_text(crate::i18n::tr("Show Item 1 / Item 2 with their properties under the results"));
            ui.menu_button(crate::i18n::tr("🎨 Colours ⏷"), |ui| {
                ui.label(RichText::new(crate::i18n::tr("Highlight colours of the current clash")).small().weak());
                for (lbl, col) in [("Item 1 (A)", &mut prefs.col_a), ("Item 2 (B)", &mut prefs.col_b)] {
                    ui.horizontal(|ui| {
                        let mut c = Color32::from_rgb(col[0], col[1], col[2]);
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            *col = [c.r(), c.g(), c.b()];
                        }
                        ui.label(crate::i18n::tr(lbl));
                    });
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Dim other: opacity"));
                    let mut pct = (prefs.dim_alpha as f32 / 255.0 * 100.0).round() as i32;
                    if ui.add(egui::Slider::new(&mut pct, 3..=80).suffix("%")).on_hover_text(crate::i18n::tr("How visible the other elements stay when Display = Dim other (lower = more transparent)")).changed() {
                        prefs.dim_alpha = (pct as f32 / 100.0 * 255.0).round() as u8;
                    }
                });
                ui.separator();
                ui.label(RichText::new(crate::i18n::tr("Coordination objects and space checks")).small().weak());
                zone_colors_ui(ui, &mut prefs);
                ui.separator();
                if ui.button(crate::i18n::tr("↺ Default colours")).clicked() {
                    prefs.zone_col = crate::theme::zone_colors_default();
                    prefs.zone_on = crate::theme::zone_on_default();
                    prefs.col_a = crate::theme::clash_col_a();
                    prefs.col_b = crate::theme::clash_col_b();
                    prefs.dim_alpha = crate::theme::dim_alpha_default();
                }
            });
            if prefs != self.settings.clash_ui {
                let look = |p: &crate::theme::ClashUiPrefs| (p.col_a, p.col_b, p.dim_alpha, p.zone_col, p.zone_on);
                let recolor = look(&prefs) != look(&self.settings.clash_ui);
                self.settings.clash_ui = prefs;
                self.settings.save();
                if recolor {
                    self.colors_dirty = true;
                }
            }
            if before != (self.clash.others, self.clash.highlight_all) {
                self.colors_dirty = true;
            }
            ui.separator();
            ui.label(crate::i18n::tr("Filter by selection:")).on_hover_text(crate::i18n::tr("Show only clashes involving the elements selected in the model / tree"));
            for (m, lbl, tip) in [
                (0, "None", "Show all clashes"),
                (1, "Inclusive", "Clashes involving at least one selected item"),
                (2, "Exclusive", "Clashes involving ALL the selected items"),
            ] {
                if ui.selectable_value(&mut self.clash.filter_sel, m, crate::i18n::tr(lbl)).on_hover_text(crate::i18n::tr(tip)).clicked() {
                    self.colors_dirty = true;
                }
            }
        });
        ui.separator();
        if ui.button(crate::i18n::tr("Show all clashes")).on_hover_text(crate::i18n::tr("Select every open clash in the list and show only them")).clicked() {
            let idx: Vec<usize> = self.clash.tests[ti].results.iter().enumerate().filter(|(_, r)| r.status != ClashStatus::Resolved && self.clash.filter.is_none_or(|f| r.status == f)).map(|(i, _)| i).collect();
            self.sel_results = idx.iter().copied().collect();
            self.clash.others = Others::Hide;
            self.apply(Action::FocusClashes(ti, idx));
        }
        if ui.button(crate::i18n::tr("⚑ Issue")).on_hover_text(crate::i18n::tr("Create an issue from this clash (camera + the two elements + position). It appears in Viewpoints and as a flag on the Clash Map")).clicked() {
            self.clash_issue(false);
        }
        if ui.button("SwitchBack").on_hover_text(crate::i18n::tr("Send this clash back to Revit / Navisworks: camera + the two elements, as a ManageBIM issue viewpoint")).clicked() {
            self.switchback();
        }
        ui.separator();
        self.clash_excel_menu(ui, ti);
    }

    pub(super) fn clash_table(&mut self, ui: &mut egui::Ui, ti: usize) {
        #[derive(Clone)]
        enum Row {
            Group(String, Vec<usize>),
            Item(usize, bool),
        }
        let filter = self.clash.filter;
        let sel_mode = self.clash.filter_sel;
        let picked: std::collections::BTreeSet<ElemId> = self.selected.iter().copied().collect();
        let res_len = self.clash.tests[ti].results.len();
        // the location: grids + level (C-4 / Level 2) when there are grids, otherwise the level of element A
        let grids = self.scene_grids();
        let use_grid = !grids.grids.is_empty();
        let labels: Vec<(String, String, String)> = (0..res_len)
            .map(|i| {
                let r = &self.clash.tests[ti].results[i];
                let la = self.elem(r.a).map(|(m, e)| format!("{} [{}]", e.name, m.name)).unwrap_or_default();
                let lb = if r.b_is_scan { "Point cloud (scan)".to_string() } else { self.elem(r.b).map(|(m, e)| format!("{} [{}]", e.name, m.name)).unwrap_or_default() };
                let lv = if use_grid { crate::app::grid_location_in(&grids, glam::Vec3::from(r.point)) } else { self.elem(r.a).map(|(_, e)| e.storey.clone()).unwrap_or_default() };
                (la, lb, lv)
            })
            .collect();
        let find = ui.data(|d| d.get_temp::<String>(clash_find_id())).unwrap_or_default().trim().to_lowercase();
        let pass = |i: usize, r: &ClashResult| {
            if !find.is_empty() && ![&r.name, &r.group, &r.assigned, &r.comment, &labels[i].0, &labels[i].1, &labels[i].2].iter().any(|t| t.to_lowercase().contains(&find)) {
                return false;
            }
            if filter.is_some_and(|f| r.status != f) {
                return false;
            }
            match sel_mode {
                1 => !picked.is_empty() && (picked.contains(&r.a) || picked.contains(&r.b)),
                2 => !picked.is_empty() && picked.contains(&r.a) && picked.contains(&r.b),
                _ => true,
            }
        };
        // ---- the order: by the column chosen in the header (click on the header), otherwise the test order
        let (sort_col, sort_asc) = (self.settings.clash_ui.sort_col, self.settings.clash_ui.sort_asc);
        let mut order: Vec<usize> = (0..res_len).collect();
        if let Some(c) = sort_col {
            let results = &self.clash.tests[ti].results;
            // "Clash12" -> ("Clash", 12): Clash2 before Clash10
            let nat = |s: &str| {
                let p = s.trim_end_matches(|ch: char| ch.is_ascii_digit());
                (p.to_lowercase(), s[p.len()..].parse::<u64>().unwrap_or(0))
            };
            let st_ix = |s: ClashStatus| ClashStatus::ALL.iter().position(|x| *x == s).unwrap_or(0);
            order.sort_by(|&x, &y| {
                let (a, b) = (&results[x], &results[y]);
                let o = match c {
                    0 => nat(&a.name).cmp(&nat(&b.name)),
                    1 => st_ix(a.status).cmp(&st_ix(b.status)),
                    2 => a.dist.total_cmp(&b.dist),
                    3 => labels[x].0.to_lowercase().cmp(&labels[y].0.to_lowercase()),
                    4 => labels[x].1.to_lowercase().cmp(&labels[y].1.to_lowercase()),
                    5 => labels[x].2.cmp(&labels[y].2),
                    6 => a.found.cmp(&b.found),
                    7 => a.assigned.to_lowercase().cmp(&b.assigned.to_lowercase()),
                    _ => a.comment.to_lowercase().cmp(&b.comment.to_lowercase()),
                };
                let o = if sort_asc { o } else { o.reverse() };
                o.then(x.cmp(&y))
            });
        }
        // ---- displayed rows: groups (at the position of the first member) + ungrouped results
        let mut rows: Vec<Row> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        {
            let results = &self.clash.tests[ti].results;
            for &i in &order {
                let r = &results[i];
                if r.group.is_empty() {
                    if pass(i, r) {
                        rows.push(Row::Item(i, false));
                    }
                } else if seen.insert(r.group.clone()) {
                    let members: Vec<usize> = order.iter().copied().filter(|&k| results[k].group == r.group && pass(k, &results[k])).collect();
                    if !members.is_empty() {
                        rows.push(Row::Group(r.group.clone(), members.clone()));
                        if self.open_groups.contains(&r.group) {
                            rows.extend(members.into_iter().map(|k| Row::Item(k, true)));
                        }
                    }
                }
            }
        }
        if rows.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("No results. Choose Selection A / B in the Select tab and press “Run Test” (or Update All). Click a result to view it in 3D; Ctrl / Shift + click selects several.")).weak());
            return;
        }
        let items: Vec<usize> = rows.iter().filter_map(|r| if let Row::Item(i, _) = r { Some(*i) } else { None }).collect();
        // ---- Page Up / Down
        let (pu, pd) = ui.input(|i| (i.key_pressed(Key::PageUp), i.key_pressed(Key::PageDown)));
        if (pu || pd) && !items.is_empty() {
            let pos = self.cur_result.and_then(|c| items.iter().position(|r| *r == c));
            let next = match (pos, pd) {
                (None, _) => 0,
                (Some(p), true) => (p + 1).min(items.len() - 1),
                (Some(p), false) => p.saturating_sub(1),
            };
            self.sel_results = [items[next]].into_iter().collect();
            self.apply(Action::FocusClash(ti, items[next]));
        }
        let group_status: HashMap<String, ClashStatus> = rows
            .iter()
            .filter_map(|r| if let Row::Group(n, m) = r { Some((n.clone(), self.group_status(ti, m))) } else { None })
            .collect();
        let pal = self.pal();
        let sel = self.sel_results.clone();
        let open_groups = self.open_groups.clone();
        let mods = ui.input(|i| i.modifiers);
        let mut clicked: Option<Row> = None;
        let mut like_this: Option<(usize, u8)> = None;
        let mut set_status: Option<(usize, ClashStatus)> = None;
        let mut toggle: Option<String> = None;
        let mut rename: Option<(String, String)> = None;
        let (sty, stol, ssev) = (self.clash.tests[ti].ty, self.clash.tests[ti].tol_mm, self.clash.tests[ti].sev_mm);
        let sev_of = |d: f32| crate::app::severity_of(sty, stol, ssev, d);
        let mut sort_click: Option<u8> = None;
        // the Item 1 / Item 2 panel takes the bottom part when there is a current result
        let show_items = self.settings.clash_ui.items_panel && self.cur_result.is_some_and(|c| c < res_len);
        let avail = ui.available_height();
        let items_h = if show_items { (avail * 0.42).clamp(140.0, 260.0) } else { 0.0 };
        // computed before the mutable borrow of `test`: a hover on the name explains
        // where the clash came from without adding a wide column to the table
        let provenance: Vec<Option<String>> = (0..res_len)
            .map(|i| self.clash_provenance(ti, i).map(|p| p.to_string()))
            .collect();
        let test = &mut self.clash.tests[ti];
        let mh = (avail - 30.0 - items_h - if show_items { 14.0 } else { 0.0 }).max(60.0);
        // the name and the two items share what the other columns leave, so Comment stays in view
        let free = ui.available_width() - 750.0;
        let (name_w, item_w) = ((free * 0.3).clamp(90.0, 230.0), (free * 0.35).clamp(90.0, 200.0));
        TableBuilder::new(ui)
            .max_scroll_height(mh)
            .auto_shrink([false, true])
            .striped(true)
            .resizable(true)
            .sense(Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(name_w).clip(true))
            .column(Column::exact(92.0))
            .column(Column::exact(86.0))
            .column(Column::initial(item_w).clip(true))
            .column(Column::initial(item_w).clip(true))
            .column(Column::initial(90.0).clip(true))
            .column(Column::initial(132.0).clip(true))
            .column(Column::initial(90.0))
            .column(Column::remainder().at_least(120.0))
            .header(20.0, |mut h| {
                for (ci, n) in ["Name", "Status", "Distance", "Item A", "Item B", if use_grid { "Location" } else { "Level" }, "Found", "Assigned to", "Comment"].into_iter().enumerate() {
                    h.col(|ui| {
                        let arrow = match sort_col {
                            Some(c) if c as usize == ci => if sort_asc { " ▲" } else { " ▼" },
                            _ => "",
                        };
                        let r = ui.add(egui::Label::new(RichText::new(format!("{}{arrow}", crate::i18n::tr(n))).strong()).sense(Sense::click()));
                        if r.on_hover_text(crate::i18n::tr("Click to sort (again = reverse, third time = test order)")).clicked() {
                            sort_click = Some(ci as u8);
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(22.0, rows.len(), |mut row| {
                    let k = row.index();
                    match rows[k].clone() {
                        Row::Group(name, members) => {
                            row.set_selected(members.iter().all(|m| sel.contains(m)));
                            let open = open_groups.contains(&name);
                            row.col(|ui| {
                                if ui.add(egui::Button::new(if open { "⏷" } else { "⏵" }).small().frame(false)).clicked() {
                                    toggle = Some(name.clone());
                                }
                                ui.label("📁");
                                let id = egui::Id::unique(("gname", ti, name.clone()));
                                let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.clone());
                                let edit = super::table::cell_edit(ui, &mut buf);
                                let resp = ui.add(edit);
                                if resp.has_focus() {
                                    ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                                }
                                if resp.lost_focus() {
                                    if !buf.trim().is_empty() && buf.trim() != name {
                                        rename = Some((name.clone(), buf.trim().to_string()));
                                    }
                                    ui.data_mut(|d| d.remove::<String>(id));
                                }
                            });
                            row.col(|ui| {
                                let gs = group_status[&name];
                                let mut st = gs;
                                status_combo(ui, ("gst", ti, name.clone()), &mut st);
                                if st != gs {
                                    for m in &members {
                                        crate::app::clash_logic::apply_status(&mut test.results[*m], st);
                                    }
                                }
                            });
                            row.col(|ui| {
                                let d = members.iter().map(|m| test.results[*m].dist).fold(f32::INFINITY, f32::min);
                                // the deepest clash of the group, in mm like the rows below it
                                let sv = sev_of(d);
                                ui.label(RichText::new("●").color(c32(sv.color()))).on_hover_text(crate::i18n::tr(sv.label()));
                                ui.label(format!("{:.0} mm", d * 1000.0));
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(crate::trf!("{} clashes", members.len())).strong());
                            });
                            row.col(|_| {});
                            row.col(|ui| {
                                let l0 = &labels[members[0]].2;
                                let same = members.iter().all(|m| &labels[*m].2 == l0);
                                ui.label(if same { l0.clone() } else { crate::i18n::tr("Mixed").into() });
                            });
                            row.col(|_| {});
                            row.col(|ui| {
                                let mut a = test.results[members[0]].assigned.clone();
                                let edit = super::table::cell_edit(ui, &mut a);
                                if ui.add(edit).changed() {
                                    for m in &members {
                                        test.results[*m].assigned = a.clone();
                                    }
                                }
                            });
                            row.col(|ui| {
                                let mut c = test.results[members[0]].comment.clone();
                                let edit = super::table::cell_edit(ui, &mut c).hint_text(crate::i18n::tr("comment for the whole group"));
                                if ui.add(edit).changed() {
                                    for m in &members {
                                        test.results[*m].comment = c.clone();
                                    }
                                }
                            });
                            if row.response().clicked() {
                                clicked = Some(Row::Group(name, members));
                            }
                        }
                        Row::Item(i, indent) => {
                            row.set_selected(sel.contains(&i));
                            let r = &mut test.results[i];
                            row.col(|ui| {
                                if indent {
                                    ui.add_space(22.0);
                                }
                                let name = ui.label(&r.name);
                                if let Some(Some(p)) = provenance.get(i) { name.on_hover_text(p); }
                                if !r.photos.is_empty() {
                                    // site photos (web viewer notes): shown large under the table when the clash is selected
                                    ui.label(crate::theme::icon_job(egui_phosphor::regular::CAMERA, &r.photos.len().to_string(), 12.5, accent())).on_hover_ui(|ui| {
                                        for p in &r.photos {
                                            super::site_photo(ui, p, 320.0);
                                        }
                                    });
                                }
                            });
                            row.col(|ui| {
                                let mut st = r.status;
                                status_combo(ui, ("st", i), &mut st).on_hover_text(crate::trf!("Approved: {} {}\nResolved: {} {}", r.approved_by, r.approved_at, r.resolved_by, r.resolved_at));
                                if st != r.status {
                                    crate::app::clash_logic::apply_status(r, st);
                                }
                            });
                            row.col(|ui| {
                                let sv = sev_of(r.dist);
                                let c = sv.color();
                                ui.label(RichText::new("●").color(Color32::from_rgb(c[0], c[1], c[2]))).on_hover_text(crate::i18n::tr(sv.label()));
                                ui.label(format!("{:.0} mm", r.dist * 1000.0)).on_hover_text(format!("{} - {}", crate::i18n::tr(sv.label()), if r.dist < 0.0 { crate::trf!("penetration {:.0} mm", -r.dist * 1000.0) } else { crate::trf!("gap {:.0} mm", r.dist * 1000.0) }));
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&labels[i].0).color(pal.elem_a));
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&labels[i].1).color(pal.elem_b));
                            });
                            row.col(|ui| {
                                ui.label(&labels[i].2);
                            });
                            row.col(|ui| {
                                ui.label(RichText::new(&r.found).small());
                            });
                            row.col(|ui| {
                                let edit = super::table::cell_edit(ui, &mut r.assigned);
                                ui.add(edit);
                            });
                            row.col(|ui| {
                                let edit = super::table::cell_edit(ui, &mut r.comment);
                                ui.add(edit);
                            });
                            let rr = row.response();
                            if rr.clicked() {
                                clicked = Some(Row::Item(i, indent));
                            }
                            rr.context_menu(|ui| {
                                let n = if sel.contains(&i) { sel.len() } else { 1 };
                                ui.menu_button(if n > 1 { crate::trf!("Status of the {n} selected") } else { crate::i18n::tr("Status").to_string() }, |ui| {
                                    for s in ClashStatus::ALL {
                                        if ui.button(RichText::new(crate::i18n::tr(s.label())).color(status_ink(ui, s))).clicked() {
                                            set_status = Some((i, s));
                                            ui.close();
                                        }
                                    }
                                });
                                ui.separator();
                                for (which, label) in [(0u8, "Ignore everything like Item A…"), (1, "Ignore everything like Item B…"), (2, "Ignore everything like both…")] {
                                    if ui.button(crate::i18n::tr(label)).on_hover_text(crate::i18n::tr("Opens Smart set with these items selected: tick what they share (type, system, level…) and save it as an exclusion of this test")).clicked() {
                                        like_this = Some((i, which));
                                        ui.close();
                                    }
                                }
                            });
                        }
                    }
                });
            });
        if let Some((i, st)) = set_status {
            let ids = if sel.contains(&i) { sel } else { [i].into_iter().collect() };
            for k in ids {
                if let Some(r) = self.clash.tests[ti].results.get_mut(k) {
                    crate::app::clash_logic::apply_status(r, st);
                }
            }
            self.colors_dirty = true;
        }
        if let Some((i, which)) = like_this {
            if let Some(r) = self.clash.tests[ti].results.get(i) {
                let ids: Vec<ElemId> = match which {
                    0 => vec![r.a],
                    1 => vec![r.b],
                    _ => vec![r.a, r.b],
                };
                self.selected = ids.into_iter().collect();
                self.colors_dirty = true;
                self.smart.choices.clear();
                self.smart.query.clear();
                self.smart.name_edited = false;
                self.smart.target_test = Some(ti);
                self.smart.open = true;
            }
        }
        if let Some(g) = toggle {
            if !self.open_groups.remove(&g) {
                self.open_groups.insert(g);
            }
        }
        if let Some((old, new)) = rename {
            for r in self.clash.tests[ti].results.iter_mut() {
                if r.group == old {
                    r.group = new.clone();
                }
            }
            if self.open_groups.remove(&old) {
                self.open_groups.insert(new);
            }
        }
        match clicked {
            Some(Row::Item(i, _)) => {
                if mods.shift {
                    if let (Some(a), Some(b)) = (self.cur_result.and_then(|c| items.iter().position(|x| *x == c)), items.iter().position(|x| *x == i)) {
                        let (lo, hi) = (a.min(b), a.max(b));
                        if !mods.command {
                            self.sel_results.clear();
                        }
                        self.sel_results.extend(items[lo..=hi].iter().copied());
                    } else {
                        self.sel_results = [i].into_iter().collect();
                    }
                } else if mods.command {
                    if !self.sel_results.remove(&i) {
                        self.sel_results.insert(i);
                    }
                } else {
                    self.sel_results = [i].into_iter().collect();
                }
                let v: Vec<usize> = self.sel_results.iter().copied().collect();
                if v.is_empty() {
                    self.clash.focus = None;
                    self.colors_dirty = true;
                } else {
                    let keep = self.cur_result;
                    self.apply(Action::FocusClashes(ti, v));
                    if mods.shift {
                        self.cur_result = keep;
                    } else {
                        self.cur_result = Some(i);
                    }
                }
            }
            Some(Row::Group(_, members)) => {
                if !mods.command {
                    self.sel_results.clear();
                }
                self.sel_results.extend(members.iter().copied());
                let v: Vec<usize> = self.sel_results.iter().copied().collect();
                self.apply(Action::FocusClashes(ti, v));
            }
            None => {}
        }
        // click on the header: ascending -> descending -> the test order
        if let Some(c) = sort_click {
            let p = &mut self.settings.clash_ui;
            match p.sort_col {
                Some(x) if x == c && p.sort_asc => p.sort_asc = false,
                Some(x) if x == c => p.sort_col = None,
                _ => {
                    p.sort_col = Some(c);
                    p.sort_asc = true;
                }
            }
            self.settings.save();
        }
        if show_items {
            if let Some(i) = self.cur_result {
                ui.separator();
                self.clash_items_panel(ui, ti, i);
            }
        }
    }

    /// Item 1 / Item 2 (like in Navisworks): the data and properties of the two elements of the
    /// current result, with Select / Zoom / Hide and the saved viewpoint of the result.
    fn clash_items_panel(&mut self, ui: &mut egui::Ui, ti: usize, i: usize) {
        let Some(r) = self.clash.tests.get(ti).and_then(|t| t.results.get(i)).cloned() else { return };
        let mut act: Option<Action> = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new(&r.name).strong());
            ui.label(RichText::new(crate::i18n::tr(r.status.label())).color(status_ink(ui, r.status)));
            ui.label(RichText::new(if r.dist < 0.0 { crate::trf!("penetration {}", fmt_len(-r.dist as f64)) } else { crate::trf!("gap {}", fmt_len(r.dist as f64)) }).weak());
            ui.separator();
            let cam = self.cam_anim.map(|(_, to, _)| to).unwrap_or(self.cam);
            if ui.button(if r.view.is_some() { crate::i18n::tr("📷 Update viewpoint") } else { crate::i18n::tr("📷 Save viewpoint") }).on_hover_text(crate::i18n::tr("Save the current camera on this clash: selecting it again (and the BCF / Navisworks export) uses this view")).clicked() {
                if let Some(x) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(i)) {
                    x.view = Some(cam);
                }
                self.toast(format!("Viewpoint saved on {}.", r.name));
            }
            if r.view.is_some() {
                ui.label(RichText::new(crate::i18n::tr("● saved view")).small().color(crate::theme::status_ok()));
                if ui.small_button("✖").on_hover_text(crate::i18n::tr("Forget the saved viewpoint (use auto-zoom again)")).clicked() {
                    if let Some(x) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(i)) {
                        x.view = None;
                    }
                }
            }
            if !r.approved_by.is_empty() {
                ui.label(RichText::new(crate::trf!("Approved: {} {}", r.approved_by, r.approved_at)).small().weak());
            }
            if !r.resolved_by.is_empty() {
                ui.label(RichText::new(crate::trf!("Resolved: {} {}", r.resolved_by, r.resolved_at)).small().weak());
            }
        });
        if let Some(p) = self.clash_provenance(ti, i) {
            ui.label(RichText::new(p.to_string()).small().weak())
                .on_hover_text(format!("{}\n{}\nA: {} / {}\nB: {} / {}", p.test, p.rule, p.model_a, p.guid_a, p.model_b, p.guid_b));
        }
        site_photos_strip(ui, &r.photos, ("clash_photos", ti, i));
        let (ca, cb) = crate::theme::effective_clash_colors(&self.settings);
        let items = [("Item 1", r.a, ca, false), ("Item 2", r.b, cb, r.b_is_scan)];
        ui.columns(2, |cols| {
            for (k, (title, id, col, scan)) in items.into_iter().enumerate() {
                let ui = &mut cols[k];
                ui.horizontal(|ui| {
                    ui.label(RichText::new("■").color(Color32::from_rgb(col[0], col[1], col[2])));
                    ui.label(RichText::new(crate::i18n::tr(title)).strong());
                    if scan {
                        return;
                    }
                    if ui.small_button(crate::i18n::tr("Select")).on_hover_text(crate::i18n::tr("Select only this item")).clicked() {
                        act = Some(Action::Select(vec![id], false));
                    }
                    if ui.small_button(crate::i18n::tr("Zoom")).on_hover_text(crate::i18n::tr("Zoom to this item")).clicked() {
                        act = Some(Action::Focus(vec![id]));
                    }
                    if ui.small_button(crate::i18n::tr("Hide")).on_hover_text(crate::i18n::tr("Hide this item (to see what is behind it)")).clicked() {
                        act = Some(Action::Hide(vec![id]));
                    }
                });
                if scan {
                    ui.label(RichText::new(crate::i18n::tr("Point cloud (scan)")).weak());
                    continue;
                }
                let Some((m, e)) = self.elem(id) else {
                    ui.label(RichText::new(crate::i18n::tr("Element not loaded")).weak());
                    continue;
                };
                egui::ScrollArea::vertical().id_salt(("clash_item", k)).max_height(ui.available_height().max(80.0)).auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new(("clash_item_grid", k)).num_columns(2).striped(true).spacing([10.0, 2.0]).show(ui, |ui| {
                        for (n, v) in [("Name", e.name.as_str()), ("Model", m.name.as_str()), ("Type", e.ifc_type.as_str()), ("Level", e.storey.as_str()), ("GUID", e.guid.as_str())] {
                            ui.label(RichText::new(crate::i18n::tr(n)).small().weak());
                            ui.label(RichText::new(v).small());
                            ui.end_row();
                        }
                        let mut last_group = "";
                        for p in &e.props {
                            if p.value.trim().is_empty() {
                                continue;
                            }
                            if &*p.group != last_group {
                                last_group = &p.group;
                                ui.label(RichText::new(&*p.group).small().strong().color(accent()));
                                ui.label("");
                                ui.end_row();
                            }
                            ui.label(RichText::new(&*p.name).small().weak());
                            ui.label(RichText::new(&*p.value).small());
                            ui.end_row();
                        }
                    });
                });
            }
        });
        if let Some(a) = act {
            self.apply(a);
        }
    }

    // ------------------------------------------------------------------ TimeLiner
    pub(super) fn attach_selection(&mut self) {
        let Some(t) = self.cur_task else {
            self.error("Select a task in TimeLiner first.");
            return;
        };
        let sel: Vec<ElemId> = self.selected.iter().copied().collect();
        if let Some(task) = self.tasks.get_mut(t) {
            let mut s: HashSet<ElemId> = task.elems.iter().copied().collect();
            s.extend(sel);
            task.elems = s.into_iter().collect();
            task.elems.sort();
            let n = task.elems.len();
            self.invalidate_sim();
            self.toast(format!("The task now has {n} attached elements."));
        }
    }
}

/// The site photos of a clash (web viewer notes) as a row of thumbnails; hover one to see it large.
fn site_photos_strip(ui: &mut egui::Ui, photos: &[String], id: impl std::hash::Hash + std::fmt::Debug) {
    if photos.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(crate::theme::icon_job(egui_phosphor::regular::CAMERA, &crate::trf!("Site photos ({})", photos.len()), 13.0, ui.visuals().text_color()));
    egui::ScrollArea::horizontal().id_salt(id).max_height(132.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            for p in photos {
                super::site_photo(ui, p, 120.0);
            }
        });
    });
    ui.add_space(4.0);
}
