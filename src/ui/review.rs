//! The Assistant review window: the steps proposed - by an AI assistant connected through the "AI connection", or by the
//! rules of the application (offline, no AI) - wait here. You look at the elements, write a note if you want, and
//! approve or reject each one; only an approved step changes anything.

use super::*;
use crate::review::Status;
use egui_phosphor::regular as P;

fn status_color(s: Status) -> egui::Color32 {
    match s {
        Status::Pending => egui::Color32::from_rgb(220, 170, 20),
        Status::Rejected => egui::Color32::from_rgb(150, 150, 150),
        Status::Approved | Status::Done => egui::Color32::from_rgb(34, 160, 90),
        Status::Failed => egui::Color32::from_rgb(210, 55, 50),
    }
}

impl App {
    pub(super) fn review_window(&mut self, ctx: &egui::Context) {
        if !self.review_open {
            return;
        }
        let mut open = true;
        let mut approve: Option<u32> = None;
        let mut reject: Option<u32> = None;
        let mut show: Option<u32> = None;
        let mut run: Option<&'static str> = None;
        let mut approve_all = false;
        let mut end = false;
        let mut minutes = false;
        let levels: Vec<String> = self.scene_grids().levels.iter().map(|(n, _)| n.clone()).collect();
        egui::Window::new(crate::theme::icon_job(P::CHECK_SQUARE, crate::i18n::tr("Assistant review"), 15.0, ctx.global_style().visuals.strong_text_color()))
            .open(&mut open)
            .default_size([680.0, 560.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Nothing changes until you approve it. The steps come from the rules of the application (below, no AI needed) or from an AI assistant connected through Collaborate › AI connection (its flows: review_level, fix_critical_clashes, model_health_review, handover_check, meeting_minutes).")).small().weak());
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::i18n::tr("Critical clashes")).on_hover_text(crate::i18n::tr("The open critical clashes, the deepest first: mark each one Active with the recommendation of the application")).clicked() {
                        run = Some("clashes");
                    }
                    if ui.button(crate::i18n::tr("Model health")).on_hover_text(crate::i18n::tr("An issue for the author of every failing check, the ones that cost the most points first")).clicked() {
                        run = Some("health");
                    }
                    egui::ComboBox::from_id_salt("review_level").selected_text(if self.review_level.is_empty() { crate::i18n::tr("Level…").to_string() } else { self.review_level.clone() }).show_ui(ui, |ui| {
                        for l in &levels {
                            ui.selectable_value(&mut self.review_level, l.clone(), l);
                        }
                    });
                    if ui.button(crate::i18n::tr("Handover check")).on_hover_text(crate::i18n::tr("Before handing the model over: the open issues, the clashes not resolved or approved, the notes from site not read and the failing checks - each one to confirm")).clicked() {
                        run = Some("handover");
                    }
                    if ui.button(crate::i18n::tr("Meeting minutes…")).on_hover_text(crate::i18n::tr("The minutes of the coordination meeting (Word): the actions by person, the decisions below, what was resolved, the photos from site")).clicked() {
                        minutes = true;
                    }
                    if ui.add_enabled(!self.review_level.is_empty(), egui::Button::new(crate::i18n::tr("Review the level"))).on_hover_text(crate::i18n::tr("The critical clashes and the failing checks of the elements on this level")).clicked() {
                        run = Some("level");
                    }
                });
                ui.separator();
                if !self.review_log.is_empty() {
                    egui::CollapsingHeader::new(format!("{} ({})", crate::i18n::tr("Decision log"), self.review_log.len())).id_salt("review_log").show(ui, |ui| {
                        egui::ScrollArea::vertical().id_salt("review_log_list").max_height(180.0).show(ui, |ui| {
                            for e in self.review_log.iter().rev() {
                                let note = if e.note.is_empty() { String::new() } else { format!(" - {}", e.note) };
                                ui.label(RichText::new(format!("{} · {} · {}{note}", e.when, crate::i18n::tr(&e.status), e.title)).small());
                            }
                        });
                    });
                }
                if self.review.steps.is_empty() {
                    ui.label(RichText::new(crate::i18n::tr("No steps yet. Start a review above, or ask the AI assistant to review a level.")).weak());
                    return;
                }
                if !self.review.flow.is_empty() {
                    ui.label(RichText::new(&self.review.flow).strong());
                }
                let pending = self.review.pending();
                ui.label(RichText::new(format!("{} {} · {} {}", self.review.steps.len(), crate::i18n::tr("steps"), pending, crate::i18n::tr("waiting for you"))).weak());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.review_note).hint_text(crate::i18n::tr("Note for the next decision (optional)")).desired_width(300.0));
                    if ui.add_enabled(pending > 0, egui::Button::new(crate::i18n::tr("Approve all"))).on_hover_text(crate::i18n::tr("Runs every waiting step - use it after you have looked at them")).clicked() {
                        approve_all = true;
                    }
                    if ui.button(crate::i18n::tr("End review")).on_hover_text(crate::i18n::tr("Rejects what is still waiting; the AI assistant can change the model directly again")).clicked() {
                        end = true;
                    }
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for s in &self.review.steps {
                        egui::Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(6.0).inner_margin(egui::Margin::same(8)).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("{} ·", s.id)).weak());
                                ui.label(RichText::new(&s.title).strong());
                            });
                            if !s.why.is_empty() {
                                ui.label(RichText::new(&s.why).small());
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(crate::i18n::tr(s.status.label())).color(status_color(s.status)).strong());
                                if !s.elements.is_empty() && ui.small_button(format!("{} ({})", crate::i18n::tr("Show elements"), s.elements.len())).clicked() {
                                    show = Some(s.id);
                                }
                                if s.status == Status::Pending {
                                    if ui.button(crate::i18n::tr("Approve")).clicked() {
                                        approve = Some(s.id);
                                    }
                                    if ui.button(crate::i18n::tr("Reject")).clicked() {
                                        reject = Some(s.id);
                                    }
                                }
                            });
                            if !s.note.is_empty() {
                                ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Note"), s.note)).small().weak());
                            }
                            if !s.result.is_empty() {
                                ui.label(RichText::new(&s.result).small().weak());
                            }
                        });
                        ui.add_space(4.0);
                    }
                });
            });
        if let Some(k) = run {
            let level = self.review_level.clone();
            self.review_offline(k, &level);
        }
        if minutes {
            self.request_path(Purpose::ExportMinutes);
        }
        if let Some(i) = show {
            self.review_show(i);
        }
        if let Some(i) = approve {
            self.review_approve(i);
        }
        if let Some(i) = reject {
            self.review_reject(i);
        }
        if approve_all {
            let ids: Vec<u32> = self.review.steps.iter().filter(|s| s.status == Status::Pending).map(|s| s.id).collect();
            for i in ids {
                self.review_approve(i);
            }
        }
        if end {
            self.review.end();
        }
        if !open {
            self.review_open = false;
        }
    }
}
