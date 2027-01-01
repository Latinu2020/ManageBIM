//! The app settings window: appearance (including font / DPI), navigation,
//! DWG / DXF export, files and sync. All changes are saved
//! immediately to `settings.json`, so they are not lost on close.

use super::*;

/// The title of a Settings section: small caps in the accent color + a thin line (Revit / VS Code style).
fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(crate::i18n::tr(title).to_uppercase()).size(11.5).strong().color(accent()));
    let r = ui.available_rect_before_wrap();
    let y = ui.cursor().top() + 1.0;
    ui.painter().hline(r.left()..=r.right(), y, egui::Stroke::new(1.0_f32, crate::theme::border()));
    ui.add_space(6.0);
}

/// True if the search query matches any of the section keywords, English or Romanian (an empty query shows everything).
/// The query may be the start of a keyword or contain one; the Romanian keywords are written without diacritics.
fn section_matches(search: &str, keywords: &[&str]) -> bool {
    let q: String = search
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ă' | 'â' => 'a',
            'î' => 'i',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            c => c,
        })
        .collect();
    keywords.iter().any(|k| k.starts_with(&q) || q.contains(k))
}

#[cfg(test)]
#[test]
fn settings_search_finds_both_languages() {
    let words = ["theme", "tema", "marime"];
    for q in ["", "th", "Theme", "temă", "Mărimea textului"] {
        assert!(section_matches(q, &words), "{q}");
    }
    assert!(!section_matches("gravity", &words));
}

impl App {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open { return; }
        let mut open = self.settings_open;
        egui::Window::new(crate::i18n::tr("⚙ Settings"))
            .open(&mut open)
            .default_size([640.0, 660.0])
            .min_width(460.0)
            .min_height(320.0)
            .resizable(true)
            .show(ctx, |ui| {
                // ---- search box: filters the sections below by keyword
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.add(egui::TextEdit::singleline(&mut self.settings_palette_query)
                        .hint_text(crate::i18n::tr("Search settings…"))
                        .desired_width(280.0)
                        .id(egui::Id::unique("settings_search")));
                    ui.label(RichText::new(crate::i18n::tr("Type to filter sections and options")).weak().small());
                });
                ui.add_space(8.0);
                let search = self.settings_palette_query.to_lowercase();

                egui::ScrollArea::vertical().show(ui, |ui| {
                    // ------------------------------------------------ appearance
                    if section_matches(&search, &["appearance", "theme", "size", "font", "icon", "background", "texture", "lod", "language", "update", "cube", "aspect", "tema", "marime", "font", "pictogram", "iconit", "fundal", "textur", "limba", "actualiz", "cub"]) {
                        section_title(ui, "Appearance");
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Theme"));
                            for t in [Theme::Studio, Theme::Dark, Theme::Nord, Theme::TokyoNight, Theme::HighContrast, Theme::Light] {
                                if ui.selectable_label(self.settings.theme == t && !self.settings.theme_auto, crate::i18n::tr(t.label())).clicked() {
                                    self.set_theme(t);
                                }
                            }
                        });
                        if ui.checkbox(&mut self.settings.theme_auto, crate::i18n::tr("Follow the operating system (light / dark)")).on_hover_text(crate::i18n::tr("Uses the system light / dark setting and switches without a restart. Selecting a theme above turns this off.")).changed() {
                            if self.settings.theme_auto {
                                self.set_theme_auto();
                            } else {
                                self.settings.save();
                                self.theme_dirty = true;
                            }
                        }
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Density"));
                            for d in [crate::theme::Density::Compact, crate::theme::Density::Comfortable] {
                                if ui.selectable_label(self.settings.density == d, crate::i18n::tr(d.label())).clicked() {
                                    self.settings.density = d;
                                    self.settings.save();
                                    theme::set_density(d);
                                    self.theme_dirty = true;
                                }
                            }
                        }).response.on_hover_text(crate::i18n::tr("Compact: more room for the model. Comfortable: more air and larger hit targets."));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Interface size (fonts / DPI)"));
                            let mut pct = (self.settings.ui_scale * 100.0).round() as i32;
                            let before = pct;
                            zoom_stepper(ui, &mut pct);
                            if pct != before {
                                self.settings.ui_scale = pct as f32 / 100.0;
                                self.settings.save();
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("Scales the whole interface: text, tables, panels and dialogs. 100% = default. Use the + / − buttons for a stable, step-by-step change."));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Quick size"));
                            for p in [90, 100, 125, 150] {
                                let on = ((self.settings.ui_scale * 100.0).round() as i32) == p;
                                if ui.selectable_label(on, format!("{p}%")).clicked() && !on {
                                    self.settings.ui_scale = p as f32 / 100.0;
                                    self.settings.save();
                                }
                            }
                        });
                        if ui.checkbox(&mut self.settings.color_icons, crate::i18n::tr("Coloured ribbon icons")).on_hover_text(crate::i18n::tr("Colour the ribbon icons by what they do: files yellow, export blue, delete / clash red, measure green, view purple, section orange, search teal.")).changed() {
                            self.settings.save();
                        }
                        if ui.checkbox(&mut self.settings.check_updates, crate::i18n::tr("Check for updates at start-up")).on_hover_text(crate::i18n::tr("Reads the public release page on GitHub when ManageBIM starts; a new version shows an Update button in the status bar. Nothing about you or your models is sent.")).changed() {
                            self.settings.save();
                        }
                        if ui.checkbox(&mut self.settings.color_blind, crate::i18n::tr("Colour-blind safe clash colours")).on_hover_text(crate::i18n::tr("Uses blue / orange instead of red / green for clashing elements A / B (the Okabe–Ito palette). Text labels are shown alongside colours in the clash results.")).changed() {
                            self.settings.save();
                            self.colors_dirty = true;
                        }
                        if ui.checkbox(&mut self.settings.focus_ring, crate::i18n::tr("Focus ring (keyboard navigation)")).on_hover_text(crate::i18n::tr("Shows a visible ring around the focused element when navigating with Tab / arrow keys (WCAG AA).")).changed() {
                            self.settings.save();
                            theme::set_focus_ring(self.settings.focus_ring);
                            self.theme_dirty = true;
                        }
                        if ui.checkbox(&mut self.settings.reduced_motion, crate::i18n::tr("Reduced motion")).on_hover_text(crate::i18n::tr("Disables animations and transitions (fading, sliding, auto-zoom) for users sensitive to motion.")).changed() {
                            self.settings.save();
                            theme::set_reduced_motion(self.settings.reduced_motion);
                            self.theme_dirty = true;
                        }
                        if ui.checkbox(&mut self.settings.screen_reader, crate::i18n::tr("Screen reader support")).on_hover_text(crate::i18n::tr("Makes UI labels selectable text so screen readers can read them (NVDA, JAWS, Narrator).")).changed() {
                            self.settings.save();
                            theme::set_screen_reader(self.settings.screen_reader);
                            self.theme_dirty = true;
                        }
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("3D background"));
                            for (code, label, tip) in [("theme", "Theme", "The gradient of the current theme"), ("white", "White", "Clean white - for reports and prints"), ("grey", "Grey", "Neutral grey - good contrast for all colours"), ("black", "Black", "Black - for presentations"), ("sky", "Sky", "Blue sky gradient")] {
                                if ui.selectable_label(self.settings.vp_bg == code, crate::i18n::tr(label)).on_hover_text(crate::i18n::tr(tip)).clicked() {
                                    self.settings.vp_bg = code.into();
                                    self.settings.save();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("PBR texture size"));
                            let mut tier = self.settings.tex_res;
                            let mut changed = false;
                            for (t, px) in crate::materials::TEX_TIERS.iter().enumerate() {
                                let (label, tip) = match *px {
                                    8192 => ("8K", "Native 8192 px images, best for close-ups and large-format print. Uses ~256 MB per layer, so only one textured material loads at a time; needs a GPU with MAX_TEXTURE_SIZE ≥ 8192."),
                                    4096 => ("4K", "4096 px. Sharp detail, ~64 MB per layer; fewer materials load at once."),
                                    2048 => ("2K", "2048 px, from PBR 2K packs. ~16 MB per layer."),
                                    1024 => ("1K", "Good detail without using too much GPU memory."),
                                    _ => ("512", "Fastest, lowest memory. Textures are resampled down to 512 px."),
                                };
                                if ui.selectable_label(tier == t as u32, crate::i18n::tr(label)).on_hover_text(crate::i18n::tr(tip)).clicked() {
                                    tier = t as u32;
                                    changed = true;
                                }
                            }
                            if changed {
                                self.settings.tex_res = tier;
                                crate::materials::set_tex_tier(tier);
                                self.tex_layers.clear();
                                self.pbr_layers.clear();
                                self.tex_failed.clear();
                                self.tex_loaded_res = crate::materials::tex_size();
                                self.materials_changed();
                                self.settings.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("GPU texture budget")).on_hover_text(crate::i18n::tr("How much graphics memory the PBR textures may use. Auto = the safe per-resolution default (one 8K material, more at 4K / 2K / 1K). Raise it to load several 8K materials on a large GPU, or lower it on a laptop."));
                            let mut budget = self.settings.tex_budget_mb;
                            let mut changed = false;
                            for (mb, label, tip) in [
                                (0, "Auto", "The per-resolution default: about 768 MB at 8K, 384 MB at 4K, 256 MB at 2K and below"),
                                (512, "512 MB", "About two 8K layers (one PBR material) or eight 4K layers"),
                                (1024, "1 GB", "About four 8K layers (two PBR materials) or sixteen 4K layers"),
                                (2048, "2 GB", "About eight 8K layers (four PBR materials) or thirty-two 4K layers"),
                                (4096, "4 GB", "About sixteen 8K layers (eight PBR materials) - for large GPUs"),
                            ] {
                                if ui.selectable_label(budget == mb, crate::i18n::tr(label)).on_hover_text(crate::i18n::tr(tip)).clicked() {
                                    budget = mb;
                                    changed = true;
                                }
                            }
                            if changed {
                                self.settings.tex_budget_mb = crate::materials::set_texture_budget_mb(budget);
                                self.tex_layers.clear();
                                self.pbr_layers.clear();
                                self.tex_failed.clear();
                                self.tex_loaded_res = crate::materials::tex_size();
                                self.materials_changed();
                                self.settings.save();
                            }
                            ui.label(RichText::new(crate::trf!("(max {} layers now)", crate::materials::max_textures())).small().weak());
                        });
                        // 8K costs ~1 GB of GPU memory for a single material and freezes the view
                        // while the maps are decoded: say it where the option is chosen.
                        if crate::materials::tex_size() >= 8192 {
                            ui.label(egui::RichText::new(crate::i18n::tr("⚠ 8K is very heavy: about 1 GB of graphics memory for ONE material and a long freeze while the textures load. Raise the GPU texture budget to load more than one, or choose 4K unless you render close-ups / print large."))
                                .small().color(crate::theme::status_warn()));
                        }
                        if ui.checkbox(&mut self.settings.no_lod, crate::i18n::tr("Full detail in 3D view (disable adaptive LOD)"))
                            .on_hover_text(crate::i18n::tr("Normally small elements are skipped while the camera moves to keep the view smooth; the PNG / path trace render always uses the full model. Turn this on to see every element even while moving."))
                            .changed()
                        {
                            self.settings.save();
                        }
                    }

                    // ------------------------------------------------ selection + font
                    if section_matches(&search, &["selection", "highlight", "colour", "color", "strength", "default", "font", "language", "cube", "selectie", "evidentiere", "culoare", "intensitate", "implicit", "limba", "cub"]) {
                        ui.add_space(6.0);
                        section_title(ui, "Selection");
                        let mut sel_changed = false;
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Highlight colour"));
                            let mut c = Color32::from_rgb(self.settings.sel_rgb[0], self.settings.sel_rgb[1], self.settings.sel_rgb[2]);
                            if ui.color_edit_button_srgba(&mut c).changed() {
                                self.settings.sel_rgb = [c.r(), c.g(), c.b()];
                                sel_changed = true;
                            }
                            for (name, rgb) in [("Blue", [60, 140, 255]), ("Orange", [255, 140, 0]), ("Green", [40, 200, 90]), ("Magenta", [230, 50, 200]), ("Yellow", [255, 220, 0])] {
                                let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                                let (r, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                                ui.painter().rect_filled(r, crate::theme::RADIUS_SM, col);
                                if self.settings.sel_rgb == rgb {
                                    ui.painter().rect_stroke(r, crate::theme::RADIUS_SM, egui::Stroke::new(2.0_f32, ui.visuals().strong_text_color()), egui::StrokeKind::Middle);
                                }
                                if resp.on_hover_text(crate::i18n::tr(name)).clicked() {
                                    self.settings.sel_rgb = rgb;
                                    sel_changed = true;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Highlight strength"));
                            let mut pct = (self.settings.sel_mix * 100.0).round() as i32;
                            let r = ui.add(egui::Slider::new(&mut pct, 20..=100).step_by(5.0).suffix("%"));
                            if r.changed() {
                                self.settings.sel_mix = pct as f32 / 100.0;
                                sel_changed = true;
                            }
                            if ui.small_button(crate::i18n::tr("↺ Default")).clicked() {
                                self.settings.sel_rgb = crate::theme::default_sel_rgb();
                                self.settings.sel_mix = crate::theme::default_sel_mix();
                                sel_changed = true;
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("How strongly the selected elements are painted with the highlight colour (100% = solid colour)."));
                        if sel_changed {
                            self.settings.save();
                            self.looks.clear();
                            self.colors_dirty = true;
                        }
                        // the UI font: the bundled ones + all fonts in the system
                        let mut pick: Option<String> = None;
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Font"));
                            let r = ui.add(egui::TextEdit::singleline(&mut self.settings.font_family).desired_width(120.0));
                            if r.changed() {
                                self.settings.save();
                            }
                            let btn = ui.small_button("⏷");
                            let id = ui.make_persistent_id("mb_font_list");
                            if btn.clicked() {
                                egui::Popup::toggle_id(ui.ctx(), id);
                            }
                            egui::Popup::from_response(&btn).open_memory(None).id(id).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).layout(egui::Layout::top_down_justified(egui::Align::Min)).width(btn.rect.width()).show(|ui| {
                                ui.set_min_width(230.0);
                                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                                    for name in ["Inter", "Lato", "Default"] {
                                        let label = match name {
                                            "Default" => crate::i18n::tr("Default (egui)").to_string(),
                                            n => crate::trf!("{n}  (included)"),
                                        };
                                        if ui.selectable_label(self.settings.font_family == name, label).clicked() {
                                            pick = Some(name.to_string());
                                        }
                                    }
                                    ui.separator();
                                    let q = self.settings.font_family.trim().to_lowercase();
                                    let q = if q.is_empty() || q == "inter" || q == "lato" || q == "default" { String::new() } else { q };
                                    let mut shown = 0;
                                    for (n, _) in theme::system_fonts() {
                                        if !q.is_empty() && !n.to_lowercase().contains(&q) {
                                            continue;
                                        }
                                        if ui.selectable_label(false, n).clicked() {
                                            pick = Some(n.clone());
                                        }
                                        shown += 1;
                                        if shown >= 400 {
                                            break;
                                        }
                                    }
                                    if shown == 0 {
                                        ui.label(RichText::new(crate::i18n::tr("No system font matches.")).weak().small());
                                    }
                                });
                            });
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("Type a name or pick from the list: the two fonts included with ManageBIM, or any font installed in Windows."));
                        if let Some(f) = pick {
                            self.settings.font_family = f;
                            self.settings.save();
                            // forces reinstalling the font on the next frame
                            self.font_family_cur.clear();
                        }
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Font size (px)"));
                            let mut px = if self.settings.font_size > 0.0 { self.settings.font_size } else { 14.0 };
                            let r = ui.add(egui::Slider::new(&mut px, 10.0..=26.0));
                            if r.changed() && (!r.dragged() || r.drag_stopped()) {
                                self.settings.font_size = px;
                                self.settings.save();
                                self.theme_dirty = true;
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("The height of the text itself. Interface size scales the whole window; this sets the base text height (14 = default)."));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Annotation scale (3D labels)"));
                            let mut a = self.settings.annotation_scale;
                            if ui.add(egui::Slider::new(&mut a, 0.7..=2.0).step_by(0.1).suffix("×")).changed() {
                                self.settings.annotation_scale = a;
                                theme::set_annotation_scale(a);
                                self.settings.save();
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("Makes measurement labels, tags and grid bubbles in the 3D view larger or smaller, without changing the interface font."));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Language"));
                            if ui.button(if self.settings.romanian { "Română" } else { "English" }).clicked() {
                                self.toggle_language();
                            }
                        });
                        ui.checkbox(&mut self.settings.nav_bar, crate::i18n::tr("Floating navigation cube / bar in the 3D view"));
                    }

                    // ------------------------------------------------ sections & export (preferences)
                    if section_matches(&search, &["section", "export", "cut", "plane", "bcf", "hatch", "dimension", "level", "title", "ifc", "class", "map", "graphics", "software", "render", "gpu", "sectiun", "taietur", "plan", "hasur", "cota", "cote", "nivel", "titlu", "clasific", "hart", "grafica", "randare"]) {
                        ui.separator();
                        section_title(ui, "Sections & export");
                        if ui.checkbox(&mut self.settings.snap_cut_to_grid, crate::i18n::tr("Snap the cut plane to grids / levels")).changed() {
                            self.settings.save();
                        }
                        if ui.checkbox(&mut self.settings.show_cad_plane, crate::i18n::tr("Highlight the cut plane in 3D")).on_hover_text(crate::i18n::tr("Off by default: the cut plane quad and drag handle appear only when you turn this on.")).changed() {
                            self.settings.save();
                        }
                        ui.label(RichText::new(crate::i18n::tr("Point clouds in the 2D section")).strong());
                        ui.horizontal_wrapped(|ui| {
                            let mut ch = false;
                            ch |= ui.checkbox(&mut self.settings.cloud_lines, crate::i18n::tr("Contour lines")).on_hover_text(crate::i18n::tr("Straight lines with closed corners, from the points that the cut plane crosses (layer CLOUD_LINES in DWG / PDF). Only in the 2D section; the Multi-view keeps the dots.")).changed();
                            ch |= ui.checkbox(&mut self.settings.cloud_dots, crate::i18n::tr("Dots")).on_hover_text(crate::i18n::tr("One dot per 1 cm of scanned surface (layer CLOUD).")).changed();
                            if ch {
                                self.settings.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Slab thickness"));
                            if ui.add(egui::Slider::new(&mut self.settings.cloud_slab_cm, 1.0..=300.0).logarithmic(true).suffix(" cm")).on_hover_text(crate::i18n::tr("The points within half this thickness of the cut plane are used. A thin slab (5 - 10 cm) gives the exact cut; a thick one (100 - 300 cm) gives the footprint of everything above the floor.")).changed() {
                                self.settings.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Line tolerance"));
                            if ui.add(egui::Slider::new(&mut self.settings.cloud_tol_cm, 1.0..=20.0).suffix(" cm")).on_hover_text(crate::i18n::tr("How far from a line a point can be and still belong to it (a rough scan or a curved wall needs more).")).changed() {
                                self.settings.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Noise filter"));
                            if ui.add(egui::Slider::new(&mut self.settings.cloud_noise, 1..=8).suffix(crate::i18n::tr(" neighbours"))).on_hover_text(crate::i18n::tr("A cell of the scan with fewer occupied neighbours is noise and does not make a line (a point on a wall has two, one on each side).")).changed() {
                                self.settings.save();
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("BCF export version"));
                            for (v, label) in [(2u8, "2.1"), (3, "3.0")] {
                                if ui.selectable_label(self.settings.bcf_version == v, label).clicked() {
                                    self.settings.bcf_version = v;
                                    self.settings.save();
                                }
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("BCF 3.0 places comments inside the Topic (newer BIMcollab / Solibri)."));
                        if ui.checkbox(&mut self.settings.issues_auto_resolve, crate::i18n::tr("Resolve issues when their elements change in a new version")).on_hover_text(crate::i18n::tr("When a model is refreshed or sent again from Revit / Navisworks, an Open or In Progress issue whose elements were moved, reshaped or removed becomes Resolved, with a comment that says what changed. When only properties changed, the comment is added and the issue stays open.")).changed() {
                            self.settings.save();
                        }
                        ui.label(RichText::new(crate::i18n::tr("The cut options (view, hatch, dimensions, levels, title block) are in the Annotation tab; the IFC class mapping in BIM › Map classes.")).small().weak());
                        ui.separator();
                        section_title(ui, "Graphics");
                        ui.horizontal(|ui| {
                            let avail = crate::softgl::available();
                            let r = ui.add_enabled(avail, egui::Checkbox::new(&mut self.settings.software_gl, crate::i18n::tr("Software rendering (Mesa llvmpipe)")))
                                .on_hover_text(crate::i18n::tr("Draws with the processor instead of the graphics card: for virtual machines, old Remote Desktop sessions or drivers without OpenGL 3.3. Much slower. Applies when ManageBIM starts."))
                                .on_disabled_hover_text(crate::i18n::tr("Mesa is not installed with this copy of ManageBIM."));
                            if r.changed() {
                                self.settings.save();
                            }
                            if self.settings.software_gl != crate::softgl::active() && ui.button(crate::i18n::tr("Restart now")).clicked() {
                                let on = self.settings.software_gl;
                                self.restart_for_graphics(ui.ctx(), on);
                            }
                        });
                        ui.label(RichText::new(if crate::softgl::active() { crate::i18n::tr("Now: software rendering (Mesa).") } else { crate::i18n::tr("Now: the graphics card.") }).small().weak());
                    }

                    // ------------------------------------------------ navigation
                    if section_matches(&search, &["navigation", "unit", "walk", "speed", "eye", "height", "gravity", "collision", "decimal", "osnap", "snap", "radius", "vertex", "midpoint", "edge", "surface", "navigare", "unitat", "mers", "vitez", "ochi", "inaltime", "gravitati", "coliziun", "zecimal", "raza", "varf", "mijloc", "muchi", "suprafat"]) {
                        ui.separator();
                        section_title(ui, "Navigation & units");
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Walk speed (m/s)"));
                            if ui.add(egui::DragValue::new(&mut self.settings.walk_speed).range(0.2..=10.0).speed(0.1)).changed() {
                                self.settings.save();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Eye height (m)"));
                            if ui.add(egui::DragValue::new(&mut self.settings.eye_height).range(0.8..=2.5).speed(0.05)).changed() {
                                self.settings.save();
                            }
                        });
                        if ui.checkbox(&mut self.settings.gravity, crate::i18n::tr("Gravity when walking")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.collision, crate::i18n::tr("Collision with geometry")).changed() { self.settings.save(); }
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Units"));
                            for (code, label) in crate::app::Unit::ALL {
                                if ui.selectable_label(self.settings.unit_system == code, label).clicked() {
                                    self.settings.unit_system = code.into();
                                    self.settings.units_mm = code == "mm";
                                    crate::app::set_unit(crate::app::Unit::from_code(code));
                                    self.settings.save();
                                }
                            }
                            ui.label(crate::i18n::tr("decimals"));
                            if ui.add(egui::DragValue::new(&mut self.settings.unit_precision).range(0..=6)).changed() {
                                crate::app::set_precision(self.settings.unit_precision);
                                self.settings.save();
                            }
                        });
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("OSNAP (F3)");
                            ui.checkbox(&mut self.osnap_on, crate::i18n::tr("On"))
                                .on_hover_text(crate::i18n::tr("Object Snap: snap to geometry while measuring, relocating or picking grid points. F3 toggles it."));
                            ui.label(crate::i18n::tr("radius"));
                            let r = ui.add(egui::Slider::new(&mut self.settings.snap_radius, 6.0..=40.0).suffix(" px").integer())
                                .on_hover_text(crate::i18n::tr("How far from the cursor a vertex / midpoint / edge is caught; the snap marker grows with it"));
                            if r.changed() && (!r.dragged() || r.drag_stopped()) {
                                self.settings.save();
                            }
                            // preview: the capture circle and the vertex marker at this size
                            let rad = self.settings.snap_radius;
                            let (pr, _) = ui.allocate_exact_size(egui::vec2(rad * 2.0 + 6.0, rad * 2.0 + 6.0), egui::Sense::hover());
                            let cyan = Color32::from_rgb(120, 230, 255);
                            ui.painter().circle_stroke(pr.center(), rad, egui::Stroke::new(1.0_f32, cyan.gamma_multiply(0.5)));
                            let z = (rad / 12.0).clamp(0.8, 3.0);
                            ui.painter().rect_stroke(egui::Rect::from_center_size(pr.center(), egui::Vec2::splat(11.0 * z)), 0.0, egui::Stroke::new(2.0 * z.sqrt(), cyan), egui::StrokeKind::Middle);
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Snap to"));
                            for (bit, name) in [(1u8, "Vertex"), (2, "Midpoint"), (4, "Edge"), (8, "Surface")] {
                                let on = self.settings.snap_types & bit != 0;
                                let mut t = on;
                                if ui.checkbox(&mut t, crate::i18n::tr(name)).changed() {
                                    if t { self.settings.snap_types |= bit; } else { self.settings.snap_types &= !bit; }
                                    self.settings.save();
                                }
                            }
                        });
                    }

                    // ------------------------------------------------ keyboard shortcuts
                    if section_matches(&search, &["keyboard", "shortcut", "binding", "key", "reset", "tastatur", "scurtatur", "taste", "reset"]) {
                        ui.separator();
                        section_title(ui, "Keyboard shortcuts");
                        ui.label(RichText::new(crate::i18n::tr("Click a binding, press the new keys, then Enter. Esc cancels.")).small().weak());
                        let mut reset = false;
                        egui::Grid::new("kb_grid").num_columns(3).spacing([10.0, 4.0]).show(ui, |ui| {
                            for (cmd, _default) in crate::keybind::COMMANDS {
                                ui.label(cmd.replace('_', " "));
                                let cur = crate::keybind::binding(&self.settings.keybinds, cmd);
                                let id = egui::Id::unique(("kb_edit", cmd));
                                let editing: Option<String> = ui.data(|d| d.get_temp(id));
                                let mut buf = editing.clone().unwrap_or_else(|| cur.clone());
                                let te = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(120.0));
                                if editing.is_none() && te.clicked() {
                                    ui.data_mut(|d| d.insert_temp(id, cur.clone()));
                                }
                                if editing.is_some() {
                                    if ui.input(|k| k.key_pressed(Key::Enter)) {
                                        if let Some(conflict) = crate::keybind::conflicts(&self.settings.keybinds, cmd, &buf) {
                                            self.toast(format!("Conflict with '{conflict}'"));
                                        } else {
                                            if buf == crate::keybind::binding(&self.settings.keybinds, cmd) { self.settings.keybinds.remove(cmd); }
                                            else { self.settings.keybinds.insert(cmd.to_string(), buf.clone()); }
                                            self.settings.save();
                                        }
                                        ui.data_mut(|d| d.remove::<String>(id));
                                    } else if ui.input(|k| k.key_pressed(Key::Escape)) {
                                        ui.data_mut(|d| d.remove::<String>(id));
                                    }
                                }
                                if ui.small_button("↺").on_hover_text(crate::i18n::tr("Reset to default")).clicked() {
                                    self.settings.keybinds.remove(cmd);
                                    self.settings.save();
                                }
                                ui.end_row();
                            }
                        });
                        if ui.small_button(crate::i18n::tr("Reset all shortcuts")).clicked() { reset = true; }
                        if reset { self.settings.keybinds.clear(); self.settings.save(); }
                    }

                    // ------------------------------------------------ shareable profile
                    if section_matches(&search, &["profile", "export", "import", "share", "mbprofile", "profil", "partaj"]) {
                        ui.separator();
                        section_title(ui, "Settings profile");
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr("📤 Export profile (.mbprofile)")).on_hover_text(crate::i18n::tr("Save theme, panels, shortcuts, units and filters to a file you can share with colleagues")).clicked() {
                                self.request_path(Purpose::ExportSettingsProfile);
                            }
                            if ui.button(crate::i18n::tr("📥 Import profile")).on_hover_text(crate::i18n::tr("Load a .mbprofile. Local paths (recent files, tools) are not imported.")).clicked() {
                                self.request_path(Purpose::ImportSettingsProfile);
                            }
                        });
                    }

                    // ------------------------------------------------ workspace presets
                    if section_matches(&search, &["workspace", "preset", "layout", "panels", "spatiu", "aranjar", "panou", "panouri"]) {
                        ui.separator();
                        section_title(ui, "Workspace presets");
                        ui.label(RichText::new(crate::i18n::tr("Save and restore the whole panel arrangement (Coordination, Modeling, Presentation, 4D…).")).weak().small());
                        // ready-made layouts per task (built from scratch, independent of the current panels)
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(crate::i18n::tr("Task layouts")).strong());
                            for t in [crate::layout::TaskLayout::Coordination, crate::layout::TaskLayout::Drawing, crate::layout::TaskLayout::Review] {
                                if ui.button(crate::i18n::tr(t.label())).on_hover_text(crate::i18n::tr(t.tip())).clicked() {
                                    self.settings.layout = t.build();
                                    self.settings.save();
                                    self.toast(format!("{} layout applied", t.label()));
                                }
                            }
                        });
                        let names = ["1 · Coordination", "2 · Modeling", "3 · Presentation", "4 · 4D"];
                        for (i, name) in names.into_iter().enumerate() {
                            let has = self.settings.workspaces[i].is_some();
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(crate::i18n::tr(name)).strong());
                                if ui.small_button(crate::i18n::tr("Save")).on_hover_text(crate::i18n::tr("Save the current panel arrangement in this slot")).clicked() {
                                    self.settings.workspaces[i] = Some(self.settings.layout.clone());
                                    self.settings.save();
                                    self.toast(format!("Workspace {} saved", i + 1));
                                }
                                if ui.add_enabled(has, egui::Button::new(crate::i18n::tr("Restore"))).on_hover_text(crate::i18n::tr("Restore this panel arrangement")).clicked() {
                                    if let Some(layout) = self.settings.workspaces[i].clone() {
                                        self.settings.layout = layout;
                                        self.settings.layout.fixup();
                                        self.settings.save();
                                        self.toast(format!("Workspace {} restored", i + 1));
                                    }
                                }
                                if ui.add_enabled(has, egui::Button::new("✖")).on_hover_text(crate::i18n::tr("Clear this slot")).clicked() {
                                    self.settings.workspaces[i] = None;
                                    self.settings.save();
                                }
                                ui.label(RichText::new(if has { crate::i18n::tr("saved") } else { crate::i18n::tr("empty") }).weak().small());
                            });
                        }
                    }

                    // ------------------------------------------------ files / sync
                    if section_matches(&search, &["script", "folder", "file", "cache", "sync", "live", "link", "revit", "navis", "dosar", "fisier", "sincroniz", "legatur"]) {
                        ui.separator();
                        section_title(ui, "Scripts");
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Scripts folder"));
                            if ui.add(egui::TextEdit::singleline(&mut self.settings.scripts_dir).desired_width(280.0).hint_text(crate::i18n::tr("default: %APPDATA%\\ManageBIM\\Scripts"))).changed() {
                                self.settings.save();
                            }
                        })
                        .response
                        .on_hover_text(crate::i18n::tr("Leave empty for the default folder. Change it any time - the Script console picks it up immediately."));
                        ui.label(RichText::new(super::script::dir(&self.settings.scripts_dir).display().to_string()).weak().small());

                        ui.separator();
                        section_title(ui, "Files & live link");
                        if ui.checkbox(&mut self.settings.auto_cache, crate::i18n::tr("Create a .bimc cache when opening a model")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.use_cache, crate::i18n::tr("Open the up-to-date .bimc cache instead of the source")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.private_mode, crate::i18n::tr("Private mode: do not remember recently opened files")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.clear_recent_on_exit, crate::i18n::tr("Clear recent files list on exit")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.sync_selection, crate::i18n::tr("Sync selection with Revit / Navisworks")).changed() { self.settings.save(); }
                        if ui.checkbox(&mut self.settings.sync_follow, crate::i18n::tr("Zoom to the selection coming from Revit / Navisworks")).changed() { self.settings.save(); }
                    }

                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Settings are saved automatically in settings.json")).weak().small());
                });
            });
        self.settings_open = open;
    }
}
