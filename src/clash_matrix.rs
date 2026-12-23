//! The clash matrix: every pair of selections once, with its tests, their states and their rules (type and
//! tolerance). The rules go out to Excel and come back from it, also from the matrix of a BIM execution plan.
use crate::app::*;
use crate::clash::{ClashStatus, ClashType};
use crate::clash_io::{selector_from_label, status_counts, test_state};
use std::collections::HashMap;

/// The matrix by tests: the same names on rows and columns. A pair is one cell whatever the order of its
/// selections, so only the cells on and above the diagonal (row <= column) are used.
pub struct TestMatrix {
    pub names: Vec<Selector>,
    /// (row, column), row <= column -> the test indices
    pub cells: HashMap<(usize, usize), Vec<usize>>,
}

/// The counts of a cell (the sum of its tests).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Counts {
    /// [New, Active, Reviewed, Approved, Resolved]
    pub status: [usize; 5],
    /// the open ones (New + Active) with the severity Critical
    pub critical: usize,
}

impl Counts {
    pub fn of(t: &ClashTest) -> Counts {
        let open = |s| matches!(s, ClashStatus::New | ClashStatus::Active);
        Counts {
            status: status_counts(t),
            critical: t
                .results
                .iter()
                .filter(|r| open(r.status) && t.severity(r.dist) == Severity::Critical)
                .count(),
        }
    }
    pub fn open(&self) -> usize {
        self.status[0] + self.status[1]
    }
    pub fn total(&self) -> usize {
        self.status.iter().sum()
    }
    pub fn add(&mut self, o: &Counts) {
        for (a, b) in self.status.iter_mut().zip(o.status) {
            *a += b;
        }
        self.critical += o.critical;
    }
}

impl TestMatrix {
    /// The counts of a cell; `per_test` = `Counts::of` of every test. None = the pair has no test.
    pub fn counts(&self, per_test: &[Counts], r: usize, c: usize) -> Option<Counts> {
        let mut sum = Counts::default();
        for k in self
            .cells
            .get(&(r, c))?
            .iter()
            .filter_map(|&i| per_test.get(i))
        {
            sum.add(k);
        }
        Some(sum)
    }
}

/// The special tests (headroom, egress) have no pair of selections: they are not in the matrix.
pub fn test_matrix(tests: &[ClashTest]) -> TestMatrix {
    let mut names: Vec<Selector> = Vec::new();
    let mut cells: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (i, t) in tests
        .iter()
        .enumerate()
        .filter(|(_, t)| t.special.is_none())
    {
        let mut at = |s: &Selector| {
            names.iter().position(|x| x == s).unwrap_or_else(|| {
                names.push(s.clone());
                names.len() - 1
            })
        };
        let (a, b) = (at(&t.a), at(&t.b));
        cells.entry((a.min(b), a.max(b))).or_default().push(i);
    }
    TestMatrix { names, cells }
}

/// The test is of this pair, in either order.
pub fn is_pair(t: &ClashTest, a: &Selector, b: &Selector) -> bool {
    t.special.is_none() && ((&t.a, &t.b) == (a, b) || (&t.a, &t.b) == (b, a))
}

// ------------------------------------------------------------------ the rules

/// What a pair is tested for: the type and the tolerance (mm).
pub type Rule = (ClashType, f32);

pub const MAX_TOL_MM: f32 = 5000.0;

/// "Hard 10", "Clearance 50", "Duplicates 1"
pub fn rule_text((ty, tol): Rule) -> String {
    format!("{} {}", ty.label(), tol)
}

fn plain(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ă' | 'â' => 'a',
            'î' => 'i',
            'ș' | 'ş' => 's',
            'ț' | 'ţ' => 't',
            c => c,
        })
        .collect()
}

/// One rule: a number (mm, or with its unit), a type, both ("Clearance 50 mm"), or a mark (x, yes) = `usual`.
fn parse_rule(s: &str, usual: Rule) -> Option<Rule> {
    let s = plain(s).replace(',', ".");
    if ["x", "✔", "✓", "yes", "y", "da"].contains(&s.as_str()) {
        return Some(usual);
    }
    let from = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let to = s[from..]
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(s.len(), |i| from + i);
    let before = s[..from].trim();
    let word = before.trim_end_matches([' ', ':', '=']);
    if before.ends_with('-') || (word.is_empty() && !before.is_empty()) {
        // "-5" is not a tolerance
        return None;
    }
    let ty = match word {
        "" => usual.0,
        "h" | "hard" | "dura" | "fizica" => ClashType::Hard,
        "c" | "clearance" | "spatiu liber" | "distanta" => ClashType::Clearance,
        "d" | "duplicate" | "duplicates" => ClashType::Duplicates,
        _ => return None,
    };
    let unit = match s[to..].trim() {
        "" | "mm" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        _ => return None,
    };
    let tol = if from == to {
        // a type alone; an empty text is not a rule
        if word.is_empty() {
            return None;
        }
        if ty == ClashType::Duplicates {
            1.0
        } else {
            usual.1
        }
    } else {
        let n = &s[from..to];
        // "1.000" is a thousand for some and one for others: better asked than guessed
        if unit == 1.0 && n.split_once('.').is_some_and(|(_, d)| d.len() == 3) {
            return None;
        }
        n.parse::<f32>().ok()? * unit
    };
    (0.0..=MAX_TOL_MM).contains(&tol).then_some((ty, tol))
}

/// The rules of a pair, separated by `;` or on several lines. An empty cell or a dash = the pair is not tested.
pub fn parse_rules(s: &str, usual: Rule) -> Option<Vec<Rule>> {
    let s = s.trim();
    if ["", "-", "–", "—", "n/a", "no", "nu"].contains(&s.to_lowercase().as_str()) {
        return Some(Vec::new());
    }
    s.split([';', '\n'])
        .filter(|p| !p.trim().is_empty())
        .map(|p| parse_rule(p, usual))
        .collect()
}

/// A name of the table: as ManageBIM writes it ("Set: Ducts"), or plain: a set, a discipline (also in Romanian)
/// or a model of the project. None = nothing in the project has this name.
pub fn find_selector(name: &str, known: &[Selector]) -> Option<Selector> {
    let n = plain(name);
    if n.is_empty() {
        return None;
    }
    let by_label = |s: &&Selector| plain(&s.label()) == n;
    let by_value = |s: &&Selector| !s.value.is_empty() && plain(&s.value) == n;
    let by_model = |s: &&Selector| s.kind == SelKind::Model && plain(&model_label(&s.value)) == n;
    if let Some(s) = known
        .iter()
        .find(by_label)
        .or_else(|| known.iter().find(by_value))
        .or_else(|| known.iter().find(by_model))
    {
        return Some(s.clone());
    }
    // an IFC type is written with its kind
    let s = selector_from_label(name);
    if s.kind == SelKind::Type || s.kind == SelKind::All {
        return Some(s);
    }
    let d = match n.trim_start_matches("discipline:").trim() {
        "structure" | "structural" | "structura" | "rezistenta" => "Structure",
        "architecture" | "architectural" | "arhitectura" => "Architecture",
        "hvac" | "mechanical" | "ventilation" | "ventilatie" | "ventilatii" => "MEP - HVAC",
        "plumbing" | "sanitary" | "sanitare" | "piping" => "MEP - Plumbing",
        "electrical" | "electrice" | "electric" => "MEP - Electrical",
        _ => return None,
    };
    Some(Selector {
        kind: SelKind::Discipline,
        value: d.into(),
    })
}

/// What a table of rules says.
#[derive(Default, Debug)]
pub struct RulesTable {
    pub pairs: Vec<(Selector, Selector, Vec<Rule>)>,
    /// the names of rows and columns that nothing in the project has
    pub unknown: Vec<String>,
    /// the cells that were not understood, or say something else on the other side of the diagonal
    pub bad: Vec<String>,
}

/// The table: the names on the first row and in the first column, a rule in each cell. A title or empty rows and
/// columns before it are skipped. The matrix may be whole or only on one side of the diagonal.
pub fn parse_rules_table(
    rows: &[Vec<String>],
    known: &[Selector],
    usual: Rule,
) -> Result<RulesTable, String> {
    let sel = |s: &String| find_selector(s, known);
    let none = || {
        "No row with the names of the selections (sets, disciplines, models) was found.".to_string()
    };
    // the header: the first row with at least one known name after its first cell
    let (h, first) = rows
        .iter()
        .enumerate()
        .find_map(|(i, r)| {
            let c = (1..r.len()).find(|&c| sel(&r[c]).is_some())?;
            Some((i, c))
        })
        .ok_or_else(none)?;
    let known_in = |c: usize| {
        rows[h + 1..]
            .iter()
            .filter(|r| r.get(c).is_some_and(|x| sel(x).is_some()))
            .count()
    };
    let name_col = (0..first)
        .rev()
        .max_by_key(|&c| known_in(c))
        .filter(|&c| known_in(c) > 0)
        .ok_or_else(none)?;
    let mut out = RulesTable::default();
    let mut unknown = |s: &str| {
        let s = s.trim().to_string();
        if !out.unknown.contains(&s) {
            out.unknown.push(s);
        }
    };
    let total = |s: &str| matches!(plain(s).as_str(), "" | "total");
    let mut cols: Vec<(usize, Selector)> = Vec::new();
    for (c, name) in rows[h].iter().enumerate().skip(name_col + 1) {
        match sel(name) {
            Some(s) => cols.push((c, s)),
            None if !total(name) => unknown(name),
            None => {}
        }
    }
    let mut lines: Vec<(usize, Selector)> = Vec::new();
    for (i, r) in rows.iter().enumerate().skip(h + 1) {
        let name = r.get(name_col).map_or("", |s| s.as_str());
        match sel(&name.to_string()) {
            Some(s) => lines.push((i, s)),
            None if !total(name) => unknown(name),
            None => {}
        }
    }
    let cell = |i: usize, c: usize| rows[i].get(c).map_or("", |s| s.trim());
    // a table of 1 and 0 says which pairs are tested, not a tolerance
    let filled: Vec<&str> = lines
        .iter()
        .flat_map(|(i, _)| cols.iter().map(|(c, _)| cell(*i, *c)))
        .filter(|s| !s.is_empty())
        .collect();
    let marks = filled.contains(&"1") && filled.iter().all(|s| ["0", "1", "-"].contains(s));
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    for (i, a) in &lines {
        for (c, b) in &cols {
            let text = cell(*i, *c);
            let rules = match text {
                "1" if marks => Some(vec![usual]),
                "0" if marks => Some(Vec::new()),
                _ => parse_rules(text, usual),
            };
            let at = || format!("{} × {}: {text}", a.label(), b.label());
            let Some(rules) = rules else {
                out.bad.push(at());
                continue;
            };
            if rules.is_empty() {
                continue;
            }
            let (la, lb) = (a.label(), b.label());
            let key = if la <= lb { (la, lb) } else { (lb, la) };
            if let Some(&k) = seen.get(&key) {
                if out.pairs[k].2 != rules {
                    out.bad.push(at());
                }
                continue;
            }
            seen.insert(key, out.pairs.len());
            out.pairs.push((a.clone(), b.clone(), rules));
        }
    }
    Ok(out)
}

impl App {
    /// What a row of the matrix can be: the sets, the disciplines, the models, and what the tests already use.
    pub fn matrix_selectors(&self) -> Vec<Selector> {
        let mut out: Vec<Selector> = self
            .sets
            .iter()
            .map(|s| Selector {
                kind: SelKind::Set,
                value: s.name.clone(),
            })
            .collect();
        for d in [
            "Structure",
            "Architecture",
            "MEP - HVAC",
            "MEP - Plumbing",
            "MEP - Electrical",
        ] {
            out.push(Selector {
                kind: SelKind::Discipline,
                value: d.into(),
            });
        }
        out.extend(self.loaded_models().map(|(_, m)| Selector {
            kind: SelKind::Model,
            value: m.name.clone(),
        }));
        for s in test_matrix(&self.clash.tests).names {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    /// Runs only these tests, one after the other; the test you had open stays open.
    pub fn clash_run_tests(&mut self, mut tests: Vec<usize>) {
        tests.retain(|&i| i < self.clash.tests.len());
        if tests.is_empty() {
            return;
        }
        if self.clash.job.is_some() {
            // something runs: these wait for their turn
            let running = self.clash.job.as_ref().map(|j| j.test);
            tests.retain(|i| !self.clash.queue.contains(i) && Some(*i) != running);
            self.clash.queue.extend(tests);
            self.update_all_cur.get_or_insert(self.cur_test);
            return;
        }
        self.update_all_before = None;
        self.update_summary = None;
        self.update_all_cur = Some(self.cur_test);
        self.clash.queue = tests;
        self.clash_queue_next();
    }

    /// The rules of the pairs: a pair with a test of that type gets the tolerance, the others get a new test
    /// (nothing is deleted). Returns (new, changed).
    pub fn apply_matrix_rules(
        &mut self,
        pairs: &[(Selector, Selector, Vec<Rule>)],
    ) -> (usize, usize) {
        let (mut added, mut changed) = (0, 0);
        let lone = |t: &[ClashTest]| {
            t.len() == 1
                && t[0].special.is_none()
                && t[0].results.is_empty()
                && t[0].last_run.is_empty()
                && t[0].a.kind == SelKind::All
                && t[0].b.kind == SelKind::All
        };
        // the empty test of a new project gives its place to the first one
        if self.clash.job.is_none()
            && lone(&self.clash.tests)
            && pairs.iter().any(|p| !p.2.is_empty())
        {
            self.clash.tests.clear();
        }
        // two rules of a pair are two tests, also when both have the same type
        let mut used: Vec<usize> = Vec::new();
        for (a, b, rules) in pairs {
            for &(ty, tol) in rules {
                let free = |exact: bool| {
                    self.clash.tests.iter().enumerate().position(|(i, t)| {
                        is_pair(t, a, b)
                            && t.ty == ty
                            && (!exact || t.tol_mm == tol)
                            && !used.contains(&i)
                    })
                };
                if let Some(i) = free(true).or_else(|| free(false)) {
                    used.push(i);
                    let t = &mut self.clash.tests[i];
                    if t.tol_mm != tol {
                        t.tol_mm = tol;
                        changed += 1;
                    }
                    continue;
                }
                let short = |s: &Selector| {
                    if s.kind == SelKind::All {
                        "All".to_string()
                    } else {
                        s.value.clone()
                    }
                };
                let mut name = format!("{} vs {}", short(a), short(b));
                if self.clash.tests.iter().any(|t| t.name == name) {
                    name = format!("{name} {}", ty.label().to_lowercase());
                }
                let base = name.clone();
                let mut n = 2;
                while self.clash.tests.iter().any(|t| t.name == name) {
                    name = format!("{base} {n}");
                    n += 1;
                }
                let mut t = ClashTest::new(name);
                (t.a, t.b, t.ty, t.tol_mm) = (a.clone(), b.clone(), ty, tol);
                used.push(self.clash.tests.len());
                self.clash.tests.push(t);
                added += 1;
            }
        }
        if self.clash.tests.is_empty() {
            self.clash.tests.push(ClashTest::new("Test 1".into()));
        }
        self.cur_test = self.cur_test.min(self.clash.tests.len() - 1);
        (added, changed)
    }

    // ------------------------------------------------------------------ Excel

    /// The rules of the matrix from Excel / CSV (see `parse_rules_table`).
    pub fn import_clash_rules(&mut self, path: &str) {
        // the tests in the queue are known by their place in the list
        if self.clash.job.is_some() {
            return self.error("Wait for the clash tests to finish, or cancel them.");
        }
        let known = self.matrix_selectors();
        let table = crate::tables::read_rows(path)
            .and_then(|r| parse_rules_table(&r, &known, (ClashType::Hard, 10.0)));
        let table = match table {
            Ok(t) => t,
            Err(e) => return self.error(format!("{}: {e}", crate::file_name(path))),
        };
        let (added, changed) = self.apply_matrix_rules(&table.pairs);
        self.toast(format!(
            "Rules imported from {}: {added} new tests, {changed} changed. Press Update All to run them.",
            crate::file_name(path)
        ));
        if !table.unknown.is_empty() {
            self.error(format!(
                "Not found in this project (sets, disciplines, models): {}",
                table.unknown.join(", ")
            ));
        }
        if !table.bad.is_empty() {
            for b in &table.bad {
                self.log.push(format!("Clash rules, cell left out: {b}"));
            }
            self.error(format!(
                "{} cells were left out (not understood, or different on the two sides of the diagonal), the first: {}",
                table.bad.len(),
                table.bad[0]
            ));
        }
    }

    /// The rules in Excel, ready to edit and import back: "Hard 10" = hard clash with a tolerance of 10 mm.
    pub fn export_clash_rules(&mut self, path: &str) {
        let data = crate::qto::xlsx(&[self.clash_rules_sheet()]);
        self.save_matrix_xlsx(path, data, "Clash rules saved: ");
    }

    pub fn clash_rules_sheet(&self) -> crate::qto::Sheet {
        use crate::qto::{Cell, Sheet};
        let names = self.matrix_selectors();
        let tests = &self.clash.tests;
        let rule = |r: usize, c: usize| {
            let v: Vec<String> = tests
                .iter()
                .filter(|t| c >= r && is_pair(t, &names[r], &names[c]))
                .map(|t| rule_text((t.ty, t.tol_mm)))
                .collect();
            Cell::S(v.join("; "))
        };
        let mut headers = vec!["Selection A \\ Selection B".to_string()];
        headers.extend(names.iter().map(|s| s.label()));
        let widths = std::iter::once(34.0)
            .chain(std::iter::repeat(20.0))
            .take(headers.len())
            .collect();
        let rows = (0..names.len())
            .map(|r| {
                std::iter::once(Cell::S(names[r].label()))
                    .chain((0..names.len()).map(|c| rule(r, c)))
                    .collect()
            })
            .collect();
        Sheet {
            name: "Rules".into(),
            title: "Clash rules - type and tolerance in mm for each pair (Hard 10, Clearance 50); empty = not tested".into(),
            headers,
            widths,
            rows,
            total_from: None,
        }
    }

    fn save_matrix_xlsx(&mut self, path: &str, data: Vec<u8>, done: &str) {
        let p = if path.to_lowercase().ends_with(".xlsx") {
            path.to_string()
        } else {
            format!("{path}.xlsx")
        };
        match std::fs::write(&p, data) {
            Ok(()) => self.toast(format!("{done}{}", crate::file_name(&p))),
            Err(e) => self.error(format!("Cannot write {p}: {e}")),
        }
    }

    /// The matrix by tests in Excel: the "Matrix" sheet (open / total for each pair), one sheet per status
    /// and the "Tests" sheet (each test with all statuses).
    pub fn export_test_matrix(&mut self, path: &str) {
        use crate::qto::{Cell, Sheet};
        let m = test_matrix(&self.clash.tests);
        if m.cells.is_empty() {
            return self.error("No clash tests yet.");
        }
        let tests = &self.clash.tests;
        let per_test: Vec<Counts> = tests.iter().map(Counts::of).collect();
        let n = m.names.len();
        let mut headers = vec!["Selection A \\ Selection B".to_string()];
        headers.extend(m.names.iter().map(|s| s.label()));
        headers.push("Total".into());
        let widths = |w: f64| {
            std::iter::once(34.0)
                .chain(std::iter::repeat(w))
                .take(n + 2)
                .collect::<Vec<f64>>()
        };
        let sheet = |name: &str, title: &str, f: &dyn Fn(&Counts) -> usize| {
            let rows = (0..n)
                .map(|r| {
                    let mut row = vec![Cell::S(m.names[r].label())];
                    let mut tot = 0;
                    for c in 0..n {
                        row.push(m.counts(&per_test, r, c).map_or(Cell::Empty, |k| {
                            tot += f(&k);
                            Cell::N(f(&k) as f64)
                        }));
                    }
                    row.push(Cell::N(tot as f64));
                    row
                })
                .collect();
            Sheet {
                name: name.into(),
                title: title.into(),
                headers: headers.clone(),
                widths: widths(18.0),
                rows,
                total_from: Some(1),
            }
        };
        // the main sheet: the cell text = the tests and their statuses
        let main_rows = (0..n)
            .map(|r| {
                let mut row = vec![Cell::S(m.names[r].label())];
                let mut tot = 0;
                for c in 0..n {
                    let Some(ix) = m.cells.get(&(r, c)) else {
                        row.push(Cell::Empty);
                        continue;
                    };
                    let line = |&i: &usize| {
                        let k = &per_test[i];
                        let s = k.status;
                        format!(
                            "{}: {} open / {} (N {} A {} Rv {} Ap {} Rs {})",
                            tests[i].name,
                            k.open(),
                            k.total(),
                            s[0],
                            s[1],
                            s[2],
                            s[3],
                            s[4]
                        )
                    };
                    tot += ix.iter().map(|&i| per_test[i].open()).sum::<usize>();
                    row.push(Cell::S(ix.iter().map(line).collect::<Vec<_>>().join("\n")));
                }
                row.push(Cell::N(tot as f64));
                row
            })
            .collect();
        let main = Sheet {
            name: "Matrix".into(),
            title: "Clash matrix by test - open (New + Active) / total per test".into(),
            headers: headers.clone(),
            widths: widths(40.0),
            rows: main_rows,
            total_from: None,
        };
        let th = [
            "Test",
            "Status",
            "Type",
            "Tolerance (mm)",
            "Selection A",
            "Selection B",
            "Last Run",
            "Clashes",
            "New",
            "Active",
            "Reviewed",
            "Approved",
            "Resolved",
            "Critical (open)",
        ];
        let trows = tests
            .iter()
            .zip(&per_test)
            .map(|(t, k)| {
                let mut r = vec![
                    Cell::S(t.name.clone()),
                    Cell::S(test_state(t).label().into()),
                    Cell::S(t.ty.label().into()),
                    Cell::N(t.tol_mm as f64),
                    Cell::S(t.a.label()),
                    Cell::S(t.b.label()),
                    Cell::S(t.last_run.clone()),
                    Cell::N(t.results.len() as f64),
                ];
                r.extend(k.status.iter().map(|v| Cell::N(*v as f64)));
                r.push(Cell::N(k.critical as f64));
                r
            })
            .collect();
        let tsheet = Sheet {
            name: "Tests".into(),
            title: "Clash tests".into(),
            headers: th.iter().map(|s| s.to_string()).collect(),
            widths: vec![
                28.0, 9.0, 11.0, 13.0, 28.0, 28.0, 18.0, 9.0, 8.0, 8.0, 9.0, 9.0, 9.0, 13.0,
            ],
            rows: trows,
            total_from: Some(7),
        };
        let data = crate::qto::xlsx(&[
            main,
            sheet("Open", "Open clashes (New + Active)", &|k| k.open()),
            sheet(
                "Critical",
                "Open clashes with the severity Critical",
                &|k| k.critical,
            ),
            sheet("New", "New clashes", &|k| k.status[0]),
            sheet("Active", "Active clashes", &|k| k.status[1]),
            sheet("Reviewed", "Reviewed clashes", &|k| k.status[2]),
            sheet("Approved", "Approved clashes", &|k| k.status[3]),
            sheet("Resolved", "Resolved clashes", &|k| k.status[4]),
            sheet("Total", "All clashes", &|k| k.total()),
            tsheet,
        ]);
        self.save_matrix_xlsx(path, data, "Clash matrix saved: ");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test(name: &str, a: &str, b: &str) -> ClashTest {
        let mut t = ClashTest::new(name.into());
        (t.a, t.b) = (selector_from_label(a), selector_from_label(b));
        t
    }
    fn table(s: &str) -> Vec<Vec<String>> {
        s.lines()
            .map(|l| l.split('|').map(|c| c.trim().to_string()).collect())
            .collect()
    }
    const USUAL: Rule = (ClashType::Hard, 10.0);

    #[test]
    fn a_pair_is_one_cell_in_either_order() {
        let mut special = test("egress", "Set: S", "Set: S");
        special.special = Some((
            crate::egress::Check::Egress,
            crate::egress::Params::default(),
        ));
        let m = test_matrix(&[
            test("1", "Set: S", "Set: M"),
            special,
            test("2", "Set: M", "Set: S"),
            test("3", "Set: E", "Set: M"),
            test("4", "Set: E", "Set: E"),
        ]);
        let names: Vec<String> = m.names.iter().map(|s| s.label()).collect();
        assert_eq!(names, vec!["Set: S", "Set: M", "Set: E"]);
        assert_eq!(m.cells[&(0, 1)], vec![0, 2]);
        assert_eq!(m.cells[&(1, 2)], vec![3]);
        assert_eq!(m.cells[&(2, 2)], vec![4]);
        assert_eq!(m.cells.len(), 3);
        let one = Counts {
            status: [1, 2, 0, 0, 3],
            critical: 2,
        };
        let k = m.counts(&[one; 5], 0, 1).unwrap();
        assert_eq!((k.open(), k.total(), k.critical), (6, 12, 4));
        assert!(m.counts(&[one; 5], 0, 0).is_none());
    }

    #[test]
    fn a_cell_is_read_as_people_write_it() {
        let hard = ClashType::Hard;
        let clear = ClashType::Clearance;
        for (text, want) in [
            ("", vec![]),
            ("—", vec![]),
            ("nu", vec![]),
            ("x", vec![USUAL]),
            ("25", vec![(hard, 25.0)]),
            ("0", vec![(hard, 0.0)]),
            ("Hard 10", vec![(hard, 10.0)]),
            ("H: 2,5 cm", vec![(hard, 25.0)]),
            ("Clearance 50 mm", vec![(clear, 50.0)]),
            ("Spațiu liber 0.1 m", vec![(clear, 100.0)]),
            ("duplicates", vec![(ClashType::Duplicates, 1.0)]),
            ("Hard 10; C 50", vec![(hard, 10.0), (clear, 50.0)]),
        ] {
            assert_eq!(parse_rules(text, USUAL), Some(want), "{text}");
        }
        for text in [
            "maybe",
            "Hard 10 inch",
            "9000",
            "1.2.3",
            "Hard -5",
            "1.000",
            "A: 3 open / 5",
            "-5",
        ] {
            assert_eq!(parse_rules(text, USUAL), None, "{text}");
        }
    }

    #[test]
    fn a_plan_matrix_is_read_with_its_title_and_romanian_names() {
        let known: Vec<Selector> = ["Set: Ducts L1", "Discipline: Structure", "Model: MEP.ifc"]
            .iter()
            .map(|s| selector_from_label(s))
            .collect();
        let t = table(
            "Matricea coliziunilor\n\
             | | Structură | Ducts L1 | mep | Lifturi | Total\n\
             1 | Structură | - | 10 | C 50 | 5 | 3\n\
             2 | Ducts L1 | 10 | | ? | |\n\
             3 | mep | Clearance 60 | | Duplicates | |\n\
             4 | Lifturi | | | | |",
        );
        let r = parse_rules_table(&t, &known, USUAL).unwrap();
        let got: Vec<(String, String, Vec<Rule>)> = r
            .pairs
            .iter()
            .map(|(a, b, v)| (a.label(), b.label(), v.clone()))
            .collect();
        let (s, d, m) = ("Discipline: Structure", "Set: Ducts L1", "Model: MEP.ifc");
        let row = |a: &str, b: &str, ty, tol| (a.to_string(), b.to_string(), vec![(ty, tol)]);
        assert_eq!(
            got,
            vec![
                row(s, d, ClashType::Hard, 10.0),
                row(s, m, ClashType::Clearance, 50.0),
                row(m, m, ClashType::Duplicates, 1.0),
            ]
        );
        assert_eq!(r.unknown, vec!["Lifturi"]);
        assert_eq!(r.bad.len(), 2, "?, and 60 against 50: {:?}", r.bad);
        // 1 / 0 = tested or not
        let t = table("|Structure|Ducts L1\nStructure|0|1\nDucts L1|1|0");
        let r = parse_rules_table(&t, &known, USUAL).unwrap();
        assert_eq!(r.pairs.len(), 1);
        assert_eq!(r.pairs[0].2, vec![USUAL]);
        assert!(parse_rules_table(&table("a|b\nc|d"), &known, USUAL).is_err());
    }

    #[test]
    fn the_rules_go_to_excel_and_back() {
        let mut a = App::new(vec![]);
        a.clash.tests = vec![
            test("S vs H", "Discipline: Structure", "Discipline: MEP - HVAC"),
            test("Mine", "Discipline: MEP - HVAC", "Type: IfcWall"),
        ];
        a.clash.tests[1].ty = ClashType::Clearance;
        a.clash.tests[1].tol_mm = 62.5;
        let back = |a: &App| {
            let data = crate::qto::xlsx(&[a.clash_rules_sheet()]);
            let rows = crate::tables::xlsx_rows(data).unwrap();
            parse_rules_table(&rows, &a.matrix_selectors(), USUAL).unwrap()
        };
        let mut t = back(&a);
        assert!(t.unknown.is_empty() && t.bad.is_empty(), "{t:?}");
        assert_eq!(t.pairs.len(), 2);
        assert_eq!(a.apply_matrix_rules(&t.pairs), (0, 0), "nothing new");
        // edited: another tolerance, a second rule for the same pair written the other way round, a new pair
        for p in &mut t.pairs {
            if p.0.label().contains("Structure") || p.1.label().contains("Structure") {
                p.2 = vec![(ClashType::Hard, 30.0), (ClashType::Clearance, 40.0)];
                std::mem::swap(&mut p.0, &mut p.1);
            }
        }
        let arch = selector_from_label("Discipline: Architecture");
        t.pairs.push((arch.clone(), arch, vec![USUAL]));
        assert_eq!(a.apply_matrix_rules(&t.pairs), (2, 1));
        assert_eq!(a.clash.tests[0].tol_mm, 30.0);
        assert_eq!(a.clash.tests[0].name, "S vs H");
        let mut names: Vec<&str> = a.clash.tests.iter().map(|t| t.name.as_str()).collect();
        names.dedup();
        assert_eq!(names.len(), 4);
        assert_eq!(back(&a).pairs.len(), 3, "two rules in one cell");
        // two tests of the same type: each keeps its tolerance
        a.clash.tests[2].ty = ClashType::Hard;
        a.clash.tests[2].tol_mm = 10.0;
        assert_eq!(a.apply_matrix_rules(&back(&a).pairs), (0, 0));
    }

    #[test]
    fn the_empty_first_test_gives_its_place() {
        let mut a = App::new(vec![]);
        a.clash.tests = vec![ClashTest::new("Test 1".into())];
        let s = selector_from_label("Discipline: Structure");
        assert_eq!(a.apply_matrix_rules(&[]), (0, 0));
        assert_eq!(a.clash.tests.len(), 1);
        a.apply_matrix_rules(&[(s.clone(), s, vec![USUAL])]);
        assert_eq!(a.clash.tests.len(), 1);
        assert_eq!(a.clash.tests[0].name, "Structure vs Structure");
    }

    #[test]
    fn a_pair_waits_for_the_test_that_runs() {
        let mut a = App::new(vec![]);
        a.clash.tests = (0..4)
            .map(|i| test(&i.to_string(), "Set: S", "Set: M"))
            .collect();
        let (_tx, rx) = std::sync::mpsc::channel();
        a.clash.job = Some(ClashJob {
            test: 1,
            prog: crate::clash::Progress::new(),
            rx,
            started: std::time::Instant::now(),
        });
        a.clash.queue = vec![2];
        a.cur_test = 3;
        a.clash_run_tests(vec![0, 1, 2, 9]);
        assert_eq!(a.clash.queue, vec![2, 0], "not the running or waiting ones");
        assert_eq!(a.update_all_cur, Some(3));
    }
}
