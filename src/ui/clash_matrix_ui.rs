//! The window of the clash matrix: the results of each pair, and the rules (type, tolerance) of each pair.
use super::*;
use crate::clash_matrix::{test_matrix, Counts, Rule, TestMatrix, MAX_TOL_MM};
use crate::i18n::tr;
use std::collections::BTreeMap;

/// What was pressed in the window; done after it is drawn.
enum Do {
    Open(usize),
    Run(Vec<usize>),
    /// a pair without a test: create it and run it
    Try(Selector, Selector),
    Create(Vec<(Selector, Selector, Vec<Rule>)>),
    Rule(usize, Rule),
    UpdateAll,
    File(Purpose),
}

const VIEWS: [&str; 9] = [
    "Open (New + Active)",
    "Critical (open)",
    "Total",
    "New",
    "Active",
    "Reviewed",
    "Approved",
    "Resolved",
    "Open / total",
];

/// The width of the text in a cell of the results.
const CELL: f32 = 124.0;

fn value(view: usize, k: &Counts) -> usize {
    match view {
        1 => k.critical,
        2 => k.total(),
        3..=7 => k.status[view - 3],
        _ => k.open(),
    }
}

/// The type and the tolerance; true = changed.
fn edit_rule(ui: &mut egui::Ui, rule: &mut Rule) -> bool {
    let before = *rule;
    ui.horizontal(|ui| {
        for t in [ClashType::Hard, ClashType::Clearance, ClashType::Duplicates] {
            ui.selectable_value(&mut rule.0, t, tr(t.label()));
        }
        ui.add(
            egui::DragValue::new(&mut rule.1)
                .range(0.0..=MAX_TOL_MM)
                .speed(1.0)
                .suffix(" mm"),
        );
    });
    *rule != before
}

fn rule_shown(r: Rule) -> String {
    format!("{} {}", tr(r.0.label()), r.1)
}

/// The name on a row or column, without its kind ("Discipline: "): the hover has it all.
fn short(s: &Selector) -> String {
    let all = s.shown();
    all.split_once(": ")
        .map_or(all.clone(), |x| x.1.to_string())
}

fn header(ui: &mut egui::Ui, s: &Selector) {
    ui.label(RichText::new(short(s)).strong().small())
        .on_hover_text(s.shown());
}

impl App {
    pub(super) fn clash_matrix_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let m = test_matrix(&self.clash.tests);
        let mut act: Option<Do> = None;
        egui::Window::new(tr("Clash Matrix"))
            .open(&mut open)
            .default_width(760.0)
            .default_height(560.0)
            .show(ctx, |ui| {
                self.matrix_results(ui, &m, &mut act);
                ui.separator();
                let fresh = self
                    .clash
                    .tests
                    .iter()
                    .all(|t| t.results.is_empty() && t.last_run.is_empty());
                egui::CollapsingHeader::new(RichText::new(tr("Rules for each pair")).strong())
                    .default_open(fresh)
                    .show(ui, |ui| self.matrix_rules(ui, &mut act));
            });
        self.show_clash_matrix = open;
        match act {
            None => {}
            Some(Do::Open(i)) => {
                self.cur_test = i;
                self.cur_result = None;
                self.sel_results.clear();
                self.clash.subtab = 0;
                self.open_panel(crate::layout::Panel::Clash);
            }
            Some(Do::Run(ix)) => self.clash_run_tests(ix),
            Some(Do::Try(a, b)) => {
                self.apply_matrix_rules(&[(a, b, vec![usual_rule(ctx)])]);
                self.clash_run_tests(vec![self.clash.tests.len() - 1]);
            }
            Some(Do::Create(pairs)) => {
                let (n, _) = self.apply_matrix_rules(&pairs);
                self.toast(format!(
                    "{n} clash tests created - press Update All to run them."
                ));
            }
            Some(Do::Rule(i, (ty, tol))) => {
                if let Some(t) = self.clash.tests.get_mut(i) {
                    (t.ty, t.tol_mm) = (ty, tol);
                }
            }
            Some(Do::UpdateAll) => self.clash_update_all(),
            Some(Do::File(p)) => self.request_path(p),
        }
    }

    fn matrix_results(&self, ui: &mut egui::Ui, m: &TestMatrix, act: &mut Option<Do>) {
        let vid = egui::Id::unique("cm_view");
        let mut view: usize = ui.data(|d| d.get_temp(vid)).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(tr("Show"));
            egui::ComboBox::from_id_salt("cm_v")
                .selected_text(tr(VIEWS[view]))
                .show_ui(ui, |ui| {
                    for (i, v) in VIEWS.iter().enumerate() {
                        ui.selectable_value(&mut view, i, tr(v));
                    }
                });
            ui.label(
                RichText::new(tr("Click a cell to open its test, right-click for more. + = the pair has no test: a click creates it and runs it."))
                    .weak()
                    .small(),
            );
        });
        ui.data_mut(|d| d.insert_temp(vid, view));
        ui.add_space(4.0);
        if m.cells.is_empty() {
            ui.label(RichText::new(tr("No clash tests yet.")).weak());
            return;
        }
        let per_test: Vec<Counts> = self.clash.tests.iter().map(Counts::of).collect();
        let n = m.names.len();
        let heat = |k: &Counts| if view == 1 { k.critical } else { k.open() };
        let max = (0..n)
            .flat_map(|r| (r..n).map(move |c| (r, c)))
            .filter_map(|(r, c)| m.counts(&per_test, r, c))
            .map(|k| heat(&k))
            .max()
            .unwrap_or(0)
            .max(1) as f32;
        let shown = |k: &Counts| {
            if view == 8 {
                format!("{} / {}", k.open(), k.total())
            } else {
                value(view, k).to_string()
            }
        };
        let loaded = self.loaded_models().next().is_some();
        egui::ScrollArea::both()
            .id_salt("cm_scroll")
            .max_height(320.0)
            .show(ui, |ui| {
                egui::Grid::new("cm_grid")
                    .spacing([4.0, 4.0])
                    .show(ui, |ui| {
                        ui.label("");
                        for c in &m.names {
                            header(ui, c);
                        }
                        ui.label(RichText::new(tr("Total")).strong().small());
                        ui.end_row();
                        let mut cols = vec![Counts::default(); n];
                        let mut all = Counts::default();
                        for r in 0..n {
                            header(ui, &m.names[r]);
                            let mut row = Counts::default();
                            for c in 0..n {
                                if c < r {
                                    // the same pair as above the diagonal
                                    ui.label("");
                                    continue;
                                }
                                let Some(k) = m.counts(&per_test, r, c) else {
                                    let b = egui::Button::new(RichText::new("+").weak())
                                        .fill(Color32::from_white_alpha(6))
                                        .corner_radius(4.0)
                                        .min_size(egui::vec2(CELL + 16.0, 24.0));
                                    let tip = || {
                                        format!(
                                            "{} × {}\n{}",
                                            m.names[r].shown(),
                                            m.names[c].shown(),
                                            crate::trf!(
                                                "Not tested. Click: a new test, {}, and run it",
                                                rule_shown(usual_rule(ui.ctx()))
                                            )
                                        )
                                    };
                                    let tip = tip();
                                    if ui.add_enabled(loaded, b).on_hover_text(tip).clicked() {
                                        *act =
                                            Some(Do::Try(m.names[r].clone(), m.names[c].clone()));
                                    }
                                    continue;
                                };
                                row.add(&k);
                                cols[c].add(&k);
                                all.add(&k);
                                let t = heat(&k) as f32 / max;
                                self.matrix_cell(ui, m, (r, c), &shown(&k), t, act);
                            }
                            ui.label(RichText::new(shown(&row)).strong());
                            ui.end_row();
                        }
                        ui.label(RichText::new(tr("Total")).strong().small());
                        for k in cols.iter().chain([&all]) {
                            ui.label(RichText::new(shown(k)).strong());
                        }
                        ui.end_row();
                    });
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let excel = ui.button(tr("📊 Export Excel")).on_hover_text(tr(
                "The matrix with the tests of each cell, one sheet per status, and the list of tests",
            ));
            if excel.clicked() {
                *act = Some(Do::File(Purpose::ExportClashMatrix));
            }
            let run = egui::Button::new(tr("⟳ Update All"));
            if ui
                .add_enabled(self.clash.job.is_none() && loaded, run)
                .clicked()
            {
                *act = Some(Do::UpdateAll);
            }
        });
    }

    /// A pair with tests; `heat` = 0..1, how bad it is against the worst pair.
    fn matrix_cell(
        &self,
        ui: &mut egui::Ui,
        m: &TestMatrix,
        (r, c): (usize, usize),
        big: &str,
        heat: f32,
        act: &mut Option<Do>,
    ) {
        use crate::clash_io::{test_state, TestState};
        let ix = &m.cells[&(r, c)];
        let tests = &self.clash.tests;
        let state = |s: TestState| ix.iter().any(|&i| test_state(&tests[i]) == s);
        let run = !state(TestState::New);
        let fill = if !run {
            Color32::from_rgba_unmultiplied(120, 120, 140, 50)
        } else if heat == 0.0 {
            Color32::from_rgba_unmultiplied(70, 180, 100, 90)
        } else {
            let (g, a) = ((170.0 - 120.0 * heat) as u8, (90.0 + 110.0 * heat) as u8);
            Color32::from_rgba_unmultiplied(230, g, 60, a)
        };
        let resp = egui::Frame::new()
            .fill(fill)
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.set_width(CELL);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if run { big } else { tr("not run") }).strong());
                        if state(TestState::Old) {
                            ui.label(RichText::new(tr("Old")).small().italics());
                        }
                    });
                    for &i in ix {
                        ui.label(RichText::new(&tests[i].name).small());
                    }
                });
            })
            .response
            .interact(Sense::click());
        let pair = format!("{} × {}", m.names[r].shown(), m.names[c].shown());
        let several = ix.len() > 1;
        if resp.clicked() && !several {
            *act = Some(Do::Open(ix[0]));
        }
        let toggle = resp.secondary_clicked() || (resp.clicked() && several);
        egui::Popup::menu(&resp)
            .open_memory(toggle.then_some(egui::SetOpenCommand::Toggle))
            .show(|ui| {
                ui.label(RichText::new(&pair).strong().small());
                for &i in ix {
                    let t = &tests[i];
                    let text = format!("{}  ({} mm)", t.name, rule_shown((t.ty, t.tol_mm)));
                    if ui.button(text).clicked() {
                        *act = Some(Do::Open(i));
                    }
                }
                ui.separator();
                if ui.button(tr("▶ Run this pair")).clicked() {
                    *act = Some(Do::Run(ix.clone()));
                }
            });
        resp.on_hover_ui(|ui| {
            ui.label(&pair);
            for &i in ix {
                let t = &tests[i];
                let q = crate::clash_io::status_counts(t);
                let last = if t.last_run.is_empty() {
                    tr("never")
                } else {
                    &t.last_run
                };
                ui.label("");
                ui.label(crate::trf!("{} ({}, {} mm)\nNew {}  Active {}  Reviewed {}  Approved {}  Resolved {}  -  total {}\nLast run: {}", t.name, tr(t.ty.label()), t.tol_mm, q[0], q[1], q[2], q[3], q[4], t.results.len(), last));
            }
        });
    }

    /// The rules: a click ticks a pair with the usual rule, a right-click changes only that pair.
    fn matrix_rules(&self, ui: &mut egui::Ui, act: &mut Option<Do>) {
        let mut usual = usual_rule(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(tr("New pairs:"));
            if edit_rule(ui, &mut usual) {
                ui.data_mut(|d| d.insert_temp(usual_id(), usual));
            }
        });
        ui.horizontal(|ui| {
            let b = ui.button(tr("📥 Import rules (Excel)…")).on_hover_text(tr("The matrix of the BIM execution plan, on the first sheet: names of sets, disciplines or models on the first row and in the first column; in cells 10, Hard 10, Clearance 50 or x. An empty cell = not tested. Tests are created or changed, never deleted."));
            if b.clicked() {
                *act = Some(Do::File(Purpose::ImportClashRules));
            }
            let b = ui
                .button(tr("📤 Export rules (Excel)…"))
                .on_hover_text(tr("Edit in Excel and import back"));
            if b.clicked() {
                *act = Some(Do::File(Purpose::ExportClashRules));
            }
        });
        ui.label(
            RichText::new(tr("Click the pairs that must be tested; right-click a pair to give it another type or tolerance. ✔ = the pair has a test, a click changes its rule."))
                .weak()
                .small(),
        );
        let names = self.matrix_selectors();
        let labels: Vec<String> = names.iter().map(|s| s.label()).collect();
        let mut have: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (i, t) in self.clash.tests.iter().enumerate() {
            let at = |s: &Selector| names.iter().position(|x| x == s);
            if let (None, Some(a), Some(b)) = (&t.special, at(&t.a), at(&t.b)) {
                have.entry((a.min(b), a.max(b))).or_default().push(i);
            }
        }
        // by names, so that a new set or model does not move the ticks
        type Picked = BTreeMap<(String, String), Rule>;
        let pid = egui::Id::unique("cm_pick");
        let mut picked: Picked = ui.data(|d| d.get_temp(pid)).unwrap_or_default();
        picked.retain(|(a, b), _| labels.contains(a) && labels.contains(b));
        let size = egui::vec2(96.0, 20.0);
        egui::ScrollArea::both()
            .id_salt("cm_sets")
            .max_height(260.0)
            .show(ui, |ui| {
                egui::Grid::new("cm_sets_grid")
                    .spacing([4.0, 2.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("");
                        for b in &names {
                            header(ui, b);
                        }
                        ui.end_row();
                        for r in 0..names.len() {
                            header(ui, &names[r]);
                            for c in 0..names.len() {
                                if c < r {
                                    ui.label("");
                                    continue;
                                }
                                let tip = || format!("{} × {}", names[r].shown(), names[c].shown());
                                if let Some(ix) = have.get(&(r, c)) {
                                    let text: Vec<String> = ix
                                        .iter()
                                        .map(|&i| &self.clash.tests[i])
                                        .map(|t| rule_shown((t.ty, t.tol_mm)))
                                        .collect();
                                    let text = RichText::new(format!("✔ {}", text.join(", ")))
                                        .small()
                                        .color(crate::theme::status_ok());
                                    let resp =
                                        ui.add(egui::Button::new(text).frame(false).min_size(size));
                                    egui::Popup::menu(&resp)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show(|ui| {
                                            for &i in ix {
                                                let t = &self.clash.tests[i];
                                                let mut rule = (t.ty, t.tol_mm);
                                                ui.label(RichText::new(&t.name).strong().small());
                                                if edit_rule(ui, &mut rule) {
                                                    *act = Some(Do::Rule(i, rule));
                                                }
                                            }
                                        });
                                    resp.on_hover_text(tip());
                                    continue;
                                }
                                let key = (labels[r].clone(), labels[c].clone());
                                let text = picked.get(&key).map(|k| rule_shown(*k));
                                let b = egui::Button::new(
                                    RichText::new(text.as_deref().unwrap_or("·")).small(),
                                )
                                .selected(text.is_some())
                                .min_size(size);
                                let resp = ui.add(b);
                                if resp.clicked() && picked.remove(&key).is_none() {
                                    picked.insert(key.clone(), usual);
                                }
                                egui::Popup::context_menu(&resp)
                                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                                    .show(|ui| {
                                        ui.label(RichText::new(tip()).strong().small());
                                        let mut rule = picked.get(&key).copied().unwrap_or(usual);
                                        if edit_rule(ui, &mut rule) {
                                            picked.insert(key, rule);
                                        }
                                    });
                                resp.on_hover_text(tip());
                            }
                            ui.end_row();
                        }
                    });
            });
        let create = egui::Button::new(crate::trf!("➕ Create {} tests", picked.len()));
        if ui.add_enabled(!picked.is_empty(), create).clicked() {
            let sel = |l: &String| {
                let i = labels.iter().position(|x| x == l);
                names[i.unwrap_or(0)].clone()
            };
            let pairs = std::mem::take(&mut picked);
            *act = Some(Do::Create(
                pairs
                    .iter()
                    .map(|((a, b), rule)| (sel(a), sel(b), vec![*rule]))
                    .collect(),
            ));
        }
        ui.data_mut(|d| d.insert_temp(pid, picked));
    }
}

fn usual_id() -> egui::Id {
    egui::Id::unique("cm_ty")
}

/// The type and the tolerance of the new pairs.
fn usual_rule(ctx: &egui::Context) -> Rule {
    ctx.data(|d| d.get_temp(usual_id()))
        .unwrap_or((ClashType::Hard, 10.0))
}
