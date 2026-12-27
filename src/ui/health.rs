//! The Model health window: a score and a grade for every model, the checks behind it with what to fix first, and the
//! trend against the snapshots kept in the project.

use super::*;
use crate::health::{self, HealthRow, HealthSnapshot};
use egui_phosphor::regular as P;

/// green for a good model, red for a bad one: the status colours of the theme, with a step between them
pub(crate) fn health_color(score: u32) -> egui::Color32 {
    use crate::theme::{status_bad, status_ok, status_warn};
    match score {
        90..=100 => status_ok(),
        80..=89 => status_ok().lerp_to_gamma(status_warn(), 0.5),
        65..=79 => status_warn(),
        50..=64 => status_warn().lerp_to_gamma(status_bad(), 0.5),
        _ => status_bad(),
    }
}

impl App {
    /// the figures of the loaded models; computed once per set of models (the checks read every element)
    pub(crate) fn health_rows(&mut self) -> Vec<HealthRow> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (i, m) in self.loaded_models() {
            (i, &m.name, m.elements.len(), m.tri_total()).hash(&mut h);
        }
        // the project's own rules count in the score: a new rule changes the health
        if let Ok(j) = serde_json::to_string(&self.check_rules) {
            j.hash(&mut h);
        }
        let key = h.finish();
        if self.health_cache.as_ref().is_none_or(|c| c.0 != key) {
            let rows = health::compute_with(
                &self
                    .loaded_models()
                    .map(|(i, m)| (i, &**m))
                    .collect::<Vec<_>>(),
                &self.check_rules,
            );
            self.health_cache = Some((key, rows));
        }
        self.health_cache
            .as_ref()
            .map(|c| c.1.clone())
            .unwrap_or_default()
    }

    /// keeps the health of the models in the project (not when nothing changed since the last snapshot)
    pub(crate) fn save_health_snapshot(&mut self, label: &str) -> bool {
        let rows = self.health_rows();
        if rows.is_empty() || self.health_history.last().is_some_and(|s| s.same_as(&rows)) {
            return false;
        }
        self.health_history
            .push(HealthSnapshot::new(&rows, label, &crate::markup::now_iso()));
        // a project that lives for years keeps the last ones
        let n = self.health_history.len();
        if n > 200 {
            self.health_history.drain(..n - 200);
        }
        true
    }

    pub(super) fn health_window(&mut self, ctx: &egui::Context) {
        if !self.health_open {
            return;
        }
        let rows = self.health_rows();
        let rows_now = rows.clone();
        let mut open = true;
        let mut snap = false;
        let mut export = false;
        let mut compare = false;
        let mut close_compare = false;
        egui::Window::new(crate::theme::icon_job(P::HEARTBEAT, crate::i18n::tr("Model health"), 15.0, ctx.global_style().visuals.strong_text_color()))
            .open(&mut open)
            .default_size([620.0, 520.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                if rows.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("No models to check.")).weak());
                    return;
                }
                if let Some(p) = health::project_score(&rows) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{p}/100 · {}", health::grade(p))).size(26.0).strong().color(health_color(p)));
                        ui.label(RichText::new(crate::i18n::tr("project score (the models weighted by their elements)")).weak());
                    });
                }
                ui.add_space(6.0);
                self.health_sel = self.health_sel.min(rows.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    for (i, r) in rows.iter().enumerate() {
                        let t = format!("{}  {} · {}", r.model, r.score, r.grade());
                        if ui.selectable_label(self.health_sel == i, RichText::new(t).color(health_color(r.score))).clicked() {
                            self.health_sel = i;
                        }
                    }
                });
                ui.separator();
                let r = &rows[self.health_sel];
                let before = health::last_row(&self.health_history, &r.model);
                ui.label(RichText::new(format!("{} {}", crate::dashboard::thousands(r.elements), crate::i18n::tr("elements"))).weak());
                if let Some(b) = before {
                    ui.label(health::trend_text(&health::trend(r, b)));
                } else {
                    ui.label(RichText::new(crate::i18n::tr("No snapshot yet: save one to follow the trend.")).weak());
                }
                ui.add_space(4.0);
                egui::Grid::new("health_checks").striped(true).num_columns(4).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["Check", "Failing", "Checked", "Weight"] {
                        ui.label(RichText::new(crate::i18n::tr(h)).strong());
                    }
                    ui.end_row();
                    for c in &r.checks {
                        let bad = c.failed > 0;
                        ui.label(crate::i18n::tr(&c.name)).on_hover_text(crate::i18n::tr(&c.about));
                        ui.label(if bad { RichText::new(format!("{} ({:.0}%)", c.failed, c.rate() * 100.0)).color(health_color(100 - (c.rate() * 100.0) as u32)) } else { RichText::new("0").weak() });
                        ui.label(c.checked.to_string());
                        ui.label(format!("{:.0}", health::weight(&c.name)));
                        ui.end_row();
                    }
                });
                if self.health_history.len() > 1 {
                    ui.add_space(6.0);
                    let scores: Vec<u32> = self.health_history.iter().filter_map(|h| h.row(&r.model)).map(|x| x.score).collect();
                    ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Score over time"), scores.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(" → "))).weak());
                    if scores.len() > 1 {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(420.0), 52.0), egui::Sense::hover());
                        let p = ui.painter_at(rect);
                        p.rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
                        let y = |v: f32| rect.bottom() - v / 100.0 * rect.height();
                        for g in [0.0f32, 50.0, 100.0] {
                            p.line_segment([egui::pos2(rect.left(), y(g)), egui::pos2(rect.right(), y(g))], egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color().gamma_multiply(0.4)));
                        }
                        let pts: Vec<egui::Pos2> = scores.iter().enumerate().map(|(k, s)| egui::pos2(rect.left() + k as f32 / (scores.len() - 1) as f32 * rect.width(), y(*s as f32))).collect();
                        p.add(egui::Shape::line(pts.clone(), egui::Stroke::new(2.0_f32, health_color(*scores.last().unwrap()))));
                        for (k, pt) in pts.iter().enumerate() {
                            p.circle_filled(*pt, 2.5, health_color(scores[k]));
                        }
                    }
                }
                ui.add_space(6.0);
                egui::CollapsingHeader::new(crate::i18n::tr("How the score is calculated")).show(ui, |ui| {
                    for l in health::method() {
                        ui.label(RichText::new(crate::i18n::tr(&l)).small());
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("Export to Excel")).on_hover_text(crate::i18n::tr("Models, checks, history and the method in an Excel workbook")).clicked() {
                        export = true;
                    }
                    if ui.button(crate::i18n::tr("Compare with project…")).on_hover_text(crate::i18n::tr("Compare this project's health with the last saved snapshot of another project (.bimr)")).clicked() {
                        compare = true;
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.health_label).hint_text(crate::i18n::tr("Label (optional)")).desired_width(180.0));
                    if ui.button(crate::i18n::tr("Save snapshot")).on_hover_text(crate::i18n::tr("Keep the health of the models in the project, to compare the next version with it")).clicked() {
                        snap = true;
                    }
                });
                if let Some((name, rows)) = &self.health_compare {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}: {name}", crate::i18n::tr("Compared with"))).strong());
                        if ui.small_button(crate::i18n::tr("Close")).clicked() {
                            close_compare = true;
                        }
                    });
                    egui::Grid::new("health_compare").striped(true).num_columns(4).spacing([14.0, 4.0]).show(ui, |ui| {
                        for h in ["Model", "This project", "Other project", "Difference"] {
                            ui.label(RichText::new(crate::i18n::tr(h)).strong());
                        }
                        ui.end_row();
                        let mut names: Vec<&str> = rows.iter().map(|r| r.model.as_str()).collect();
                        for r in rows_now.iter() {
                            if !names.contains(&r.model.as_str()) {
                                names.push(&r.model);
                            }
                        }
                        for name in names {
                            let now = rows_now.iter().find(|x| x.model == name).map(|x| x.score as i32);
                            let other = rows.iter().find(|x| x.model == name).map(|x| x.score as i32);
                            let diff = now.zip(other).map(|(n, o)| n - o);
                            ui.label(name);
                            ui.label(now.map(|n| format!("{n} {}", health::grade(n as u32))).unwrap_or_else(|| "-".into()));
                            ui.label(other.map(|o| format!("{o} {}", health::grade(o as u32))).unwrap_or_else(|| "-".into()));
                            match diff {
                                Some(d) if d != 0 => ui.label(RichText::new(format!("{d:+}")).color(if d > 0 { health_color(100) } else { health_color(0) })),
                                Some(_) => ui.label("0"),
                                None => ui.label("-"),
                            };
                            ui.end_row();
                        }
                    });
                }
                ui.label(RichText::new(format!("{} {}", self.health_history.len(), crate::i18n::tr("snapshots in the project - they are saved with the project file (Save project), not separately"))).small().weak());
                ui.label(RichText::new(crate::i18n::tr("A snapshot is also kept automatically when a model is reloaded with a new version.")).small().weak());
            });
        if snap {
            let label = if self.health_label.trim().is_empty() {
                "Snapshot".to_string()
            } else {
                self.health_label.trim().to_string()
            };
            if self.save_health_snapshot(&label) {
                self.health_label.clear();
                self.toast(crate::i18n::tr("Snapshot saved in the project."));
            } else {
                self.toast(crate::i18n::tr("Nothing changed since the last snapshot."));
            }
        }
        if export {
            self.request_path(Purpose::ExportHealthXlsx);
        }
        if compare {
            self.request_path(Purpose::HealthCompareProject);
        }
        if close_compare {
            self.health_compare = None;
        }
        if !open {
            self.health_open = false;
        }
    }

    /// Reads the last health snapshot of another project (.bimr) and keeps it for the comparison table.
    pub(crate) fn compare_health_project(&mut self, path: &str) {
        let r = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<ProjectFile>(&t).map_err(|e| e.to_string()));
        match r {
            Ok(pf) => match pf.health_history.last() {
                Some(s) => {
                    let label = format!("{} ({})", crate::file_name(path), if s.label.is_empty() { s.date.clone() } else { format!("{}, {}", s.label, s.date) });
                    self.health_compare = Some((label.clone(), s.rows.clone()));
                    self.toast(format!("Compared with {label}"));
                }
                None => self.error(format!("{} has no health snapshots yet (open it and press Save snapshot).", crate::file_name(path))),
            },
            Err(e) => self.error(format!("Cannot read {path}: {e}")),
        }
    }
}
