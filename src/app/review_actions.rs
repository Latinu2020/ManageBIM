//! Section of `impl App`: the guided review WITHOUT an AI assistant. The same proposals the assistant makes
//! (`crate::review`), built from the rules of the application: the recommendation of every critical clash
//! (`clash_advice`), the checks of the model health, the data a level lacks. You approve each step in the
//! Assistant review window; an approved step runs through the same tools the AI uses.

use super::mcp_tools::{fmt_id, parse_id};
use super::*;
use serde_json::{json, Value};

/// at most this many steps from one run (the most important first)
const MAX_STEPS: usize = 40;

impl App {
    /// One step per element that takes part in several open clashes: group them, so they are solved together.
    fn review_group_steps(&mut self, level: Option<&str>) -> usize {
        let on_level = |app: &App, id: ElemId| level.is_none_or(|l| app.elem(id).is_some_and(|(_, e)| e.storey.eq_ignore_ascii_case(l)));
        let mut steps = Vec::new();
        for t in &self.clash.tests {
            let pairs: Vec<(usize, ElemId, Option<ElemId>)> = t
                .results
                .iter()
                .enumerate()
                .filter(|(_, r)| matches!(r.status, ClashStatus::New | ClashStatus::Active) && r.group.is_empty())
                .filter(|(_, r)| on_level(self, r.a) || (!r.b_is_scan && on_level(self, r.b)))
                .map(|(i, r)| (i, r.a, (!r.b_is_scan).then_some(r.b)))
                .collect();
            for (id, clashes) in crate::review::shared_element_groups(&pairs, 3, 10) {
                let name = self.elem(id).map(|(_, e)| e.name.clone()).unwrap_or_default();
                let group = format!("{name} ({})", fmt_id(id));
                steps.push(json!({
                    "title": format!("Group {} clashes of {name} (test \"{}\")", clashes.len(), t.name),
                    "why": "The same element is in all of them: moving or changing it solves them together.",
                    "elements": [fmt_id(id)],
                    "action": { "tool": "update_clash_results", "args": { "test": t.name, "results": clashes, "group": group } }
                }));
            }
        }
        steps.iter().filter(|s| self.review.propose(s).is_ok()).count()
    }

    fn review_clash_steps(&mut self, level: Option<&str>) -> usize {
        // the open (New / Active) critical clashes, the deepest first; on a level: those with an element on it
        let on_level = |app: &App, id: ElemId| level.is_none_or(|l| app.elem(id).is_some_and(|(_, e)| e.storey.eq_ignore_ascii_case(l)));
        let mut found: Vec<(f32, usize, usize)> = Vec::new();
        for (ti, t) in self.clash.tests.iter().enumerate() {
            for (ri, r) in t.results.iter().enumerate() {
                if !matches!(r.status, ClashStatus::New | ClashStatus::Active) || t.severity(r.dist) != Severity::Critical {
                    continue;
                }
                if !on_level(self, r.a) && !(!r.b_is_scan && on_level(self, r.b)) {
                    continue;
                }
                found.push((r.dist, ti, ri));
            }
        }
        // deepest first (a hard clash has a negative distance)
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut n = 0;
        for (_, ti, ri) in found.into_iter().take(MAX_STEPS) {
            let (test, r) = (&self.clash.tests[ti], &self.clash.tests[ti].results[ri]);
            let (name_a, name_b) = (self.elem(r.a).map(|(_, e)| e.name.clone()).unwrap_or_default(), if r.b_is_scan { "scan".into() } else { self.elem(r.b).map(|(_, e)| e.name.clone()).unwrap_or_default() });
            let advice = (!r.b_is_scan).then(|| Some(crate::clash_advice::advise_with(&self.clash_facts(r.a)?, &self.clash_facts(r.b)?, &self.clash_clearances))).flatten();
            let (summary, first, checks) = match &advice {
                Some(a) => (a.summary.clone(), a.actions.first().cloned().unwrap_or_default(), a.checks.join("; ")),
                None => ("A scan against the model: check the as-built position.".to_string(), String::new(), String::new()),
            };
            let mut elements = vec![fmt_id(r.a)];
            if !r.b_is_scan {
                elements.push(fmt_id(r.b));
            }
            let depth = (-r.dist * 1000.0).max(0.0).round();
            let who = if r.assigned.is_empty() { String::new() } else { format!(" ({})", r.assigned) };
            let comment = [first.as_str(), if checks.is_empty() { "" } else { "Check: " }, checks.as_str()].concat();
            let args = json!({ "test": test.name, "results": [ri], "status": "active", "comment": format!("Review: {}", comment.trim()) });
            let step = json!({
                "title": format!("Critical clash {} - {} vs {}{who}: mark it Active with the recommendation", r.name, name_a, name_b),
                "why": format!("{summary} Penetration {depth:.0} mm, test \"{}\". The recommendation goes into the clash comment.", test.name),
                "elements": elements,
                "action": { "tool": "update_clash_results", "args": args }
            });
            if self.review.propose(&step).is_ok() {
                n += 1;
            }
        }
        n
    }

    /// Issues for the failing quick checks of the models (the checks that cost the most points first); on a level,
    /// only its elements.
    fn review_health_steps(&mut self, level: Option<&str>) -> usize {
        let models: Vec<(usize, Arc<Model>)> = self.loaded_models().filter(|(_, m)| m.cloud.is_none()).map(|(i, m)| (i, m.clone())).collect();
        let mut cand: Vec<(f64, String, String, String, Vec<String>, u32)> = Vec::new();
        for (slot, m) in &models {
            let rows = crate::health::compute(&[(*slot, &**m)]);
            let Some(row) = rows.first() else { continue };
            let checks = crate::check::quick_checks(&[(*slot, &**m)]);
            for q in checks {
                let ids: Vec<String> = q.result.failed.iter().filter(|(id, _)| level.is_none_or(|l| self.elem(*id).is_some_and(|(_, e)| e.storey.eq_ignore_ascii_case(l)))).map(|(id, _)| fmt_id(*id)).collect();
                if ids.is_empty() {
                    continue;
                }
                let rate = ids.len() as f64 / q.result.checked.max(1) as f64;
                let cost = crate::health::weight(q.name) * rate;
                let prio = if crate::health::weight(q.name) >= 15.0 { 3 } else if cost >= 3.0 { 2 } else { 1 };
                cand.push((cost, m.name.clone(), q.name.to_string(), format!("{} of {} elements; the model scores {}/100 ({}).", ids.len(), q.result.checked, row.score, row.grade()), ids, prio));
            }
        }
        cand.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut n = 0;
        for (cost, model, check, why, ids, prio) in cand.into_iter().take(MAX_STEPS) {
            let loc = level.map(|l| format!(" on {l}")).unwrap_or_default();
            let priority = match prio {
                3 => "High",
                2 => "Normal",
                _ => "Low",
            };
            let step = json!({
                "title": format!("Issue for the author of {model}: {} ({} elements{loc})", check.to_lowercase(), ids.len()),
                "why": format!("{why} It costs about {cost:.1} points of the health score."),
                "elements": ids.iter().take(200).cloned().collect::<Vec<_>>(),
                "action": { "tool": "create_issue", "args": {
                    "title": format!("{model}: {} ({} elements{loc})", check.to_lowercase(), ids.len()),
                    "description": format!("Model health check \"{check}\" fails for {} elements{loc}. Please fix them in the model and send it again.", ids.len()),
                    "elements": ids.iter().take(200).cloned().collect::<Vec<_>>(),
                    "priority": priority
                } }
            });
            if self.review.propose(&step).is_ok() {
                n += 1;
            }
        }
        n
    }

    /// Before handing the model over: what is still open (issues, clashes, notes from site not read yet) - one step
    /// each, to confirm or to reject with a note (the handover goes on with it as an accepted exception).
    fn review_handover_steps(&mut self) -> usize {
        let mut steps = Vec::new();
        for v in &self.viewpoints {
            if v.issue.guid.is_empty() && v.comments.is_empty() || matches!(v.issue.status.as_str(), "Closed" | "Resolved") {
                continue;
            }
            let who = if v.issue.assigned.trim().is_empty() { "nobody".to_string() } else { v.issue.assigned.clone() };
            steps.push(json!({
                "title": format!("Issue still open: {} ({}, {})", v.name, v.issue.status, v.issue.priority),
                "why": format!("Assigned to {who}. Close it, or approve to hand over with it as a known exception."),
                "elements": v.selected.iter().map(|e| fmt_id(*e)).collect::<Vec<_>>(),
            }));
        }
        for t in &self.clash.tests {
            let open: Vec<&ClashResult> = t.results.iter().filter(|r| !matches!(r.status, ClashStatus::Resolved | ClashStatus::Approved)).collect();
            if open.is_empty() {
                continue;
            }
            let critical = open.iter().filter(|r| t.severity(r.dist) == Severity::Critical).count();
            let unassigned = open.iter().filter(|r| r.assigned.trim().is_empty()).count();
            steps.push(json!({
                "title": format!("Clash test \"{}\": {} clashes not resolved or approved ({critical} critical)", t.name, open.len()),
                "why": format!("{unassigned} of them without anyone to act on them. Resolve them, or approve them as accepted (Approved) before the handover."),
                "elements": open.iter().take(200).map(|r| fmt_id(r.a)).collect::<Vec<_>>(),
            }));
        }
        if self.shared_dir.is_some() {
            let read = |n: &String| self.site_notes_done.contains(n);
            let waiting = std::fs::read_dir(self.shared_dir.as_deref().unwrap_or("")).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_lowercase().starts_with("site-notes") && n.to_lowercase().ends_with(".json") && !read(n)).count()).unwrap_or(0);
            if waiting > 0 {
                steps.push(json!({ "title": format!("{waiting} notes files from site not read yet"), "why": "In the shared folder of the project: Share › Site updates › Sync now." }));
            }
        }
        let n = steps.iter().take(MAX_STEPS).filter(|s| self.review.propose(s).is_ok()).count();
        n + self.review_health_steps(None)
    }

    /// Starts a review with the rules of the application. kind: "clashes" | "health" | "level" | "handover".
    pub fn review_offline(&mut self, kind: &str, level: &str) {
        // a new run replaces what is still waiting
        self.review.end();
        self.review.flow = match kind {
            "clashes" => "Critical clashes (offline)".into(),
            "health" => "Model health (offline)".into(),
            "handover" => "Handover check (offline)".into(),
            _ => format!("Level {level} (offline)"),
        };
        let n = match kind {
            "clashes" => self.review_group_steps(None) + self.review_clash_steps(None),
            "health" => self.review_health_steps(None),
            "handover" => self.review_handover_steps(),
            _ => self.review_group_steps(Some(level)) + self.review_clash_steps(Some(level)) + self.review_health_steps(Some(level)),
        };
        self.review_open = true;
        if n == 0 && kind == "handover" {
            let _ = self.review.propose(&json!({ "title": "Ready for handover", "why": "No open issue, every clash resolved or approved, every model check passes." }));
            self.toast("Ready for handover: nothing open.");
        } else if n == 0 {
            self.toast("Nothing to propose: no open critical clashes or failing checks for this review.");
        } else {
            self.toast(format!("{n} steps proposed - approve or reject each one in the Assistant review window."));
        }
    }

    /// Approves a step and runs its action (the same tools the AI assistant uses).
    pub fn review_approve(&mut self, id: u32) {
        let note = std::mem::take(&mut self.review_note);
        if let Some((tool, args)) = self.review.approve(id, &note) {
            let r: Result<Value, String> = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.mcp_tool(&tool, &args))).unwrap_or_else(|_| Err("internal error".into()));
            self.review.finish(id, r);
        }
        self.review_log_step(id);
    }

    pub fn review_reject(&mut self, id: u32) {
        let note = std::mem::take(&mut self.review_note);
        self.review.reject(id, &note);
        self.review_log_step(id);
    }

    /// Writes the decision on a step into the log of the project.
    fn review_log_step(&mut self, id: u32) {
        let Some(s) = self.review.get(id).filter(|s| s.status != crate::review::Status::Pending) else { return };
        let local = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + crate::ui::local_offset_secs();
        let (y, m, d) = crate::timeline::civil_from_days(local.div_euclid(86_400) as i32);
        let time = local.rem_euclid(86_400);
        let entry = crate::review::LogEntry {
            when: format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", time / 3600, time / 60 % 60),
            flow: self.review.flow.clone(),
            title: s.title.clone(),
            status: s.status.label().into(),
            note: s.note.clone(),
            result: s.result.clone(),
        };
        // the same step again (a second click): once
        if self.review_log.last() != Some(&entry) {
            self.review_log.push(entry);
        }
        let extra = self.review_log.len().saturating_sub(crate::review::LOG_MAX);
        self.review_log.drain(..extra);
    }

    /// Selects and frames the elements of a step so you can see them before you decide.
    pub fn review_show(&mut self, id: u32) {
        let Some(s) = self.review.get(id) else { return };
        let ids: Vec<ElemId> = s.elements.iter().filter_map(|e| parse_id(e)).filter(|i| self.elem(*i).is_some()).collect();
        if ids.is_empty() {
            return;
        }
        self.apply(Action::Select(ids.clone(), false));
        self.apply(Action::Focus(ids));
    }
}
