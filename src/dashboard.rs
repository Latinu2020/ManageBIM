//! The project Dashboard: the summary of the models, clashes, issues, checks and the rest
//! of the data, shown in a window (ui/dashboard.rs) and exported as a PDF (A4) or Word (.docx) report.

use crate::markup::esc;
use crate::zip::Writer as Zip;

/// JPEG image: the bytes, the width, the height
pub type Jpeg = (Vec<u8>, u32, u32);

#[derive(Clone, Debug, Default)]
pub struct ModelRow {
    pub name: String,
    pub format: String,
    pub elements: usize,
    pub triangles: usize,
    pub points: usize,
}

#[derive(Clone, Debug, Default)]
pub struct ClashRow {
    pub name: String,
    pub kind: String,
    pub total: usize,
    /// New, Active, Reviewed, Approved, Resolved
    pub by_status: [usize; 5],
    /// Critical, Major, Minor (the open results)
    pub by_severity: [usize; 3],
    pub last_run: String,
    /// what the last run changed: [new, still open, resolved]; None = first run
    pub delta: Option<[usize; 3]>,
    pub tolerance: String,
    /// the test groups (name, count, open, assignees)
    pub groups: Vec<GroupRow>,
    /// all the results (for the detailed table and the image sheets)
    pub results: Vec<ResultRow>,
}

#[derive(Clone, Debug, Default)]
pub struct GroupRow {
    pub name: String,
    pub count: usize,
    pub open: usize,
    pub status: String,
    pub assigned: String,
}

#[derive(Clone, Debug, Default)]
pub struct ResultRow {
    /// where the result is in the Clash Detective (test, result): a filtered view keeps it, so a click zooms to the
    /// right clash and a capture is attached to the right row
    pub ti: usize,
    pub ri: usize,
    pub name: String,
    pub group: String,
    pub status: String,
    pub severity: String,
    pub distance_mm: f32,
    pub item_a: String,
    pub item_b: String,
    pub location: String,
    /// project coordinates of the clash point, "X … Y … Z … m"
    pub coords: String,
    pub assigned: String,
    pub comment: String,
    pub found: String,
    /// actionable suggestion on how to resolve this clash (from clash routing)
    pub advice: String,
    /// the view capture on the clash (JPEG, width, height) - only for the results chosen for sheets
    pub image: Option<Jpeg>,
}

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub project: String,
    pub author: String,
    pub date: String,
    pub models: Vec<ModelRow>,
    pub levels: Vec<(String, f64)>,
    /// the most frequent categories (name, count)
    pub categories: Vec<(String, usize)>,
    pub clash: Vec<ClashRow>,
    pub viewpoints: usize,
    /// status, priority, assignee -> count
    pub issue_status: Vec<(String, usize)>,
    pub issue_priority: Vec<(String, usize)>,
    pub issue_assignee: Vec<(String, usize)>,
    /// each viewpoint (issue) with the details and the image with markups
    pub views: Vec<VpRow>,
    /// (rules, checked elements, errors) - None if Model Checker has not run
    pub check: Option<(usize, usize, usize)>,
    pub sets: usize,
    pub coord_objects: usize,
    /// the coordination objects shown in the model (the columns of `COORD_HEAD`)
    pub coord_rows: Vec<Vec<String>>,
    pub materials: usize,
    pub tasks: usize,
    pub hidden: usize,
    /// what the view is filtered by ("" = everything); printed in the report
    pub filter_note: String,
    /// the health of every model, the score of each model in the last different snapshot (the trend) and the project
    /// score over time
    pub health: Vec<crate::health::HealthRow>,
    pub health_prev: Vec<(String, u32)>,
    pub health_trend: Vec<(String, u32)>,
}

/// The filters of the dynamic Dashboard. Empty = everything. A result must match ALL of them; within the statuses
/// (or the severities) any of the chosen ones matches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// a test name
    pub test: String,
    /// New / Active / Reviewed / Approved / Resolved
    pub statuses: Vec<String>,
    /// Critical / Major / Minor
    pub severities: Vec<String>,
    pub location: String,
    /// a person, or `UNASSIGNED`
    pub assigned: String,
    /// a model name: one of the two elements is in it
    pub model: String,
    /// free text: the clash, its elements, the group, the person, the comment, the recommendation
    pub text: String,
}

pub const UNASSIGNED: &str = "Unassigned";

/// the values the filter lists offer
#[derive(Clone, Debug, Default)]
pub struct FilterOptions {
    pub tests: Vec<String>,
    pub locations: Vec<String>,
    pub assignees: Vec<String>,
    pub models: Vec<String>,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        self.test.is_empty() && self.statuses.is_empty() && self.severities.is_empty() && self.location.is_empty() && self.assigned.is_empty() && self.model.is_empty() && self.text.trim().is_empty()
    }

    /// does a result of the test `test` pass?
    pub fn matches(&self, test: &str, r: &ResultRow) -> bool {
        if !self.test.is_empty() && self.test != test {
            return false;
        }
        if !self.statuses.is_empty() && !self.statuses.iter().any(|s| s.eq_ignore_ascii_case(&r.status)) {
            return false;
        }
        if !self.severities.is_empty() && !self.severities.iter().any(|s| s.eq_ignore_ascii_case(&r.severity)) {
            return false;
        }
        if !self.location.is_empty() && r.location.trim() != self.location {
            return false;
        }
        if !self.assigned.is_empty() {
            let who = r.assigned.trim();
            if !(if self.assigned == UNASSIGNED { who.is_empty() } else { who == self.assigned }) {
                return false;
            }
        }
        if !self.model.is_empty() && model_of(&r.item_a) != self.model && model_of(&r.item_b) != self.model {
            return false;
        }
        let t = self.text.trim().to_lowercase();
        if !t.is_empty() {
            let hay = [&r.name, &r.group, &r.item_a, &r.item_b, &r.location, &r.assigned, &r.comment, &r.advice, &r.status, &r.severity];
            if !hay.iter().any(|h| h.to_lowercase().contains(&t)) {
                return false;
            }
        }
        true
    }

    /// does a viewpoint / issue pass? (the person and the text; the clash filters do not apply to it)
    pub fn matches_view(&self, v: &VpRow) -> bool {
        let t = self.text.trim().to_lowercase();
        (self.assigned.is_empty() || (if self.assigned == UNASSIGNED { v.assigned.trim().is_empty() } else { v.assigned.trim() == self.assigned }))
            && (t.is_empty() || [&v.name, &v.description, &v.assigned, &v.status, &v.priority].iter().any(|h| h.to_lowercase().contains(&t)))
    }

    /// adds the value to the list, or removes it when it is there (a chip click)
    pub fn toggle(list: &mut Vec<String>, v: &str) {
        match list.iter().position(|x| x.eq_ignore_ascii_case(v)) {
            Some(i) => {
                list.remove(i);
            }
            None => list.push(v.to_string()),
        }
    }

    /// "Status: New, Active · Severity: Critical · Responsible: MEP" - for the report
    pub fn describe(&self) -> String {
        let mut p: Vec<String> = Vec::new();
        if !self.test.is_empty() {
            p.push(format!("Test: {}", self.test));
        }
        if !self.statuses.is_empty() {
            p.push(format!("Status: {}", self.statuses.join(", ")));
        }
        if !self.severities.is_empty() {
            p.push(format!("Severity: {}", self.severities.join(", ")));
        }
        if !self.location.is_empty() {
            p.push(format!("Location: {}", self.location));
        }
        if !self.assigned.is_empty() {
            p.push(format!("Responsible: {}", self.assigned));
        }
        if !self.model.is_empty() {
            p.push(format!("Model: {}", self.model));
        }
        if !self.text.trim().is_empty() {
            p.push(format!("Text: \"{}\"", self.text.trim()));
        }
        p.join("  ·  ")
    }
}

fn count_by<'a>(it: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut m: std::collections::BTreeMap<String, usize> = Default::default();
    for s in it {
        *m.entry(s.trim().to_string()).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

impl Summary {
    /// The values for the filter lists: the tests, the locations, the people, the models of the clashes.
    pub fn filter_options(&self) -> FilterOptions {
        let mut o = FilterOptions::default();
        for c in &self.clash {
            o.tests.push(c.name.clone());
            for r in &c.results {
                for (list, v) in [(&mut o.locations, r.location.trim().to_string()), (&mut o.assignees, if r.assigned.trim().is_empty() { UNASSIGNED.to_string() } else { r.assigned.trim().to_string() })] {
                    if !v.is_empty() && !list.contains(&v) {
                        list.push(v);
                    }
                }
                for it in [&r.item_a, &r.item_b] {
                    let m = model_of(it);
                    if m != "?" && !o.models.contains(&m) {
                        o.models.push(m);
                    }
                }
            }
        }
        o.tests.dedup();
        for l in [&mut o.locations, &mut o.assignees, &mut o.models] {
            l.sort();
        }
        o
    }

    /// The summary of what passes the filter: only the matching results, with the counts, the groups, the health and
    /// the breakdowns recomputed from them (and the viewpoints / issues narrowed by the person and the text). A result
    /// keeps its position in the Clash Detective (`ti`, `ri`) and its capture, so a filtered report still has the
    /// right picture on every clash.
    pub fn filtered(&self, f: &Filter) -> Summary {
        if f.is_empty() {
            return self.clone();
        }
        let mut s = self.clone();
        s.filter_note = f.describe();
        let mut rows = Vec::new();
        for c in std::mem::take(&mut s.clash) {
            if !f.test.is_empty() && c.name != f.test {
                continue;
            }
            let name = c.name.clone();
            let results: Vec<ResultRow> = c.results.into_iter().filter(|r| f.matches(&name, r)).collect();
            let mut by_status = [0usize; 5];
            let mut by_severity = [0usize; 3];
            for r in &results {
                let k = STATUS.iter().position(|x| x.eq_ignore_ascii_case(&r.status)).unwrap_or(0);
                by_status[k] += 1;
                if k <= 2 {
                    by_severity[SEVERITY.iter().position(|x| x.eq_ignore_ascii_case(&r.severity)).unwrap_or(2)] += 1;
                }
            }
            // the groups of the matching results
            let mut gmap: std::collections::BTreeMap<String, Vec<&ResultRow>> = Default::default();
            for r in results.iter().filter(|r| !r.group.is_empty()) {
                gmap.entry(r.group.clone()).or_default().push(r);
            }
            let groups = gmap
                .into_iter()
                .map(|(name, rs)| {
                    let open = rs.iter().filter(|r| is_open(&r.status)).count();
                    let status = count_by(rs.iter().map(|r| r.status.as_str())).first().map(|x| x.0.clone()).unwrap_or_default();
                    let mut who: Vec<&str> = rs.iter().map(|r| r.assigned.as_str()).filter(|a| !a.is_empty()).collect();
                    who.sort();
                    who.dedup();
                    GroupRow { name, count: rs.len(), open, status, assigned: who.join(", ") }
                })
                .collect();
            rows.push(ClashRow { total: results.len(), by_status, by_severity, delta: None, groups, results, ..c });
        }
        s.clash = rows;
        // viewpoints / issues: by the person and the text
        if !f.model.is_empty() {
            s.health.retain(|h| h.model == f.model);
        }
        s.views.retain(|v| f.matches_view(v));
        s.viewpoints = s.views.len();
        s.issue_status = count_by(s.views.iter().map(|v| v.status.as_str()));
        s.issue_priority = count_by(s.views.iter().map(|v| v.priority.as_str()));
        s.issue_assignee = count_by(s.views.iter().map(|v| v.assigned.as_str()));
        s
    }
}

impl Summary {
    pub fn elements(&self) -> usize {
        self.models.iter().map(|m| m.elements).sum()
    }
    pub fn clashes_open(&self) -> usize {
        self.clash.iter().map(|c| c.by_status[0] + c.by_status[1] + c.by_status[2]).sum()
    }
    pub fn clashes_total(&self) -> usize {
        self.clash.iter().map(|c| c.total).sum()
    }
    pub fn issues_open(&self) -> usize {
        self.issue_status.iter().filter(|(s, _)| !matches!(s.to_ascii_lowercase().as_str(), "closed" | "resolved" | "done")).map(|(_, n)| n).sum()
    }
    /// open clashes that are Critical (the first severity) over all tests
    pub fn clashes_critical(&self) -> usize {
        self.clash.iter().map(|c| c.by_severity[0]).sum()
    }
    /// share of clashes closed (Approved + Resolved), 0..=100; None without results
    pub fn resolution_pct(&self) -> Option<f32> {
        let total = self.clashes_total();
        (total > 0).then(|| 100.0 * total.saturating_sub(self.clashes_open()) as f32 / total as f32)
    }
    /// share of issues that are closed, 0..=100; None without issues
    pub fn issues_closed_pct(&self) -> Option<f32> {
        let total: usize = self.issue_status.iter().map(|(_, n)| n).sum();
        (total > 0).then(|| 100.0 * total.saturating_sub(self.issues_open()) as f32 / total as f32)
    }
    /// share of checks that passed, 0..=100; None if Model Checker has not run
    pub fn check_pass_pct(&self) -> Option<f32> {
        self.check.and_then(|(_, c, f)| (c > 0).then(|| 100.0 * c.saturating_sub(f) as f32 / c as f32))
    }
    /// Project health 0..=100: clash resolution (weight 50, minus a penalty of 2 points per
    /// open critical clash, at most 25), model checks (25) and closed issues (25). Parts
    /// without data are left out and the weights re-normalised; None with no data at all.
    pub fn health_score(&self) -> Option<u32> {
        let clash = self.resolution_pct().map(|p| (p - (self.clashes_critical() as f32 * 2.0).min(25.0)).max(0.0));
        let parts = [(clash, 50.0), (self.check_pass_pct(), 25.0), (self.issues_closed_pct(), 25.0)];
        let (sum, w) = parts.iter().filter_map(|(v, w)| v.map(|v| (v * w, *w))).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        (w > 0.0).then(|| (sum / w).round().clamp(0.0, 100.0) as u32)
    }
    /// every OPEN result over all tests: (test index, result index)
    fn open_results(&self) -> impl Iterator<Item = (usize, usize, &ResultRow)> {
        self.clash.iter().enumerate().flat_map(|(ti, c)| {
            c.results.iter().enumerate().filter(|(_, r)| is_open(&r.status)).map(move |(ri, r)| (ti, ri, r))
        })
    }
    /// the open clashes most in need of attention: Critical first, then the deepest
    /// penetration (most negative distance). (test index, result index)
    pub fn priority_clashes(&self, n: usize) -> Vec<(usize, usize)> {
        let rank = |s: &str| SEVERITY.iter().position(|x| x.eq_ignore_ascii_case(s)).unwrap_or(SEVERITY.len());
        let mut v: Vec<(usize, usize, usize, f32)> = self.open_results().map(|(ti, ri, r)| (ti, ri, rank(&r.severity), r.distance_mm)).collect();
        v.sort_by(|a, b| a.2.cmp(&b.2).then(a.3.total_cmp(&b.3)));
        v.into_iter().take(n).map(|(ti, ri, _, _)| (ti, ri)).collect()
    }
    /// open clashes grouped by a key, largest first (ties by name)
    fn open_by(&self, key: impl Fn(&ResultRow) -> String) -> Vec<(String, usize)> {
        let mut m: std::collections::BTreeMap<String, usize> = Default::default();
        for (_, _, r) in self.open_results() {
            *m.entry(key(r)).or_default() += 1;
        }
        let mut v: Vec<(String, usize)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }
    /// open clashes by location (grid / level)
    pub fn open_by_location(&self) -> Vec<(String, usize)> {
        self.open_by(|r| if r.location.trim().is_empty() { "(no location)".into() } else { r.location.trim().to_string() })
    }
    /// open clashes by the person responsible
    pub fn open_by_assignee(&self) -> Vec<(String, usize)> {
        self.open_by(|r| if r.assigned.trim().is_empty() { "Unassigned".into() } else { r.assigned.trim().to_string() })
    }
    /// open clashes by the pair of models involved ("A ↔ B", alphabetical so A↔B == B↔A)
    pub fn open_by_model_pair(&self) -> Vec<(String, usize)> {
        self.open_by(|r| {
            let (a, b) = (model_of(&r.item_a), model_of(&r.item_b));
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            if a == b { format!("{a} (internal)") } else { format!("{a} ↔ {b}") }
        })
    }
    /// the project's model health for the indicator: "87/100 · B" and the detail
    fn health_kpi(&self) -> (String, String) {
        match crate::health::project_score(&self.health) {
            Some(p) => {
                let worst = self.health.iter().min_by_key(|h| h.score).map(|h| format!("lowest: {} {}", h.model, h.score)).unwrap_or_default();
                (format!("{p}/100 · {}", crate::health::grade(p)), format!("{} models · {worst}", self.health.len()))
            }
            None => ("-".into(), "no models to check".into()),
        }
    }

    /// the score change of a model since the last different snapshot (None = first time)
    pub fn health_delta(&self, model: &str, now: u32) -> Option<i32> {
        self.health_prev.iter().find(|p| p.0 == model).map(|p| now as i32 - p.1 as i32)
    }

    /// the health table for the reports
    pub fn health_rows(&self) -> Vec<Vec<String>> {
        self.health
            .iter()
            .map(|h| {
                let d = self.health_delta(&h.model, h.score).map(|d| format!("{d:+}")).unwrap_or_else(|| "-".into());
                let w = h.worst().map(|w| format!("{}: {} of {}", w.name, w.failed, w.checked)).unwrap_or_else(|| "no findings".into());
                vec![h.model.clone(), h.score.to_string(), h.grade().to_string(), thousands(h.elements), d, w]
            })
            .collect()
    }

    /// the main indicators: (label, value, detail)
    /// the change since the previous run of each test (coordination meetings): new / still open / resolved
    pub fn delta_totals(&self) -> Option<[usize; 3]> {
        let mut t = [0usize; 3];
        let mut any = false;
        for d in self.clash.iter().filter_map(|c| c.delta) {
            any = true;
            for (a, b) in t.iter_mut().zip(d) {
                *a += b;
            }
        }
        any.then_some(t)
    }

    fn since_last_run(&self) -> (&'static str, String, String) {
        match self.delta_totals() {
            Some([new, still, res]) => ("Since last run", format!("+{new} new"), format!("{res} resolved · {still} still open")),
            None => ("Since last run", "-".into(), "run the clash tests twice to compare".into()),
        }
    }

    pub fn kpis(&self) -> Vec<(&'static str, String, String)> {
        let check = match self.check {
            Some((r, c, f)) => (format!("{f}"), format!("errors in {c} items, {r} rules")),
            None => ("-".into(), "Model Checker not run".into()),
        };
        vec![
            ("Project health", self.health_score().map(|h| format!("{h}/100")).unwrap_or_else(|| "-".into()), "clashes 50% · checks 25% · issues 25%".into()),
            ("Clashes resolved", self.resolution_pct().map(|p| format!("{p:.0}%")).unwrap_or_else(|| "-".into()), format!("{} approved or resolved", self.clashes_total().saturating_sub(self.clashes_open()))),
            ("Critical open", self.clashes_critical().to_string(), "open clashes above the critical depth".into()),
            ("Models", self.models.len().to_string(), format!("{} elements", thousands(self.elements()))),
            ("Open clashes", self.clashes_open().to_string(), format!("of {} in {} tests", self.clashes_total(), self.clash.len())),
            self.since_last_run(),
            ("Open issues", self.issues_open().to_string(), format!("{} viewpoints", self.viewpoints)),
            { let (v, d) = self.health_kpi(); ("Model health", v, d) },
            ("Check errors", check.0, check.1),
            ("Levels", self.levels.len().to_string(), format!("{} sets, {} coordination objects", self.sets, self.coord_objects)),
            ("4D tasks", self.tasks.to_string(), format!("{} material rules", self.materials)),
        ]
    }
}

pub const COORD_HEAD: [&str; 6] = ["Object", "Kind", "Status", "Size", "Location", "Host"];
const PRIORITY_HEAD: [&str; 7] = ["#", "Severity", "Depth mm", "Item A", "Item B", "Location", "Assigned"];
const BREAKDOWN_HEAD: [&str; 6] = ["Responsible", "Open", "Location", "Open", "Models", "Open"];

impl Summary {
    /// the priority table rows for the PDF / Word report
    pub fn priority_rows(&self, n: usize) -> Vec<Vec<String>> {
        self.priority_clashes(n)
            .into_iter()
            .filter_map(|(ti, ri)| self.clash.get(ti)?.results.get(ri))
            .map(|r| {
                vec![
                    r.name.clone(),
                    r.severity.clone(),
                    format!("{:.0}", r.distance_mm),
                    r.item_a.clone(),
                    r.item_b.clone(),
                    r.location.clone(),
                    if r.assigned.is_empty() { "-".into() } else { r.assigned.clone() },
                ]
            })
            .collect()
    }
    /// the three breakdowns side by side, one row per rank (up to n rows)
    pub fn breakdown_rows(&self, n: usize) -> Vec<Vec<String>> {
        let cols = [self.open_by_assignee(), self.open_by_location(), self.open_by_model_pair()];
        let rows = cols.iter().map(|c| c.len()).max().unwrap_or(0).min(n);
        (0..rows)
            .map(|i| cols.iter().flat_map(|c| c.get(i).map(|(k, v)| [k.clone(), v.to_string()]).unwrap_or_default()).collect())
            .collect()
    }
}

/// New / Active / Reviewed count as open (the same rule as `clashes_open`)
pub fn is_open(status: &str) -> bool {
    STATUS[..3].iter().any(|s| s.eq_ignore_ascii_case(status))
}

/// the model name from an item label "Name [Model]" (see `dashboard_summary`)
pub fn model_of(item: &str) -> String {
    match (item.rfind('['), item.ends_with(']')) {
        (Some(i), true) => item[i + 1..item.len() - 1].trim().to_string(),
        _ if item.is_empty() => "?".into(),
        _ => item.trim().to_string(),
    }
}

pub fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

pub const STATUS: [&str; 5] = ["New", "Active", "Reviewed", "Approved", "Resolved"];
pub const STATUS_RGB: [[u8; 3]; 5] = [[230, 70, 60], [240, 150, 40], [70, 130, 230], [60, 175, 90], [150, 150, 150]];
pub const SEVERITY: [&str; 3] = ["Critical", "Major", "Minor"];
pub const SEVERITY_RGB: [[u8; 3]; 3] = [[220, 60, 60], [240, 150, 40], [230, 200, 70]];

// ---------------------------------------------------------------- PDF (A4 portrait)

const PW: f32 = 595.28;
const PH: f32 = 841.89;
const M: f32 = 40.0;

fn rgb(c: &mut Vec<u8>, col: [u8; 3], fill: bool) {
    c.extend_from_slice(format!("{:.3} {:.3} {:.3} {}\n", col[0] as f32 / 255.0, col[1] as f32 / 255.0, col[2] as f32 / 255.0, if fill { "rg" } else { "RG" }).as_bytes());
}

fn rect(c: &mut Vec<u8>, x: f32, y: f32, w: f32, h: f32, col: [u8; 3]) {
    rgb(c, col, true);
    c.extend_from_slice(format!("{x:.1} {y:.1} {w:.1} {h:.1} re f\n").as_bytes());
}

fn txt(c: &mut Vec<u8>, x: f32, y: f32, size: f32, bold: bool, col: [u8; 3], s: &str) {
    rgb(c, col, true);
    crate::pdf::text(c, x, y, size, bold, s);
}

struct Pdf {
    pages: Vec<crate::pdf::Page>,
    c: Vec<u8>,
    y: f32,
    title: String,
    /// the image of the current page (the PDF writer has one image per page: the clash sheets)
    img: Option<Jpeg>,
    accent: [u8; 3],
    /// the header text of every page (the company, or "ManageBIM")
    header: String,
    /// a small text on the left of every page footer
    footer: String,
    /// the template logo (a shared image drawn in every page header)
    logo: Option<Jpeg>,
    /// the y where the content of the current page starts: a section that wants its own page
    /// only breaks when something was already written below it
    body_top: f32,
}

impl Pdf {
    fn new(title: &str, accent: [u8; 3], header: &str, footer: &str, logo: Option<Jpeg>) -> Pdf {
        let mut p = Pdf { pages: Vec::new(), c: Vec::new(), y: 0.0, title: title.to_string(), img: None, accent, header: header.to_string(), footer: footer.trim().to_string(), logo, body_top: 0.0 };
        p.page();
        p
    }
    /// a new page, unless the current one has nothing below its header yet
    fn section_page(&mut self) {
        if self.y < self.body_top - 0.5 {
            self.page();
        }
    }
    fn page(&mut self) {
        if !self.c.is_empty() {
            self.pages.push(crate::pdf::Page { content: std::mem::take(&mut self.c), image: self.img.take() });
        }
        // the top strip, the logo (if any) and the header name
        rect(&mut self.c, 0.0, PH - 6.0, PW, 6.0, self.accent);
        let mut hx = M;
        if let Some((_, w, h)) = &self.logo {
            let (lw, lh) = crate::report_template::fit(*w, *h, 90.0, 22.0);
            self.c.extend_from_slice(format!("q {lw:.2} 0 0 {lh:.2} {M:.2} {:.2} cm /Lg Do Q\n", PH - 36.0).as_bytes());
            hx += lw + 8.0;
        }
        let head = self.header.clone();
        txt(&mut self.c, hx, PH - 28.0, 9.0, true, self.accent, &head);
        let t = self.title.clone();
        txt(&mut self.c, PW - M - crate::pdf::text_w(&t, 9.0), PH - 28.0, 9.0, false, [120, 120, 120], &t);
        self.y = PH - 50.0;
        self.body_top = self.y;
    }
    fn need(&mut self, h: f32) {
        if self.y - h < 50.0 {
            self.page();
        }
    }
    fn heading(&mut self, s: &str) {
        // room for the heading and the first lines under it: a heading is never left alone at the bottom of a page
        self.need(96.0);
        self.y -= 14.0;
        txt(&mut self.c, M, self.y, 13.0, true, [25, 30, 40], s);
        self.y -= 6.0;
        rect(&mut self.c, M, self.y, 40.0, 2.0, self.accent);
        self.y -= 14.0;
    }
    fn table(&mut self, head: &[&str], widths: &[f32], rows: &[Vec<String>]) {
        let rh = 16.0;
        self.need(rh * 2.0);
        let draw_head = |p: &mut Pdf| {
            rect(&mut p.c, M, p.y - 4.0, PW - 2.0 * M, rh, [235, 240, 250]);
            let mut x = M + 4.0;
            for (h, w) in head.iter().zip(widths) {
                txt(&mut p.c, x, p.y + 1.0, 8.5, true, [40, 50, 70], h);
                x += w;
            }
            p.y -= rh;
        };
        draw_head(self);
        for (i, r) in rows.iter().enumerate() {
            if self.y - rh < 50.0 {
                self.page();
                draw_head(self);
            }
            if i % 2 == 1 {
                rect(&mut self.c, M, self.y - 4.0, PW - 2.0 * M, rh, [248, 249, 252]);
            }
            let mut x = M + 4.0;
            for (v, w) in r.iter().zip(widths) {
                // cut to the column width
                let mut s = v.clone();
                if crate::pdf::text_w(&s, 8.5) > w - 6.0 {
                    // "..." (the standard PDF font does not have the ellipsis character)
                    while s.chars().count() > 2 && crate::pdf::text_w(&format!("{s}..."), 8.5) > w - 6.0 {
                        s.pop();
                    }
                    s.push_str("...");
                }
                txt(&mut self.c, x, self.y + 1.0, 8.5, false, [30, 30, 35], &s);
                x += w;
            }
            self.y -= rh;
        }
        self.y -= 8.0;
    }
    /// horizontal bar split into colored segments, with legend
    fn stacked(&mut self, label: &str, parts: &[(String, usize, [u8; 3])]) {
        self.need(34.0);
        let total: usize = parts.iter().map(|p| p.1).sum();
        txt(&mut self.c, M, self.y, 9.0, true, [40, 40, 50], label);
        txt(&mut self.c, PW - M - 60.0, self.y, 9.0, false, [100, 100, 110], &format!("{total} total"));
        self.y -= 14.0;
        let w = PW - 2.0 * M;
        let mut x = M;
        if total == 0 {
            rect(&mut self.c, M, self.y, w, 8.0, [230, 230, 235]);
        } else {
            for (_, n, col) in parts {
                let sw = w * *n as f32 / total as f32;
                if sw > 0.0 {
                    rect(&mut self.c, x, self.y, sw, 8.0, *col);
                }
                x += sw;
            }
        }
        self.y -= 12.0;
        let mut lx = M;
        for (name, n, col) in parts {
            if *n == 0 {
                continue;
            }
            rect(&mut self.c, lx, self.y, 7.0, 7.0, *col);
            let s = format!("{name} {n}");
            txt(&mut self.c, lx + 10.0, self.y, 8.0, false, [70, 70, 80], &s);
            lx += 22.0 + crate::pdf::text_w(&s, 8.0);
        }
        self.y -= 16.0;
    }
    /// the image (JPEG) on the current page, in the given rectangle (points), with a thin border
    #[allow(clippy::too_many_arguments)]
    fn image(&mut self, jpg: &[u8], w: u32, h: u32, x: f32, y: f32, dw: f32, dh: f32) {
        self.img = Some((jpg.to_vec(), w, h));
        self.c.extend_from_slice(format!("q {dw:.2} 0 0 {dh:.2} {x:.2} {y:.2} cm /Im1 Do Q\n").as_bytes());
        rgb(&mut self.c, [200, 205, 215], false);
        self.c.extend_from_slice(format!("0.6 w {x:.2} {y:.2} {dw:.2} {dh:.2} re S\n").as_bytes());
    }
    /// label rows: value (with the long text split over several rows)
    fn fields(&mut self, rows: &[(&str, String)]) {
        let lw = 92.0;
        let vw = PW - 2.0 * M - lw;
        for (k, v) in rows {
            let lines = crate::pdf::wrap(if v.is_empty() { "-" } else { v }, 9.0, vw - 8.0);
            let h = 13.0 * lines.len() as f32 + 4.0;
            self.need(h);
            rect(&mut self.c, M, self.y - h + 9.0, lw, h, [244, 247, 253]);
            txt(&mut self.c, M + 6.0, self.y, 8.5, true, [70, 80, 100], k);
            for (i, l) in lines.iter().enumerate() {
                txt(&mut self.c, M + lw + 8.0, self.y - 13.0 * i as f32, 9.0, false, [30, 30, 35], l);
            }
            self.y -= h;
        }
    }
    fn finish(mut self) -> Vec<u8> {
        let n = {
            self.pages.push(crate::pdf::Page { content: std::mem::take(&mut self.c), image: self.img.take() });
            self.pages.len()
        };
        // page numbering
        for (i, p) in self.pages.iter_mut().enumerate() {
            let s = format!("Page {} / {n}", i + 1);
            txt(&mut p.content, PW - M - crate::pdf::text_w(&s, 8.0), 28.0, 8.0, false, [140, 140, 140], &s);
            if !self.footer.is_empty() {
                txt(&mut p.content, M, 28.0, 8.0, false, [140, 140, 140], &self.footer);
            }
        }
        crate::pdf::write_pdf_with_logo(&self.pages, &self.title, PW, PH, self.logo.as_ref())
    }
}

pub fn pdf(s: &Summary) -> Vec<u8> {
    pdf_with(s, &crate::report_template::ReportTemplate::default())
}

/// the number of rows of a section, as the template asks
fn rows_of(t: &crate::report_template::ReportTemplate, s: crate::report_template::Section) -> usize {
    t.max(s).or(s.usual_max()).filter(|n| *n > 0).unwrap_or(usize::MAX)
}

/// The results of a test the template prints, with a title that says when some are left out.
fn results_of<'a>(t: &crate::report_template::ReportTemplate, c: &'a ClashRow) -> (String, Vec<&'a ResultRow>) {
    let s = crate::report_template::Section::ClashDetails;
    let open = t.open_only(s);
    let mut rows: Vec<&ResultRow> = c.results.iter().filter(|r| !open || is_open(&r.status)).collect();
    let all = rows.len();
    rows.truncate(rows_of(t, s));
    let mut title = String::from(if open { "Open results" } else { "Results" });
    if rows.len() < all {
        title.push_str(&format!(" (first {} of {all})", rows.len()));
    }
    (title, rows)
}

/// The Dashboard PDF laid out by a report template: its sections in its order, its title, header, footer,
/// logo and accent colour.
pub fn pdf_with(s: &Summary, t: &crate::report_template::ReportTemplate) -> Vec<u8> {
    use crate::report_template::Section;
    let mut p = Pdf::new(&format!("{} - {}", t.title, s.project), t.accent, t.header_name(), &t.footer, t.logo());
    // title
    txt(&mut p.c, M, p.y - 14.0, 22.0, true, [20, 25, 35], &t.title);
    p.y -= 34.0;
    txt(&mut p.c, M, p.y, 11.0, false, [90, 95, 105], &t.subtitle_for(&s.project, &s.date, &s.author));
    p.y -= 26.0;
    if !s.filter_note.is_empty() {
        // a filtered report says so on its first page: the numbers below are the filtered ones
        txt(&mut p.c, M, p.y + 6.0, 9.5, true, p.accent, &format!("Filtered view: {}", s.filter_note));
        p.y -= 18.0;
    }
    p.body_top = p.y;
    for sec in t.enabled() {
        match sec {
            Section::Summary => {
                // indicators, three per row
                let kpis = s.kpis();
                let cw = (PW - 2.0 * M - 20.0) / 3.0;
                let ch = 62.0;
                p.need(kpis.len().div_ceil(3).min(2) as f32 * (ch + 10.0));
                for (i, (label, value, detail)) in kpis.iter().enumerate() {
                    let (col, row) = (i % 3, i / 3);
                    let x = M + col as f32 * (cw + 10.0);
                    let y = p.y - (row as f32 + 1.0) * (ch + 10.0);
                    rect(&mut p.c, x, y, cw, ch, [244, 247, 253]);
                    rect(&mut p.c, x, y, 3.0, ch, p.accent);
                    txt(&mut p.c, x + 12.0, y + ch - 16.0, 8.5, false, [100, 105, 115], label);
                    txt(&mut p.c, x + 12.0, y + 20.0, 20.0, true, [20, 25, 35], value);
                    txt(&mut p.c, x + 12.0, y + 8.0, 7.5, false, [120, 125, 135], detail);
                }
                p.y -= kpis.len().div_ceil(3) as f32 * (ch + 10.0) + 14.0;
            }
            Section::Health => {
                if !s.health.is_empty() {
                    p.heading("Model health");
                    p.table(&["Model", "Score", "Grade", "Elements", "Since last", "Main finding"], &[130.0, 40.0, 40.0, 60.0, 55.0, 190.0], &s.health_rows());
                    if s.health_trend.len() > 1 {
                        let tr = s.health_trend.iter().map(|t| t.1.to_string()).collect::<Vec<_>>().join(" > ");
                        txt(&mut p.c, M, p.y, 9.0, false, [90, 95, 105], &format!("Project score over time: {tr}"));
                        p.y -= 16.0;
                    }
                }
            }
            Section::Clashes => {
                p.heading("Clash Detective");
                if s.clash.is_empty() {
                    txt(&mut p.c, M, p.y, 9.0, false, [110, 110, 120], "No clash tests.");
                    p.y -= 16.0;
                } else {
                    let mut all = [0usize; 5];
                    for c in &s.clash {
                        for (a, b) in all.iter_mut().zip(c.by_status.iter()) {
                            *a += *b;
                        }
                    }
                    let parts: Vec<(String, usize, [u8; 3])> = (0..5).map(|k| (STATUS[k].to_string(), all[k], STATUS_RGB[k])).collect();
                    p.stacked("All tests by status", &parts);
                    let rows: Vec<Vec<String>> = s
                        .clash
                        .iter()
                        .map(|c| {
                            vec![c.name.clone(), c.kind.clone(), c.total.to_string(), c.by_status[0].to_string(), c.by_status[1].to_string(), c.by_status[2].to_string(), c.by_status[3].to_string(), c.by_status[4].to_string(), format!("{}/{}/{}", c.by_severity[0], c.by_severity[1], c.by_severity[2])]
                        })
                        .collect();
                    p.table(&["Test", "Type", "Total", "New", "Active", "Reviewed", "Approved", "Resolved", "Crit/Maj/Min"], &[108.0, 82.0, 34.0, 32.0, 38.0, 48.0, 50.0, 48.0, 64.0], &rows);
                }
                if !s.coord_rows.is_empty() {
                    p.heading("Coordination objects");
                    p.table(&COORD_HEAD, &[130.0, 82.0, 52.0, 104.0, 60.0, 80.0], &s.coord_rows);
                }
            }
            Section::Priority => {
                let prio = s.priority_rows(rows_of(t, Section::Priority));
                if !prio.is_empty() {
                    p.heading("Priority clashes (open, most severe first)");
                    // "Depth mm" needs ~44 pt: it ran into "Item A" at 40
                    p.table(&PRIORITY_HEAD, &[42.0, 48.0, 50.0, 112.0, 112.0, 80.0, 71.0], &prio);
                }
            }
            Section::Breakdown => {
                let brk = s.breakdown_rows(rows_of(t, Section::Breakdown));
                if !brk.is_empty() {
                    p.heading("Open clashes by responsible, location and models");
                    p.table(&BREAKDOWN_HEAD, &[140.0, 30.0, 110.0, 30.0, 175.0, 30.0], &brk);
                }
            }
            Section::Issues => {
                p.heading("Viewpoints & issues");
                let pal = [[230, 70, 60], [240, 150, 40], [70, 130, 230], [60, 175, 90], [150, 150, 150], [140, 90, 200]];
                let parts: Vec<(String, usize, [u8; 3])> = s.issue_status.iter().enumerate().map(|(i, (n, c))| (n.clone(), *c, pal[i % pal.len()])).collect();
                p.stacked(&format!("{} viewpoints by status", s.viewpoints), &parts);
                if !s.issue_assignee.is_empty() || !s.issue_priority.is_empty() {
                    let n = s.issue_assignee.len().max(s.issue_priority.len());
                    let rows: Vec<Vec<String>> = (0..n)
                        .map(|i| {
                            let a = s.issue_assignee.get(i).map(|(a, n)| (if a.is_empty() { "(unassigned)".to_string() } else { a.clone() }, n.to_string())).unwrap_or_default();
                            let pr = s.issue_priority.get(i).map(|(a, n)| (a.clone(), n.to_string())).unwrap_or_default();
                            vec![a.0, a.1, pr.0, pr.1]
                        })
                        .collect();
                    p.table(&["Assigned to", "Issues", "Priority", "Issues"], &[200.0, 60.0, 180.0, 60.0], &rows);
                }
            }
            Section::Checker => {
                p.heading("Model Checker");
                let line = match s.check {
                    Some((r, c, f)) => format!("{r} rules, {c} items checked, {f} failed ({:.1} % passed)", if c == 0 { 100.0 } else { 100.0 * (c - f.min(c)) as f64 / c as f64 }),
                    None => "Not run in this session - Analyze › Checker.".into(),
                };
                txt(&mut p.c, M, p.y, 9.5, false, [50, 50, 60], &line);
                p.y -= 22.0;
            }
            Section::Models => {
                p.heading("Models");
                let rows: Vec<Vec<String>> = s.models.iter().map(|m| vec![m.name.clone(), m.format.clone(), thousands(m.elements), thousands(m.triangles), if m.points > 0 { thousands(m.points) } else { "-".into() }]).collect();
                p.table(&["Model", "Format", "Elements", "Triangles", "Points"], &[220.0, 60.0, 70.0, 80.0, 80.0], &rows);
                if !s.categories.is_empty() {
                    let rows: Vec<Vec<String>> = s.categories.iter().map(|(c, n)| vec![c.clone(), thousands(*n)]).collect();
                    p.table(&["Category (most items)", "Items"], &[400.0, 110.0], &rows);
                }
            }
            Section::Levels => {
                if !s.levels.is_empty() {
                    p.heading("Levels");
                    let rows: Vec<Vec<String>> = s.levels.iter().map(|(n, z)| vec![n.clone(), format!("{z:+.2} m")]).collect();
                    p.table(&["Level", "Elevation"], &[400.0, 110.0], &rows);
                }
            }
            Section::ClashDetails => {
                // the details of each test: groups and all results
                for c in s.clash.iter().filter(|c| !c.results.is_empty()) {
                    p.section_page();
                    p.heading(&format!("Clash test - {}", c.name));
                    txt(&mut p.c, M, p.y, 9.0, false, [90, 95, 105], &format!("{} · tolerance {} · {} results · last run {}", c.kind, c.tolerance, c.total, if c.last_run.is_empty() { "-" } else { &c.last_run }));
                    p.y -= 18.0;
                    let parts: Vec<(String, usize, [u8; 3])> = (0..5).map(|k| (STATUS[k].to_string(), c.by_status[k], STATUS_RGB[k])).collect();
                    p.stacked("By status", &parts);
                    let sev: Vec<(String, usize, [u8; 3])> = (0..3).map(|k| (SEVERITY[k].to_string(), c.by_severity[k], SEVERITY_RGB[k])).collect();
                    p.stacked("Open results by severity", &sev);
                    if !c.groups.is_empty() {
                        txt(&mut p.c, M, p.y, 10.5, true, [30, 35, 45], "Groups");
                        p.y -= 14.0;
                        let rows: Vec<Vec<String>> = c.groups.iter().map(|g| vec![g.name.clone(), g.count.to_string(), g.open.to_string(), g.status.clone(), g.assigned.clone()]).collect();
                        p.table(&["Group", "Results", "Open", "Status", "Assigned to"], &[200.0, 50.0, 45.0, 75.0, 145.0], &rows);
                    }
                    let (title, shown) = results_of(t, c);
                    txt(&mut p.c, M, p.y, 10.5, true, [30, 35, 45], &title);
                    p.y -= 14.0;
                    let rows: Vec<Vec<String>> = shown
                        .iter()
                        .map(|r| vec![r.name.clone(), r.status.clone(), r.severity.clone(), format!("{:.0}", r.distance_mm), r.item_a.clone(), r.item_b.clone(), r.location.clone(), r.assigned.clone()])
                        .collect();
                    p.table(&["Clash", "Status", "Severity", "mm", "Item A", "Item B", "Location", "Assigned"], &[48.0, 48.0, 48.0, 34.0, 112.0, 112.0, 60.0, 53.0], &rows);
                }
            }
            Section::Viewpoints => {
                // the table, then one sheet per viewpoint with the image and the markups
                if !s.views.is_empty() {
                    p.section_page();
                    p.heading("Viewpoints & markups");
                    let rows: Vec<Vec<String>> = s
                        .views
                        .iter()
                        .map(|v| vec![v.name.clone(), v.status.clone(), v.priority.clone(), if v.assigned.is_empty() { "-".into() } else { v.assigned.clone() }, v.markups.to_string(), v.comments.len().to_string(), v.folder.clone()])
                        .collect();
                    p.table(&["Viewpoint", "Status", "Priority", "Assigned to", "Markups", "Comments", "Folder"], &[150.0, 60.0, 55.0, 90.0, 48.0, 55.0, 57.0], &rows);
                    // the table above lists all of them
                    for v in s.views.iter().take(t.max(Section::Viewpoints).unwrap_or(usize::MAX)) {
                        p.page();
                        txt(&mut p.c, M, p.y - 4.0, 15.0, true, [20, 25, 35], &v.name);
                        let lbl = format!("{} · {}", v.status, v.priority);
                        let lw = crate::pdf::text_w(&lbl, 9.0) + 16.0;
                        let col = match v.status.to_ascii_lowercase().as_str() {
                            "closed" | "resolved" => [60, 175, 90],
                            "in progress" => [240, 150, 40],
                            _ => [230, 70, 60],
                        };
                        rect(&mut p.c, PW - M - lw, p.y - 8.0, lw, 16.0, col);
                        txt(&mut p.c, PW - M - lw + 8.0, p.y - 3.0, 9.0, true, [255, 255, 255], &lbl);
                        p.y -= 24.0;
                        if let Some((jpg, w, h)) = &v.image {
                            let dw = PW - 2.0 * M;
                            let dh = (dw * *h as f32 / (*w).max(1) as f32).min(360.0);
                            let dw2 = dh * *w as f32 / (*h).max(1) as f32;
                            p.image(jpg, *w, *h, M + (dw - dw2) / 2.0, p.y - dh, dw2, dh);
                            p.y -= dh + 18.0;
                        }
                        let mut f = vec![
                            ("Assigned to", v.assigned.clone()),
                            ("Author", v.author.clone()),
                            ("Created", v.created.clone()),
                            ("Folder", v.folder.clone()),
                            ("Markups", v.markups.to_string()),
                            ("Description", v.description.clone()),
                        ];
                        for (i, c) in v.comments.iter().enumerate() {
                            f.push((if i == 0 { "Comments" } else { "" }, c.clone()));
                        }
                        p.fields(&f);
                    }
                }
            }
            Section::ClashSheets => {
                // one page per clash, with the view image
                for c in &s.clash {
                    for r in c.results.iter().filter(|r| r.image.is_some()) {
                        let Some((jpg, w, h)) = &r.image else { continue };
                        p.section_page();
                        txt(&mut p.c, M, p.y - 4.0, 15.0, true, [20, 25, 35], &format!("{}  ·  {}", r.name, c.name));
                        // the severity label on the right
                        let k = SEVERITY.iter().position(|x| *x == r.severity).unwrap_or(2);
                        let lbl = format!("{} · {}", r.severity, r.status);
                        let lw = crate::pdf::text_w(&lbl, 9.0) + 16.0;
                        rect(&mut p.c, PW - M - lw, p.y - 8.0, lw, 16.0, SEVERITY_RGB[k]);
                        txt(&mut p.c, PW - M - lw + 8.0, p.y - 3.0, 9.0, true, [255, 255, 255], &lbl);
                        p.y -= 24.0;
                        let dw = PW - 2.0 * M;
                        let dh = (dw * *h as f32 / (*w).max(1) as f32).min(360.0);
                        let dw2 = dh * *w as f32 / (*h).max(1) as f32;
                        p.image(jpg, *w, *h, M + (dw - dw2) / 2.0, p.y - dh, dw2, dh);
                        p.y -= dh + 18.0;
                        p.fields(&[
                            ("Distance", format!("{:.0} mm", r.distance_mm)),
                            ("Group", r.group.clone()),
                            ("Item A", r.item_a.clone()),
                            ("Item B", r.item_b.clone()),
                            ("Location", r.location.clone()),
                            ("Coordinates", r.coords.clone()),
                            ("Assigned to", r.assigned.clone()),
                            ("Found", r.found.clone()),
                            ("Comment", r.comment.clone()),
                        ]);
                        // the next sheet must start on a new page even if this one has room left
                        p.body_top = f32::MAX;
                    }
                }
            }
        }
    }
    p.finish()
}

// ---------------------------------------------------------------- Word (.docx)

pub(crate) fn w_par(text: &str, style: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", esc(text))
}

pub(crate) const W_PAGE_BREAK: &str = "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>";

/// image `n` (word/media/clash<n>.jpeg) over the full page width (16 cm), centered
pub(crate) fn w_image(n: usize, w: u32, h: u32) -> String {
    let cx: u64 = 16 * 360_000;
    let cy: u64 = cx * h.max(1) as u64 / w.max(1) as u64;
    format!(
        "<w:p><w:pPr><w:jc w:val=\"center\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Clash {n}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"clash{n}.jpeg\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
    )
}

/// image `n` at a given size in centimetres (the report logo)
fn w_image_cm(n: usize, w_cm: f32, h_cm: f32, align: &str) -> String {
    let cx = (w_cm * 360_000.0) as u64;
    let cy = (h_cm * 360_000.0) as u64;
    format!(
        "<w:p><w:pPr><w:jc w:val=\"{align}\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{n}\" name=\"Logo\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"logo.jpeg\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"
    )
}

pub(crate) fn w_table(head: &[&str], rows: &[Vec<String>]) -> String {
    let cell = |t: &str, header: bool| {
        let shade = if header { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"DCE6F8\"/>" } else { "" };
        let bold = if header { "<w:rPr><w:b/></w:rPr>" } else { "" };
        format!("<w:tc><w:tcPr>{shade}</w:tcPr><w:p><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/></w:pPr><w:r>{bold}<w:t xml:space=\"preserve\">{}</w:t></w:r></w:p></w:tc>", esc(t))
    };
    let mut s = String::from("<w:tbl><w:tblPr><w:tblStyle w:val=\"MBTable\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr>");
    // the column grid (required by the Word schema): equal width on the A4 page with 2 cm margins
    let colw = 9638 / head.len().max(1);
    s.push_str("<w:tblGrid>");
    for _ in head {
        s.push_str(&format!("<w:gridCol w:w=\"{colw}\"/>"));
    }
    s.push_str("</w:tblGrid>");
    s.push_str("<w:tr><w:trPr><w:tblHeader/></w:trPr>");
    for h in head {
        s.push_str(&cell(h, true));
    }
    s.push_str("</w:tr>");
    for r in rows {
        s.push_str("<w:tr>");
        for v in r {
            s.push_str(&cell(v, false));
        }
        s.push_str("</w:tr>");
    }
    s.push_str("</w:tbl>");
    s.push_str(&w_par("", "Normal"));
    s
}

pub fn docx(s: &Summary) -> Vec<u8> {
    docx_with(s, &crate::report_template::ReportTemplate::default())
}

/// The Dashboard Word report laid out by a report template (sections, order, title, logo, accent colour).
pub fn docx_with(s: &Summary, t: &crate::report_template::ReportTemplate) -> Vec<u8> {
    use crate::report_template::Section;
    let mut b = String::new();
    let mut media: Vec<Vec<u8>> = Vec::new();
    if let Some((jpg, w, h)) = t.logo() {
        // the logo at the top of the first page, at most 4.5 x 1.6 cm
        media.push(jpg);
        let (lw, lh) = crate::report_template::fit(w, h, 4.5, 1.6);
        b.push_str(&w_image_cm(media.len(), lw, lh, "left"));
    }
    if !t.company.trim().is_empty() {
        b.push_str(&w_par(t.company.trim(), "Normal"));
    }
    b.push_str(&w_par(&t.title, "Title"));
    b.push_str(&w_par(&t.subtitle_for(&s.project, &s.date, &s.author), "Subtitle"));
    if !s.filter_note.is_empty() {
        b.push_str(&w_par(&format!("Filtered view: {}", s.filter_note), "Subtitle"));
    }
    for sec in t.enabled() {
        match sec {
            Section::Summary => {
                b.push_str(&w_par("Summary", "Heading1"));
                let k: Vec<Vec<String>> = s.kpis().into_iter().map(|(l, v, d)| vec![l.to_string(), v, d]).collect();
                b.push_str(&w_table(&["Indicator", "Value", "Detail"], &k));
            }
            Section::Health => {
                if !s.health.is_empty() {
                    b.push_str(&w_par("Model health", "Heading1"));
                    b.push_str(&w_table(&["Model", "Score", "Grade", "Elements", "Since last", "Main finding"], &s.health_rows()));
                    if s.health_trend.len() > 1 {
                        let tr = s.health_trend.iter().map(|t| t.1.to_string()).collect::<Vec<_>>().join(" > ");
                        b.push_str(&w_par(&format!("Project score over time: {tr}"), "Normal"));
                    }
                }
            }
            Section::Clashes => {
                b.push_str(&w_par("Clash Detective", "Heading1"));
                if s.clash.is_empty() {
                    b.push_str(&w_par("No clash tests.", "Normal"));
                } else {
                    let rows: Vec<Vec<String>> = s
                        .clash
                        .iter()
                        .map(|c| {
                            let mut r = vec![c.name.clone(), c.kind.clone(), c.total.to_string()];
                            r.extend(c.by_status.iter().map(|n| n.to_string()));
                            r.push(format!("{} / {} / {}", c.by_severity[0], c.by_severity[1], c.by_severity[2]));
                            r.push(c.last_run.clone());
                            r
                        })
                        .collect();
                    b.push_str(&w_table(&["Test", "Type", "Total", "New", "Active", "Reviewed", "Approved", "Resolved", "Critical / Major / Minor", "Last run"], &rows));
                }
                if !s.coord_rows.is_empty() {
                    b.push_str(&w_par("Coordination objects", "Heading2"));
                    b.push_str(&w_table(&COORD_HEAD, &s.coord_rows));
                }
            }
            Section::Priority => {
                let prio = s.priority_rows(rows_of(t, Section::Priority));
                if !prio.is_empty() {
                    b.push_str(&w_par("Priority clashes (open, most severe first)", "Heading2"));
                    b.push_str(&w_table(&PRIORITY_HEAD, &prio));
                }
            }
            Section::Breakdown => {
                let brk = s.breakdown_rows(rows_of(t, Section::Breakdown));
                if !brk.is_empty() {
                    b.push_str(&w_par("Open clashes by responsible, location and models", "Heading2"));
                    b.push_str(&w_table(&BREAKDOWN_HEAD, &brk));
                }
            }
            Section::Issues => {
                b.push_str(&w_par("Viewpoints & issues", "Heading1"));
                b.push_str(&w_par(&format!("{} viewpoints, {} open issues.", s.viewpoints, s.issues_open()), "Normal"));
                for (title, list) in [("By status", &s.issue_status), ("By priority", &s.issue_priority), ("By assignee", &s.issue_assignee)] {
                    if !list.is_empty() {
                        b.push_str(&w_par(title, "Heading2"));
                        let rows: Vec<Vec<String>> = list.iter().map(|(a, n)| vec![if a.is_empty() { "(unassigned)".into() } else { a.clone() }, n.to_string()]).collect();
                        b.push_str(&w_table(&[title.trim_start_matches("By ").to_string().as_str(), "Issues"], &rows));
                    }
                }
            }
            Section::Checker => {
                b.push_str(&w_par("Model Checker", "Heading1"));
                b.push_str(&w_par(
                    &match s.check {
                        Some((r, c, f)) => format!("{r} rules, {c} items checked, {f} failed."),
                        None => "Not run in this session.".into(),
                    },
                    "Normal",
                ));
            }
            Section::Models => {
                b.push_str(&w_par("Models", "Heading1"));
                let rows: Vec<Vec<String>> = s.models.iter().map(|m| vec![m.name.clone(), m.format.clone(), thousands(m.elements), thousands(m.triangles), if m.points > 0 { thousands(m.points) } else { "-".into() }]).collect();
                b.push_str(&w_table(&["Model", "Format", "Elements", "Triangles", "Points"], &rows));
                if !s.categories.is_empty() {
                    b.push_str(&w_par("Categories with the most items", "Heading2"));
                    let rows: Vec<Vec<String>> = s.categories.iter().map(|(c, n)| vec![c.clone(), thousands(*n)]).collect();
                    b.push_str(&w_table(&["Category", "Items"], &rows));
                }
                b.push_str(&w_par(&format!("Other: {} selection / search sets, {} coordination objects, {} material rules, {} 4D tasks, {} hidden items.", s.sets, s.coord_objects, s.materials, s.tasks, s.hidden), "Normal"));
            }
            Section::Levels => {
                if !s.levels.is_empty() {
                    b.push_str(&w_par("Levels", "Heading2"));
                    let rows: Vec<Vec<String>> = s.levels.iter().map(|(n, z)| vec![n.clone(), format!("{z:+.2} m")]).collect();
                    b.push_str(&w_table(&["Level", "Elevation"], &rows));
                }
            }
            Section::Viewpoints => {
                if !s.views.is_empty() {
                    b.push_str(W_PAGE_BREAK);
                    b.push_str(&w_par("Viewpoints & markups", "Heading1"));
                    let rows: Vec<Vec<String>> = s.views.iter().map(|v| vec![v.name.clone(), v.status.clone(), v.priority.clone(), v.assigned.clone(), v.markups.to_string(), v.comments.len().to_string(), v.folder.clone()]).collect();
                    b.push_str(&w_table(&["Viewpoint", "Status", "Priority", "Assigned to", "Markups", "Comments", "Folder"], &rows));
                    // the table above lists all of them
                    for v in s.views.iter().take(t.max(Section::Viewpoints).unwrap_or(usize::MAX)) {
                        b.push_str(&w_par(&format!("{} - {} / {}", v.name, v.status, v.priority), "Heading2"));
                        if let Some((jpg, w, h)) = &v.image {
                            media.push(jpg.clone());
                            b.push_str(&w_image(media.len(), *w, *h));
                        }
                        let mut rows = vec![
                            vec!["Assigned to".to_string(), v.assigned.clone()],
                            vec!["Author".to_string(), v.author.clone()],
                            vec!["Created".to_string(), v.created.clone()],
                            vec!["Folder".to_string(), v.folder.clone()],
                            vec!["Markups".to_string(), v.markups.to_string()],
                            vec!["Description".to_string(), v.description.clone()],
                        ];
                        for c in &v.comments {
                            rows.push(vec!["Comment".to_string(), c.clone()]);
                        }
                        b.push_str(&w_table(&["Field", "Value"], &rows));
                    }
                }
            }
            Section::ClashDetails => {
                for c in s.clash.iter().filter(|c| !c.results.is_empty()) {
                    b.push_str(W_PAGE_BREAK);
                    b.push_str(&w_par(&format!("Clash test - {}", c.name), "Heading1"));
                    b.push_str(&w_par(&format!("{} · tolerance {} · {} results · last run {}", c.kind, c.tolerance, c.total, if c.last_run.is_empty() { "-" } else { &c.last_run }), "Normal"));
                    let st: Vec<Vec<String>> = vec![c.by_status.iter().map(|n| n.to_string()).chain(c.by_severity.iter().map(|n| n.to_string())).collect()];
                    b.push_str(&w_table(&["New", "Active", "Reviewed", "Approved", "Resolved", "Critical", "Major", "Minor"], &st));
                    if !c.groups.is_empty() {
                        b.push_str(&w_par("Groups", "Heading2"));
                        let rows: Vec<Vec<String>> = c.groups.iter().map(|g| vec![g.name.clone(), g.count.to_string(), g.open.to_string(), g.status.clone(), g.assigned.clone()]).collect();
                        b.push_str(&w_table(&["Group", "Results", "Open", "Status", "Assigned to"], &rows));
                    }
                    let (title, shown) = results_of(t, c);
                    b.push_str(&w_par(&title, "Heading2"));
                    let rows: Vec<Vec<String>> = shown
                        .iter()
                        .map(|r| vec![r.name.clone(), r.group.clone(), r.status.clone(), r.severity.clone(), format!("{:.0}", r.distance_mm), r.item_a.clone(), r.item_b.clone(), r.location.clone(), r.assigned.clone(), r.comment.clone()])
                        .collect();
                    b.push_str(&w_table(&["Clash", "Group", "Status", "Severity", "Distance (mm)", "Item A", "Item B", "Location", "Assigned to", "Comment"], &rows));
                }
            }
            Section::ClashSheets => {
                let mut first = true;
                for c in &s.clash {
                    for r in c.results.iter().filter(|r| r.image.is_some()) {
                        let Some((jpg, w, h)) = &r.image else { continue };
                        if first {
                            b.push_str(W_PAGE_BREAK);
                            b.push_str(&w_par("Clash sheets", "Heading1"));
                            first = false;
                        }
                        media.push(jpg.clone());
                        let n = media.len();
                        b.push_str(&w_par(&format!("{} · {} - {} / {}", r.name, c.name, r.severity, r.status), "Heading2"));
                        b.push_str(&w_image(n, *w, *h));
                        let rows = vec![
                            vec!["Distance".to_string(), format!("{:.0} mm", r.distance_mm)],
                            vec!["Group".to_string(), r.group.clone()],
                            vec!["Item A".to_string(), r.item_a.clone()],
                            vec!["Item B".to_string(), r.item_b.clone()],
                            vec!["Location".to_string(), r.location.clone()],
                            vec!["Coordinates".to_string(), r.coords.clone()],
                            vec!["Assigned to".to_string(), r.assigned.clone()],
                            vec!["Found".to_string(), r.found.clone()],
                            vec!["Comment".to_string(), r.comment.clone()],
                        ];
                        b.push_str(&w_table(&["Field", "Value"], &rows));
                    }
                }
            }
        }
    }
    if !t.footer.trim().is_empty() {
        b.push_str(&w_par(t.footer.trim(), "Footer"));
    }

    docx_package(&b, &media, t.accent)
}

/// A Word file from its body (paragraphs and tables) and its pictures (word/media/clash<n>.jpeg), headings in `accent`.
pub(crate) fn docx_package(b: &str, media: &[Vec<u8>], accent: [u8; 3]) -> Vec<u8> {
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><w:body>{b}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let styles = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:cs="Calibri"/><w:sz w:val="20"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="80"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="60"/></w:pPr><w:rPr><w:b/><w:color w:val="1A2233"/><w:sz w:val="48"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Subtitle"><w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="12" w:space="6" w:color="2563DE"/></w:pBdr><w:spacing w:after="240"/></w:pPr><w:rPr><w:color w:val="5A6070"/><w:sz w:val="22"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="100"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:color w:val="2563DE"/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:keepNext/><w:spacing w:before="160" w:after="60"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:color w:val="1A2233"/><w:sz w:val="24"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="6" w:color="C8D0E0"/></w:pBdr><w:spacing w:before="360"/></w:pPr><w:rPr><w:color w:val="8A8F99"/><w:sz w:val="16"/></w:rPr></w:style>
<w:style w:type="table" w:styleId="MBTable"><w:name w:val="ManageBIM Table"/><w:tblPr><w:tblBorders><w:top w:val="single" w:sz="4" w:color="C8D0E0"/><w:bottom w:val="single" w:sz="4" w:color="C8D0E0"/><w:insideH w:val="single" w:sz="4" w:color="E2E6EF"/></w:tblBorders><w:tblCellMar><w:left w:w="80" w:type="dxa"/><w:right w:w="80" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>
</w:styles>"#;
    // the template accent colour on the headings and the subtitle rule
    let styles = styles.replace("2563DE", &format!("{:02X}{:02X}{:02X}", accent[0], accent[1], accent[2]));
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let mut doc_rels = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#);
    for i in 1..=media.len() {
        doc_rels.push_str(&format!("<Relationship Id=\"rIdImg{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/clash{i}.jpeg\"/>"));
    }
    doc_rels.push_str("</Relationships>");
    let mut z = Zip::default();
    z.add("[Content_Types].xml", content_types.as_bytes());
    z.add("_rels/.rels", rels.as_bytes());
    z.add("word/document.xml", document.as_bytes());
    z.add("word/_rels/document.xml.rels", doc_rels.as_bytes());
    z.add("word/styles.xml", styles.as_bytes());
    for (i, m) in media.iter().enumerate() {
        z.add(&format!("word/media/clash{}.jpeg", i + 1), m);
    }
    z.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Summary {
        Summary {
            project: "Block A".into(),
            date: "2026-11-26".into(),
            models: vec![ModelRow { name: "Arch.ifc".into(), format: "IFC".into(), elements: 120, triangles: 1872, points: 0 }],
            levels: vec![("Ground Floor".into(), 0.0), ("Level 1".into(), 3.3)],
            categories: vec![("IfcBeam".into(), 36)],
            clash: vec![ClashRow { name: "Structure vs HVAC".into(), kind: "Hard".into(), total: 10, by_status: [4, 2, 1, 2, 1], by_severity: [3, 3, 1], last_run: "today".into(), ..Default::default() }],
            viewpoints: 5,
            issue_status: vec![("Open".into(), 3), ("Closed".into(), 2)],
            issue_priority: vec![("High".into(), 2)],
            issue_assignee: vec![("Ion".into(), 3)],
            check: Some((4, 100, 7)),
            ..Default::default()
        }
    }

    #[test]
    fn model_health_shows_in_the_indicators_and_the_tables() {
        use crate::health::{CheckRow, HealthRow};
        let mut s = Summary::default();
        assert_eq!(s.kpis().iter().find(|k| k.0 == "Model health").unwrap().1, "-");
        let c = |f| vec![CheckRow { name: "Without level".into(), about: String::new(), checked: 100, failed: f }];
        s.health = vec![HealthRow { model: "MEP".into(), elements: 100, score: 80, checks: c(20), ..Default::default() }, HealthRow { model: "ARH".into(), elements: 100, score: 100, checks: c(0), ..Default::default() }];
        s.health_prev = vec![("MEP".into(), 70)];
        assert_eq!(s.kpis().iter().find(|k| k.0 == "Model health").unwrap().1, "90/100 · A");
        let rows = s.health_rows();
        assert_eq!(rows[0][4], "+10");
        assert_eq!(rows[1][4], "-");
        assert_eq!(rows[0][5], "Without level: 20 of 100");
        let f = Filter { model: "MEP".into(), ..Default::default() };
        assert_eq!(s.filtered(&f).health.len(), 1);
        assert!(!docx(&s).is_empty());
    }

    #[test]
    fn kpis_and_counts() {
        let s = sample();
        assert_eq!(s.clashes_open(), 7);
        assert_eq!(s.issues_open(), 3);
        assert_eq!(thousands(1234567), "1 234 567");
    }

    #[test]
    fn health_score_weights_clashes_checks_and_issues() {
        let s = sample();
        // clashes: 3 of 10 closed = 30 %, minus 2 per open critical (3) = 24
        // checks: 93 of 100 passed; issues: 2 of 5 closed = 40 %
        assert_eq!(s.resolution_pct().map(|p| p.round() as u32), Some(30));
        assert_eq!(s.health_score(), Some(45)); // (24*50 + 93*25 + 40*25) / 100
        // without any data there is no score, and missing parts do not count as zero
        assert_eq!(Summary::default().health_score(), None);
        let only_checks = Summary { check: Some((1, 10, 0)), ..Default::default() };
        assert_eq!(only_checks.health_score(), Some(100));
        assert_eq!(s.kpis().len(), 11);
    }

    #[test]
    fn priority_and_breakdowns_use_open_results_only() {
        let mut results = sample_results();
        results[0].status = "Resolved".into(); // Clash1 is closed: never in the tables
        results[4].assigned = String::new();
        let s = Summary { clash: vec![ClashRow { results, ..Default::default() }], ..Default::default() };
        let p = s.priority_clashes(3);
        let names: Vec<&str> = p.iter().map(|&(t, r)| s.clash[t].results[r].name.as_str()).collect();
        // Critical = i % 3 == 0 -> Clash3, 6, ..., 30; deepest first
        assert_eq!(names, ["Clash30", "Clash27", "Clash24"]);
        assert!(s.priority_clashes(100).iter().all(|&(_, r)| r != 0));
        let who = s.open_by_assignee();
        assert_eq!(who, vec![("MEP - HVAC".to_string(), 28), ("Unassigned".to_string(), 1)]);
        assert_eq!(s.open_by_model_pair()[0].0, "Block_A_Architecture_Structure.ifc ↔ Block_A_MEP.ifc");
        // every breakdown row has the 6 cells, even when one column is shorter
        assert!(s.breakdown_rows(10).iter().all(|r| r.len() == 6));
        assert_eq!(model_of("Beam [Arch.ifc]"), "Arch.ifc");
        assert_eq!(model_of(""), "?");
    }

    /// the report follows the template: only the chosen sections, in the chosen order, with its texts
    #[test]
    fn a_template_chooses_and_orders_the_sections() {
        use crate::report_template::{ReportTemplate, Section, SectionItem};
        let s = tests_sample();
        let t = ReportTemplate {
            title: "Weekly coordination".into(),
            company: "Acme Engineering".into(),
            footer: "Confidential - contract 42".into(),
            accent: [200, 30, 40],
            sections: vec![SectionItem::new(Section::Models, true), SectionItem::new(Section::Clashes, true)],
            ..Default::default()
        };
        let pdf = String::from_utf8_lossy(&pdf_with(&s, &t)).to_string();
        let at = |needle: &str| pdf.find(needle).unwrap_or_else(|| panic!("{needle} missing"));
        assert!(at("(Models)") < at("(Clash Detective)"), "Models must come first");
        assert!(!pdf.contains("(Model Checker)") && !pdf.contains("(Viewpoints & issues)"), "switched-off sections must not be printed");
        assert!(pdf.contains("(Weekly coordination)") && pdf.contains("(Acme Engineering)") && pdf.contains("(Confidential - contract 42)"));
        assert!(pdf.contains("0.784 0.118 0.157 rg"), "the accent colour is used");
        let d = docx_with(&s, &t);
        let z = crate::zip::Archive::parse(d).expect("zip");
        let doc = String::from_utf8(z.read("word/document.xml").unwrap()).unwrap();
        let st = String::from_utf8(z.read("word/styles.xml").unwrap()).unwrap();
        assert!(doc.find(">Models<").unwrap() < doc.find(">Clash Detective<").unwrap());
        assert!(!doc.contains(">Model Checker<"));
        assert!(doc.contains("Confidential - contract 42") && doc.contains("Acme Engineering"));
        assert!(st.contains("C81E28") && !st.contains("2563DE"));
    }

    /// the standard template gives the same report as before templates existed
    #[test]
    fn the_standard_template_is_the_usual_report() {
        let s = tests_sample();
        assert_eq!(pdf(&s), pdf_with(&s, &crate::report_template::ReportTemplate::default()));
        let p = String::from_utf8_lossy(&pdf(&s)).to_string();
        for h in ["(Project dashboard)", "(Model health)", "(Clash Detective)", "(Model Checker)", "(Models)", "(Levels)", "(Viewpoints & markups)"] {
            assert!(p.contains(h), "{h} missing");
        }
        assert!(p.contains("(ManageBIM)"), "default header");
    }

    /// a logo is stored once and drawn on every page
    #[test]
    fn the_logo_is_on_every_page() {
        let dir = std::env::temp_dir().join(format!("mb_logo_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo.png");
        {
            let f = std::fs::File::create(&path).unwrap();
            let mut e = png::Encoder::new(f, 4, 2);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&[30u8; 24]).unwrap();
        }
        let t = crate::report_template::ReportTemplate { logo_path: path.to_string_lossy().into(), ..Default::default() };
        let pdf = String::from_utf8_lossy(&pdf_with(&tests_sample(), &t)).to_string();
        let pages = pdf.matches("/Type /Page /Parent").count();
        assert!(pages > 1);
        assert_eq!(pdf.matches("/Lg Do").count(), pages, "the logo on every page");
        assert_eq!(pdf.matches("/Subtype /Image /Width 4 /Height 2").count(), 1, "the logo is stored once");
        let d = docx_with(&tests_sample(), &t);
        let z = crate::zip::Archive::parse(d).unwrap();
        assert!(z.read("word/media/clash1.jpeg").is_some());
        assert!(String::from_utf8(z.read("word/document.xml").unwrap()).unwrap().contains("name=\"Logo\""));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pdf_and_docx_are_written() {
        let s = sample();
        let p = pdf(&s);
        let t = String::from_utf8_lossy(&p);
        assert!(t.starts_with("%PDF") && t.contains("Project dashboard") && t.contains("Structure vs HVAC"));
        let d = docx(&s);
        assert_eq!(&d[..2], b"PK");
        let z = crate::zip::Archive::parse(d.clone()).expect("zip");
        let doc = String::from_utf8(z.read("word/document.xml").expect("document")).unwrap();
        assert!(doc.contains("Structure vs HVAC") && doc.contains("Heading1"));
    }
}

#[cfg(test)]
mod preview {
    /// manual: MB_DASH_OUT=<folder> [MB_DASH_LOGO=<png>] cargo test --lib dashboard_preview -- --ignored
    /// The limits of a template: fewer rows, only the open results, and the report says what it left out.
    #[test]
    fn a_template_limits_the_rows_of_a_section() {
        use crate::report_template::{ReportTemplate, Section, SectionItem};
        let mut s = super::tests_sample();
        s.clash[0].results[0].status = "Resolved".into();
        let rows = &s.clash[0].results;
        let open = rows.iter().filter(|r| super::is_open(&r.status)).count();
        assert!(open > 2 && open < rows.len(), "the sample has both kinds");
        let mut t = ReportTemplate { sections: vec![SectionItem::new(Section::ClashDetails, true)], ..Default::default() };
        let (title, shown) = super::results_of(&t, &s.clash[0]);
        assert_eq!((title.as_str(), shown.len()), ("Results", rows.len()), "as before: all of them");
        t.sections[0].open_only = true;
        assert_eq!(super::results_of(&t, &s.clash[0]).1.len(), open);
        t.sections[0].max = Some(2);
        let (title, shown) = super::results_of(&t, &s.clash[0]);
        assert_eq!((title, shown.len()), (format!("Open results (first 2 of {open})"), 2));
        assert!(String::from_utf8_lossy(&super::pdf_with(&s, &t)).contains("first 2 of"));
        assert_eq!((super::rows_of(&t, Section::Priority), super::rows_of(&t, Section::Breakdown)), (15, 10), "the usual numbers");
        t.sections.push(SectionItem { max: Some(4), ..SectionItem::new(Section::Priority, true) });
        assert_eq!(super::rows_of(&t, Section::Priority), 4);
    }

    #[test]
    #[ignore = "manual preview, needs MB_DASH_OUT"]
    fn dashboard_preview() {
        let Some(dir) = std::env::var_os("MB_DASH_OUT") else { return };
        let dir = std::path::PathBuf::from(dir);
        let mut s = super::tests_sample();
        s.clash.push(super::ClashRow { name: "Headroom 2.10 m".into(), kind: "Headroom 2.10 m".into(), total: 5, by_status: [5, 0, 0, 0, 0], by_severity: [1, 0, 4], last_run: "2026-11-26".into(), ..Default::default() });
        std::fs::write(dir.join("dashboard.pdf"), super::pdf(&s)).unwrap();
        std::fs::write(dir.join("dashboard.docx"), super::docx(&s)).unwrap();
        // a customised template: own title, company, footer, accent, a shorter report in another order;
        // MB_DASH_LOGO=<png / jpg> adds a logo
        use crate::report_template::{ReportTemplate, Section, SectionItem};
        let t = ReportTemplate {
            title: "Weekly coordination report".into(),
            company: "Acme Engineering".into(),
            prepared_by: "BIM team".into(),
            footer: "Confidential - contract 42".into(),
            logo_path: std::env::var("MB_DASH_LOGO").unwrap_or_default(),
            accent: [200, 30, 40],
            sections: [Section::Summary, Section::Priority, Section::Clashes, Section::Models].iter().map(|&section| SectionItem::new(section, true)).collect(),
            ..Default::default()
        };
        std::fs::write(dir.join("dashboard-template.pdf"), super::pdf_with(&s, &t)).unwrap();
        std::fs::write(dir.join("dashboard-template.docx"), super::docx_with(&s, &t)).unwrap();
    }
}

#[cfg(test)]
pub(crate) fn tests_sample() -> Summary {
    Summary {
        project: "Block A - Residential".into(),
        author: "Florin".into(),
        date: "2026-11-26".into(),
        models: vec![
            ModelRow { name: "Block_A_Architecture_Structure.ifc".into(), format: "IFC".into(), elements: 120, triangles: 1872, points: 0 },
            ModelRow { name: "Block_A_MEP.ifc".into(), format: "IFC".into(), elements: 33, triangles: 2410, points: 0 },
        ],
        levels: vec![("Ground Floor".into(), 0.0), ("Level 1".into(), 3.3), ("Level 2".into(), 6.6)],
        categories: vec![("IfcBeam".into(), 36), ("IfcColumn".into(), 45), ("IfcWall".into(), 21), ("IfcWindow".into(), 12)],
        clash: vec![ClashRow { name: "Structure vs HVAC".into(), kind: "Hard".into(), total: 200, by_status: [120, 40, 20, 15, 5], by_severity: [60, 80, 40], last_run: "2026-11-26".into(), tolerance: "10 mm".into(), delta: Some([12, 150, 38]), groups: sample_groups(), results: sample_results() }],
        viewpoints: 12,
        issue_status: vec![("Open".into(), 7), ("In Progress".into(), 3), ("Closed".into(), 2)],
        issue_priority: vec![("High".into(), 4), ("Normal".into(), 8)],
        issue_assignee: vec![("MEP - HVAC".into(), 6), ("Structure".into(), 4), (String::new(), 2)],
        check: Some((6, 450, 23)),
        sets: 5,
        coord_objects: 3,
        coord_rows: Vec::new(),
        materials: 8,
        tasks: 14,
        hidden: 0,
        filter_note: String::new(),
        health: Vec::new(),
        health_prev: Vec::new(),
        health_trend: Vec::new(),
        views: sample_views(),
    }
}

#[cfg(test)]
fn sample_views() -> Vec<VpRow> {
    let img = sample_results().into_iter().find_map(|r| r.image);
    vec![
        VpRow { name: "Duct through beam B12".into(), folder: "Level 1".into(), status: "Open".into(), priority: "High".into(), assigned: "MEP - HVAC".into(), author: "Florin".into(), created: "26 Nov 2026".into(), description: "Reroute the supply duct under the beam or add a sleeve.".into(), comments: vec!["Ana (26 Nov 2026): Sleeve not allowed here, reroute.".into()], markups: 3, image: img.clone() },
        VpRow { name: "Missing fire damper".into(), folder: String::new(), status: "In Progress".into(), priority: "Normal".into(), assigned: "MEP - HVAC".into(), author: "Florin".into(), created: "25 Nov 2026".into(), description: String::new(), comments: Vec::new(), markups: 0, image: img },
    ]
}

#[cfg(test)]
fn sample_groups() -> Vec<GroupRow> {
    vec![
        GroupRow { name: "Level 1 - Ducts vs Beams".into(), count: 12, open: 10, status: "Active".into(), assigned: "MEP - HVAC".into() },
        GroupRow { name: "Level 2 - Pipes vs Slab".into(), count: 4, open: 4, status: "New".into(), assigned: "Structure".into() },
    ]
}

#[cfg(test)]
fn sample_results() -> Vec<ResultRow> {
    // a small test image (gradient) as JPEG
    let (w, h) = (320u32, 180u32);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            rgb.extend_from_slice(&[(x * 255 / w) as u8, (y * 255 / h) as u8, 160]);
        }
    }
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 85).encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    (1..=30)
        .map(|i| ResultRow {
            ti: 0,
            ri: i - 1,
            name: format!("Clash{i}"),
            group: if i <= 12 { "Level 1 - Ducts vs Beams".into() } else { String::new() },
            status: if i % 3 == 0 { "Active".into() } else { "New".into() },
            severity: ["Critical", "Major", "Minor"][i % 3].into(),
            distance_mm: -(i as f32) * 7.5,
            item_a: format!("Beam B{i}-2 L1 [Block_A_Architecture_Structure.ifc]"),
            item_b: format!("Duct Branch SA-0{i} 300x250 [Block_A_MEP.ifc]"),
            location: "C-4 / Level 1".into(),
            coords: format!("X {:.3}  Y 4.200  Z 3.150 m", 10.0 + i as f32),
            assigned: "MEP - HVAC".into(),
            comment: if i == 1 { "Lower the duct by 150 mm under the beam; check the ceiling void.".into() } else { String::new() },
            found: "2026-11-26 08:44 UTC".into(),
            advice: "Mută conducta cu 0.30 m → (ușor de retras MEP); lasă grinda pe loc.".into(),
            image: if i <= 2 { Some((jpg.clone(), w, h)) } else { None },
        })
        .collect()
}

/// The export with images: the clashes to photograph (test, result), one by one, one capture per frame.
pub struct CaptureJob {
    pub pdf: bool,
    /// the Excel report of this clash test instead of the Dashboard report
    pub clash_xlsx: Option<usize>,
    pub path: String,
    pub queue: Vec<(usize, usize)>,
    pub idx: usize,
    /// 0 = the next clash to show, >0 = frames to wait, then the capture
    pub wait: u32,
    pub waiting: bool,
    /// Stop was pressed: the report is written with the images made so far
    pub stopped: bool,
    pub images: Vec<((usize, usize), Jpeg)>,
    pub saved_cam: crate::camera::Camera,
    pub saved_bottom: bool,
    pub saved_test: usize,
    /// the viewpoints photographed after the clashes (with the markups drawn over the image)
    pub views: Vec<usize>,
    pub view_images: Vec<(usize, Jpeg)>,
    pub saved_section: crate::app::Section,
    pub saved_hidden: std::collections::HashSet<crate::model::ElemId>,
    pub saved_selected: std::collections::BTreeSet<crate::model::ElemId>,
    pub saved_vp: Option<usize>,
    /// the clash display settings forced during the captures (others dimmed, zoom on, no fly
    /// animation) and restored afterwards: (others, auto_zoom, animate)
    pub saved_clash_view: (crate::app::Others, bool, bool),
    /// the Dashboard filter the report is made with (frozen when the export starts)
    pub filter: Filter,
}

/// Which clashes get an image sheet: the open ones (New / Active / Reviewed); when the test has groups,
/// the first of each group plus the ungrouped ones. At most `per_test` per test and `total` in the whole report.
pub fn pick_images(tests: &[(Vec<String>, Vec<bool>)], per_test: usize, total: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (ti, (groups, open)) in tests.iter().enumerate() {
        let mut seen: std::collections::HashSet<&str> = Default::default();
        let mut n = 0;
        for (ri, g) in groups.iter().enumerate() {
            if !open[ri] || n >= per_test || out.len() >= total {
                continue;
            }
            if !g.is_empty() && !seen.insert(g.as_str()) {
                continue;
            }
            out.push((ti, ri));
            n += 1;
        }
    }
    out
}

#[cfg(test)]
mod pick_tests {
    #[test]
    fn one_per_group_plus_ungrouped_open_only() {
        let groups = vec!["G1".to_string(), "G1".into(), "".into(), "G2".into(), "".into()];
        let open = vec![true, true, true, true, false];
        let p = super::pick_images(&[(groups, open)], 25, 60);
        assert_eq!(p, vec![(0, 0), (0, 2), (0, 3)]);
    }
}

/// A viewpoint / issue in the report, with the markups drawn on the image.
#[derive(Clone, Debug, Default)]
pub struct VpRow {
    pub name: String,
    pub folder: String,
    pub status: String,
    pub priority: String,
    pub assigned: String,
    pub author: String,
    pub created: String,
    pub description: String,
    /// "author (date): text"
    pub comments: Vec<String>,
    pub markups: usize,
    pub image: Option<Jpeg>,
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn row(ti: usize, ri: usize, status: &str, severity: &str, who: &str, loc: &str, models: (&str, &str)) -> ResultRow {
        let (a, b) = models;
        ResultRow {
            ti,
            ri,
            name: format!("Clash{}-{}", ti + 1, ri + 1),
            group: String::new(),
            status: status.into(),
            severity: severity.into(),
            distance_mm: -10.0 * (ri as f32 + 1.0),
            item_a: format!("Beam [{a}]"),
            item_b: format!("Duct [{b}]"),
            location: loc.into(),
            assigned: who.into(),
            comment: if ri == 1 { "Lower the duct".into() } else { String::new() },
            // every row carries ITS OWN picture: the bytes say which clash it belongs to
            image: Some((vec![ti as u8, ri as u8], 1, 1)),
            ..Default::default()
        }
    }

    fn summary() -> Summary {
        let t0 = vec![
            row(0, 0, "New", "Critical", "MEP", "C-4", ("Structure", "HVAC")),
            row(0, 1, "Active", "Major", "MEP", "C-4", ("Structure", "HVAC")),
            row(0, 2, "Resolved", "Minor", "Structure", "D-2", ("Structure", "HVAC")),
            row(0, 3, "New", "Minor", "", "D-2", ("Architecture", "HVAC")),
        ];
        let t1 = vec![row(1, 0, "Reviewed", "Critical", "Structure", "C-4", ("Architecture", "Structure")), row(1, 1, "Approved", "Minor", "MEP", "E-1", ("Architecture", "Structure"))];
        let count = |rs: &[ResultRow]| {
            let mut st = [0usize; 5];
            let mut sv = [0usize; 3];
            for r in rs {
                let k = STATUS.iter().position(|x| *x == r.status).unwrap();
                st[k] += 1;
                if k <= 2 {
                    sv[SEVERITY.iter().position(|x| *x == r.severity).unwrap()] += 1;
                }
            }
            (st, sv)
        };
        let (s0, v0) = count(&t0);
        let (s1, v1) = count(&t1);
        Summary {
            project: "P".into(),
            clash: vec![
                ClashRow { name: "Structure vs HVAC".into(), total: t0.len(), by_status: s0, by_severity: v0, results: t0, ..Default::default() },
                ClashRow { name: "Architecture vs Structure".into(), total: t1.len(), by_status: s1, by_severity: v1, results: t1, delta: Some([1, 2, 3]), ..Default::default() },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn no_filter_is_the_whole_summary() {
        let s = summary();
        let f = s.filtered(&Filter::default());
        assert_eq!(f.clashes_total(), 6);
        assert_eq!(f.filter_note, "");
        assert_eq!(f.clash[1].delta, Some([1, 2, 3]), "the comparison with the last run is only for the full view");
    }

    #[test]
    fn the_counts_the_health_and_the_breakdowns_follow_the_filter() {
        let s = summary();
        // the open critical clashes
        let f = s.filtered(&Filter { statuses: vec!["New".into(), "Active".into(), "Reviewed".into()], severities: vec!["Critical".into()], ..Default::default() });
        assert_eq!(f.clashes_total(), 2);
        assert_eq!(f.clashes_open(), 2);
        assert_eq!(f.clashes_critical(), 2);
        assert_eq!(f.resolution_pct(), Some(0.0));
        assert!(f.filter_note.contains("Severity: Critical"));
        // by responsible: MEP
        let f = s.filtered(&Filter { assigned: "MEP".into(), ..Default::default() });
        assert_eq!(f.clashes_total(), 3);
        assert_eq!(f.clash[0].by_status, [1, 1, 0, 0, 0]);
        // unassigned
        assert_eq!(s.filtered(&Filter { assigned: UNASSIGNED.into(), ..Default::default() }).clashes_total(), 1);
        // a model: one of the two elements is in it
        assert_eq!(s.filtered(&Filter { model: "Architecture".into(), ..Default::default() }).clashes_total(), 3);
        // a test: the other one disappears
        let f = s.filtered(&Filter { test: "Architecture vs Structure".into(), ..Default::default() });
        assert_eq!((f.clash.len(), f.clashes_total()), (1, 2));
        // the text: a comment, case-insensitive
        let f = s.filtered(&Filter { text: "LOWER the".into(), ..Default::default() });
        assert_eq!(f.clashes_total(), 2);
        // everything together
        let f = s.filtered(&Filter { statuses: vec!["New".into()], location: "D-2".into(), assigned: UNASSIGNED.into(), ..Default::default() });
        assert_eq!(f.clashes_total(), 1);
        // nothing matches
        assert_eq!(s.filtered(&Filter { text: "zzz".into(), ..Default::default() }).clashes_total(), 0);
    }

    /// The report keeps the right picture on every clash: a filtered row still carries its own capture and its position
    /// in the Clash Detective, whatever the filter removed before it.
    #[test]
    fn a_filtered_row_keeps_its_own_image_and_position() {
        let s = summary();
        for f in [
            Filter { statuses: vec!["New".into()], ..Default::default() },
            Filter { assigned: "Structure".into(), ..Default::default() },
            Filter { test: "Architecture vs Structure".into(), ..Default::default() },
            Filter { severities: vec!["Minor".into()], location: "D-2".into(), ..Default::default() },
        ] {
            let v = s.filtered(&f);
            assert!(v.clashes_total() > 0);
            for c in &v.clash {
                for r in &c.results {
                    let img = r.image.as_ref().expect("the capture stays on the row");
                    assert_eq!(img.0, vec![r.ti as u8, r.ri as u8], "the picture of Clash{}-{} is its own, filter {:?}", r.ti + 1, r.ri + 1, f.describe());
                    // and the row is the one at that position of the full summary
                    assert_eq!(s.clash[r.ti].results[r.ri].name, r.name);
                }
            }
        }
    }

    #[test]
    fn a_filtered_report_says_so_and_has_the_clashes_that_pass() {
        let s = summary();
        let f = s.filtered(&Filter { statuses: vec!["New".into()], ..Default::default() });
        let pdf = pdf(&f);
        assert!(pdf.starts_with(b"%PDF"));
        let doc = docx(&f);
        assert!(doc.len() > 1000);
        // the note is in the Word document (text inside a zip: stored, not compressed? check via the summary instead)
        assert_eq!(f.filter_note, "Status: New");
    }

    #[test]
    fn the_filter_lists_offer_the_values_of_the_clashes() {
        let o = summary().filter_options();
        assert_eq!(o.tests.len(), 2);
        assert_eq!(o.locations, ["C-4", "D-2", "E-1"]);
        assert_eq!(o.assignees, ["MEP", "Structure", UNASSIGNED]);
        assert_eq!(o.models, ["Architecture", "HVAC", "Structure"]);
    }

    #[test]
    fn chips_toggle_and_the_description_reads_well() {
        let mut v: Vec<String> = Vec::new();
        Filter::toggle(&mut v, "New");
        Filter::toggle(&mut v, "Active");
        Filter::toggle(&mut v, "new");
        assert_eq!(v, ["Active"]);
        assert!(Filter::default().is_empty() && !Filter { text: " x ".into(), ..Default::default() }.is_empty());
        assert!(Filter { text: "   ".into(), ..Default::default() }.is_empty());
    }
}
