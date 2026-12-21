//! Small dialogs and notifications of the main window: layers, report step, clash focus, welcome, exit, toasts.

use super::*;

impl App {
    /// Layer selection dialog for DWG/DXF import
    pub(super) fn drawing_layer_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_drawing_layer_dialog {
            return;
        }
        let mut open = true;
        let mut selected: std::collections::HashSet<String> = self
            .pending_drawing_layers
            .take()
            .unwrap_or_default()
            .into_iter()
            .collect();
        let available = std::mem::take(&mut self.pending_drawing_available_layers);
        egui::Window::new("📐 Select layers to import")
            .open(&mut open)
            .default_size([400.0, 500.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Drawing: {}",
                        self.pending_drawing_path.as_deref().unwrap_or("")
                    ))
                    .strong(),
                );
                ui.label("Choose which layers to import (uncheck to skip).");
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(350.0)
                    .show(ui, |ui| {
                        // Select All / None
                        ui.horizontal(|ui| {
                            if ui.button("All").clicked() {
                                selected = available.iter().cloned().collect();
                            }
                            if ui.button("None").clicked() {
                                selected.clear();
                            }
                        });
                        ui.separator();
                        for layer in &available {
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
                ui.horizontal(|ui| {
                    if ui.button("Import").clicked() {
                        self.pending_drawing_layers = Some(selected.into_iter().collect());
                        self.show_drawing_layer_dialog = false;
                        // trigger the actual load with the chosen layer filter
                        if let Some(path) = self.pending_drawing_path.take() {
                            self.open_path(&path, true);
                        }
                        self.pending_drawing_available_layers.clear();
                    }
                    if ui.button("Cancel").clicked() {
                        self.show_drawing_layer_dialog = false;
                        self.pending_drawing_path = None;
                        self.pending_drawing_available_layers.clear();
                    }
                });
            });
        if !open {
            self.show_drawing_layer_dialog = false;
            self.pending_drawing_path = None;
            self.pending_drawing_available_layers.clear();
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
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                }
            }
            _ => {
                let shot = ctx.input(|i| {
                    i.raw.events.iter().find_map(|e| match e {
                        egui::Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    })
                });
                // the screenshot may never come (minimized window / driver): we do not wait forever
                if shot.is_none() {
                    let Some(j) = self.report_job.as_mut() else {
                        return;
                    };
                    j.shot_wait = j.shot_wait.saturating_add(1);
                    if j.shot_wait == 90 {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                    }
                    if j.shot_wait > 240 {
                        self.error("Viewpoint report stopped: the window did not return a screenshot (is it minimized?). The pages made so far are saved.");
                        self.finish_report();
                    }
                }
                if let Some(img) = shot.filter(|im| im.size[0] > 0 && im.size[1] > 0) {
                    if let Some(j) = self.report_job.as_mut() {
                        j.shot_wait = 0;
                    }
                    let ppp = ctx.pixels_per_point();
                    let [x, y, w, h] = self.vp_rect;
                    let (iw, ih) = (img.size[0] as i64, img.size[1] as i64);
                    let x0 = ((x * ppp).round() as i64).clamp(0, iw - 1);
                    let y0 = ((y * ppp).round() as i64).clamp(0, ih - 1);
                    let x1 = (((x + w) * ppp).round() as i64).clamp(x0 + 1, iw);
                    let y1 = (((y + h) * ppp).round() as i64).clamp(y0 + 1, ih);
                    let (cw, ch) = ((x1 - x0) as u32, (y1 - y0) as u32);
                    let mut rgb = Vec::with_capacity((cw * ch * 3) as usize);
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            let c = img.pixels[(yy * iw + xx) as usize];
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
        let screen = ctx.screen_rect();
        let m = 18.0_f32;
        let size = EV::new(
            (screen.width() - 2.0 * m).max(700.0),
            (screen.height() - 2.0 * m).max(500.0),
        );
        let mut open = true;
        egui::Window::new(
            RichText::new("⚠ Clash Detective — Focus mode")
                .strong()
                .color(accent()),
        )
        .id(egui::Id::new("clash_focus_window"))
        .open(&mut open)
        .default_pos(screen.min + EV::new(m, m))
        .fixed_size(size)
        .movable(false)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Focus mode · press Esc to return to the model")
                        .weak()
                        .small(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("✖ Exit focus").clicked() {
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

    /// Welcome dialog on first run - shows key shortcuts.
    pub(super) fn show_welcome_dialog(&mut self, ctx: &egui::Context) {
        let mut open = self.settings.first_run;
        // "Got it" / "Open Settings" close the dialog: they must win over the window's own `open` flag
        // (it was a copy taken before the click and put `first_run` back to true, so Got it did nothing)
        let mut dismissed = false;
        let mut open_settings = false;
        egui::Window::new(crate::i18n::tr("Welcome to ManageBIM"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(500.0);
                ui.vertical_centered(|ui| {
                    // the window title already says welcome: the first line says what the program is
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(crate::i18n::tr(
                            "A native BIM viewer for IFC, DWG, NWD, Revit and Navisworks models.",
                        ))
                        .size(15.0),
                    );
                    ui.add_space(16.0);

                    // Key shortcuts
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(crate::i18n::tr("Essential shortcuts"))
                                    .size(14.0)
                                    .strong(),
                            );
                            ui.add_space(8.0);

                            let shortcuts = [
                                (
                                    "Ctrl+K",
                                    crate::i18n::tr("Command Palette — search any command"),
                                ),
                                ("Ctrl+O", crate::i18n::tr("Open Model")),
                                ("Ctrl+S", crate::i18n::tr("Save Project")),
                                (
                                    "Ctrl+Z / Y",
                                    crate::i18n::tr("Undo / Redo (view and coordination edits)"),
                                ),
                                ("F1", crate::i18n::tr("All keyboard shortcuts")),
                                (
                                    "F5 / Ctrl+F5",
                                    crate::i18n::tr("Refresh / Reload all models"),
                                ),
                                ("Ctrl+F", crate::i18n::tr("Find Items")),
                                (
                                    "Alt+1..4",
                                    crate::i18n::tr(
                                        "Focus Left / Right / Bottom / Properties panel",
                                    ),
                                ),
                                ("H / Ctrl+0", crate::i18n::tr("Home view / Fit all in view")),
                            ];

                            for (key, desc) in shortcuts {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(key)
                                            .font(FontId::monospace(12.0))
                                            .color(accent())
                                            .strong(),
                                    );
                                    ui.add_space(8.0);
                                    ui.label(desc);
                                });
                                ui.add_space(4.0);
                            }
                        });
                    });

                    ui.add_space(16.0);
                    ui.label(
                        RichText::new(crate::i18n::tr(
                            "You can change these in Settings › Keyboard shortcuts.",
                        ))
                        .weak()
                        .small(),
                    );
                    ui.add_space(16.0);

                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr("Got it")).clicked() {
                            dismissed = true;
                        }
                        if ui.button(crate::i18n::tr("Open Settings")).clicked() {
                            dismissed = true;
                            open_settings = true;
                        }
                    });
                    ui.add_space(10.0);
                });
            });
        // the X of the window, "Got it" and "Open Settings" all end the first-run dialog, once and for good
        if dismissed || !open {
            self.settings.first_run = false;
            self.settings.save();
        }
        if open_settings {
            self.settings_open = true;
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
            .id(egui::Id::new("exit_ask"))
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
        self.toasts.retain(|t| t.1.elapsed().as_secs_f32() < 6.0);
        if self.toasts.is_empty() {
            return;
        }
        // 0.28: ONE visible notification (the newest; errors take priority), with a „+N" counter
        // for the others - they no longer pile up three at a time over the model; the full history is in Log (Project)
        let total = self.toasts.len();
        let shown = self.toasts.iter().rposition(|t| t.2).unwrap_or(total - 1);
        let (m, t, err) = self.toasts[shown].clone();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(Align2::RIGHT_BOTTOM, [-16.0, -40.0])
            .interactable(false)
            .show(ctx, |ui| {
                let a = (1.0 - (t.elapsed().as_secs_f32() - 5.0).max(0.0)).clamp(0.0, 1.0);
                egui::Frame::popup(ui.style())
                    .fill(if err {
                        Color32::from_rgb(110, 30, 30)
                    } else {
                        Color32::from_rgb(30, 45, 65)
                    })
                    .rounding(crate::theme::RADIUS_MD)
                    .inner_margin(egui::Margin::symmetric(12.0, 8.0))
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
                                ui.add_sized(
                                    [380.0, 0.0],
                                    egui::Label::new(RichText::new(&m).color(Color32::WHITE))
                                        .wrap(),
                                );
                                if total > 1 {
                                    ui.label(
                                        RichText::new(format!("+{} more", total - 1))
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
