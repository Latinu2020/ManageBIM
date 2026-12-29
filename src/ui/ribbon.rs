//! Ribbon: the tabs, their groups and buttons (and the view templates they use).
use super::*;

impl App {
    pub(super) fn ribbon(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        use crate::theme::RibbonMode;
        const TABS: [&str; 14] = ["Home", "Select", "Viewpoint", "Review", "Sections", "Annotation", "BIM", "Coordination", "Analyze", "Render", "Export", "Share", "Script", "View"];
        // old settings: "collapsed ribbon" = the Mini level
        if self.settings.ribbon_min {
            self.settings.ribbon_min = false;
            self.settings.ribbon_mode = RibbonMode::Mini;
        }
        if self.ribbon_tab >= TABS.len() {
            self.ribbon_tab = 0;
        }
        let mode = self.settings.ribbon_mode;
        crate::theme::RIBBON_COMPACT.store(mode == RibbonMode::Compact, std::sync::atomic::Ordering::Relaxed);
        crate::theme::COLOR_ICONS.store(self.settings.color_icons, std::sync::atomic::Ordering::Relaxed);
        // top bar: search / focus / theme / settings / project - separate from the ribbon
        self.app_bar(ctx, ui);
        egui::Panel::top("ribbon").show_separator_line(false).frame(crate::ui::canvas_card(&ctx.global_style().visuals)
            .inner_margin(egui::Margin { left: 8, right: 8, top: 6, bottom: 4 })).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.style_mut().spacing.item_spacing.x = 3.0;
                let fb = egui::Button::new(crate::theme::icon_job("≡", crate::i18n::tr("File "), 14.0, crate::theme::on_accent())).fill(accent()).corner_radius(crate::theme::RADIUS_MD).min_size(EV::new(78.0, 26.0));
                let r = ui.add(fb);
                let popup = ui.make_persistent_id("file_menu");
                if std::mem::take(&mut self.test_file_menu) {
                    egui::Popup::open_id(ui.ctx(), popup);
                }
                if r.clicked() {
                    egui::Popup::toggle_id(ui.ctx(), popup);
                }
                egui::Popup::from_response(&r).open_memory(None).id(popup).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(r.rect.width()).show(|ui| self.file_menu(ui));
                ui.add_space(4.0);
                // The Start / Back button lives in the application bar above the ribbon (it looked like a tab here).
                // The tabs now have the full width: the top bar is separate.
                // Scrolling remains only for very narrow windows.
                // narrow window: the tabs shrink (smaller minimum width, slightly smaller text) so that
                // all 14 are visible, without scrolling
                let tabs_w = ui.available_width();
                let (tab_min, tab_font, tab_pad) = if tabs_w >= 14.0 * 81.0 {
                    (78.0, None, 6.0)
                } else if tabs_w >= 14.0 * 66.0 {
                    (0.0, None, 5.0)
                } else {
                    (0.0, Some(12.0), 3.0)
                };
                egui::ScrollArea::horizontal().id_salt("ribbon_tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.style_mut().spacing.item_spacing.x = if tab_min > 0.0 { 3.0 } else { 1.0 };
                        ui.style_mut().spacing.button_padding.x = tab_pad;
                        for (i, t) in TABS.iter().enumerate() {
                            let on = self.ribbon_tab == i && mode != RibbonMode::Mini;
                            let t = crate::i18n::tr(t);
                            // clean text-only tab label (professional look, no small icons)
                            let txt_size = if let Some(sz) = tab_font { sz as f32 } else { 13.0 };
                            let mut label = RichText::new(t).size(txt_size);
                            if on {
                                label = label.color(accent()).font(crate::theme::semibold(txt_size));
                            }
                            let b = egui::Button::new(label).fill(if on { accent().gamma_multiply(0.18) } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(crate::theme::RADIUS_LG).min_size(EV::new(tab_min, 28.0));
                    let r = ui.add(b);
                    if on {
                        // rounded underline of the active tab (as in Office / Navisworks 2024)
                        let rr = r.rect;
                        let y = rr.max.y + 2.0;
                        ui.painter().rect_filled(
                            Rect::from_min_max(Pos2::new(rr.min.x + 7.0, y), Pos2::new(rr.max.x - 7.0, y + 2.5)),
                            1.5,
                            accent(),
                        );
                    }
                    if r.double_clicked() {
                        // as in Office: double-click on a tab = Mini / back
                        self.settings.ribbon_mode = if mode == RibbonMode::Mini { RibbonMode::Full } else { RibbonMode::Mini };
                        self.settings.save();
                    } else if r.clicked() {
                        if mode == RibbonMode::Mini {
                            self.settings.ribbon_mode = RibbonMode::Full;
                            self.settings.save();
                        }
                        self.ribbon_tab = i;
                    }
                            }
                        });
                    });
                });
            if mode == RibbonMode::Mini {
                return;
            }
            // hairline between the tab strip and the group cards
            let y = ui.cursor().top() + 1.0;
            ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0_f32, crate::theme::border().gamma_multiply(0.55)));
            ui.add_space(4.0);
            // FIXED height on all tabs (no longer "jumps" when you change tab)
            let h = mode.height();
            // the ribbon fits in the window: the button width (62 px) shrinks automatically on the current
            // tab just enough for everything to fit (minimum RIBBON_MIN_W), and grows back when there is room - no scroll bar
            let avail_w = ui.available_width();
            let wid = egui::Id::unique(("ribbon_btn_w", self.ribbon_tab));
            let w_now: f32 = ui.data(|d| d.get_temp(wid)).unwrap_or(62.0);
            crate::theme::set_ribbon_btn_w(w_now);
            // if it does not fit even with the narrowest buttons: cards fold, from the right, into one button that opens
            // them - the labels stay. Each fold remembers the width the tab needed without it, and opens again there.
            let cid = egui::Id::unique(("ribbon_folds", self.ribbon_tab));
            let mut folds: Vec<Fold> = if mode == RibbonMode::Compact { Vec::new() } else { ui.data(|d| d.get_temp(cid)).unwrap_or_default() };
            if folds.last().is_some_and(|f| avail_w > f.need + 10.0) {
                folds.pop();
                ui.data_mut(|d| d.insert_temp(cid, folds.clone()));
                ui.ctx().request_repaint();
            }
            RIBBON_FIT.with_borrow_mut(|f| *f = RibbonFit { folds: folds.clone(), cards: Vec::new() });
            let out = egui::ScrollArea::horizontal().id_salt("ribbon_scroll").max_height(h + 30.0) /* the cards are taller than `h`: a tighter limit cut their bottom */.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_height(h);
                    ui.set_max_height(h);
                    // the gap between cards separates the groups - not lines
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 1.0);
                    ui.spacing_mut().interact_size.y = 16.0;
                    ui.spacing_mut().button_padding = egui::vec2(6.0, 1.0);
                    // transition when changing tab: the content fades in
                    let now = ui.input(|i| i.time);
                    let fid = egui::Id::unique("ribbon_fade");
                    let (ft, fs): (usize, f64) = ui.data(|d| d.get_temp(fid)).unwrap_or((usize::MAX, 0.0));
                    let start = if ft != self.ribbon_tab { ui.data_mut(|d| d.insert_temp(fid, (self.ribbon_tab, now))); now } else { fs };
                    let alpha = ((now - start) / 0.16).clamp(0.0, 1.0) as f32;
                    if alpha < 1.0 {
                        ui.multiply_opacity(0.25 + 0.75 * alpha);
                        ui.ctx().request_repaint();
                    }
                    // start page: the ribbon is visible, but inactive until a model / project is opened
                    if self.start_screen() {
                        // greyed out toward a tone between background and text (egui fades toward the widget
                        // background, which is white in the Light theme: icons and active buttons vanished)
                        let v = ui.visuals_mut();
                        let mid = v.panel_fill.lerp_to_gamma(v.text_color(), 0.35);
                        v.widgets.noninteractive.weak_bg_fill = mid;
                        ui.disable();
                    }
                    match self.ribbon_tab {
                        0 => {
                            self.ribbon_home(ui);
                            self.ribbon_select(ui);
                            self.visibility_group(ui);
                            self.ribbon_display(ui);
                        }
                        1 => {
                            self.ribbon_select(ui);
                            let has = !self.selected.is_empty();
                            rgroup(ui, "Select Similar", |ui| {
                                if rbtn(ui, "⧉", "Same Type", "Every visible item of the same type as the selection (Revit Family and Type / IFC type)  Ctrl+Shift+A", false, has).clicked() {
                                    self.select_similar(true);
                                }
                                if rbtn(ui, "▦", "Same Category", "Every visible item of the same category / IFC class (all walls, all doors...)", false, has).clicked() {
                                    self.select_similar(false);
                                }
                            });
                            rgroup(ui, "Live Link", |ui| {
                                let on = self.settings.sync_selection;
                                if rbtn(ui, "🔗", "Sync Selection", "Selection follows Revit and Navisworks, both ways:\nselect here and the elements are selected in Revit / Navisworks, and the other way round.\nIn Revit: ManageBIM › Sync Selection. In Navisworks: Tool Add-ins › Sync Selection (once per session).\nThe models must be the same (exported from Revit / IFC from Revit / NWC).", on, true).clicked() {
                                    self.set_sync(!on);
                                }
                                let follow = self.settings.sync_follow;
                                if rbtn(ui, "🎯", "Zoom to It", "Zoom to the elements selected in Revit / Navisworks", follow, on).clicked() {
                                    self.settings.sync_follow = !follow;
                                    self.settings.save();
                                }
                            });
                        }
                        2 => self.ribbon_viewpoint(ui),
                        3 => self.ribbon_review(ui),
                        4 => {
                            self.ribbon_sections(ui);
                            self.ribbon_grids(ui);
                        }
                        5 => self.ribbon_annotation(ui),
                        6 => self.ribbon_bim(ui),
                        7 => self.ribbon_coord(ui),
                        8 => {
                            self.ribbon_models(ui);
                            self.ribbon_relocate(ui);
                        }
                        9 => self.ribbon_render(ui),
                        10 => {
                            self.ribbon_output(ui);
                            self.ribbon_output2(ui);
                        }
                        11 => {
                            self.ribbon_share(ui);
                        }
                        12 => self.ribbon_script(ui),
                        _ => {
                            self.ribbon_view(ui);
                            self.ribbon_view2(ui);
                            self.ribbon_help(ui);
                        }
                    }
                });
            });
            // width fitting for the next frame (only in the mode with labels)
            let cards = RIBBON_FIT.with_borrow_mut(std::mem::take).cards;
            if mode != RibbonMode::Compact && w_now <= RIBBON_MIN_W + 0.5 && out.content_size.x > avail_w + 1.0 {
                if let Some(card) = card_to_fold(&cards, &folds) {
                    folds.push(Fold { card, need: out.content_size.x, icon: cards[card].1.clone() });
                    ui.data_mut(|d| d.insert_temp(cid, folds));
                    ui.ctx().request_repaint();
                }
            }
            if mode != RibbonMode::Compact {
                let content = out.content_size.x.max(1.0);
                // the window width at which the tab had to be narrowed: the buttons grow back only when
                // the window gets bigger. Otherwise groups that change shape with width (Interface: wide
                // slider / "UI 80%") caused a narrow - grow - narrow loop and the View tab flickered.
                let sid = egui::Id::unique(("ribbon_shrunk_at", self.ribbon_tab));
                let shrunk_at: Option<f32> = ui.data(|d| d.get_temp(sid));
                let may_grow = shrunk_at.is_none_or(|a| avail_w > a + 8.0);
                let target = if content > avail_w + 1.0 {
                    ui.data_mut(|d| d.insert_temp(sid, avail_w));
                    (w_now * (avail_w - 4.0) / content).floor().max(RIBBON_MIN_W)
                } else if content < avail_w - 40.0 && w_now < 62.0 && may_grow {
                    if shrunk_at.is_some() {
                        ui.data_mut(|d| d.remove::<f32>(sid));
                    }
                    (w_now + 2.0).min(62.0)
                } else {
                    w_now
                };
                if (target - w_now).abs() >= 1.0 {
                    ui.data_mut(|d| d.insert_temp(wid, target));
                    ui.ctx().request_repaint();
                }
            }
            crate::theme::set_ribbon_btn_w(62.0);
        });
    }

    pub(super) fn panel_btn(&mut self, ui: &mut egui::Ui, p: Panel, icon: &str, label: &str, tip: &str) {
        if rbtn(ui, icon, label, tip, self.panel_shown(p), true).clicked() {
            self.settings.layout.toggle(p);
        }
    }

    pub(super) fn ribbon_home(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Project", |ui| {
            if rbtn(ui, "📂", "Open", "Open a model (replaces the scene)  Ctrl+O", false, true).clicked() {
                self.request_path(Purpose::OpenModel { append: false });
            }
            if rbtn(ui, "📐", "Draft preview", "Preview a DWG or DXF drawing in its own window before bringing it into the 3D view (layers, zoom, pan)", self.cad2d.open, true).clicked() {
                self.cad2d.open = !self.cad2d.open;
            }
            if rbtn(ui, "➕", "Append", "Append a model to the federated scene", false, true).clicked() {
                self.request_path(Purpose::OpenModel { append: true });
            }
            if rbtn(ui, "💾", "Save", "Save the project  Ctrl+S (.bimr, or the .bimd it was opened from)", false, true).clicked() {
                self.save_now();
            }
            if rbtn(ui, "📦", "Publish", "Publish .bimd: the project and all models in one file (like Navisworks NWD)", false, self.loaded_models().next().is_some()).clicked() {
                self.request_path(Purpose::PublishBimd);
            }
            // Refresh: highlighted when one of the loaded files changed on disk
            let has_models = self.loaded_models().next().is_some();
            let n_changed = self.changed_files.len();
            let label = if n_changed > 0 { format!("Refresh ({n_changed})") } else { "Refresh".to_string() };
            let tip = if n_changed > 0 {
                let names: Vec<String> = self.changed_files.iter().filter_map(|i| self.models.get(*i).cloned().flatten()).map(|m| m.name.clone()).collect();
                format!("Modified on disk: {}\nClick (F5) to reload them. Shift+click (Ctrl+F5) reloads all models.", names.join(", "))
            } else {
                "Reload the models whose files changed on disk  F5\nShift+click reloads all models  Ctrl+F5".to_string()
            };
            let r = rbtn(ui, "⟳", &label, &tip, n_changed > 0, has_models && self.loads.is_empty());
            if r.clicked() {
                let force = ui.input(|i| i.modifiers.shift);
                self.refresh_models(force);
            }
            self.panel_btn(ui, Panel::Project, "📁", "Models", "Project & Model Properties (location, files, history)");
        });
    }

    pub(super) fn ribbon_select(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Select & Search", |ui| {
            if rbtn(ui, "👆", "Select", "Selection tool (Esc)", self.tool == Tool::Select, true).clicked() {
                self.cur_measure.clear();
                self.tool = Tool::Select;
            }
            if rbtn(ui, "⬚", "Window", "Window selection: drag left -> right = items fully inside, right -> left = items touching (Ctrl adds). Middle / Shift-drag still pans", self.tool == Tool::Window, true).clicked() {
                self.cur_measure.clear();
                self.tool = if self.tool == Tool::Window { Tool::Select } else { Tool::Window };
            }
            if rbtn(ui, "⬚", "Select All", "Select every visible element  Ctrl+A", false, true).clicked() {
                let all = self.all_ids();
                self.apply(Action::Select(all, false));
            }
            let has = !self.selected.is_empty();
            if rbtn(ui, "🔲", "Clear", "Clear the selection", false, has).clicked() {
                self.clear_selection();
            }
            self.panel_btn(ui, Panel::Find, "🔍", "Find Items", "Search by any property, save as search set  Ctrl+F");
            self.panel_btn(ui, Panel::Sets, "📋", "Sets", "Selection & search sets");
        });
    }

    pub(super) fn ribbon_display(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Display", |ui| {
            self.panel_btn(ui, Panel::Tree, "🌲", "Tree", "Selection tree");
            self.panel_btn(ui, Panel::PropTree, "🔎", "Prop Tree", "Browse all properties of all models");
            self.panel_btn(ui, Panel::Properties, "ℹ", "Properties", "Properties of the selected element");
            self.panel_btn(ui, Panel::Profiler, "🎨", "Profiler", "Appearance Profiler: colour the model by any property");
            // the lines and texts of DWG / DXF drawings, like Display > Lines / Text in Navisworks
            let has_lines = self.loaded_models().any(|(_, m)| m.lines.is_some());
            if rbtn(ui, "📏", "Lines", "Show / hide the lines of DWG / DXF drawings (lines, arcs, polylines, hatches, dimensions)", self.show_lines, has_lines).clicked() {
                self.show_lines = !self.show_lines;
            }
            let has_text = self.loaded_models().any(|(_, m)| m.lines.as_ref().is_some_and(|l| !l.texts.is_empty()));
            if rbtn(ui, "🔤", "Text", "Show / hide the texts of DWG / DXF drawings", self.show_text, has_text).clicked() {
                self.show_text = !self.show_text;
            }
        });
    }

    pub(super) fn visibility_group(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Visibility", |ui| {
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            if rbtn(ui, "🚫", "Hide", "Hide selection (H)", false, !sel.is_empty()).clicked() {
                self.apply(Action::Hide(sel.clone()));
            }
            if rbtn(ui, "◎", "Hide Unsel.", "Hide everything not selected (I)", false, !sel.is_empty()).clicked() {
                self.apply(Action::Isolate(sel.clone()));
            }
            if rbtn(ui, "👁", "Unhide All", "Show all hidden elements", false, true).clicked() {
                self.apply(Action::ShowAll);
                self.clash.focus = None;
            }
        });
    }

    pub(super) fn ribbon_viewpoint(&mut self, ui: &mut egui::Ui) {
        let bb = self.scene_aabb();
        rgroup(ui, "Navigation Mode", |ui| {
            if rbtn(ui, "🔄", "Orbit", "Orbit: left-drag rotates around the point under the cursor", self.nav == NavMode::Orbit, true).clicked() {
                self.nav = NavMode::Orbit;
            }
            if rbtn(ui, "✋", "Pan", "Pan: left-drag moves the model sideways", self.nav == NavMode::Pan, true).clicked() {
                self.nav = NavMode::Pan;
            }
            if rbtn(ui, "🚶", "Walk", "Walk: drag up / down, W A S D / arrows", self.nav == NavMode::Walk, true).clicked() {
                self.nav = NavMode::Walk;
            }
            // All controls are fixed-size buttons; the settings change in the popup.
            let spd = rbtn(ui, "⏩", &format!("{:.1}", self.settings.walk_speed), "Walk speed (m/s)", false, true);
            let sid = ui.make_persistent_id("walk_speed_pop");
            if spd.clicked() {
                egui::Popup::toggle_id(ui.ctx(), sid);
            }
            egui::Popup::from_response(&spd).open_memory(None).id(sid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(spd.rect.width()).show(|ui| {
                ui.set_min_width(220.0);
                let mut v = self.settings.walk_speed;
                ui.label(crate::i18n::tr("Walk speed"));
                if ui.add(egui::Slider::new(&mut v, 0.2..=20.0).logarithmic(true).suffix(" m/s").max_decimals(1)).changed() {
                    self.settings.walk_speed = v;
                }
                ui.horizontal(|ui| {
                    for (n, x) in [("Slow", 0.7), ("Normal", 1.4), ("Fast", 4.0)] {
                        if ui.button(crate::i18n::tr(n)).clicked() {
                            self.settings.walk_speed = x;
                        }
                    }
                });
                if (self.settings.walk_speed - self.walk_saved).abs() > 1e-4 {
                    self.walk_saved = self.settings.walk_speed;
                    self.settings.save();
                }
            });
            if rbtn(ui, "⬇", "Gravity", "Walk on floors and stairs at eye height", self.settings.gravity, true).clicked() {
                self.settings.gravity = !self.settings.gravity;
                if self.settings.gravity { self.nav = NavMode::Walk; }
                self.settings.save();
            }
            if rbtn(ui, "▣", "Collision", "Stop at walls and objects", self.settings.collision, true).clicked() {
                self.settings.collision = !self.settings.collision;
                if self.settings.collision { self.nav = NavMode::Walk; }
                self.settings.save();
            }
            let eye = rbtn(ui, "👁", &format!("{:.2}", self.settings.eye_height), "Eye height (m)", false, true);
            let eid = ui.make_persistent_id("eye_pop");
            if eye.clicked() {
                egui::Popup::toggle_id(ui.ctx(), eid);
            }
            egui::Popup::from_response(&eye).open_memory(None).id(eid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(eye.rect.width()).show(|ui| {
                ui.set_min_width(180.0);
                let mut h = self.settings.eye_height;
                if ui.add(egui::Slider::new(&mut h, 0.5..=3.0).suffix(" m")).changed() {
                    self.settings.eye_height = h;
                    self.settings.save();
                }
            });
        });
        rgroup(ui, "Walk Path", |ui| {
            let drawing = self.tool == Tool::WalkPath;
            if rbtn(ui, "✏", "Draw", "Draw a walk path: click points on the floor, double-click / Enter to finish, Backspace to undo a point", drawing, self.loaded_models().next().is_some()).clicked() {
                self.path_run = None;
                self.tool = if drawing { Tool::Select } else { Tool::WalkPath };
                if !drawing {
                    self.nav = NavMode::Walk;
                }
            }
            let ok = self.walk_path.len() >= 2;
            let playing = self.path_run.as_ref().map(|r| !r.paused).unwrap_or(false);
            if rbtn(ui, if playing { "⏸" } else { "▶" }, if playing { "Pause" } else { "Play" }, "Walk along the path at the walk speed, looking ahead (Space)", playing, ok).clicked() {
                self.walk_path_play();
            }
            if rbtn(ui, "⏹", "Stop", "Stop walking the path (Esc)", false, self.path_run.is_some()).clicked() {
                self.walk_path_stop();
            }
            if rbtn(ui, "🎞", "To Animation", "Save the path as an animation (Animator) - edit it, play it or export a video", false, ok).clicked() {
                self.walk_path_to_animation();
            }
            if rbtn(ui, "🧭", "To Navisworks", "Send the path to Navisworks: ManageBIM › Walk path there turns it into a viewpoint animation (Saved Viewpoints) at the same walk speed and eye height", false, ok).clicked() {
                self.send_walk_path_to_navisworks();
            }
            if rbtn(ui, "🗑", "Clear", "Delete the walk path", false, !self.walk_path.is_empty()).clicked() {
                self.walk_path.clear();
                self.path_run = None;
            }
        });
        rgroup(ui, "Projection", |ui| {
            if rbtn(ui, "🔭", "Perspective", "Perspective camera", !self.cam.ortho, true).clicked() {
                self.cam.ortho = false;
            }
            if rbtn(ui, "⬚", "Orthographic", "Orthographic (parallel) camera - no perspective distortion", self.cam.ortho, true).clicked() {
                self.cam.ortho = true;
            }
        });
        rgroup(ui, "Home", |ui| {
            if rbtn(ui, "🏠", "Home", "Go to the Home view (Home key)", false, true).clicked() {
                self.go_home();
            }
            if rbtn(ui, "📌", "Set Home", "Save the current view as Home (stored in the .bimr project)", self.home.is_some(), true).clicked() {
                self.home = Some(self.cam);
                self.toast("Current view set as Home.");
            }
        });
        rgroup(ui, "Navigate", |ui| {
            if rbtn(ui, "⛶", "Zoom All", "Zoom to the whole model", false, true).clicked() {
                let mut t = self.cam;
                t.fit(&bb);
                self.fly_to(t);
            }
            if rbtn(ui, "🎯", "Focus", "Focus on the selection (F)", false, !self.selected.is_empty()).clicked() {
                let s: Vec<ElemId> = self.selected.iter().copied().collect();
                self.apply(Action::Focus(s));
            }
        });
        rgroup(ui, "Standard Views", |ui| {
            for (n, ic, yaw, pitch) in [("Top", "⏶", FRAC_PI_2, -1.55), ("Front", "⏹", FRAC_PI_2, 0.0), ("Right", "⏵", PI, 0.0), ("Back", "⏺", -FRAC_PI_2, 0.0), ("Left", "⏴", 0.0, 0.0), ("Iso", "🔭", FRAC_PI_4, -0.6)] {
                if rbtn(ui, ic, n, &format!("{}: {}", crate::i18n::tr("Standard view"), crate::i18n::tr(n)), false, true).clicked() {
                    let mut t = self.cam;
                    t.set_view(yaw, pitch, &bb);
                    self.fly_to(t);
                }
            }
        });
        rgroup(ui, "Saved Viewpoints", |ui| {
            if rbtn(ui, "📷", "Save View", "Save the current view as a viewpoint", false, true).clicked() {
                self.save_viewpoint();
                self.open_panel(Panel::Viewpoints);
            }
            self.panel_btn(ui, Panel::Viewpoints, "🖼", "Viewpoints", "Saved viewpoints");
        });
        rgroup(ui, "Camera", |ui| {
            let fov = rbtn(ui, "◎", &format!("{:.0}°", self.cam.fov_deg), "Field of view", false, true);
            let id = ui.make_persistent_id("fov_pop");
            if fov.clicked() {
                egui::Popup::toggle_id(ui.ctx(), id);
            }
            egui::Popup::from_response(&fov).open_memory(None).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(fov.rect.width()).show(|ui| {
                ui.set_min_width(200.0);
                ui.add(egui::Slider::new(&mut self.cam.fov_deg, 25.0..=90.0).suffix("°"));
            });
        });
    }

    pub(super) fn ribbon_review(&mut self, ui: &mut egui::Ui) {
        self.ribbon_redline(ui);
        rgroup(ui, "Measure", |ui| {
            for (k, ic, n) in [(MeasureKind::PointToPoint, "📏", "Point-Point"), (MeasureKind::Polyline, "〰", "Polyline"), (MeasureKind::Angle, "∠", "Angle"), (MeasureKind::Area, "⬛", "Area")] {
                let on = self.tool == Tool::Measure(k);
                if rbtn(ui, ic, n, k.label(), on, true).clicked() {
                    self.cur_measure.clear();
                    self.tool = if on { Tool::Select } else { Tool::Measure(k) };
                }
            }
            if rbtn(ui, "🗑", "Clear", "Delete all measurements", false, !self.measures.is_empty()).clicked() {
                self.measures.clear();
                self.cur_measure.clear();
            }
            self.panel_btn(ui, Panel::Measure, "📊", "List", "Measurements panel");
        });
        // as in Navisworks (Measure > Transform): relocation with points picked in the model
    }

    pub(super) fn ribbon_relocate(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Relocate", |ui| {
            let cur = self.xform.as_ref().map(|x| x.mode);
            let has = self.loaded_models().next().is_some();
            for (m, ic, n, tip) in [
                (crate::app::XformMode::Move, "✥", "Move", "Move a model point to point (snaps to corners)"),
                (crate::app::XformMode::Rotate, "⟳", "Rotate", "Rotate a model about a picked point (current direction -> new direction)"),
                (crate::app::XformMode::Align, "⇥", "Align", "Align a face of a model against a target face (rotation in plan + placing it on the face)"),
            ] {
                if rbtn(ui, ic, n, tip, cur == Some(m), has).clicked() {
                    if cur == Some(m) {
                        self.xform = None;
                    } else {
                        let sel = self.relocate_selection;
                        self.xform_start(m, sel);
                    }
                }
            }
            let sel = rbtn(ui, "◎", if self.relocate_selection { "Selection" } else { "Model" }, "Relocate: whole model or only the selection", false, true);
            let sid = ui.make_persistent_id("reloc_sel_pop");
            if sel.clicked() {
                egui::Popup::toggle_id(ui.ctx(), sid);
            }
            egui::Popup::from_response(&sel).open_memory(None).id(sid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(sel.rect.width()).show(|ui| {
                ui.set_min_width(180.0);
                if ui.selectable_label(!self.relocate_selection, crate::i18n::tr("Model")).clicked() {
                    self.relocate_selection = false;
                    ui.close();
                }
                if ui.selectable_label(self.relocate_selection, crate::i18n::tr("Selection")).clicked() {
                    self.relocate_selection = true;
                    ui.close();
                }
            });
        });
    }

    pub(super) fn ribbon_sections(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Sectioning", |ui| {
            let sec = self.section.enabled;
            if rbtn(ui, "✂", "Enable", "Turn sectioning on / off", sec, true).clicked() {
                self.section.enabled = !sec;
                if !sec {
                    self.init_section_defaults();
                    self.open_panel(Panel::Section);
                }
            }
            if rbtn(ui, "⬚", "Fit Section", "Section box around the selected elements, and zoom to them (also: right-click > Section box around selection)", false, !self.selected.is_empty()).clicked() {
                self.section_to_selection();
            }
            if rbtn(ui, "▣", "Model box", "Section box around the whole model - stretch it with the arrows on its faces (like Revit)", false, self.loaded_models().next().is_some()).clicked() {
                let bb = self.scene_aabb();
                if bb.is_valid() {
                    self.section.enabled = true;
                    self.section.mode = SectionMode::Box;
                    self.section.bmin = (bb.min - Vec3::splat(0.3)).to_array();
                    self.section.bmax = (bb.max + Vec3::splat(0.3)).to_array();
                    self.sec.level = None;
                }
            }
            if rbtn(ui, "🔗", "Follow", "Section box follows the selection: every time you select elements the box fits around them (the camera stays)", self.section_follow, true).clicked() {
                self.section_follow = !self.section_follow;
                self.section_sel_sig = 0;
            }
            self.panel_btn(ui, Panel::Section, "⚙", "Planes", "Section planes & box");
            // box outline on/off (before, there was a „Hide section box" checkbox that did the opposite)
            if rbtn(ui, "▣", "Box outline", "Show the outline of the section box and its face arrows in 3D. The cut and all exports stay active when it is off.", self.settings.show_section_box, true).clicked() {
                self.settings.show_section_box = !self.settings.show_section_box;
                self.settings.save();
            }
            // the exports (DWG / PDF / Title Block / Overlay / Preview) are ONLY in the Annotation tab
        });
        // quick access: the level, up / down, level box or plan cut
        let levels = self.scene_grids().levels;
        if !levels.is_empty() {
            rgroup(ui, "Level", |ui| {
                let li = self.sec.level.unwrap_or(0).min(levels.len() - 1);
                let cur = &levels[li].0;
                let lev = rbtn(ui, "▤", cur, "Current level (click to choose)", false, true);
                let lid = ui.make_persistent_id("rib_lev_pop");
                if lev.clicked() {
                    egui::Popup::toggle_id(ui.ctx(), lid);
                }
                egui::Popup::from_response(&lev).open_memory(None).id(lid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(lev.rect.width()).show(|ui| {
                    ui.set_min_width(180.0);
                    for (i, l) in levels.iter().enumerate().rev() {
                        if ui.selectable_label(self.sec.level == Some(i), &l.0).clicked() {
                            self.section_level_box(i);
                            ui.close();
                        }
                    }
                });
                if rbtn(ui, "▼", "Below", "Level below (PgDn)", false, true).clicked() {
                    self.section_level_step(-1);
                }
                if rbtn(ui, "▲", "Above", "Level above (PgUp)", false, true).clicked() {
                    self.section_level_step(1);
                }
                if rbtn(ui, "▣", "Box", "Section box on this level (floor to next)", false, true).clicked() {
                    self.section_level_box(li);
                }
                if rbtn(ui, "✂", "Cut", "Plan cut at the current height", false, true).clicked() {
                    self.section_plan_cut(li, self.sec.plan_cut_h);
                }
                if rbtn(ui, "👁", "Isolate", "Only this level's items", false, true).clicked() {
                    self.isolate_level(li);
                }
            });
        }
        self.visibility_group(ui);
    }

    /// The Annotation tab: everything about the 2D drawing of the section - DWG / PDF export,
    /// annotations (dimensions, levels, grids, hatch) and the small preview, easy to find.
    pub(super) fn ribbon_annotation(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Cut & Export", |ui| {
            if rbtn(ui, "📐", "Cut to DWG", "Export the section cut as 2D lines (DWG / DXF), one layer per element type - with hatching, dimension chains, levels and tags", false, self.section.enabled).clicked() {
                self.cad_sheet = false;
                self.request_path(Purpose::ExportSectionCad);
            }
            if rbtn(ui, "📄", "Cut on Sheet", "The same cut on a drawing sheet (A3 - A0) at a standard scale, with frame and title block (DWG / DXF)", false, self.section.enabled).clicked() {
                self.cad_sheet = true;
                self.request_path(Purpose::ExportSectionCad);
            }
            if rbtn(ui, "📄", "Cut to PDF", "Export the cut as a vector PDF sheet (A3 - A0) with title block, at the exact cut position", false, self.section.enabled || self.settings.cad_view != crate::app::CadView::Current).clicked() {
                self.request_path(Purpose::ExportSectionPdf);
            }
            if rbtn(ui, "🗺", "2D Preview", "Small closable map-style preview of the cut, before exporting", self.sec.preview_open, self.section.enabled).clicked() {
                self.sec.preview_open = !self.sec.preview_open;
            }
            let box_on = self.section.enabled && self.section.mode == SectionMode::Box;
            if rbtn(ui, "◫", "Multi view", "Several views of the section box on one drawing, like an Inventor sheet: choose the views (Front, Right, Back, Left, Top, Bottom) and the spacing, see the preview, then export DWG / DXF at 1:1 in model space (Front stays in real coordinates) or a PDF sheet.", self.mv_open, box_on).clicked() {
                self.mv_open = !self.mv_open;
            }
        });
        rgroup(ui, "Cut View", |ui| {
            let box_on = self.section.enabled && self.section.mode == SectionMode::Box;
            if rbtn(ui, "🟩", "Pick face", "Click a face of the section box in the 3D view (it turns light green): the 2D drawing is made from that face - Top, Bottom, Front, Back, Left or Right. Esc cancels.", self.face_pick, box_on).clicked() {
                self.face_pick = !self.face_pick;
            }
            let cur = self.settings.cad_view;
            egui::ComboBox::from_id_salt("annot_cut_view").selected_text(crate::i18n::tr(cur.label())).show_ui(ui, |ui| {
                for v in crate::app::CadView::ALL {
                    let label = crate::i18n::tr(v.label());
                    let mut tmp = v;
                    if ui.selectable_value(&mut tmp, cur, crate::i18n::tr(label)).clicked() {
                        self.settings.cad_view = v;
                        // the highlight does not turn on automatically - only the user turns it on
                        if v != crate::app::CadView::Current {
                            self.settings.cad_view_pos = 0.0;
                        }
                        self.settings.save();
                    }
                }
            });
        });
        rgroup(ui, "Annotations", |ui| {
            if rbtn(ui, "✏", "Title Block", "Edit the title block, sheet format (A3 - A0) and scale", self.title_block_open, true).clicked() {
                self.title_block_open = !self.title_block_open;
            }
            // Grids / Levels are toggled in the „Grids & Levels" group (Home / Sections), not here.
            if rbtn(ui, "▤", "Filled cuts", "Cut faces drawn solid and hatched (closed solids), instead of seeing inside the elements", self.sec.caps, true).clicked() {
                self.sec.caps = !self.sec.caps;
            }
            if rbtn(ui, "✎", "Annotate", "Annotations in the exported DWG / PDF cut: hatch, element tags, grids, levels - off = only the cut outline (one layer per element type)", self.cad_annotate, true).clicked() {
                self.cad_annotate = !self.cad_annotate;
            }
            if rbtn(ui, "▨", "Hatch", "Hatch the cut materials (filled contours) in the exported DWG / PDF cut - off = clean outline", self.cad_hatch, true).clicked() {
                self.cad_hatch = !self.cad_hatch;
            }
            if rbtn(ui, "📐", "Dimensions", "Include dimension chains (mm / m) in the exported DWG / PDF cut", self.cad_dims, true).clicked() {
                self.cad_dims = !self.cad_dims;
            }
            if rbtn(ui, "≡", "Levels in Cut", "Include level lines and elevation labels in the exported DWG / PDF cut", self.cad_levels, true).clicked() {
                self.cad_levels = !self.cad_levels;
            }
            if rbtn(ui, "🗺", "DWG Overlay", "Lay a 2D drawing (DWG / DXF) over the model at a level: compare the plan with the model", self.overlay_open, true).clicked() {
                self.overlay_open = !self.overlay_open;
            }
        });
    }

    /// All the BIM commands (IFC, IDS, classification, data, exchange) in a single tab.
    pub(super) fn ribbon_bim(&mut self, ui: &mut egui::Ui) {
        let has = self.loaded_models().next().is_some();
        rgroup(ui, "IFC export", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("MVD").small().weak()).on_hover_text(crate::i18n::tr("Model View Definition: which properties are written to the IFC file"));
                egui::ComboBox::from_id_salt("bim_mvd").width(180.0).selected_text(self.settings.ifc_mvd.code()).show_ui(ui, |ui| {
                    for m in crate::ifc_mvd::Mvd::ALL {
                        if ui.selectable_value(&mut self.settings.ifc_mvd, m, crate::i18n::tr(m.label())).on_hover_text(crate::i18n::tr(m.tip())).clicked() {
                            self.settings.save();
                        }
                    }
                });
            });
            if rbtn(ui, "fmt:IFC", "Export IFC", "Export all visible items to IFC4 (geometry, colours, levels, GUIDs, properties). The MVD above selects which properties are written.", false, has).clicked() {
                self.ifc_selection = false;
                self.request_path(Purpose::ExportIfc);
            }
            if rbtn(ui, "fmt:IFC", "Selection IFC", "Export only the selected items to IFC4", false, !self.selected.is_empty()).clicked() {
                self.ifc_selection = true;
                self.request_path(Purpose::ExportIfc);
            }
            if rbtn(ui, "🗺", "Map classes", "IFC Mapping: map non-IFC categories (STEP, OBJ, glTF, DWG) to an IFC class and type before export, like in Revit. Import / export the table as CSV.", self.ifc_map_open, true).clicked() {
                self.ifc_map_open = !self.ifc_map_open;
            }
        });
        rgroup(ui, "Classification", |ui| {
            if rbtn(ui, "🏷", "bSDD", "Classification: search the buildingSMART Data Dictionary online or the local Uniclass / OmniClass catalogue and assign codes to the selected elements (exported to IFC)", self.class_open, true).clicked() {
                self.class_open = !self.class_open;
            }
            if rbtn(ui, "📋", "IDS check", "Check the model against buildingSMART IDS requirements (Model Checker)", false, has).clicked() {
                self.open_panel(crate::layout::Panel::Check);
            }
            if rbtn(ui, "📥", "Import IDS", "Load an IDS (.ids) requirements file", false, true).clicked() {
                self.request_path(Purpose::ImportCheckRules);
            }
        });
        rgroup(ui, "Data / COBie", |ui| {
            if rbtn(ui, "🏷", "Properties", "Property editor: pick elements and add your own properties, or fill the standard IFC property sets (Pset_WallCommon, Pset_DoorCommon, manufacturer, warranty...) - all exported to IFC with the correct data types", self.pe.open, has).clicked() {
                if self.pe.open {
                    self.pe.open = false;
                } else {
                    self.open_prop_editor();
                }
            }
            if rbtn(ui, "📥", "Import Props", "Write properties onto elements from Excel / CSV, matched by GlobalId / Name", false, has).clicked() {
                self.request_path(Purpose::ImportUserProps);
            }
            if rbtn(ui, "📤", "Export Props", "Excel template: one row per element with its properties", false, has).clicked() {
                self.request_path(Purpose::ExportUserProps);
            }
            if rbtn(ui, "🏗", "COBie", "COBie 2.4 handover workbook (xlsx)", false, has).clicked() {
                self.request_path(Purpose::ExportCobie);
            }
            if rbtn(ui, "📊", "Quantities", "Count, volume, areas, lengths by any property - export to Excel", false, has).clicked() {
                self.open_panel(crate::layout::Panel::Quantities);
            }
        });
        rgroup(ui, "Open standards", |ui| {
            if rbtn(ui, "fmt:GLB", "Export GLB", "Export to glTF binary for Blender / Rhino / Twinmotion: colours, materials, hierarchy and BIM properties", false, has).clicked() {
                self.ifc_selection = !self.selected.is_empty();
                self.request_path(Purpose::ExportGlb);
            }
            if rbtn(ui, "fmt:BCF", "Import BCF", "Import BCF 2.1 / 3.0 issues (Revit, ACC, Solibri, BIMcollab)", false, true).clicked() {
                self.request_path(Purpose::ImportBcf);
            }
            if rbtn(ui, "📷", "Import VP", "Import viewpoints exported from Navisworks", false, true).clicked() {
                self.request_path(Purpose::ImportNavisXml);
            }
            if rbtn(ui, "📋", "Sets", "Import / export selection and search sets (Navisworks XML)", false, true).clicked() {
                self.request_path(Purpose::ExportNavisSets);
            }
        });
    }

    pub(super) fn ribbon_coord(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Coordination", |ui| {
            self.panel_btn(ui, Panel::Clash, "⚠", "Clash", "Clash Detective — clashes are shown only while this panel is visible");
            if rbtn(ui, "🗺", "Clash Map", "2D top view of all clashes with move suggestions and editable comments", self.show_clash_map, true).clicked() {
                self.show_clash_map = !self.show_clash_map;
            }
            self.panel_btn(ui, Panel::Check, "✔", "Checker", "Model Checker: check properties and data against rules or a buildingSMART IDS file - results to Excel / BCF");
            self.panel_btn(ui, Panel::TimeLiner, "📅", "TimeLiner", "4D schedule and simulation");
        });
        rgroup(ui, "Project status", |ui| {
            let has_models = self.loaded_models().next().is_some();
            if rbtn(ui, "📊", "Dashboard", "Project summary: models, clashes, issues, checks, levels - export as a PDF or Word report", self.dash_open, true).clicked() {
                self.dash_open = !self.dash_open;
                self.dash = None;
                self.dash_view = None;
                self.dash_opts = None;
            }
            if rbtn(ui, "🧭", "Review", "Assistant review: the steps proposed by the rules of the application or by an AI assistant wait here for your approval - nothing changes until you approve", self.review_open || self.review.pending() > 0, has_models).clicked() {
                self.review_open = !self.review_open;
            }
            if rbtn(ui, "🩺", "Health", "Model health: a score from 0 to 100 and a grade for every model, what to fix first, and the trend between versions", self.health_open, has_models).clicked() {
                self.health_open = !self.health_open;
            }
        });
        self.coord_ribbon(ui);
    }

    pub(super) fn ribbon_models(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Models", |ui| {
            self.panel_btn(ui, Panel::Quantities, "📊", "Quantities", "Quantification: count, volume, areas, lengths grouped by any property - export to Excel");
            self.panel_btn(ui, Panel::Compare, "⚖", "Compare", "Compare two versions of a model: removed, added, moved / reshaped and changed-property elements");
            self.panel_btn(ui, Panel::Coords, "📐", "Coordinates", "Move / rotate models and elements (with Reset)");
            self.panel_btn(ui, Panel::Project, "📁", "Project", "Project & Model Properties");
            if rbtn(ui, "📦", "Export .bimc", "Write a .bimc cache next to every loaded model", false, true).clicked() {
                self.export_all_caches();
            }
        });
        rgroup(ui, "Scan", |ui| {
            let has_cloud = self.loaded_models().any(|(_, m)| m.cloud.is_some());
            if rbtn(ui, "☁", "Scan vs Model", "As-built check: compare the model with the point cloud (E57 / LAS) - built, partial, missing, not scanned; colours and Excel report", self.asbuilt_open, has_cloud).clicked() {
                self.asbuilt_open = !self.asbuilt_open;
            }
        });
    }

    pub(super) fn ribbon_render(&mut self, ui: &mut egui::Ui) {
        self.style_group(ui);
        rgroup(ui, "Ray Trace", |ui| {
            if rbtn(ui, "✨", "Ray Trace", "Interactive Ray Trace: the 3D view is path traced on the graphics card - soft shadows, reflections, sky light, materials. It refines while the camera stands still (half resolution while moving) and is denoised when it is done, like Navisworks.", self.rt.on, self.loaded_models().next().is_some()).clicked() {
                self.toggle_raytrace();
            }
        });
        rgroup(ui, "Presentation", |ui| {
            let on = self.panel_shown(Panel::Animation);
            if rbtn(ui, "🎞", "Animations", "Animations: Record, Orbit 360°, viewpoints, 4D - play them and export video", on, true).clicked() {
                if on {
                    self.settings.layout.close(Panel::Animation);
                } else {
                    self.open_panel(Panel::Animation);
                }
            }
            // its own window, full height: the material list is long and wide
            if rbtn(ui, "🎨", "Materials", "Material library, image textures & assignments", self.mats.window, true).clicked() {
                self.mats.window = !self.mats.window;
                if self.mats.window && self.panel_shown(Panel::Render) && self.render_subtab == 1 {
                    // the same editor does not stay open in two places
                    self.render_subtab = 0;
                }
            }
            if rbtn(ui, "💡", "Show Mat.", "Show render materials in the viewport", self.materials_on, true).clicked() {
                self.materials_on = !self.materials_on;
                self.materials_changed();
            }
        });
        rgroup(ui, "Textures", |ui| {
            if rbtn(ui, "📥", "Images", "Import PNG / JPG images as new texture materials", false, true).clicked() {
                self.render_subtab = 1;
                self.open_panel(Panel::Render);
                self.request_path(Purpose::ImportTextures);
            }
            if rbtn(ui, "📥", "Import Lib", "Import materials into your library: a PBR pack .zip (ambientCG, freepbr, Poly Haven...), a .bimmat library or an Excel / CSV list - saved for every project", false, true).clicked() {
                self.request_path(Purpose::ImportMaterials);
            }
            if rbtn(ui, "📤", "Export Lib", "Export the material library (.bimmat)", false, true).clicked() {
                self.request_path(Purpose::ExportMaterials);
            }
        });
        rgroup(ui, "Output", |ui| {
            if rbtn(ui, "🖼", "Image", "Render the current view to PNG", false, true).clicked() {
                self.request_path(Purpose::RenderImage);
            }
            if rbtn(ui, "◎", "Path trace", "Progressive path traced image: preview, samples, time limit, Cancel, export PNG", false, true).clicked() {
                self.pt.open = true;
            }
            if rbtn(ui, "💡", "Lighting", "Create point / spot / distant lights, set their power (lux) and range, place and move them in the 3D view", false, true).clicked() {
                self.render_subtab = 2;
                self.open_panel(Panel::Render);
            }
            if rbtn(ui, "🎞", "Video", "Animations and video export", false, true).clicked() {
                self.open_panel(Panel::Animation);
            }
        });
    }

    pub(super) fn ribbon_output(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Clash Reports", |ui| {
            let can = !self.clash.tests.is_empty();
            if rbtn(ui, "📄", "HTML", "Export the clash report of the current test (HTML)", false, can).clicked() {
                self.request_path(Purpose::ExportClashHtml);
            }
            if rbtn(ui, "📊", "CSV", "Export the clash report of the current test (CSV)", false, can).clicked() {
                self.request_path(Purpose::ExportClashCsv);
            }
            if rbtn(ui, "📄", "PDF", "Export the clash report of the current test as a professional PDF sheet with title block", false, can).clicked() {
                self.request_path(Purpose::ExportClashPdf);
            }
        });
        rgroup(ui, "Navisworks", |ui| {
            if rbtn(ui, "📷", "Viewpoints", "Export viewpoints with markups, comments and section box to Navisworks", false, !self.viewpoints.is_empty()).clicked() {
                self.request_path(Purpose::ExportNavisXml);
            }
            if rbtn(ui, "⚠", "Clash Tests", "Export clash tests and sets to Navisworks", false, !self.clash.tests.is_empty()).clicked() {
                self.request_path(Purpose::ExportNavisClash);
            }
        });
        // the open formats here too (not only in the BIM tab), with file format icons
        let has = self.loaded_models().next().is_some();
        rgroup(ui, "Open standards", |ui| {
            if rbtn(ui, "fmt:IFC", "IFC", "Export all visible items to IFC4 (MVD from the BIM tab). With a selection: only the selected items.", false, has).clicked() {
                self.ifc_selection = !self.selected.is_empty();
                self.request_path(Purpose::ExportIfc);
            }
            if rbtn(ui, "fmt:GLB", "GLB", "glTF binary for Blender / Rhino / Twinmotion / Unreal: colours, materials, hierarchy and BIM properties", false, has).clicked() {
                self.ifc_selection = !self.selected.is_empty();
                self.request_path(Purpose::ExportGlb);
            }
        });
    }

    pub(super) fn ribbon_share(&mut self, ui: &mut egui::Ui) {
        let has = self.loaded_models().next().is_some();
        let what = crate::i18n::tr(if self.selected.is_empty() { "all visible items" } else { "the selected items" });
        rgroup(ui, "Web", |ui| {
            if rbtn(ui, "🌐", "Web viewer", &crate::i18n::tr("One .html file with {what}: 3D view, tree, search, properties, hide / isolate, X-ray.\nOpens in Chrome / Edge / Firefox / Safari, offline, nothing to install.").replace("{what}", what), false, has).clicked() {
                self.web_selection = !self.selected.is_empty();
                self.web_light = false;
                self.request_path(Purpose::ExportWeb);
            }
            if rbtn(ui, "📱", "For phones", &crate::i18n::tr("The same web viewer with {what}, lighter: a large model is simplified to at most {n} million triangles (the same shapes, less detail), so a phone on site turns it smoothly and downloads it faster.").replace("{what}", what).replace("{n}", &format!("{:.1}", crate::web::PHONE_TRIANGLES as f64 / 1e6)), false, has).clicked() {
                self.web_selection = !self.selected.is_empty();
                self.web_light = true;
                self.request_path(Purpose::ExportWeb);
            }
        });
        // the way back from site: the shared folder and what arrived from the web viewer
        self.ribbon_issues(ui);
        rgroup(ui, "Reference", |ui| {
            if rbtn(ui, "🔗", "Revit / CAD", &crate::i18n::tr("Reference of {what} for Revit and AutoCAD / Plant 3D (MBREFERENCE). Revit can also link the IFC export from the BIM tab.").replace("{what}", what), false, has).clicked() {
                self.request_path(Purpose::ExportReference);
            }
        });
        rgroup(ui, "AI", |ui| {
            let on = self.mcp.server.is_some();
            let tip = if on {
                format!("MCP server running on {}\nAI assistants (Claude, OpenCode, Ollama clients) can read and drive the model", crate::mcp::url(self.settings.mcp.port))
            } else {
                "Connect AI assistants (Claude Code / Desktop, OpenCode, VS Code, local Ollama via an MCP client) to ManageBIM".to_string()
            };
            if rbtn(ui, "🤖", "AI connection", &tip, on || self.mcp.open, true).clicked() {
                self.mcp.open = !self.mcp.open;
            }
        });
    }

    pub(super) fn ribbon_output2(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Data", |ui| {
            let has_sel = !self.selected.is_empty();
            let _ = has_sel;
            if rbtn(ui, "📥", "Import Properties", "Write properties onto elements from Excel / CSV: one row per element (matched by GlobalId, Name or any property), every other column = a property", false, self.loaded_models().next().is_some()).clicked() {
                self.request_path(Purpose::ImportUserProps);
            }
            if rbtn(ui, "📤", "Export Properties", "Excel template: one row per element (selection, or all visible) with its key and its user properties", false, self.loaded_models().next().is_some()).clicked() {
                self.request_path(Purpose::ExportUserProps);
            }
            if rbtn(ui, "🏗", "COBie…", "COBie 2.4 handover workbook (xlsx): Contact, Facility, Floor, Type, Component, System — for facility management", false, self.loaded_models().next().is_some()).clicked() {
                self.request_path(Purpose::ExportCobie);
            }
            let r = rbtn(ui, "📋", "Sets ⏷", "Import / export selection and search sets", false, true);
            let pid = ui.make_persistent_id("data_sets_menu");
            if r.clicked() {
                egui::Popup::toggle_id(ui.ctx(), pid);
            }
            egui::Popup::from_response(&r).open_memory(None).id(pid).close_behavior(egui::PopupCloseBehavior::CloseOnClick).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(r.rect.width()).show(|ui| {
                ui.set_min_width(190.0);
                if ui.add_enabled(!self.sets.is_empty(), egui::Button::new(crate::i18n::tr("📤 Export sets…"))).clicked() {
                    self.request_path(Purpose::ExportSets);
                }
                if ui.button(crate::i18n::tr("📥 Import sets…")).clicked() {
                    self.request_path(Purpose::ImportSets);
                }
            });
            let r = rbtn(ui, "📅", "Schedule ⏷", "Import / export the TimeLiner schedule", false, true);
            let pid = ui.make_persistent_id("data_sched_menu");
            if r.clicked() {
                egui::Popup::toggle_id(ui.ctx(), pid);
            }
            egui::Popup::from_response(&r).open_memory(None).id(pid).close_behavior(egui::PopupCloseBehavior::CloseOnClick).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(r.rect.width()).show(|ui| {
                ui.set_min_width(230.0);
                if ui.button(crate::i18n::tr("📤 Export schedule (CSV)…")).clicked() {
                    self.request_path(Purpose::ExportTasksCsv);
                }
                if ui.button(crate::i18n::tr("📥 Import schedule…")).on_hover_text(crate::i18n::tr("CSV, MS Project XML or Primavera P6 XML.\nLink tasks to elements with [Level=Level 1;Type=IfcSlab] at the end of the task name (or Text1 in MS Project).")).clicked() {
                    self.request_path(Purpose::ImportTasksCsv);
                }
            });
            if rbtn(ui, "📦", "BIMC", "Export .bimc caches next to the models", false, true).clicked() {
                self.export_all_caches();
            }
        });
    }

    /// The display style: Realistic / Shaded / Concept / Wireframe
    pub(super) fn style_group(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Visual Style", |ui| {
            use crate::render::VisualStyle as V;
            let cur = self.settings.visual_style;
            for (s, icon, tip) in [
                (V::Realistic, "☀", "Materials, textures, reflections, contact shadows"),
                (V::Shaded, "◆", "Model colours with light, no textures"),
                (V::Concept, "✏", "White study model with strong edges"),
                (V::Hidden, "◫", "Hidden line: neutral surfaces, hidden edges removed"),
                (V::Wireframe, "▦", "Triangle edges only - see through the model"),
            ] {
                if rbtn(ui, icon, s.label(), tip, cur == s, true).clicked() && cur != s {
                    self.set_visual_style(s);
                }
            }
        });
    }

    /// The current view state as a template (the name / note / flags are filled in by the caller).
    pub(super) fn view_template_snapshot(&self, name: String) -> crate::app::ViewTemplate {
        crate::app::ViewTemplate {
            name,
            hidden: self.hidden.iter().copied().collect(),
            section: self.section.clone(),
            cam: self.cam,
            visual_style: self.settings.visual_style,
            show_grids: self.show_grids,
            show_levels: self.level.show_lines,
            section_caps: self.sec.caps,
            overrides: self.overrides.iter().map(|(k, v)| (*k, *v)).collect(),
            selected: self.selected.iter().copied().collect(),
            measures: self.measures.clone(),
            vp_filter: self.vp.filter.clone(),
            is_default: false,
            note: String::new(),
            include: [true; 5],
        }
    }

    /// Saves the current view state as a template in the project.
    pub(super) fn save_view_template(&mut self) {
        let t = self.view_template_snapshot(format!("View {}", self.view_templates.len() + 1));
        self.view_templates.push(t);
        self.vt_current = self.view_templates.len() - 1;
        self.vt_applied = true;
        self.toast("View template saved (in project)");
    }

    /// Overwrites template `i` with the current view, keeping the name, note, star and what it includes.
    pub(super) fn update_view_template(&mut self, i: usize) {
        let Some(old) = self.view_templates.get(i).cloned() else { return };
        let mut t = self.view_template_snapshot(old.name.clone());
        t.note = old.note;
        t.is_default = old.is_default;
        t.include = old.include;
        self.view_templates[i] = t;
        self.toast(format!("'{}' updated with the current view", old.name));
    }

    /// Applies a view template - only the parts ticked under „Include".
    pub(super) fn apply_view_template(&mut self, i: usize) {
        let Some(t) = self.view_templates.get(i).cloned() else { return };
        let [cam, vis, sec, style, col] = t.include;
        if vis {
            self.hidden = t.hidden.into_iter().collect();
            self.selected = t.selected.into_iter().collect();
            self.measures = t.measures;
            self.vp.filter = t.vp_filter;
        }
        if sec {
            self.section = t.section;
        }
        if cam {
            self.fly_to(t.cam);
        }
        if style {
            self.apply_style_only(t.visual_style);
            self.show_grids = t.show_grids;
            self.level.show_lines = t.show_levels;
            self.sec.caps = t.section_caps;
        }
        if col {
            self.overrides = t.overrides.into_iter().collect();
        }
        self.vt_current = i;
        self.vt_applied = true;
        // the view is no longer that of the active viewpoint: we no longer show it as active (nor its redlines)
        if cam || vis || sec {
            self.active_vp = None;
        }
        self.colors_dirty = true;
        self.toast(format!("Applied '{}'", t.name));
    }

    /// The grouped tabs menu (Modeling / Coordination / Output / Advanced), in the top bar next to the search box.
    pub(super) fn groups_menu_button(&mut self, ui: &mut egui::Ui) {
        let groups: [(&str, &[usize]); 4] = [
            ("Modeling", &[0, 1, 2]),
            ("Coordination", &[3, 4, 5, 6, 7]),
            ("Output", &[8, 9, 10, 11]),
            ("Advanced", &[12, 13]),
        ];
        let tab_names = ["Home", "Select", "Viewpoint", "Review", "Sections", "Annotation", "BIM", "Coordination", "Analyze", "Render", "Export", "Share", "Script", "View"];
        let gr = ui.add(egui::Button::new(RichText::new(format!("{} ⏷", crate::i18n::tr("Groups"))).size(11.5).color(ui.visuals().text_color())).fill(ui.visuals().window_fill).stroke(Stroke::NONE).corner_radius(7.0).min_size(EV::new(70.0, 22.0)));
        let gr = gr.on_hover_text(crate::i18n::tr("Ribbon tabs grouped by task: Modeling, Coordination, Output, Advanced"));
        let gid = ui.make_persistent_id("tab_groups");
        if gr.clicked() {
            egui::Popup::toggle_id(ui.ctx(), gid);
        }
        egui::Popup::from_response(&gr).open_memory(None).id(gid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(gr.rect.width()).show(|ui| {
            ui.set_min_width(170.0);
            for (gname, tabs) in groups {
                ui.label(RichText::new(crate::i18n::tr(gname)).size(11.0).strong().color(accent()));
                for &i in tabs.iter() {
                    if ui.selectable_label(self.ribbon_tab == i, crate::i18n::tr(tab_names[i])).clicked() {
                        self.ribbon_tab = i;
                        self.settings.ribbon_mode = crate::theme::RibbonMode::Full;
                        ui.close();
                    }
                }
                ui.add_space(4.0);
            }
        });
    }

    pub(super) fn ribbon_view(&mut self, ui: &mut egui::Ui) {
        self.style_group(ui);
        rgroup(ui, "Compare", |ui| {
            if rbtn(ui, "◫", "Split view", "Two viewports side by side in this window (drag the divider to stretch)", self.split_view, true).clicked() {
                self.split_view = !self.split_view;
                if self.split_view { self.cam_b = self.cam; self.section_b = self.section.clone(); }
            }
            if rbtn(ui, "🔗", "Link cameras", "Copy camera A to B when turning link on; unlink to move B independently", self.split_link, self.split_view).clicked() {
                self.split_link = !self.split_link;
                if self.split_link { self.cam_b = self.cam; self.section_b = self.section.clone(); }
            }
        });
        rgroup(ui, "View Templates", |ui| {
            if rbtn(ui, "➕", "New Template", "Save the current visibility, section and visual style as a template in this project", false, true).clicked() {
                self.save_view_template();
            }
            let n = self.view_templates.len();
            if rbtn(ui, "◫", &format!("{} ({n})", crate::i18n::tr("Apply")), "Apply a saved view template", false, n > 0).clicked() {
                self.view_templates_open = !self.view_templates_open;
            }
        });
        // windows and options in drop-down menus: the ribbon keeps the same height on all tabs
        rgroup(ui, "Windows", |ui| {
            let open_n = crate::layout::ALL_PANELS.iter().filter(|p| self.settings.layout.is_open(**p)).count();
            let r = rbtn(ui, "🗔", &format!("{} ({open_n}) ⏷", crate::i18n::tr("Panels")), "Show / hide any panel", false, true);
            let id = ui.make_persistent_id("win_menu");
            if r.clicked() {
                egui::Popup::toggle_id(ui.ctx(), id);
            }
            egui::Popup::from_response(&r).open_memory(None).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(r.rect.width()).show(|ui| {
                ui.set_min_width(200.0);
                // Recently closed panels
                let history = self.settings.layout.panel_history.clone();
                if !history.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("Recently closed")).size(12.0).strong().color(accent()));
                    ui.add_space(4.0);
                    for p in history.iter().take(5) {
                        if ui.selectable_label(false, crate::theme::title_job(p.title(), 14.0, ui.visuals().text_color())).clicked() {
                            self.open_panel(*p);
                            ui.close();
                        }
                    }
                    ui.separator();
                    ui.add_space(4.0);
                }
                // All panels
                for p in crate::layout::ALL_PANELS.iter() {
                    let mut open = self.settings.layout.is_open(*p);
                    if ui.checkbox(&mut open, crate::theme::title_job(p.title(), 14.0, ui.visuals().text_color())).changed() {
                        if open {
                            self.open_panel(*p);
                        } else {
                            self.settings.layout.close(*p);
                        }
                    }
                }
            });
            let all_auto = self.settings.layout.autohide.iter().all(|a| *a);
            if rbtn(ui, "📌", "Auto-hide", "All panel areas auto-hide: thin tab strips, the panels slide in over the model when you point at them", all_auto, true).clicked() {
                self.settings.layout.autohide = [!all_auto; 3];
                self.flyout = None;
            }
            if rbtn(ui, "⛶", "Hide panels", "Hide all panels - the whole window for the model (F11)", self.settings.layout.hide_all, true).clicked() {
                self.settings.layout.hide_all = !self.settings.layout.hide_all;
                self.flyout = None;
            }
            if rbtn(ui, "⟲", "Reset", "Restore the default window arrangement", false, true).clicked() {
                self.settings.layout = Default::default();
            }
        });
        rgroup(ui, "Scene", |ui| {
            // a single place for lighting: sun, sky, lamps (Render › Lighting)
            let has_cloud = self.loaded_models().any(|(_, m)| m.cloud.is_some());
            if rbtn(ui, "☁", "Point Cloud", "Point density and size (E57 point clouds)", self.cloud.show, has_cloud).clicked() {
                self.cloud.show = !self.cloud.show;
            }
        });
    }

    pub(super) fn ribbon_grids(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Grids & Levels", |ui| {
            if rbtn(ui, "#", "Grids", "Show / hide the grid axes in the 3D view", self.show_grids, true).clicked() {
                self.show_grids = !self.show_grids;
            }
            if rbtn(ui, "≡", "Levels", "Show / hide the levels in the 3D view", self.level.show_lines, true).clicked() {
                self.level.show_lines = !self.level.show_lines;
            }
            if rbtn(ui, "✏", "Edit Grids", "Create grid axes in ManageBIM (generator or one by one), size, export DXF / DWG", self.show_grids_editor, true).clicked() {
                self.show_grids_editor = !self.show_grids_editor;
            }
            if rbtn(ui, "✏", "Edit Levels", "Your own levels: ±0.00 of the project, names and elevations (editable)", self.level.show_editor, true).clicked() {
                self.level.show_editor = !self.level.show_editor;
            }
            if rbtn(ui, "📤", "Send Levels", "Send these levels to AutoCAD / Plant 3D (command MBLEVELS: level lines, a UCS per level, the level on every object) and Navisworks (ManageBIM › Levels: a selection set and a plan view per level)", false, self.loaded_models().next().is_some()).clicked() {
                self.send_levels_outbox();
            }
        });
    }

    pub(super) fn ribbon_view2(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Language", |ui| {
            if rbtn(ui, "🌐", if self.settings.romanian { "English" } else { "Română" }, "Interface language: English / Română", false, true).clicked() {
                self.toggle_language();
            }
        });
        rgroup(ui, "Theme", |ui| {
            let cur = self.settings.theme;
            for (t, icon, tip) in [
                (Theme::Studio, "◆", "Studio theme"),
                (Theme::Dark, "🌙", "Dark theme"),
                (Theme::Nord, "❄", "Nord theme"),
                (Theme::TokyoNight, "🌃", "Tokyo Night theme"),
                (Theme::HighContrast, "◐", "High Contrast theme (WCAG AA): black / white with yellow accent"),
                (Theme::Light, "☀", "Light theme"),
            ] {
                if rbtn(ui, icon, t.label(), tip, cur == t, true).clicked() && cur != t {
                    self.set_theme(t);
                }
            }
        });
        rgroup(ui, "Interface", |ui| {
            // narrow window: only the value (drag), no label and no wide slider
            let narrow = crate::theme::ribbon_btn_w() < 55.0 || crate::theme::RIBBON_COMPACT.load(std::sync::atomic::Ordering::Relaxed);
            ui.horizontal(|ui| {
                let mut pct = (self.settings.ui_scale * 100.0).round() as i32;
                let before = pct;
                if !narrow {
                    ui.label(crate::i18n::tr("Font / UI size"));
                }
                zoom_stepper(ui, &mut pct);
                if pct != before {
                    self.settings.ui_scale = pct as f32 / 100.0;
                    self.settings.save();
                }
            })
            .response
            .on_hover_text(crate::i18n::tr("Scales the whole interface: fonts, panels, tables and dialogs. 100% = default. Use + / − for a stable change; saved between sessions."));
        });
        rgroup(ui, "Options", |ui| {
            let r = rbtn(ui, "⚙", "Options ⏷", "Cache, converters, file associations", false, true);
            let id = ui.make_persistent_id("opt_menu");
            if r.clicked() {
                egui::Popup::toggle_id(ui.ctx(), id);
            }
            egui::Popup::from_response(&r).open_memory(None).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(r.rect.width()).show(|ui| {
                ui.set_min_width(260.0);
                let mut c = self.settings.clone();
                ui.checkbox(&mut c.auto_cache, crate::i18n::tr("Create .bimc cache when opening a model"));
                ui.checkbox(&mut c.use_cache, crate::i18n::tr("Open the up-to-date .bimc cache instead"));
                ui.checkbox(&mut c.private_mode, crate::i18n::tr("Private mode: do not remember recently opened files"));
                ui.checkbox(&mut c.clear_recent_on_exit, crate::i18n::tr("Clear recent files list on exit"));
                ui.horizontal_wrapped(|ui| {
                    ui.label(crate::i18n::tr("Length unit"));
                    for (code, label) in crate::app::Unit::ALL {
                        if ui.selectable_label(self.settings.unit_system == code, code).on_hover_text(label).clicked() {
                            self.settings.unit_system = code.into();
                            self.settings.units_mm = code == "mm";
                            crate::app::set_unit(crate::app::Unit::from_code(code));
                            self.settings.save();
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Interface size"));
                    let mut pct = (self.settings.ui_scale * 100.0).round() as i32;
                    let before = pct;
                    zoom_stepper(ui, &mut pct);
                    if pct != before {
                        self.settings.ui_scale = pct as f32 / 100.0;
                        self.settings.save();
                    }
                })
                .response
                .on_hover_text(crate::i18n::tr("Scales the whole interface: text, panels, tables and dialogs (100% = default). Same as the DPI setting of Windows, but only for ManageBIM."));
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Navisworks XML units"));
                    let cur = self.settings.navis_units.clone();
                    let shown = if cur == "auto" { format!("Auto ({})", self.navis_units()) } else { cur.clone() };
                    egui::ComboBox::from_id_salt("nw_units").selected_text(shown).show_ui(ui, |ui| {
                        for u in ["auto", "m", "cm", "mm", "ft", "in"] {
                            if ui.selectable_label(cur == u, if u == "auto" { crate::i18n::tr("Auto (Navisworks model units)") } else { u }).clicked() {
                                self.settings.navis_units = u.to_string();
                                self.settings.save();
                            }
                        }
                    });
                })
                .response
                .on_hover_text(crate::i18n::tr("Viewpoints are written in the units of the Navisworks document (Options > Interface > Display Units) so they land in the right place. Auto uses the units of a model opened from Navisworks, otherwise metres."));
                if c.auto_cache != self.settings.auto_cache || c.use_cache != self.settings.use_cache || c.private_mode != self.settings.private_mode || c.clear_recent_on_exit != self.settings.clear_recent_on_exit {
                    self.settings.auto_cache = c.auto_cache;
                    self.settings.use_cache = c.use_cache;
                    self.settings.private_mode = c.private_mode;
                    self.settings.clear_recent_on_exit = c.clear_recent_on_exit;
                    self.settings.save();
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Converters (DWG, Navisworks)…")).clicked() {
                    self.show_tools = true;
                    ui.close();
                }
                #[cfg(windows)]
                if ui.button(crate::i18n::tr("Associate .bimc / .bimr with ManageBIM")).clicked() {
                    self.register_file_types();
                    ui.close();
                }
            });
        });
    }

    pub(super) fn ribbon_help(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Help", |ui| {
            if rbtn(ui, "🖱", "Controls", "Mouse & keyboard navigation", false, true).clicked() {
                self.show_help = true;
            }
            if rbtn(ui, "⌨", "Shortcuts", "All keyboard shortcuts (F1)", self.keys_open, true).clicked() {
                self.keys_open = !self.keys_open;
            }
            if rbtn(ui, "📄", "Manual", "The ManageBIM manual: every feature, step by step, with search", self.manual_open, true).clicked() {
                self.manual_open = !self.manual_open;
            }
            if rbtn(ui, "🏗", "Demo", "Open the demo project (Block A: architecture + structure, MEP, 4D schedule)", false, true).clicked() {
                self.open_demo();
            }
            if rbtn(ui, "≡", "Commands", "Command palette (Ctrl+K): type what you want to do", self.palette_open, true).clicked() {
                self.palette_open = true;
            }
            if cfg!(windows) && rbtn(ui, "🔌", "Add-ins", "Add-ins for Revit, AutoCAD and Navisworks: what is installed, and install", self.addins_found.is_some(), true).clicked() {
                self.toggle_addins();
            }
            if rbtn(ui, "❓", "About", "About ManageBIM", false, true).clicked() {
                self.show_about = true;
            }
        });
    }

    pub(super) fn ribbon_redline(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Markup", |ui| {
            for k in crate::markup::RedKind::ALL {
                let on = self.tool == Tool::Redline(k);
                if rbtn(ui, k.icon(), k.label(), &format!("{} — {}", crate::i18n::tr(k.label()), crate::i18n::tr("saved with the current viewpoint")), on, true).clicked() {
                    self.cur_measure.clear();
                    self.tool = if on { Tool::Select } else { Tool::Redline(k) };
                }
            }
        });
        rgroup(ui, "Edit", |ui| {
            if rbtn(ui, "✖", "Erase", "Click a markup to delete it", self.tool == Tool::RedErase, true).clicked() {
                self.tool = if self.tool == Tool::RedErase { Tool::Select } else { Tool::RedErase };
            }
            let vp = self.viewpoints.get(self.vp_sel).map(|v| v.redlines.len()).unwrap_or(0);
            if rbtn(ui, "↶", "Undo", "Remove the last markup of this viewpoint (Ctrl+Z)", false, vp > 0).clicked() {
                if let Some(v) = self.viewpoints.get_mut(self.vp_sel) { v.redlines.pop(); }
            }
            if rbtn(ui, "🗑", "Clear", "Remove all markups of this viewpoint", false, vp > 0).clicked() {
                if let Some(v) = self.viewpoints.get_mut(self.vp_sel) { v.redlines.clear(); }
            }
        });
        rgroup(ui, "Style", |ui| {
            let col = rbtn(ui, "🎨", "Colour", "Markup colour and line weight", false, true);
            let cid = ui.make_persistent_id("red_col_pop");
            if col.clicked() { egui::Popup::toggle_id(ui.ctx(), cid); }
            egui::Popup::from_response(&col).open_memory(None).id(cid).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(col.rect.width()).show(|ui| {
                ui.set_min_width(230.0);
                ui.label(RichText::new(crate::i18n::tr("Colour")).small().strong());
                ui.horizontal_wrapped(|ui| {
                    // standard technical drawing palette (red / orange / yellow / green / blue / black / white)
                    for c in [[230u8, 40, 40], [251, 146, 60], [250, 204, 21], [74, 222, 128], [59, 130, 246], [30, 35, 45], [250, 250, 250]] {
                        let (r, resp) = ui.allocate_exact_size(EV::splat(18.0), Sense::click());
                        ui.painter().rect_filled(r, crate::theme::RADIUS_SM, Color32::from_rgb(c[0], c[1], c[2]));
                        if self.red_color == c {
                            ui.painter().rect_stroke(r.expand(2.0), crate::theme::RADIUS_SM, Stroke::new(2.0_f32, accent()), egui::StrokeKind::Middle);
                        }
                        if resp.clicked() { self.red_color = c; }
                    }
                    ui.color_edit_button_srgb(&mut self.red_color);
                });
                ui.separator();
                ui.label(RichText::new(crate::i18n::tr("Line weight")).small().strong());
                ui.horizontal(|ui| {
                    for (w, label) in [(1.5_f32, "Fine"), (3.0, "Medium"), (6.0, "Heavy")] {
                        let on = (self.red_width - w).abs() < 0.1;
                        if ui.selectable_label(on, crate::i18n::tr(label)).clicked() { self.red_width = w; }
                    }
                });
                ui.add(egui::Slider::new(&mut self.red_width, 1.0..=10.0).text(crate::i18n::tr("Width")));
            });
        });
    }

    fn site_updates_tip(&self) -> String {
        "The notes, statuses and photos written on site in the web viewer: where they come from (the shared folder, the notes files in Downloads) and the clashes and issues they reached, with their photos.".to_string()
    }

    pub(super) fn ribbon_issues(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Shared Issues", |ui| {
            let on = self.shared_dir.is_some();
            let tip = match &self.shared_dir {
                Some(d) => format!("{}: {d}\n{}\n{}", crate::i18n::tr("Shared in"), self.shared.status, crate::i18n::tr("Click to choose another folder")),
                None => "Share the viewpoints / issues with colleagues through a common folder\n(network drive, SharePoint or OneDrive synced folder)".to_string(),
            };
            if rbtn(ui, "🌐", if on { "Shared" } else { "Share…" }, &tip, on, true).clicked() {
                self.request_path(Purpose::SharedFolder);
            }
            if rbtn(ui, "📥", "Site updates", &self.site_updates_tip(), self.site_open, true).clicked() {
                self.site_open = !self.site_open;
                if self.site_open && self.shared_dir.is_some() {
                    self.shared_sync(true);
                }
            }
            if rbtn(ui, "⟳", "Sync", "Sync now with the shared folder (also automatic every few seconds)", false, on).clicked() {
                self.shared_sync(true);
            }
            if rbtn(ui, "⛔", "Stop Sharing", "Stop sharing (the files in the folder stay)", false, on).clicked() {
                self.shared_dir = None;
                self.shared = Default::default();
            }
        });
        rgroup(ui, "Viewpoints & Issues", |ui| {
            self.panel_btn(ui, Panel::Viewpoints, "📋", "Issues", "Viewpoints, markups, status, comments");
            let since = if self.last_meeting.is_empty() { String::new() } else { format!("\n{}", crate::i18n::tr("Since the last minutes ({d}): what was resolved and decided.").replace("{d}", &self.last_meeting)) };
            if rbtn(ui, "📝", "Minutes", &format!("{}{since}", crate::i18n::tr("Minutes of the coordination meeting (Word): the open issues and clashes by who acts on them, the decisions of the guided review, what was resolved, and the notes and photos from site.")), false, true).clicked() {
                self.request_path(Purpose::ExportMinutes);
            }
            let can = !self.viewpoints.is_empty();
            if rbtn(ui, "📄", "HTML", "Report of all viewpoints with snapshots and markups (HTML)", false, can).clicked() {
                self.request_path(Purpose::ExportVpHtml);
            }
            if rbtn(ui, "📊", "Excel", "Excel workbook with one row and a snapshot per viewpoint", false, can).clicked() {
                self.request_path(Purpose::ExportVpXlsx);
            }
            if rbtn(ui, "📄", "PDF Sheets", "One A3 sheet per viewpoint: large image, description, comments and a title block (project, viewpoint, status, date, sheet number)", false, can).clicked() {
                self.request_path(Purpose::ExportVpPdf);
            }
            if rbtn(ui, "fmt:BCF", "BCF", "BCF 2.1 issues (Revit, Navisworks, Solibri, BIMcollab, ACC...)", false, can).clicked() {
                self.request_path(Purpose::ExportBcf);
            }
            if rbtn(ui, "🧭", "Navisworks", "Viewpoints with markups, comments and section box as Navisworks XML\n(in Navisworks: Saved Viewpoints > right-click > Import Viewpoints)", false, can).clicked() {
                self.request_path(Purpose::ExportNavisXml);
            }
        });
    }

    pub(super) fn ribbon_script(&mut self, ui: &mut egui::Ui) {
        rgroup(ui, "Scripts", |ui| {
            if rbtn(ui, "📜", "Console", "Open the script console: list, create and manage scripts", self.script_open, true).clicked() {
                self.script_open = !self.script_open;
            }
            if rbtn(ui, "➕", "New Script", "Create a new .rhai script in the ManageBIM Scripts folder", false, true).clicked() {
                match script::create(&self.settings.scripts_dir) {
                    Ok(p) => self.toast(format!("Script created: {}", crate::file_name(p.to_string_lossy().as_ref()))),
                    Err(e) => self.error(e),
                }
            }
            if rbtn(ui, "📂", "Folder", "Copy the Scripts folder path to the clipboard", false, true).clicked() {
                ui.ctx().copy_text(script::dir(&self.settings.scripts_dir).to_string_lossy().to_string());
                self.toast("Scripts folder path copied to clipboard.");
            }
            if rbtn(ui, "❓", "API Help", "Show the scripting API reference and examples", self.script_help_open, true).clicked() {
                self.script_help_open = !self.script_help_open;
                self.script_open = true;
            }
        });
        rgroup(ui, "Workflow", |ui| {
            if rbtn(ui, "🕸", "Workflow", "Workflow: nodes connected with wires - Find, Filter, Set property, Select, Create issue, Report - with lists from the model. Save it in the library and run it again", self.wf_open, true).clicked() {
                self.wf_open = !self.wf_open;
            }
            if rbtn(ui, "▶", "Run", "Run the workflow in the window now (it changes the model; Preview in the window does not)", false, !self.workflow.nodes.is_empty()).clicked() {
                self.workflow_run(true);
            }
            if rbtn(ui, "📂", "Library", "Open the folder of the saved workflows (next to the scripts)", false, true).clicked() {
                let d = self.workflow_library_dir();
                let _ = std::fs::create_dir_all(&d);
                crate::formats::open_with_system(&d);
            }
        });
        rgroup(ui, "Run", |ui| {
            let scripts = script::list(&self.settings.scripts_dir);
            let n = scripts.len();
            ui.label(format!("{n} {}", crate::i18n::tr("script(s) in folder")));
            if ui.button(crate::i18n::tr("▶ Run all")).clicked() {
                for p in scripts {
                    self.run_script(p.to_string_lossy().as_ref());
                }
            }
        });
    }
}

/// Label of a ribbon button on at most two rows, with no cut text: one row if it fits in
/// `w`, otherwise split at the space that gives the most even rows; the font shrinks slightly only if a
/// single word is wider than the button.
pub(super) fn ribbon_label_lines(ui: &egui::Ui, label: &str, w: f32) -> Vec<(String, FontId)> {
    let width = |t: &str, f: &FontId| ui.fonts_mut(|fo| fo.layout_no_wrap(t.to_string(), f.clone(), Color32::WHITE).size().x);
    for size in [10.5_f32, 9.5, 8.8] {
        let f = FontId::proportional(size);
        if width(label, &f) <= w {
            return vec![(label.to_string(), f)];
        }
        let words: Vec<&str> = label.split(' ').filter(|s| !s.is_empty()).collect();
        let mut best: Option<(f32, String, String)> = None;
        for i in 1..words.len() {
            let (a, b) = (words[..i].join(" "), words[i..].join(" "));
            let (wa, wb) = (width(&a, &f), width(&b, &f));
            if wa <= w && wb <= w {
                let worst = wa.max(wb);
                if best.as_ref().is_none_or(|x| worst < x.0) {
                    best = Some((worst, a, b));
                }
            }
        }
        if let Some((_, a, b)) = best {
            return vec![(a, f.clone()), (b, f)];
        }
        // a single long word (e.g. „Placeholder"): split into approximate syllables with a hyphen
        if words.len() == 1 && size < 9.0 {
            // first a slightly smaller font on a single row (short words are no longer split: „Prope-rties")
            for s2 in [8.2_f32, 7.6] {
                let f2 = FontId::proportional(s2);
                if width(label, &f2) <= w {
                    return vec![(label.to_string(), f2)];
                }
            }
            let chars: Vec<char> = label.chars().collect();
            let mid = chars.len() / 2;
            let a: String = chars[..mid].iter().collect::<String>() + "-";
            let b: String = chars[mid..].iter().collect();
            return vec![(a, f.clone()), (b, f)];
        }
    }
    // several words that do not fit even so: on two rows, a single row would run over the next button
    let f = FontId::proportional(8.2);
    match label.split_once(' ') {
        Some((a, b)) => vec![(a.to_string(), f.clone()), (b.to_string(), f)],
        None => vec![(label.to_string(), f)],
    }
}

/// Shortcut shown in a ribbon button tooltip when the tip itself does not mention it.
pub(super) fn ribbon_shortcut(label: &str) -> Option<&'static str> {
    Some(match label {
        "Open" => "Ctrl+O", "Save" => "Ctrl+S", "Select All" => "Ctrl+A",
        "Find Items" => "Ctrl+F", "Undo" => "Ctrl+Z", "Redo" => "Ctrl+Y",
        "Hide" => "H", "Hide Unsel." => "I", "Home" => "Home",
        "Select" | "Window" | "Clear" | "Stop" => "Esc",
        "Hide panels" => "F11", "Refresh" => "F5",
        "Commands" => "Ctrl+K", "Same Type" => "Ctrl+Shift+A",
        _ => return None,
    })
}

/// Interface zoom transition: (from, to, start time in seconds).
pub(super) type ZoomGlide = (f32, f32, f64);
/// How long a change of the interface size takes to settle.
pub(super) const ZOOM_GLIDE_SECS: f64 = 0.2;

/// The interface zoom for this frame, gliding (ease-out) from the shown value to `target`.
/// A new target during a glide continues from where the glide is, so there is never a jump.
/// `instant` (reduced motion) applies the target at once. Returns (zoom, still moving).
pub(super) fn zoom_glide(state: &mut Option<ZoomGlide>, target: f32, now: f64, instant: bool) -> (f32, bool) {
    let eval = |(from, to, t0): ZoomGlide| {
        let t = ((now - t0) / ZOOM_GLIDE_SECS).clamp(0.0, 1.0) as f32;
        let e = 1.0 - (1.0 - t).powi(3);
        (from + (to - from) * e, t < 1.0 && from != to)
    };
    let s = match *state {
        Some(s) if s.1 == target => s,
        Some(s) if !instant => (eval(s).0, target, now),
        _ => (target, target, now),
    };
    *state = Some(s);
    let (z, moving) = eval(s);
    if moving {
        (z, true)
    } else {
        (s.1, false)
    }
}

/// Sets this frame's interface zoom, gliding towards `target`; the glide state lives in egui memory.
/// Returns true while the glide is still moving (the caller asks for another frame).
pub(super) fn apply_zoom_glide(ctx: &egui::Context, target: f32, instant: bool) -> bool {
    let gid = egui::Id::unique("ui_zoom_glide");
    let now = ctx.input(|i| i.time);
    let mut state: Option<ZoomGlide> = ctx.data(|d| d.get_temp(gid));
    let (z, moving) = zoom_glide(&mut state, target, now, instant);
    // stored as ZoomGlide (not Option<ZoomGlide>): get_temp above asks for that type, a different one
    // would never be found and every change would jump
    if let Some(s) = state {
        ctx.data_mut(|d| d.insert_temp(gid, s));
    }
    ctx.set_zoom_factor(z);
    moving
}

/// Compact, stable zoom control: `−  100%  +` with fixed steps. No live slider drag:
/// the interface scale is applied only on click, so dragging does not make the UI jitter.
pub(super) fn zoom_stepper(ui: &mut egui::Ui, pct: &mut i32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
        let btn = |ui: &mut egui::Ui, text: &str| {
            ui.add(egui::Button::new(RichText::new(text).size(12.0)).frame(false).corner_radius(crate::theme::RADIUS_SM).min_size(EV::new(22.0, 20.0)))
        };
        if btn(ui, "−").clicked() {
            *pct = (*pct - 5).max(75);
        }
        ui.label(RichText::new(format!("{pct}%")).size(11.0).strong());
        if btn(ui, "+").clicked() {
            *pct = (*pct + 5).min(200);
        }
    });
}

/// Glyph colour on a ribbon icon badge. A tinted (enabled, coloured) icon is white on the dark
/// theme and keeps its tint on the light one, where white would be invisible. Without a tint
/// (disabled, selected, neutral) it follows `base`, so disabled commands stay grey.
/// Vertical layout of a ribbon label: (centre y of the last line, line spacing).
/// Shared by 1- and 2-line labels so they end on the same baseline.
pub(super) fn ribbon_label_layout(bottom: f32, lines: usize) -> (f32, f32) {
    (bottom - 7.0, if lines > 1 { 10.0 } else { 11.0 })
}

pub(super) fn badge_glyph_color(tint: Option<Color32>, base: Color32) -> Color32 {
    tint.unwrap_or(base)
}

pub(super) fn rbtn(ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let shortcut = ribbon_shortcut(label);
    let label = crate::i18n::tr(label);
    let tip = crate::i18n::tr_lines(tip);
    let mut tip_owned = tip.clone();
    if let Some(key) = shortcut {
        if !tip_owned.contains(key) {
            tip_owned.push_str(&format!("  {key}"));
        }
    }
    let tip = tip_owned.as_str();
    let enabled = enabled && ui.is_enabled();
    // a button that cannot be used is never shown as active
    let on = on && enabled;
    let compact = crate::theme::RIBBON_COMPACT.load(std::sync::atomic::Ordering::Relaxed);
    RIBBON_FIT.with_borrow_mut(|f| if let Some((_, first)) = f.cards.last_mut().filter(|c| c.1.is_empty()) { *first = icon.to_string() });
    // FIXED size for all ribbon buttons; labels are shortened so they do not overlap.
    let size = if compact {
        egui::vec2(28.0, 30.0)
    } else {
        egui::vec2(crate::theme::ribbon_btn_w(), 48.0)
    };
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let p = ui.painter();
    // hover with fade (short transition), active = accent tint; rounded corners + thin outline (Mitcad style)
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("rh"), enabled && resp.hovered(), 0.12);
    let rounding = egui::CornerRadius::from(crate::theme::RADIUS_MD);
    if on {
        // Active state = a soft accent tint + the accent outline below; no line drawn across the label
        p.rect_filled(rect, rounding, accent().gamma_multiply(0.14));
    } else if hov > 0.0 {
        p.rect_filled(rect, rounding, ui.visuals().widgets.hovered.weak_bg_fill.gamma_multiply(hov));
    }
    // subtle outline: only when hover/active, so it does not clutter the ribbon
    if on || hov > 0.0 {
        let stroke_col = if on { crate::theme::soft(accent()) } else { crate::theme::border().gamma_multiply(0.55 + 0.45 * hov) };
        p.rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, stroke_col), egui::StrokeKind::Middle);
    }
    let col = if !enabled { ui.visuals().weak_text_color().gamma_multiply(0.6) } else if on { accent() } else { ui.visuals().text_color() };
    // icon colored by category (only active and unselected; disabled stays gray)
    let icol = if enabled && !on && crate::theme::COLOR_ICONS.load(std::sync::atomic::Ordering::Relaxed) {
        crate::theme::icon_tint(icon, ui.visuals().dark_mode).unwrap_or(col)
    } else {
        col
    };
    let icon_c = if compact { rect.center() } else { rect.center_top() + egui::vec2(0.0, 11.0) };
    if let Some(fmt) = icon.strip_prefix("fmt:") {
        // file format icon (IFC / GLB / BCF ...): sheet with a folded corner + colored label
        file_format_icon(p, icon_c, fmt, enabled && !on, col);
    } else if compact {
        p.text(rect.center(), Align2::CENTER_CENTER, crate::theme::ph(icon), crate::theme::icon_font_on(17.0, on), icol);
    } else {
        // a large flat glyph in the colour of its category (no badge behind it); grey when it is disabled or selected
        let tint = crate::theme::icon_tint(icon, ui.visuals().dark_mode)
            .filter(|_| enabled && !on && crate::theme::COLOR_ICONS.load(std::sync::atomic::Ordering::Relaxed));
        p.text(icon_c, Align2::CENTER_CENTER, crate::theme::ph(icon), crate::theme::icon_font_on(22.0, on), badge_glyph_color(tint, col));
    }
    if !compact {
        // full label (0.28): on one row if it fits, otherwise on two (split at the most
        // balanced space); a word that is too long gets a slightly smaller font - we no longer cut the text with „…"
        let lines = ribbon_label_lines(ui, label, rect.width() - 4.0);
        // icon sits in the top 22 px; labels live in a fixed band BELOW it (y 24..46),
        // anchored to the bottom so 1-line and 2-line labels share the same baseline.
        // Badge: y 1..21. Labels: last line centred 7 px above the bottom; a two-line label uses
        // at most 9.5 px with 10 px line spacing, so its first line starts below the badge.
        let (bottom_y, line_h) = ribbon_label_layout(rect.bottom(), lines.len());
        for (k, (t, f)) in lines.iter().enumerate() {
            let y = bottom_y - (lines.len() - 1 - k) as f32 * line_h;
            let f = if lines.len() > 1 { FontId::new(f.size.min(9.5), f.family.clone()) } else { f.clone() };
            p.text(egui::pos2(rect.center().x, y), Align2::CENTER_CENTER, t, f, col);
        }
    }
    let tip = if compact { format!("{label}\n{tip}") } else { tip.to_string() };
    if enabled {
        resp.on_hover_text(tip)
    } else {
        resp.on_hover_text(format!("{tip}  {}", crate::i18n::tr("(not available now)")))
    }
}

/// File format icon: a sheet with a folded corner and a colored label with the extension
/// (IFC buildingSMART blue, GLB Khronos green, BCF orange...) - as in Revit / Navisworks.
pub(super) fn file_format_icon(p: &egui::Painter, c: egui::Pos2, fmt: &str, colored: bool, base: Color32) {
    let tag_col = if !colored {
        base
    } else {
        match fmt {
            "IFC" => Color32::from_rgb(38, 132, 230),
            "GLB" | "GLTF" => Color32::from_rgb(76, 175, 80),
            "BCF" => Color32::from_rgb(240, 140, 40),
            "PDF" => Color32::from_rgb(220, 60, 50),
            "DWG" | "DXF" => Color32::from_rgb(200, 60, 60),
            "XLS" | "CSV" => Color32::from_rgb(30, 140, 80),
            _ => Color32::from_rgb(120, 120, 200),
        }
    };
    let w = 14.0;
    let h = 17.0;
    let fold = 4.5;
    let l = c.x - w * 0.5 + 2.0;
    let t = c.y - h * 0.5;
    let r = l + w;
    let b = t + h;
    let stroke = egui::Stroke::new(1.3_f32, base.gamma_multiply(0.9));
    // sheet outline with the top-right corner cut
    let pts = vec![egui::pos2(l, t), egui::pos2(r - fold, t), egui::pos2(r, t + fold), egui::pos2(r, b), egui::pos2(l, b), egui::pos2(l, t)];
    p.add(egui::Shape::line(pts, stroke));
    p.add(egui::Shape::line(vec![egui::pos2(r - fold, t), egui::pos2(r - fold, t + fold), egui::pos2(r, t + fold)], stroke));
    // the label with the extension, sticking out to the left over the sheet
    let font = FontId::new(7.5, egui::FontFamily::Proportional);
    let galley = p.layout_no_wrap(fmt.to_string(), font, Color32::WHITE);
    let tw = galley.size().x + 5.0;
    let tag = egui::Rect::from_min_size(egui::pos2(l - 5.0, c.y + 0.5), egui::vec2(tw.max(18.0), 9.0));
    p.rect_filled(tag, 2.0, tag_col);
    p.galley(egui::pos2(tag.center().x - galley.size().x * 0.5, tag.center().y - galley.size().y * 0.5), galley, Color32::WHITE);
}

/// The narrowest ribbon button that still shows a readable label.
const RIBBON_MIN_W: f32 = 44.0;

/// A ribbon card folded into one button: its place on the tab, the width the tab needed before it was folded, and
/// the icon of its first command.
#[derive(Clone)]
struct Fold {
    card: usize,
    need: f32,
    icon: String,
}

/// What `rgroup` needs from the ribbon that draws it: the folded cards, and (width, first icon) of the cards drawn so far.
#[derive(Default)]
struct RibbonFit {
    folds: Vec<Fold>,
    cards: Vec<(f32, String)>,
}

thread_local! {
    static RIBBON_FIT: std::cell::RefCell<RibbonFit> = std::cell::RefCell::default();
}

/// The next card to fold: the last one that is not folded yet and is wide enough to save room.
fn card_to_fold(cards: &[(f32, String)], folds: &[Fold]) -> Option<usize> {
    (0..cards.len()).rev().find(|i| cards[*i].0 > RIBBON_MIN_W * 2.5 && folds.iter().all(|f| f.card != *i))
}

/// A folded card: one button with the name of the card, and the whole card in a popup under it.
fn folded_group(ui: &mut egui::Ui, icon: &str, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let r = rbtn(ui, icon, &format!("{title} ⏷"), title, false, true);
    // open is kept with the pass it was drawn in: after another tab the card starts closed. It is not a popup of the
    // egui memory, which holds a single one: the menus inside the card open while it stays.
    let id = egui::Id::unique(("ribbon_fold_open", title));
    let pass = ui.ctx().cumulative_pass_nr();
    let mut open = ui.data(|d| d.get_temp::<u64>(id)).is_some_and(|p| p + 3 > pass);
    if r.clicked() {
        open = !open;
    }
    let spacing = ui.spacing().clone();
    let w = crate::theme::ribbon_btn_w();
    crate::theme::set_ribbon_btn_w(62.0);
    egui::Popup::from_response(&r).id(id.with("popup")).open(open).close_behavior(egui::PopupCloseBehavior::IgnoreClicks).show(|ui| {
        *ui.spacing_mut() = spacing;
        ui.horizontal(add);
    });
    crate::theme::set_ribbon_btn_w(w);
    // a command closes it, a menu opened from it does not
    let done = ui.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ui.ctx());
    if open && (r.clicked() || !done) {
        ui.data_mut(|d| d.insert_temp(id, pass));
    } else {
        ui.data_mut(|d| d.remove::<u64>(id));
    }
}

/// ribbon group = raised card (no border, no separator); the title below the buttons only in Full mode.
/// The gap between the cards separates the groups.
pub(super) fn rgroup(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let title = crate::i18n::tr(title);
    let compact = crate::theme::RIBBON_COMPACT.load(std::sync::atomic::Ordering::Relaxed);
    let fold = RIBBON_FIT.with_borrow_mut(|f| {
        f.cards.push((0.0, String::new()));
        f.folds.iter().find(|x| x.card + 1 == f.cards.len()).map(|x| x.icon.clone())
    });
    let folded = fold.is_some();
    let fill = card_fill(ui.visuals());
    // every card is as tall as the tallest one (its natural height, measured in the previous pass), so all the cards
    // end on the same line and the ribbon has no strip under the short ones: (pass, tallest so far, tallest last pass)
    let hid = egui::Id::unique("ribbon_card_h");
    let pass = ui.ctx().cumulative_pass_nr();
    let (p, mut cur, mut prev, mut avail_h): (u64, f32, f32, f32) = ui.data(|d| d.get_temp(hid)).unwrap_or((pass, 0.0, 0.0, 0.0));
    if p != pass || avail_h == 0.0 {
        prev = cur;
        cur = 0.0;
        // the room of the first card: the later ones would read a height their predecessors already grew
        avail_h = ui.available_height();
    }
    let mut natural = 0.0;
    let card = egui::Frame::new().fill(fill).corner_radius(crate::theme::RADIUS_LG).stroke(egui::Stroke::new(1.0_f32, crate::theme::soft(crate::theme::border())))
        .inner_margin(egui::Margin { left: if compact { 4 } else { 7 }, right: if compact { 4 } else { 7 }, top: 4, bottom: 3 }).show(ui, |ui| {
        ui.set_min_height(prev);
        let v = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let r = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = if compact { 2.0 } else { 4.0 };
                    if compact {
                        ui.set_min_height(avail_h - 8.0);
                        ui.set_max_height(avail_h - 6.0);
                    } else {
                        ui.set_min_height(48.0);
                        ui.set_max_height(54.0);
                    }
                    match &fold {
                        Some(icon) => folded_group(ui, icon, title, add),
                        None => add(ui),
                    }
                })
                .response;
            if !compact {
                // room for the title band; the title itself is painted at the bottom of the card, below
                ui.allocate_space(egui::vec2(r.rect.width(), 15.0));
            }
        });
        natural = v.response.rect.height();
    });
    cur = cur.max(natural);
    if (cur - prev).abs() > 0.5 && p == pass {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(hid, (pass, cur, prev, avail_h)));
    RIBBON_FIT.with_borrow_mut(|f| if let Some(c) = f.cards.last_mut() { c.0 = card.response.rect.width() });
    // the button of a folded card already has its name
    if !compact && !folded {
        let r = card.response.rect;
        ui.painter().text(egui::pos2(r.center().x, r.max.y - 3.0 - 1.0 - 6.5), egui::Align2::CENTER_CENTER, title, egui::FontId::proportional(10.5), ui.visuals().weak_text_color());
    }
}

#[cfg(test)]
mod ribbon_style_tests {
    use super::*;

    /// WCAG relative luminance of an opaque colour.
    fn luminance(c: Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }

    #[test]
    fn cards_fold_from_the_right_and_small_ones_stay() {
        let cards: Vec<(f32, String)> = [300.0, 250.0, 60.0].map(|w| (w, String::new())).to_vec();
        let fold = |card| Fold { card, need: 0.0, icon: String::new() };
        assert_eq!(card_to_fold(&cards, &[]), Some(1));
        assert_eq!(card_to_fold(&cards, &[fold(1)]), Some(0));
        assert_eq!(card_to_fold(&cards, &[fold(1), fold(0)]), None);
    }

    #[test]
    fn coloured_icon_stays_visible_on_light_theme() {
        let tint = crate::theme::icon_tint("📁", false);
        let glyph = badge_glyph_color(tint, Color32::BLACK);
        assert!(luminance(glyph) < 0.6, "glyph too pale for a light ribbon: {glyph:?}");
    }

    /// the icon (top 0..22 px of a 48 px button) and the label never overlap,
    /// and the label stays inside the button for one and two lines
    #[test]
    fn ribbon_label_clears_the_icon_badge() {
        let (top, bottom) = (0.0_f32, 48.0_f32);
        let badge_bottom = top + 11.0 + 11.0;
        for lines in [1usize, 2] {
            let (last, line_h) = ribbon_label_layout(bottom, lines);
            let half = if lines > 1 { 9.5 * 0.62 } else { 10.5 * 0.62 };
            let first = last - (lines - 1) as f32 * line_h;
            assert!(first - half >= badge_bottom + 2.0, "{lines} line(s): label starts at {} under a badge ending at {badge_bottom}", first - half);
            assert!(last + half <= bottom, "{lines} line(s): label ends at {} below the button", last + half);
        }
    }

    #[test]
    fn the_interface_size_starts_at_the_setting_without_a_glide() {
        let mut s = None;
        assert_eq!(zoom_glide(&mut s, 1.25, 10.0, false), (1.25, false));
    }

    #[test]
    fn the_interface_size_glides_smoothly_to_the_new_value() {
        let mut s = None;
        zoom_glide(&mut s, 1.0, 0.0, false);
        // 100% -> 90%: every frame is between the two values, moves only one way, and ends exactly at 90%
        let mut last = 1.0_f32;
        for k in 1..=30 {
            let (z, moving) = zoom_glide(&mut s, 0.9, 1.0 + k as f64 / 120.0, false);
            assert!((0.9..=1.0).contains(&z), "frame {k}: {z}");
            assert!(z <= last + 1e-6, "frame {k}: went back up from {last} to {z}");
            // no single frame (120 Hz) jumps by more than half of the change
            assert!(last - z <= 0.05 + 1e-6, "frame {k}: jumped {}", last - z);
            last = z;
            if !moving {
                assert_eq!(z, 0.9);
            }
        }
        assert_eq!(zoom_glide(&mut s, 0.9, 5.0, false), (0.9, false));
    }

    #[test]
    fn a_new_size_during_a_glide_continues_from_the_shown_value() {
        let mut s = None;
        zoom_glide(&mut s, 1.0, 0.0, false);
        zoom_glide(&mut s, 0.9, 1.0, false);
        let (mid, _) = zoom_glide(&mut s, 0.9, 1.05, false);
        // the user clicks − again half-way: the next frame starts at the shown value, no jump
        let (next, moving) = zoom_glide(&mut s, 0.85, 1.05, false);
        assert!(moving);
        assert!((next - mid).abs() < 1e-6, "jumped from {mid} to {next}");
    }

    /// the glide also works through egui memory, frame after frame (the state must survive between frames)
    #[test]
    fn the_app_glides_the_interface_zoom_over_several_frames() {
        let ctx = egui::Context::default();
        let frame = |t: f64, target: f32| {
            let input = egui::RawInput { time: Some(t), ..Default::default() };
            let mut moving = false;
            let mut out = ctx.run_pass(input, |ctx| moving = apply_zoom_glide(ctx, target, false));
            out.textures_delta.clear();
            (ctx.zoom_factor(), moving)
        };
        frame(0.0, 1.0);
        frame(0.1, 1.0);
        // the user picks 90%: the next frames are in between, not at 90% at once
        let mut seen_between = 0;
        let mut t = 1.0;
        for _ in 0..40 {
            t += 1.0 / 60.0;
            let (z, _) = frame(t, 0.9);
            if z > 0.9 + 1e-4 && z < 1.0 - 1e-4 {
                seen_between += 1;
            }
        }
        assert!(seen_between >= 5, "only {seen_between} frames between 100% and 90%: the change jumped");
        assert!((frame(t + 1.0, 0.9).0 - 0.9).abs() < 1e-6, "ends exactly at 90%");
    }

    #[test]
    fn reduced_motion_changes_the_size_at_once() {
        let mut s = None;
        zoom_glide(&mut s, 1.0, 0.0, true);
        assert_eq!(zoom_glide(&mut s, 0.9, 1.0, true), (0.9, false));
    }

    #[test]
    fn coloured_icon_keeps_its_colour_on_the_dark_theme() {
        let tint = crate::theme::icon_tint("📁", true);
        assert!(tint.is_some());
        assert_eq!(badge_glyph_color(tint, Color32::GRAY), tint.unwrap());
    }

    /// every icon used by a ribbon button has a category colour (Settings › Coloured icons),
    /// so no command shows up as a plain grey glyph next to coloured ones
    #[test]
    fn every_ribbon_icon_has_a_colour() {
        let sources = [include_str!("../ui.rs"), include_str!("ribbon.rs"), include_str!("settings.rs")];
        let mut missing = Vec::new();
        for src in sources {
            for part in src.split("rbtn(ui, \"").skip(1) {
                let icon = &part[..part.find('"').unwrap_or(0)];
                if icon.is_empty() || icon.starts_with("fmt:") || icon.contains('{') {
                    continue;
                }
                if crate::theme::icon_tint(icon, true).is_none() && !missing.contains(&icon) {
                    missing.push(icon);
                }
            }
        }
        assert!(missing.is_empty(), "ribbon icons without a colour in theme::icon_tint: {missing:?}");
    }

    #[test]
    fn untinted_icon_follows_the_text_colour() {
        // disabled, selected and neutral commands have no tint: a disabled icon must stay grey
        let grey = Color32::from_gray(90);
        assert_eq!(badge_glyph_color(None, grey), grey);
    }
}
