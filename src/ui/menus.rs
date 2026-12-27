//! The application bar, the File menu, the quick light and the status bar.

use super::*;
use crate::layout::WorkMode;

impl App {
    /// One row of the File menu: a vector icon, the label and the shortcut at the right. `text` is the (translated)
    /// label as it was in the old menu: "📂 Open Model…  (Ctrl+O)" -> icon + "Open Model…" + "Ctrl+O". A long
    /// parenthetical ("(project + models in one file)") is not a shortcut: it moves to the tooltip.
    pub(super) fn menu_row(ui: &mut egui::Ui, text: &str) -> egui::Response {
        let t = text.trim();
        let (icon, rest) = match t.split_once(' ') {
            Some((i, r))
                if !i
                    .chars()
                    .next()
                    .map(|c| c.is_alphanumeric())
                    .unwrap_or(true) =>
            {
                (crate::theme::ph(i), r.trim())
            }
            _ => ("", t),
        };
        let (label, shortcut) = match rest.rsplit_once("  (") {
            Some((l, sc)) if sc.ends_with(')') && sc.len() <= 9 => {
                (l.trim(), sc.trim_end_matches(')'))
            }
            Some((l, _)) => (l.trim(), ""),
            None => (rest, ""),
        };
        let w = ui.available_width().max(224.0);
        let (rect, resp) = ui.allocate_exact_size(EV::new(w, 25.0), egui::Sense::click());
        if ui.is_rect_visible(rect) {
            let p = ui.painter();
            if resp.hovered() {
                p.rect_filled(
                    rect.shrink2(EV::new(2.0, 1.0)),
                    crate::theme::RADIUS_MD,
                    accent().gamma_multiply(0.20),
                );
            }
            let col = ui.visuals().text_color();
            if !icon.is_empty() {
                p.text(
                    Pos2::new(rect.min.x + 16.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    icon,
                    crate::theme::icon_font(14.0),
                    if resp.hovered() {
                        accent()
                    } else {
                        ui.visuals().weak_text_color()
                    },
                );
            }
            p.text(
                Pos2::new(rect.min.x + 33.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(12.5),
                col,
            );
            if !shortcut.is_empty() {
                p.text(
                    Pos2::new(rect.max.x - 10.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    shortcut,
                    FontId::proportional(10.5),
                    ui.visuals().weak_text_color(),
                );
            }
        }
        resp
    }

    /// A small section title in the File menu.
    pub(super) fn menu_title(ui: &mut egui::Ui, title: &str) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new(title.to_uppercase())
                    .size(10.0)
                    .strong()
                    .color(ui.visuals().weak_text_color()),
            );
        });
        ui.add_space(1.0);
    }

    pub(super) fn file_menu(&mut self, ui: &mut egui::Ui) {
        use crate::i18n::tr;
        ui.set_max_width(232.0);
        ui.set_min_width(224.0);
        ui.spacing_mut().item_spacing.y = 0.0;

        Self::menu_title(ui, tr("Models"));
        if Self::menu_row(ui, tr("📂 Open Model…  (Ctrl+O)")).clicked() {
            ui.close();
            self.request_path(Purpose::OpenModel { append: false });
        }
        if Self::menu_row(ui, tr("➕ Append Model…")).clicked() {
            ui.close();
            self.request_path(Purpose::OpenModel { append: true });
        }
        if Self::menu_row(ui, tr("⟳ Refresh Changed Models  (F5)"))
            .on_hover_text(crate::i18n::tr("Reload the models whose files were modified on disk"))
            .clicked()
        {
            ui.close();
            self.refresh_models(false);
        }
        if Self::menu_row(ui, tr("⟳ Reload All Models  (Ctrl+F5)")).clicked() {
            ui.close();
            self.refresh_models(true);
        }

        ui.add_space(4.0);
        ui.separator();
        Self::menu_title(ui, tr("Project"));
        if Self::menu_row(ui, tr("📁 Open Project (.bimr)…")).clicked() {
            ui.close();
            self.request_path(Purpose::OpenProject);
        }
        if Self::menu_row(ui, tr("💾 Save Project  (Ctrl+S)")).clicked() {
            ui.close();
            self.save_now();
        }
        if Self::menu_row(ui, &format!("📥 {}", tr("Save Project As…"))).clicked() {
            ui.close();
            self.request_path(Purpose::SaveProject);
        }
        if Self::menu_row(ui, &format!("📄 {}", tr("New Project (close all)"))).clicked() {
            ui.close();
            self.new_project();
        }
        ui.menu_button(
            RichText::new(format!("        {}", tr("Recent"))).size(12.5),
            |ui| {
                let recent = self.settings.recent.clone();
                if recent.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("(empty)")).weak());
                }
                for p in recent {
                    let exists = std::path::Path::new(&p).exists();
                    if ui
                        .add_enabled(exists, egui::Button::new(crate::file_name(&p)))
                        .on_hover_text(&p)
                        .clicked()
                    {
                        ui.close();
                        self.open_path(
                            &p,
                            !p.to_lowercase().ends_with(".bimr")
                                && self.loaded_models().next().is_some(),
                        );
                    }
                }
                ui.separator();
                if ui.button(tr("Clear list")).clicked() {
                    self.settings.recent.clear();
                    self.settings.save();
                    ui.close();
                }
            },
        );

        ui.add_space(4.0);
        ui.separator();
        Self::menu_title(ui, tr("Share"));
        if Self::menu_row(ui, tr("📦 Publish .bimd…  (project + models in one file)")).on_hover_text(crate::i18n::tr("Like Navisworks NWD: one file with the project and all models - opens on any PC without the source files")).clicked() {
            ui.close();
            self.request_path(Purpose::PublishBimd);
        }
        if Self::menu_row(ui, tr("📦 Export Model Cache (.bimc)")).on_hover_text(crate::i18n::tr("Native compact format with all geometry and properties (like NWC), written next to the sources.")).clicked() {
            ui.close();
            self.export_all_caches();
        }

        ui.add_space(4.0);
        ui.separator();
        Self::menu_title(ui, tr("Application"));
        if Self::menu_row(ui, tr("🏠 Start Page"))
            .on_hover_text(
                crate::i18n::tr("Recent files, Open, New - the project stays open until you open something else"),
            )
            .clicked()
        {
            ui.close();
            self.show_start = true;
        }
        if Self::menu_row(ui, tr("⚙ Settings…"))
            .on_hover_text(crate::i18n::tr("Appearance, fonts / DPI, DWG export, navigation, files"))
            .clicked()
        {
            ui.close();
            self.settings_open = true;
        }
        if Self::menu_row(ui, tr("🌐 Română / English"))
            .on_hover_text(tr("Interface language: English / Română"))
            .clicked()
        {
            self.toggle_language();
            ui.close();
        }
        if Self::menu_row(ui, &format!("🚪 {}", tr("Exit"))).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.add_space(4.0);
    }

    /// Top bar, above the ribbon: search, Model focus, theme, Settings and
    /// the project name. Moved here so it does not push / overlap the tabs.
    /// Quick lighting (navigation bar): brightness, ambient, sun and shadows. True when
    /// "More lighting…" was clicked (the caller closes its popup).
    pub(super) fn quick_light_ui(&mut self, ui: &mut egui::Ui) -> bool {
        ui.set_min_width(300.0);
        let mut changed = false;
        let mut more = false;
        egui::Grid::new("quick_light_grid")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(crate::i18n::tr("Brightness"));
                changed |= ui
                    .add(
                        egui::Slider::new(
                            &mut self.render.exposure,
                            0.1..=crate::anim::MAX_BRIGHTNESS,
                        )
                        .logarithmic(true)
                        .fixed_decimals(2),
                    )
                    .changed();
                ui.end_row();
                ui.label(crate::i18n::tr("Ambient light"));
                changed |= ui
                    .add(egui::Slider::new(&mut self.render.ambient, 0.0..=3.0).fixed_decimals(2))
                    .changed();
                ui.end_row();
                ui.label(crate::i18n::tr("Sun intensity"));
                changed |= ui
                    .add(
                        egui::Slider::new(&mut self.render.sun_power, 0.0..=10.0)
                            .logarithmic(true)
                            .smallest_positive(0.05)
                            .fixed_decimals(2),
                    )
                    .changed();
                ui.end_row();
                ui.label(crate::i18n::tr("Shadows"));
                changed |= ui
                    .checkbox(&mut self.render.shadows, crate::i18n::tr("Cast shadows"))
                    .changed();
                ui.end_row();
            });
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr("↺ Default")).clicked() {
                self.render.reset_light();
                changed = true;
            }
            if ui
                .button(crate::i18n::tr("More lighting…"))
                .on_hover_text(crate::i18n::tr("The Lighting panel: sky, sun position by date / place, lamps"))
                .clicked()
            {
                self.render_subtab = 2;
                self.open_panel(Panel::Render);
                more = true;
            }
        });
        if changed {
            self.render.update_sun();
            ui.ctx().request_repaint();
        }
        more
    }

    /// Goes to a work mode: its panels, its ribbon tabs.
    pub fn set_work_mode(&mut self, mode: WorkMode) {
        if mode == self.settings.work_mode {
            return;
        }
        self.settings.switch_mode(mode);
        self.settings.save();
        if mode != WorkMode::All {
            self.ribbon_tab = mode.first_tab();
        }
        self.flyout = None;
        if mode == WorkMode::Review && self.loads.is_empty() && self.loaded_models().next().is_some() {
            // the numbers of now, not of the last time it was open
            (self.dash, self.dash_view, self.dash_opts) = (None, None, None);
            self.dash_open = true;
        }
    }

    /// The rail on the left: one work mode at a time.
    pub(super) fn mode_rail(&mut self, ui: &mut egui::Ui) {
        use egui_phosphor::regular as P;
        const ITEM: f32 = 58.0;
        let frame = egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin { left: 6, right: 2, top: 4, bottom: 4 });
        egui::Panel::left("mode_rail").exact_size(82.0).resizable(false).show_separator_line(false).frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for mode in WorkMode::ALL {
                let icon = match mode {
                    WorkMode::Explore => P::CUBE,
                    WorkMode::Coordination => P::INTERSECT,
                    WorkMode::Drawings => P::RULER,
                    WorkMode::Review => P::CHECK_CIRCLE,
                    // the full interface sits at the bottom, apart from the tasks
                    WorkMode::All => {
                        ui.add_space((ui.available_height() - ITEM - 4.0).max(0.0));
                        P::SQUARES_FOUR
                    }
                };
                let on = self.settings.work_mode == mode;
                let (r, resp) = ui.allocate_exact_size(EV::new(74.0, ITEM), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, mode.label()));
                let fill = if on {
                    accent()
                } else if resp.hovered() {
                    ui.visuals().widgets.hovered.weak_bg_fill
                } else {
                    Color32::TRANSPARENT
                };
                let col = if on { crate::theme::on_accent() } else { ui.visuals().text_color() };
                let p = ui.painter();
                p.rect_filled(r, crate::theme::RADIUS_LG, fill);
                if resp.has_focus() {
                    p.rect_stroke(r, crate::theme::RADIUS_LG, Stroke::new(2.0_f32, ui.visuals().strong_text_color()), egui::StrokeKind::Inside);
                }
                p.text(r.center() - EV::new(0.0, 9.0), Align2::CENTER_CENTER, icon, crate::theme::icon_font_on(23.0, on), col);
                p.text(r.center() + EV::new(0.0, 17.0), Align2::CENTER_CENTER, mode.label(), crate::theme::semibold(11.5), col);
                if resp.on_hover_text(mode.tip()).clicked() {
                    self.set_work_mode(mode);
                }
            }
        });
    }

    pub(super) fn app_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use crate::theme::RibbonMode;
        let mode = self.settings.ribbon_mode;
        let surface = card_fill(&ctx.global_style().visuals);
        egui::Panel::top("appbar")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ctx.global_style().visuals.panel_fill).inner_margin(egui::Margin::symmetric(10, 4)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // brand mark: the same blue tile as the application icon
                    let (r, _) = ui.allocate_exact_size(EV::new(22.0, 22.0), Sense::hover());
                    ui.painter().rect_filled(r, egui::CornerRadius::from(7.0), accent());
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, "M", FontId::proportional(13.0), crate::theme::on_accent());
                    ui.add_space(2.0);
                    ui.label(RichText::new("ManageBIM").strong().size(14.5).color(ui.visuals().strong_text_color()));
                    ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(10.0).weak());
                    // divider between the brand and the open project
                    ui.add_space(4.0);
                    let (d, _) = ui.allocate_exact_size(EV::new(1.0, 16.0), Sense::hover());
                    ui.painter().rect_filled(d, 0.0, crate::theme::border().gamma_multiply(0.75));
                    ui.add_space(4.0);
                    if let Some(p) = &self.project_path {
                        let name = crate::file_name(p);
                        egui::Frame::new().fill(surface).corner_radius(crate::theme::RADIUS_SM).inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
                            ui.set_max_width(280.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                ui.label(RichText::new("📁").size(11.0));
                                ui.add(egui::Label::new(RichText::new(name).size(11.5)).truncate()).on_hover_text(p);
                            });
                        });
                    } else {
                        ui.label(RichText::new(crate::i18n::tr("No project")).size(11.0).weak());
                    }
                    // Start page <-> back to the model: here in the application bar, not in the ribbon, where the
                    // button sat between the tabs and was often mistaken for one of them.
                    {
                        use egui_phosphor::regular::{ARROW_LEFT, HOUSE};
                        let on_start = self.show_start;
                        let (icon, label, tip) = if on_start {
                            (ARROW_LEFT, crate::i18n::tr("Back"), "Back to your model (Esc)")
                        } else {
                            (HOUSE, crate::i18n::tr("Start"), "Start page: recent files, Open, New - the project stays open, the button brings you back")
                        };
                        let col = if on_start { crate::theme::on_accent() } else { ui.visuals().text_color() };
                        let fill = if on_start { accent() } else { surface };
                        let b = egui::Button::new(crate::theme::icon_job(icon, label, 11.5, col)).fill(fill).stroke(Stroke::NONE).corner_radius(7.0).min_size(EV::new(88.0, 24.0));
                        if ui.add(b).on_hover_text(crate::i18n::tr(tip)).clicked() {
                            self.show_start = !on_start;
                        }
                    }
                    // actions: right aligned, one consistent row of chips
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let next = mode.next();
                        let ic = match mode {
                            RibbonMode::Full => "⏶",
                            RibbonMode::Compact => "⏶",
                            RibbonMode::Mini => "⏷",
                        };
                        if ui.add(egui::Button::new(RichText::new(ic).size(13.0)).frame(false)).on_hover_text(format!("{}: {} - {} {} ({})", crate::i18n::tr("Ribbon"), crate::i18n::tr(mode.label()), crate::i18n::tr("click for"), crate::i18n::tr(next.label()), crate::i18n::tr("Full = icons + labels, Compact = icons only, Mini = tabs only"))).clicked() {
                            self.settings.ribbon_mode = next;
                            self.settings.save();
                        }
                        if ui.add(egui::Button::new(RichText::new(format!("⛶ {}", crate::i18n::tr("Model focus"))).size(11.5).color(ui.visuals().text_color())).fill(surface).stroke(Stroke::NONE).corner_radius(7.0).min_size(EV::new(108.0, 24.0))).on_hover_text(crate::i18n::tr("Hide the ribbon and panels, keep Properties floating - maximum space for the model (Esc to exit)")).clicked() {
                            self.toggle_immersive();
                        }
                        let nt = self.settings.theme.next();
                        let chip = egui::Button::new(RichText::new(crate::i18n::tr(self.settings.theme.label())).size(11.5).color(ui.visuals().text_color())).fill(surface).stroke(Stroke::NONE).corner_radius(7.0).min_size(EV::new(78.0, 24.0));
                        if ui.add(chip).on_hover_text(format!("{}: {} - {} {}", crate::i18n::tr("Theme"), crate::i18n::tr(self.settings.theme.label()), crate::i18n::tr("click for"), crate::i18n::tr(nt.label()))).clicked() {
                            self.set_theme(nt);
                        }
                        // the top-bar Light button was removed: the Lighting panel in the View ribbon
                        // has the same controls (brightness, ambient, sun, shadows, lamps)
                        if ui.add(egui::Button::new(format!("⚙ {}", crate::i18n::tr("Settings"))).frame(false)).on_hover_text(crate::i18n::tr("Application settings: fonts / DPI, export, navigation, files")).clicked() {
                            self.settings_open = true;
                        }
                        let sb = egui::Button::new(crate::theme::icon_job("🔍", crate::i18n::tr("Search or Ctrl+K"), 12.0, ui.visuals().weak_text_color())).fill(ui.visuals().extreme_bg_color).stroke(Stroke::new(1.0_f32, crate::theme::border().gamma_multiply(0.6))).corner_radius(7.0).min_size(EV::new(210.0, 24.0));
                        if ui.add(sb).on_hover_text(crate::i18n::tr("Command palette: type a command or an element name")).clicked() {
                            self.palette_open = true;
                        }
                        // right-to-left: this lands just left of the search box
                        self.groups_menu_button(ui);
                    });
                });
            });
    }

    pub(super) fn status_bar(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ctx.global_style().visuals.panel_fill).inner_margin(egui::Margin::symmetric(10, 3)))
            .show(ui, |ui| {
            let compact_id = egui::Id::unique("status_compact");
            let status_compact = ui.data(|d| d.get_temp::<bool>(compact_id)).unwrap_or(false);
            ui.horizontal(|ui| {
                // bottom panel tabs (Find Items, Clash, TimeLiner...): click = the panel rises,
                // click on the open tab = it lowers (full screen for the model)
                let bottom = self.settings.layout.in_area(Dock::Bottom);
                // "Add panel" is always present, even when the bottom bar is empty.
                if !bottom.is_empty() && !self.settings.layout.hide_all && !self.settings.layout.autohide[2] {
                    let active = self.settings.layout.active[2];
                    let open = self.settings.layout.bottom_open;
                    for p in bottom {
                        let on = open && active == Some(p);
                        let col = if on { accent() } else { ui.visuals().weak_text_color() };
                        let icon = p.title().split_whitespace().next().unwrap_or("");
                        let b = egui::Button::new(crate::theme::icon_job(icon, if status_compact { "" } else { p.short() }, 12.5, col)).fill(if on { accent().gamma_multiply(0.16) } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(6.0);
                        let r = ui.add(b).on_hover_text(if on { format!("{} - {}", p.title(), crate::i18n::tr("click to lower it")) } else { format!("{} - {}", p.title(), crate::i18n::tr("click to raise it")) });
                        if r.clicked() {
                            if on {
                                self.settings.layout.bottom_open = false;
                            } else {
                                self.settings.layout.active[2] = Some(p);
                                self.settings.layout.bottom_open = true;
                            }
                        }
                        r.context_menu(|ui| self.panel_menu(ui, p));
                    }
                }
                if !self.settings.layout.hide_all {
                    ui.menu_button(if status_compact { "+" } else { crate::i18n::tr("+ Add panel") }, |ui| {
                        ui.label(RichText::new(crate::i18n::tr("Add a panel to the bottom toolbar")).small().weak());
                        ui.separator();
                        // nothing is lost: restore everything, or put every panel in this bar at once
                        if ui.button(crate::i18n::tr("⟲ Restore all panels")).on_hover_text(crate::i18n::tr("Bring back every panel (nothing hidden, all open)")).clicked() {
                            self.settings.layout.restore_all_panels();
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("+ Add all panels here")).on_hover_text(crate::i18n::tr("Put every panel as a tab in this bottom bar")).clicked() {
                            self.settings.layout.add_all_to_bottom();
                            ui.close();
                        }
                        ui.separator();
                        for p in crate::layout::ALL_PANELS {
                            let in_bottom = self.settings.layout.get(p).map(|s| s.dock == Dock::Bottom).unwrap_or(false);
                            if !in_bottom && ui.button(p.title()).clicked() {
                                self.settings.layout.move_to(p, Dock::Bottom);
                                ui.close();
                            }
                        }
                    }).response.on_hover_text(crate::i18n::tr("Add a panel as a tab in the bottom horizontal bar"));
                    ui.separator();
                }
                let nm = self.loaded_models().count();
                let ne: usize = self.loaded_models().map(|(_, m)| m.elements.len()).sum();
                let nt: usize = self.loaded_models().map(|(_, m)| m.tri_total()).sum();
                if nm == 0 {
                    ui.label(RichText::new(crate::i18n::tr("No model open")).weak());
                } else {
                    // current level: choosing it makes the level section (as in Navisworks / Revit)
                    let levels = self.scene_grids().levels;
                    if !levels.is_empty() {
                        let cur = self.sec.level.filter(|_| self.section.enabled).and_then(|i| levels.get(i)).map(|l| l.0.clone()).unwrap_or_else(|| crate::i18n::tr("All levels").into());
                        let mut pick: Option<Option<usize>> = None;
                        egui::ComboBox::from_id_salt("status_level").width(120.0).selected_text(format!("{}: {cur}", crate::i18n::tr("Level"))).show_ui(ui, |ui| {
                            if ui.selectable_label(!self.section.enabled, crate::i18n::tr("All levels")).clicked() {
                                pick = Some(None);
                            }
                            for (i, l) in levels.iter().enumerate().rev() {
                                if ui.selectable_label(self.section.enabled && self.sec.level == Some(i), format!("{}  {:+.2}", l.0, l.1)).clicked() {
                                    pick = Some(Some(i));
                                }
                            }
                        });
                        match pick {
                            Some(Some(i)) => self.section_level_box(i),
                            Some(None) => self.section.enabled = false,
                            None => {}
                        }
                        ui.separator();
                    }
                    ui.label(format!("{} {} · {} {}", nm, crate::i18n::tr(if nm == 1 { "model" } else { "models" }), thousands(ne), crate::i18n::tr("elements"))).on_hover_text(format!("{} {}", thousands(nt), crate::i18n::tr("triangles")));
                }
                // point cloud loaded: the density right in the status bar (drag = change, click = window)
                if self.loaded_models().any(|(_, m)| m.cloud.is_some()) {
                    ui.separator();
                    let mut pct = (self.cloud.density * 100.0).round();
                    let r = ui
                        .add(egui::DragValue::new(&mut pct).range(1.0..=100.0).speed(0.5).prefix(format!("{} ", crate::i18n::tr("☁ Points"))).suffix(" %"))
                        .on_hover_text(crate::i18n::tr("Point cloud density - drag left / right to change it; double-click to type a value. Point size, colour and shape: View › Point Cloud (or click the cloud button in Analyze › Scan)."));
                    if r.changed() {
                        self.cloud.density = pct / 100.0;
                    }
                    if ui.small_button("⚙").on_hover_text(crate::i18n::tr("Point cloud settings (density, point size, real size, colour by elevation, shape)")).clicked() {
                        self.cloud.show = !self.cloud.show;
                    }
                }
                if !self.selected.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(format!("{} {}", thousands(self.selected.len()), crate::i18n::tr("selected"))).color(accent()));
                }
                if !self.hidden.is_empty() {
                    ui.separator();
                    ui.label(format!("{} {}", thousands(self.hidden.len()), crate::i18n::tr("hidden")));
                }
                if self.section.enabled {
                    ui.separator();
                    ui.colored_label(crate::theme::status_warn(), crate::i18n::tr("Section active"));
                }
                if self.settings.sync_selection {
                    ui.separator();
                    // green = an add-in replied in the last 10 minutes
                    let live: Vec<&str> = crate::sync::PEERS.iter().enumerate().filter(|(k, _)| self.sync.peer_seen[*k].map(|t| t.elapsed().as_secs() < 600).unwrap_or(false)).map(|(_, p)| p.1).collect();
                    let (txt, col) = if live.is_empty() { (crate::i18n::tr("Live Link: waiting for Revit / Navisworks").to_string(), ui.visuals().weak_text_color()) } else { (format!("Live Link: {}", live.join(" + ")), crate::theme::status_ok()) };
                    let r = ui.label(crate::theme::icon_job("🔗", &txt, 13.0, col));
                    if !self.sync.last_msg.is_empty() {
                        r.on_hover_text(&self.sync.last_msg);
                    }
                }
                if self.sim_view() {
                    ui.separator();
                    ui.colored_label(crate::theme::status_ok(), format!("{}: {}", crate::i18n::tr("Simulation"), timeline::fmt_date(self.sim.day.floor() as i32)));
                }
                let left_end = ui.min_rect().right();
                let rr = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let nb = if self.settings.nav_bar { crate::i18n::tr("Hide the navigation bar") } else { crate::i18n::tr("Show the navigation bar") };
                    let nav_icon = RichText::new(egui_phosphor::regular::COMPASS).font(crate::theme::icon_font(14.0)).color(if self.settings.nav_bar { accent() } else { ui.visuals().weak_text_color() });
                    if ui.add(egui::Button::new(nav_icon).frame(false)).on_hover_text(nb).clicked() {
                        self.settings.nav_bar = !self.settings.nav_bar;
                        self.settings.save();
                    }
                    self.notes_bell(ui);
                    self.update_badge(ui);
                    ui.label(RichText::new(format!("{:.0} FPS", self.fps)).weak()).on_hover_text(crate::i18n::tr("Frames per second"));
                    if crate::softgl::active() {
                        ui.label(RichText::new("Software GL").small().color(crate::theme::status_warn()))
                            .on_hover_text(crate::i18n::tr("The 3D view is drawn by the processor (Mesa llvmpipe) because the graphics card has no OpenGL 3.3, or Settings › Software rendering is on. Much slower than a graphics card."));
                    }
                    // length unit: the same system as in Settings (m / mm / in / ft)
                    let cur_u = if self.settings.unit_system.is_empty() { "m".to_string() } else { self.settings.unit_system.clone() };
                    ui.menu_button(RichText::new(&cur_u).strong(), |ui| {
                        ui.label(RichText::new(crate::i18n::tr("Length unit")).small().weak());
                        for (code, label) in crate::app::Unit::ALL {
                            if ui.selectable_label(cur_u == code, label).clicked() {
                                self.settings.unit_system = code.into();
                                self.settings.units_mm = code == "mm";
                                crate::app::set_unit(crate::app::Unit::from_code(code));
                                self.settings.save();
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(crate::i18n::tr("Length unit for measurements, distances and coordinates (quantities stay in m, m², m³)"));
                    let os_col = if self.osnap_on { crate::theme::status_ok() } else { ui.visuals().weak_text_color() };
                    if ui.add(egui::Button::new(RichText::new("OSNAP").small().strong().color(os_col)).frame(false)).on_hover_text(if self.osnap_on { crate::i18n::tr("Object snap ON - click or F3 to turn off") } else { crate::i18n::tr("Object snap OFF - click or F3 to turn on") }).clicked() {
                        self.osnap_on = !self.osnap_on;
                    }
                    // the shared folder of the project: always in sight, so it is clear whether site notes can arrive
                    if let Some(dir) = self.shared_dir.clone() {
                        let bad = self.shared.status.starts_with("Folder not reachable");
                        let unsaved = self.project_path.is_none();
                        let col = if bad || unsaved { crate::theme::status_warn() } else { crate::theme::status_ok() };
                        let name = std::path::Path::new(&dir).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| dir.clone());
                        let label = if status_compact { "●".to_string() } else { format!("● {}: {name}", crate::i18n::tr("Shared")) };
                        let tip = if bad {
                            format!("{}\n{}", self.shared.status, crate::i18n::tr("Check that the folder (or its OneDrive / network drive) is available."))
                        } else if unsaved {
                            format!("{}: {dir}\n{}", crate::i18n::tr("Shared folder"), crate::i18n::tr("The project is not saved: save it (Ctrl+S) to keep this folder."))
                        } else {
                            format!("{}: {dir}\n{}\n{}", crate::i18n::tr("Shared folder"), self.shared.status, crate::i18n::tr("Click: Site updates"))
                        };
                        if ui.add(egui::Button::new(RichText::new(label).small().color(col)).frame(false)).on_hover_text(tip).clicked() {
                            self.site_open = true;
                        }
                    }
                });
                // the bar does not fit (narrow screen / enlarged interface): tabs keep only icons; they come back when there is room
                let right_start = rr.response.rect.left();
                let gap = right_start - left_end;
                let tabs = self.settings.layout.in_area(Dock::Bottom).len() as f32;
                if !status_compact && gap < 4.0 {
                    ui.data_mut(|d| d.insert_temp(compact_id, true));
                    ui.ctx().request_repaint();
                } else if status_compact && gap > tabs * 75.0 + 60.0 {
                    ui.data_mut(|d| d.insert_temp(compact_id, false));
                    ui.ctx().request_repaint();
                }
            });
        });
    }
}
