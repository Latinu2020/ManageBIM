//! Assistant-guided review: an AI assistant connected through the MCP server ("AI connection") works through a
//! ready-made review flow - "check level 3 and propose fixes for the critical clashes" - but it does not change the
//! model by itself. Every change is a **proposed step** (`propose_step`): what, why, the elements, and the exact tool
//! call that would do it. The step waits in the *Assistant review* window; you look at the elements, approve or
//! reject it (with a note), and only an approved step is executed, by ManageBIM. While a review is running, the
//! tools that change something are refused when the assistant calls them directly.

use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Rejected,
    /// approved, without an action (advice, a note) - nothing to run
    Approved,
    /// approved and executed
    Done,
    /// approved, but the action failed
    Failed,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Rejected => "rejected",
            Status::Approved => "approved",
            Status::Done => "done",
            Status::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Step {
    pub id: u32,
    pub title: String,
    pub why: String,
    /// "model:element" ids the step is about (zoom / selection in the window)
    pub elements: Vec<String>,
    /// the tool call to run when it is approved (None = advice only)
    pub tool: Option<String>,
    pub args: Value,
    pub status: Status,
    /// what the user wrote when approving / rejecting
    pub note: String,
    /// the result of the action, or its error
    pub result: String,
}

/// A decision taken in a review, kept in the project.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LogEntry {
    /// "2026-12-16 17:05", local time
    pub when: String,
    pub flow: String,
    pub title: String,
    pub status: String,
    pub note: String,
    pub result: String,
}

/// The log keeps the newest decisions only.
pub const LOG_MAX: usize = 500;

/// Clashes that share an element (one duct through many beams): for each such element, the clashes it takes, when
/// there are at least `min`. The busiest element first; a clash goes into one group only; at most `max` groups (each
/// one goes over all the clashes again). `pairs`: (clash, element, element).
pub fn shared_element_groups<K: Copy + Ord>(pairs: &[(usize, K, Option<K>)], min: usize, max: usize) -> Vec<(K, Vec<usize>)> {
    let mut left: Vec<&(usize, K, Option<K>)> = pairs.iter().collect();
    let mut groups = Vec::new();
    while groups.len() < max {
        let mut by: std::collections::BTreeMap<K, Vec<usize>> = Default::default();
        for (clash, a, b) in left.iter().copied() {
            by.entry(*a).or_default().push(*clash);
            if let Some(b) = b.filter(|b| b != a) {
                by.entry(b).or_default().push(*clash);
            }
        }
        let Some((key, clashes)) = by.into_iter().filter(|(_, v)| v.len() >= min.max(2)).max_by_key(|(_, v)| v.len()) else { return groups };
        left.retain(|p| !clashes.contains(&p.0));
        groups.push((key, clashes));
    }
    groups
}

#[derive(Default, Debug)]
pub struct Review {
    pub steps: Vec<Step>,
    /// a review is running: the changes go through proposals only
    pub active: bool,
    /// the name of the flow (shown in the window)
    pub flow: String,
    next: u32,
}

/// The tools a proposal may run: the ones that change something, plus the view tools (selection, visibility, zoom).
pub fn allowed_action(tool: &str) -> bool {
    crate::mcp::is_edit(tool) || matches!(tool, "set_visibility" | "select_elements" | "zoom_to" | "focus_clash")
}

impl Review {
    /// A step proposed by the assistant. Returns its id, or why it cannot be proposed.
    pub fn propose(&mut self, args: &Value) -> Result<u32, String> {
        let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if title.is_empty() {
            return Err("propose_step needs a title (what the step does, in one line)".into());
        }
        let action = args.get("action");
        let tool = action.and_then(|a| a.get("tool")).and_then(|v| v.as_str()).map(|s| s.to_string());
        if let Some(t) = &tool {
            if !allowed_action(t) {
                return Err(format!("{t} cannot be proposed as an action (allowed: the tools that change the model, and select_elements / set_visibility / zoom_to / focus_clash)"));
            }
        }
        let elements = args.get("elements").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
        self.next += 1;
        self.active = true;
        self.steps.push(Step {
            id: self.next,
            title,
            why: args.get("why").and_then(|v| v.as_str()).unwrap_or("").trim().to_string(),
            elements,
            args: action.and_then(|a| a.get("args")).cloned().unwrap_or(json!({})),
            tool,
            status: Status::Pending,
            note: String::new(),
            result: String::new(),
        });
        Ok(self.next)
    }

    pub fn get(&self, id: u32) -> Option<&Step> {
        self.steps.iter().find(|s| s.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Step> {
        self.steps.iter_mut().find(|s| s.id == id)
    }

    pub fn pending(&self) -> usize {
        self.steps.iter().filter(|s| s.status == Status::Pending).count()
    }

    /// The answer of get_step_status (one step, or all of them)
    pub fn status_json(&self, id: Option<u32>) -> Result<Value, String> {
        let one = |s: &Step| json!({ "id": s.id, "title": s.title, "status": s.status.label(), "note": s.note, "result": s.result });
        match id {
            Some(i) => self.get(i).map(one).ok_or_else(|| format!("no step {i}")),
            None => Ok(json!({ "review_running": self.active, "pending": self.pending(), "steps": self.steps.iter().map(one).collect::<Vec<_>>() })),
        }
    }

    pub fn reject(&mut self, id: u32, note: &str) {
        if let Some(s) = self.get_mut(id) {
            if s.status == Status::Pending {
                s.status = Status::Rejected;
                s.note = note.trim().to_string();
            }
        }
    }

    /// Marks the step approved and returns the call to run (None: nothing to run, or not pending).
    pub fn approve(&mut self, id: u32, note: &str) -> Option<(String, Value)> {
        let s = self.get_mut(id)?;
        if s.status != Status::Pending {
            return None;
        }
        s.note = note.trim().to_string();
        // approved now: a second click never runs the action twice (finish() sets done / failed)
        s.status = Status::Approved;
        s.tool.clone().map(|t| (t, s.args.clone()))
    }

    /// The result of an approved action
    pub fn finish(&mut self, id: u32, r: Result<Value, String>) {
        if let Some(s) = self.get_mut(id) {
            match r {
                Ok(v) => {
                    s.status = Status::Done;
                    let t = if let Value::String(x) = &v { x.clone() } else { v.to_string() };
                    s.result = t.chars().take(400).collect();
                }
                Err(e) => {
                    s.status = Status::Failed;
                    s.result = e;
                }
            }
        }
    }

    /// The review is over: new proposals start a new one; the assistant can change the model directly again.
    pub fn end(&mut self) {
        self.active = false;
        for s in self.steps.iter_mut().filter(|s| s.status == Status::Pending) {
            s.status = Status::Rejected;
            s.note = "review ended".into();
        }
    }
}

// ---------------------------------------------------------------- the ready-made flows (MCP prompts)

pub struct Flow {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// (argument, description, required)
    pub args: &'static [(&'static str, &'static str, bool)],
}

pub const FLOWS: &[Flow] = &[
    Flow {
        name: "review_level",
        title: "Review a level",
        description: "Check one level: its critical clashes, the elements without the data they need, and propose fixes - each one for approval.",
        args: &[("level", "The level / storey name, e.g. Level 3", true)],
    },
    Flow {
        name: "fix_critical_clashes",
        title: "Fix the critical clashes",
        description: "Go through the open critical clashes (of one test or all), find the cause, and propose who fixes what - each one for approval.",
        args: &[("test", "A clash test name (empty = all tests)", false)],
    },
    Flow {
        name: "model_health_review",
        title: "Improve the model health",
        description: "Read the model health score, find what costs the most points, and propose fixes or issues for the authors - each one for approval.",
        args: &[("model", "A model name (empty = all models)", false)],
    },
    Flow {
        name: "handover_check",
        title: "Handover check",
        description: "Before the model is handed over: what is still open (issues, clashes, failing checks, notes from site) - each one confirmed as an exception or fixed.",
        args: &[],
    },
    Flow {
        name: "meeting_minutes",
        title: "Coordination meeting minutes",
        description: "Prepare the coordination meeting: the open issues and clashes by who acts on them, what changed since the last meeting, and propose who takes what is not assigned.",
        args: &[],
    },
];

const RULES: &str = "Rules of a guided review in ManageBIM:\n\
1. Look first: get_model_info, find_elements, get_properties, list_clash_tests / get_clash_results, get_model_health, capture_view. Reading changes nothing and needs no approval.\n\
2. Never change the model directly. Every change is a proposal: call propose_step with a one-line title, why (the evidence: ids, distances, values), the elements, and the action {tool, args} that would do it - for example update_clash_results (assign, status, comment), set_property, create_issue, set_visibility.\n\
3. After each proposal call get_step_status until it is no longer pending. Approved/done: continue. Rejected: read the note, adapt, do not propose the same thing again.\n\
4. Propose one step at a time, the most important first. Use create_issue when someone else has to fix it (the author of the model), with the elements and who is responsible.\n\
5. At the end, write a short summary: what was found, what was approved and done, what was rejected, what is left.";

/// The text of a flow, with its arguments filled in.
pub fn prompt_text(name: &str, args: &Value) -> Result<String, String> {
    let a = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let task = match name {
        "review_level" => {
            let level = a("level");
            if level.is_empty() {
                return Err("review_level needs the level".into());
            }
            format!("Review the level \"{level}\" of the models open in ManageBIM. Find the elements on it (find_elements with the level), the clashes whose elements are on it (critical first: the deepest, still New / Active), and the elements on it without level, name, classification or material. For each problem, propose the fix as a step.")
        }
        "fix_critical_clashes" => {
            let test = a("test");
            let which = if test.is_empty() { "all clash tests".to_string() } else { format!("the clash test \"{test}\"") };
            format!("Go through the open critical clashes of {which} in ManageBIM (get_clash_results; focus_clash + capture_view to look at one). For each one, find the cause (which element should move, by how much, which discipline) and propose the fix as a step: usually update_clash_results to assign it with a comment, or create_issue for the author.")
        }
        "model_health_review" => {
            let model = a("model");
            let which = if model.is_empty() { "every model".to_string() } else { format!("the model \"{model}\"") };
            format!("Read the model health of {which} in ManageBIM (get_model_health). Take the checks that cost the most points, look at their failing elements (run_check, get_properties) and propose the fix as a step: set_property when the value is certain, otherwise create_issue for the author with the elements.")
        }
        "handover_check" => "Check whether the models open in ManageBIM can be handed over. List what is still open: issues not Closed (the viewpoints), clashes not Resolved or Approved (get_clash_results), failing model health checks (get_model_health). For each one propose a step: create_issue for the author when it must be fixed, update_clash_results with status approved and a comment when it is an accepted exception. End with a clear verdict: ready, or what blocks the handover.".to_string(),
        "meeting_minutes" => "Prepare the coordination meeting in ManageBIM. Read the open issues (the viewpoints) and the open clashes (get_clash_results), grouped by who acts on them. For every open clash or issue without anyone assigned, propose a step that assigns it (update_clash_results with assigned and a comment, citing the discipline of the elements). Then write the agenda: per person, what they have to do, the most severe first. The minutes themselves are written by Share › Minutes.".to_string(),
        _ => return Err(format!("unknown review flow: {name}")),
    };
    Ok(format!("{task}\n\n{RULES}"))
}

/// The MCP prompts/list answer
pub fn prompts_json() -> Value {
    json!(FLOWS
        .iter()
        .map(|f| json!({
            "name": f.name,
            "title": f.title,
            "description": f.description,
            "arguments": f.args.iter().map(|(n, d, r)| json!({ "name": n, "description": d, "required": r })).collect::<Vec<_>>()
        }))
        .collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clashes_that_share_an_element_are_grouped() {
        // element 1 is in clashes 0,1,2; element 9 in 2,3,4 (2 is already taken); 5-6 stand alone
        let pairs = [(0, 1, Some(2)), (1, 1, Some(3)), (2, 1, Some(9)), (3, 4, Some(9)), (4, 5, Some(9)), (5, 6, Some(7))];
        let g = shared_element_groups(&pairs, 3, 10);
        assert_eq!(g.len(), 1, "{g:?}");
        assert_eq!((g[0].0, g[0].1.len()), (9, 3));
        let g = shared_element_groups(&pairs, 2, 10);
        assert_eq!(g.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>(), [(9, vec![2, 3, 4]), (1, vec![0, 1])]);
        assert_eq!(shared_element_groups(&pairs, 2, 1).len(), 1, "stops at the limit");
    }

    #[test]
    fn a_step_waits_for_approval_and_returns_its_action() {
        let mut r = Review::default();
        let id = r.propose(&json!({ "title": "Assign clash 3 to MEP", "why": "duct 40 mm into the beam", "elements": ["0:12", "1:7"], "action": { "tool": "update_clash_results", "args": { "test": 0, "results": [3], "assigned": "MEP" } } })).unwrap();
        assert!(r.active);
        assert_eq!(r.pending(), 1);
        assert_eq!(r.status_json(Some(id)).unwrap()["status"], "pending");
        let (tool, args) = r.approve(id, "ok").unwrap();
        assert_eq!(tool, "update_clash_results");
        assert_eq!(args["assigned"], "MEP");
        // approved twice: nothing runs twice
        assert!(r.approve(id, "").is_none());
        r.finish(id, Ok(json!({ "updated": 1 })));
        assert_eq!(r.get(id).unwrap().status, Status::Done);
        assert!(r.approve(id, "").is_none());
    }

    #[test]
    fn a_rejected_step_keeps_the_note_and_runs_nothing() {
        let mut r = Review::default();
        let id = r.propose(&json!({ "title": "Delete the duplicates", "action": { "tool": "run_script", "args": {} } })).unwrap();
        r.reject(id, "they are not duplicates, they are two phases");
        let s = r.status_json(Some(id)).unwrap();
        assert_eq!(s["status"], "rejected");
        assert_eq!(s["note"], "they are not duplicates, they are two phases");
        assert!(r.approve(id, "").is_none());
    }

    #[test]
    fn advice_without_an_action_is_just_approved() {
        let mut r = Review::default();
        let id = r.propose(&json!({ "title": "Level 3 is clean" })).unwrap();
        assert!(r.approve(id, "").is_none());
        assert_eq!(r.get(id).unwrap().status, Status::Approved);
    }

    #[test]
    fn only_change_and_view_tools_can_be_proposed() {
        let mut r = Review::default();
        assert!(r.propose(&json!({ "title": "x", "action": { "tool": "get_properties" } })).is_err());
        assert!(r.propose(&json!({ "title": "x", "action": { "tool": "propose_step" } })).is_err());
        assert!(r.propose(&json!({ "action": { "tool": "set_property" } })).is_err(), "a title is needed");
        assert!(r.propose(&json!({ "title": "x", "action": { "tool": "set_visibility" } })).is_ok());
    }

    #[test]
    fn ending_the_review_rejects_what_is_still_pending() {
        let mut r = Review::default();
        let a = r.propose(&json!({ "title": "a" })).unwrap();
        r.end();
        assert!(!r.active);
        assert_eq!(r.get(a).unwrap().status, Status::Rejected);
    }

    #[test]
    fn the_flows_fill_in_their_arguments_and_carry_the_rules() {
        let t = prompt_text("review_level", &json!({ "level": "Level 3" })).unwrap();
        assert!(t.contains("\"Level 3\"") && t.contains("propose_step") && t.contains("get_step_status"));
        assert!(prompt_text("review_level", &json!({})).is_err());
        assert!(prompt_text("fix_critical_clashes", &json!({})).unwrap().contains("all clash tests"));
        assert!(prompt_text("nope", &json!({})).is_err());
        assert_eq!(prompts_json().as_array().unwrap().len(), FLOWS.len());
    }
}
