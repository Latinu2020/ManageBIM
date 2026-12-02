//! The Model health window: a score and a grade for every model, the checks behind it with what to fix first, and the
//! trend against the snapshots kept in the project.

use super::*;
use crate::health::{self, HealthRow, HealthSnapshot};
use egui_phosphor::regular as P;

/// green for a good model, red for a bad one
pub(crate) fn health_color(score: u32) -> egui::Color32 {
    match score {
        90..=100 => egui::Color32::from_rgb(34, 160, 90),
        80..=89 => egui::Color32::from_rgb(120, 170, 40),
        65..=79 => egui::Color32::from_rgb(220, 170, 20),
        50..=64 => egui::Color32::from_rgb(230, 120, 30),
        _ => egui::Color32::from_rgb(210, 55, 50),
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
        let key = h.finish();
        if self.health_cache.as_ref().is_none_or(|c| c.0 != key) {
            let rows = health::compute(
                &self
                    .loaded_models()
                    .map(|(i, m)| (i, &**m))
                    .collect::<Vec<_>>(),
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
        let mut open = true;
        let mut snap = false;
        let mut export = false;
        egui::Window::new(crate::theme::icon_job(P::HEARTBEAT, crate::i18n::tr("Model health"), 15.0, ctx.style().visuals.strong_text_color()))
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
                    let t: Vec<String> = self.health_history.iter().filter_map(|h| h.row(&r.model)).map(|x| x.score.to_string()).collect();
                    ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Score over time"), t.join(" → "))).weak());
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
                    ui.add(egui::TextEdit::singleline(&mut self.health_label).hint_text(crate::i18n::tr("Label (optional)")).desired_width(180.0));
                    if ui.button(crate::i18n::tr("Save snapshot")).on_hover_text(crate::i18n::tr("Keep the health of the models in the project, to compare the next version with it")).clicked() {
                        snap = true;
                    }
                });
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
        if !open {
            self.health_open = false;
        }
    }
}
