//! The Rhai script engine of the Script console.
//!
//! The script does not receive `&mut App` (Rhai cannot borrow something like that); instead
//!it receives a snapshot of the model (`Input`) and returns a list of `Action`
//! that the app applies after execution, in order.

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// select_where("Category", "Walls") -> new selection
    SelectWhere(String, String),
    /// select_ids([...]) - global indices from Input
    SelectIds(Vec<i32>),
    /// set_prop("FireRating", "EI30") on the current selection
    SetProp(String, String),
    CreateClash(String, f64),
    ZoomToSelection,
    ExportBcf(String),
    ExportExcel(String),
    // The wider set used by the workflows exported to .rhai (each one names its elements explicitly).
    Hide(Vec<i32>),
    Isolate(Vec<i32>),
    Show(Vec<i32>),
    ShowAll,
    ZoomIds(Vec<i32>),
    SetPropIds(Vec<i32>, String, String),
    CreateIssue(Vec<i32>, String, String),
    OverrideColor(Vec<i32>, [u8; 4]),
    ClearColor(Vec<i32>),
    Section(Vec<i32>, f64),
    Viewpoint(Vec<i32>, String),
    ExportCsv(Vec<i32>, String, String),
}

/// The index of an element and its properties.
pub type Element = (i32, Vec<(String, String)>);

#[derive(Clone, Default)]
pub struct Input {
    /// (global index, properties). The keys: "Category", "Name", "Level", "GlobalId",
    /// the property name and "group|property" (e.g. "Pset_WallCommon|FireRating").
    /// Shared: every function of the engine reads the same copy. The index of an element is its place in the list.
    pub elements: Rc<Vec<Element>>,
    /// the global indices selected at this moment
    pub selected: Vec<i32>,
}

#[derive(Clone, Default)]
pub struct Output {
    pub logs: Vec<String>,
    pub actions: Vec<Action>,
}

/// Runs a script and returns the actions to apply.
pub fn run(source: &str, input: &Input) -> Result<Output, String> {
    let out = Rc::new(RefCell::new(Output::default()));
    let mut engine = rhai::Engine::new();
    // a mistakenly written `loop {}` no longer blocks the app: the script stops with an error
    engine.set_max_operations(50_000_000);
    engine.set_max_call_levels(64);
    engine.set_max_string_size(10_000_000);
    engine.set_max_array_size(5_000_000);

    {
        let o = out.clone();
        engine.register_fn("log", move |msg: &str| {
            o.borrow_mut().logs.push(msg.to_string());
        });
    }
    {
        let n = input.selected.len() as i32;
        engine.register_fn("selected_count", move || n);
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("find_where_empty", move |key: &str| -> rhai::Array {
            elems
                .iter()
                .filter(|(_, props)| !props.iter().any(|(k, v)| k.eq_ignore_ascii_case(key) && !v.trim().is_empty()))
                .map(|(i, _)| rhai::Dynamic::from(*i))
                .collect()
        });
    }
    {
        let elems = input.elements.clone();
        let o = out.clone();
        engine.register_fn("select_where", move |key: &str, value: &str| -> i32 {
            let ids = select_matching(&elems, key, value);
            let n = ids.len() as i32;
            o.borrow_mut().actions.push(Action::SelectIds(ids));
            n
        });
    }
    {
        let o = out.clone();
        engine.register_fn("select_ids", move |ids: rhai::Array| {
            // Rhai literals are i64 ([1, 2, 3]); find_where_empty returns i32 - we accept both
            let ids: Vec<i32> = ids.iter().filter_map(|d| d.as_int().ok().and_then(|x| i32::try_from(x).ok()).or_else(|| d.clone().try_cast::<i32>())).collect();
            o.borrow_mut().actions.push(Action::SelectIds(ids));
        });
        // `len()` for arrays (Rhai with reduced features does not register it)
        engine.register_fn("len", |a: rhai::Array| -> i64 { a.len() as i64 });
    }
    {
        let o = out.clone();
        engine.register_fn("set_prop", move |name: &str, value: &str| {
            o.borrow_mut().actions.push(Action::SetProp(name.to_string(), value.to_string()));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("create_clash_test", move |name: &str, tol: f64| {
            o.borrow_mut().actions.push(Action::CreateClash(name.to_string(), tol));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("zoom_to_selection", move || {
            o.borrow_mut().actions.push(Action::ZoomToSelection);
        });
    }
    {
        let o = out.clone();
        engine.register_fn("export_bcf", move |path: &str| {
            o.borrow_mut().actions.push(Action::ExportBcf(path.to_string()));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("export_excel", move |path: &str| {
            o.borrow_mut().actions.push(Action::ExportExcel(path.to_string()));
        });
    }
    // ---------------------------------------------------------------- the workflow library
    // The functions a workflow exported to .rhai uses: finding and filtering read the snapshot of the
    // model, the rest record actions the application applies after the script.
    register_workflow_functions(&mut engine, input, out.clone());

    engine.run(source).map_err(|e| e.to_string())?;
    let result = out.borrow().clone();
    Ok(result)
}

/// The functions a workflow exported to `.rhai` calls. They mirror the Workflow nodes: the finding and the
/// filtering are pure (they read the snapshot), every other function records an action.
fn register_workflow_functions(engine: &mut rhai::Engine, input: &Input, out: Rc<RefCell<Output>>) {
    use rhai::Dynamic;

    // ---- reading the snapshot
    {
        let elems = input.elements.clone();
        engine.register_fn("find", move |kind: &str, level: &str, text: &str| -> rhai::Array {
            let t = text.trim().to_lowercase();
            elems
                .iter()
                .filter(|(_, props)| {
                    let ty = prop_of(props, "Category").unwrap_or("");
                    let lv = prop_of(props, "Level").unwrap_or("");
                    if !contains_any(ty, kind) || !contains_any(lv, level) {
                        return false;
                    }
                    t.is_empty() || prop_of(props, "Name").unwrap_or("").to_lowercase().contains(&t) || props.iter().any(|(_, v)| v.to_lowercase().contains(&t))
                })
                .map(|(i, _)| Dynamic::from(*i))
                .collect()
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("filter_rule", move |ids: rhai::Array, key: &str, op: &str, value: &str| -> rhai::Array {
            filter_ids(&elems, &ids, key, op, value, false)
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("filter_not", move |ids: rhai::Array, key: &str, op: &str, value: &str| -> rhai::Array {
            filter_ids(&elems, &ids, key, op, value, true)
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("ids", move |guids: &str| -> rhai::Array {
            let want: Vec<String> = guids.split(';').map(|g| g.trim().to_lowercase()).filter(|g| !g.is_empty()).collect();
            elems
                .iter()
                .filter(|(_, props)| prop_of(props, "GlobalId").map(|g| want.contains(&g.to_lowercase())).unwrap_or(false))
                .map(|(i, _)| Dynamic::from(*i))
                .collect()
        });
    }
    {
        engine.register_fn("limit_ids", move |ids: rhai::Array, n: i64| -> rhai::Array {
            to_dyn(ids_to_indices(&ids).into_iter().take(n.max(0) as usize).collect())
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("sort_ids", move |ids: rhai::Array, key: &str, desc: bool| -> rhai::Array {
            let mut rows: Vec<(String, i32)> = ids_to_indices(&ids)
                .into_iter()
                .map(|i| (prop_by_index(&elems, i, key).unwrap_or_default().to_lowercase(), i))
                .collect();
            rows.sort_by(|a, b| if desc { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
            to_dyn(rows.into_iter().map(|(_, i)| i).collect())
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("expand_type", move |ids: rhai::Array| -> rhai::Array {
            let mut types: Vec<String> = Vec::new();
            for i in ids_to_indices(&ids) {
                if let Some(t) = prop_by_index(&elems, i, "Category") {
                    let t = t.trim().to_string();
                    if !t.is_empty() && !types.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                        types.push(t);
                    }
                }
            }
            let out: Vec<i32> = elems
                .iter()
                .filter(|(_, props)| prop_of(props, "Category").map(|t| types.iter().any(|x| x.eq_ignore_ascii_case(t.trim()))).unwrap_or(false))
                .map(|(i, _)| *i)
                .collect();
            to_dyn(out)
        });
    }
    {
        let elems = input.elements.clone();
        engine.register_fn("count_by", move |ids: rhai::Array, key: &str| -> String {
            let mut groups: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
            for i in ids_to_indices(&ids) {
                let v = prop_by_index(&elems, i, key).unwrap_or_default();
                let v = if v.trim().is_empty() { "(no value)".to_string() } else { v };
                *groups.entry(v).or_default() += 1;
            }
            let mut v: Vec<(String, usize)> = groups.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            v.iter().take(20).map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join("\n")
        });
    }

    // ---- actions
    macro_rules! action_ids {
        ($name:literal, $variant:ident) => {{
            let o = out.clone();
            engine.register_fn($name, move |ids: rhai::Array| {
                o.borrow_mut().actions.push(Action::$variant(ids_to_indices(&ids)));
            });
        }};
    }
    action_ids!("hide_ids", Hide);
    action_ids!("isolate_ids", Isolate);
    action_ids!("show_ids", Show);
    action_ids!("zoom_to_ids", ZoomIds);
    action_ids!("clear_color_ids", ClearColor);
    {
        let o = out.clone();
        engine.register_fn("show_all", move || {
            o.borrow_mut().actions.push(Action::ShowAll);
        });
    }
    {
        let o = out.clone();
        engine.register_fn("set_prop_ids", move |ids: rhai::Array, name: &str, value: &str| {
            o.borrow_mut().actions.push(Action::SetPropIds(ids_to_indices(&ids), name.to_string(), value.to_string()));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("create_issue_ids", move |ids: rhai::Array, title: &str, priority: &str| {
            o.borrow_mut().actions.push(Action::CreateIssue(ids_to_indices(&ids), title.to_string(), priority.to_string()));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("color_ids", move |ids: rhai::Array, r: i64, g: i64, b: i64, a: i64| {
            let c = [r.clamp(0, 255) as u8, g.clamp(0, 255) as u8, b.clamp(0, 255) as u8, a.clamp(0, 255) as u8];
            o.borrow_mut().actions.push(Action::OverrideColor(ids_to_indices(&ids), c));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("section_ids", move |ids: rhai::Array, margin: f64| {
            o.borrow_mut().actions.push(Action::Section(ids_to_indices(&ids), margin));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("viewpoint_ids", move |ids: rhai::Array, name: &str| {
            o.borrow_mut().actions.push(Action::Viewpoint(ids_to_indices(&ids), name.to_string()));
        });
    }
    {
        let o = out.clone();
        engine.register_fn("export_csv_ids", move |ids: rhai::Array, path: &str, columns: &str| {
            o.borrow_mut().actions.push(Action::ExportCsv(ids_to_indices(&ids), path.to_string(), columns.to_string()));
        });
    }
    // log(number) for `log(len(ids))`
    {
        let o = out.clone();
        engine.register_fn("log", move |n: i64| {
            o.borrow_mut().logs.push(n.to_string());
        });
    }
}

fn prop_of<'a>(props: &'a [(String, String)], key: &str) -> Option<&'a str> {
    props.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
}

fn prop_by_index(elems: &[(i32, Vec<(String, String)>)], idx: i32, key: &str) -> Option<String> {
    elems.get(usize::try_from(idx).ok()?).and_then(|(_, props)| prop_of(props, key).map(|s| s.to_string()))
}

fn ids_to_indices(ids: &rhai::Array) -> Vec<i32> {
    ids.iter().filter_map(|d| d.as_int().ok().and_then(|x| i32::try_from(x).ok()).or_else(|| d.clone().try_cast::<i32>())).collect()
}

fn to_dyn(v: Vec<i32>) -> rhai::Array {
    v.into_iter().map(rhai::Dynamic::from).collect()
}

/// "IfcWall; IfcDoor" -> any of them (case-insensitive); empty = everything.
fn contains_any(hay: &str, spec: &str) -> bool {
    let vals: Vec<&str> = spec.split(';').map(str::trim).filter(|v| !v.is_empty()).collect();
    vals.is_empty() || vals.iter().any(|v| hay.to_lowercase().contains(&v.to_lowercase()))
}

fn rule_matches(got: Option<&str>, op: &str, value: &str) -> bool {
    let got = got.unwrap_or("").trim().to_lowercase();
    let vals: Vec<String> = value.split(';').map(|v| v.trim().to_lowercase()).filter(|v| !v.is_empty()).collect();
    match op {
        "=" => if vals.is_empty() { got.is_empty() } else { vals.contains(&got) },
        "!=" => if vals.is_empty() { !got.is_empty() } else { !vals.contains(&got) },
        "~" => !vals.is_empty() && vals.iter().any(|v| got.contains(v)),
        _ => false,
    }
}

fn filter_ids(elems: &[(i32, Vec<(String, String)>)], ids: &rhai::Array, key: &str, op: &str, value: &str, invert: bool) -> rhai::Array {
    let want: std::collections::HashSet<i32> = ids_to_indices(ids).into_iter().collect();
    elems
        .iter()
        .filter(|(i, props)| want.contains(i) && (rule_matches(prop_of(props, key), op, value) != invert))
        .map(|(i, _)| rhai::Dynamic::from(*i))
        .collect()
}

fn select_matching(elems: &[(i32, Vec<(String, String)>)], key: &str, value: &str) -> Vec<i32> {
    elems
        .iter()
        .filter(|(_, props)| props.iter().any(|(k, v)| k.eq_ignore_ascii_case(key) && v.eq_ignore_ascii_case(value)))
        .map(|(i, _)| *i)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input {
        Input {
            elements: Rc::new(vec![
                (0, vec![("Category".into(), "Walls".into()), ("FireRating".into(), "EI30".into())]),
                (1, vec![("Category".into(), "Doors".into()), ("FireRating".into(), "EI30".into())]),
                (2, vec![("Category".into(), "Doors".into())]),
            ]),
            selected: vec![0],
        }
    }

    #[test]
    fn select_where_returns_and_records_ids() {
        let out = run("let n = select_where(\"Category\", \"Doors\"); log(\"n=\" + n);", &input()).unwrap();
        assert_eq!(out.actions, vec![Action::SelectIds(vec![1, 2])]);
        assert_eq!(out.logs, vec!["n=2"]);
    }

    #[test]
    fn find_where_empty_and_set_prop() {
        let out = run("for i in find_where_empty(\"FireRating\") { select_ids([i]); set_prop(\"NeedsReview\", \"yes\"); }", &input()).unwrap();
        assert!(out.actions.iter().any(|a| matches!(a, Action::SelectIds(v) if v == &[2])));
        assert!(out.actions.iter().any(|a| matches!(a, Action::SetProp(n, v) if n == "NeedsReview" && v == "yes")));
    }

    #[test]
    fn syntax_error_is_reported() {
        assert!(run("select_where(", &input()).is_err());
    }

    #[test]
    fn example_scripts_run() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/scripts");
        for name in ["01_select_fire_doors.rhai", "02_flag_missing_data.rhai", "03_clash_suite.rhai"] {
            let src = std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            let out = run(&src, &input()).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!out.actions.is_empty(), "{name} produced no actions");
        }
    }
}
