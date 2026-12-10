//! Section of `impl App`: the workflows (`crate::workflow`) run on the loaded models. The application is the `Host` of
//! the graph: the finding and the filtering read the elements, the actions go through the same functions the interface
//! and the AI assistant use (user properties, selection, visibility, issues).

use super::mcp_tools::fmt_id;
use super::*;
use crate::workflow::{any_contains, Host, Rule};
use serde_json::json;

struct AppHost<'a>(&'a mut App);

fn value_of(app: &App, id: ElemId, prop: &str) -> Option<String> {
    let (_, e) = app.elem(id)?;
    let p = prop.trim().to_lowercase();
    match p.as_str() {
        "name" => Some(e.name.clone()),
        "type" | "ifc type" | "category" => Some(e.ifc_type.clone()),
        "level" | "storey" => Some(e.storey.clone()),
        "guid" => Some(e.guid.clone()),
        _ => e
            .props
            .iter()
            .filter(|x| {
                let n = x.name.to_lowercase();
                n == p || format!("{}|{}", x.group.to_lowercase(), n) == p
            })
            .map(|x| x.value.clone())
            .find(|v| !v.trim().is_empty())
            .or_else(|| e.props.iter().find(|x| x.name.to_lowercase() == p).map(|x| x.value.clone())),
    }
}

impl Host for AppHost<'_> {
    fn find(&mut self, kind: &str, level: &str, text: &str, rule: Option<&Rule>) -> Vec<ElemId> {
        let (kind, level, text) = (kind.to_string(), level.to_string(), text.to_lowercase());
        let app = &*self.0;
        let mut out = Vec::new();
        for (mi, m) in app.loaded_models() {
            if m.cloud.is_some() {
                continue;
            }
            for (ei, e) in m.elements.iter().enumerate() {
                let id = ElemId { m: mi as u32, e: ei as u32 };
                if e.tri_count == 0 && e.props.is_empty() {
                    continue;
                }
                // several values ("IfcWall; IfcDoor"): any of them
                if !any_contains(&e.ifc_type, &kind) || !any_contains(&e.storey, &level) {
                    continue;
                }
                if !text.is_empty() && !(e.name.to_lowercase().contains(&text) || e.ifc_type.to_lowercase().contains(&text) || e.storey.to_lowercase().contains(&text) || e.guid.to_lowercase() == text || e.props.iter().any(|p| p.value.to_lowercase().contains(&text))) {
                    continue;
                }
                if let Some(r) = rule {
                    if !r.matches(value_of(app, id, &r.prop).as_deref()) {
                        continue;
                    }
                }
                out.push(id);
            }
        }
        out
    }

    fn value(&self, id: ElemId, prop: &str) -> Option<String> {
        value_of(self.0, id, prop)
    }

    fn name(&self, id: ElemId) -> String {
        self.0.elem(id).map(|(_, e)| e.name.clone()).unwrap_or_default()
    }

    fn by_guids(&mut self, guids: &[String]) -> Vec<ElemId> {
        let want: std::collections::HashSet<String> = guids.iter().map(|g| g.trim().to_lowercase()).collect();
        let mut out = Vec::new();
        for (mi, m) in self.0.loaded_models() {
            for (ei, e) in m.elements.iter().enumerate() {
                if !e.guid.is_empty() && want.contains(&e.guid.to_lowercase()) {
                    out.push(ElemId { m: mi as u32, e: ei as u32 });
                }
            }
        }
        out
    }

    fn set_property(&mut self, ids: &[ElemId], name: &str, value: &str) -> Result<usize, String> {
        Ok(self.0.set_user_param(ids, name, value))
    }

    fn select(&mut self, ids: &[ElemId], zoom: bool) {
        self.0.apply(Action::Select(ids.to_vec(), false));
        if zoom && !ids.is_empty() {
            self.0.apply(Action::Focus(ids.to_vec()));
        }
    }

    fn visibility(&mut self, ids: &[ElemId], action: &str) -> Result<(), String> {
        match action {
            "hide" => self.0.apply(Action::Hide(ids.to_vec())),
            "isolate" => self.0.apply(Action::Isolate(ids.to_vec())),
            "show" => self.0.apply(Action::Show(ids.to_vec())),
            a => return Err(format!("unknown action {a:?}")),
        }
        Ok(())
    }

    fn create_issue(&mut self, title: &str, priority: &str, ids: &[ElemId]) -> Result<(), String> {
        let elements: Vec<String> = ids.iter().take(500).map(|i| fmt_id(*i)).collect();
        self.0
            .mcp_tool("create_issue", &json!({ "title": title, "elements": elements, "priority": priority, "source": "workflow", "description": format!("Created by a workflow on {} elements.", ids.len()) }))
            .map(|_| ())
    }

    fn zoom(&mut self, ids: &[ElemId]) {
        if !ids.is_empty() {
            self.0.apply(Action::Focus(ids.to_vec()));
        }
    }

    fn override_color(&mut self, ids: &[ElemId], rgba: [u8; 4]) -> Result<(), String> {
        for id in ids {
            self.0.overrides.insert(*id, rgba);
        }
        self.0.colors_dirty = true;
        Ok(())
    }

    fn clear_color(&mut self, ids: &[ElemId]) -> Result<(), String> {
        for id in ids {
            self.0.overrides.remove(id);
        }
        self.0.colors_dirty = true;
        Ok(())
    }

    fn section_box(&mut self, ids: &[ElemId], margin: f64) -> Result<(), String> {
        let bb = self.0.ids_aabb(ids);
        if !bb.is_valid() {
            return Err("the elements have no geometry to cut a section box around".into());
        }
        let m = margin.max(0.0) as f32;
        self.0.section.enabled = true;
        self.0.section.mode = crate::app::SectionMode::Box;
        self.0.section.bmin = [bb.min.x - m, bb.min.y - m, bb.min.z - m];
        self.0.section.bmax = [bb.max.x + m, bb.max.y + m, bb.max.z + m];
        Ok(())
    }

    fn viewpoint(&mut self, ids: &[ElemId], name: &str) -> Result<(), String> {
        self.0.selected = ids.iter().copied().collect();
        self.0.colors_dirty = true;
        self.0.save_viewpoint();
        if let Some(v) = self.0.viewpoints.last_mut() {
            v.name = if name.trim().is_empty() { "Workflow viewpoint".into() } else { name.trim().to_string() };
        }
        Ok(())
    }

    fn export_csv(&mut self, ids: &[ElemId], path: &str, columns: &str) -> Result<usize, String> {
        self.0.export_elements_csv(ids, path, columns)
    }

    fn show_all(&mut self) {
        self.0.apply(Action::ShowAll);
    }
}

impl App {
    /// Writes the elements as a CSV schedule (columns separated by `;`), as the Export CSV workflow node does.
    pub(crate) fn export_elements_csv(&self, ids: &[ElemId], path: &str, columns: &str) -> Result<usize, String> {
        let cols: Vec<&str> = columns.split(';').map(str::trim).filter(|c| !c.is_empty()).collect();
        if cols.is_empty() {
            return Err("write at least one column (Name; Type; Level)".into());
        }
        let esc = |s: &str| {
            if s.contains(';') || s.contains('"') || s.contains('\n') || s.contains('\r') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        };
        let mut text = String::new();
        text.push_str(&cols.iter().map(|c| esc(c)).collect::<Vec<_>>().join(";"));
        text.push_str("\r\n");
        for id in ids {
            let row: Vec<String> = cols.iter().map(|c| esc(&value_of(self, *id, c).unwrap_or_default())).collect();
            text.push_str(&row.join(";"));
            text.push_str("\r\n");
        }
        if let Some(dir) = std::path::Path::new(path).parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {dir:?}: {e}"))?;
            }
        }
        std::fs::write(path, text).map_err(|e| format!("cannot write {path}: {e}"))?;
        Ok(ids.len())
    }

    /// The library of workflows: the `Workflows` folder inside the scripts folder (Settings sets the scripts folder).
    pub fn workflow_library_dir(&self) -> std::path::PathBuf {
        let s = self.settings.scripts_dir.trim();
        let base = if !s.is_empty() {
            std::path::PathBuf::from(s)
        } else {
            std::env::var_os("APPDATA").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))).unwrap_or_else(std::env::temp_dir).join("ManageBIM").join("Scripts")
        };
        base.join("Workflows")
    }

    /// the name as a file name
    pub fn workflow_file_name(&self) -> String {
        let n: String = self.workflow.name.trim().chars().map(|c| if c.is_alphanumeric() || " -_().".contains(c) { c } else { '_' }).collect();
        if n.trim().is_empty() { "workflow".into() } else { n.trim().to_string() }
    }

    /// the `.mbflow` files of the library, by name
    pub fn workflow_library(&self) -> Vec<std::path::PathBuf> {
        let Ok(rd) = std::fs::read_dir(self.workflow_library_dir()) else { return Vec::new() };
        let mut v: Vec<std::path::PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mbflow"))).collect();
        v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        v
    }

    /// Saves the workflow in the library under its name.
    pub fn workflow_save_library(&mut self) {
        if self.workflow.nodes.is_empty() {
            return self.toast("The workflow is empty: nothing to save.");
        }
        if self.workflow.name.trim().is_empty() {
            self.workflow.name = "Workflow".into();
        }
        let dir = self.workflow_library_dir();
        let p = dir.join(format!("{}.mbflow", self.workflow_file_name()));
        let _ = std::fs::create_dir_all(&dir);
        self.workflow_save_to(&p.to_string_lossy());
    }

    /// Saves the workflow in a file (any folder).
    pub fn workflow_save_to(&mut self, path: &str) {
        let path = if path.to_lowercase().ends_with(".mbflow") { path.to_string() } else { format!("{path}.mbflow") };
        if self.workflow.name.trim().is_empty() {
            self.workflow.name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        }
        match crate::formats::write_atomic(std::path::Path::new(&path), crate::workflow::to_file(&self.workflow).as_bytes(), false) {
            Ok(()) => self.toast(format!("Workflow saved: {path}")),
            Err(e) => self.error(format!("Cannot save the workflow: {e}")),
        }
    }

    /// Writes the workflow as a `.rhai` script: Script › Run does the same thing as Run in the Workflow window.
    pub fn workflow_export_rhai(&mut self, path: &str) {
        if self.workflow.nodes.is_empty() {
            return self.toast("The workflow is empty: nothing to export.");
        }
        let path = if path.to_lowercase().ends_with(".rhai") { path.to_string() } else { format!("{path}.rhai") };
        let text = crate::workflow::to_rhai(&self.workflow);
        match crate::formats::write_atomic(std::path::Path::new(&path), text.as_bytes(), false) {
            Ok(()) => self.toast(format!("Script written: {path} - run it from Script › Run.")),
            Err(e) => self.error(format!("Cannot write the script: {e}")),
        }
    }

    /// Opens a workflow from a file; it replaces the one in the window.
    pub fn workflow_open(&mut self, path: &str) {
        match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| crate::workflow::from_file(&t)) {
            Ok(mut g) => {
                if g.name.trim().is_empty() {
                    g.name = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                }
                self.toast(format!("Workflow opened: {}", g.name));
                self.workflow = g;
                self.wf_results.clear();
                self.wf_fit = true;
            }
            Err(e) => self.error(format!("Cannot open {}: {e}", crate::file_name(path))),
        }
    }

    /// The lists of the loaded models, built when first needed and again when the models change.
    pub fn workflow_scan(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (i, m) in self.loaded_models() {
            (i, Arc::as_ptr(m) as usize, m.elements.len()).hash(&mut h);
        }
        let key = h.finish();
        if self.wf_scan.as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        let mut scan = crate::workflow::scan_elements(self.loaded_models().filter(|(_, m)| m.cloud.is_none()).flat_map(|(_, m)| m.elements.iter()).map(|e| (e.ifc_type.as_str(), e.storey.as_str(), e.props.iter().map(|p| (p.name.as_str(), p.value.as_str())).collect())));
        scan.key = key;
        self.wf_scan = Some(scan);
    }

    /// Takes the elements selected in the model into a Selection node (by GUID).
    pub fn workflow_take_selection(&mut self, node: u32) {
        let guids: Vec<String> = self.selected.iter().filter_map(|id| self.elem(*id).map(|(_, e)| e.guid.clone())).filter(|g| !g.is_empty()).collect();
        let n = self.selected.len();
        if guids.is_empty() {
            return self.toast("Select elements in the model first (click, or a window), then press Take selection.");
        }
        if let Some(nd) = self.workflow.nodes.iter_mut().find(|x| x.id == node) {
            nd.params = vec![guids.join("; ")];
        }
        self.wf_results.clear();
        if guids.len() < n {
            self.toast(format!("{} of {n} selected elements have no GUID and were left out.", n - guids.len()));
        }
    }

    /// Selects and frames the elements of a Selection node.
    pub fn workflow_show_pick(&mut self, node: u32) {
        let guids: Vec<String> = self.workflow.node(node).map(|n| crate::workflow::split_values(n.params.first().map(|s| s.as_str()).unwrap_or(""))).unwrap_or_default();
        let ids = AppHost(self).by_guids(&guids);
        if !ids.is_empty() {
            self.apply(Action::Select(ids.clone(), false));
            self.apply(Action::Focus(ids));
        }
    }

    /// One step back (or forward) in the edits of the workflow.
    pub fn workflow_undo(&mut self, redo: bool) {
        if let Some(g) = self.wf_undo.step(&self.workflow, redo) {
            self.workflow = g;
            self.wf_results.clear();
            self.wf_picker = None;
        }
    }

    /// Runs the workflow: `apply` false = a preview (nothing is changed).
    pub fn workflow_run(&mut self, apply: bool) {
        if self.workflow.nodes.is_empty() {
            return self.toast("The workflow is empty: add nodes or start from the example.");
        }
        let g = self.workflow.clone();
        let res = {
            let mut h = AppHost(self);
            crate::workflow::run(&g, &mut h, apply)
        };
        let errors = res.values().filter(|r| r.error.is_some()).count();
        self.wf_results = res;
        if errors > 0 {
            self.toast(format!("The workflow stopped: {errors} node(s) have a problem (shown on the node)."));
        } else if apply {
            self.toast("Workflow done.");
        }
    }
}
