//! Small dialogs and notifications of the main window: layers, report step, clash focus, welcome, exit, toasts.

use super::*;

impl App {
    /// Layer selection dialog for DWG/DXF import
    pub(super) fn drawing_layer_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_drawing_layer_dialog {
            return;
        }
        let (mut open, mut import, mut cancel) = (true, false, false);
        egui::Window::new(crate::i18n::tr("📐 Select layers to import"))
            .open(&mut open)
            .default_size([400.0, 500.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(crate::trf!(
                        "Drawing: {}",
                        self.pending_drawing_path.as_deref().unwrap_or("")
                    ))
                    .strong(),
                );
                ui.label(crate::i18n::tr("Choose which layers to import (uncheck to skip)."));
                ui.separator();
                let available = &self.pending_drawing_available_layers;
                let selected = &mut self.pending_drawing_selected;
                egui::ScrollArea::vertical()
                    .max_height(350.0)
                    .show(ui, |ui| {
                        // Select All / None
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr("All")).clicked() {
                                *selected = available.iter().cloned().collect();
                            }
                            if ui.button(crate::i18n::tr("None")).clicked() {
                                selected.clear();
                            }
                        });
                        ui.separator();
                        for layer in available {
                            let mut is_sel = selected.contains(layer);
                            if ui.checkbox(&mut is_sel, layer).changed() {
                                if is_sel {
                                    selected.insert(layer.clone());
                                } else {
                                    selected.remove(layer);
                                }
                            }
                        }
                    });
                ui.separator();
                // nothing ticked: nothing to import (a drawing without a layer table is imported whole)
                let any = !selected.is_empty() || available.is_empty();
                ui.horizontal(|ui| {
                    import = ui.add_enabled(any, egui::Button::new(crate::i18n::tr("Import"))).clicked();
                    cancel = ui.button(crate::i18n::tr("Cancel")).clicked();
                });
            });
        if import {
            self.import_drawing_layers();
        } else if cancel || !open {
            self.cancel_drawing_layers();
        }
    }

    /// A .rvt the built-in reader could not open: why, and the choice to convert it with Navisworks. One file at a time.
    pub(super) fn rvt_failed_dialog(&mut self, ctx: &egui::Context) {
        let Some(f) = self.rvt_failed.first() else { return };
        let (mut open, mut convert, mut skip) = (true, false, false);
        egui::Window::new(crate::i18n::tr("Revit file not opened"))
            .open(&mut open)
            .default_width(460.0)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new(crate::file_name(&f.path)).strong()).on_hover_text(&f.path);
                ui.label(crate::i18n::tr("The built-in Revit reader could not open this file. Export it to IFC from Revit, or send it with the ManageBIM add-in for Revit."));
                // the technical detail, as in the log
                ui.label(RichText::new(&f.reason).small().weak());
                ui.separator();
                ui.label(crate::i18n::tr("Navisworks is installed on this computer and can convert the file. It is slower and runs in the background."));
                ui.horizontal(|ui| {
                    convert = ui.button(crate::i18n::tr("Convert with Navisworks")).clicked();
                    skip = ui.button(crate::i18n::tr("Do not open")).clicked();
                });
            });
        if convert {
            self.convert_failed_rvt(0);
        } else if skip || !open {
            self.rvt_failed.remove(0);
        }
    }

    pub(super) fn report_step(&mut self, ctx: &egui::Context) {
        let Some(phase) = self.report_job.as_ref().map(|j| j.phase) else {
            return;
        };
        ctx.request_repaint();
        match phase {
            0 => {
                let i = self
                    .report_job
                    .as_ref()
                    .map(|j| j.list.get(j.idx).copied().unwrap_or(0))
                    .unwrap_or(0);
                self.restore_viewpoint(i);
                if let Some(j) = self.report_job.as_mut() {
                    j.phase = 1;
                    j.wait = 4;
                }
            }
            1 => {
                let Some(j) = self.report_job.as_mut() else {
                    return;
                };
                if j.wait > 0 {
                    j.wait -= 1;
                } else {
                    j.phase = 2;
                    ask_screenshot(ctx);
                }
            }
            _ => {
                let shot = take_screenshot();
                // the screenshot may never come (minimized window / driver): we do not wait forever
                if shot.is_none() {
                    let Some(j) = self.report_job.as_mut() else {
                        return;
                    };
                    j.shot_wait = j.shot_wait.saturating_add(1);
                    if j.shot_wait == 90 {
                        ask_screenshot(ctx);
                    }
                    if j.shot_wait > 240 {
                        self.error("Viewpoint report stopped: the window did not return a screenshot (is it minimized?). The pages made so far are saved.");
                        self.finish_report();
                    }
                }
                if let Some(img) = shot.filter(|im| im.resolution()[0] > 0 && im.resolution()[1] > 0) {
                    if let Some(j) = self.report_job.as_mut() {
                        j.shot_wait = 0;
                    }
                    let ppp = ctx.pixels_per_point();
                    let [x, y, w, h] = self.vp_rect;
                    let (iw, ih) = (img.resolution()[0] as i64, img.resolution()[1] as i64);
                    let x0 = ((x * ppp).round() as i64).clamp(0, iw - 1);
                    let y0 = ((y * ppp).round() as i64).clamp(0, ih - 1);
                    let x1 = (((x + w) * ppp).round() as i64).clamp(x0 + 1, iw);
                    let y1 = (((y + h) * ppp).round() as i64).clamp(y0 + 1, ih);
                    let (cw, ch) = ((x1 - x0) as u32, (y1 - y0) as u32);
                    let mut rgb = Vec::with_capacity((cw * ch * 3) as usize);
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            let c = img.pixels()[(yy * iw + xx) as usize];
                            rgb.extend_from_slice(&[c.r(), c.g(), c.b()]);
                        }
                    }
                    let (rgb, w2, h2) = crate::markup::downscale_rgb(&rgb, cw, ch, 1600);
                    let png = crate::markup::encode_png(&rgb, w2, h2);
                    let i = self
                        .report_job
                        .as_ref()
                        .map(|j| j.list.get(j.idx).copied().unwrap_or(0))
                        .unwrap_or(0);
                    let item = self.report_item(i, png, w2, h2);
                    let n = self.report_job.as_ref().map(|j| j.list.len()).unwrap_or(0);
                    let Some(j) = self.report_job.as_mut() else {
                        return;
                    };
                    // viewpoint deleted in the meantime: its page is skipped
                    if let Some(item) = item {
                        j.items.push(item);
                    }
                    j.idx += 1;
                    j.phase = 0;
                    if j.idx >= n {
                        self.finish_report();
                    }
                }
            }
        }
    }

    /// Clash Detective in Focus mode: a window almost as large as the screen, with room for many tests / clashes.
    pub(super) fn clash_focus_window(&mut self, ctx: &egui::Context) {
        if !self.clash.focus_mode {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.clash.focus_mode = false;
            return;
        }
        let screen = ctx.content_rect();
        let m = 18.0_f32;
        let size = EV::new(
            (screen.width() - 2.0 * m).max(700.0),
            (screen.height() - 2.0 * m).max(500.0),
        );
        let mut open = true;
        egui::Window::new(
            RichText::new(crate::i18n::tr("⚠ Clash Detective — Focus mode"))
                .strong()
                .color(accent()),
        )
        .id(egui::Id::unique("clash_focus_window"))
        .open(&mut open)
        .default_pos(screen.min + EV::new(m, m))
        .fixed_size(size)
        .movable(false)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(crate::i18n::tr("Focus mode · press Esc to return to the model"))
                        .weak()
                        .small(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::tr("✖ Exit focus")).clicked() {
                        self.clash.focus_mode = false;
                    }
                });
            });
            ui.separator();
            self.clash_ui(ui);
        });
        if !open {
            self.clash.focus_mode = false;
        }
    }

    /// Welcome dialog on first run: three steps and the language.
    pub(super) fn show_welcome_dialog(&mut self, ctx: &egui::Context) {
        use crate::i18n::tr;
        let mut open = self.settings.first_run;
        // the buttons close the dialog: they must win over the window's own `open` flag
        // (it was a copy taken before the click and put `first_run` back to true, so Got it did nothing)
        let mut dismissed = false;
        egui::Window::new(tr("Welcome to ManageBIM"))
            // the title changes with the language: the window keeps its identity
            .id(egui::Id::unique("welcome"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for (name, ro) in [("English", false), ("Română", true)] {
                        if ui.selectable_label(self.settings.romanian == ro, name).clicked() && self.settings.romanian != ro {
                            self.toggle_language();
                        }
                    }
                });
                ui.add_space(14.0);
                for (icon, title, text) in [
                    ("📂", tr("Open your models"), tr("One or more, from any discipline: IFC, Revit, Navisworks, DWG, scans.")),
                    ("👆", tr("Look around"), tr("Drag to turn the model, click an element to read about it.")),
                    ("🔍", tr("Cannot find something?"), tr("Press Ctrl+K and type what you want to do.")),
                ] {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, crate::theme::RADIUS_LG, accent().gamma_multiply(0.18));
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::theme::ph(icon), crate::theme::icon_font(22.0), accent());
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(title).size(15.0).strong());
                            ui.label(RichText::new(text).weak());
                        });
                    });
                    ui.add_space(12.0);
                }
                ui.add_space(4.0);
                // a fixed height: a right-to-left row takes all the room it is given
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 32.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let go = egui::Button::new(crate::theme::title_job(tr("Got it"), 14.0, crate::theme::on_accent())).fill(accent()).min_size(egui::vec2(96.0, 30.0));
                    if ui.add(go).clicked() {
                        dismissed = true;
                    }
                    if ui.add(egui::Button::new(tr("All keyboard shortcuts")).min_size(egui::vec2(0.0, 30.0))).clicked() {
                        dismissed = true;
                        self.keys_open = true;
                    }
                });
                ui.add_space(6.0);
            });
        // the X of the window and both buttons end the first-run dialog, once and for good
        if dismissed || !open {
            self.settings.first_run = false;
            self.settings.save();
        }
    }

    /// The question shown when the window is closed (X, Alt+F4 or File › Exit).
    pub(super) fn exit_dialog(&mut self, ctx: &egui::Context) {
        if !self.exit_ask {
            return;
        }
        let mut save = false;
        let mut close = false;
        let mut cancel = false;
        egui::Window::new(crate::i18n::tr("Close ManageBIM?"))
            .id(egui::Id::unique("exit_ask"))
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(400.0);
                ui.label(crate::i18n::tr("Do you want to close the application?"));
                ui.label(RichText::new(crate::i18n::tr("The project is saved only if you choose Save and close (autosave keeps a recovery copy).")).weak());
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let has = self.project_path.is_some() || self.bimd_path.is_some();
                    if ui.add_enabled(has && !self.still_loading(), egui::Button::new(crate::i18n::tr("💾 Save and close"))).clicked() {
                        save = true;
                    }
                    if ui.button(crate::i18n::tr("Close without saving")).clicked() {
                        close = true;
                    }
                    if ui.button(crate::i18n::tr("Cancel")).clicked() {
                        cancel = true;
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if cancel {
            self.exit_ask = false;
        }
        if save {
            close = self.save_before_leaving();
        }
        if close {
            self.exit_ask = false;
            self.exit_ok = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    pub(super) fn toasts_ui(&mut self, ctx: &egui::Context) {
        // an error stays longer: it must be read, not only noticed
        let life = |err: bool| if err { 12.0 } else { 6.0 };
        self.toasts.retain(|t| t.1.elapsed().as_secs_f32() < life(t.2));
        if self.toasts.is_empty() {
            return;
        }
        // 0.28: ONE visible notification (the newest; errors take priority), with a „+N" counter
        // for the others - they no longer pile up three at a time over the model; the full history is in Log (Project)
        let total = self.toasts.len();
        let shown = self.toasts.iter().rposition(|t| t.2).unwrap_or(total - 1);
        let (m, t, err) = self.toasts[shown].clone();
        let m = crate::i18n::tr_msg(&m);
        egui::Area::new(egui::Id::unique("toasts"))
            // above the status bar, and above the tool bar of the 3D view when it is shown
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, if self.settings.nav_bar && !self.start_screen() { -96.0 } else { -40.0 }])
            .interactable(false)
            .show(ctx, |ui| {
                let a = (1.0 - (t.elapsed().as_secs_f32() - (life(err) - 1.0)).max(0.0)).clamp(0.0, 1.0);
                egui::Frame::popup(ui.style())
                    .fill(if err {
                        Color32::from_rgb(110, 30, 30)
                    } else {
                        Color32::from_rgb(30, 45, 65)
                    })
                    .corner_radius(crate::theme::RADIUS_MD)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .multiply_with_opacity(a)
                    .show(ui, |ui| {
                        ui.set_max_width(440.0);
                        ui.horizontal_top(|ui| {
                            let (ic, col) = if err {
                                ("⚠", Color32::from_rgb(255, 170, 160))
                            } else {
                                ("✔", Color32::from_rgb(120, 220, 150))
                            };
                            ui.label(
                                RichText::new(crate::theme::ph(ic))
                                    .font(crate::theme::icon_font(15.0))
                                    .color(col),
                            );
                            ui.vertical(|ui| {
                                // the message wraps on as many lines as it needs (long paths / errors)
                                ui.set_width(380.0);
                                ui.add(egui::Label::new(RichText::new(&m).color(Color32::WHITE)).wrap());
                                if total > 1 {
                                    ui.label(
                                        RichText::new(crate::trf!("+{} more", total - 1))
                                            .small()
                                            .color(Color32::from_rgb(190, 215, 255)),
                                    );
                                }
                            });
                        });
                    });
            });
    }
}
