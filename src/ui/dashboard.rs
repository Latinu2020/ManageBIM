//! The Dashboard window: the project summary (models, clashes, issues, checks, levels) and the export
//! as a PDF / Word report (crate::dashboard).
use super::*;
use crate::dashboard::{ClashRow, Jpeg, ModelRow, Summary, SEVERITY, SEVERITY_RGB, STATUS, STATUS_RGB};
use egui_phosphor::regular as P;

fn count_list<'a>(it: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut m: std::collections::BTreeMap<String, usize> = Default::default();
    for s in it {
        *m.entry(s.trim().to_string()).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// horizontal bar split into coloured segments
fn stacked_bar(ui: &mut egui::Ui, parts: &[(String, usize, [u8; 3])], w: f32) {
    let total: usize = parts.iter().map(|p| p.1).sum();
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w.max(1.0), 12.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 4.0, ui.visuals().extreme_bg_color);
    if total > 0 {
        let mut x = r.min.x;
        for (_, n, c) in parts {
            let sw = r.width() * *n as f32 / total as f32;
            if sw > 0.5 {
                p.rect_filled(egui::Rect::from_min_size(egui::pos2(x, r.min.y), egui::vec2(sw, r.height())), 2.0, Color32::from_rgb(c[0], c[1], c[2]));
            }
            x += sw;
        }
    }
    let tip: Vec<String> = parts.iter().filter(|p| p.1 > 0).map(|(n, c, _)| format!("{n}: {c}")).collect();
    if !tip.is_empty() {
        resp.on_hover_text(tip.join("\n"));
    }
}

fn rgb3(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// The number of indicator cards on a row of width `w`: as many as fit, or one less when the last row is fuller.
fn kpi_columns(w: f32, n: usize) -> usize {
    let fit = ((w / 165.0) as usize).clamp(3, 9);
    let gaps = |c: usize| (c - n % c) % c;
    if fit > 3 && gaps(fit - 1) < gaps(fit) { fit - 1 } else { fit }
}

/// green from 80 %, amber from 50 %, red below
fn traffic(pct: f32) -> Color32 {
    if pct >= 80.0 {
        crate::theme::status_ok()
    } else if pct >= 50.0 {
        crate::theme::status_warn()
    } else {
        crate::theme::status_bad()
    }
}

/// a ranked list as label + proportional bar + count (the first `n`, then "+k more")
/// A list of bars; a click on a row returns its name (the Dashboard filter). `active` is the value the filter has now.
fn bar_list(ui: &mut egui::Ui, list: &[(String, usize)], n: usize, active: &str, clickable: &dyn Fn(&str) -> bool) -> Option<String> {
    let mut clicked = None;
    if list.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("No open clashes.")).weak());
        return None;
    }
    let max = list.first().map(|x| x.1).unwrap_or(1).max(1);
    let label_w = (ui.available_width() * 0.45).clamp(80.0, 200.0);
    let bar_w = (ui.available_width() - label_w - 50.0).max(30.0);
    for (name, k) in list.iter().take(n) {
        let can = clickable(name);
        let on = !active.is_empty() && name == active;
        let row = ui.horizontal(|ui| {
            let t = if on { RichText::new(name.as_str()).strong().color(accent()) } else { RichText::new(name.as_str()) };
            ui.add_sized([label_w, 16.0], egui::Label::new(t).truncate()).on_hover_text(if can { crate::trf!("{name} - click to filter") } else { name.clone() });
            let (r, _) = ui.allocate_exact_size(egui::vec2(bar_w, 10.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 3.0, ui.visuals().extreme_bg_color);
            let w = r.width() * *k as f32 / max as f32;
            ui.painter().rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(w.max(2.0), r.height())), 3.0, if on { accent() } else { accent().gamma_multiply(0.75) });
            ui.label(RichText::new(k.to_string()).strong());
        });
        if can {
            let resp = ui.interact(row.response.rect, ui.scope_id().with(("dash_bar", name.as_str())), egui::Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                ui.painter().rect_stroke(row.response.rect.expand(1.0), 4.0, Stroke::new(1.0_f32, accent().gamma_multiply(0.6)), egui::StrokeKind::Middle);
            }
            if resp.clicked() {
                clicked = Some(if on { String::new() } else { name.clone() });
            }
        }
    }
    if list.len() > n {
        let rest: usize = list[n..].iter().map(|x| x.1).sum();
        ui.label(RichText::new(crate::trf!("+{} more ({rest})", list.len() - n)).small().weak());
    }
    clicked
}

/// a rounded toggle with a colour (a status or a severity) - filled when it is on
fn chip(ui: &mut egui::Ui, text: &str, color: Color32, on: bool) -> egui::Response {
    let fill = if on { color } else { Color32::TRANSPARENT };
    let fg = if on { crate::theme::on_color(color) } else { ui.visuals().text_color() };
    let b = egui::Button::new(RichText::new(text).size(11.5).color(fg)).fill(fill).stroke(Stroke::new(1.0_f32, color.gamma_multiply(if on { 1.0 } else { 0.7 }))).corner_radius(12.0).min_size(egui::vec2(0.0, 22.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The filter bar of the Dashboard: search, lists, status and severity chips, clear. `base` is the unfiltered summary
/// (the counts on the chips), `shown` the clashes that pass.
fn filter_bar(ui: &mut egui::Ui, f: &mut crate::dashboard::Filter, opts: &crate::dashboard::FilterOptions, base: &Summary, shown: usize) {
    let tr = crate::i18n::tr;
    egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(ui.visuals().widgets.noninteractive.bg_stroke).corner_radius(8.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Filters").to_uppercase()).size(11.0).strong().color(ui.visuals().weak_text_color()));
            ui.add(egui::TextEdit::singleline(&mut f.text).hint_text(tr("Search clashes, elements, comments…")).desired_width(220.0));
            let pick = |ui: &mut egui::Ui, id: &str, all: &str, value: &mut String, options: &[String]| {
                let shown = if value.is_empty() { tr(all).to_string() } else { value.clone() };
                egui::ComboBox::from_id_salt(id).selected_text(RichText::new(shown).size(12.0)).width(140.0).show_ui(ui, |ui| {
                    if ui.selectable_label(value.is_empty(), tr(all)).clicked() {
                        value.clear();
                    }
                    for o in options {
                        if ui.selectable_label(value == o, o.as_str()).clicked() {
                            *value = o.clone();
                        }
                    }
                });
            };
            pick(ui, "dash_f_test", "All tests", &mut f.test, &opts.tests);
            pick(ui, "dash_f_loc", "All locations", &mut f.location, &opts.locations);
            pick(ui, "dash_f_who", "Everyone", &mut f.assigned, &opts.assignees);
            pick(ui, "dash_f_model", "All models", &mut f.model, &opts.models);
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Status")).small().weak());
            for k in 0..5 {
                let n: usize = base.clash.iter().map(|c| c.by_status[k]).sum();
                let c = STATUS_RGB[k];
                let on = f.statuses.iter().any(|s| s.eq_ignore_ascii_case(STATUS[k]));
                if chip(ui, &format!("{} {}", tr(STATUS[k]), n), Color32::from_rgb(c[0], c[1], c[2]), on).clicked() {
                    crate::dashboard::Filter::toggle(&mut f.statuses, STATUS[k]);
                }
            }
            ui.add_space(10.0);
            ui.label(RichText::new(tr("Severity")).small().weak());
            for k in 0..3 {
                let n: usize = base.clash.iter().map(|c| c.by_severity[k]).sum();
                let c = SEVERITY_RGB[k];
                let on = f.severities.iter().any(|s| s.eq_ignore_ascii_case(SEVERITY[k]));
                if chip(ui, &format!("{} {}", tr(SEVERITY[k]), n), Color32::from_rgb(c[0], c[1], c[2]), on).on_hover_text(tr("Open clashes of this severity")).clicked() {
                    crate::dashboard::Filter::toggle(&mut f.severities, SEVERITY[k]);
                }
            }
            // the right end: what is shown and the way to clear the filters
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!f.is_empty(), egui::Button::new(crate::theme::icon_job(P::X_CIRCLE, tr("Clear filters"), 13.0, ui.visuals().text_color()))).clicked() {
                    *f = Default::default();
                }
                let total = base.clashes_total();
                let txt = format!("{} {} / {} {}", tr("Showing"), shown, total, tr("clashes"));
                ui.label(if shown < total { RichText::new(txt).small().strong().color(accent()) } else { RichText::new(txt).small().weak() });
            });
        });
    });
}

impl App {
    /// The project summary, from the current state.
    pub(crate) fn dashboard_summary(&self) -> Summary {
        let fallback = self.project_path.as_deref().map(crate::file_name).unwrap_or_else(|| self.loaded_models().next().map(|(_, m)| m.name.clone()).unwrap_or_else(|| "Project".into()));
        let mut s = Summary {
            project: self.title_block.project_or(&fallback).to_string(),
            author: crate::markup::user_name(),
            date: crate::markup::now_iso().chars().take(10).collect(),
            ..Default::default()
        };
        s.health = crate::health::compute(&self.loaded_models().map(|(i, m)| (i, &**m)).collect::<Vec<_>>());
        s.health_prev = s.health.iter().filter_map(|h| crate::health::last_row(&self.health_history, &h.model).map(|r| (h.model.clone(), r.score))).collect();
        s.health_trend = self.health_history.iter().filter_map(|h| h.project_score().map(|p| (h.date.clone(), p))).collect();
        let mut cats: std::collections::HashMap<&str, usize> = Default::default();
        for (_, m) in self.loaded_models() {
            let fmt = std::path::Path::new(&m.path).extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
            s.models.push(ModelRow { name: m.name.clone(), format: fmt, elements: m.elements.len(), triangles: m.tri_total(), points: m.cloud.as_ref().map(|c| c.pos.len()).unwrap_or(0) });
            for e in &m.elements {
                *cats.entry(e.ifc_type.as_str()).or_default() += 1;
            }
        }
        let mut c: Vec<(String, usize)> = cats.into_iter().filter(|(k, _)| !k.is_empty()).map(|(k, v)| (k.to_string(), v)).collect();
        c.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        c.truncate(12);
        s.categories = c;
        let oz = self.origin_f64().z;
        let zero = if self.level.custom { self.level.zero } else { 0.0 };
        s.levels = self.scene_grids().levels.iter().map(|(n, z)| (n.clone(), *z as f64 + oz - zero)).collect();
        for (ti, t) in self.clash.tests.iter().enumerate() {
            let mut by_status = [0usize; 5];
            let mut by_sev = [0usize; 3];
            for r in &t.results {
                let k = ClashStatus::ALL.iter().position(|x| *x == r.status).unwrap_or(0);
                by_status[k] += 1;
                if k <= 2 {
                    let sv = t.severity(r.dist);
                    by_sev[crate::app::Severity::ALL.iter().position(|x| *x == sv).unwrap_or(2)] += 1;
                }
            }
            let kind = match t.special {
                Some((crate::egress::Check::Headroom, p)) => format!("Headroom {:.2} m", p.min_headroom),
                Some((crate::egress::Check::Egress, p)) => format!("Egress {:.0} m", p.max_travel),
                None => t.ty.label().to_string(),
            };
            // each result, with the elements, the location (grids / level), the assignee and the comment
            let item = |id: ElemId| self.elem(id).map(|(m, e)| format!("{} [{}]", if e.name.is_empty() { &e.ifc_type } else { &e.name }, m.name)).unwrap_or_default();
            let level = |id: ElemId| self.elem(id).map(|(_, e)| e.storey.clone()).unwrap_or_default();
            let results: Vec<crate::dashboard::ResultRow> = t
                .results
                .iter()
                .enumerate()
                .map(|(ri, r)| {
                    let loc = self.grid_location(Vec3::from(r.point));
                    let ta = self.elem(r.a).map(|(_, e)| e.ifc_type.clone()).unwrap_or_default();
                    let tb = self.elem(r.b).map(|(_, e)| e.ifc_type.clone()).unwrap_or_default();
                    // the technical recommendation (sized reroute / penetration); the generic
                    // sentence only for point-cloud clashes or missing elements
                    let tech = (!r.b_is_scan).then(|| Some(crate::clash_advice::advise_with(&self.clash_facts(r.a)?, &self.clash_facts(r.b)?, &self.clash_clearances))).flatten();
                    let advice = match tech {
                        Some(a) => format!("{} {}", a.summary, a.actions.first().cloned().unwrap_or_default()),
                        None => crate::routing::resolution_advice(&ta, &tb, "→", 0.3).replace("0.30 m", &format!("{:.2} m", (r.dist.abs() + 0.3).max(0.3))),
                    };
                    crate::dashboard::ResultRow {
                        ti,
                        ri,
                        name: r.name.clone(),
                        group: r.group.clone(),
                        status: r.status.label().to_string(),
                        severity: t.severity(r.dist).label().to_string(),
                        distance_mm: r.dist * 1000.0,
                        item_a: item(r.a),
                        item_b: if r.b_is_scan { "Point cloud".into() } else { item(r.b) },
                        location: if loc.is_empty() { level(r.a) } else { loc },
                        coords: self.clash_coords(Vec3::from(r.point)),
                        assigned: r.assigned.clone(),
                        comment: r.comment.clone(),
                        found: r.found.clone(),
                        advice,
                        image: None,
                    }
                })
                .collect();
            // the groups: number, open, the most frequent status, the assignees
            let mut gmap: std::collections::BTreeMap<String, Vec<&ClashResult>> = Default::default();
            for r in t.results.iter().filter(|r| !r.group.is_empty()) {
                gmap.entry(r.group.clone()).or_default().push(r);
            }
            let groups = gmap
                .into_iter()
                .map(|(name, rs)| {
                    let open = rs.iter().filter(|r| matches!(r.status, ClashStatus::New | ClashStatus::Active | ClashStatus::Reviewed)).count();
                    let status = count_list(rs.iter().map(|r| r.status.label())).first().map(|x| x.0.clone()).unwrap_or_default();
                    let mut who: Vec<&str> = rs.iter().map(|r| r.assigned.as_str()).filter(|a| !a.is_empty()).collect();
                    who.sort();
                    who.dedup();
                    crate::dashboard::GroupRow { name, count: rs.len(), open, status, assigned: who.join(", ") }
                })
                .collect();
            let tolerance = match t.special {
                Some((crate::egress::Check::Headroom, p)) => format!("{:.2} m clear height", p.min_headroom),
                Some((crate::egress::Check::Egress, p)) => format!("{:.0} m travel", p.max_travel),
                None => format!("{} mm", t.tol_mm),
            };
            s.clash.push(ClashRow { name: t.name.clone(), kind, total: t.results.len(), by_status, by_severity: by_sev, last_run: t.last_run.clone(), delta: t.last_delta, tolerance, groups, results });
        }
        s.viewpoints = self.viewpoints.len();
        // each viewpoint (issue) with its markups; the images are attached on export
        s.views = self
            .viewpoints
            .iter()
            .map(|v| crate::dashboard::VpRow {
                name: v.name.clone(),
                folder: v.folder.clone(),
                status: v.issue.status.clone(),
                priority: v.issue.priority.clone(),
                assigned: v.issue.assigned.clone(),
                author: v.issue.author.clone(),
                created: crate::markup::pretty_date(&v.issue.created),
                description: v.comment.clone(),
                comments: v.comments.iter().map(|c| format!("{} ({}): {}", c.author, crate::markup::pretty_date(&c.date), c.text)).collect(),
                markups: v.redlines.len(),
                image: None,
            })
            .collect();
        s.issue_status = count_list(self.viewpoints.iter().map(|v| v.issue.status.as_str()));
        s.issue_priority = count_list(self.viewpoints.iter().map(|v| v.issue.priority.as_str()));
        s.issue_assignee = count_list(self.viewpoints.iter().map(|v| v.issue.assigned.as_str()));
        if let Some(res) = &self.check_results {
            let checked: usize = res.iter().map(|r| r.checked).sum();
            let failed: usize = res.iter().map(|r| r.failed.len()).sum();
            s.check = Some((self.check_rules.len().max(res.len()), checked, failed));
        }
        s.sets = self.sets.len();
        s.coord_objects = self.coord_objects.len();
        s.coord_rows = self.coord_rows();
        s.materials = self.mats.assign.len();
        s.tasks = self.tasks.len();
        s.hidden = self.hidden.len();
        s
    }

    pub(super) fn dashboard_window(&mut self, ctx: &egui::Context) {
        if !self.dash_open {
            return;
        }
        if self.dash.is_none() {
            self.dash = Some(self.dashboard_summary());
            self.dash_view = None;
            self.dash_opts = None;
        }
        // the filters, the summary they give (cached: recomputed only when a filter changes or the data is refreshed)
        let mut filter = self.dash_filter.clone();
        if self.dash_view.as_ref().is_none_or(|v| v.0 != filter) {
            let v = self.dash.as_ref().map(|b| b.filtered(&filter)).unwrap_or_default();
            self.dash_view = Some((filter.clone(), v));
        }
        if self.dash_opts.is_none() {
            self.dash_opts = self.dash.as_ref().map(|b| b.filter_options());
        }
        let Some((_, s)) = self.dash_view.take() else { return };
        let opts = self.dash_opts.clone().unwrap_or_default();
        let base = self.dash.clone().unwrap_or_default();
        let mut open = true;
        let mut export: Option<Purpose> = None;
        let mut refresh = false;
        let mut goto: Option<Panel> = None;
        let mut focus: Option<(usize, usize)> = None;
        let mut start = false;
        let screen = ctx.content_rect();
        let size = egui::vec2((screen.width() * 0.7).clamp(720.0, 1300.0), (screen.height() * 0.8).max(500.0));
        egui::Window::new(crate::theme::icon_job(P::CHART_BAR, crate::i18n::tr("Dashboard"), 15.0, ctx.global_style().visuals.strong_text_color()))
            .open(&mut open)
            .default_size(size)
            .default_pos(screen.center() - size * 0.5)
            .min_width(640.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&s.project).size(18.0).strong());
                        ui.label(RichText::new(format!("{} · {}", s.date, s.author)).weak());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(crate::theme::icon_job(P::FILE_DOC, crate::i18n::tr("Word"), 14.0, ui.visuals().text_color())).on_hover_text(crate::i18n::tr("Export the dashboard as a Word report (.docx)")).clicked() {
                            export = Some(Purpose::ExportDashboardDocx);
                        }
                        if ui.button(crate::theme::icon_job(P::FILE_PDF, crate::i18n::tr("PDF"), 14.0, ui.visuals().text_color())).on_hover_text(crate::i18n::tr("Export the dashboard as a PDF report (A4)")).clicked() {
                            export = Some(Purpose::ExportDashboardPdf);
                        }
                        if ui.button(crate::theme::icon_job(P::ARROWS_CLOCKWISE, crate::i18n::tr("Refresh"), 14.0, ui.visuals().text_color())).clicked() {
                            refresh = true;
                        }
                        ui.separator();
                        self.report_template_picker(ui);
                    });
                });
                ui.add_space(8.0);
                filter_bar(ui, &mut filter, &opts, &base, s.clashes_total());
                ui.add_space(8.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // ---- what blocks the project, and where to start
                    let prio = s.priority_clashes(12);
                    if let Some(r) = prio.first().and_then(|&(ti, ri)| s.clash.get(ti)?.results.get(ri)).filter(|_| s.clashes_critical() > 0) {
                        let n = s.clashes_critical();
                        ui.label(RichText::new(crate::trf!("Critical clashes to solve first: {n}")).font(crate::theme::semibold(22.0)).color(ui.visuals().strong_text_color()));
                        if !r.advice.is_empty() {
                            ui.label(&r.advice);
                        }
                        ui.add_space(6.0);
                        let b = egui::Button::new(RichText::new(crate::i18n::tr("Start with the first clash")).strong().color(crate::theme::on_accent())).fill(accent()).corner_radius(crate::theme::RADIUS_MD).min_size(egui::vec2(180.0, 30.0));
                        if ui.add(b).on_hover_text(&r.name).clicked() {
                            focus = Some((r.ti, r.ri));
                            start = true;
                        }
                        ui.add_space(12.0);
                    }
                    // ---- indicators
                    let kpis = s.kpis();
                    // as many cards per row as fit at ~165 px (3 .. 9), or one less when that fills the last row better
                    // the card width is taken from the full row BEFORE the grid: inside it
                    // available_width() is only the first cell, which made the cards narrow
                    // (a little room is left for the scroll bar)
                    let row_w = ui.available_width() - 8.0;
                    let cols = kpi_columns(row_w, kpis.len());
                    let w = (row_w - 10.0 * (cols as f32 - 1.0)) / cols as f32;
                    egui::Grid::new("dash_kpi").striped(false).num_columns(cols).spacing([10.0, 10.0]).show(ui, |ui| {
                        for (i, (label, value, detail)) in kpis.iter().enumerate() {
                            let card_resp = egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(ui.visuals().widgets.noninteractive.bg_stroke).corner_radius(8.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                                ui.set_width((w - 26.0).max(60.0));
                                // a grid cell lays its content out horizontally: label, value and
                                // detail must be stacked, or they are drawn on top of each other
                                ui.vertical(|ui| {
                                ui.label(RichText::new(crate::i18n::tr(label)).small().weak());
                                // status colours where the number has a meaning (good / watch / act)
                                let col = match *label {
                                    "Project health" => s.health_score().map(|h| traffic(h as f32)).unwrap_or(ui.visuals().strong_text_color()),
                                    "Clashes resolved" => s.resolution_pct().map(traffic).unwrap_or(ui.visuals().strong_text_color()),
                                    "Critical open" if s.clashes_critical() > 0 => rgb3(SEVERITY_RGB[0]),
                                    _ => ui.visuals().strong_text_color(),
                                };
                                let col = crate::theme::ink(ui.visuals(), col);
                                ui.add(egui::Label::new(RichText::new(value).size(26.0).strong().color(col)).wrap_mode(egui::TextWrapMode::Extend));
                                // two lines on every card, so the rows stay even
                                let two = 2.0 * ui.text_style_height(&egui::TextStyle::Small);
                                ui.allocate_ui(egui::vec2(ui.available_width(), two), |ui| {
                                    ui.set_min_height(two);
                                    ui.add(egui::Label::new(RichText::new(detail).small().weak()).wrap()).on_hover_text(detail);
                                });
                                });
                            });
                            // the clash indicators filter the view: a click selects what they count, a second click clears it
                            let kpi_filter = match *label {
                                "Critical open" => Some((vec!["New", "Active", "Reviewed"], vec!["Critical"])),
                                "Open clashes" => Some((vec!["New", "Active", "Reviewed"], vec![])),
                                "Clashes resolved" => Some((vec!["Approved", "Resolved"], vec![])),
                                _ => None,
                            };
                            if let Some((st, sv)) = kpi_filter {
                                let resp = ui.interact(card_resp.response.rect, ui.scope_id().with(("dash_kpi_click", i)), egui::Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    ui.painter().rect_stroke(card_resp.response.rect, 8.0, Stroke::new(1.5_f32, accent()), egui::StrokeKind::Middle);
                                }
                                let (st, sv): (Vec<String>, Vec<String>) = (st.into_iter().map(String::from).collect(), sv.into_iter().map(String::from).collect());
                                if resp.on_hover_text(crate::i18n::tr("Click to filter the dashboard")).clicked() {
                                    if filter.statuses == st && filter.severities == sv {
                                        filter.statuses.clear();
                                        filter.severities.clear();
                                    } else {
                                        filter.statuses = st;
                                        filter.severities = sv;
                                    }
                                }
                            }
                            if (i + 1) % cols == 0 {
                                ui.end_row();
                            }
                        }
                    });
                    ui.add_space(12.0);
                    let card = |ui: &mut egui::Ui, title: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                        egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(ui.visuals().widgets.noninteractive.bg_stroke).corner_radius(8.0).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                            ui.set_width(ui.available_width().max(0.0));
                            ui.label(RichText::new(crate::i18n::tr(title).to_uppercase()).size(11.0).strong().color(ui.visuals().weak_text_color()));
                            ui.add_space(6.0);
                            add(ui);
                        });
                        ui.add_space(10.0);
                    };
                    // ---- model health
                    if !s.health.is_empty() {
                        card(ui, "Model health", &mut |ui| {
                            egui::Grid::new("dash_health").striped(true).num_columns(5).spacing([16.0, 4.0]).show(ui, |ui| {
                                for h in ["Model", "Score", "Since last", "Elements", "Main finding"] {
                                    ui.label(RichText::new(crate::i18n::tr(h)).strong());
                                }
                                ui.end_row();
                                for h in &s.health {
                                    ui.label(&h.model);
                                    ui.label(RichText::new(format!("{} · {}", h.score, h.grade())).strong().color(crate::theme::ink(ui.visuals(), crate::ui::health_color(h.score))));
                                    ui.label(base.health_delta(&h.model, h.score).map(|d| format!("{d:+}")).unwrap_or_else(|| "-".into()));
                                    ui.label(crate::dashboard::thousands(h.elements));
                                    ui.label(h.worst().map(|w| format!("{}: {} / {}", crate::i18n::tr(&w.name), w.failed, w.checked)).unwrap_or_else(|| crate::i18n::tr("no findings").to_string()));
                                    ui.end_row();
                                }
                            });
                            if base.health_trend.len() > 1 {
                                ui.label(RichText::new(format!("{}: {}", crate::i18n::tr("Project score over time"), base.health_trend.iter().map(|t| t.1.to_string()).collect::<Vec<_>>().join(" → "))).weak());
                            }
                        });
                    }
                    // ---- clashes
                    card(ui, "Clash Detective", &mut |ui| {
                        if s.clash.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("No clash tests yet.")).weak());
                        }
                        egui::Grid::new("dash_clash").num_columns(5).striped(true).spacing([14.0, 6.0]).show(ui, |ui| {
                            for h in ["Test", "Type", "Results", "By status", "Open: Critical / Major / Minor"] {
                                ui.label(RichText::new(crate::i18n::tr(h)).strong());
                            }
                            ui.end_row();
                            for c in &s.clash {
                                if ui.link(&c.name).on_hover_text(crate::i18n::tr("Filter by this test")).clicked() {
                                    filter.test = if filter.test == c.name { String::new() } else { c.name.clone() };
                                }
                                ui.label(RichText::new(&c.kind).weak());
                                ui.label(c.total.to_string());
                                let parts: Vec<(String, usize, [u8; 3])> = (0..5).map(|k| (STATUS[k].to_string(), c.by_status[k], STATUS_RGB[k])).collect();
                                stacked_bar(ui, &parts, 220.0);
                                ui.horizontal(|ui| {
                                    for k in 0..3 {
                                        let col = SEVERITY_RGB[k];
                                        ui.label(RichText::new(format!("{}", c.by_severity[k])).strong().color(crate::theme::ink(ui.visuals(), rgb3(col)))).on_hover_text(crate::i18n::tr(SEVERITY[k]));
                                    }
                                });
                                ui.end_row();
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            for k in 0..5 {
                                let c = STATUS_RGB[k];
                                ui.label(RichText::new("■").color(Color32::from_rgb(c[0], c[1], c[2])));
                                ui.label(RichText::new(crate::i18n::tr(STATUS[k])).small());
                            }
                            if ui.link(crate::i18n::tr("Open Clash Detective")).clicked() {
                                goto = Some(Panel::Clash);
                            }
                        });
                        // top 3 actionable suggestions from the clash map
                        // the three most frequent different recommendations, not the same one three times
                        let mut tips: Vec<(&str, usize)> = Vec::new();
                        for r in s.clash.iter().flat_map(|c| c.results.iter()).filter(|r| !r.advice.is_empty()) {
                            match tips.iter_mut().find(|t| t.0 == r.advice.as_str()) {
                                Some(t) => t.1 += 1,
                                None => tips.push((r.advice.as_str(), 1)),
                            }
                        }
                        tips.sort_by_key(|t| std::cmp::Reverse(t.1));
                        tips.truncate(3);
                        let tips: Vec<String> = tips.into_iter().map(|(t, n)| if n > 1 { format!("{t}  ({n} clashes)") } else { t.to_string() }).collect();
                        if !tips.is_empty() {
                            ui.add_space(6.0);
                            ui.label(RichText::new(crate::i18n::tr("How to fix (suggestions):")).small().strong().color(accent()));
                            for tip in tips {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(P::LIGHTBULB).font(crate::theme::icon_font(13.0)).color(crate::theme::status_warn()));
                                    ui.label(RichText::new(tip).small());
                                });
                            }
                        }
                    });
                    // ---- the open clashes to act on first (click a row = zoom to it)
                    if !prio.is_empty() {
                        card(ui, "Priority clashes", &mut |ui| {
                            ui.label(RichText::new(crate::i18n::tr("Open clashes, Critical first, then the deepest penetration. Click a row to zoom to it.")).small().weak());
                            ui.add_space(4.0);
                            egui::Grid::new("dash_prio").num_columns(7).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                                for h in ["Clash", "Severity", "Depth", "Item A", "Item B", "Location", "Assigned"] {
                                    ui.label(RichText::new(crate::i18n::tr(h)).strong());
                                }
                                ui.end_row();
                                for &(ti, ri) in &prio {
                                    let Some(r) = s.clash.get(ti).and_then(|c| c.results.get(ri)) else { continue };
                                    if ui.link(&r.name).on_hover_text(format!("{} › {}", s.clash[ti].name, r.name)).clicked() {
                                        // the position in the Clash Detective, not in the (filtered) view
                                        focus = Some((r.ti, r.ri));
                                    }
                                    let k = SEVERITY.iter().position(|x| *x == r.severity).unwrap_or(2);
                                    ui.label(RichText::new(crate::i18n::tr(&r.severity)).strong().color(rgb3(SEVERITY_RGB[k])));
                                    ui.label(format!("{:.0} mm", r.distance_mm));
                                    ui.add_sized([230.0, 18.0], egui::Label::new(r.item_a.as_str()).truncate()).on_hover_text(&r.item_a);
                                    ui.add_sized([230.0, 18.0], egui::Label::new(r.item_b.as_str()).truncate()).on_hover_text(&r.item_b);
                                    ui.label(RichText::new(&r.location).weak());
                                    ui.label(if r.assigned.is_empty() { RichText::new(crate::i18n::tr("Unassigned")).weak().italics() } else { RichText::new(&r.assigned) });
                                    ui.end_row();
                                }
                            });
                        });
                        // ---- where the open clashes are, who owns them, which models meet
                        ui.columns(3, |c| {
                            for (i, (title, list)) in [("Open by responsible", s.open_by_assignee()), ("Open by location", s.open_by_location()), ("Open by models", s.open_by_model_pair())].into_iter().enumerate() {
                                let active = match i {
                                    0 => filter.assigned.clone(),
                                    1 => filter.location.clone(),
                                    _ => filter.model.clone(),
                                };
                                let mut hit: Option<String> = None;
                                // a pair of models ("A ↔ B") and "(no location)" are not one value: not clickable
                                let can = |n: &str| match i {
                                    1 => n != "(no location)",
                                    2 => !n.contains('↔'),
                                    _ => true,
                                };
                                card(&mut c[i], title, &mut |ui| {
                                    // "A (internal)" filters by the model A
                                    let shown: Vec<(String, usize)> = list.iter().map(|(n, k)| (if i == 2 { n.trim_end_matches(" (internal)").to_string() } else { n.clone() }, *k)).collect();
                                    hit = bar_list(ui, &shown, 8, &active, &can);
                                });
                                if let Some(v) = hit {
                                    match i {
                                        0 => filter.assigned = v,
                                        1 => filter.location = v,
                                        _ => filter.model = v,
                                    }
                                }
                            }
                        });
                    }
                    // ---- issues
                    card(ui, "Viewpoints & issues", &mut |ui| {
                        let pal = [[230, 70, 60], [240, 150, 40], [70, 130, 230], [60, 175, 90], [150, 150, 150], [140, 90, 200]];
                        let parts: Vec<(String, usize, [u8; 3])> = s.issue_status.iter().enumerate().map(|(i, (n, c))| (n.clone(), *c, pal[i % pal.len()])).collect();
                        ui.label(format!("{} {} · {} {}", s.viewpoints, crate::i18n::tr("viewpoints"), s.issues_open(), crate::i18n::tr("open")));
                        stacked_bar(ui, &parts, ui.available_width().min(600.0));
                        ui.columns(3, |c| {
                            for (i, (title, list)) in [("Status", &s.issue_status), ("Priority", &s.issue_priority), ("Assigned to", &s.issue_assignee)].into_iter().enumerate() {
                                c[i].label(RichText::new(crate::i18n::tr(title)).strong());
                                for (n, k) in list.iter().take(8) {
                                    c[i].label(format!("{}  {k}", if n.is_empty() { "(unassigned)" } else { n }));
                                }
                            }
                        });
                        if ui.link(crate::i18n::tr("Open Viewpoints")).clicked() {
                            goto = Some(Panel::Viewpoints);
                        }
                    });
                    // ---- checks + models
                    card(ui, "Model Checker", &mut |ui| match s.check {
                        Some((r, c, f)) => {
                            let ok = c.saturating_sub(f);
                            ui.label(crate::trf!("{r} rules · {c} checks · {f} failed"));
                            stacked_bar(ui, &[(crate::i18n::tr("Passed").into(), ok, [60, 175, 90]), (crate::i18n::tr("Failed").into(), f, [230, 70, 60])], ui.available_width().min(600.0));
                        }
                        None => {
                            ui.label(RichText::new(crate::i18n::tr("Not run in this session - Analyze › Checker.")).weak());
                        }
                    });
                    card(ui, "Models", &mut |ui| {
                        egui::Grid::new("dash_models").num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                            for h in ["Model", "Format", "Elements", "Triangles", "Points"] {
                                ui.label(RichText::new(crate::i18n::tr(h)).strong());
                            }
                            ui.end_row();
                            for m in &s.models {
                                ui.label(&m.name);
                                ui.label(RichText::new(&m.format).weak());
                                ui.label(crate::dashboard::thousands(m.elements));
                                ui.label(crate::dashboard::thousands(m.triangles));
                                ui.label(if m.points > 0 { crate::dashboard::thousands(m.points) } else { "-".into() });
                                ui.end_row();
                            }
                        });
                    });
                    ui.columns(2, |c| {
                        card(&mut c[0], "Categories", &mut |ui| {
                            let max = s.categories.first().map(|x| x.1).unwrap_or(1).max(1);
                            for (name, n) in &s.categories {
                                ui.horizontal(|ui| {
                                    ui.add_sized([160.0, 16.0], egui::Label::new(name.as_str()).truncate());
                                    stacked_bar(ui, &[(name.clone(), *n, [37, 99, 222]), (String::new(), max - n, [0, 0, 0])].into_iter().filter(|p| !p.0.is_empty() || p.1 == 0).collect::<Vec<_>>(), 140.0 * *n as f32 / max as f32 + 1.0);
                                    ui.label(RichText::new(n.to_string()).weak());
                                });
                            }
                        });
                        card(&mut c[1], "Levels", &mut |ui| {
                            if s.levels.is_empty() {
                                ui.label(RichText::new(crate::i18n::tr("No levels.")).weak());
                            }
                            for (n, z) in &s.levels {
                                ui.label(format!("{n}   {z:+.2} m"));
                            }
                        });
                    });
                    ui.label(RichText::new(crate::trf!("{} sets · {} coordination objects · {} material rules · {} 4D tasks · {} hidden items", s.sets, s.coord_objects, s.materials, s.tasks, s.hidden)).small().weak());
                });
            });
        self.dash_open = open;
        self.dash_view = Some((self.dash_filter.clone(), s));
        if filter != self.dash_filter {
            self.dash_filter = filter;
            self.dash_view = None; // the view of the new filter is made next frame
        }
        if refresh {
            self.dash = Some(self.dashboard_summary());
            self.dash_view = None;
            self.dash_opts = None;
        }
        if let Some(p) = goto {
            self.open_panel(p);
        }
        if start {
            self.dash_open = false; // it would cover the clash
        }
        if let Some((ti, ri)) = focus {
            // the summary may be older than the tests: only jump to a result that still exists
            if self.clash.tests.get(ti).is_some_and(|t| ri < t.results.len()) {
                self.cur_test = ti;
                self.cur_result = Some(ri);
                self.open_panel(Panel::Clash);
                self.apply(Action::FocusClash(ti, ri));
            }
        }
        if let Some(p) = export {
            self.dash = Some(self.dashboard_summary());
            self.dash_view = None;
            self.dash_opts = None;
            self.request_path(p);
        }
    }
}

impl App {
    /// The Dashboard export: first the captures (the clash sheets and the viewpoints with markups), then the file.
    pub(crate) fn dashboard_export(&mut self, pdf: bool, path: String) {
        // the report is made with the Dashboard filter: only the clashes and the viewpoints that pass it get a sheet
        let filter = self.dash_filter.clone();
        let base = self.dashboard_summary();
        let tests: Vec<(Vec<String>, Vec<bool>)> = self
            .clash.tests
            .iter()
            .enumerate()
            .map(|(ti, t)| {
                let rows = base.clash.get(ti);
                (
                    t.results.iter().map(|r| r.group.clone()).collect(),
                    t.results
                        .iter()
                        .enumerate()
                        .map(|(ri, r)| matches!(r.status, ClashStatus::New | ClashStatus::Active | ClashStatus::Reviewed) && rows.and_then(|c| c.results.get(ri)).is_some_and(|row| filter.matches(&t.name, row)))
                        .collect(),
                )
            })
            .collect();
        // images only for the sheets the report template prints (a template without sheets exports at once)
        let template = self.report_template_current();
        let sections = template.enabled();
        use crate::report_template::Section;
        // the usual limits keep an export short; a template may ask for more or for fewer
        let sheets = template.max(Section::ClashSheets);
        let per_test = sheets.map_or(25, |n| n.div_ceil(tests.len().max(1)).max(25));
        let queue = if sections.contains(&crate::report_template::Section::ClashSheets) { crate::dashboard::pick_images(&tests, per_test, sheets.unwrap_or(60)) } else { Vec::new() };
        let views: Vec<usize> = if sections.contains(&crate::report_template::Section::Viewpoints) {
            (0..self.viewpoints.len()).filter(|i| base.views.get(*i).is_some_and(|v| filter.matches_view(v))).take(template.max(Section::Viewpoints).unwrap_or(60)).collect()
        } else {
            Vec::new()
        };
        if (queue.is_empty() && views.is_empty()) || self.loaded_models().next().is_none() {
            return self.dashboard_write(pdf, &path, Vec::new(), Vec::new(), filter);
        }
        self.start_captures(pdf, None, path, queue, views, filter);
    }

    /// The clashes of the current test in Excel, each with its picture: first the captures, then the file.
    pub(crate) fn export_clash_excel(&mut self, rows: crate::app::ClashRows, path: &str) {
        use crate::app::ClashRows;
        let ti = self.cur_test;
        let Some(t) = self.clash.tests.get(ti) else { return };
        let queue: Vec<(usize, usize)> = t
            .results
            .iter()
            .enumerate()
            .filter(|(i, r)| match rows {
                ClashRows::Open => matches!(r.status, ClashStatus::New | ClashStatus::Active | ClashStatus::Reviewed),
                ClashRows::Selected => self.sel_results.contains(i),
                ClashRows::All => true,
            })
            .map(|(i, _)| (ti, i))
            .collect();
        if queue.is_empty() {
            return self.error("No clashes to export - run the test first, or choose All.");
        }
        self.start_captures(false, Some(ti), path.to_string(), queue, Vec::new(), Default::default());
    }

    fn start_captures(&mut self, pdf: bool, clash_xlsx: Option<usize>, path: String, queue: Vec<(usize, usize)>, views: Vec<usize>, filter: crate::dashboard::Filter) {
        // a second job would take the camera of the first one for the user's
        if self.dash_job.is_some() {
            return self.error("Another report is being made - wait for it to finish.");
        }
        let saved_bottom = self.settings.layout.bottom_open;
        if !queue.is_empty() {
            // Clash Detective mode visible during the clash captures (the elements coloured, the rest dimmed)
            self.open_panel(Panel::Clash);
        }
        self.dash_job = Some(crate::dashboard::CaptureJob {
            pdf,
            clash_xlsx,
            path,
            queue,
            idx: 0,
            wait: 0,
            waiting: false,
            stopped: false,
            images: Vec::new(),
            saved_cam: self.cam,
            saved_bottom,
            saved_test: self.cur_test,
            views,
            view_images: Vec::new(),
            saved_section: self.section.clone(),
            saved_hidden: self.hidden.clone(),
            saved_selected: self.selected.clone(),
            saved_vp: self.active_vp,
            saved_clash_view: (self.clash.others, self.clash.auto_zoom, self.settings.clash_ui.animate),
            filter,
        });
    }

    /// Puts ONE clash in front of the camera for its report image, whatever the user's clash
    /// settings are: the other elements dimmed, zoomed in without the fly animation, and a
    /// section box around the clash point so no wall, slab or ceiling can stand in front of it.
    /// (The settings and the section are restored by `dashboard_step` at the end.)
    pub(crate) fn capture_clash_view(&mut self, ti: usize, ri: usize) {
        let Some(r) = self.clash.tests.get(ti).and_then(|t| t.results.get(ri)).cloned() else { return };
        self.clash.others = crate::app::Others::Dim;
        self.clash.auto_zoom = true;
        self.settings.clash_ui.animate = false;
        // a viewpoint saved on the result would win over the zoom and may look elsewhere
        if let Some(res) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(ri)) {
            let saved_view = res.view.take();
            self.apply(Action::FocusClashes(ti, vec![ri]));
            if let Some(res) = self.clash.tests.get_mut(ti).and_then(|t| t.results.get_mut(ri)) {
                res.view = saved_view;
            }
        }
        // a close-up of the clash zone: long beams / ducts would otherwise push the camera
        // back to the whole building and the clash would be a few pixels in the report.
        // Camera on the point ±half, section box a little larger so the elements keep context.
        let p = Vec3::from(r.point);
        let bb = self.ids_aabb(&[r.a, r.b]);
        let half = if bb.is_valid() { (bb.size().min_element().max(bb.size().length() * 0.15)).clamp(0.75, 2.0) } else { 1.2 };
        self.cam_anim = None;
        self.cam.fit(&crate::model::Aabb { min: p - Vec3::splat(half), max: p + Vec3::splat(half) });
        self.section.enabled = true;
        self.section.mode = crate::app::SectionMode::Box;
        self.section.bmin = (p - Vec3::splat(half * 1.6)).to_array();
        self.section.bmax = (p + Vec3::splat(half * 1.6)).to_array();
        // headroom / egress: the whole zone, seen from above for egress (without the ceiling)
        if let Some((a, b)) = r.zone.as_ref().map(|z| z.bounds()) {
            let (a, b) = (a.min(p), b.max(p));
            let egress = self.clash.tests[ti].special.is_some_and(|s| s.0 == crate::egress::Check::Egress);
            // under a long duct: the part near the point, else the image shows a thin line
            let (a, b) = if egress { (a, b) } else { (a.max(p - 4.0), b.min(p + 4.0)) };
            if egress {
                self.cam.pitch = -1.0;
            }
            self.cam.fit(&crate::model::Aabb { min: a - 0.5, max: b + 0.5 });
            self.section.bmin = (a - 1.0).to_array();
            self.section.bmax = (b + if egress { Vec3::new(1.0, 1.0, 1.5) } else { Vec3::ONE }).to_array();
        }
        self.colors_dirty = true;
    }

    /// One step per frame: shows the next clash / viewpoint, waits 3 frames (the colours), asks for the capture.
    pub(super) fn dashboard_step(&mut self, ctx: &egui::Context) {
        let Some(j) = self.dash_job.as_mut() else { return };
        ctx.request_repaint();
        let n = j.queue.len() + j.views.len();
        egui::Area::new(egui::Id::unique("capture_progress")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0]).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(j.idx as f32 / n.max(1) as f32).desired_width(200.0));
                    ui.label(crate::trf!("Images for the report: {} / {n}", j.idx));
                    if ui.button(crate::i18n::tr("Stop")).on_hover_text(crate::i18n::tr("Writes the report now; the rest of the rows have no image")).clicked() {
                        j.idx = n;
                        j.waiting = false;
                        j.stopped = true;
                    }
                });
            });
        });
        if std::mem::take(&mut j.stopped) {
            // a capture on its way would arrive after the job: forget it
            self.pending_capture = None;
        }
        let Some(j) = self.dash_job.as_mut() else { return };
        if j.waiting {
            return;
        }
        let total = j.queue.len() + j.views.len();
        if j.idx >= total {
            let Some(j) = self.dash_job.take() else { return };
            self.cam = j.saved_cam;
            self.cam_anim = None;
            self.section = j.saved_section;
            self.hidden = j.saved_hidden;
            self.selected = j.saved_selected;
            self.active_vp = j.saved_vp;
            self.settings.layout.bottom_open = j.saved_bottom;
            self.cur_test = j.saved_test;
            (self.clash.others, self.clash.auto_zoom, self.settings.clash_ui.animate) = j.saved_clash_view;
            self.clash.focus = None;
            self.colors_dirty = true;
            match j.clash_xlsx {
                Some(ti) => self.clash_excel_write(ti, &j.path, &j.queue, j.images),
                None => self.dashboard_write(j.pdf, &j.path, j.images, j.view_images, j.filter),
            }
            return;
        }
        if j.wait == 0 {
            j.wait = 3;
            if j.idx < j.queue.len() {
                let (ti, ri) = j.queue[j.idx];
                self.cur_test = ti;
                self.capture_clash_view(ti, ri);
            } else {
                let vi = j.views[j.idx - j.queue.len()];
                // the viewpoints without clash mode (bottom area lowered), with their camera / section / hidden items
                self.settings.layout.bottom_open = false;
                self.clash.focus = None;
                self.restore_viewpoint(vi);
            }
            if let Some((_, to, _)) = self.cam_anim.take() {
                self.cam = to;
            }
            return;
        }
        j.wait -= 1;
        if j.wait == 0 {
            j.waiting = true;
            self.pending_capture = Some((1280, 720, false));
        }
    }

    /// The capture requested by the export (called from render_step); returns true if it was its own.
    pub(crate) fn dashboard_capture_done(&mut self, r: &Result<crate::video::Frame, String>) -> bool {
        let Some(j) = self.dash_job.as_ref() else { return false };
        if !j.waiting {
            return false;
        }
        let view = j.idx.checked_sub(j.queue.len()).and_then(|k| j.views.get(k).copied());
        let reds = view.and_then(|vi| self.viewpoints.get(vi)).map(|v| v.redlines.clone()).unwrap_or_default();
        // the clash point, projected into the image (red circle + cross), so you can see exactly where it is
        let mark = match (view, r) {
            (None, Ok(f)) => {
                let (ti, ri) = j.queue[j.idx];
                self.clash.tests.get(ti).and_then(|t| t.results.get(ri)).and_then(|cr| {
                    let vp = self.frame_params(f.w as f32 / f.h.max(1) as f32).view_proj;
                    let c = vp * Vec3::from(cr.point).extend(1.0);
                    (c.w > 1e-6).then(|| [(c.x / c.w * 0.5 + 0.5) * f.w as f32, (0.5 - c.y / c.w * 0.5) * f.h as f32])
                })
            }
            _ => None,
        };
        let Some(j) = self.dash_job.as_mut() else { return false };
        if let Ok(f) = r {
            let mut f = crate::video::Frame { w: f.w, h: f.h, rgba: f.rgba.clone() };
            if !reds.is_empty() {
                f.draw_redlines(&reds);
            }
            if let Some([x, y]) = mark {
                let rad = f.h as f32 * 0.045;
                let red = [230, 40, 40, 255];
                let n = 40;
                for k in 0..n {
                    let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
                    f.draw_line([x + rad * a0.cos(), y + rad * a0.sin()], [x + rad * a1.cos(), y + rad * a1.sin()], 4.0, red);
                }
                for (dx, dy) in [(1.0, 0.0), (0.0, 1.0)] {
                    f.draw_line([x - dx * rad * 0.45, y - dy * rad * 0.45], [x + dx * rad * 0.45, y + dy * rad * 0.45], 2.5, red);
                }
            }
            // small in a table: 640 x 360, shown at half size
            let f = if j.clash_xlsx.is_some() { f.downscale(2) } else { f };
            let rgb = f.rgb();
            let mut jpg = Vec::new();
            if jpeg_encoder::Encoder::new(&mut jpg, 82).encode(&rgb, f.w as u16, f.h as u16, jpeg_encoder::ColorType::Rgb).is_ok() {
                match view {
                    Some(vi) => j.view_images.push((vi, (jpg, f.w, f.h))),
                    None => j.images.push((j.queue[j.idx], (jpg, f.w, f.h))),
                }
            }
        }
        j.idx += 1;
        j.waiting = false;
        j.wait = 0;
        true
    }

    /// One row per clash with its picture, and a summary sheet: how many of every status and severity.
    fn clash_excel_write(&mut self, ti: usize, path: &str, rows: &[(usize, usize)], images: Vec<((usize, usize), Jpeg)>) {
        use crate::qto::{Cell, CellImage, Sheet};
        let Some(t) = self.clash.tests.get(ti) else { return };
        let grids = self.scene_grids();
        let headers = ["#", "Image", "Clash", "Status", "Severity", "Distance (mm)", "Item A", "Type A", "Model A", "GUID A", "Item B", "Type B", "Model B", "GUID B", "Level", "Location", "X (m)", "Y (m)", "Z (m)", "Group", "Assigned to", "Comment", "Found"];
        let widths = [5.0, 47.0, 14.0, 12.0, 11.0, 14.0, 30.0, 18.0, 24.0, 26.0, 30.0, 18.0, 24.0, 26.0, 16.0, 18.0, 12.0, 12.0, 12.0, 22.0, 18.0, 36.0, 18.0];
        let mut table = Vec::new();
        let mut pics = Vec::new();
        let mut images: std::collections::HashMap<(usize, usize), Jpeg> = images.into_iter().collect();
        let mut counts: std::collections::HashMap<(&str, &str), usize> = Default::default();
        for key in rows {
            let Some(r) = t.results.get(key.1) else { continue };
            let side = |id: ElemId, scan: bool| -> Vec<Cell> {
                let v = match self.elem(id) {
                    _ if scan => ["Point cloud (scan)".into(), String::new(), String::new(), String::new()],
                    Some((m, e)) => [e.name.clone(), e.ifc_type.clone(), m.name.clone(), e.guid.clone()],
                    None => Default::default(),
                };
                v.into_iter().map(Cell::S).collect()
            };
            let sev = t.severity(r.dist).label();
            *counts.entry((r.status.label(), sev)).or_default() += 1;
            if let Some((jpg, w, h)) = images.remove(key) {
                pics.push(CellImage { row: table.len(), col: 1, jpg, w: w / 2, h: h / 2 });
            }
            let p = self.world(Vec3::from(r.point)).to_array();
            let mut row = vec![Cell::N(table.len() as f64 + 1.0), Cell::Empty, Cell::S(r.name.clone()), Cell::S(r.status.label().into()), Cell::S(sev.into()), Cell::N((r.dist as f64 * 1000.0).round())];
            row.extend(side(r.a, false));
            row.extend(side(r.b, r.b_is_scan));
            row.push(Cell::S(self.clash_level_name(r)));
            row.push(Cell::S(crate::app::grid_location_in(&grids, Vec3::from(r.point))));
            row.extend(p.iter().map(|v| Cell::N((v * 1000.0).round() / 1000.0)));
            row.extend([&r.group, &r.assigned, &r.comment, &r.found].map(|s| Cell::S(s.clone())));
            table.push(row);
        }
        let n = table.len();
        let sevs = crate::app::Severity::ALL;
        let labels: Vec<&str> = ClashStatus::ALL.iter().map(|s| s.label()).collect();
        let sum_rows: Vec<Vec<Cell>> = labels
            .iter()
            .map(|l| (*l, vec![*l]))
            .chain([("Total", labels.clone())])
            .map(|(name, of)| {
                let k: Vec<usize> = sevs.iter().map(|sv| of.iter().filter_map(|st| counts.get(&(*st, sv.label()))).sum()).collect();
                let mut row = vec![Cell::S(name.into())];
                row.extend(k.iter().map(|v| Cell::N(*v as f64)));
                row.push(Cell::N(k.iter().sum::<usize>() as f64));
                row
            })
            .collect();
        let mut sh: Vec<String> = vec!["Status".into()];
        sh.extend(sevs.iter().map(|s| s.label().to_string()));
        sh.push("Total".into());
        let title = format!("{} - {} clashes - {} {} mm - {}", t.name, n, t.ty.label(), t.tol_mm, crate::app::now_string());
        let sheets = [
            Sheet { name: "Clashes".into(), title: title.clone(), headers: headers.map(String::from).to_vec(), widths: widths.to_vec(), rows: table, total_from: None },
            Sheet { name: "Summary".into(), title, headers: sh, widths: vec![18.0, 14.0, 14.0, 14.0, 14.0], rows: sum_rows, total_from: None },
        ];
        let out = if path.to_ascii_lowercase().ends_with(".xlsx") { path.to_string() } else { format!("{path}.xlsx") };
        let coord = self.coord_rows();
        let mut sheets = Vec::from(sheets);
        if !coord.is_empty() {
            let widths = vec![36.0, 20.0, 12.0, 24.0, 22.0, 30.0];
            let rows = coord.into_iter().map(|r| r.into_iter().map(Cell::S).collect()).collect();
            sheets.push(Sheet { name: "Coordination objects".into(), title: "Coordination objects".into(), headers: crate::dashboard::COORD_HEAD.map(String::from).to_vec(), widths, rows, total_from: None });
        }
        let np = pics.len();
        let written = std::fs::write(&out, crate::qto::xlsx_with_images(&sheets, &[pics]));
        if crate::app::test_hook("clash-excel") {
            eprintln!("clash excel test: {out} ({n} clashes, {np} images) - {written:?}");
            std::process::exit(if written.is_ok() { 0 } else { 1 });
        }
        match written {
            Ok(()) => {
                self.toast(format!("Clashes exported: {} ({n} clashes, {np} images)", crate::file_name(&out)));
                crate::formats::open_with_system(std::path::Path::new(&out));
            }
            Err(e) => self.error(format!("Cannot write {out}: {e} - is the file open in Excel?")),
        }
    }

    /// The coordination objects shown in the model, for the reports: the columns of `COORD_HEAD`.
    pub(crate) fn coord_rows(&self) -> Vec<Vec<String>> {
        self.coord_objects
            .iter()
            .filter(|o| o.visible)
            .map(|o| {
                let s = o.size() * 1000.0;
                vec![o.name.clone(), o.kind.label().into(), o.status.clone(), format!("{:.0} x {:.0} x {:.0} mm", s.x, s.y, s.z), self.grid_location(o.center()), o.host.clone()]
            })
            .collect()
    }

    fn dashboard_write(&mut self, pdf: bool, path: &str, images: Vec<((usize, usize), Jpeg)>, view_images: Vec<(usize, Jpeg)>, filter: crate::dashboard::Filter) {
        let ext = if pdf { ".pdf" } else { ".docx" };
        let mut out = path.to_string();
        if !out.to_ascii_lowercase().ends_with(ext) {
            out.push_str(ext);
        }
        let mut s = self.dashboard_summary();
        let (n, nv) = (images.len(), view_images.len());
        // test hook (tools\test-dashboard.ps1): the raw clash captures next to the report, then exit
        let test_dump = crate::app::test_hook("dashboard-export") && std::env::var("MANAGEBIM_TEST_DASH_OUT").is_ok();
        if test_dump {
            let dir = std::path::Path::new(path).with_extension("images");
            let _ = std::fs::create_dir_all(&dir);
            for ((ti, ri), (jpg, _, _)) in &images {
                let _ = std::fs::write(dir.join(format!("clash_t{ti}_r{ri}.jpg")), jpg);
            }
        }
        for ((ti, ri), img) in images {
            if let Some(r) = s.clash.get_mut(ti).and_then(|c| c.results.get_mut(ri)) {
                r.image = Some(img);
            }
        }
        for (vi, img) in view_images {
            if let Some(v) = s.views.get_mut(vi) {
                v.image = Some(img);
            }
        }
        // the captures are attached to their clashes of the FULL summary (by position in the Clash Detective); only then
        // the filter narrows it: every row that stays has its own picture
        self.dash = Some(s.clone());
        self.dash_view = None;
        self.dash_opts = None;
        let s = s.filtered(&filter);
        let tpl = self.report_template_current();
        let bytes = if pdf { crate::dashboard::pdf_with(&s, &tpl) } else { crate::dashboard::docx_with(&s, &tpl) };
        let written = std::fs::write(&out, bytes);
        if test_dump {
            eprintln!("dashboard test: {} ({n} clash images) - {:?}", out, written);
            std::process::exit(if written.is_ok() { 0 } else { 1 });
        }
        match written {
            Ok(()) => {
                self.toast(format!("Dashboard exported: {} ({n} clash sheets, {nv} viewpoints with markups)", crate::file_name(&out)));
                crate::formats::open_with_system(std::path::Path::new(&out));
            }
            Err(e) => self.error(format!("Cannot write {out}: {e}")),
        }
    }
}

impl App {
    /// tests: MANAGEBIM_TEST_DASH_FILTER="status=New,Active;severity=Critical;assigned=MEP;text=duct" sets the Dashboard filter
    pub(crate) fn apply_test_dash_filter(&mut self) {
        let Ok(spec) = std::env::var("MANAGEBIM_TEST_DASH_FILTER") else { return };
        let list = |v: &str| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>();
        for kv in spec.split(';') {
            match kv.split_once('=') {
                Some(("status", v)) => self.dash_filter.statuses = list(v),
                Some(("severity", v)) => self.dash_filter.severities = list(v),
                Some(("assigned", v)) => self.dash_filter.assigned = v.trim().to_string(),
                Some(("location", v)) => self.dash_filter.location = v.trim().to_string(),
                Some(("model", v)) => self.dash_filter.model = v.trim().to_string(),
                Some(("text", v)) => self.dash_filter.text = v.trim().to_string(),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::kpi_columns;

    #[test]
    fn the_indicator_rows_are_filled() {
        // 11 indicators: 6 + 5, not 5 + 5 + 1; on a narrower window 4 + 4 + 3
        assert_eq!(kpi_columns(1035.0, 11), 6);
        assert_eq!(kpi_columns(860.0, 11), 4);
        // never fewer than 3 or more than 9 columns
        assert_eq!(kpi_columns(200.0, 11), 3);
        assert_eq!(kpi_columns(4000.0, 9), 9);
    }
}
