//! The report template editor (Dashboard › Template): which sections the PDF / Word report has and in what
//! order (drag and drop), the title, company, footer, logo and accent colour. Saved in the user settings.
use super::*;
use crate::report_template::ReportTemplate;
use egui_phosphor::regular as P;

/// egui memory key of the "editor open" flag (no App field needed)
fn open_id() -> egui::Id {
    egui::Id::unique("report_template_editor_open")
}

/// the editor window id (to bring it in front of the Dashboard when it opens)
fn window_id() -> egui::Id {
    egui::Id::unique("report_template_editor")
}

/// frames left during which the editor is raised: it is opened by a click on the Dashboard, and egui
/// raises the Dashboard for that same click (the order of the two raises in one frame is not fixed)
fn raise_id() -> egui::Id {
    egui::Id::unique("report_template_editor_raise")
}
const RAISE_FRAMES: u8 = 3;

/// How many rows / sheets the section prints, and the results of a test that are still open; true = changed.
fn section_limits(ui: &mut egui::Ui, it: &mut crate::report_template::SectionItem) -> bool {
    use crate::report_template::Section;
    let Some(usual) = it.section.usual_max() else {
        return false;
    };
    let mut changed = false;
    // 0 = all, only where that is the usual
    let mut n = it.max.unwrap_or(usual);
    let all = crate::i18n::tr("all").to_string();
    let drag = egui::DragValue::new(&mut n)
        .range(usize::from(usual > 0)..=500)
        .speed(0.2)
        .custom_formatter(move |v, _| {
            if v < 1.0 {
                all.clone()
            } else {
                format!("{v:.0}")
            }
        });
    let tip = "At most this many rows or sheets (drag, or click and type)";
    if ui
        .add_enabled(it.on, drag)
        .on_hover_text(crate::i18n::tr(tip))
        .changed()
    {
        it.max = (n != usual).then_some(n);
        changed = true;
    }
    if it.section == Section::ClashDetails {
        changed |= ui
            .add_enabled(
                it.on,
                egui::Checkbox::new(&mut it.open_only, crate::i18n::tr("open only")),
            )
            .on_hover_text(crate::i18n::tr("Only the results that are still open"))
            .changed();
    }
    changed
}

impl App {
    /// The template the Dashboard export uses now.
    pub(crate) fn report_template_current(&self) -> ReportTemplate {
        self.settings
            .report_templates
            .get(self.settings.report_template)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn open_report_template_editor(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| {
            d.insert_temp(open_id(), true);
            d.insert_temp(raise_id(), RAISE_FRAMES);
        });
    }

    /// The template picker shown in the Dashboard header: a combo + the edit button.
    pub(super) fn report_template_picker(&mut self, ui: &mut egui::Ui) {
        let names: Vec<String> = self
            .settings
            .report_templates
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let cur = self
            .settings
            .report_template
            .min(names.len().saturating_sub(1));
        if ui
            .button(crate::theme::icon_job(
                P::SLIDERS_HORIZONTAL,
                crate::i18n::tr("Template"),
                14.0,
                ui.visuals().text_color(),
            ))
            .on_hover_text(crate::i18n::tr(
                "Edit the report template: sections, order, title, logo, colour",
            ))
            .clicked()
        {
            self.open_report_template_editor(ui.ctx());
        }
        egui::ComboBox::from_id_salt("dash_report_template")
            .width(130.0)
            .selected_text(names.get(cur).cloned().unwrap_or_default())
            .show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    if ui.selectable_label(i == cur, n).clicked() && i != cur {
                        self.settings.report_template = i;
                        self.settings.save();
                    }
                }
            })
            .response
            .on_hover_text(crate::i18n::tr(
                "The report template used by PDF and Word export",
            ));
    }

    pub(super) fn report_template_window(&mut self, ctx: &egui::Context) {
        let mut open: bool = ctx.data(|d| d.get_temp(open_id())).unwrap_or(false);
        if !open {
            return;
        }
        if self.settings.report_templates.is_empty() {
            self.settings
                .report_templates
                .push(ReportTemplate::default());
        }
        self.settings.report_template = self
            .settings
            .report_template
            .min(self.settings.report_templates.len() - 1);
        let raise: u8 = ctx.data(|d| d.get_temp(raise_id())).unwrap_or(0);
        if raise > 0 {
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, window_id()));
            ctx.data_mut(|d| d.insert_temp(raise_id(), raise - 1));
            ctx.request_repaint();
        }
        let mut changed = false;
        let mut preview = false;
        egui::Window::new(crate::theme::icon_job(
            P::SLIDERS_HORIZONTAL,
            crate::i18n::tr("Report template"),
            15.0,
            ctx.global_style().visuals.strong_text_color(),
        ))
        .id(window_id())
        .open(&mut open)
        .default_size([560.0, 620.0])
        .min_width(480.0)
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| {
            // ---- which template
            ui.horizontal(|ui| {
                let names: Vec<String> = self
                    .settings
                    .report_templates
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();
                let cur = self.settings.report_template;
                egui::ComboBox::from_id_salt("rt_pick")
                    .width(180.0)
                    .selected_text(names[cur].clone())
                    .show_ui(ui, |ui| {
                        for (i, n) in names.iter().enumerate() {
                            if ui.selectable_label(i == cur, n).clicked() {
                                self.settings.report_template = i;
                                changed = true;
                            }
                        }
                    });
                if ui
                    .button(crate::theme::icon_job(
                        P::PLUS,
                        crate::i18n::tr("New"),
                        13.0,
                        ui.visuals().text_color(),
                    ))
                    .on_hover_text(crate::i18n::tr("A new template with every section"))
                    .clicked()
                {
                    let n = self.settings.report_templates.len() + 1;
                    self.settings.report_templates.push(ReportTemplate {
                        name: format!("Template {n}"),
                        ..Default::default()
                    });
                    self.settings.report_template = self.settings.report_templates.len() - 1;
                    changed = true;
                }
                if ui
                    .button(crate::theme::icon_job(
                        P::COPY,
                        crate::i18n::tr("Duplicate"),
                        13.0,
                        ui.visuals().text_color(),
                    ))
                    .clicked()
                {
                    let mut t = self.report_template_current();
                    t.name = format!("{} (copy)", t.name);
                    self.settings.report_templates.push(t);
                    self.settings.report_template = self.settings.report_templates.len() - 1;
                    changed = true;
                }
                let can_delete = self.settings.report_templates.len() > 1;
                if ui
                    .add_enabled(
                        can_delete,
                        egui::Button::new(crate::theme::icon_job(
                            P::TRASH,
                            crate::i18n::tr("Delete"),
                            13.0,
                            ui.visuals().text_color(),
                        )),
                    )
                    .on_disabled_hover_text(crate::i18n::tr("The last template cannot be deleted"))
                    .clicked()
                {
                    self.settings
                        .report_templates
                        .remove(self.settings.report_template);
                    self.settings.report_template = self.settings.report_template.saturating_sub(1);
                    changed = true;
                }
            });
            ui.add_space(6.0);
            let idx = self.settings.report_template;
            let t = &mut self.settings.report_templates[idx];

            // ---- texts, colour, logo
            egui::Grid::new("rt_fields")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .striped(false)
                .show(ui, |ui| {
                    let mut field = |ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str| {
                        ui.label(crate::i18n::tr(label));
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(v)
                                    .hint_text(crate::i18n::tr(hint))
                                    .desired_width(f32::INFINITY),
                            )
                            .changed();
                        ui.end_row();
                    };
                    field(ui, "Template name", &mut t.name, "e.g. Weekly coordination");
                    field(ui, "Report title", &mut t.title, "Project dashboard");
                    field(
                        ui,
                        "Subtitle",
                        &mut t.subtitle,
                        "empty = project · date · author",
                    );
                    field(
                        ui,
                        "Company",
                        &mut t.company,
                        "shown in the page header instead of ManageBIM",
                    );
                    field(
                        ui,
                        "Prepared by",
                        &mut t.prepared_by,
                        "empty = the project author",
                    );
                    field(
                        ui,
                        "Footer",
                        &mut t.footer,
                        "e.g. Confidential - contract 42",
                    );
                    ui.label(crate::i18n::tr("Accent colour"));
                    ui.horizontal(|ui| {
                        changed |= ui.color_edit_button_srgb(&mut t.accent).changed();
                        if t.accent != crate::report_template::DEFAULT_ACCENT
                            && ui.small_button(crate::i18n::tr("Default")).clicked()
                        {
                            t.accent = crate::report_template::DEFAULT_ACCENT;
                            changed = true;
                        }
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Logo"));
                    ui.horizontal(|ui| {
                        if t.logo_path.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("none")).weak());
                        } else {
                            let ok = crate::report_template::load_logo(&t.logo_path);
                            let name = crate::file_name(&t.logo_path);
                            match ok {
                                Ok((_, w, h)) => ui.label(format!("{name}  ({w} × {h})")),
                                Err(e) => ui.colored_label(
                                    ui.visuals().error_fg_color,
                                    format!("{name}: {e}"),
                                ),
                            };
                        }
                        if ui.small_button(crate::i18n::tr("Choose…")).clicked() {
                            if let Some(p) = crate::formats::file_dialog()
                                .set_title("Report logo")
                                .add_filter("Image", &["png", "jpg", "jpeg"])
                                .pick_file()
                            {
                                t.logo_path = p.to_string_lossy().to_string();
                                changed = true;
                            }
                        }
                        if !t.logo_path.is_empty()
                            && ui.small_button(crate::i18n::tr("Remove")).clicked()
                        {
                            t.logo_path.clear();
                            changed = true;
                        }
                    });
                    ui.end_row();
                });

            // ---- sections: tick to include, drag (or ▲ ▼) to reorder
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Sections")).strong());
                ui.label(
                    RichText::new(crate::i18n::tr("tick to include · drag to reorder"))
                        .weak()
                        .small(),
                );
            });
            t.sections = t.normalized();
            let n = t.sections.len();
            let mut moved: Option<(usize, usize)> = None;
            egui::ScrollArea::vertical()
                .max_height(ui.available_height() - 40.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // dragging a row must move it, not select the text of the rows it passes over
                    ui.style_mut().interaction.selectable_labels = false;
                    let items = t.sections.clone();
                    for (i, it) in items.into_iter().enumerate() {
                        let row = egui::Frame::new()
                            .fill(card_fill(ui.visuals()))
                            .corner_radius(crate::theme::RADIUS_MD)
                            .inner_margin(egui::Margin::symmetric(6, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // the handle is the drag source; the whole row is the drop target
                                    let handle = ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(P::DOTS_SIX_VERTICAL)
                                                    .font(crate::theme::icon_font(16.0))
                                                    .color(ui.visuals().weak_text_color()),
                                            )
                                            .sense(Sense::drag()),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::Grab)
                                        .on_hover_text(crate::i18n::tr(
                                            "Drag to move this section",
                                        ));
                                    handle.dnd_set_drag_payload(i);
                                    let mut on = it.on;
                                    if ui.checkbox(&mut on, "").changed() {
                                        t.sections[i].on = on;
                                        changed = true;
                                    }
                                    let text = RichText::new(crate::i18n::tr(it.section.label()));
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        ui.label(if on { text } else { text.weak() });
                                        ui.label(
                                            RichText::new(crate::i18n::tr(it.section.hint()))
                                                .weak()
                                                .small(),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add_enabled(
                                                    i + 1 < n,
                                                    egui::Button::new(
                                                        RichText::new(P::CARET_DOWN)
                                                            .font(crate::theme::icon_font(14.0)),
                                                    )
                                                    .frame(false),
                                                )
                                                .on_hover_text(crate::i18n::tr("Move down"))
                                                .clicked()
                                            {
                                                moved = Some((i, i + 1));
                                            }
                                            if ui
                                                .add_enabled(
                                                    i > 0,
                                                    egui::Button::new(
                                                        RichText::new(P::CARET_UP)
                                                            .font(crate::theme::icon_font(14.0)),
                                                    )
                                                    .frame(false),
                                                )
                                                .on_hover_text(crate::i18n::tr("Move up"))
                                                .clicked()
                                            {
                                                moved = Some((i, i - 1));
                                            }
                                            changed |= section_limits(ui, &mut t.sections[i]);
                                        },
                                    );
                                });
                            })
                            .response;
                        // while dragging: a line shows where the section will land
                        let row = row.interact(Sense::hover());
                        if let Some(from) = row.dnd_hover_payload::<usize>() {
                            if *from != i {
                                let y = if *from < i {
                                    row.rect.bottom() + 1.5
                                } else {
                                    row.rect.top() - 1.5
                                };
                                ui.painter().hline(
                                    row.rect.x_range(),
                                    y,
                                    Stroke::new(2.5_f32, crate::theme::accent()),
                                );
                            }
                        }
                        if let Some(from) = row.dnd_release_payload::<usize>() {
                            moved = Some((*from, i));
                        }
                        ui.add_space(4.0);
                    }
                });
            if let Some((from, to)) = moved {
                if from != to {
                    t.move_section(from, to);
                    changed = true;
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button(crate::theme::icon_job(
                        P::ARROW_COUNTER_CLOCKWISE,
                        crate::i18n::tr("Standard sections"),
                        13.0,
                        ui.visuals().text_color(),
                    ))
                    .on_hover_text(crate::i18n::tr(
                        "Every section, in the usual order (the texts and the logo stay)",
                    ))
                    .clicked()
                {
                    t.sections = ReportTemplate::default().sections;
                    changed = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = t.enabled().len();
                    if ui
                        .add_enabled(
                            on > 0,
                            egui::Button::new(crate::theme::icon_job(
                                P::EYE,
                                crate::i18n::tr("Preview PDF"),
                                13.0,
                                ui.visuals().text_color(),
                            )),
                        )
                        .on_hover_text(crate::i18n::tr(
                            "A quick PDF with the current data, without the view images",
                        ))
                        .on_disabled_hover_text(crate::i18n::tr("Tick at least one section"))
                        .clicked()
                    {
                        preview = true;
                    }
                    ui.label(
                        RichText::new(format!("{on} / {n} {}", crate::i18n::tr("sections"))).weak(),
                    );
                });
            });
        });
        ctx.data_mut(|d| d.insert_temp(open_id(), open));
        if changed {
            self.settings.save();
        }
        if preview {
            let s = self.dashboard_summary().filtered(&self.dash_filter);
            let bytes = crate::dashboard::pdf_with(&s, &self.report_template_current());
            let out = std::env::temp_dir().join(format!(
                "ManageBIM-report-preview-{}.pdf",
                std::process::id()
            ));
            match std::fs::write(&out, bytes) {
                Ok(()) => crate::formats::open_with_system(&out),
                Err(e) => self.error(format!("Cannot write the preview: {e}")),
            }
        }
    }
}
