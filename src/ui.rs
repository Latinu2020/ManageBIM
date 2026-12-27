//! Graphical interface (egui): menus, toolbar, panels, 3D viewport.
use crate::app::*;
use crate::clash::{ClashStatus, ClashType};
use crate::model::ElemId;
use crate::theme::{self, Palette, Theme};
use crate::timeline::{self, TaskKind};
use crate::anim::{Animation, Background};
use crate::video::VideoFormat;
use crate::materials::MatTarget;
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, Vec2 as EV};
use egui_extras::{Column, TableBuilder};
use glam::{Mat4, Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use std::sync::Arc;
use std::time::Instant;

mod analysis;
mod tree_props;
mod coordination;
mod time;
mod tools;
mod help;
mod output;
mod table;
mod script;
mod settings;
mod script_catalog;
mod script_builder_ui;
mod materials_panel;
mod lighting_panel;
mod classification_panel;
mod coord_panel;
mod update_panel;
mod script_window;
mod pathtrace_window;
mod prop_editor;
mod mcp_window;
mod smart_sets;
mod dashboard;
mod report_template_ui;
mod health;
mod site_updates;
mod review;
mod workflow;
pub(crate) use health::health_color;
mod levels;
mod ribbon;
mod shortcuts;
mod menus;
mod dialogs;
mod selftest;
use selftest::{ask_screenshot, take_screenshot};
mod manual;
mod windows;
mod commands;
use commands::*;
use ribbon::*;
mod viewport;
mod redlines;
pub use redlines::draw_redlines;
use redlines::red_hit;
mod nav_bar;
mod view_cube;
mod start_page;
mod docking;
mod cad2d;

/// Where egui must put the top-left corner of a text turned by `angle` (radians, clockwise on screen) so that its
/// bottom-left corner - the insertion point of a drawing - lands on `at`.
fn text_origin(at: Pos2, height: f32, angle: f32) -> Pos2 {
    at + egui::vec2(angle.sin() * height, -angle.cos() * height)
}

/// The first line of a drawing's text, `size` pixels high. Used by the 2D window and the 3D view.
fn drawing_text(painter: &egui::Painter, at: Pos2, size: f32, angle: f32, text: &str, col: Color32) {
    let galley = painter.layout_no_wrap(text.lines().next().unwrap_or("").to_string(), FontId::proportional(size), col);
    let pos = text_origin(at, galley.size().y, angle);
    painter.add(egui::epaint::TextShape::new(pos, galley, col).with_angle(angle));
}

#[cfg(test)]
mod drawing_text_tests {
    use super::*;

    #[test]
    fn the_insertion_point_is_the_bottom_left_corner_at_any_angle() {
        let at = Pos2::new(100.0, 100.0);
        let near = |a: Pos2, x: f32, y: f32| (a.x - x).abs() < 1e-3 && (a.y - y).abs() < 1e-3;
        assert!(near(text_origin(at, 20.0, 0.0), 100.0, 80.0), "level text: one line above");
        // reading upwards (a vertical dimension): the top of the letters points left
        assert!(near(text_origin(at, 20.0, -FRAC_PI_2), 80.0, 100.0));
    }
}
mod ifc_mapping;

/// A site photo (web viewer notes: a JPEG, base64) at most `max_w` wide and high (a portrait photo from a phone
/// stays as small as a landscape one); decoded once and kept as a texture.
/// Hovering shows it larger.
pub(crate) fn site_photo(ui: &mut egui::Ui, b64: &str, max_w: f32) -> egui::Response {
    site_photo_in(ui, b64, egui::vec2(max_w, max_w))
}

/// A site photo fitted in a box (never enlarged), the full size on hover.
pub(crate) fn site_photo_in(ui: &mut egui::Ui, b64: &str, max: egui::Vec2) -> egui::Response {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b64.hash(&mut h);
    let id = egui::Id::unique(("site_photo", h.finish()));
    let tex = match ui.ctx().data(|d| d.get_temp::<Option<egui::TextureHandle>>(id)) {
        Some(t) => t,
        None => {
            use base64::Engine;
            let t = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .ok()
                .and_then(|b| crate::materials::decode_bytes(&b).ok())
                .map(|(w, h, px)| ui.ctx().load_texture(format!("site_photo_{id:?}"), egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px), egui::TextureOptions::LINEAR));
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    match tex {
        Some(t) => {
            let size = t.resolution_vec2();
            let fit = |m: egui::Vec2| size * (m.x / size.x.max(1.0)).min(m.y / size.y.max(1.0)).min(1.0);
            ui.add(egui::Image::new((t.id(), fit(max))).corner_radius(4.0)).on_hover_ui(|ui| {
                ui.add(egui::Image::new((t.id(), fit(egui::vec2(720.0, 720.0)))));
            })
        }
        None => ui.label(crate::theme::icon_job(egui_phosphor::regular::CAMERA, "photo (cannot be read)", 12.5, ui.visuals().weak_text_color())),
    }
}
pub use prop_editor::PropEditor;

/// accent color of the current theme (Dark / Light / Nord)
/// `ui.columns` which puts the columns one under another when one would be narrower than `min_w`
/// (a wide panel docked at a side). The columns are filled together, so the heights come from the previous pass.
fn columns_or_stack<R>(ui: &mut egui::Ui, n: usize, min_w: f32, add: impl FnOnce(&mut [egui::Ui]) -> R) -> R {
    let (w, gap) = (ui.available_width(), 10.0);
    if w >= min_w * n as f32 {
        return ui.columns(n, |c| add(c));
    }
    let id = ui.scope_id().with(("columns_or_stack", n));
    let known: Vec<f32> = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| vec![0.0; n]);
    let top = ui.cursor().min;
    let mut y = top.y;
    let mut cols: Vec<egui::Ui> = known
        .iter()
        .enumerate()
        .map(|(i, h)| {
            // a list which fills its column gets a readable height, longer content still grows
            let r = Rect::from_min_size(Pos2::new(top.x, y), EV::new(w, 220.0));
            y += h + gap;
            let mut c = ui.new_child(egui::UiBuilder::new().id_salt(("stack", i)).max_rect(r).layout(egui::Layout::top_down_justified(egui::Align::Min)));
            c.set_width(w);
            c
        })
        .collect();
    let out = add(&mut cols);
    let now: Vec<f32> = cols.iter().map(|c| c.min_rect().height()).collect();
    let size = EV::new(cols.iter().map(|c| c.min_rect().width()).fold(w, f32::max), now.iter().sum::<f32>() + gap * n as f32);
    ui.allocate_rect(Rect::from_min_size(top, size), egui::Sense::hover());
    if now.iter().zip(&known).any(|(a, b)| (a - b).abs() > 0.5) {
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_discard("the heights of the stacked columns");
    }
    out
}

#[cfg(test)]
mod stack_tests {
    use super::*;

    #[test]
    fn narrow_columns_are_stacked_without_overlap() {
        let ctx = egui::Context::default();
        let mut rects = Vec::new();
        for width in [900.0, 250.0] {
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, EV::new(width, 700.0))), ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    columns_or_stack(ui, 2, 200.0, |c| {
                        for c in c.iter_mut() {
                            for _ in 0..5 {
                                c.label("text");
                            }
                        }
                        rects = c.iter().map(|c| c.min_rect()).collect();
                    });
                });
                out.textures_delta.clear();
            }
            assert_eq!(rects[0].top() == rects[1].top(), width > 400.0, "{width}: {rects:?}");
            assert!(!rects[0].shrink(1.0).intersects(rects[1].shrink(1.0)), "{width}: {rects:?}");
        }
    }
}

fn accent() -> Color32 {
    crate::theme::accent()
}

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn to_screen(vp: &Mat4, rect: Rect, p: Vec3) -> Option<Pos2> {
    let c = *vp * p.extend(1.0);
    if c.w <= 1e-4 {
        return None;
    }
    let n = c.truncate() / c.w;
    Some(Pos2::new(rect.left() + (n.x * 0.5 + 0.5) * rect.width(), rect.top() + (1.0 - (n.y * 0.5 + 0.5)) * rect.height()))
}

fn label_bg(p: &egui::Painter, pos: Pos2, text: &str, col: Color32) {
    let g = p.layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::annotation_font_size(13.0)), Color32::WHITE);
    let r = Rect::from_min_size(pos + EV::new(8.0, -8.0 - g.size().y), g.size()).expand(4.0);
    p.rect_filled(r, 4.0, Color32::from_black_alpha(190));
    p.rect_stroke(r, 4.0, Stroke::new(1.0_f32, col), egui::StrokeKind::Middle);
    p.galley(r.min + EV::splat(4.0), g, Color32::WHITE);
}

/// A note next to the point `at` of the 3D view: wrapped, on the side with room (left of the point near the right edge,
/// where the ViewCube is) and always whole inside `view`.
fn callout(p: &egui::Painter, view: Rect, at: Pos2, text: &str, col: Color32) {
    let font = FontId::proportional(crate::theme::annotation_font_size(12.5));
    let g = p.layout(text.to_string(), font, Color32::WHITE, 300.0_f32.min(view.width() * 0.4));
    let r = callout_rect(view, at, g.size() + EV::new(18.0, 12.0));
    let to = Pos2::new(at.x.clamp(r.min.x, r.max.x), at.y.clamp(r.min.y, r.max.y));
    let d = to - at;
    if d.length() > 14.0 {
        p.line_segment([at + d.normalized() * 14.0, to], Stroke::new(1.5_f32, col));
    }
    p.rect_filled(r, 6.0, Color32::from_black_alpha(235));
    // a coloured edge ties the note to its ring
    p.rect_filled(Rect::from_min_size(r.min, EV::new(3.0, r.height())), egui::CornerRadius { nw: 6, sw: 6, ne: 0, se: 0 }, col);
    p.galley(r.min + EV::new(11.0, 6.0), g, Color32::WHITE);
}

/// Where a note of the size `size` goes: above and beside the point, moved back inside the view.
fn callout_rect(view: Rect, at: Pos2, size: EV) -> Rect {
    const GAP: f32 = 26.0;
    // the ViewCube and its buttons take the right side of the view
    const CUBE: f32 = 150.0;
    let right = at.x + GAP + size.x <= view.max.x - CUBE;
    let x = if right { at.x + GAP } else { at.x - GAP - size.x };
    let room = view.shrink(6.0);
    let x = x.min(room.max.x - size.x).max(room.min.x);
    let y = (at.y - GAP - size.y).min(room.max.y - size.y).max(room.min.y);
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// like `label_bg`, centered horizontally on `pos` (the text above the point)
fn label_bg_center(p: &egui::Painter, pos: Pos2, text: &str, col: Color32) {
    let w = p.layout_no_wrap(text.to_string(), FontId::proportional(crate::theme::annotation_font_size(13.0)), Color32::WHITE).size().x;
    label_bg(p, pos - EV::new(w * 0.5 + 8.0, 0.0), text, col);
}

fn date_edit(ui: &mut egui::Ui, id: egui::Id, d: &mut i32) -> bool {
    let mut s = ui.data_mut(|m| m.get_temp::<String>(id)).unwrap_or_else(|| timeline::fmt_date(*d));
    let r = ui.add(egui::TextEdit::singleline(&mut s).id(id).desired_width(78.0));
    let mut changed = false;
    if r.has_focus() {
        if let Some(v) = timeline::parse_date(&s) {
            if v != *d {
                *d = v;
                changed = true;
            }
        }
        ui.data_mut(|m| m.insert_temp(id, s));
    } else {
        ui.data_mut(|m| m.remove::<String>(id));
    }
    changed
}

impl eframe::App for App {
    /// normal shutdown: no recovery offer on the next start
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.autosave.finish();
        if self.settings.clear_recent_on_exit {
            self.settings.recent.clear();
            crate::app::recent_thumbs::prune_recent_thumbs(&[]);
            self.settings.save();
        }
        // a large model has millions of texts and arrays: freeing them one by one takes seconds, the system frees the
        // whole process at once. Models own no files (the other Drops, temporary folders included, still run).
        std::mem::forget(std::mem::take(&mut self.models));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let t_top = Instant::now();
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.self_screenshot(ctx);
        self.self_bench(ctx);
        // the window X / Alt+F4 / File › Exit asks for confirmation first; the screenshot and bench modes close by themselves
        if std::env::var_os("MANAGEBIM_SCREENSHOT").is_none() && std::env::var_os("MANAGEBIM_BENCH").is_none() {
            if ctx.input(|i| i.viewport().close_requested()) {
                if self.exit_ok {
                    self.exit_ok = false;
                    // "Save and close" of a .bimd: the file is written on a thread, which must finish first
                    if !self.wait_bimd_publish() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.exit_ask = true;
                }
            } else {
                self.exit_ok = false;
            }
        }
        // the light bounces of the renders follow the setting (also for CPU renders and AI captures)
        crate::pathtrace::set_light_bounces(self.settings.light_bounces);
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        if dt > 0.0 {
            self.fps = self.fps * 0.9 + (1.0 / dt) * 0.1;
        }
        if self.theme_dirty {
            theme::apply(ctx, self.settings.theme);
            self.theme_dirty = false;
        }
        // size of the whole interface (fonts + tables + panels). egui's own Ctrl+- / Ctrl+= zoom is off:
        // it changed the scale for one frame before the setting put it back (a visible jump). The same keys
        // now change the setting, and every change glides there in ~0.2 s instead of jumping.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let zoom_key = ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::COMMAND, Key::Minus) {
                Some(-5)
            } else if i.consume_key(egui::Modifiers::COMMAND, Key::Equals) || i.consume_key(egui::Modifiers::COMMAND, Key::Plus) {
                Some(5)
            } else if i.consume_key(egui::Modifiers::COMMAND, Key::Num0) {
                Some(0)
            } else {
                None
            }
        });
        if let Some(step) = zoom_key {
            let pct = (self.settings.ui_scale * 100.0).round() as i32;
            let pct = if step == 0 { 100 } else { (pct + step).clamp(75, 200) };
            self.settings.ui_scale = pct as f32 / 100.0;
            self.settings.save();
        }
        if apply_zoom_glide(ctx, self.settings.ui_scale, self.settings.reduced_motion) {
            ctx.request_repaint();
        }
        // text height (0 = default); the themes read it when applied
        theme::set_font_base(self.settings.font_size);
        theme::set_annotation_scale(self.settings.annotation_scale);
        theme::set_density(self.settings.density);
        theme::set_reduced_motion(self.settings.reduced_motion);
        theme::set_focus_ring(self.settings.focus_ring);
        theme::set_screen_reader(self.settings.screen_reader);
        // the "Auto" theme follows the operating system (cheap: the OS value is cached)
        if self.settings.theme_auto {
            let t = if theme::os_dark() { Theme::Dark } else { Theme::Light };
            if self.settings.theme != t {
                self.settings.theme = t;
                self.theme_dirty = true;
            }
        }
        // a font change applies immediately (re-fonting is expensive, only on change)
        if self.font_family_cur != self.settings.font_family {
            self.font_family_cur = self.settings.font_family.clone();
            theme::install_fonts_with(ctx, &self.settings.font_family);
            self.theme_dirty = true;
        }
        // the length unit chosen in the status bar / Settings / View › Options (m, cm, mm, ft-in, ft, in)
        crate::app::set_unit(crate::app::Unit::from_code(&self.settings.unit_system));
        crate::app::set_precision(self.settings.unit_precision);
        self.poll_jobs();
        self.poll_bimd_jobs();
        // DWG / DXF overlay and grid imports run on a background thread
        self.cad_import_step();
        // nothing else wakes the interface when the reading thread finishes: ask for a frame while it runs
        if self.cad_import.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.mcp_step(ctx);
        self.check_file_changes();
        if self.loaded_models().next().is_some() {
            // the app idles without input: we wake it periodically so it notices modified files
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        self.update_mode();
        self.anim_tick(dt);
        self.cam_anim_tick(dt);
        self.gravity_tick(dt);
        self.report_step(ctx);
        self.dashboard_step(ctx);
        self.recent_thumb_step(ctx);
        self.render_step();
        self.pathtrace_step(ctx);
        self.update_sim(dt);

        // files dragged into the window
        let dropped: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_string_lossy().to_string()).collect());
        for p in dropped {
            self.open_path(&p, true);
        }
        self.shortcuts(ctx);
        // test-only: open the requested window (UI screenshot smoke tests)
        if !self.test_window.is_empty() {
            let w = std::mem::take(&mut self.test_window);
            match w.as_str() {
                "file-menu" => self.test_file_menu = true,
                // the manual, on the chapter MANAGEBIM_TEST_PAGE
                "manual" => {
                    self.manual_open = true;
                    self.manual_page = std::env::var("MANAGEBIM_TEST_PAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                }
                // a point cloud in the 2D View: the section box around it, the Top view in the middle of the box
                "cloud-2d" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "cloud-2d" => {
                    let bb = self.scene_aabb();
                    if bb.is_valid() {
                        self.section.enabled = true;
                        self.section.mode = crate::app::SectionMode::Box;
                        self.section.bmin = (bb.min - glam::Vec3::splat(1.0)).to_array();
                        self.section.bmax = (bb.max + glam::Vec3::splat(1.0)).to_array();
                        self.settings.cad_view = crate::app::CadView::Top;
                        self.settings.cad_view_pos = std::env::var("MANAGEBIM_TEST_POS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.45);
                    }
                    self.sec.preview_open = true;
                }
                // the 2D drawing of a section box over the model
                "section-2d" | "multi-view" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "section-2d" | "multi-view" => {
                    let bb = self.scene_aabb();
                    self.section.enabled = true;
                    self.section.mode = crate::app::SectionMode::Box;
                    self.section.bmin = (bb.min - glam::Vec3::splat(1.0)).to_array();
                    self.section.bmax = (bb.max + glam::Vec3::splat(1.0)).to_array();
                    self.settings.cad_view = crate::app::CadView::Top;
                    self.settings.cad_view_pos = 0.45;
                    self.sec.preview_open = w == "section-2d";
                    self.mv_open = w == "multi-view";
                }
                "clash-map" if !self.loads.is_empty() => self.test_window = w,
                "clash-map" => {
                    self.show_clash_map = true;
                    if self.clash.tests.first().is_some_and(|t| t.results.is_empty()) {
                        self.run_clash_blocking(0);
                    }
                    // run_clash_blocking clears the selection; select the first clash for the suggestion
                    if self.clash.tests.first().is_some_and(|t| !t.results.is_empty()) {
                        self.cur_result = Some(0);
                        // an issue on the first clash: the screenshot shows the flag marker and the legend row
                        self.clash_issue(false);
                        // a red cloud markup with a note on that issue, shown in 3D as a click on its flag does
                        if std::env::var_os("MANAGEBIM_TEST_MARKUP").is_some() {
                            let i = self.viewpoints.len() - 1;
                            self.viewpoints[i].redlines.push(crate::markup::Redline { kind: crate::markup::RedKind::Cloud, pts: vec![[-0.2, -0.12], [0.1, 0.1]], color: [230, 30, 30], width: 3.0, text: String::new() });
                            self.viewpoints[i].redlines.push(crate::markup::Redline { kind: crate::markup::RedKind::Text, pts: vec![[0.02, -0.16]], color: [230, 30, 30], width: 2.0, text: "Slab clashes with the stair".into() });
                            self.viewpoints[i].comment = "check the opening with structure".into();
                            self.show_viewpoint_markup(i);
                            // the map window would cover the 3D view in the screenshot
                            self.show_clash_map = false;
                        }
                    }
                }
                // the report template editor in front of the Dashboard (screenshots of the editor)
                "report-template" if !self.loads.is_empty() => self.test_window = w,
                "report-template" => {
                    self.dash_open = true;
                    self.open_report_template_editor(ctx);
                }
                // add a DWG / DXF overlay (MANAGEBIM_TEST_OVERLAY=<path>): check the overlay appears with no input
                "overlay" if !self.loads.is_empty() => self.test_window = w,
                "overlay" => {
                    if let Some(p) = std::env::var_os("MANAGEBIM_TEST_OVERLAY") {
                        self.import_overlay(&p.to_string_lossy());
                    }
                }
                "dashboard" if !self.loads.is_empty() => self.test_window = w,
                "dashboard" => {
                    // with the clash results, so the screenshot shows a real project
                    if self.clash.tests.first().is_some_and(|t| t.results.is_empty()) && self.loaded_models().next().is_some() {
                        self.run_clash_blocking(0);
                    }
                    self.dash = None;
                    self.dash_view = None;
                    self.dash_opts = None;
                    self.apply_test_dash_filter();
                    self.dash_open = true;
                }
                // a final render with materials (tools / manual check): MANAGEBIM_TEST_RENDER=WxHxSAMPLES,
                // the PNG goes to MANAGEBIM_TEST_RENDER_OUT and the timing to stderr (see pathtrace_step)
                "render" if !self.loads.is_empty() || self.loaded_models().next().is_none() => {
                    self.test_window = w;
                }
                "render" => {
                    let spec = std::env::var("MANAGEBIM_TEST_RENDER").unwrap_or_else(|_| "3840x2160x64".into());
                    let v: Vec<u32> = spec.split('x').filter_map(|s| s.trim().parse().ok()).collect();
                    if let [w, h, spp] = v[..] {
                        self.pt.params = (w, h, spp, 0.0);
                    }
                    self.render.with_materials = true;
                    let bb = self.scene_aabb();
                    if bb.is_valid() {
                        self.cam.set_view(std::f32::consts::FRAC_PI_4, -0.5, &bb);
                    }
                    self.pt.open = true;
                    self.start_pathtrace();
                }
                // the whole dashboard export with its clash images (tools\test-dashboard.ps1):
                // waits for the models, runs the first clash test, exports to
                // MANAGEBIM_TEST_DASH_OUT and (see dashboard_write) saves the captures and exits
                "dashboard-export" if !self.loads.is_empty() || self.loaded_models().next().is_none() => {
                    self.test_window = w; // models still loading: try again next frame
                }
                "dashboard-export" => {
                    if self.clash.tests.first().is_some_and(|t| t.results.is_empty()) {
                        self.run_clash_blocking(0);
                    }
                    let out = std::env::var("MANAGEBIM_TEST_DASH_OUT").unwrap_or_else(|_| std::env::temp_dir().join("bim-dashboard.pdf").to_string_lossy().to_string());
                    self.apply_test_dash_filter();
                    self.dashboard_export(true, out);
                }
                // the Excel report of the first clash test with its images, then exit (MANAGEBIM_TEST_DASH_OUT=<file.xlsx>)
                "clash-excel" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "clash-excel" => {
                    self.run_clash_blocking(0);
                    let out = std::env::var("MANAGEBIM_TEST_DASH_OUT").unwrap_or_default();
                    self.export_clash_excel(crate::app::ClashRows::All, &out);
                }
                // the Clash Detective with its results (screenshot)
                "clash" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                // the headroom / egress test with its zones; MANAGEBIM_TEST_FOCUS=1 goes to the first result
                "headroom" | "egress" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                k @ ("headroom" | "egress") => {
                    let (_, _, mut t) = crate::app::ClashTest::templates().into_iter().find(|(n, _, _)| n.to_lowercase().starts_with(k)).unwrap();
                    if let Some((_, p)) = t.special.as_mut() {
                        (p.min_headroom, p.max_travel) = (2.9, 8.0);
                    }
                    self.clash.tests.push(t);
                    self.cur_test = self.clash.tests.len() - 1;
                    self.run_clash_blocking(self.cur_test);
                    self.clash.subtab = 0;
                    self.open_panel(crate::layout::Panel::Clash);
                    if std::env::var_os("MANAGEBIM_TEST_FOCUS").is_some() {
                        self.apply(Action::FocusClash(self.cur_test, 0));
                    }
                    if let Ok(out) = std::env::var("MANAGEBIM_TEST_DASH_OUT") {
                        if out.ends_with(".html") {
                            self.auto_voids();
                            self.export_web(&out);
                            std::process::exit(0);
                        }
                        std::env::set_var("MANAGEBIM_TEST_WINDOW", "clash-excel");
                        self.export_clash_excel(crate::app::ClashRows::All, &out);
                    }
                }
                // the voids proposed, in a clash test against the model
                "voids" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "voids" => {
                    self.auto_voids();
                    self.coord_open = false;
                    self.coord_clash_test();
                    self.run_clash_blocking(self.cur_test);
                    self.apply(Action::FocusClash(self.cur_test, 0));
                    if let Ok(out) = std::env::var("MANAGEBIM_TEST_DASH_OUT") {
                        std::env::set_var("MANAGEBIM_TEST_WINDOW", "clash-excel");
                        self.export_clash_excel(crate::app::ClashRows::All, &out);
                    }
                }
                "clash" => {
                    self.run_clash_blocking(0);
                    self.clash.subtab = 0;
                    self.open_panel(crate::layout::Panel::Clash);
                }
                // the workflow window with the example graph; MANAGEBIM_TEST_WORKFLOW=preview|run runs it first
                "workflow" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "workflow" => {
                    self.workflow = crate::workflow::Graph::example();
                    match std::env::var("MANAGEBIM_TEST_WORKFLOW").as_deref() {
                        Ok("preview") => self.workflow_run(false),
                        Ok("run") => self.workflow_run(true),
                        _ => {}
                    }
                    // looks: MANAGEBIM_TEST_WF_ZOOM=0.7, MANAGEBIM_TEST_WF_PICKER=types|rule, MANAGEBIM_TEST_WF_PICK=1
                    if let Some(z) = std::env::var("MANAGEBIM_TEST_WF_ZOOM").ok().and_then(|v| v.parse::<f32>().ok()) {
                        self.wf_fit = false;
                        self.wf_view = ([60.0, 40.0], z);
                    }
                    if std::env::var_os("MANAGEBIM_TEST_WF_PICK").is_some() {
                        // the first elements of the model, selected and taken into a Selection node that feeds a Report
                        let ids: Vec<ElemId> = self.loaded_models().flat_map(|(mi, m)| (0..m.elements.len().min(6)).map(move |e| ElemId { m: mi as u32, e: e as u32 })).collect();
                        self.apply(Action::Select(ids, false));
                        let p = self.workflow.add(crate::workflow::Kind::Pick, [20.0, 260.0]);
                        let r = self.workflow.add(crate::workflow::Kind::Report, [310.0, 260.0]);
                        self.workflow.connect(p, r);
                        self.workflow_take_selection(p);
                        if matches!(std::env::var("MANAGEBIM_TEST_WORKFLOW").as_deref(), Ok("preview") | Ok("run")) {
                            self.workflow_run(false);
                        }
                    }
                    match std::env::var("MANAGEBIM_TEST_WF_PICKER").as_deref() {
                        Ok("types") => self.wf_picker = self.workflow.nodes.iter().find(|n| n.kind == crate::workflow::Kind::Find).map(|n| (n.id, 0)),
                        Ok("rule") => self.wf_picker = self.workflow.nodes.iter().find(|n| n.kind == crate::workflow::Kind::Filter).map(|n| (n.id, 0)),
                        _ => {}
                    }
                    self.wf_open = true;
                }
                "properties" if !self.loads.is_empty() || self.loaded_models().next().is_none() => self.test_window = w,
                "properties" => {
                    let id = self.loaded_models().next().map(|(m, _)| ElemId { m: m as _, e: 0 });
                    self.apply(Action::Select(id.into_iter().collect(), false));
                }
                "settings" => self.settings_open = true,
                _ => {}
            }
        }
        // test-only: MANAGEBIM_TEST_MATERIALS=1 assigns the IFC-type materials; MANAGEBIM_TEST_STYLE=shaded|concept|
        // hidden|realistic sets the display style (screenshots of the four styles with materials)
        if std::env::var_os("MANAGEBIM_TEST_MATERIALS").is_some() && !self.materials_on {
            self.auto_materials();
        }
        if let Ok(s) = std::env::var("MANAGEBIM_TEST_STYLE") {
            use crate::render::VisualStyle as V;
            let style = match s.to_lowercase().as_str() {
                "shaded" => Some(V::Shaded),
                "concept" => Some(V::Concept),
                "wireframe" => Some(V::Wireframe),
                "hidden" | "hidden-line" => Some(V::Hidden),
                "realistic" => Some(V::Realistic),
                _ => None,
            };
            if let Some(style) = style {
                self.apply_style_only(style);
            }
        }
        // refresh the clash suggestion cache once per frame (not per draw, not 60x)
        self.update_hint_cache();

        // Welcome dialog on first run
        if self.settings.first_run {
            self.show_welcome_dialog(ctx);
        }

        self.prof[6] = t_top.elapsed().as_secs_f32() * 1000.0;
        let mut tp = Instant::now();
        let lap = |t: &mut Instant| {
            let d = t.elapsed().as_secs_f32() * 1000.0;
            *t = Instant::now();
            d
        };
        self.settings.layout.fixup();
        if self.immersive_mode {
            self.immersive_overlay(ctx);
        } else {
            // the canvas under the cards
            ui.painter().rect_filled(ctx.content_rect(), 0.0, ctx.global_style().visuals.panel_fill);
            self.ribbon(ctx, ui);
        }
        self.prof[0] = lap(&mut tp);
        // start page: only the ribbon (inactive) and the start screen over the whole window
        if self.start_screen() {
            egui::CentralPanel::default_margins().frame(egui::Frame::new()).show(ui, |ui| self.viewport(ui, true));
            self.tools_window(ctx);
            self.windows(ctx);
            self.settings_window(ctx); // the Settings button works here too
            self.drawing_layer_dialog(ctx); // a DWG / DXF opened as the first model
            self.rvt_failed_dialog(ctx);
            self.exit_dialog(ctx);
            self.toasts_ui(ctx);
            if !self.toasts.is_empty() {
                ctx.request_repaint();
            }
            return;
        }
        self.status_bar(ctx, ui);
        self.prof[1] = lap(&mut tp);
        // bottom panel: at most half the screen (65% only when maximized), the 3D view stays visible
        let maxh = (ctx.content_rect().height() * if self.settings.layout.bottom_tall { 0.65 } else { 0.5 }).max(200.0);
        let side_max = (ctx.content_rect().width() * 0.38).max(260.0);
        // panel zones: pinned or auto-hide (thin strip with tabs, the panel appears over the model)
        let mut strips: [Option<Rect>; 3] = [None; 3];
        if !self.settings.layout.hide_all {
            let ah = self.settings.layout.autohide;
            let pf = canvas_card(&ctx.global_style().visuals).inner_margin(egui::Margin::symmetric(10, 8));
            // auto-hide strips: the same card, as wide as one icon
            let sf = canvas_card(&ctx.global_style().visuals).inner_margin(egui::Margin::symmetric(4, 6));
            if !self.settings.layout.in_area(Dock::Bottom).is_empty() {
                if ah[2] {
                    strips[2] = Some(egui::Panel::bottom("bottom_strip").show_separator_line(false).frame(sf).exact_size(44.0).resizable(false).show(ui, |ui| self.dock_strip(ui, Dock::Bottom)).response.rect);
                } else {
                    // rises / lowers with an animation from the tabs in the status bar
                    let open = self.settings.layout.bottom_open;
                    // Clash Detective has the list of tests and the results: it starts taller
                    let low = if self.settings.layout.active[Dock::Bottom.idx()] == Some(Panel::Clash) { 420.0f32.min(maxh) } else { 220.0 };
                    let h0 = if self.settings.layout.bottom_tall { maxh } else { low };
                    let r = egui::Panel::bottom("bottom").show_separator_line(false).frame(pf).resizable(true).default_size(h0).min_size(60.0).max_size(maxh).show_collapsible(ui, &mut { open }, |ui| self.dock_area(ui, Dock::Bottom));
                    // resize handle, visible on the top edge (drag up / down)
                    if let Some(r) = r.filter(|_| open) {
                        let top = r.response.rect.center_top();
                        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("bottom_grip")));
                        p.rect_filled(Rect::from_center_size(top + EV::new(0.0, 2.0), EV::new(46.0, 4.0)), 2.0, accent().gamma_multiply(0.55));
                    }
                }
            }
            if !self.settings.layout.in_area(Dock::Left).is_empty() {
                if ah[0] {
                    strips[0] = Some(egui::Panel::left("left_strip").show_separator_line(false).frame(sf).exact_size(44.0).resizable(false).show(ui, |ui| self.dock_strip(ui, Dock::Left)).response.rect);
                } else {
                    egui::Panel::left("left").show_separator_line(false).frame(pf).resizable(true).default_size(260.0).min_size(180.0).max_size(side_max).show(ui, |ui| self.dock_area(ui, Dock::Left));
                }
            }
            if !self.settings.layout.in_area(Dock::Right).is_empty() {
                if ah[1] {
                    strips[1] = Some(egui::Panel::right("right_strip").show_separator_line(false).frame(sf).exact_size(44.0).resizable(false).show(ui, |ui| self.dock_strip(ui, Dock::Right)).response.rect);
                } else {
                    egui::Panel::right("right").show_separator_line(false).frame(pf).resizable(true).default_size(280.0).min_size(190.0).max_size(side_max).show(ui, |ui| self.dock_area(ui, Dock::Right));
                }
            }
        }
        self.prof[2] = lap(&mut tp);
        let full_rect: Rect = if self.split_view {
            // Split-view: two halves in the same window, with a draggable separator.
            egui::CentralPanel::default_margins().frame(egui::Frame::new()).show(ui, |ui| {
                let rect = ui.available_rect_before_wrap();
                let half = rect.width() * self.split_ratio.clamp(0.05, 0.95);
                let left = Rect::from_min_max(rect.min, egui::pos2(rect.min.x + half, rect.max.y));
                let right = Rect::from_min_max(egui::pos2(rect.min.x + half, rect.min.y), rect.max);
                // active half = the one under the cursor (ViewCube / nav_bar is drawn there only once)
                let pointer = ctx.input(|i| i.pointer.hover_pos());
                let active_right = pointer.is_some_and(|p| p.x >= rect.min.x + half);
                // --- left half (camera A) ---
                ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| self.viewport(ui, !active_right));
                // --- the draggable separator (stretch) ---
                let sep = ui.painter();
                sep.rect_filled(Rect::from_center_size(egui::pos2(rect.min.x + half, rect.center().y), egui::vec2(3.0, rect.height())), 0.0, accent());
                let drag = ui.interact(Rect::from_center_size(egui::pos2(rect.min.x + half, rect.center().y), egui::vec2(10.0, rect.height())), egui::Id::unique("split_sep"), egui::Sense::drag());
                if drag.dragged() {
                    self.split_ratio = ((drag.interact_pointer_pos().map(|p| p.x).unwrap_or(rect.min.x + half) - rect.min.x) / rect.width()).clamp(0.05, 0.95);
                }
                // --- right half (camera B), via a temporary swap ---
                std::mem::swap(&mut self.cam, &mut self.cam_b);
                std::mem::swap(&mut self.section, &mut self.section_b);
                ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| self.viewport(ui, active_right));
                std::mem::swap(&mut self.cam, &mut self.cam_b);
                std::mem::swap(&mut self.section, &mut self.section_b);
                // highlight the active half with a subtle outline
                let ar = if active_right { right } else { left };
                ui.painter().rect_stroke(ar.shrink(1.0), crate::theme::RADIUS_MD, egui::Stroke::new(1.0_f32, accent().gamma_multiply(0.5)), egui::StrokeKind::Middle);
                // Link syncs the cameras ONLY on activation (in the ribbon), not on every frame —
                // otherwise camera B could not be moved independently for comparison.
                // labels + close button on the right half
                ui.painter().text(left.center_top() + egui::vec2(0.0, 12.0), Align2::CENTER_TOP, "A", FontId::proportional(11.0), accent());
                ui.painter().text(right.center_top() + egui::vec2(0.0, 12.0), Align2::CENTER_TOP, "B", FontId::proportional(11.0), accent());
            })
            .response
            .rect
        } else {
            // the 3D view is a card too, except in Model focus, where it takes the whole window
            let card = !self.immersive_mode;
            let frame = egui::Frame::new().outer_margin(if card { 3.0 } else { 0.0 });
            egui::CentralPanel::default_margins().frame(frame).show(ui, |ui| {
                let r = ui.available_rect_before_wrap();
                self.viewport(ui, true);
                // the 3D picture is square: the canvas colour covers its corners. Not while a report takes pictures of it.
                if card && self.report_job.is_none() {
                    ui.painter().rect_stroke(r, theme::RADIUS_LG, egui::Stroke::new(theme::RADIUS_LG * 0.6, ui.visuals().panel_fill), egui::StrokeKind::Outside);
                }
                r
            }).inner
        };
        self.prof[3] = lap(&mut tp);
        // The navigation bar is a global Area: we draw it ONCE, centered on the whole
        // model area, and make it operate on the active half (A or B) in split-view.
        if self.settings.nav_bar && self.loaded_models().next().is_some() && self.render_job.is_none() {
            let full = full_rect;
            if self.split_view {
                let active_b = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|p| p.x >= full.min.x + full.width() * self.split_ratio.clamp(0.05, 0.95));
                if active_b {
                    std::mem::swap(&mut self.cam, &mut self.cam_b);
                    std::mem::swap(&mut self.section, &mut self.section_b);
                    self.nav_bar(ctx, full);
                    std::mem::swap(&mut self.cam, &mut self.cam_b);
                    std::mem::swap(&mut self.section, &mut self.section_b);
                } else {
                    self.nav_bar(ctx, full);
                }
            } else {
                self.nav_bar(ctx, full);
            }
        }
        self.flyout_ui(ctx, strips);
        // walking: the keys (shortcuts) and the mouse (viewport) set the target speed - we apply it smoothly
        self.walk_tick(dt);
        // Live Link: selection synced with Revit / Navisworks (light polling, 4 times per second)
        if self.settings.sync_selection {
            self.sync_tick();
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        } else {
            // the link turned on in Revit / Navisworks turns it on here
            self.sync_autostart();
            ctx.request_repaint_after(std::time::Duration::from_millis(1000));
        }
        self.section_follow_tick();
        // view history (Undo / Redo)
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        self.history_tick(pointer_down);
        self.prof[4] = lap(&mut tp);
        self.float_windows(ctx);
        self.windows(ctx);
        self.exit_dialog(ctx);
        self.pathtrace_window(ctx);
        self.script_window(ctx);
        self.settings_window(ctx);
        self.ifc_mapping_window(ctx);
        self.cad2d_window(ctx);
        self.drawing_layer_dialog(ctx);
        self.rvt_failed_dialog(ctx);
        self.clash_focus_window(ctx);
        self.tools_window(ctx);
        self.prof[5] = lap(&mut tp);
        self.sync_ui_prefs();
        if self.settings.layout != self.layout_saved {
            self.layout_saved = self.settings.layout.clone();
            self.settings.save();
        }
        // the sets changed -> re-evaluate the materials assigned by sets
        let sig = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            serde_json::to_string(&self.sets).unwrap_or_default().hash(&mut h);
            h.finish()
        };
        if sig != self.sets_sig {
            self.sets_sig = sig;
            if self.mats.assign.iter().any(|a| matches!(a.target, crate::materials::MatTarget::Set(_))) {
                self.materials_changed();
            }
        }
        self.toasts_ui(ctx);
        self.update_mode();
        self.rebuild_colors();
        self.sync_zones();
        if self.still_wait > 0 {
            self.still_wait -= 1;
            ctx.request_repaint();
        }
        self.autosave_tick();
        self.shared_sync(false);

        let walking = !ctx.egui_wants_keyboard_input() && ctx.input(|i| [Key::W, Key::A, Key::S, Key::D, Key::Q, Key::E, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight].iter().any(|k| i.key_down(*k)));
        if !self.loads.is_empty() || self.clash.job.is_some() || (self.sim.play && self.sim_view()) || walking || self.anim_play.is_some() || self.render_job.is_some() || self.pending_capture.is_some() || !self.toasts.is_empty() || self.cam_anim.is_some() || self.report_job.is_some() || (self.settings.gravity && self.nav == NavMode::Walk) || self.walk_active() {
            ctx.request_repaint();
        }
    }
}

impl App {
    pub fn pal(&self) -> Palette {
        theme::palette(self.settings.theme)
    }

    fn set_theme(&mut self, t: Theme) {
        if self.settings.theme != t {
            self.settings.theme = t;
            self.settings.theme_auto = false;
            self.settings.save();
            self.theme_dirty = true;
        }
    }

    /// Follow the operating system light / dark setting (no restart needed).
    fn set_theme_auto(&mut self) {
        self.settings.theme_auto = true;
        self.settings.theme = if theme::os_dark() { Theme::Dark } else { Theme::Light };
        self.settings.save();
        self.theme_dirty = true;
    }

    // ================================================================== shortcuts
    fn finish_measure(&mut self) {
        if let Tool::Measure(k) = self.tool {
            let min = match k {
                MeasureKind::Area | MeasureKind::Angle => 3,
                _ => 2,
            };
            if self.cur_measure.len() >= min {
                self.measures.push(Measure { kind: k, pts: self.cur_measure.iter().map(|p| p.to_array()).collect() });
            }
        }
        self.cur_measure.clear();
    }

    // ================================================================== menu
    // ================================================================== ribbon
    // ================================================================== Compare


}

/// 12345678 -> "12 345 678" (easier to read in the status bar)
fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// ribbon button: icon on top and label below (Full) or icon only (Compact, the name in the tooltip).
/// No outline: hover = the background lightens, active = accent tint.
fn rows_has(tabs: &[(String, Vec<(String, String)>)], tab: &str, name: &str) -> bool {
    tabs.iter().any(|t| t.0 == tab && t.1.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
}

/// A small raised or sunk surface, halfway between the canvas and the panels: seen on both.
pub fn card_fill(v: &egui::Visuals) -> Color32 {
    v.panel_fill.lerp_to_gamma(v.window_fill, 0.5)
}

/// A panel of the window (ribbon, docked panels): a rounded card on the canvas.
pub fn canvas_card(v: &egui::Visuals) -> egui::Frame {
    egui::Frame::new().fill(v.window_fill).corner_radius(theme::RADIUS_LG).outer_margin(3.0).stroke(egui::Stroke::new(1.0_f32, theme::soft(theme::border())))
}

fn inside(poly: &[Pos2], p: Pos2) -> bool {
    let mut sign = 0.0f32;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let cr = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if cr.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    true
}

/// 8484455 -> "8.48 M", 12500 -> "12.5 k"
fn fmt_count(n: usize) -> String {
    if n >= 1_000_000 {
        format!("{:.2} M", n as f64 / 1e6)
    } else if n >= 10_000 {
        format!("{:.1} k", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

/// Label and card color of a recent file, by type.
fn file_badge(path: &str) -> (&'static str, Color32) {
    let ext = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "bimr" => ("BIMR", Color32::from_rgb(59, 130, 246)),
        "bimd" => ("BIMD", Color32::from_rgb(30, 90, 200)),
        "ifc" | "ifczip" => ("IFC", Color32::from_rgb(20, 150, 140)),
        "nwd" | "nwc" | "nwf" => ("N", Color32::from_rgb(37, 99, 235)),
        "rvt" => ("R", Color32::from_rgb(30, 110, 200)),
        "dwg" | "dxf" => ("DWG", Color32::from_rgb(200, 60, 55)),
        "landxml" | "xml" => ("XML", Color32::from_rgb(150, 120, 60)),
        "e57" | "rcs" | "rcp" => ("E57", Color32::from_rgb(150, 100, 210)),
        "bimc" => ("BIMC", Color32::from_rgb(90, 110, 140)),
        "step" | "stp" | "iges" | "igs" | "brep" | "brp" | "fcstd" => ("CAD", Color32::from_rgb(220, 130, 40)),
        "fbx" | "glb" | "gltf" | "obj" | "stl" | "ply" => ("3D", Color32::from_rgb(110, 150, 70)),
        _ => ("FILE", Color32::from_rgb(110, 118, 130)),
    }
}

/// Local date of a file: "18 Nov 2026 19:50".
fn fmt_date(t: std::time::SystemTime) -> String {
    let secs = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + local_offset_secs();
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    // days -> civil date (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {} {y} {:02}:{:02}", M[(m - 1) as usize], tod / 3600, tod % 3600 / 60)
}

/// Local time zone offset (seconds), from Windows; 0 elsewhere.
pub(crate) fn local_offset_secs() -> i64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Tzi {
            bias: i32,
            _rest: [u8; 168],
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTimeZoneInformation(tz: *mut Tzi) -> u32;
        }
        let mut tz = Tzi { bias: 0, _rest: [0; 168] };
        let r = unsafe { GetTimeZoneInformation(&mut tz) };
        // bias in minutes: UTC = local + bias; in summer (r == 2) DaylightBias is also subtracted (usually -60)
        let dst = if r == 2 { i32::from_le_bytes([tz._rest[164], tz._rest[165], tz._rest[166], tz._rest[167]]) } else { 0 };
        return -((tz.bias + dst) as i64) * 60;
    }
    #[allow(unreachable_code)]
    0
}

/// Text of a name restriction: "A, B" = one of the values, "/regex/" = pattern, empty = any.
fn value_text(v: &crate::check::Value) -> String {
    use crate::check::Value;
    match v {
        Value::Any => String::new(),
        Value::OneOf(l) => l.join(", "),
        Value::Pattern(p) => format!("/{p}/"),
        Value::Range { min, max } => format!("{}..{}", min.map(|x| x.to_string()).unwrap_or_default(), max.map(|x| x.to_string()).unwrap_or_default()),
        // read from an IDS file: shown, not edited as text
        other => other.describe(),
    }
}

fn parse_value_text(s: &str) -> crate::check::Value {
    use crate::check::Value;
    let t = s.trim();
    if t.is_empty() {
        return Value::Any;
    }
    if t.len() >= 2 && t.starts_with('/') && t.ends_with('/') {
        return Value::Pattern(t[1..t.len() - 1].to_string());
    }
    if let Some((a, b)) = t.split_once("..") {
        let (a, b) = (a.trim(), b.trim());
        let pa = if a.is_empty() { Some(None) } else { a.replace(',', ".").parse::<f64>().ok().map(Some) };
        let pb = if b.is_empty() { Some(None) } else { b.replace(',', ".").parse::<f64>().ok().map(Some) };
        if let (Some(min), Some(max)) = (pa, pb) {
            if min.is_some() || max.is_some() {
                return Value::Range { min, max };
            }
        }
    }
    Value::OneOf(t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
}

/// text field bound to a restriction (the text is kept while you type, so the commas do not jump)
fn value_field(ui: &mut egui::Ui, v: &mut crate::check::Value, id: egui::Id, hint: &str, width: f32) -> bool {
    let mut s: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| value_text(v));
    if parse_value_text(&s) != *v {
        s = value_text(v);
    }
    let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text(hint).desired_width(width)).on_hover_text("Text: exact value (or several, separated by commas) · /regex/: pattern · 10..20: number range · empty: any");
    let mut ch = false;
    if r.changed() {
        let nv = parse_value_text(&s);
        if nv != *v {
            *v = nv;
            ch = true;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, s));
    ch
}

/// the relations of `check::RELATIONS`, in words
const PART_OF_LABELS: [&str; 5] = ["contained in", "assembled in", "nested in", "in the group", "in an opening of"];

/// One condition of a rule: type / property / attribute ... ; returns (modified, to delete)
fn facet_editor(ui: &mut egui::Ui, f: &mut crate::check::Facet, salt: impl std::hash::Hash + Copy + std::fmt::Debug, requirement: bool) -> (bool, bool) {
    use crate::check::{Card, Kind};
    let mut ch = false;
    let mut rm = false;
    let id = ui.make_persistent_id(salt);
    egui::Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(6.0).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt(id.with("k")).width(96.0).selected_text(crate::i18n::tr(f.kind.label())).show_ui(ui, |ui| {
                for k in Kind::ALL {
                    if ui.selectable_value(&mut f.kind, k, crate::i18n::tr(k.label())).changed() {
                        ch = true;
                    }
                }
            });
            match f.kind {
                Kind::Entity => {
                    ch |= value_field(ui, &mut f.name, id.with("n"), "IfcWall, IfcSlab or Walls", 170.0);
                    ch |= value_field(ui, &mut f.value, id.with("v"), "predefined type (optional)", 120.0);
                }
                Kind::Property => {
                    ch |= value_field(ui, &mut f.set, id.with("s"), "Pset (any)", 120.0);
                    ui.label(".");
                    ch |= value_field(ui, &mut f.name, id.with("n"), "property name", 120.0);
                }
                Kind::Attribute => ch |= value_field(ui, &mut f.name, id.with("n"), "Name, Description, Tag...", 150.0),
                Kind::Classification => ch |= value_field(ui, &mut f.set, id.with("s"), "system (any)", 120.0),
                Kind::PartOf => {
                    ch |= value_field(ui, &mut f.name, id.with("n"), "IfcElementAssembly (a level)", 170.0);
                    let label = |v: &crate::check::Value| crate::check::RELATIONS.iter().zip(PART_OF_LABELS).find(|((m, _), _)| !v.is_any() && v.matches(m)).map_or("any relation", |(_, l)| l);
                    egui::ComboBox::from_id_salt(id.with("r")).width(120.0).selected_text(crate::i18n::tr(label(&f.set))).show_ui(ui, |ui| {
                        ch |= ui.selectable_value(&mut f.set, crate::check::Value::Any, crate::i18n::tr("any relation")).changed();
                        for ((m, _), l) in crate::check::RELATIONS.iter().zip(PART_OF_LABELS) {
                            ch |= ui.selectable_value(&mut f.set, crate::check::Value::one(m), crate::i18n::tr(l)).changed();
                        }
                    });
                    ch |= value_field(ui, &mut f.part_type, id.with("p"), "predefined type (optional)", 120.0);
                }
                Kind::Material => {}
            }
            if f.kind != Kind::Entity {
                ui.label("=");
                ch |= value_field(ui, &mut f.value, id.with("v"), "any value", 120.0);
            }
            if requirement {
                let lbl = |c: Card| match c {
                    Card::Required => "required",
                    Card::Optional => "optional",
                    Card::Prohibited => "prohibited",
                };
                egui::ComboBox::from_id_salt(id.with("c")).width(84.0).selected_text(crate::i18n::tr(lbl(f.card))).show_ui(ui, |ui| {
                    for c in [Card::Required, Card::Optional, Card::Prohibited] {
                        if ui.selectable_value(&mut f.card, c, crate::i18n::tr(lbl(c))).changed() {
                            ch = true;
                        }
                    }
                });
                if matches!(f.kind, Kind::Property | Kind::Attribute) {
                    ch |= ui.checkbox(&mut f.unique, "unique").on_hover_text("The value must be unique among the checked elements (e.g. Mark, door number, GlobalId) - duplicates fail").changed();
                }
            }
            if ui.small_button("✖").on_hover_text("Remove").clicked() {
                rm = true;
            }
        });
    });
    (ch, rm)
}

/// Tree / list row in the redesign style: colored dot (category), text, badge with the number
/// of elements on the right; selected = accent tint + 2 px bar on the left; hover = lighter background.
fn tree_row(ui: &mut egui::Ui, label: &str, count: Option<usize>, dot: Option<Color32>, selected: bool, strong: bool, weak: bool) -> egui::Response {
    let h = 21.0;
    // the side panels are in a horizontal ScrollArea: the visible width, not the "infinite" one
    let w = (ui.clip_rect().right() - ui.cursor().left() - 4.0).min(ui.available_width()).max(60.0);
    let (rect, resp) = ui.allocate_exact_size(EV::new(w, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let v = ui.visuals();
    let p = ui.painter();
    // smooth transition on hover
    let hov = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.hovered(), 0.12);
    if selected {
        p.rect_filled(rect, 5.0, accent().gamma_multiply(0.16));
        p.rect_filled(Rect::from_min_size(rect.left_top() + EV::new(0.0, 3.0), EV::new(2.0, h - 6.0)), 1.0, accent());
    } else if hov > 0.0 {
        p.rect_filled(rect, 5.0, v.widgets.hovered.weak_bg_fill.gamma_multiply(hov));
    }
    let mut x = rect.left() + 8.0;
    if let Some(c) = dot {
        p.circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.5, c);
        x += 12.0;
    }
    let col = if selected { v.strong_text_color() } else if weak { v.weak_text_color() } else if strong { v.strong_text_color() } else { v.text_color() };
    let mut right = rect.right() - 4.0;
    if let Some(n) = count {
        let t = thousands(n);
        let g = ui.fonts_mut(|f| f.layout_no_wrap(t, FontId::proportional(11.0), v.weak_text_color()));
        let bw = g.size().x + 10.0;
        let br = Rect::from_min_size(Pos2::new(right - bw, rect.center().y - 8.0), EV::new(bw, 16.0));
        p.rect_filled(br, 5.0, card_fill(v));
        p.galley(br.center() - g.size() / 2.0, g, v.weak_text_color());
        right = br.left() - 6.0;
    }
    let font = FontId::proportional(13.0);
    let g = ui.fonts_mut(|f| {
        let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font.clone(), col);
        job.wrap = egui::text::TextWrapping::truncate_at_width((right - x).max(10.0));
        f.layout_job(job)
    });
    p.galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, col);
    let _ = strong;
    resp
}

/// stable color for a category / type (same name = same color everywhere)
fn cat_color(label: &str) -> Color32 {
    let mut h: u32 = 2166136261;
    for b in label.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    let c = crate::profiler::palette(h as usize % 12);
    Color32::from_rgb(c[0], c[1], c[2])
}

impl App {
}

impl App {
}

impl App {

}

impl App {

}

/// distance (px) from point `p` to the segment `a`-`b` on screen
fn seg_dist_px(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

#[cfg(test)]
mod callout_tests {
    use super::*;

    #[test]
    fn the_note_of_a_clash_stays_whole_in_the_view_and_off_the_point() {
        let view = Rect::from_min_size(Pos2::new(250.0, 150.0), EV::new(980.0, 320.0));
        let size = EV::new(300.0, 90.0);
        for (x, y) in [(260.0, 160.0), (740.0, 312.0), (1100.0, 300.0), (1220.0, 460.0), (700.0, 155.0)] {
            let r = callout_rect(view, Pos2::new(x, y), size);
            assert!(view.contains_rect(r), "{r:?} leaves the view for the point {x}, {y}");
            assert!(!r.contains(Pos2::new(x, y)), "{r:?} covers the point {x}, {y}");
        }
    }
}
