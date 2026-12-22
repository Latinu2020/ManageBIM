//! Start page shown when no project is open (recent files, samples, news).
use super::*;
use crate::i18n::tr;

impl App {
    /// Nothing open and nothing loading: the start page is shown.
    pub(crate) fn start_screen(&self) -> bool {
        self.loaded_models().next().is_none() && self.loads.is_empty() && self.project_path.is_none() && !self.blank_project && self.bimd_path.is_none() || self.show_start
    }

    // ================================================================== start page
    /// The start screen, when no model is open: Open / Open Project / New and the recent files
    /// as cards (type, name, modification date); click opens, right click removes from the list.
    pub(super) fn start_page(&mut self, ui: &mut egui::Ui) {
        use crate::app::StartAction;
        let rect = ui.max_rect();
        let side_w = 252.0f32.min(rect.width() * 0.35);
        let side = Rect::from_min_size(rect.min, EV::new(side_w, rect.height()));
        // the colours of the theme (not of the 3D background: with a white / sky background the texts vanished)
        let vis = ui.visuals().clone();
        let strong = vis.strong_text_color();
        let weak = vis.weak_text_color();
        let card_bg = vis.faint_bg_color;
        let card_hover = vis.widgets.hovered.weak_bg_fill;
        let border = crate::theme::border();
        ui.painter().rect_filled(rect, 0.0, vis.panel_fill);
        ui.painter().rect_filled(side, 0.0, vis.window_fill);
        ui.painter().line_segment([side.right_top(), side.right_bottom()], Stroke::new(1.0_f32, border));
        // ---- brand: isometric logo + title + tagline (subtle card, not bare text)
        // with the "Back to model" button on top, the brand card sits below it (no overlap)
        let back_on = self.show_start && (self.bimd_path.is_some() || self.project_path.is_some() || self.loaded_models().next().is_some() || self.blank_project);
        {
            let p = ui.painter();
            let hero = Rect::from_min_size(side.min + EV::new(18.0, if back_on { 60.0 } else { 16.0 }), EV::new(side_w - 36.0, 82.0));
            p.rect_filled(hero, crate::theme::RADIUS_LG, card_bg);
            p.rect_stroke(hero, crate::theme::RADIUS_LG, egui::Stroke::new(1.0_f32, crate::theme::soft(crate::theme::border())), egui::StrokeKind::Middle);
            let tile = Rect::from_center_size(Pos2::new(hero.min.x + 37.0, hero.center().y), EV::new(42.0, 42.0));
            p.rect_filled(tile, crate::theme::RADIUS_MD, accent());
            let c = tile.center();
            let s = 11.0;
            let top = [Pos2::new(c.x, c.y - s), Pos2::new(c.x + s, c.y - s * 0.5), Pos2::new(c.x, c.y), Pos2::new(c.x - s, c.y - s * 0.5)];
            let left = [top[3], top[2], Pos2::new(c.x, c.y + s), Pos2::new(c.x - s, c.y + s * 0.5)];
            let right = [top[2], top[1], Pos2::new(c.x + s, c.y + s * 0.5), Pos2::new(c.x, c.y + s)];
            let white = Color32::from_white_alpha(235);
            p.add(egui::Shape::convex_polygon(top.to_vec(), Color32::from_white_alpha(245), Stroke::NONE));
            p.add(egui::Shape::convex_polygon(left.to_vec(), white.gamma_multiply(0.65), Stroke::NONE));
            p.add(egui::Shape::convex_polygon(right.to_vec(), white.gamma_multiply(0.85), Stroke::NONE));
            p.text(Pos2::new(hero.min.x + 70.0, hero.min.y + 31.0), Align2::LEFT_CENTER, "ManageBIM", FontId::proportional(19.0), accent());
            p.text(Pos2::new(hero.min.x + 70.0, hero.min.y + 52.0), Align2::LEFT_CENTER, tr("Coordinate · Check · Deliver"), FontId::proportional(10.5), weak);
        }
        let mut act: Option<StartAction> = None;
        let mut forget: Option<String> = None;
        let open_name = self.bimd_path.as_ref().or(self.project_path.as_ref()).map(|p| crate::file_name(p)).or_else(|| self.loaded_models().next().map(|(_, m)| m.name.clone())).or_else(|| self.blank_project.then(|| "New project".to_string()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(side.shrink2(EV::new(18.0, 18.0))), |ui| {
            // like Navisworks: back arrow to the open project
            if self.show_start {
                if let Some(n) = &open_name {
                    // the way back to the model: a clear button (also Esc), the project stays open meanwhile
                    let short: String = if n.chars().count() > 22 { format!("{}…", n.chars().take(21).collect::<String>()) } else { n.clone() };
                    let back = egui::Button::new(crate::theme::title_job(&format!("⬅ {} {short}", tr("Back to")), 13.5, crate::theme::on_accent())).fill(accent()).corner_radius(8.0).min_size(EV::new(side_w - 36.0, 32.0));
                    if ui.add(back).on_hover_text(format!("{} {n}  (Esc)", tr("Back to"))).clicked() {
                        self.show_start = false;
                    }
                    ui.add_space(6.0);
                }
            }
            ui.add_space(if back_on && open_name.is_some() { 102.0 } else { 98.0 });
            ui.label(RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), tr("BIM coordination workspace"))).small().color(weak));
            ui.add_space(12.0);
            let bw = side_w - 36.0;
            // vector icon + text (emojis have no glyphs in the UI font)
            let tcol = ui.visuals().text_color();
            let big = |t: &str| egui::Button::new(crate::theme::title_job(t, 14.0, tcol)).min_size(EV::new(bw, 34.0)).fill(card_bg).stroke(Stroke::new(1.0_f32, border)).corner_radius(8.0);
            if ui.add(big(&format!("➕ {}", tr("New")))).on_hover_text(tr("New empty project: add models, grids, levels; save it with Save (Ctrl+S)")).clicked() {
                act = Some(StartAction::New);
            }
            if open_name.is_some() && self.show_start {
                ui.add_space(4.0);
                if ui.add(big(&format!("✖ {}", tr("Close project")))).clicked() {
                    act = Some(StartAction::Close);
                }
            }
            ui.add_space(4.0);
            if ui.add(big(&format!("📁 {}", tr("Open project")))).on_hover_text(tr("A ManageBIM project (.bimr / .bimd)")).clicked() {
                act = Some(StartAction::OpenProjectDialog);
            }
            ui.add_space(4.0);
            if ui.add(big(&format!("❓ {}", tr("Manual")))).on_hover_text(tr("The ManageBIM manual, with search")).clicked() {
                self.manual_open = true;
            }
            ui.add_space(16.0);
            ui.label(RichText::new(tr("Ctrl+K finds any command")).small().color(weak));
            // recovery after an unexpected shutdown
            if let Some((_, orig, when)) = self.autosave.recover.clone() {
                ui.add_space(20.0);
                egui::Frame::new().fill(Color32::from_rgba_unmultiplied(235, 170, 60, 34)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(235, 170, 60))).corner_radius(6.0).inner_margin(8.0).show(ui, |ui| {
                    ui.label(RichText::new(format!("⚠ {}", tr("ManageBIM was closed unexpectedly"))).strong());
                    ui.label(RichText::new(format!("{} {when}{}", tr("Autosaved"), orig.as_deref().map(|p| format!(" - {}", crate::file_name(p))).unwrap_or_default())).small());
                    ui.horizontal(|ui| {
                        if ui.button(tr("Recover")).clicked() {
                            self.autosave_recover();
                        }
                        if ui.button(tr("Discard")).clicked() {
                            self.autosave_discard();
                        }
                    });
                });
            }
        });
        // ---- Recent: list / grid, sorting, search
        let area = Rect::from_min_max(Pos2::new(side.right() + 28.0, rect.top() + 18.0), Pos2::new(rect.right() - 20.0, rect.bottom() - 10.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            // a greeting and the two ways to begin
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Hello! What shall we start with?")).size(24.0).strong().color(strong));
            ui.add_space(4.0);
            ui.label(RichText::new(tr("Open a model, or drop it anywhere in this window.")).size(14.0).color(weak));
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let w = ((ui.available_width() - 14.0) / 2.0).clamp(180.0, 340.0);
                // one large card: icon on the left, title and what it does on the right; `main` = the accent one
                let hero = |ui: &mut egui::Ui, glyph: &str, title: &str, sub: &str, main: bool| {
                    let (r, resp) = ui.allocate_exact_size(EV::new(w, 84.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
                    let lit = resp.hovered() || resp.has_focus();
                    let a = accent();
                    let bg = if main { a.gamma_multiply(if lit { 0.30 } else { 0.18 }) } else if lit { card_hover } else { card_bg };
                    let line = if lit { a } else { crate::theme::soft(if main { a } else { border }) };
                    let p = ui.painter().with_clip_rect(r);
                    p.rect(r, crate::theme::RADIUS_LG, bg, Stroke::new(1.0_f32, line), egui::StrokeKind::Inside);
                    p.text(Pos2::new(r.left() + 40.0, r.center().y), Align2::CENTER_CENTER, crate::theme::ph(glyph), crate::theme::icon_font(28.0), a);
                    p.text(Pos2::new(r.left() + 76.0, r.center().y - 11.0), Align2::LEFT_CENTER, title, FontId::proportional(16.0), strong);
                    p.text(Pos2::new(r.left() + 76.0, r.center().y + 13.0), Align2::LEFT_CENTER, sub, FontId::proportional(12.0), weak);
                    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                if hero(ui, "📂", tr("Open a model"), "IFC · Revit · NWD · DWG…  Ctrl+O", true)
                    .on_hover_text(tr("Open a model or a project (IFC, Revit / Navisworks, DWG, STEP, FBX, E57, .bimr, .bimd…)  Ctrl+O"))
                    .clicked()
                {
                    act = Some(StartAction::OpenModelDialog);
                }
                if hero(ui, "🏗", tr("Try the demo"), tr("10 minutes, no files needed"), false)
                    .on_hover_text(tr("Block A: architecture + structure, MEP and a 4D schedule - try every feature"))
                    .clicked()
                {
                    self.open_demo();
                }
            });
            ui.add_space(26.0);
            // private mode: do not show recently opened files on the start page
            if self.settings.private_mode {
                ui.label(RichText::new(tr("Recent files are hidden in private mode.")).weak().small());
                return;
            }
            if self.settings.recent.is_empty() {
                ui.label(RichText::new(tr("The projects you open will be waiting for you here.")).color(weak));
                return;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Pick up where you left off")).size(17.0).strong().color(strong));
                ui.add_space(14.0);
                if ui.selectable_label(self.start_list, RichText::new(egui_phosphor::regular::LIST).font(crate::theme::icon_font(16.0))).on_hover_text(tr("List")).clicked() {
                    self.start_list = true;
                }
                if ui.selectable_label(!self.start_list, RichText::new(egui_phosphor::regular::SQUARES_FOUR).font(crate::theme::icon_font(16.0))).on_hover_text(tr("Tiles")).clicked() {
                    self.start_list = false;
                }
                ui.add_space(10.0);
                ui.label(RichText::new(tr("Sort by")).color(weak));
                const SORTS: [&str; 4] = ["Last opened", "Name", "Date modified", "Type"];
                egui::ComboBox::from_id_salt("start_sort").width(120.0).selected_text(tr(SORTS[self.start_sort.min(3) as usize])).show_ui(ui, |ui| {
                    for (i, s) in SORTS.iter().enumerate() {
                        ui.selectable_value(&mut self.start_sort, i as u8, tr(s));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !self.settings.recent.is_empty() && ui.small_button(tr("Clear list")).clicked() {
                        self.settings.recent.clear();
                        crate::app::recent_thumbs::prune_recent_thumbs(&[]);
                        self.settings.save();
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.start_search).hint_text(format!("🔍 {}", tr("Search"))).desired_width(180.0));
                });
            });
            ui.add_space(8.0);
            let q = self.start_search.trim().to_lowercase();
            let mut recent: Vec<(usize, String, Option<std::time::SystemTime>)> = self
                .settings
                .recent
                .iter()
                .enumerate()
                .filter(|(_, p)| q.is_empty() || p.to_lowercase().contains(&q))
                .map(|(i, p)| (i, p.clone(), std::fs::metadata(p).and_then(|m| m.modified()).ok()))
                .collect();
            match self.start_sort {
                1 => recent.sort_by(|a, b| crate::app::natural_cmp(&crate::file_name(&a.1).to_lowercase(), &crate::file_name(&b.1).to_lowercase())),
                2 => recent.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0))),
                3 => recent.sort_by(|a, b| file_badge(&a.1).0.cmp(file_badge(&b.1).0).then(a.0.cmp(&b.0))),
                _ => {}
            }
            if recent.is_empty() {
                ui.label(RichText::new(tr("Nothing matches the search.")).color(weak));
                return;
            }
            let as_list = self.start_list;
            egui::ScrollArea::vertical().id_salt("start_recent").auto_shrink([false, false]).show(ui, |ui| {
                let mut card = |ui: &mut egui::Ui, p: &String, modified: Option<std::time::SystemTime>, size: EV| {
                    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                    let exists = std::path::Path::new(p).exists();
                    let hov = resp.hovered() && exists;
                    let bg = if hov { card_hover } else { card_bg };
                    let painter = ui.painter();
                    painter.rect(r, crate::theme::RADIUS_MD, bg, Stroke::new(1.0_f32, if hov { accent() } else { crate::theme::soft(border) }), egui::StrokeKind::Inside);
                    let (tag, col) = file_badge(p);
                    let col = if exists { col } else { col.gamma_multiply(0.35) };
                    let name = crate::file_name(p);
                    let tc = if exists { strong } else { weak };
                    let date = if exists { modified.map(fmt_date).unwrap_or_default() } else { tr("file not found").to_string() };
                    if as_list {
                        // row: small icon, name, folder, date
                        let icon = Rect::from_min_size(r.min + EV::new(8.0, 5.0), EV::new(26.0, 26.0));
                        painter.rect_filled(icon, 4.0, col);
                        painter.text(icon.center(), Align2::CENTER_CENTER, tag, FontId::proportional(if tag.len() > 3 { 8.0 } else { 10.0 }), Color32::WHITE);
                        painter.text(Pos2::new(r.left() + 44.0, r.center().y), Align2::LEFT_CENTER, &name, FontId::proportional(13.0), tc);
                        let folder = std::path::Path::new(p).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
                        painter.text(Pos2::new(r.left() + 360.0, r.center().y), Align2::LEFT_CENTER, folder, FontId::proportional(11.0), weak);
                        painter.text(Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, date, FontId::proportional(11.0), weak);
                    } else {
                        // the picture of the model, or the type of the file on a quiet tint of its colour
                        let pic = Rect::from_min_size(r.min + EV::new(8.0, 8.0), EV::new(r.width() - 16.0, (r.width() - 16.0) * 0.625));
                        let tex = if exists { self.recent_thumb(ui.ctx(), p) } else { None };
                        let painter = ui.painter();
                        if let Some(t) = &tex {
                            egui::Image::new(t).corner_radius(crate::theme::RADIUS_SM).paint_at(ui, pic);
                            let chip = Rect::from_min_size(pic.left_top() + EV::new(6.0, 6.0), EV::new(38.0, 17.0));
                            painter.rect_filled(chip, crate::theme::RADIUS_SM, col);
                            painter.text(chip.center(), Align2::CENTER_CENTER, tag, FontId::proportional(10.0), Color32::WHITE);
                        } else {
                            painter.rect_filled(pic, crate::theme::RADIUS_SM, col.gamma_multiply(0.16));
                            let icon = Rect::from_center_size(pic.center(), EV::new(58.0, 44.0));
                            painter.rect_filled(icon, crate::theme::RADIUS_MD, col);
                            painter.text(icon.center(), Align2::CENTER_CENTER, tag, FontId::proportional(if tag.len() > 3 { 14.0 } else { 17.0 }), Color32::WHITE);
                        }
                        let short: String = if name.chars().count() > 25 { format!("{}…", name.chars().take(24).collect::<String>()) } else { name.clone() };
                        painter.text(Pos2::new(r.left() + 10.0, pic.bottom() + 15.0), Align2::LEFT_CENTER, short, FontId::proportional(13.0), tc);
                        painter.text(Pos2::new(r.left() + 10.0, pic.bottom() + 33.0), Align2::LEFT_CENTER, date, FontId::proportional(11.0), weak);
                    }
                    let resp = resp.on_hover_text(p.as_str());
                    if resp.clicked() && exists {
                        act = Some(StartAction::Open(p.clone()));
                    }
                    resp.context_menu(|ui| {
                        if exists && ui.button(tr("Open")).clicked() {
                            act = Some(StartAction::Open(p.clone()));
                            ui.close();
                        }
                        if cfg!(windows) && exists && ui.button(tr("Show in folder")).clicked() {
                            Self::open_folder(p);
                            ui.close();
                        }
                        if ui.button(tr("Remove from list")).clicked() {
                            forget = Some(p.clone());
                            ui.close();
                        }
                    });
                };
                if as_list {
                    let w = ui.available_width();
                    for (_, p, m) in &recent {
                        card(ui, p, *m, EV::new(w, 36.0));
                        ui.add_space(2.0);
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = EV::new(12.0, 12.0);
                        for (_, p, m) in &recent {
                            card(ui, p, *m, EV::new(196.0, 168.0));
                        }
                    });
                }
            });
        });
        if let Some(p) = forget {
            self.settings.recent.retain(|x| x != &p);
            crate::app::recent_thumbs::prune_recent_thumbs(&self.settings.recent);
            self.settings.save();
        }
        if let Some(a) = act {
            self.start_action(a);
        }
    }
}
