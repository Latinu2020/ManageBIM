//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    /// The loaded model, with the user's parameters applied (a copy only if the model is shared).
    pub fn with_user_params(&self, mut m: Arc<Model>) -> Arc<Model> {
        if !self.user_params.iter().any(|p| p.model == m.name) {
            return m;
        }
        let mut sh = self.user_shadow.lock().unwrap_or_else(|e| e.into_inner());
        // fresh model (from the file): its values are the original ones; what belonged to the user is rewritten
        let prev = Self::prev_user_keys(&sh, &m.name);
        sh.applied.retain(|k| k.0 != m.name);
        match Arc::get_mut(&mut m) {
            Some(mm) => apply_user_params_shadow(mm, &self.user_params, &prev, &mut sh),
            None => {
                let mut c = m.clone_model();
                apply_user_params_shadow(&mut c, &self.user_params, &prev, &mut sh);
                m = Arc::new(c);
            }
        }
        m
    }

    /// (key, tab, property) set by the user on a model at the previous application
    fn prev_user_keys(sh: &UserShadow, model: &str) -> HashSet<(String, String, String)> {
        sh.applied.iter().filter(|k| k.0 == model).map(|k| (k.1.clone(), k.2.clone(), k.3.clone())).collect()
    }

    /// Reapplies the parameters to the model in the slot (without reloading and without resending the geometry).
    pub(super) fn refresh_user_params(&mut self, slot: usize) {
        let base = self.base_models.get_mut(slot).and_then(|b| b.take());
        let cur = self.models.get_mut(slot).and_then(|c| c.take());
        let same = matches!((&base, &cur), (Some(a), Some(b)) if Arc::ptr_eq(a, b));
        let name = base.as_ref().or(cur.as_ref()).map(|m| m.name.clone()).unwrap_or_default();
        let shadow = &self.user_shadow;
        // the same "previous" state for both copies (the base and the displayed one)
        let prev = {
            let mut sh = shadow.lock().unwrap_or_else(|e| e.into_inner());
            let p = Self::prev_user_keys(&sh, &name);
            sh.applied.retain(|k| k.0 != name);
            p
        };
        let patch = |m: Option<Arc<Model>>, params: &[UserParam]| -> Option<Arc<Model>> {
            let mut m = m?;
            let mut sh = shadow.lock().unwrap_or_else(|e| e.into_inner());
            match Arc::get_mut(&mut m) {
                Some(mm) => apply_user_params_shadow(mm, params, &prev, &mut sh),
                None => {
                    let mut c = m.clone_model();
                    apply_user_params_shadow(&mut c, params, &prev, &mut sh);
                    m = Arc::new(c);
                }
            }
            Some(m)
        };
        if same {
            drop(cur);
            let b = patch(base, &self.user_params);
            self.models[slot] = b.clone();
            self.base_models[slot] = b;
        } else {
            let b = patch(base, &self.user_params);
            let c = patch(cur, &self.user_params);
            if slot < self.base_models.len() {
                self.base_models[slot] = b;
            }
            self.models[slot] = c;
        }
        self.profile_map = None;
        self.colors_dirty = true;
    }

    /// Adds / changes a parameter on the given elements (empty value = deletes the parameter), in the "User" tab.
    pub fn set_user_param(&mut self, ids: &[ElemId], name: &str, value: &str) -> usize {
        if value.trim().is_empty() {
            return self.remove_user_param(ids, USER_GROUP, name);
        }
        self.set_user_prop(ids, USER_GROUP, name, value)
    }

    /// Writes the property `name` = `value` in the `group` tab on the given elements (the value may be empty).
    pub fn set_user_prop(&mut self, ids: &[ElemId], group: &str, name: &str, value: &str) -> usize {
        let (group, name) = (group.trim(), name.trim());
        if name.is_empty() || group.is_empty() {
            return 0;
        }
        let mut slots: BTreeSet<usize> = BTreeSet::new();
        let mut n = 0;
        for id in ids {
            let Some((m, e)) = self.elem(*id) else { continue };
            let (model, key) = (m.name.clone(), user_key(e, id.e as usize));
            self.user_params.retain(|p| !(p.model == model && p.key == key && p.group == group && p.name.eq_ignore_ascii_case(name)));
            self.user_params.push(UserParam { model, key, name: name.to_string(), value: value.trim().to_string(), group: group.to_string() });
            slots.insert(id.m as usize);
            n += 1;
        }
        for s in slots {
            self.refresh_user_params(s);
        }
        n
    }

    /// Deletes the property `name` from the `group` tab (empty name = the whole tab) on the given elements.
    pub fn remove_user_param(&mut self, ids: &[ElemId], group: &str, name: &str) -> usize {
        let keys: HashSet<(String, String)> = ids.iter().filter_map(|id| self.elem(*id).map(|(m, e)| (m.name.clone(), user_key(e, id.e as usize)))).collect();
        let before = self.user_params.len();
        self.user_params.retain(|p| !(keys.contains(&(p.model.clone(), p.key.clone())) && p.group == group && (name.is_empty() || p.name.eq_ignore_ascii_case(name))));
        let n = before - self.user_params.len();
        let slots: BTreeSet<usize> = ids.iter().map(|i| i.m as usize).collect();
        for s in slots {
            self.refresh_user_params(s);
        }
        n
    }

    /// Renames a property (from the `group` tab) on the given elements.
    pub fn rename_user_prop(&mut self, ids: &[ElemId], group: &str, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        let keys: HashSet<(String, String)> = ids.iter().filter_map(|id| self.elem(*id).map(|(m, e)| (m.name.clone(), user_key(e, id.e as usize)))).collect();
        for p in &mut self.user_params {
            if keys.contains(&(p.model.clone(), p.key.clone())) && p.group == group && p.name == old {
                p.name = new.to_string();
            }
        }
        let slots: BTreeSet<usize> = ids.iter().map(|i| i.m as usize).collect();
        for s in slots {
            self.refresh_user_params(s);
        }
    }

    /// Renames a user data tab on the given elements.
    pub fn rename_user_tab(&mut self, ids: &[ElemId], old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        let keys: HashSet<(String, String)> = ids.iter().filter_map(|id| self.elem(*id).map(|(m, e)| (m.name.clone(), user_key(e, id.e as usize)))).collect();
        for p in &mut self.user_params {
            if keys.contains(&(p.model.clone(), p.key.clone())) && p.group == old {
                p.group = new.to_string();
            }
        }
        let slots: BTreeSet<usize> = ids.iter().map(|i| i.m as usize).collect();
        for s in slots {
            self.refresh_user_params(s);
        }
    }

    /// The user data tabs of an element, with their properties (in the order they were added).
    pub fn user_tabs_of(&self, id: ElemId) -> Vec<(String, Vec<(String, String)>)> {
        let Some((m, e)) = self.elem(id) else { return Vec::new() };
        let key = user_key(e, id.e as usize);
        let mut out: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for p in self.user_params.iter().filter(|p| p.model == m.name && p.key == key) {
            match out.iter_mut().find(|g| g.0 == p.group) {
                Some(g) => g.1.push((p.name.clone(), p.value.clone())),
                None => out.push((p.group.clone(), vec![(p.name.clone(), p.value.clone())])),
            }
        }
        out
    }

    /// Reads an Excel / CSV for import and opens the matching window.
    pub fn open_prop_import(&mut self, path: &str) {
        let rows = match crate::tables::read_rows(path) {
            Ok(r) => r,
            Err(e) => return self.error(format!("{}: {e}", crate::file_name(path))),
        };
        if rows.len() < 2 {
            return self.error("The file needs a header row and at least one data row.");
        }
        let header = 0;
        let h: Vec<String> = rows[header].iter().map(|c| c.trim().trim_start_matches('\u{feff}').to_lowercase()).collect();
        let key_col = h.iter().position(|c| ["key", "globalid", "guid", "ifcguid", "ifc guid", "uniqueid", "unique id"].contains(&c.as_str())).or_else(|| h.iter().position(|c| c == "name")).unwrap_or(0);
        let match_by = match h.get(key_col).map(|s| s.as_str()) {
            Some("name") => "Name".to_string(),
            Some("key") => "Key".to_string(),
            Some("globalid") | Some("guid") | Some("ifcguid") | Some("ifc guid") => "GlobalId".to_string(),
            Some(_) => rows[header][key_col].trim().to_string(),
            None => "GlobalId".to_string(),
        };
        self.prop_import = Some(PropImport { path: path.to_string(), rows, header, key_col, match_by, tab: "User Data".into(), only_selected: false });
    }

    /// the matching key of an element for the property import
    pub(super) fn prop_match_values(&self, id: ElemId, by: &str) -> Vec<String> {
        let Some((m, e)) = self.elem(id) else { return Vec::new() };
        match by {
            "Key" => vec![user_key(e, id.e as usize), format!("{}|{}", m.name, user_key(e, id.e as usize))],
            "GlobalId" => crate::sync::ids_of(e),
            "Name" => vec![e.name.trim().to_string()],
            p => e.props.iter().filter(|q| prop_display_name(&q.name).eq_ignore_ascii_case(p)).map(|q| q.value.trim().to_string()).collect(),
        }
    }

    /// How many rows of the import match elements (matched rows, elements).
    pub fn prop_import_preview(&self, imp: &PropImport) -> (usize, usize) {
        let idx = self.prop_import_index(imp);
        let mut rows_ok = 0;
        let mut elems = 0;
        for r in &imp.rows[imp.header + 1..] {
            let k = r.get(imp.key_col).map(|s| s.trim().to_string()).unwrap_or_default();
            if let Some(v) = idx.get(&norm_key(&k)) {
                rows_ok += 1;
                elems += v.len();
            }
        }
        (rows_ok, elems)
    }

    pub(super) fn prop_import_index(&self, imp: &PropImport) -> HashMap<String, Vec<ElemId>> {
        let ids: Vec<ElemId> = if imp.only_selected { self.selected.iter().copied().collect() } else { self.all_ids() };
        let mut idx: HashMap<String, Vec<ElemId>> = HashMap::new();
        for id in ids {
            for v in self.prop_match_values(id, &imp.match_by) {
                if !v.is_empty() {
                    idx.entry(norm_key(&v)).or_default().push(id);
                }
            }
        }
        for v in idx.values_mut() {
            v.sort();
            v.dedup();
        }
        idx
    }

    /// Writes the properties from the file onto the matched elements: each column (except the key) = a property.
    pub fn run_prop_import(&mut self) {
        let Some(imp) = self.prop_import.take() else { return };
        let idx = self.prop_import_index(&imp);
        let head: Vec<String> = imp.rows[imp.header].iter().map(|c| c.trim().trim_start_matches('\u{feff}').to_string()).collect();
        // the identification columns from the exported template do not become properties
        let skip = ["key", "model", "name", "type", "globalid", "level"];
        let cols: Vec<usize> = (0..head.len()).filter(|&c| c != imp.key_col && !head[c].is_empty() && !(skip.contains(&head[c].to_lowercase().as_str()) && head.iter().any(|h| h.eq_ignore_ascii_case("key")))).collect();
        let tab = if imp.tab.trim().is_empty() { "User Data".to_string() } else { imp.tab.trim().to_string() };
        let mut slots: BTreeSet<usize> = BTreeSet::new();
        let (mut n_rows, mut n_vals) = (0, 0);
        let mut missing = 0;
        let mut new_params: Vec<UserParam> = Vec::new();
        for r in &imp.rows[imp.header + 1..] {
            let k = r.get(imp.key_col).map(|s| s.trim().to_string()).unwrap_or_default();
            if k.is_empty() {
                continue;
            }
            let Some(ids) = idx.get(&norm_key(&k)) else {
                missing += 1;
                continue;
            };
            n_rows += 1;
            for &id in ids {
                let Some((m, e)) = self.elem(id) else { continue };
                let (model, key) = (m.name.clone(), user_key(e, id.e as usize));
                for &c in &cols {
                    let v = r.get(c).map(|s| s.trim().to_string()).unwrap_or_default();
                    if v.is_empty() {
                        continue;
                    }
                    new_params.push(UserParam { model: model.clone(), key: key.clone(), name: head[c].clone(), value: v, group: tab.clone() });
                    n_vals += 1;
                }
                slots.insert(id.m as usize);
            }
        }
        // the same property on the same element: the new value replaces the old one
        let newk: HashSet<(String, String, String, String)> = new_params.iter().map(|p| (p.model.clone(), p.key.clone(), p.group.clone(), p.name.to_lowercase())).collect();
        self.user_params.retain(|p| !newk.contains(&(p.model.clone(), p.key.clone(), p.group.clone(), p.name.to_lowercase())));
        self.user_params.extend(new_params);
        for s in slots {
            self.refresh_user_params(s);
        }
        self.refresh_caches();
        let miss = if missing > 0 { format!(", {missing} rows without a matching element") } else { String::new() };
        self.toast(format!("Properties imported into tab \"{tab}\": {n_vals} values from {n_rows} rows{miss}."));
    }

    /// The Excel template: one row per element (the selection or all visible), the key + the user properties.
    pub fn export_user_props(&mut self, path: &str) {
        use crate::qto::{Cell, Sheet};
        let ids: Vec<ElemId> = if self.selected.is_empty() { self.all_ids().into_iter().filter(|i| !self.hidden.contains(i)).collect() } else { self.selected.iter().copied().collect() };
        let ids: Vec<ElemId> = ids.into_iter().filter(|i| self.elem(*i).is_some_and(|(_, e)| e.tri_count > 0)).collect();
        if ids.is_empty() {
            return self.error("No elements to export.");
        }
        let mut names: Vec<String> = Vec::new();
        for p in &self.user_params {
            if !names.contains(&p.name) {
                names.push(p.name.clone());
            }
        }
        if names.is_empty() {
            names.push("Status".into());
        }
        let mut headers: Vec<String> = ["Key", "Model", "Name", "Type", "Level"].iter().map(|s| s.to_string()).collect();
        headers.extend(names.iter().cloned());
        let rows: Vec<Vec<Cell>> = ids
            .iter()
            .filter_map(|&id| {
                let (m, e) = self.elem(id)?;
                let key = user_key(e, id.e as usize);
                let mut r = vec![Cell::S(key.clone()), Cell::S(m.name.clone()), Cell::S(e.name.clone()), Cell::S(e.ifc_type.clone()), Cell::S(e.storey.clone())];
                for n in &names {
                    let v = self.user_params.iter().find(|p| p.model == m.name && p.key == key && &p.name == n).map(|p| p.value.clone()).unwrap_or_default();
                    r.push(Cell::S(v));
                }
                Some(r)
            })
            .collect();
        let widths: Vec<f64> = [40.0, 24.0, 30.0, 20.0, 14.0].into_iter().chain(std::iter::repeat(18.0)).take(headers.len()).collect();
        let n = rows.len();
        let sheet = Sheet { name: "Properties".into(), title: "ManageBIM properties - fill the columns, add new ones, then Import Properties (matched by Key)".into(), headers, widths, rows, total_from: None };
        let p = with_ext(path, "xlsx");
        match std::fs::write(&p, crate::qto::xlsx(&[sheet])) {
            Ok(()) => self.toast(format!("{n} elements exported: {} - fill in the values (new columns = new properties), then Import Properties.", crate::file_name(&p))),
            Err(e) => self.error(format!("Cannot write {p}: {e}")),
        }
    }
}

// ---- user parameters: the types and how they are applied to a model

/// A parameter added in ManageBIM to an element (e.g. elements without data from DWG / OBJ / STEP),
/// saved in the project and applied on every load: model (the file name) + GUID (or #index).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserParam {
    pub model: String,
    pub key: String,
    pub name: String,
    pub value: String,
    /// the user data tab (Navisworks: User Data Tab); old projects: "User"
    #[serde(default = "user_group_default")]
    pub group: String,
}

fn user_group_default() -> String {
    USER_GROUP.to_string()
}

/// the default group of the properties added by the user (old projects)
pub const USER_GROUP: &str = "User";

/// Property import from Excel / CSV: the file read and the choices in the import window.
#[derive(Clone, Debug, Default)]
pub struct PropImport {
    pub path: String,
    pub rows: Vec<Vec<String>>,
    /// the header row
    pub header: usize,
    /// the column with the element key
    pub key_col: usize,
    /// how the key is matched: "GlobalId", "Name" or the name of a property
    pub match_by: String,
    /// the tab the properties are written to
    pub tab: String,
    /// only the selected elements
    pub only_selected: bool,
}

/// the key of an element: the GUID or "#index" when it has no GUID
pub fn user_key(e: &Element, idx: usize) -> String {
    if e.guid.trim().is_empty() { format!("#{idx}") } else { e.guid.clone() }
}

/// What the user wrote over the model: (model, element key, tab, lowercase property).
pub type UserPropKey = (String, String, String, String);

/// The state of the user properties: which values are theirs on each element and the
/// ORIGINAL values they replaced (so they come back if the override is deleted - nothing is lost).
#[derive(Default)]
pub struct UserShadow {
    pub applied: HashSet<UserPropKey>,
    /// the original value (exact name + value) before the first override
    pub orig: HashMap<UserPropKey, (String, String)>,
}

/// Writes the user parameters into the model properties (the user tabs are rebuilt from scratch).
pub fn apply_user_params(m: &mut Model, params: &[UserParam]) {
    let mut sh = UserShadow::default();
    let prev = HashSet::new();
    apply_user_params_shadow(m, params, &prev, &mut sh);
}

/// Applies the user parameters to a model, element by element:
/// 1. removes the values previously set by the user (`prev` = (key, tab, property) of the model) and
///    the "User" tab, putting back the original values they had replaced;
/// 2. writes the current parameters; if the element already had the property (from IFC / Revit), the original value
///    is kept in `sh.orig` and comes back when the override is deleted.
///
/// Only the elements with parameters are touched - the properties of the others stay unchanged.
pub fn apply_user_params_shadow(m: &mut Model, params: &[UserParam], prev: &HashSet<(String, String, String)>, sh: &mut UserShadow) {
    let model = m.name.clone();
    let mine: Vec<&UserParam> = params.iter().filter(|p| p.model == model).collect();
    let had_user_tab = m.elements.iter().any(|e| e.props.iter().any(|p| &*p.group == USER_GROUP));
    if mine.is_empty() && prev.is_empty() && !had_user_tab {
        return;
    }
    let mut by_key: HashMap<&str, Vec<&UserParam>> = HashMap::new();
    for p in &mine {
        by_key.entry(p.key.as_str()).or_default().push(p);
    }
    let prev_keys: HashSet<&str> = prev.iter().map(|k| k.0.as_str()).collect();
    for (i, e) in m.elements.iter_mut().enumerate() {
        let k = user_key(e, i);
        let here = by_key.get(k.as_str());
        if here.is_none() && !prev_keys.contains(k.as_str()) && !e.props.iter().any(|p| &*p.group == USER_GROUP) {
            continue;
        }
        // 1. the old user values out, the originals back
        let mut restored: Vec<crate::model::Prop> = Vec::new();
        e.props.retain(|p| {
            let nl = p.name.to_lowercase();
            let mine_before = prev.contains(&(k.clone(), p.group.to_string(), nl.clone()));
            if &*p.group == USER_GROUP || mine_before {
                if mine_before {
                    if let Some((n, v)) = sh.orig.get(&(model.clone(), k.clone(), p.group.to_string(), nl)) {
                        if !restored.iter().any(|r| r.group == p.group && r.name.eq_ignore_ascii_case(n)) {
                            restored.push(crate::model::Prop { group: p.group.clone(), name: n.clone().into(), value: v.clone().into() });
                        }
                    }
                }
                false
            } else {
                true
            }
        });
        e.props.extend(restored);
        // 2. the current values
        if let Some(v) = here {
            for p in v {
                let nl = p.name.to_lowercase();
                let key = (model.clone(), k.clone(), p.group.clone(), nl.clone());
                if let Some(pos) = e.props.iter().position(|q| *q.group == *p.group && q.name.to_lowercase() == nl) {
                    let q = e.props.remove(pos);
                    sh.orig.entry(key.clone()).or_insert((q.name.to_string(), q.value.to_string()));
                    e.props.retain(|q| !(*q.group == *p.group && q.name.to_lowercase() == nl));
                }
                e.props.push(crate::model::Prop { group: p.group.clone().into(), name: p.name.clone().into(), value: p.value.clone().into() });
                sh.applied.insert(key);
            }
        }
    }
}

/// the displayed name of a property
pub fn prop_display_name(n: &str) -> &str {
    n
}
