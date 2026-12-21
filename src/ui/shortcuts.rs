//! The keyboard shortcuts of the main window.

use super::*;

impl App {
    pub(super) fn shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        // F11: all panels hidden / back (full screen for the model)
        if ctx.input(|i| i.key_pressed(Key::F11)) {
            self.settings.layout.hide_all = !self.settings.layout.hide_all;
            self.flyout = None;
        }
        // PgUp / PgDn: the level above / below, when a level section is active
        if !typing && self.section.enabled && self.sec.level.is_some() {
            if ctx.input(|i| i.key_pressed(Key::PageUp)) {
                self.section_level_step(1);
            }
            if ctx.input(|i| i.key_pressed(Key::PageDown)) {
                self.section_level_step(-1);
            }
        }
        let kb = &self.settings.keybinds;
        let (ctrl, a, f, h, i, esc, del) = ctx.input(|k| {
            (
                k.modifiers.command,
                k.key_pressed(Key::A),
                k.key_pressed(Key::F),
                k.key_pressed(Key::H),
                k.key_pressed(Key::I),
                k.key_pressed(Key::Escape),
                k.key_pressed(Key::Delete),
            )
        });
        let s = ctx.input(|k| k.key_pressed(Key::S));
        let (bind_open, bind_find, bind_palette) = (
            crate::keybind::binding(kb, "open"),
            crate::keybind::binding(kb, "find"),
            crate::keybind::binding(kb, "palette"),
        );
        if crate::keybind::pressed(ctx, &bind_open) {
            self.request_path(Purpose::OpenModel { append: false });
        }
        if crate::keybind::pressed(ctx, &bind_find) {
            self.open_panel(Panel::Find);
        }
        // command palette (works even while typing in a field)
        if crate::keybind::pressed(ctx, &bind_palette) {
            self.palette_open = !self.palette_open;
            self.palette_q.clear();
            self.palette_sel = 0;
        }
        // F1 = contextual help: opens the manual on the page matching the active ribbon tab
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.manual_page = Self::help_page_for_tab(self.ribbon_tab);
            self.manual_open = true;
        }
        // ? (Shift+/) = the keyboard cheat-sheet (the same list as F1's Help group)
        if !typing && ctx.input(|i| i.key_pressed(Key::Slash) && i.modifiers.shift) {
            self.keys_open = true;
        }
        // F5 = Refresh modified models, Ctrl+F5 = reload everything
        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.refresh_models(ctrl);
        }
        if ctrl && s {
            self.save_now();
        }
        // Ctrl+1..9: jump straight to the View Template with that number (like Navisworks Saved Views)
        if ctrl && !typing {
            for i in 0..self.view_templates.len().min(9) {
                let key = match i {
                    0 => Key::Num1,
                    1 => Key::Num2,
                    2 => Key::Num3,
                    3 => Key::Num4,
                    4 => Key::Num5,
                    5 => Key::Num6,
                    6 => Key::Num7,
                    7 => Key::Num8,
                    _ => Key::Num9,
                };
                if ctx.input(|k| k.key_pressed(key)) {
                    self.apply_view_template(i);
                    break;
                }
            }
        }
        // Alt+1..4: focus Left / Right / Bottom / Properties panel
        if ctx.input(|i| i.modifiers.alt && !typing) {
            if ctx.input(|k| k.key_pressed(Key::Num1)) {
                self.focus_panel(Dock::Left);
            } else if ctx.input(|k| k.key_pressed(Key::Num2)) {
                self.focus_panel(Dock::Right);
            } else if ctx.input(|k| k.key_pressed(Key::Num3)) {
                self.focus_panel(Dock::Bottom);
            } else if ctx.input(|k| k.key_pressed(Key::Num4)) {
                self.open_panel(Panel::Properties);
            }
        }
        if typing {
            return;
        }
        // Undo / Redo of the view: selection, hidden, section, camera
        let (kz, ky) = ctx.input(|i| (i.key_pressed(Key::Z), i.key_pressed(Key::Y)));
        if (ctrl && (kz || ky)) && self.wf_open && self.wf_undo.hover {
            // the pointer is over the Workflow window: its own history
            self.workflow_undo(ky || ctx.input(|i| i.modifiers.shift));
            return;
        }
        if ctrl && kz {
            if ctx.input(|i| i.modifiers.shift) {
                self.redo_view();
            } else {
                self.undo_view();
            }
        }
        if ctrl && ky {
            self.redo_view();
        }
        if ctrl && a {
            if ctx.input(|i| i.modifiers.shift) {
                self.select_similar(true);
            } else {
                let all = self.all_ids();
                self.apply(Action::Select(all, false));
            }
        }
        if !ctrl && f {
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            self.apply(Action::Focus(sel));
        }
        if !ctrl && h && !self.selected.is_empty() {
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            self.apply(Action::Hide(sel));
        }
        if !ctrl && i && !self.selected.is_empty() {
            let sel: Vec<ElemId> = self.selected.iter().copied().collect();
            self.apply(Action::Isolate(sel));
        }
        if del {
            self.cur_measure.clear();
        }
        if self.tool == Tool::WalkPath {
            // Backspace / Delete: deletes the last point; Enter: done
            if ctx.input(|i| i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete)) {
                self.walk_path.pop();
            }
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                self.tool = Tool::Select;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Space))
            && (self.path_run.is_some() || (self.nav == NavMode::Walk && self.walk_path.len() >= 2))
        {
            self.walk_path_play();
        }
        if ctx.input(|i| i.key_pressed(Key::Home)) {
            self.go_home();
        }
        if esc {
            if self.path_run.is_some() {
                self.walk_path_stop();
            } else if !self.cur_measure.is_empty() {
                self.finish_measure();
            } else if self.tool != Tool::Select {
                self.tool = Tool::Select;
            } else {
                self.clear_selection();
            }
        }
        // walk / fly
        let (w, s2, a2, d, q, e, up, dn, lf, rt, shift) = ctx.input(|i| {
            (
                i.key_down(Key::W),
                i.key_down(Key::S),
                i.key_down(Key::A),
                i.key_down(Key::D),
                i.key_down(Key::Q),
                i.key_down(Key::E),
                i.key_down(Key::ArrowUp),
                i.key_down(Key::ArrowDown),
                i.key_down(Key::ArrowLeft),
                i.key_down(Key::ArrowRight),
                i.modifiers.shift,
            )
        });
        let mut v = Vec3::ZERO;
        if w || up {
            v.y += 1.0;
        }
        if s2 || dn {
            v.y -= 1.0;
        }
        if d || rt {
            v.x += 1.0;
        }
        if a2 || lf {
            v.x -= 1.0;
        }
        if e {
            v.z += 1.0;
        }
        if q {
            v.z -= 1.0;
        }
        if self.nav == NavMode::Walk && !ctrl {
            // in Walk mode the left / right arrows rotate (as in Navisworks)
            if lf && !a2 {
                v.x += 1.0;
                self.walk_turn_target += 1.0;
            }
            if rt && !d {
                v.x -= 1.0;
                self.walk_turn_target -= 1.0;
            }
        }
        if v != Vec3::ZERO && !ctrl {
            // target speed; walk_tick accelerates / brakes smoothly (Shift = 2.5 times faster)
            if self.path_run.is_some() {
                self.path_run = None;
            }
            let v = Vec3::new(v.x, v.y, v.z * 0.6);
            self.walk_target += v.normalize_or_zero() * if shift { 2.5 } else { 1.0 };
        }
    }
}
