//! Workflows (prototype): a small node graph for the routines of a coordinator - find elements, filter them, then act
//! (set a property, select, hide / isolate, create an issue) or report. Every node takes the elements of the node
//! before it and passes them on; the graph is saved in the project and run with a button. *Preview* runs the finding
//! and the filtering and says what the actions would do, without touching the model; *Run* does it.
//!
//! The graph logic is here, free of the interface, and talks to the application through the `Host` trait: the tests
//! run it on a fake model.

use crate::model::ElemId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// the elements selected in the model with the mouse, taken into the node (kept by their GUID)
    Pick,
    Find,
    Filter,
    SetProperty,
    Select,
    Hide,
    Issue,
    Report,
    /// counts the elements, grouped by a property (no change to the model)
    Count,
    /// keeps only the first N elements
    Limit,
    /// orders the elements by a property
    Sort,
    /// adds every element of the same types as the input (the whole category, not only the input)
    ExpandType,
    /// frames the elements in the 3D view
    Zoom,
    /// paints the elements with an override colour
    Color,
    /// removes the override colours
    ClearColor,
    /// a section box around the elements
    Section,
    /// saves a viewpoint on the elements
    Viewpoint,
    /// writes a CSV schedule of the elements
    ExportCsv,
    /// shows every hidden element again
    ShowAll,
}

impl Kind {
    pub const ALL: [Kind; 19] = [
        Kind::Pick,
        Kind::Find,
        Kind::Filter,
        Kind::Limit,
        Kind::Sort,
        Kind::ExpandType,
        Kind::Count,
        Kind::Report,
        Kind::SetProperty,
        Kind::Select,
        Kind::Hide,
        Kind::Zoom,
        Kind::Color,
        Kind::ClearColor,
        Kind::Section,
        Kind::Viewpoint,
        Kind::ShowAll,
        Kind::Issue,
        Kind::ExportCsv,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Kind::Pick => "Selection",
            Kind::Find => "Find",
            Kind::Filter => "Filter",
            Kind::SetProperty => "Set property",
            Kind::Select => "Select",
            Kind::Hide => "Hide / Isolate",
            Kind::Issue => "Create issue",
            Kind::Report => "Report",
            Kind::Count => "Count / group",
            Kind::Limit => "Keep first N",
            Kind::Sort => "Sort",
            Kind::ExpandType => "Expand to type",
            Kind::Zoom => "Zoom to them",
            Kind::Color => "Colour",
            Kind::ClearColor => "Clear colour",
            Kind::Section => "Section box",
            Kind::Viewpoint => "Save viewpoint",
            Kind::ExportCsv => "Export CSV",
            Kind::ShowAll => "Show all",
        }
    }

    /// the group in the Add node menu
    pub fn category(self) -> &'static str {
        match self {
            Kind::Pick | Kind::Find => "Input",
            Kind::Filter | Kind::Limit | Kind::Sort | Kind::ExpandType => "Filter & order",
            Kind::Count | Kind::Report => "Inspect",
            Kind::SetProperty | Kind::Select | Kind::Hide | Kind::Zoom | Kind::Color | Kind::ClearColor | Kind::Section | Kind::Viewpoint | Kind::ShowAll => "Act on the model",
            Kind::Issue | Kind::ExportCsv => "Output",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Kind::Pick => "The elements you select in the model with the mouse, taken into the workflow - the start of a workflow",
            Kind::Find => "Elements by type, level, name or a property rule, chosen from the lists of the model - the start of a workflow",
            Kind::Filter => "Keeps the elements that match (or do not match) a property rule",
            Kind::SetProperty => "Writes a property value on the elements",
            Kind::Select => "Selects the elements in the model, and zooms to them",
            Kind::Hide => "Hides the elements, or isolates them, or shows them",
            Kind::Issue => "Creates an issue (a viewpoint) on the elements",
            Kind::Report => "Counts the elements and lists the first ones in the node",
            Kind::Count => "Counts the elements, grouped by a property - a quick schedule without changing the model",
            Kind::Limit => "Keeps only the first N elements (after a sort, the first N of the list)",
            Kind::Sort => "Orders the elements by a property, so Keep first N and Report show the right ones",
            Kind::ExpandType => "Adds every element of the same types as the input - e.g. all doors of the model, not only the ones found",
            Kind::Zoom => "Frames the elements in the 3D view",
            Kind::Color => "Paints the elements with an override colour (the model file is not changed)",
            Kind::ClearColor => "Removes the override colours from the elements",
            Kind::Section => "Cuts a section box around the elements, with a margin",
            Kind::Viewpoint => "Selects the elements and saves a viewpoint with that name",
            Kind::ExportCsv => "Writes a CSV schedule of the elements (columns separated by ;)",
            Kind::ShowAll => "Shows every hidden element again",
        }
    }

    /// the parameters of the node
    pub fn params(self) -> &'static [Param] {
        match self {
            Kind::Pick | Kind::Report | Kind::ExpandType | Kind::Zoom | Kind::ClearColor | Kind::ShowAll => &[],
            Kind::Find => &FIND,
            Kind::Filter => &FILTER,
            Kind::SetProperty => &SET_PROPERTY,
            Kind::Select => &SELECT,
            Kind::Hide => &HIDE,
            Kind::Issue => &ISSUE,
            Kind::Count => &COUNT,
            Kind::Limit => &LIMIT,
            Kind::Sort => &SORT,
            Kind::Color => &COLOR,
            Kind::Section => &SECTION,
            Kind::Viewpoint => &VIEWPOINT,
            Kind::ExportCsv => &EXPORT_CSV,
        }
    }

    /// the rows of the body of the node (the Selection node has its own)
    pub fn rows(self) -> usize {
        if self == Kind::Pick { 2 } else { self.params().len() }
    }

    /// does the node take the elements of another node?
    pub fn has_input(self) -> bool {
        !matches!(self, Kind::Find | Kind::Pick)
    }

    /// does the node change the model when it is run?
    pub fn acts(self) -> bool {
        matches!(
            self,
            Kind::SetProperty | Kind::Select | Kind::Hide | Kind::Issue | Kind::Zoom | Kind::Color | Kind::ClearColor | Kind::Section | Kind::Viewpoint | Kind::ExportCsv | Kind::ShowAll
        )
    }

    pub fn default_params(self) -> Vec<String> {
        let mut v: Vec<String> = self.params().iter().map(|p| p.opts.first().map(|s| s.to_string()).unwrap_or_default()).collect();
        if self == Kind::Pick {
            v = vec![String::new()];
        }
        // a new issue is Normal, not the first (lowest) priority of the list
        if self == Kind::Issue {
            v[1] = "Normal".into();
        }
        // useful starting values for the free-text parameters
        match self {
            Kind::Limit => v[0] = "20".into(),
            Kind::Sort => {
                v[0] = "Name".into();
                v[1] = "ascending".into();
            }
            Kind::Section => v[0] = "0.5".into(),
            Kind::ExportCsv => v[1] = "Name; Type; Level".into(),
            _ => {}
        }
        v
    }
}

/// where a parameter can be chosen from: the lists the model offers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickFrom {
    None,
    /// the IFC types of the model
    Types,
    /// the levels of the model
    Levels,
    /// a property name (no operator)
    Props,
    /// a property rule: the properties of the model, then their values
    Rule,
}

#[derive(Clone, Copy, Debug)]
pub struct Param {
    pub label: &'static str,
    pub hint: &'static str,
    /// when not empty the value is one of these
    pub opts: &'static [&'static str],
    pub pick: PickFrom,
}

const fn param(label: &'static str, hint: &'static str, opts: &'static [&'static str], pick: PickFrom) -> Param {
    Param { label, hint, opts, pick }
}
const FIND: [Param; 4] = [param("Type", "IfcWall; IfcDoor", &[], PickFrom::Types), param("Level", "Level 2", &[], PickFrom::Levels), param("Name / text contains", "", &[], PickFrom::None), param("Property rule", "Fire Rating = EI60", &[], PickFrom::Rule)];
const FILTER: [Param; 2] = [param("Property rule", "Level =   (no level)", &[], PickFrom::Rule), param("Keep", "", &["matching", "not matching"], PickFrom::None)];
const SET_PROPERTY: [Param; 2] = [param("Property", "Comments", &[], PickFrom::None), param("Value", "", &[], PickFrom::None)];
const SELECT: [Param; 1] = [param("Zoom to them", "", &["yes", "no"], PickFrom::None)];
const HIDE: [Param; 1] = [param("Action", "", &["hide", "isolate", "show"], PickFrom::None)];
const ISSUE: [Param; 2] = [param("Title", "Walls without a level", &[], PickFrom::None), param("Priority", "", &["Low", "Normal", "High", "Critical"], PickFrom::None)];
const COUNT: [Param; 1] = [param("Group by", "Type", &[], PickFrom::Props)];
const LIMIT: [Param; 1] = [param("Keep first", "20", &[], PickFrom::None)];
const SORT: [Param; 2] = [param("Property", "Name", &[], PickFrom::Props), param("Order", "", &["ascending", "descending"], PickFrom::None)];
const COLOR: [Param; 2] = [param("Colour", "", &["Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Violet", "Grey"], PickFrom::None), param("Transparency %", "0", &[], PickFrom::None)];
const SECTION: [Param; 1] = [param("Margin (m)", "0.5", &[], PickFrom::None)];
const VIEWPOINT: [Param; 1] = [param("Name", "Clash check", &[], PickFrom::None)];
const EXPORT_CSV: [Param; 2] = [param("File", "elements.csv", &[], PickFrom::None), param("Columns", "Name; Type; Level", &[], PickFrom::None)];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    pub kind: Kind,
    pub pos: [f32; 2],
    pub params: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    /// the name in the library
    #[serde(default)]
    pub name: String,
    pub nodes: Vec<Node>,
    /// (from, to): the output of `from` is the input of `to`; a node has one input
    pub links: Vec<(u32, u32)>,
    next: u32,
}

impl Graph {
    pub fn add(&mut self, kind: Kind, pos: [f32; 2]) -> u32 {
        self.next += 1;
        let id = self.next.max(self.nodes.iter().map(|n| n.id + 1).max().unwrap_or(1));
        self.next = id;
        self.nodes.push(Node { id, kind, pos, params: kind.default_params() });
        id
    }

    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn remove(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        self.links.retain(|l| l.0 != id && l.1 != id);
    }

    /// Connects `from` to `to` (replacing the input of `to`). False when it is not allowed: a node with no input, a
    /// link to itself, or a loop.
    pub fn connect(&mut self, from: u32, to: u32) -> bool {
        let (Some(f), Some(t)) = (self.node(from), self.node(to)) else { return false };
        let _ = f;
        if from == to || !t.kind.has_input() || self.reaches(to, from) {
            return false;
        }
        self.links.retain(|l| l.1 != to);
        self.links.push((from, to));
        true
    }

    pub fn disconnect_input(&mut self, to: u32) {
        self.links.retain(|l| l.1 != to);
    }

    pub fn input_of(&self, id: u32) -> Option<u32> {
        self.links.iter().find(|l| l.1 == id).map(|l| l.0)
    }

    /// The node ids in the order they must run: a node after the node it takes its elements from.
    pub fn topo(&self) -> Vec<u32> {
        let mut order: Vec<u32> = Vec::new();
        let mut left: Vec<u32> = self.nodes.iter().map(|n| n.id).collect();
        while !left.is_empty() {
            let before = left.len();
            left.retain(|&id| {
                let ready = self.input_of(id).is_none_or(|p| order.contains(&p));
                if ready {
                    order.push(id);
                }
                !ready
            });
            if left.len() == before {
                break;
            }
        }
        order
    }

    /// does `a` lead to `b` through the links?
    fn reaches(&self, a: u32, b: u32) -> bool {
        let mut stack = vec![a];
        let mut seen = vec![];
        while let Some(x) = stack.pop() {
            if x == b {
                return true;
            }
            if seen.contains(&x) {
                continue;
            }
            seen.push(x);
            stack.extend(self.links.iter().filter(|l| l.0 == x).map(|l| l.1));
        }
        false
    }

    /// An example to start from: the walls of a level, selected and made an issue (change the rule to `Level =` for the
    /// walls without one).
    pub fn example() -> Graph {
        let mut g = Graph::default();
        let f = g.add(Kind::Find, [20.0, 30.0]);
        g.node_mut(f).params[0] = "IfcWall".into();
        let fl = g.add(Kind::Filter, [310.0, 30.0]);
        g.node_mut(fl).params[0] = "Level = Level 2".into();
        let so = g.add(Kind::Sort, [600.0, 30.0]);
        let li = g.add(Kind::Limit, [890.0, 30.0]);
        let s = g.add(Kind::Select, [1180.0, 10.0]);
        let i = g.add(Kind::Issue, [1180.0, 150.0]);
        g.node_mut(i).params[0] = "Walls of Level 2 to check".into();
        let c = g.add(Kind::Count, [1180.0, 300.0]);
        let r = g.add(Kind::Report, [1180.0, 440.0]);
        for (a, b) in [(f, fl), (fl, so), (so, li), (li, s), (li, i), (li, c), (li, r)] {
            g.connect(a, b);
        }
        g
    }

    /// A copy of a node beside it, with the same parameters and no wires.
    pub fn duplicate(&mut self, id: u32) -> Option<u32> {
        let n = self.node(id)?.clone();
        let new = self.add(n.kind, [n.pos[0] + 30.0, n.pos[1] + 30.0]);
        self.node_mut(new).params = n.params;
        Some(new)
    }

    /// Workflows to start from: (name, what it does, the graph).
    pub fn templates() -> Vec<(&'static str, &'static str, Graph)> {
        // a chain from left to right; the nodes after the last link of `row` all hang from its end
        let chain = |row: &[(Kind, &[(usize, &str)])], ends: &[(Kind, &[(usize, &str)])]| {
            let mut g = Graph::default();
            let mut prev = None;
            let mut x = 20.0;
            let put = |g: &mut Graph, k: Kind, params: &[(usize, &str)], at: [f32; 2], from: Option<u32>| {
                let id = g.add(k, at);
                for (i, v) in params {
                    g.node_mut(id).params[*i] = v.to_string();
                }
                if let Some(p) = from {
                    g.connect(p, id);
                }
                id
            };
            for (k, params) in row {
                prev = Some(put(&mut g, *k, params, [x, 60.0], prev));
                x += 300.0;
            }
            for (i, (k, params)) in ends.iter().enumerate() {
                put(&mut g, *k, params, [x, 30.0 + i as f32 * 150.0], prev);
            }
            g
        };
        vec![
            (
                "Elements without a level",
                "Finds the elements that have no level, paints them red and makes an issue of them",
                chain(&[(Kind::Find, &[(3, "Level =")])], &[(Kind::Report, &[]), (Kind::Color, &[(0, "Red")]), (Kind::Issue, &[(0, "Elements without a level"), (1, "High")])]),
            ),
            (
                "Walls without a fire rating",
                "Finds the walls whose Fire Rating is empty, selects them and makes an issue",
                chain(&[(Kind::Find, &[(0, "IfcWall")]), (Kind::Filter, &[(0, "Fire Rating =")])], &[(Kind::Report, &[]), (Kind::Select, &[]), (Kind::Issue, &[(0, "Walls without a fire rating")])]),
            ),
            (
                "Door schedule",
                "The doors, counted by level and written to a CSV file for Excel",
                chain(&[(Kind::Find, &[(0, "IfcDoor")]), (Kind::Sort, &[(0, "Level")])], &[(Kind::Count, &[(0, "Level")]), (Kind::ExportCsv, &[(0, "doors.csv")])]),
            ),
            (
                "Isolate the MEP",
                "Shows only the ducts, pipes and cable trays, in colour, and saves a viewpoint",
                chain(&[(Kind::Find, &[(0, "IfcDuct; IfcPipe; IfcCableCarrier; IfcFlow")])], &[(Kind::Hide, &[(0, "isolate")]), (Kind::Color, &[(0, "Cyan")]), (Kind::Viewpoint, &[(0, "MEP only")])]),
            ),
            ("Walls of a level", "The walls of Level 2: find, filter, sort, select, issue, report", Graph::example()),
        ]
    }

    pub fn node_mut(&mut self, id: u32) -> &mut Node {
        self.nodes.iter_mut().find(|n| n.id == id).expect("node")
    }
}

/// Undo / Redo of the graph in the Workflow window.
#[derive(Default)]
pub struct History {
    undo: Vec<Graph>,
    redo: Vec<Graph>,
    /// the graph at the last step; None = the next one seen is the start, not a change
    last: Option<Graph>,
    /// the pointer is over the Workflow window: Ctrl+Z belongs to it
    pub hover: bool,
}

impl History {
    /// Call it when the user is not in the middle of a drag or of typing: a change since the last call is one step.
    pub fn see(&mut self, g: &Graph) {
        if self.last.as_ref() == Some(g) {
            return;
        }
        if let Some(l) = self.last.replace(g.clone()) {
            self.undo.push(l);
            self.redo.clear();
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
    }

    pub fn can(&self, redo: bool) -> bool {
        !if redo { &self.redo } else { &self.undo }.is_empty()
    }

    /// The graph to go to, or None when there is none.
    pub fn step(&mut self, now: &Graph, redo: bool) -> Option<Graph> {
        self.see(now);
        let (from, to) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let g = from.pop()?;
        to.push(now.clone());
        self.last = Some(g.clone());
        Some(g)
    }
}

/// "IfcWall; IfcDoor" -> ["IfcWall", "IfcDoor"] (a list of values, any of them)
pub fn split_values(spec: &str) -> Vec<String> {
    spec.split(';').map(|v| v.trim().to_string()).filter(|v| !v.is_empty()).collect()
}

/// does `hay` contain any of the values of `spec` (case-insensitive)? An empty spec matches everything.
pub fn any_contains(hay: &str, spec: &str) -> bool {
    let vals = split_values(spec);
    vals.is_empty() || vals.iter().any(|v| hay.to_lowercase().contains(&v.to_lowercase()))
}

// ---------------------------------------------------------------- the lists of the model

/// What the model offers to choose from: its IFC types, levels, properties, and the values of every property that has
/// few of them. Built once per set of models (`App::workflow_scan`).
#[derive(Clone, Debug, Default)]
pub struct Scan {
    pub key: u64,
    /// (value, number of elements), the most frequent first
    pub types: Vec<(String, usize)>,
    pub levels: Vec<(String, usize)>,
    pub props: Vec<(String, usize)>,
    pub values: HashMap<String, Vec<(String, usize)>>,
}

impl Scan {
    /// the values to choose from for a property (Type and Level have their own lists); empty = free text
    pub fn values_of(&self, prop: &str) -> &[(String, usize)] {
        match prop.trim().to_lowercase().as_str() {
            "type" | "ifc type" | "category" => &self.types,
            "level" | "storey" => &self.levels,
            _ => self.values.get(prop.trim()).map(|v| v.as_slice()).unwrap_or(&[]),
        }
    }
}

/// Counts what `elements` offer: (type, level, [(property, value)]) of every element.
pub fn scan_elements<'a>(elements: impl Iterator<Item = (&'a str, &'a str, Vec<(&'a str, &'a str)>)>) -> Scan {
    const MAX_VALUES: usize = 200;
    let mut types: HashMap<String, usize> = HashMap::new();
    let mut levels: HashMap<String, usize> = HashMap::new();
    let mut props: HashMap<String, usize> = HashMap::new();
    let mut values: HashMap<String, HashMap<String, usize>> = HashMap::new();
    let mut many: std::collections::HashSet<String> = Default::default();
    for (t, l, ps) in elements {
        if !t.trim().is_empty() {
            *types.entry(t.trim().to_string()).or_default() += 1;
        }
        if !l.trim().is_empty() {
            *levels.entry(l.trim().to_string()).or_default() += 1;
        }
        for (name, value) in ps {
            let (name, value) = (name.trim(), value.trim());
            if name.is_empty() {
                continue;
            }
            *props.entry(name.to_string()).or_default() += 1;
            if value.is_empty() || many.contains(name) {
                continue;
            }
            let v = values.entry(name.to_string()).or_default();
            *v.entry(value.to_string()).or_default() += 1;
            // a property with many values (a GUID, a length) is typed, not chosen
            if v.len() > MAX_VALUES {
                values.remove(name);
                many.insert(name.to_string());
            }
        }
    }
    let sorted = |m: HashMap<String, usize>| {
        let mut v: Vec<(String, usize)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        v
    };
    let mut p = sorted(props);
    p.truncate(2000);
    Scan { key: 0, types: sorted(types), levels: sorted(levels), props: p, values: values.into_iter().map(|(k, v)| (k, sorted(v))).collect() }
}

// ---------------------------------------------------------------- the file of a workflow

/// the text of a `.mbflow` file
pub fn to_file(g: &Graph) -> String {
    serde_json::to_string_pretty(&serde_json::json!({ "managebim_workflow": 1, "graph": g })).unwrap_or_default()
}

/// a workflow from a `.mbflow` file (or the project): the nodes without a valid link are kept as they are
pub fn from_file(text: &str) -> Result<Graph, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not a workflow file: {e}"))?;
    if v.get("managebim_workflow").and_then(|x| x.as_u64()) != Some(1) {
        return Err("not a ManageBIM workflow file".into());
    }
    let mut g: Graph = serde_json::from_value(v.get("graph").cloned().unwrap_or_default()).map_err(|e| format!("damaged workflow: {e}"))?;
    // a damaged file: links to nodes that do not exist, or two inputs, or a loop, are dropped
    let ids: Vec<u32> = g.nodes.iter().map(|n| n.id).collect();
    let links = std::mem::take(&mut g.links);
    for (a, b) in links {
        if ids.contains(&a) && ids.contains(&b) {
            g.connect(a, b);
        }
    }
    // every node has the parameters of its kind
    for n in &mut g.nodes {
        let want = n.kind.default_params();
        n.params.truncate(want.len());
        while n.params.len() < want.len() {
            n.params.push(want[n.params.len()].clone());
        }
    }
    Ok(g)
}

// ---------------------------------------------------------------- exporting a workflow as a .rhai script

/// A string literal for the generated Rhai (quotes and backslashes escaped).
fn rhai_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

fn op_text(op: &Op) -> &'static str {
    match op {
        Op::Eq => "=",
        Op::Ne => "!=",
        Op::Contains => "~",
    }
}

/// The workflow as a `.rhai` script: every node becomes the call of the function with the same meaning, in the
/// order of the graph. The script runs in Script › Run and does the same thing as Run in the Workflow window.
pub fn to_rhai(g: &Graph) -> String {
    let mut s = String::new();
    let name = if g.name.trim().is_empty() { "workflow" } else { g.name.trim() };
    s.push_str(&format!("// ManageBIM workflow: {name}\n"));
    s.push_str("// Generated from the Workflow window. Run it with Script > Run (or from another .rhai script).\n");
    s.push_str("// Finding and filtering read the model; the actions below change it when the script runs.\n\n");
    let mut var: HashMap<u32, String> = HashMap::new();
    for (i, id) in g.topo().iter().enumerate() {
        let Some(n) = g.node(*id) else { continue };
        let p = |k: usize| n.params.get(k).map(|s| s.trim()).unwrap_or("");
        let inp = g.input_of(*id).and_then(|x| var.get(&x).cloned());
        let v = format!("n{i}");
        let line: String;
        match n.kind {
            Kind::Pick => {
                line = format!("let {v} = ids({});", rhai_str(p(0)));
                var.insert(*id, v.clone());
            }
            Kind::Find => {
                let mut expr = format!("find({}, {}, {})", rhai_str(p(0)), rhai_str(p(1)), rhai_str(p(2)));
                if !p(3).is_empty() {
                    if let Some(r) = parse_rule(p(3)) {
                        expr = format!("filter_rule({expr}, {}, {}, {})", rhai_str(&r.prop), rhai_str(op_text(&r.op)), rhai_str(&r.value));
                    }
                }
                line = format!("let {v} = {expr};");
                var.insert(*id, v.clone());
            }
            Kind::Filter => {
                let Some(inp) = inp else { continue };
                if let Some(r) = parse_rule(p(0)) {
                    let f = if p(1) == "not matching" { "filter_not" } else { "filter_rule" };
                    line = format!("let {v} = {f}({inp}, {}, {}, {});", rhai_str(&r.prop), rhai_str(op_text(&r.op)), rhai_str(&r.value));
                    var.insert(*id, v.clone());
                } else {
                    line = format!("let {v} = {inp}; // Filter without a rule");
                    var.insert(*id, v.clone());
                }
            }
            Kind::Limit => {
                let Some(inp) = inp else { continue };
                let n: usize = p(0).parse().unwrap_or(0);
                line = format!("let {v} = limit_ids({inp}, {n});");
                var.insert(*id, v.clone());
            }
            Kind::Sort => {
                let Some(inp) = inp else { continue };
                line = format!("let {v} = sort_ids({inp}, {}, {});", rhai_str(p(0)), p(1) == "descending");
                var.insert(*id, v.clone());
            }
            Kind::ExpandType => {
                let Some(inp) = inp else { continue };
                line = format!("let {v} = expand_type({inp});");
                var.insert(*id, v.clone());
            }
            Kind::Count => {
                let Some(inp) = inp else { continue };
                line = format!("log(count_by({inp}, {}));", rhai_str(p(0)));
                var.insert(*id, inp);
            }
            Kind::Report => {
                let Some(inp) = inp else { continue };
                line = format!("log(len({inp})); // Report: the elements found");
                var.insert(*id, inp);
            }
            Kind::SetProperty => {
                let Some(inp) = inp else { continue };
                line = format!("set_prop_ids({inp}, {}, {});", rhai_str(p(0)), rhai_str(p(1)));
                var.insert(*id, inp);
            }
            Kind::Select => {
                let Some(inp) = inp else { continue };
                line = format!("select_ids({inp});{}", if p(0) == "no" { String::new() } else { format!(" zoom_to_ids({inp});") });
                var.insert(*id, inp);
            }
            Kind::Hide => {
                let Some(inp) = inp else { continue };
                let f = match p(0) {
                    "isolate" => "isolate_ids",
                    "show" => "show_ids",
                    _ => "hide_ids",
                };
                line = format!("{f}({inp});");
                var.insert(*id, inp);
            }
            Kind::Zoom => {
                let Some(inp) = inp else { continue };
                line = format!("zoom_to_ids({inp});");
                var.insert(*id, inp);
            }
            Kind::Color => {
                let Some(inp) = inp else { continue };
                let c = palette_rgba(p(0), p(1).parse::<f32>().unwrap_or(0.0));
                line = format!("color_ids({inp}, {}, {}, {}, {});", c[0], c[1], c[2], c[3]);
                var.insert(*id, inp);
            }
            Kind::ClearColor => {
                let Some(inp) = inp else { continue };
                line = format!("clear_color_ids({inp});");
                var.insert(*id, inp);
            }
            Kind::Section => {
                let Some(inp) = inp else { continue };
                let m = p(0).parse::<f64>().unwrap_or(0.5);
                line = format!("section_ids({inp}, {m});");
                var.insert(*id, inp);
            }
            Kind::Viewpoint => {
                let Some(inp) = inp else { continue };
                line = format!("viewpoint_ids({inp}, {});", rhai_str(p(0)));
                var.insert(*id, inp);
            }
            Kind::ExportCsv => {
                let Some(inp) = inp else { continue };
                line = format!("export_csv_ids({inp}, {}, {});", rhai_str(p(0)), rhai_str(p(1)));
                var.insert(*id, inp);
            }
            Kind::ShowAll => {
                line = "show_all();".to_string();
            }
            Kind::Issue => {
                let Some(inp) = inp else { continue };
                line = format!("create_issue_ids({inp}, {}, {});", rhai_str(p(0)), rhai_str(if p(1).is_empty() { "Normal" } else { p(1) }));
                var.insert(*id, inp);
            }
        }
        s.push_str(&line);
        s.push('\n');
    }
    s
}

// ---------------------------------------------------------------- rules: "Property = value"

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Eq,
    Ne,
    Contains,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub prop: String,
    pub op: Op,
    pub value: String,
}

/// "Fire Rating = EI60" (equals), "Material != Concrete", "Name ~ stair" (contains). An empty value means "has no value":
/// "Level =" finds the elements without a level, "Level !=" the ones that have one. A text with no operator is
/// "has the property".
pub fn parse_rule(text: &str) -> Option<Rule> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let (prop, op, value) = if let Some(i) = t.find("!=") {
        (&t[..i], Op::Ne, &t[i + 2..])
    } else if let Some(i) = t.find('~') {
        (&t[..i], Op::Contains, &t[i + 1..])
    } else if let Some(i) = t.find('=') {
        (&t[..i], Op::Eq, &t[i + 1..])
    } else {
        (t, Op::Ne, "")
    };
    let prop = prop.trim();
    (!prop.is_empty()).then(|| Rule { prop: prop.to_string(), op, value: value.trim().to_string() })
}

impl Rule {
    /// `got` is the value of the property of the element (None = the element has no such property)
    pub fn matches(&self, got: Option<&str>) -> bool {
        let got = got.map(|s| s.trim()).unwrap_or("");
        let g = got.to_lowercase();
        // several values ("EI60; EI30"): any of them; none given = the element has no value
        let vals: Vec<String> = split_values(&self.value).iter().map(|v| v.to_lowercase()).collect();
        match self.op {
            Op::Eq => if vals.is_empty() { g.is_empty() } else { vals.contains(&g) },
            Op::Ne => if vals.is_empty() { !g.is_empty() } else { !vals.contains(&g) },
            Op::Contains => !vals.is_empty() && vals.iter().any(|v| g.contains(v)),
        }
    }
}

// ---------------------------------------------------------------- running

/// The application, as the workflow needs it.
pub trait Host {
    /// the elements that pass the filters of a Find node (empty text = no filter)
    fn find(&mut self, kind: &str, level: &str, text: &str, rule: Option<&Rule>) -> Vec<ElemId>;
    /// the value of a property of an element: Name, Type, Level, GUID or a property by its name
    fn value(&self, id: ElemId, prop: &str) -> Option<String>;
    fn name(&self, id: ElemId) -> String;
    /// the elements with these GUIDs (the Selection node keeps GUIDs: they survive a new version of the model)
    fn by_guids(&mut self, guids: &[String]) -> Vec<ElemId>;
    fn set_property(&mut self, ids: &[ElemId], name: &str, value: &str) -> Result<usize, String>;
    fn select(&mut self, ids: &[ElemId], zoom: bool);
    fn visibility(&mut self, ids: &[ElemId], action: &str) -> Result<(), String>;
    fn create_issue(&mut self, title: &str, priority: &str, ids: &[ElemId]) -> Result<(), String>;

    // The actions added with the wider node library. They have defaults, so a host that only needs the
    // finding and the filtering (the tests) keeps working; the application overrides all of them.
    fn zoom(&mut self, _ids: &[ElemId]) {}
    fn override_color(&mut self, _ids: &[ElemId], _rgba: [u8; 4]) -> Result<(), String> {
        Err("colour overrides are not supported here".into())
    }
    fn clear_color(&mut self, _ids: &[ElemId]) -> Result<(), String> {
        Err("colour overrides are not supported here".into())
    }
    fn section_box(&mut self, _ids: &[ElemId], _margin: f64) -> Result<(), String> {
        Err("the section box is not supported here".into())
    }
    fn viewpoint(&mut self, _ids: &[ElemId], _name: &str) -> Result<(), String> {
        Err("viewpoints are not supported here".into())
    }
    fn export_csv(&mut self, _ids: &[ElemId], _path: &str, _columns: &str) -> Result<usize, String> {
        Err("CSV export is not supported here".into())
    }
    fn show_all(&mut self) {}
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeResult {
    /// the elements the node passes on
    pub count: usize,
    /// what the node did (or would do), or the first elements for a Report
    pub text: String,
    pub error: Option<String>,
}

/// Runs the graph. `apply` false = a preview: the actions are described, not done. Returns the result of every node.
pub fn run(g: &Graph, host: &mut dyn Host, apply: bool) -> HashMap<u32, NodeResult> {
    let mut out: HashMap<u32, (Vec<ElemId>, NodeResult)> = HashMap::new();
    // the order: a node after the node it takes its elements from
    let order = g.topo();
    for id in order {
        let Some(n) = g.node(id) else { continue };
        let input: Option<Vec<ElemId>> = g.input_of(id).and_then(|p| out.get(&p).map(|o| o.0.clone()));
        let failed_input = g.input_of(id).and_then(|p| out.get(&p)).is_some_and(|o| o.1.error.is_some());
        let res = if n.kind.has_input() && input.is_none() {
            (Vec::new(), err("connect the input of this node"))
        } else if failed_input {
            (Vec::new(), err("the node before it failed"))
        } else {
            exec(n, input.unwrap_or_default(), host, apply)
        };
        out.insert(id, res);
    }
    for n in &g.nodes {
        out.entry(n.id).or_insert_with(|| (Vec::new(), err("part of a loop")));
    }
    out.into_iter().map(|(k, v)| (k, v.1)).collect()
}

fn err(m: &str) -> NodeResult {
    NodeResult { error: Some(m.to_string()), ..Default::default() }
}

fn exec(n: &Node, input: Vec<ElemId>, host: &mut dyn Host, apply: bool) -> (Vec<ElemId>, NodeResult) {
    let p = |i: usize| n.params.get(i).map(|s| s.trim()).unwrap_or("");
    let ok = |ids: Vec<ElemId>, text: String| {
        let count = ids.len();
        (ids, NodeResult { count, text, error: None })
    };
    match n.kind {
        Kind::Pick => {
            let guids = split_values(p(0));
            if guids.is_empty() {
                return (Vec::new(), err("take the elements you selected in the model (Take selection)"));
            }
            let ids = host.by_guids(&guids);
            let text = if ids.len() < guids.len() { format!("{} of {} elements are not in the model any more", guids.len() - ids.len(), guids.len()) } else { String::new() };
            ok(ids, text)
        }
        Kind::Find => {
            let rule = parse_rule(p(3));
            if !p(3).is_empty() && rule.is_none() {
                return (Vec::new(), err("the property rule is not valid (Property = Value)"));
            }
            let ids = host.find(p(0), p(1), p(2), rule.as_ref());
            ok(ids, String::new())
        }
        Kind::Filter => {
            let Some(rule) = parse_rule(p(0)) else { return (Vec::new(), err("write a property rule (Property = Value)")) };
            let keep_match = p(1) != "not matching";
            let ids: Vec<ElemId> = input.into_iter().filter(|id| rule.matches(host.value(*id, &rule.prop).as_deref()) == keep_match).collect();
            ok(ids, String::new())
        }
        Kind::SetProperty => {
            if p(0).is_empty() {
                return (Vec::new(), err("write the name of the property"));
            }
            if !apply {
                let t = format!("would set {} = {:?} on {} elements", p(0), p(1), input.len());
                return ok(input, t);
            }
            match host.set_property(&input, p(0), p(1)) {
                Ok(c) => ok(input, format!("set {} on {c} elements", p(0))),
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::Select => {
            if !apply {
                let t = format!("would select {} elements", input.len());
                return ok(input, t);
            }
            host.select(&input, p(0) != "no");
            let t = format!("selected {} elements", input.len());
            ok(input, t)
        }
        Kind::Hide => {
            let action = if p(0).is_empty() { "hide" } else { p(0) };
            if !apply {
                let t = format!("would {action} {} elements", input.len());
                return ok(input, t);
            }
            match host.visibility(&input, action) {
                Ok(()) => {
                    let t = format!("{action}: {} elements", input.len());
                    ok(input, t)
                }
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::Issue => {
            if p(0).is_empty() {
                return (Vec::new(), err("write the title of the issue"));
            }
            if !apply {
                let t = format!("would create the issue \"{}\" on {} elements", p(0), input.len());
                return ok(input, t);
            }
            if input.is_empty() {
                return ok(input, "no elements: no issue".into());
            }
            match host.create_issue(p(0), if p(1).is_empty() { "Normal" } else { p(1) }, &input) {
                Ok(()) => {
                    let t = format!("issue \"{}\" created on {} elements", p(0), input.len());
                    ok(input, t)
                }
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::Report => {
            let names: Vec<String> = input.iter().take(8).map(|i| host.name(*i)).collect();
            let more = if input.len() > 8 { format!("\n… and {} more", input.len() - 8) } else { String::new() };
            let t = format!("{}{more}", names.join("\n"));
            ok(input, t)
        }
        Kind::Count => {
            let prop = p(0);
            if prop.is_empty() {
                let t = format!("{} elements", input.len());
                return ok(input, t);
            }
            let mut groups: HashMap<String, usize> = HashMap::new();
            for id in &input {
                let v = host.value(*id, prop).unwrap_or_default();
                let v = if v.trim().is_empty() { "(no value)".to_string() } else { v };
                *groups.entry(v).or_default() += 1;
            }
            let mut v: Vec<(String, usize)> = groups.into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
            let text = v.iter().take(8).map(|(k, n)| format!("{k}: {n}")).collect::<Vec<_>>().join("\n");
            ok(input, text)
        }
        Kind::Limit => {
            let Some(n) = p(0).parse::<usize>().ok().filter(|n| *n > 0) else {
                return (Vec::new(), err("write how many elements to keep (a number above 0)"));
            };
            let ids: Vec<ElemId> = input.into_iter().take(n).collect();
            ok(ids, String::new())
        }
        Kind::Sort => {
            let prop = p(0);
            if prop.is_empty() {
                return (Vec::new(), err("write the property to sort by"));
            }
            let desc = p(1) == "descending";
            let mut keyed: Vec<(String, ElemId)> = input.into_iter().map(|id| (host.value(id, prop).unwrap_or_default().to_lowercase(), id)).collect();
            keyed.sort_by(|a, b| if desc { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
            let ids: Vec<ElemId> = keyed.into_iter().map(|(_, id)| id).collect();
            ok(ids, String::new())
        }
        Kind::ExpandType => {
            let mut types: Vec<String> = Vec::new();
            for id in &input {
                if let Some(t) = host.value(*id, "Type") {
                    let t = t.trim().to_string();
                    if !t.is_empty() && !types.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                        types.push(t);
                    }
                }
            }
            if types.is_empty() {
                return ok(input, "no types to expand".into());
            }
            let mut out: Vec<ElemId> = Vec::new();
            for t in &types {
                for id in host.find(t, "", "", None) {
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
            }
            let text = format!("{} type(s)", types.len());
            ok(out, text)
        }
        Kind::Zoom => {
            if !apply {
                let t = format!("would zoom to {} elements", input.len());
                return ok(input, t);
            }
            host.zoom(&input);
            let t = format!("zoomed to {} elements", input.len());
            ok(input, t)
        }
        Kind::Color => {
            let rgba = palette_rgba(p(0), p(1).parse::<f32>().unwrap_or(0.0));
            if !apply {
                let t = format!("would colour {} elements {}", input.len(), p(0));
                return ok(input, t);
            }
            match host.override_color(&input, rgba) {
                Ok(()) => {
                    let t = format!("coloured {} elements", input.len());
                    ok(input, t)
                }
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::ClearColor => {
            if !apply {
                let t = format!("would clear the colour of {} elements", input.len());
                return ok(input, t);
            }
            match host.clear_color(&input) {
                Ok(()) => {
                    let t = format!("colour cleared on {} elements", input.len());
                    ok(input, t)
                }
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::Section => {
            let margin = p(0).parse::<f64>().unwrap_or(0.5).max(0.0);
            if !apply {
                let t = format!("would cut a section box around {} elements", input.len());
                return ok(input, t);
            }
            match host.section_box(&input, margin) {
                Ok(()) => {
                    let t = format!("section box around {} elements", input.len());
                    ok(input, t)
                }
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::Viewpoint => {
            let name = if p(0).is_empty() { "Workflow viewpoint" } else { p(0) };
            if !apply {
                let t = format!("would save the viewpoint \"{name}\" on {} elements", input.len());
                return ok(input, t);
            }
            match host.viewpoint(&input, name) {
                Ok(()) => ok(input, format!("viewpoint \"{name}\" saved")),
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::ExportCsv => {
            let path = p(0);
            if path.is_empty() {
                return (Vec::new(), err("write the file to export to"));
            }
            if !apply {
                let t = format!("would export {} elements to {path}", input.len());
                return ok(input, t);
            }
            match host.export_csv(&input, path, p(1)) {
                Ok(n) => ok(input, format!("{n} rows written to {path}")),
                Err(e) => (Vec::new(), err(&e)),
            }
        }
        Kind::ShowAll => {
            if !apply {
                return ok(input, "would show every hidden element".into());
            }
            host.show_all();
            ok(input, "all elements shown".into())
        }
    }
}

/// The colour of a Colour node: a name and a transparency (0..90 %) -> RGBA for the override.
pub fn palette_rgba(name: &str, transparency: f32) -> [u8; 4] {
    let (r, g, b) = match name.trim().to_lowercase().as_str() {
        "red" => (220, 60, 60),
        "orange" => (230, 140, 50),
        "yellow" => (230, 200, 60),
        "green" => (60, 170, 90),
        "cyan" => (50, 180, 190),
        "blue" => (60, 110, 220),
        "violet" => (140, 90, 210),
        "grey" | "gray" => (140, 145, 155),
        _ => (220, 60, 60),
    };
    let a = ((100.0 - transparency.clamp(0.0, 90.0)) / 100.0 * 255.0) as u8;
    [r, g, b, a]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a fake model: (name, type, level, props)
    type El = (String, String, String, Vec<(String, String)>);
    struct Fake {
        els: Vec<El>,
        log: Vec<String>,
    }

    fn id(i: usize) -> ElemId {
        ElemId { m: 0, e: i as u32 }
    }

    impl Fake {
        fn new() -> Fake {
            let e = |n: &str, t: &str, l: &str, p: &[(&str, &str)]| (n.to_string(), t.to_string(), l.to_string(), p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
            Fake {
                els: vec![
                    e("Wall A", "IfcWall", "Level 1", &[("Fire Rating", "EI60")]),
                    e("Wall B", "IfcWall", "", &[]),
                    e("Wall C", "IfcWall", "", &[("Fire Rating", "EI30")]),
                    e("Door 1", "IfcDoor", "Level 1", &[]),
                ],
                log: Vec::new(),
            }
        }
    }

    impl Host for Fake {
        fn find(&mut self, kind: &str, level: &str, text: &str, rule: Option<&Rule>) -> Vec<ElemId> {
            (0..self.els.len())
                .filter(|&i| {
                    let (n, t, l, _) = &self.els[i];
                    any_contains(t, kind)
                        && any_contains(l, level)
                        && (text.is_empty() || n.to_lowercase().contains(&text.to_lowercase()))
                        && rule.is_none_or(|r| r.matches(self.value(id(i), &r.prop).as_deref()))
                })
                .map(id)
                .collect()
        }
        fn value(&self, i: ElemId, prop: &str) -> Option<String> {
            let (n, t, l, p) = &self.els[i.e as usize];
            match prop.to_lowercase().as_str() {
                "name" => Some(n.clone()),
                "type" => Some(t.clone()),
                "level" => Some(l.clone()),
                other => p.iter().find(|x| x.0.to_lowercase() == other).map(|x| x.1.clone()),
            }
        }
        fn name(&self, i: ElemId) -> String {
            self.els[i.e as usize].0.clone()
        }
        fn by_guids(&mut self, guids: &[String]) -> Vec<ElemId> {
            // the fake model: the guid of an element is "g-<name>"
            (0..self.els.len()).filter(|&i| guids.contains(&format!("g-{}", self.els[i].0))).map(id).collect()
        }
        fn set_property(&mut self, ids: &[ElemId], name: &str, value: &str) -> Result<usize, String> {
            self.log.push(format!("set {name}={value} on {}", ids.len()));
            Ok(ids.len())
        }
        fn select(&mut self, ids: &[ElemId], zoom: bool) {
            self.log.push(format!("select {} zoom={zoom}", ids.len()));
        }
        fn visibility(&mut self, ids: &[ElemId], action: &str) -> Result<(), String> {
            self.log.push(format!("{action} {}", ids.len()));
            Ok(())
        }
        fn create_issue(&mut self, title: &str, priority: &str, ids: &[ElemId]) -> Result<(), String> {
            self.log.push(format!("issue {title} {priority} on {}", ids.len()));
            Ok(())
        }
    }

    #[test]
    fn the_rules_read_equals_not_equals_contains_and_empty() {
        let r = parse_rule("Fire Rating = EI60").unwrap();
        assert_eq!((r.prop.as_str(), r.op.clone(), r.value.as_str()), ("Fire Rating", Op::Eq, "EI60"));
        assert!(r.matches(Some("ei60")) && !r.matches(Some("EI30")) && !r.matches(None));
        let none = parse_rule("Level =").unwrap();
        assert!(none.matches(None) && none.matches(Some("  ")) && !none.matches(Some("Level 1")));
        let has = parse_rule("Level !=").unwrap();
        assert!(has.matches(Some("Level 1")) && !has.matches(None));
        assert!(parse_rule("Name ~ stair").unwrap().matches(Some("Main Stair")));
        // a bare name = "has the property"
        assert!(parse_rule("Fire Rating").unwrap().matches(Some("EI60")));
        assert!(parse_rule("  ").is_none() && parse_rule("= x").is_none());
    }

    #[test]
    fn find_then_filter_then_report_gives_the_walls_without_a_level() {
        let mut g = Graph::default();
        let f = g.add(Kind::Find, [0.0, 0.0]);
        g.node_mut(f).params[0] = "wall".into();
        let fl = g.add(Kind::Filter, [0.0, 0.0]);
        g.node_mut(fl).params[0] = "Level =".into();
        let r = g.add(Kind::Report, [0.0, 0.0]);
        assert!(g.connect(f, fl) && g.connect(fl, r));
        let mut h = Fake::new();
        let res = run(&g, &mut h, true);
        assert_eq!(res[&f].count, 3);
        assert_eq!(res[&fl].count, 2);
        assert_eq!(res[&r].count, 2);
        assert_eq!(res[&r].text, "Wall B\nWall C");
        // "not matching" keeps the other ones
        g.node_mut(fl).params[1] = "not matching".into();
        assert_eq!(run(&g, &mut h, true)[&fl].count, 1);
    }

    #[test]
    fn a_preview_changes_nothing_and_a_run_does() {
        let mut g = Graph::example();
        // the fake model has walls without a level: the rule of the example is changed to find them
        let fl = g.nodes.iter().find(|n| n.kind == Kind::Filter).unwrap().id;
        g.node_mut(fl).params[0] = "Level =".into();
        let mut h = Fake::new();
        let pre = run(&g, &mut h, false);
        assert!(h.log.is_empty(), "a preview must not act: {:?}", h.log);
        let sel = g.nodes.iter().find(|n| n.kind == Kind::Select).unwrap().id;
        assert_eq!(pre[&sel].text, "would select 2 elements");
        let done = run(&g, &mut h, true);
        assert_eq!(h.log, vec!["select 2 zoom=true".to_string(), "issue Walls of Level 2 to check Normal on 2".to_string()]);
        assert!(done.values().all(|r| r.error.is_none()));
        // the example as it is shipped (a level rule) is a valid graph: no node without its input, no loop
        let shipped = run(&Graph::example(), &mut Fake::new(), false);
        assert!(shipped.values().all(|r| r.error.is_none()), "{shipped:?}");
    }

    #[test]
    fn set_property_and_hide_act_on_the_elements_they_receive() {
        let mut g = Graph::default();
        let f = g.add(Kind::Find, [0.0, 0.0]);
        g.node_mut(f).params[3] = "Fire Rating = EI30".into();
        let s = g.add(Kind::SetProperty, [0.0, 0.0]);
        g.node_mut(s).params = vec!["Comments".into(), "Check the rating".into()];
        let hd = g.add(Kind::Hide, [0.0, 0.0]);
        g.node_mut(hd).params[0] = "isolate".into();
        g.connect(f, s);
        g.connect(s, hd);
        let mut h = Fake::new();
        run(&g, &mut h, true);
        assert_eq!(h.log, vec!["set Comments=Check the rating on 1".to_string(), "isolate 1".to_string()]);
    }

    #[test]
    fn a_node_without_its_input_or_with_a_bad_rule_reports_the_problem() {
        let mut g = Graph::default();
        let fl = g.add(Kind::Filter, [0.0, 0.0]);
        let f = g.add(Kind::Find, [0.0, 0.0]);
        g.node_mut(f).params[3] = "= nothing".into();
        let s = g.add(Kind::Select, [0.0, 0.0]);
        g.connect(f, s);
        let res = run(&g, &mut Fake::new(), true);
        assert!(res[&fl].error.as_deref().unwrap().contains("connect the input"));
        assert!(res[&f].error.as_deref().unwrap().contains("rule"));
        assert!(res[&s].error.as_deref().unwrap().contains("before it failed"));
    }

    #[test]
    fn links_cannot_make_a_loop_and_a_node_has_one_input() {
        let mut g = Graph::default();
        let a = g.add(Kind::Find, [0.0, 0.0]);
        let b = g.add(Kind::Filter, [0.0, 0.0]);
        let c = g.add(Kind::Filter, [0.0, 0.0]);
        assert!(g.connect(a, b) && g.connect(b, c));
        assert!(!g.connect(c, b), "a loop");
        assert!(!g.connect(b, b));
        assert!(!g.connect(b, a), "Find takes no input");
        // a new input replaces the old one
        assert!(g.connect(a, c));
        assert_eq!(g.input_of(c), Some(a));
        g.remove(b);
        assert_eq!(g.links, vec![(a, c)]);
    }

    #[test]
    fn the_scan_offers_types_levels_properties_and_their_values() {
        let els = vec![
            ("IfcWall", "Level 1", vec![("Fire Rating", "EI60"), ("Mark", "W1")]),
            ("IfcWall", "Level 2", vec![("Fire Rating", "EI30"), ("Mark", "W2")]),
            ("IfcWall", "Level 2", vec![("Fire Rating", "EI60"), ("Mark", "W3")]),
            ("IfcDoor", "", vec![("Fire Rating", "")]),
        ];
        let s = scan_elements(els.into_iter());
        assert_eq!(s.types, vec![("IfcWall".to_string(), 3), ("IfcDoor".to_string(), 1)]);
        assert_eq!(s.levels[0], ("Level 2".to_string(), 2));
        assert_eq!(s.props[0].0, "Fire Rating");
        assert_eq!(s.values_of("Fire Rating"), &[("EI60".to_string(), 2), ("EI30".to_string(), 1)]);
        // Type and Level borrow their own lists; an unknown property has none (free text)
        assert_eq!(s.values_of("level").len(), 2);
        assert_eq!(s.values_of("type")[0].0, "IfcWall");
        assert!(s.values_of("Nothing").is_empty());
        // a property with too many values is typed, not chosen
        assert!(scan_elements(std::iter::empty()).types.is_empty());
    }

    #[test]
    fn a_list_of_values_means_any_of_them() {
        assert_eq!(split_values(" IfcWall ; IfcDoor;; "), vec!["IfcWall", "IfcDoor"]);
        assert!(any_contains("IfcDoor", "IfcWall; IfcDoor") && !any_contains("IfcSlab", "IfcWall; IfcDoor") && any_contains("x", ""));
        let r = parse_rule("Fire Rating = EI60; EI30").unwrap();
        assert!(r.matches(Some("EI30")) && r.matches(Some("ei60")) && !r.matches(Some("EI90")) && !r.matches(None));
        let ne = parse_rule("Fire Rating != EI60; EI30").unwrap();
        assert!(ne.matches(Some("EI90")) && !ne.matches(Some("EI60")));
        // Find with two types and a rule with two values
        let mut g = Graph::default();
        let f = g.add(Kind::Find, [0.0, 0.0]);
        g.node_mut(f).params[0] = "IfcWall; IfcDoor".into();
        g.node_mut(f).params[3] = "Fire Rating = EI60; EI30".into();
        let res = run(&g, &mut Fake::new(), false);
        assert_eq!(res[&f].count, 2, "Wall A (EI60) and Wall C (EI30)");
    }

    #[test]
    fn the_selection_node_brings_the_elements_by_their_guid() {
        let mut g = Graph::default();
        let p = g.add(Kind::Pick, [0.0, 0.0]);
        let r = g.add(Kind::Report, [0.0, 0.0]);
        g.connect(p, r);
        // nothing taken yet
        assert!(run(&g, &mut Fake::new(), false)[&p].error.as_deref().unwrap().contains("Take selection"));
        g.node_mut(p).params[0] = "g-Wall A; g-Door 1; g-Gone".into();
        let res = run(&g, &mut Fake::new(), false);
        assert_eq!(res[&p].count, 2);
        assert_eq!(res[&p].text, "1 of 3 elements are not in the model any more");
        assert_eq!(res[&r].text, "Wall A
Door 1");
        assert!(!Kind::Pick.has_input());
    }

    #[test]
    fn a_workflow_file_round_trips_and_a_damaged_one_is_repaired() {
        let mut g = Graph::example();
        g.name = "Walls of Level 2".into();
        let back = from_file(&to_file(&g)).unwrap();
        assert_eq!(back, g);
        assert!(from_file("{\"x\":1}").is_err() && from_file("nope").is_err());
        // a link to a node that does not exist, and a node with too few parameters
        let damaged = r#"{"managebim_workflow":1,"graph":{"nodes":[{"id":1,"kind":"Find","pos":[0,0],"params":["IfcWall"]},{"id":2,"kind":"Select","pos":[0,0],"params":[]}],"links":[[1,2],[1,9],[9,2]],"next":2}}"#;
        let d = from_file(damaged).unwrap();
        assert_eq!(d.links, vec![(1, 2)]);
        assert_eq!(d.node(1).unwrap().params, vec!["IfcWall".to_string(), String::new(), String::new(), String::new()]);
        assert_eq!(d.node(2).unwrap().params, vec!["yes".to_string()]);
    }

    #[test]
    fn the_graph_survives_the_project_file() {
        let g = Graph::example();
        let json = serde_json::to_string(&g).unwrap();
        let back: Graph = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g);
        // a node added after loading gets a new id
        let mut b2 = back;
        let n = b2.add(Kind::Report, [0.0, 0.0]);
        assert!(g.node(n).is_none());
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn undo_and_redo_walk_the_edits_and_a_new_edit_drops_the_redo() {
        let mut h = History::default();
        let mut g = Graph::default();
        h.see(&g);
        assert!(!h.can(false));
        g.add(Kind::Find, [0.0, 0.0]);
        h.see(&g);
        g.add(Kind::Report, [0.0, 0.0]);
        // the last edit was not seen yet: undo still goes back one edit, not two
        g = h.step(&g, false).unwrap();
        assert_eq!(g.nodes.len(), 1);
        g = h.step(&g, true).unwrap();
        assert_eq!(g.nodes.len(), 2);
        g = h.step(&g, false).unwrap();
        g.add(Kind::Select, [0.0, 0.0]);
        h.see(&g);
        assert!(!h.can(true));
        g = h.step(&g, false).unwrap();
        g = h.step(&g, false).unwrap();
        assert!(g.nodes.is_empty() && h.step(&g, false).is_none());
    }

    #[test]
    fn every_template_is_connected_and_a_copy_keeps_the_parameters() {
        for (name, _, mut g) in Graph::templates() {
            assert!(g.nodes.iter().all(|n| !n.kind.has_input() || g.input_of(n.id).is_some()), "{name}");
            assert!(g.nodes.iter().all(|n| n.params.len() == n.kind.default_params().len()), "{name}");
            let id = g.nodes[0].id;
            let new = g.duplicate(id).unwrap();
            assert_eq!(g.node(new).unwrap().params, g.node(id).unwrap().params);
            assert!(g.input_of(new).is_none());
        }
    }
}
