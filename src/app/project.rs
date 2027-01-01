//! Section of `impl App` (see the parent file for the rest).
use super::*;
use crate::coord_objects::COORD_PATH;
use crate::model;
use glam::DVec3;
use std::collections::HashMap;
use std::sync::Arc;

/// Minimal App state (not used directly, but kept for reference).
/// Actual background operations use the main App state and thread channels.
impl App {
    // ------------------------------------------------------------------ loading
    pub fn open_path(&mut self, path: &str, append: bool) {
        let lower = path.to_lowercase();
        // a ReCap project: its scans are opened, one model each
        if lower.ends_with(".rcp") {
            match crate::rcs::project_scans(path) {
                Ok((scans, missing)) => {
                    // the project goes into Recent, not each of its scans (they would push everything else out)
                    let recent = self.settings.recent.clone();
                    for (i, s) in scans.iter().enumerate() {
                        self.open_path(s, append || i > 0);
                    }
                    if self.settings.recent != recent {
                        self.settings.recent = recent;
                        self.settings.add_recent(path);
                    }
                    if missing > 0 {
                        self.error(format!("{}: {missing} scan(s) of the project were not found.", crate::file_name(path)));
                    }
                }
                Err(e) => self.error(e),
            }
            return;
        }
        if lower.ends_with(".bimr") {
            self.load_project(path);
            return;
        }
        if lower.ends_with(".bimd") {
            self.open_bimd_bg(path);
            return;
        }
        if lower.ends_with(".csv") {
            // the schedule is imported after the models have loaded (for the rules)
            self.pending_csv.push(path.to_string());
            self.open_panel(Panel::TimeLiner);
            return;
        }
        // DWG / DXF: show layer selection dialog before loading
        let is_drawing = lower.ends_with(".dwg") || lower.ends_with(".dxf");
        if is_drawing && !self.show_drawing_layer_dialog {
            // "Bring into 3D" from the 2D preview skips the dialog and imports all layers
            if self.pending_drawing_import_all {
                self.pending_drawing_import_all = false;
            } else if self.pending_drawing_layers.is_none() {
                // read layer names from the file
                if let Ok(layers) = crate::cad2d::get_layers(path) {
                    self.pending_drawing_path = Some(path.to_string());
                    self.pending_drawing_selected = layers.iter().cloned().collect();
                    self.pending_drawing_available_layers = layers;
                    self.pending_drawing_append = append;
                    self.show_drawing_layer_dialog = true;
                    return; // dialog will be shown in the next UI frame
                }
            }
        }
        if !append {
            self.reset();
        }
        let slot = self.models.len();
        self.push_slot();
        self.settings.add_recent(path);
        // layer filter from the DWG/DXF import dialog (pending_drawing_layers is set when user clicks Import)
        let layer_filter = self.pending_drawing_layers.take();
        self.start_load(slot, path.to_string(), false, layer_filter, false);
    }

    /// Import in the layer dialog: loads the drawing with the ticked layers.
    pub fn import_drawing_layers(&mut self) {
        let available = std::mem::take(&mut self.pending_drawing_available_layers);
        let selected = std::mem::take(&mut self.pending_drawing_selected);
        self.show_drawing_layer_dialog = false;
        let Some(path) = self.pending_drawing_path.take() else {
            return;
        };
        // every layer = the whole drawing: no filter, so the cache is used as for any other model
        if available.iter().all(|l| selected.contains(l)) {
            self.pending_drawing_import_all = true;
        } else {
            self.pending_drawing_layers = Some(selected.into_iter().collect());
        }
        self.open_path(&path, self.pending_drawing_append);
    }

    /// Cancel in the layer dialog: nothing is loaded.
    pub fn cancel_drawing_layers(&mut self) {
        self.show_drawing_layer_dialog = false;
        self.pending_drawing_path = None;
        self.pending_drawing_available_layers.clear();
        self.pending_drawing_selected.clear();
    }

    /// Puts a file in the loading queue; it starts at once when there is room (`start_waiting`).
    /// `navis`: a .rvt converted by the installed Navisworks, at the user's request.
    pub(super) fn start_load(&mut self, slot: usize, path: String, force_cache: bool, layer_filter: Option<Vec<String>>, navis: bool) {
        let (tx, rx): (Sender<LoadMsg>, Receiver<LoadMsg>) = channel();
        let need = std::fs::metadata(&path).map(|m| estimated_memory(&path, m.len())).unwrap_or(0);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let waiting = Some(LoadSpec { tx, force_cache, layer_filter });
        self.loads.push(LoadJob { slot, path, progress: 0.0, stage: "Waiting".into(), rx, cancel, need, navis, waiting });
        self.start_waiting();
    }

    /// Starts the files of the queue, in order, as long as there is room for them. Every file used to start at once:
    /// with many files each reader counted on all the free memory and the application ran out of it.
    fn start_waiting(&mut self) {
        while let Some(next) = self.loads.iter().position(|j| j.is_waiting() && !j.cancel.load(std::sync::atomic::Ordering::Relaxed)) {
            let running = self.loads.iter().filter(|j| !j.is_waiting()).count();
            let used: u64 = self.loads.iter().filter(|j| !j.is_waiting()).map(|j| j.need).sum();
            if running >= max_loads() || running > 0 && !room_for(used, self.loads[next].need, available_memory()) {
                return;
            }
            self.launch(next);
        }
    }

    fn launch(&mut self, job: usize) {
        let j = &mut self.loads[job];
        let Some(LoadSpec { tx, force_cache, layer_filter }) = j.waiting.take() else { return };
        j.stage = "Starting".into();
        let (slot, path, cancel_t, navis) = (j.slot, j.path.clone(), j.cancel.clone(), j.navis);
        // file larger than what fits in free memory: a warning first (reading continues)
        if let (Ok(meta), Some(free)) = (std::fs::metadata(&path), available_memory()) {
            let need = estimated_memory(&path, meta.len());
            if need > free * 8 / 10 {
                let gb = |b: u64| b as f64 / 1_073_741_824.0;
                self.toast(format!(
                    "{} is large ({:.1} GB): it needs about {:.1} GB of memory and only {:.1} GB are free. Loading may be slow or fail - close other programs, or open a smaller part / the .bimc cache.",
                    crate::file_name(&path),
                    gb(meta.len()),
                    gb(need),
                    gb(free)
                ));
            }
        }
        // the file date at the time of reading -> Refresh knows whether it was modified later
        match file_mtime(&path) {
            Some(t) => {
                self.file_stamps.insert(slot, t);
            }
            None => {
                self.file_stamps.remove(&slot);
            }
        }
        self.changed_files.remove(&slot);
        let origin = self.origin.clone();
        let p2 = path.clone();
        // only some layers of a drawing: the cache holds the whole file, so it is neither read nor written
        let part = layer_filter.is_some();
        let (use_cache, auto_cache) = (self.settings.use_cache && !part, (self.settings.auto_cache || force_cache) && !part);
        // the source's size and date before it is read: the cache is stamped with them, so a file changed while the
        // model was loading does not look like the file the cache was made from
        let src_stamp = crate::bimc::source_stamp(&path);
        let layer_filter = layer_filter.map(std::sync::Arc::new);
        std::thread::spawn(move || {
            // any panic (cache, origin, writing) becomes a load error - otherwise loading would stay
            // „in progress” forever, and autosave would stop
            let tx_fail = tx.clone();
            let body = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let txp = tx.clone();
            let prog = move |f: f32, s: &str| {
                // Cancel: the thread stops at the next progress step (resume_unwind does not write crash.log)
                if cancel_t.load(std::sync::atomic::Ordering::Relaxed) {
                    std::panic::resume_unwind(Box::new(CANCELLED));
                }
                let _ = txp.send(LoadMsg::Progress(f, s.to_string()));
            };
            let lower = p2.to_lowercase();
            // .bimc cache for everything that is not already .bimc (the DWG / STEP / Navisworks conversions are slow)
            // point clouds have no .bimc cache (the points do not fit in the cache format)
            let is_e57 = lower.ends_with(".e57") || lower.ends_with(".las") || lower.ends_with(".laz") || lower.ends_with(".rcs");
            // DWG / DXF too: their lines and texts are kept next to the cache (`bimc::write_lines`)
            let is_drawing = lower.ends_with(".dwg") || lower.ends_with(".dxf") || lower.ends_with(".landxml") || lower.ends_with(".xml");
            let is_ifc = !lower.ends_with(".bimc") && !is_e57;
            let mut note = None;
            let mut from_cache = false;
            // a simplified cache that holds more than this computer can: the source is read again and the cache replaced
            let mut cache_too_big = false;
            let mut loaded = None;
            let mut cloud_raw: Option<crate::e57::RawCloud> = None;
            // like Navisworks NWC: reuse a cache next to the source when it is fresh (same reader, same source size
            // and date - see `bimc::cache_status`; a newer file date alone is not enough)
            if use_cache && is_ifc {
                if let Some(c) = crate::bimc::fresh_cache(&p2) {
                    prog(0.1, "Reading cache (.bimc)");
                    match crate::bimc::read(&c) {
                        Ok(raw) if !crate::bimc::cache_fits(&raw.info, crate::bimc::triangle_budget()) => {
                            cache_too_big = true;
                            note = Some(format!("Cache ignored (it was simplified for a computer with more memory: {} triangles), reading the source", crate::bimc::simplified_kept(&raw.info).unwrap_or(0)));
                        }
                        Ok(mut raw) => {
                            if is_drawing {
                                raw.lines = crate::bimc::read_lines(&c);
                            }
                            raw.info.push(("Loaded from".into(), format!("{} (cache, reader v{})", crate::file_name(&c), crate::bimc::reader_version(&p2))));
                            note = Some(format!("{}: opened from cache {} (reader v{})", crate::file_name(&p2), crate::file_name(&c), crate::bimc::reader_version(&p2)));
                            from_cache = true;
                            loaded = Some(Ok(raw));
                        }
                        Err(e) => note = Some(format!("Cache ignored ({e}), reading the source")),
                    }
                }
            }
            // loading runs protected: an internal error becomes an error message, it does not close the application
            let loaded = loaded.unwrap_or_else(|| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if is_e57 {
                        if lower.ends_with(".las") || lower.ends_with(".laz") { crate::e57::read_las(&p2, &prog) } else if lower.ends_with(".rcs") { crate::rcs::read(&p2, &prog) } else { crate::e57::read(&p2, &prog) }.map(|(raw, c)| {
                            cloud_raw = Some(c);
                            raw
                        })
                    } else if navis {
                        crate::load_rvt_navisworks(&p2, &prog)
                    } else {
                        crate::load_any(&p2, &prog, layer_filter.as_deref().map(|v| v.as_slice()))
                    }
                }))
                .unwrap_or_else(|e| Err(format!("Internal error while reading the file: {}", panic_text(&e))))
            });
            let res = loaded.map(|raw| {
                // a simplified model is written as the cache too (a very large model then opens in seconds); it never
                // replaces a fresh cache, except a simplified one that this computer cannot hold (`cache_too_big`)
                if auto_cache && is_ifc && !from_cache && (cache_too_big || !crate::bimc::cache_status(&p2).fresh) {
                    prog(0.95, "Writing cache (.bimc)");
                    let cp = crate::bimc::cache_path(&p2);
                    let written = crate::bimc::write_stamped(&raw, &cp, src_stamp);
                    // the drawing lines go into the same .bimc (its MBXT trailer): write after the model
                    if written.is_ok() {
                        if let Some(l) = raw.lines.as_ref() {
                            let _ = crate::bimc::write_lines(l, &cp);
                        }
                    }
                    note = Some(match written {
                        Ok(n) => {
                            let src = std::fs::metadata(&p2).map(|m| m.len()).unwrap_or(0);
                            format!("Cache written: {} ({:.2} MB, {:.1}x smaller than the source)", crate::file_name(&cp), n as f64 / 1e6, src as f64 / n.max(1) as f64)
                        }
                        Err(e) => format!("Could not write cache: {e}"),
                    });
                }
                prog(0.99, "Preparing the model for display");
                let mut raw = raw;
                let (o, existed) = {
                    let mut g = origin.lock().unwrap_or_else(|p| p.into_inner());
                    let existed = g.is_some();
                    (*g.get_or_insert_with(|| match &cloud_raw {
                        Some(c) => DVec3::new(c.base.x.round(), c.base.y.round(), if c.base.z.abs() > 5000.0 { c.base.z.round() } else { 0.0 }),
                        None => raw.center(),
                    }), existed)
                };
                // a model in another coordinate system (far from the project origin) is placed at the origin: 32-bit
                // coordinates millions of metres away would be half a metre coarse
                let mut o = o;
                let mut placed = None;
                if existed {
                    let centre = match &cloud_raw {
                        Some(c) => c.base,
                        None => raw.center(),
                    };
                    if let (ob, Some(d)) = crate::model::placement_origin(centre, o) {
                        o = ob;
                        placed = Some(d);
                        raw.info.push(("Placed at the project origin".into(), format!("its file coordinates are {:.0} m ({:.0}, {:.0}, {:.0}) from the first model", d.length(), d.x, d.y, d.z)));
                        raw.warnings.push(format!("{} lies {:.1} km from the first model (another coordinate system?): it was placed at the project origin; its coordinates in ManageBIM are relative to its own centre.", crate::file_name(&p2), d.length() / 1000.0));
                    }
                }
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut m = crate::build_model(raw, &p2, o);
                    m.placement_offset = placed;
                    if let Some((n, far)) = m.stray_elements() {
                        m.warnings.push(format!("{n} elements lie up to {:.1} km from the rest of the model (stray elements?): they stretch the whole view and the clash tests - check them before coordinating.", far / 1000.0));
                    }
                    if let Some(c) = cloud_raw.take() {
                        m.attach_cloud(c, o);
                    }
                    Arc::new(m)
                }))
                    .map(|m| (m, note))
                    .map_err(|e| format!("Internal error while building the model: {}", panic_text(&e)))
            }).and_then(|r| r);
            let _ = tx.send(LoadMsg::Done(res));
            }));
            if let Err(e) = body {
                let _ = tx_fail.send(LoadMsg::Done(Err(format!("Internal error while loading: {}", panic_text(&e)))));
            }
        });
    }

    /// The answer to a .rvt the built-in reader could not open: Navisworks converts it, into the same place.
    pub fn convert_failed_rvt(&mut self, i: usize) {
        if i < self.rvt_failed.len() {
            let f = self.rvt_failed.remove(i);
            self.start_load(f.slot, f.path, false, None, true);
        }
    }

    pub fn push_slot(&mut self) {
        self.models.push(None);
        self.trees.push(None);
        self.base_models.push(None);
        self.model_xf.push(ModelXf::default());
    }

    pub fn reload_model(&mut self, slot: usize, path: String) {
        self.reload(slot, path, false);
    }

    fn reload(&mut self, slot: usize, path: String, force_cache: bool) {
        // already loading -> do not start a second time
        if self.loads.iter().any(|j| j.slot == slot) {
            return;
        }
        // we keep the old model: it stays displayed until the new one arrives, then we remap the selection etc.
        // a .rvt that was converted by Navisworks is converted again, without asking a second time
        let mut navis = false;
        if let Some(old) = self.base_models.get(slot).cloned().flatten() {
            navis = path.to_lowercase().ends_with(".rvt") && old.info.iter().any(|(k, v)| k == crate::IMPORTED_WITH && v == crate::NAVISWORKS);
            self.reloading.insert(slot, old);
        }
        self.start_load(slot, path, force_cache, None, navis);
    }

    /// Checks (at most once every 1.5 s) which source files have changed on disk.
    pub fn check_file_changes(&mut self) {
        // on a slow network drive with many models the check itself takes long: it never gets more than 1/20 of the time
        if self.last_file_check.elapsed() < std::time::Duration::from_millis(1500).max(self.file_check_cost * 20) {
            return;
        }
        let t = Instant::now();
        self.scan_file_changes();
        self.file_check_cost = t.elapsed();
        self.last_file_check = Instant::now();
    }

    pub(super) fn scan_file_changes(&mut self) {
        self.last_file_check = Instant::now();
        let mut changed = BTreeSet::new();
        for (i, m) in self.loaded_models() {
            if let (Some(old), Some(now)) = (self.file_stamps.get(&i), file_mtime(&m.path)) {
                if now != *old {
                    changed.insert(i);
                }
            }
        }
        self.changed_files = changed;
        self.scan_inbox();
        self.scan_issue_updates();
        self.write_issue_outbox();
        self.scan_addin_errors();
    }

    /// Errors of the Revit / AutoCAD / Navisworks add-ins (written to %LOCALAPPDATA%\ManageBIM\addin.log by
    /// their guards) are shown here too, as notifications. Only errors written after ManageBIM started.
    pub(super) fn scan_addin_errors(&mut self) {
        static POS: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);
        let Some(path) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("ManageBIM").join("addin.log")) else { return };
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let mut pos = POS.lock().unwrap_or_else(|e| e.into_inner());
        let from = match *pos {
            None => {
                *pos = Some(len);
                return;
            }
            Some(p) if p > len => 0, // the log was cleared / rotated
            Some(p) => p,
        };
        if len == from {
            return;
        }
        *pos = Some(len);
        drop(pos);
        let Ok(bytes) = std::fs::read(&path) else { return };
        let text = String::from_utf8_lossy(bytes.get(from as usize..bytes.len().min(len as usize)).unwrap_or_default()).to_string(); // cleared meanwhile: nothing
        for msg in addin_errors(&text) {
            self.error(msg);
        }
    }

    /// The Refresh button (F5): reloads the models whose files have changed.
    /// `force` (Ctrl+F5 / Shift+click) reloads all models, modified or not.
    pub fn refresh_models(&mut self, force: bool) {
        self.scan_file_changes();
        let mut todo: Vec<(usize, String)> = Vec::new();
        let mut missing = Vec::new();
        for (i, m) in self.loaded_models() {
            if !std::path::Path::new(&m.path).exists() {
                missing.push(m.name.clone());
            } else if force || self.changed_files.contains(&i) {
                todo.push((i, m.path.clone()));
            }
        }
        for n in missing {
            self.error(format!("Refresh: file not found for {n}"));
        }
        if todo.is_empty() {
            if self.loaded_models().next().is_none() {
                self.toast("Refresh: no models loaded.");
            } else {
                self.toast("Refresh: no file has changed since it was loaded (Ctrl+F5 reloads everything).");
            }
            return;
        }
        let names: Vec<String> = todo.iter().map(|(_, p)| crate::file_name(p)).collect();
        self.toast(format!("Refreshing {} model(s): {}", todo.len(), names.join(", ")));
        for (i, p) in todo {
            self.reload_model(i, p);
        }
    }

    /// After reloading: moves the selection, hidden items, colours, offsets, sets
    /// and clash results from the old model to the new one, matching elements by GUID.
    /// The issues (viewpoints with elements) whose elements changed between the old and the new version of a model:
    /// the element is matched by GUID, its geometry (to the millimetre) and its properties are compared. When the
    /// geometry changed or the element is gone, an Open or In Progress issue becomes Resolved, with a comment that says
    /// what changed - the audit trail of the round trip (a fix made in Revit / Navisworks and sent again closes the issue in ManageBIM). Returns the number of issues
    /// closed. Must run BEFORE the ids are remapped: the viewpoints still point into the old version.
    pub fn auto_resolve_issues(&mut self, slot: usize, old: &Model, new: &Model) -> usize {
        if !self.settings.issues_auto_resolve {
            return 0;
        }
        let by_guid: HashMap<&str, usize> = new.elements.iter().enumerate().filter(|(_, e)| !e.guid.is_empty()).map(|(i, e)| (e.guid.as_str(), i)).collect();
        let s = slot as u32;
        let mut closed = 0;
        let now = crate::markup::now_iso();
        for v in self.viewpoints.iter_mut() {
            if !matches!(v.issue.status.as_str(), "Open" | "In Progress") {
                continue;
            }
            let mut what: Vec<String> = Vec::new();
            // a property alone (a mark, a comment) does not say that the problem is solved: noted, not resolved
            let mut fixed = false;
            for id in v.selected.iter().filter(|i| i.m == s) {
                let Some(oe) = old.elements.get(id.e as usize) else { continue };
                if oe.guid.is_empty() {
                    continue;
                }
                match by_guid.get(oe.guid.as_str()) {
                    None => {
                        fixed = true;
                        what.push(format!("{} is no longer in the model", oe.name));
                    }
                    Some(&ni) => {
                        let ne = &new.elements[ni];
                        let (og, op) = old.element_fingerprint(oe);
                        let (ng, np) = new.element_fingerprint(ne);
                        if og != ng {
                            fixed = true;
                            let d = (ne.aabb.center() - oe.aabb.center()).length();
                            what.push(if d >= 0.001 { format!("{} moved {:.0} mm", ne.name, d * 1000.0) } else { format!("{} geometry was modified", ne.name) });
                        } else if op != np {
                            what.push(format!("{} properties were changed", ne.name));
                        }
                    }
                }
            }
            if what.is_empty() {
                continue;
            }
            let extra = if what.len() > 3 { format!(" and {} more", what.len() - 3) } else { String::new() };
            let lead = if fixed { "Resolved automatically: in" } else { "To check: in" };
            let text = format!("{lead} the new version of {} {}{extra}.", new.name, what.iter().take(3).cloned().collect::<Vec<_>>().join("; "));
            if fixed {
                v.issue.status = "Resolved".into();
                closed += 1;
            }
            v.comments.push(crate::markup::VpComment { id: String::new(), photo: String::new(), author: "ManageBIM".into(), date: now.clone(), text });
        }
        if closed > 0 {
            self.toast(format!("{closed} issue(s) resolved: the elements changed in the new version of {}", new.name));
            self.outbox_sig = 0; // the add-ins get the new statuses
        }
        closed
    }

    pub(super) fn remap_reloaded(&mut self, slot: usize, old: &Model, new: &Model) {
        let by_guid: HashMap<&str, u32> = new.elements.iter().enumerate().filter(|(_, e)| !e.guid.is_empty()).map(|(i, e)| (e.guid.as_str(), i as u32)).collect();
        let n_new = new.elements.len() as u32;
        let s = slot as u32;
        // old element -> new element (None = the element disappeared from the file)
        let map_e = |e: u32| -> Option<u32> {
            let oe = old.elements.get(e as usize)?;
            if !oe.guid.is_empty() {
                return by_guid.get(oe.guid.as_str()).copied();
            }
            // no GUID (glTF / DXF / OBJ...): we keep the index if it still exists
            (e < n_new).then_some(e)
        };
        let rid = |id: ElemId| -> Option<ElemId> {
            if id.m != s {
                return Some(id);
            }
            map_e(id.e).map(|e| ElemId { m: s, e })
        };

        self.selected = self.selected.iter().filter_map(|i| rid(*i)).collect();
        self.primary = self.primary.and_then(&rid);

        // hidden: remapped; new elements hidden by default (e.g. IfcSpace) stay hidden
        let mapped: HashSet<u32> = (0..old.elements.len() as u32).filter_map(map_e).collect();
        let mut hidden: HashSet<ElemId> = self.hidden.iter().filter_map(|i| rid(*i)).collect();
        for (k, e) in new.elements.iter().enumerate() {
            if e.default_hidden && !mapped.contains(&(k as u32)) {
                hidden.insert(ElemId { m: s, e: k as u32 });
            }
        }
        self.hidden = hidden;
        self.overrides = self.overrides.iter().filter_map(|(i, c)| rid(*i).map(|n| (n, *c))).collect();
        self.elem_offsets = self.elem_offsets.iter().filter_map(|(i, o)| rid(*i).map(|n| (n, *o))).collect();
        for set in self.sets.iter_mut() {
            if let SetKind::Explicit(ids) = &mut set.kind {
                *ids = ids.iter().filter_map(|i| rid(*i)).collect();
            }
        }
        let mut stale = 0;
        for t in self.clash.tests.iter_mut() {
            for r in t.results.iter_mut() {
                match (rid(r.a), rid(r.b)) {
                    (Some(a), Some(b)) => {
                        r.a = a;
                        r.b = b;
                    }
                    _ => stale += 1,
                }
            }
        }
        let gone = old.elements.len().saturating_sub(mapped.len());
        let added = new.elements.len().saturating_sub(mapped.len());
        self.log.push(format!("Refresh {}: {} elements kept, {} new, {} removed", new.name, mapped.len(), added, gone));
        if stale > 0 {
            self.log.push(format!("Refresh {}: {stale} clash result(s) refer to removed elements - run the clash tests again", new.name));
        }
        self.clash.focus = None;
        self.min_dist_result = None;
        self.sim.cache.clear();
        self.sim.cache_day = i32::MIN;
        self.mats.cache = None;
    }

    pub fn reset(&mut self) {
        self.coord_objects.clear();
        self.coord_slot = None;
        self.coord_sel = None;
        self.user_params.clear();
        self.overlays.clear();
        // the view history refers to the elements of the current models
        self.hist.clear();
        self.hist_pos = 0;
        self.hist_sig = 0;
        self.bimd_path = None;
        // the next project must not write (or delete) issues in the shared folder of this one
        self.shared_dir = None;
        self.shared = Default::default();
        self.elem_scale.clear();
        self.applied_updates.clear();
        self.publishing_updates.clear();
        self.missing.clear();
        self.picked_models.clear();
        self.pick_anchor = None;
        for j in &mut self.bimd_jobs {
            j.current = false;
        }
        self.blank_project = false;
        {
            let mut r = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
            for i in 0..self.models.len() {
                r.pending.push(Upload::Remove { slot: i as u32 });
            }
        }
        self.models.clear();
        self.walk_path.clear();
        self.path_run = None;
        self.trees.clear();
        self.base_models.clear();
        self.model_xf.clear();
        self.elem_offsets.clear();
        self.xf_draft.clear();
        self.animations.clear();
        self.mats.assign.clear();
        self.materials = crate::materials::full_library();
        self.home = None;
        self.mats.cache = None;
        self.cur_anim = 0;
        self.anim_play = None;
        self.anim_sim_active = false;
        // the files still being read belong to the old project: their threads stop and give the memory back
        for j in self.loads.drain(..) {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.rvt_failed.clear();
        self.caches_stale = false;
        *self.origin.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.health_history.clear();
        self.review_log.clear();
        self.health_cache = None;
        self.health_compare = None;
        self.recent_issue_updates.clear();
        self.workflow = Default::default();
        self.wf_undo = Default::default();
        self.wf_results.clear();
        self.selected.clear();
        self.primary = None;
        self.hidden.clear();
        self.overrides.clear();
        self.measures.clear();
        self.cur_measure.clear();
        self.section = Section::default();
        // the Clash Map's own section belongs to the old project: closing the map later must not
        // "restore" the old section over this one
        self.clash_map_band = None;
        self.clash_map_saved_section = None;
        self.viewpoints.clear();
        self.lights.clear();
        self.light_sel = None;
        self.sets.clear();
        self.set_ifc.clear();
        self.clash.tests = vec![ClashTest::new("Test 1".into())];
        self.cur_test = 0;
        self.cur_result = None;
        self.clash.focus = None;
        self.tasks.clear();
        self.cur_task = None;
        self.sim.active = false;
        self.project_path = None;
        self.colors_dirty = true;
        self.cache_types.clear();
        self.cache_props.clear();
        self.file_stamps.clear();
        self.reloading.clear();
        self.changed_files.clear();
        self.looks.clear();
        self.profile = Default::default();
        self.profile_map = None;
        self.compare = None;
        self.compare_on = false;
        self.compare_pick = (None, None);
        self.qto = Default::default();
        self.check_rules.clear();
        self.check_results = None;
        self.check_sel = None;
        self.qto_result = None;
        // the jobs in progress refer to the old project (test / viewpoint / element indices)
        if let Some(j) = self.clash.job.take() {
            j.prog.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.clash.queue.clear();
        self.update_all_before = None;
        self.report_job = None;
        self.batch_queue.clear();
        if let Some(j) = &self.pt.job {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.sel_results.clear();
        self.active_vp = None;
        self.vp_sel = 0;
        self.editing_set = None;
        self.still_path = None;
        self.pending_capture = None;
        self.thumb_wait.clear();
        self.settings.thumb_due.clear();
        self.still_wait = 0;
        self.still_restore = None;
    }

    pub fn remove_model(&mut self, slot: usize) {
        // removing the virtual model = deleting the coordination objects
        if self.coord_slot == Some(slot) {
            self.coord_objects.clear();
            self.coord_slot = None;
            self.coord_sel = None;
        }
        // a file of this place that is still read, waits its turn or waits for an answer must not bring it back
        for j in self.loads.iter().filter(|j| j.slot == slot) {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.rvt_failed.retain(|f| f.slot != slot);
        self.caches_stale = true;
        self.file_stamps.remove(&slot);
        self.reloading.remove(&slot);
        self.changed_files.remove(&slot);
        self.looks.remove(&slot);
        self.missing.remove(&slot);
        self.picked_models.remove(&slot);
        if slot < self.models.len() {
            self.models[slot] = None;
            self.trees[slot] = None;
            if slot < self.base_models.len() {
                self.base_models[slot] = None;
            }
            self.elem_offsets.retain(|k, _| k.m as usize != slot);
            self.renderer.lock().unwrap_or_else(|e| e.into_inner()).pending.push(Upload::Remove { slot: slot as u32 });
            self.selected.retain(|i| i.m as usize != slot);
            self.colors_dirty = true;
        }
    }

    pub fn poll_jobs(&mut self) {
        let mut done = Vec::new();
        for (i, j) in self.loads.iter_mut().enumerate() {
            // one finished model per frame (its tree and its buffers are built here), so the window keeps answering
            if done.iter().any(|(_, r): &(usize, Result<_, String>)| r.is_ok()) {
                break;
            }
            loop {
                match j.rx.try_recv() {
                    _ if j.cancel.load(std::sync::atomic::Ordering::Relaxed) => {
                        done.push((i, Err(CANCELLED.to_string())));
                        break;
                    }
                    Ok(LoadMsg::Progress(f, s)) => {
                        j.progress = f;
                        j.stage = s;
                    }
                    Ok(LoadMsg::Done(r)) => {
                        done.push((i, r));
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    // the thread stopped without a result (internal crash): loading no longer stays stuck
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        done.push((i, Err("Internal error: the loading thread stopped unexpectedly.".into())));
                        break;
                    }
                }
            }
        }
        for (i, r) in done.into_iter().rev() {
            let job = self.loads.remove(i);
            match r {
                Ok((m, note)) => {
                    if let Some(n) = note {
                        self.log.push(n);
                    }
                    // the parameters added by the user (from the project)
                    let m = self.with_user_params(m);
                    let first = self.loaded_models().next().is_none();
                    let mut reloaded = false;
                    while self.base_models.len() <= job.slot {
                        self.base_models.push(None);
                    }
                    while self.model_xf.len() <= job.slot {
                        self.model_xf.push(ModelXf::default());
                    }
                    self.base_models[job.slot] = Some(m.clone());
                    if let Some(old) = self.reloading.remove(&job.slot) {
                        reloaded = true;
                        // Refresh: we keep the user's state (selection, hidden, colours...)
                        // first the issues: their elements are still the ones of the old version
                        self.auto_resolve_issues(job.slot, &old, &m);
                        // and the health of the new version is kept (when everything has loaded)
                        self.health_pending = Some(format!("New version of {}", m.name));
                        self.remap_reloaded(job.slot, &old, &m);
                    } else {
                        for (k, e) in m.elements.iter().enumerate() {
                            if e.default_hidden {
                                self.hidden.insert(ElemId { m: job.slot as u32, e: k as u32 });
                            }
                        }
                    }
                    self.trees[job.slot] = Some(ModelTree::build(&m, &self.settings.tree_levels));
                    let warn = m.warnings.clone();
                    self.toast(format!("Loaded {}: {} elements, {} triangles", m.name, m.elements.len(), m.tri_total()));
                    for w in warn {
                        self.log.push(format!("{}: {w}", m.name));
                    }
                    self.models[job.slot] = Some(m);
                    self.missing.remove(&job.slot);
                    self.relink_tasks = true;
                    self.apply_transform(job.slot);
                    if first && self.pending_project.is_none() {
                        let bb = self.scene_aabb();
                        self.cam.yaw = std::f32::consts::FRAC_PI_4;
                        self.cam.pitch = -0.55;
                        self.cam.fit(&bb);
                    }
                    self.colors_dirty = true;
                    // the lists for search go through every open model: once, after the last file of the queue
                    if reloaded {
                        self.refresh_caches();
                    } else {
                        self.caches_stale = true;
                    }
                }
                Err(e) => {
                    if e == CANCELLED {
                        self.reloading.remove(&job.slot);
                        self.toast(format!("Loading cancelled: {}", crate::file_name(&job.path)));
                        continue;
                    }
                    // on a failed Refresh (e.g. a file still being written) the old model stays on screen
                    if self.reloading.remove(&job.slot).is_some() {
                        self.changed_files.insert(job.slot);
                        self.error(format!("Refresh failed, keeping the previous version of {}: {e}", crate::file_name(&job.path)));
                    } else {
                        self.error(format!("{}: {e}", crate::file_name(&job.path)));
                        // Revit: never converted without asking
                        if !job.navis && job.path.to_lowercase().ends_with(".rvt") && crate::formats::navisworks_ready() {
                            self.rvt_failed.push(RvtFailed { slot: job.slot, path: job.path, reason: e });
                        }
                    }
                }
            }
        }
        self.start_waiting();
        if self.loads.is_empty() {
            if std::mem::take(&mut self.caches_stale) {
                self.refresh_caches();
            }
            if let Some(label) = self.health_pending.take() {
                self.save_health_snapshot(&label);
            }
            if let Some(p) = self.pending_project.take() {
                self.apply_project_state(p);
            }
            for p in std::mem::take(&mut self.pending_csv) {
                self.import_tasks_csv(&p);
            }
            // new models loaded: the 4D tasks imported earlier (with no elements) get linked now
            if std::mem::take(&mut self.relink_tasks) {
                let mut n = 0;
                for i in 0..self.tasks.len() {
                    if self.tasks[i].elems.is_empty() && !self.tasks[i].rule.trim().is_empty() {
                        let e = self.rule_elems(&self.tasks[i].rule.clone());
                        if !e.is_empty() {
                            self.tasks[i].elems = e;
                            n += 1;
                        }
                    }
                }
                if n > 0 {
                    self.invalidate_sim();
                    self.log.push(format!("TimeLiner: {n} tasks linked to the loaded models."));
                }
            }
        }
        // clash
        if let Some(job) = &self.clash.job {
            let msg = job.rx.try_recv();
            // the clash thread stopped without a result (internal error): it does not stay stuck on "running"
            if let Err(std::sync::mpsc::TryRecvError::Disconnected) = msg {
                self.clash.job = None;
                self.clash.queue.clear();
                self.error("Internal error while running the clash test; the test was stopped.".to_string());
                return;
            }
            if let Ok(found) = msg {
                let t = job.test;
                let secs = job.started.elapsed().as_secs_f32();
                let cancelled = job.prog.cancel.load(std::sync::atomic::Ordering::Relaxed);
                self.clash.job = None;
                if cancelled {
                    self.clash.queue.clear();
                    self.update_all_before = None;
                    self.toast("Clash test cancelled.");
                } else {
                    self.merge_clash(t, found, secs);
                    // as in Navisworks: after Run Test the Results tab opens automatically
                    self.clash.subtab = 0; // 0 = Results (vezi ordinea tab-urilor din clash_ui)
                    self.cur_test = t;
                    self.clash_queue_next();
                }
            }
        }
    }

    // ------------------------------------------------------------------ project
    pub fn project_file(&self) -> ProjectFile {
        let mut hidden: Vec<ElemId> = self.hidden.iter().copied().collect();
        hidden.sort();
        let mut overrides: Vec<(ElemId, [u8; 4])> = self.overrides.iter().map(|(k, v)| (*k, *v)).collect();
        overrides.sort_by_key(|x| x.0);
        let mut pf = self.project_file_raw(hidden, overrides);
        sanitize_floats(&mut pf);
        pf
    }

    fn project_file_raw(&self, hidden: Vec<ElemId>, overrides: Vec<(ElemId, [u8; 4])>) -> ProjectFile {
        ProjectFile {
            app: "ManageBIM".into(),
            version: 1,
            models: self.models.iter().enumerate().map(|(i, m)| m.as_ref().map(|m| &m.path).or_else(|| self.missing.get(&i).map(|(p, _)| p)).cloned().unwrap_or_default()).collect(),
            origin: self.origin.lock().unwrap_or_else(|e| e.into_inner()).map(|o| o.to_array()),
            camera: self.cam,
            lights: self.lights.clone(),
            coord_objects: self.coord_objects.clone(),
            viewpoints: self.viewpoints.clone(),
            view_templates: self.view_templates.clone(),
            sets: self.sets.clone(),
            set_ifc: self.set_ifc.clone(),
            clash_tests: self.clash.tests.clone(),
            tasks: self.tasks.clone(),
            hidden,
            overrides,
            section: self.section.clone(),
            measures: self.measures.clone(),
            models_rel: self
                .models
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    m.as_ref()
                        .map(|m| {
                            let proj_dir = self.project_path.as_ref().and_then(|p| std::path::Path::new(p).parent().map(|d| d.to_path_buf()));
                            match proj_dir {
                                Some(d) => std::path::Path::new(&m.path).strip_prefix(&d).map(|r| r.to_string_lossy().to_string()).unwrap_or_default(),
                                None => String::new(),
                            }
                        })
                        .or_else(|| self.missing.get(&i).map(|(_, rel)| rel.clone()))
                        .unwrap_or_default()
                })
                .collect(),
            model_xf: self.model_xf.clone(),
            elem_offsets: {
                let mut v: Vec<(ElemId, [f32; 3])> = self.elem_offsets.iter().map(|(k, v)| (*k, *v)).collect();
                v.sort_by_key(|x| x.0);
                v
            },
            elem_scale: {
                let mut v: Vec<(ElemId, [f32; 3])> = self.elem_scale.iter().map(|(k, v)| (*k, *v)).collect();
                v.sort_by_key(|x| x.0);
                v
            },
            animations: self.animations.clone(),
            render: self.render.clone(),
            clash_clearances: self.clash_clearances,
            health_history: self.health_history.clone(),
            review_log: self.review_log.clone(),
            workflow: self.workflow.clone(),
            user_levels: self.level.user.clone(),
            level_zero: self.level.zero,
            use_user_levels: self.level.custom,
            show_grids: self.show_grids,
            show_levels: self.level.show_lines,
            shared_dir: self.shared_dir.clone(),
            shared_known: if self.shared_dir.is_some() { self.shared.known.iter().map(|(g, k)| (g.clone(), *k)).collect() } else { Default::default() },
            site_notes_done: self.site_notes_done.clone(),
            site_kept: self.site_kept.clone(),
            last_meeting: self.last_meeting.clone(),
            user_grids: self.user_grids.clone(),
            use_user_grids: self.use_user_grids,
            grid_bubble: self.grid_bubble,
            grid_ext: self.grid_ext,
            materials: self.materials.clone(),
            mat_assign: self.mats.assign.clone(),
            materials_on: Some(self.materials_on),
            home: self.home,
            walk_path: self.walk_path.iter().map(|p| p.to_array()).collect(),
            profile: if self.profile.rules.is_empty() { None } else { Some(self.profile.clone()) },
            qto: Some(self.qto.clone()),
            cost: if self.cost.catalog.is_some() { Some(self.cost.clone()) } else { None },
            check_rules: self.check_rules.clone(),
            user_params: self.user_params.clone(),
            title_block: Some(self.title_block.clone()),
            vp_folders: self.vp.folders.clone(),
            overlays: self.overlays.clone(),
        }
    }
}

/// JSON has no NaN / infinity: serde writes them as `null`, and on opening the project would be rejected.
/// We clean up the values that can end up like that (camera, viewpoints, clashes).
fn sanitize_floats(pf: &mut ProjectFile) {
    fn cam(c: &mut crate::camera::Camera) {
        if !(c.eye.iter().all(|v| v.is_finite()) && c.yaw.is_finite() && c.pitch.is_finite() && c.focus.is_finite() && c.fov_deg.is_finite()) {
            *c = Default::default();
        }
    }
    cam(&mut pf.camera);
    if let Some(h) = pf.home.as_mut() {
        cam(h);
    }
    for v in &mut pf.viewpoints {
        cam(&mut v.cam);
    }
    for t in &mut pf.clash_tests {
        if !t.tol_mm.is_finite() {
            t.tol_mm = 0.0;
        }
        for r in &mut t.results {
            if !r.dist.is_finite() {
                r.dist = 0.0;
            }
            for p in &mut r.point {
                if !p.is_finite() {
                    *p = 0.0;
                }
            }
            if let Some(v) = r.view.as_mut() {
                cam(v);
            }
        }
    }
}

impl App {
    /// Writes the .bimr. False when it was not written (the reason is shown).
    pub fn save_project(&mut self, path: &str) -> bool {
        if self.still_loading() {
            self.toast(STILL_LOADING);
            return false;
        }
        let mut path = path.to_string();
        if !path.to_lowercase().ends_with(".bimr") {
            path.push_str(".bimr");
        }
        let pf = self.project_file();
        keep_backup(&path);
        match serde_json::to_string_pretty(&pf).map_err(|e| e.to_string()).and_then(|s| crate::formats::write_atomic(std::path::Path::new(&path), s.as_bytes(), false).map_err(|e| e.to_string())) {
            Ok(()) => {
                self.toast(format!("Project saved: {}", crate::file_name(&path)));
                let saved = self.applied_updates.clone();
                self.forget_updates(&saved);
                self.settings.add_recent(&path);
                keep_published(&pf.models);
                self.remember_stamp(&path);
                self.project_path = Some(path);
                // Save goes on writing into this file, not into the .bimd the project came from
                // (nor into one that is still being published)
                self.bimd_path = None;
                for j in self.bimd_jobs.iter_mut().filter(|j| j.kind == crate::app::BimdKind::Publish) {
                    j.current = false;
                }
                true
            }
            Err(e) => {
                self.error(format!("Cannot save the project: {e}"));
                false
            }
        }
    }

    /// False when the file cannot be read: the project in use then stays open.
    pub fn load_project(&mut self, path: &str) -> bool {
        let read = |p: &std::path::Path| -> Result<ProjectFile, String> { std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())) };
        let stamp = file_mtime(path);
        let pf: ProjectFile = match read(std::path::Path::new(path)) {
            Ok(p) => p,
            Err(e) => {
                // corrupt file (e.g. a crash during an older save): the copy of the previous save, or the .bak that
                // older versions left beside the file
                let old = crate::formats::backup_path(std::path::Path::new(path));
                match bimd_backup(path).ok_or_else(String::new).and_then(|b| read(&b)).or_else(|_| read(&old)) {
                    Ok(p) => {
                        self.error(format!("The project file is damaged ({e}) - the previous save (.bak) was opened instead. Save to replace the damaged file."));
                        p
                    }
                    Err(_) => {
                        self.error(format!("Invalid project: {e}"));
                        return false;
                    }
                }
            }
        };
        self.reset();
        *self.origin.lock().unwrap_or_else(|e| e.into_inner()) = pf.origin.map(DVec3::from_array);
        let base = std::path::Path::new(path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        // the transforms are applied as soon as each model finishes loading
        self.elem_offsets = pf.elem_offsets.iter().copied().collect();
        self.elem_scale = pf.elem_scale.iter().copied().collect();
        for (i, mp) in pf.models.iter().enumerate() {
            self.push_slot();
            if let Some(x) = pf.model_xf.get(i) {
                self.model_xf[i] = *x;
            }
            // the slot of the virtual "Coordination objects" model: it is not a file, it is rebuilt from the project
            if mp == crate::coord_objects::COORD_PATH {
                self.coord_slot = Some(i);
                continue;
            }
            if mp.is_empty() {
                continue;
            }
            let mut real = mp.clone();
            if !std::path::Path::new(&real).exists() {
                let rel = pf.models_rel.get(i).filter(|r| !r.is_empty()).map(|r| base.join(r));
                let alt = rel.filter(|p| p.exists()).unwrap_or_else(|| base.join(crate::file_name(mp)));
                if alt.exists() {
                    real = alt.to_string_lossy().to_string();
                } else {
                    self.error(format!("Model not found: {mp}"));
                }
            }
            self.missing.insert(i, (real.clone(), pf.models_rel.get(i).cloned().unwrap_or_default()));
            self.start_load(i, real, false, None, false);
        }
        self.project_path = Some(path.to_string());
        self.disk_stamp = stamp.map(|t| (path.to_string(), t));
        // the autosaved project / unpacked from .bimd does not go into the Recent list
        let internal = autosave_dir().is_some_and(|d| std::path::Path::new(path).starts_with(&d)) || published_dir().is_some_and(|d| std::path::Path::new(path).starts_with(&d));
        if !internal {
            self.settings.add_recent(path);
        }
        self.pending_project = Some(pf);
        if self.loads.is_empty() {
            if let Some(p) = self.pending_project.take() {
                self.apply_project_state(p);
            }
        }
        true
    }

    pub(super) fn apply_project_state(&mut self, pf: ProjectFile) {
        // a camera with NaN / infinity (damaged project) would leave the view empty
        let cam_ok = |c: &crate::camera::Camera| c.eye.iter().all(|v| v.is_finite()) && c.yaw.is_finite() && c.pitch.is_finite() && c.focus.is_finite() && c.fov_deg.is_finite();
        self.cam = if cam_ok(&pf.camera) { pf.camera } else { Default::default() };
        self.lights = pf.lights;
        // the coordination objects: their virtual model is rebuilt in the saved slot
        self.coord_objects = pf.coord_objects;
        if !self.coord_objects.is_empty() || self.coord_slot.is_some() {
            self.rebuild_coord_model();
        }
        self.home = pf.home.filter(cam_ok);
        self.walk_path = pf.walk_path.iter().map(|p| Vec3::from(*p)).collect();
        self.path_run = None;
        self.animations = pf.animations;
        self.render = pf.render;
        self.clash_clearances = pf.clash_clearances.sane();
        self.health_history = pf.health_history;
        self.review_log = pf.review_log;
        self.workflow = pf.workflow;
        self.wf_undo = Default::default();
        self.wf_results.clear();
        // the limits from the interface (the project may come damaged or from another version)
        self.render.width = self.render.width.clamp(64, 7680);
        self.render.height = self.render.height.clamp(64, 4320);
        self.render.fps = self.render.fps.clamp(1, 120);
        self.level.user = pf.user_levels;
        self.level.zero = pf.level_zero;
        self.level.custom = pf.use_user_levels;
        self.show_grids = pf.show_grids;
        self.level.show_lines = pf.show_levels;
        self.shared_dir = pf.shared_dir;
        self.site_notes_done = pf.site_notes_done;
        self.site_kept = pf.site_kept;
        self.site_picked.clear();
        self.last_meeting = pf.last_meeting;
        self.user_grids = pf.user_grids;
        self.use_user_grids = pf.use_user_grids;
        self.grid_bubble = pf.grid_bubble;
        self.grid_ext = pf.grid_ext;
        self.shared = crate::shared::SharedState { known: pf.shared_known.into_iter().collect(), ..Default::default() };
        if !pf.materials.is_empty() {
            self.materials = pf.materials;
            // the materials from your library stay available in older projects too
            for m in crate::materials::user_library() {
                if !self.materials.iter().any(|x| x.name == m.name) {
                    self.materials.push(m);
                }
            }
        }
        self.mats.assign = pf.mat_assign;
        self.materials_on = pf.materials_on.unwrap_or(true);
        self.mats.cache = None;
        self.viewpoints = pf.viewpoints;
        self.view_templates = pf.view_templates;
        self.sets = pf.sets;
        self.set_ifc = pf.set_ifc;
        self.clash.tests = if pf.clash_tests.is_empty() { vec![ClashTest::new("Test 1".into())] } else { pf.clash_tests };
        self.cur_test = 0;
        self.tasks = pf.tasks;
        // the activity dates: the same limits as in the interface (1900-2200); a corrupt date would block the TimeLiner
        let (d0, d1) = (crate::timeline::days_from_civil(1900, 1, 1), crate::timeline::days_from_civil(2200, 12, 31));
        for t in &mut self.tasks {
            t.start = t.start.clamp(d0, d1);
            t.end = t.end.clamp(t.start, d1);
        }
        self.hidden = pf.hidden.into_iter().collect();
        self.overrides = pf.overrides.into_iter().collect();
        self.section = pf.section;
        // the Clash Map's own section belongs to the old project: closing the map later must not
        // "restore" the old section over this one
        self.clash_map_band = None;
        self.clash_map_saved_section = None;
        self.measures = pf.measures;
        self.profile = pf.profile.unwrap_or_default();
        self.profile_map = None;
        self.qto = pf.qto.unwrap_or_default();
        self.cost = pf.cost.unwrap_or_default();
        self.check_rules = pf.check_rules;
        self.user_params = pf.user_params;
        // models already loaded get the parameters now (the ones coming later, at load time)
        let slots: Vec<usize> = self.loaded_models().map(|(i, _)| i).collect();
        if !self.user_params.is_empty() {
            for s in slots {
                self.refresh_user_params(s);
            }
        }
        self.title_block = pf.title_block.unwrap_or_default();
        self.vp.folders = pf.vp_folders;
        // the 2D drawings are re-read from their files
        let mut ovs = pf.overlays;
        for ov in &mut ovs {
            if let Err(e) = self.load_overlay_segs(ov) {
                self.log.push(format!("Overlay {}: {e}", ov.name));
            }
        }
        self.overlays = ovs;
        self.vp.folder_cur.clear();
        self.check_results = None;
        self.check_sel = None;
        self.qto_result = None;
        if let Some((s, _)) = self.sim_range() {
            self.sim.day = s as f32;
        }
        // applies the View Template marked „default", if there is one
        if let Some(i) = self.view_templates.iter().position(|t| t.is_default) {
            if let Some(t) = self.view_templates.get(i).cloned() {
                self.hidden = t.hidden.into_iter().collect();
                self.section = t.section;
                self.cam = t.cam;
                self.settings.visual_style = t.visual_style;
                self.show_grids = t.show_grids;
                self.level.show_lines = t.show_levels;
                self.sec.caps = t.section_caps;
                self.overrides = t.overrides.into_iter().collect();
                self.selected = t.selected.into_iter().collect();
                self.measures = t.measures;
                self.vp.filter = t.vp_filter;
                self.vt_current = i;
                self.vt_applied = true;
            }
        }
        self.colors_dirty = true;
        self.toast("Project opened.");
    }

    /// Registers .bimc / .bimr (and "Open with" for .ifc / .rvt) for the current user - no admin rights needed.
    #[cfg(windows)]
    pub fn register_file_types(&mut self) {
        use std::os::windows::process::CommandExt;
        let exe = match std::env::current_exe() {
            Ok(e) => e.to_string_lossy().to_string(),
            Err(e) => return self.error(format!("Cannot locate ManageBIM.exe: {e}")),
        };
        let open = format!("\"{exe}\" \"%1\"");
        let icon = format!("\"{exe}\",0");
        let mut keys: Vec<(String, Option<String>, String)> = Vec::new();
        for (ext, prog, desc) in [(".bimc", "ManageBIM.Cache", "ManageBIM model cache"), (".bimr", "ManageBIM.Project", "ManageBIM project"), ("", "ManageBIM.Ifc", "BIM model")] {
            if !ext.is_empty() {
                keys.push((format!("HKCU\\Software\\Classes\\{ext}"), None, prog.to_string()));
            }
            keys.push((format!("HKCU\\Software\\Classes\\{prog}"), None, desc.to_string()));
            keys.push((format!("HKCU\\Software\\Classes\\{prog}\\DefaultIcon"), None, icon.clone()));
            keys.push((format!("HKCU\\Software\\Classes\\{prog}\\shell\\open\\command"), None, open.clone()));
        }
        for ext in [".ifc", ".rvt"] {
            keys.push((format!("HKCU\\Software\\Classes\\{ext}\\OpenWithProgids"), Some("ManageBIM.Ifc".into()), String::new()));
        }
        let mut failed = 0;
        for (key, name, data) in keys {
            let mut c = std::process::Command::new("reg");
            c.arg("add").arg(&key);
            match name {
                Some(n) => {
                    c.args(["/v", &n, "/t", "REG_SZ", "/d", ""]);
                }
                None => {
                    c.args(["/ve", "/d", &data]);
                }
            }
            c.arg("/f").creation_flags(0x0800_0000);
            if !c.status().map(|s| s.success()).unwrap_or(false) {
                failed += 1;
            }
        }
        if failed == 0 {
            self.toast(".bimc and .bimr files now open with ManageBIM (ManageBIM also appears in \"Open with\" for .ifc).");
        } else {
            self.error(format!("{failed} registry entries could not be written."));
        }
    }

    /// New, empty project: the application skips the start page, Save (Ctrl+S) asks where to save.
    pub fn new_project(&mut self) {
        self.reset();
        self.project_path = None;
        self.blank_project = true;
        self.toast("New project - add models with Open / Append; save it with Save (Ctrl+S).");
    }

    /// Publishes the project into a single .bimd file and waits for it (the window uses `publish_bimd_bg`).
    pub fn publish_bimd(&mut self, path: &str) -> Result<String, String> {
        if let Some(why) = self.cannot_publish() {
            return Err(why);
        }
        let pf_json = serde_json::to_string(&self.project_file()).map_err(|e| e.to_string())?;
        self.publishing_updates = self.applied_updates.clone();
        let msg = Self::publish_bimd_with_progress(path, &|_, _| {}, pf_json, self.models.clone(), self.base_models.clone(), self.origin_f64())?;
        self.bimd_published(path);
        Ok(msg)
    }

    /// Opens a .bimd and waits until it is unpacked (the window uses `open_bimd_bg`).
    pub fn open_bimd(&mut self, path: &str) {
        let stamp = file_mtime(path);
        match Self::open_bimd_with_progress(path, &|_, _| {}) {
            Ok(bimr) => self.bimd_opened(path, &bimr, stamp),
            Err(e) => self.error(e),
        }
    }

    /// Models still loading, or the saved state not yet applied: the project in memory is not the whole project.
    pub fn still_loading(&self) -> bool {
        !self.loads.is_empty() || self.pending_project.is_some()
    }

    /// Why a .bimd cannot be written now: it holds the models themselves, so each of them must be loaded.
    fn cannot_publish(&self) -> Option<String> {
        if self.still_loading() {
            return Some(STILL_LOADING.into());
        }
        let mut names: Vec<String> = self.missing.values().map(|(p, _)| crate::file_name(p)).collect();
        names.sort();
        (!names.is_empty()).then(|| format!("Not saved: the .bimd would lose the models that did not load ({}). Open the project again when the files are available, or remove them in the Project panel.", names.join(", ")))
    }

    /// Save (Ctrl+S): the .bimd it was opened from, or the .bimr. False when nothing was started.
    pub fn save_now(&mut self) -> bool {
        if let Some(target) = self.bimd_path.clone().or(self.project_path.clone()) {
            if self.changed_on_disk(&target) {
                self.confirm_overwrite = true;
                return false;
            }
        }
        // project opened from a .bimd: it is published there again (like NWD)
        if let Some(p) = self.bimd_path.clone() {
            return self.publish_bimd_bg(&p);
        }
        match self.project_path.clone() {
            Some(p) => self.save_project(&p),
            None => {
                self.request_path(Purpose::SaveProject);
                true
            }
        }
    }

    /// Another window or a colleague saved the file after it was opened or saved here.
    fn changed_on_disk(&self, path: &str) -> bool {
        let seen = self.disk_stamp.as_ref().filter(|(p, _)| p == path).map(|(_, t)| *t);
        matches!((seen, file_mtime(path)), (Some(a), Some(b)) if a != b)
    }

    fn remember_stamp(&mut self, path: &str) {
        self.disk_stamp = file_mtime(path).map(|t| (path.to_string(), t));
    }

    /// Save before the window closes or another project replaces this one: a publish still running holds an older
    /// state, so it ends first and a new one follows. False when the project was not saved - stay.
    pub fn save_before_leaving(&mut self) -> bool {
        self.wait_bimd_publish() && self.save_now()
    }

    /// After a publish: Save goes on writing into this .bimd.
    fn bimd_published(&mut self, path: &str) {
        let path = with_ext(path, "bimd");
        self.settings.add_recent(&path);
        self.remember_stamp(&path);
        let saved = std::mem::take(&mut self.publishing_updates);
        self.forget_updates(&saved);
        self.bimd_path = Some(path);
    }

    /// After unpacking: the project is loaded from the unpacked copy, but it stays the .bimd for the user.
    /// `stamp` = the date of the .bimd when its reading began.
    fn bimd_opened(&mut self, path: &str, bimr: &str, stamp: Option<std::time::SystemTime>) {
        self.load_project(bimr);
        // an unreadable project leaves the current one open: its Save target must not change
        if self.project_path.as_deref() == Some(bimr) {
            self.project_path = None;
            self.bimd_path = Some(path.to_string());
            self.disk_stamp = stamp.map(|t| (path.to_string(), t));
            self.settings.add_recent(path);
        }
    }

    /// Back to the start page: the project closes (autosave keeps a copy).
    pub fn close_to_start(&mut self) {
        self.reset();
        self.project_path = None;
        self.blank_project = false;
        self.confirm_start = false;
    }

    /// Is something open (models, a new project or issues) that would be lost?
    pub fn has_open_project(&self) -> bool {
        self.loaded_models().next().is_some() || !self.loads.is_empty() || self.blank_project || self.project_path.is_some() || self.bimd_path.is_some() || !self.viewpoints.is_empty()
    }

    /// From the start page: with a project open, it first asks whether to save.
    pub fn start_action(&mut self, a: StartAction) {
        if self.has_open_project() {
            // a model chosen on the start page while one is open opens in ANOTHER window: this one keeps
            // its model (no question, nothing is closed)
            if matches!(a, StartAction::Open(_) | StartAction::OpenModelDialog | StartAction::OpenProjectDialog) {
                self.run_start_action_new_window(a);
                return;
            }
            self.start_pending = Some(a);
            self.confirm_start = true;
        } else {
            self.run_start_action(a);
        }
    }

    /// Opens a model / project in a new ManageBIM window (a second process): this window returns to its model.
    fn run_start_action_new_window(&mut self, a: StartAction) {
        self.show_start = false;
        match a {
            StartAction::Open(p) => self.open_in_new_window(&p),
            StartAction::OpenModelDialog => {
                self.request_path(Purpose::OpenModel { append: false });
                self.open_in_new_window = true;
            }
            StartAction::OpenProjectDialog => {
                self.request_path(Purpose::OpenProject);
                self.open_in_new_window = true;
            }
            _ => {}
        }
    }

    /// Starts another ManageBIM window with `path` (the same program, its own process and memory).
    pub fn open_in_new_window(&mut self, path: &str) {
        match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(path).spawn()) {
            Ok(_) => self.toast(format!("Opening {} in a new window", crate::file_name(path))),
            Err(e) => self.error(format!("Cannot open a new window: {e}")),
        }
    }

    pub fn run_start_action(&mut self, a: StartAction) {
        self.confirm_start = false;
        self.start_pending = None;
        match a {
            StartAction::New => {
                self.new_project();
                self.show_start = false;
            }
            StartAction::Open(p) => {
                self.close_to_start();
                self.open_path(&p, false);
                self.show_start = false;
            }
            StartAction::OpenModelDialog => {
                self.close_to_start();
                self.show_start = false;
                self.request_path(Purpose::OpenModel { append: false });
            }
            StartAction::OpenProjectDialog => {
                self.close_to_start();
                self.show_start = false;
                self.request_path(Purpose::OpenProject);
            }
            StartAction::Close => {
                self.close_to_start();
                self.show_start = true;
            }
        }
    }
}

/// the internal message of a load cancelled by the user
pub const CANCELLED: &str = "cancelled by the user";

/// Files read at the same time, at most: one per core (most readers work on one), never more than 8.
fn max_loads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8)
}

/// Is there memory for one more file next to the ones being read (`used`)? Unknown free memory: only the count limits.
fn room_for(used: u64, next: u64, free: Option<u64>) -> bool {
    free.is_none_or(|f| used.saturating_add(next) <= f / 10 * 6)
}

/// The estimated memory for an opened file: the triangulated geometry + the properties take several times
/// the size of the text file (IFC / DXF / OBJ); the .bimc cache and point clouds are more compact.
pub fn estimated_memory(path: &str, size: u64) -> u64 {
    let ext = std::path::Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let factor = match ext.as_str() {
        "bimc" | "e57" | "las" | "laz" | "rcs" | "glb" | "landxml" | "xml" => 2,
        "ifc" | "ifczip" | "dxf" | "obj" | "fbx" | "stl" | "ply" => 4,
        // the built-in Revit reader inflates the whole file (measured on a 38 MB project: about 10 times its size)
        "rvt" => 12,
        // DWG / STEP / Navisworks: external conversion, the resulting geometry is much larger than the file
        _ => 6,
    };
    size.saturating_mul(factor)
}

/// Free physical memory now (bytes); None if it cannot be determined.
pub fn available_memory() -> Option<u64> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page: u64,
            avail_page: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_ext_virtual: u64,
        }
        extern "system" {
            fn GlobalMemoryStatusEx(s: *mut MemoryStatusEx) -> i32;
        }
        let mut s = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_ext_virtual: 0 };
        // SAFETY: the struct has the size and fields from the Win32 documentation (MEMORYSTATUSEX)
        (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some(s.avail_phys)
    }
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = s.lines().find(|l| l.starts_with("MemAvailable:"))?.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb * 1024)
    }
    // FreeBSD and macOS have no /proc: the value stays unknown and the low-memory warning is skipped
    // (the file is still loaded). Keeping it unknown is better than a wrong number.
    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        None
    }
}

#[cfg(test)]
mod memory_tests {
    #[test]
    fn a_file_waits_when_the_memory_is_taken() {
        const GB: u64 = 1 << 30;
        assert!(super::room_for(GB, GB, Some(8 * GB)));
        assert!(!super::room_for(3 * GB, 2 * GB, Some(8 * GB)));
        assert!(super::room_for(3 * GB, 2 * GB, None));
        assert!(!super::room_for(u64::MAX, 2, Some(8 * GB)), "no overflow");
    }

    #[test]
    fn free_memory_is_known_and_estimates_scale() {
        // Windows and Linux report the free memory; FreeBSD / macOS have no /proc, so the value is
        // unknown there and the low-memory warning is skipped (the FreeBSD CI used to panic here).
        #[cfg(any(windows, target_os = "linux"))]
        {
            let free = super::available_memory().expect("free memory");
            assert!(free > 64 * 1024 * 1024, "{free}");
        }
        assert_eq!(super::estimated_memory("a.IFC", 100), 400);
        assert_eq!(super::estimated_memory("a.bimc", 100), 200);
        assert_eq!(super::estimated_memory("a.dwg", 100), 600);
    }
}

/// A path stored inside a .bimd (`models/0.bimc`, `textures/wall.png`): relative, with no `..` and no drive /
/// UNC prefix, so unpacking it can never write outside the extraction folder.
fn packed_rel(p: &str) -> Result<std::path::PathBuf, String> {
    use std::path::{Component, Path};
    let mut out = std::path::PathBuf::new();
    for c in Path::new(p).components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return Err(format!("invalid path in the .bimd file: {p}")),
        }
    }
    if out.as_os_str().is_empty() {
        return Err(format!("invalid path in the .bimd file: {p}"));
    }
    Ok(out)
}

#[cfg(test)]
mod bimd_path_tests {
    #[test]
    fn packed_paths_stay_inside_the_folder() {
        assert_eq!(super::packed_rel("models/0.bimc").unwrap(), std::path::Path::new("models/0.bimc"));
        assert!(super::packed_rel("../evil.bimc").is_err());
        assert!(super::packed_rel("models/../../evil.bimc").is_err());
        assert!(super::packed_rel("/etc/passwd").is_err());
        #[cfg(windows)]
        {
            assert!(super::packed_rel("C:\\Windows\\Temp\\evil.bimc").is_err());
            assert!(super::packed_rel("\\\\server\\share\\evil.bimc").is_err());
        }
    }
}

/// The add-in errors in a piece of addin.log: "2026-11-26 20:24:01 [Revit] Export failed: System.X: message"
/// (followed by the stack trace) -> "Revit add-in: Export failed - message".
pub fn addin_errors(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(open) = line.find(" [") else { continue };
        let Some(close) = line[open..].find("] ").map(|c| open + c) else { continue };
        let app = &line[open + 2..close];
        let msg = &line[close + 2..];
        let Some(f) = msg.find(" failed: ") else { continue };
        let what = &msg[..f];
        let mut err = msg[f + 9..].trim();
        // "System.InvalidOperationException: text" -> "text"
        if let Some(c) = err.find(": ") {
            if err[..c].contains('.') && !err[..c].contains(' ') {
                err = &err[c + 2..];
            }
        }
        out.push(format!("{app} add-in: {what} failed - {err} (details in addin.log)"));
    }
    out
}

#[cfg(test)]
mod addin_log_tests {
    #[test]
    fn errors_are_read_from_the_log() {
        let log = "2026-11-26 20:24:01 [Revit] Export failed: System.InvalidOperationException: The view is not 3D
   at ManageBIM.Revit.X.Run()
2026-11-26 20:25:00 [AutoCAD] BIMCSEND: 12 objects
2026-11-26 20:26:00 [Navisworks] Levels (window) failed: Object reference not set
";
        let e = super::addin_errors(log);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0], "Revit add-in: Export failed - The view is not 3D (details in addin.log)");
        assert!(e[1].starts_with("Navisworks add-in: Levels (window) failed - Object reference"));
    }
}

impl App {
    /// Help: opens the crash log (written by the panic hook) - nothing is sent anywhere.
    pub fn open_crash_log(&mut self) {
        let p = crate::formats::config_root().map(|a| a.join("ManageBIM").join("crash.log"));
        match p {
            Some(p) if p.exists() => crate::formats::open_with_system(&p),
            _ => self.toast("No crash log: ManageBIM has not crashed on this computer"),
        }
    }

    /// Help: a plain-text report (version, system, open models) saved next to the settings and opened,
    /// to attach to a bug report. Local only, no network.
    pub fn save_diagnostics(&mut self) {
        let mut t = format!("ManageBIM {}
OS: {} {}
", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH);
        t += &format!("Models open: {}
", self.loaded_models().count());
        for (_, m) in self.loaded_models() {
            t += &format!("  - {} ({} elements)
", m.name, m.elements.len());
        }
        let Some(p) = crate::formats::config_root().map(|a| a.join("ManageBIM").join("diagnostics.txt")) else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match std::fs::write(&p, t) {
            Ok(()) => crate::formats::open_with_system(&p),
            Err(e) => self.toast(format!("Could not save the diagnostics: {e}")),
        }
    }

    // ------------------------------------------------------------------ Background .bimd (publish / open)
    /// Starts publishing the project to a .bimd file in the background.
    pub fn publish_bimd_bg(&mut self, path: &str) -> bool {
        if let Some(why) = self.cannot_publish() {
            self.error(why);
            return false;
        }
        if self.bimd_jobs.iter().any(|j| j.kind == crate::app::BimdKind::Publish) {
            self.toast("A .bimd publish is already in progress.");
            return false;
        }
        // Snapshot the data needed for background publish (cheap Arc clones)
        let models_snapshot: Vec<Option<std::sync::Arc<model::Model>>> = self.models.clone();
        let base_models_snapshot: Vec<Option<std::sync::Arc<model::Model>>> = self.base_models.clone();
        let pf_json = match serde_json::to_string(&self.project_file()) {
            Ok(s) => s,
            Err(e) => {
                self.error(format!("Cannot prepare the project for publish: {e}"));
                return false;
            }
        };
        self.publishing_updates = self.applied_updates.clone();
        let origin = self.origin_f64();
        let (tx, rx) = std::sync::mpsc::channel();
        let path = path.to_string();
        // clone path for the thread, keep the original for the job
        let path_for_job = path.clone();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_t = cancel.clone();
        // clone the sender for the inner progress closure
        let txp = tx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let prog = move |f: f32, s: &str| {
                    if cancel_t.load(std::sync::atomic::Ordering::Relaxed) {
                        std::panic::resume_unwind(Box::new("CANCELLED"));
                    }
                    let _ = txp.send(crate::app::BimdMsg::Progress(f, s.to_string()));
                };
                // Call the background publish with progress, passing snapshots
                Self::publish_bimd_with_progress(
                    &path,
                    &prog,
                    pf_json,
                    models_snapshot,
                    base_models_snapshot,
                    origin,
                )
            }));
            let _ = tx.send(crate::app::BimdMsg::Done(r.unwrap_or_else(|e| Err(format!("Internal error: {:?}", e)))));
        });
        self.bimd_jobs.push(crate::app::BimdJob {
            kind: crate::app::BimdKind::Publish,
            stamp: None,
            path: path_for_job,
            progress: 0.0,
            stage: "Starting".into(),
            current: true,
            rx,
            cancel,
        });
        true
    }

    /// Starts opening a .bimd file in the background.
    pub fn open_bimd_bg(&mut self, path: &str) {
        if self.bimd_jobs.iter().any(|j| j.kind == crate::app::BimdKind::Open) {
            self.toast("A .bimd open is already in progress.");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let path = path.to_string();
        let path_for_job = path.clone();
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_t = cancel.clone();
        // clone the sender for the inner progress closure
        let txp = tx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let prog = move |f: f32, s: &str| {
                    if cancel_t.load(std::sync::atomic::Ordering::Relaxed) {
                        std::panic::resume_unwind(Box::new("CANCELLED"));
                    }
                    let _ = txp.send(crate::app::BimdMsg::Progress(f, s.to_string()));
                };
                Self::open_bimd_with_progress(&path, &prog)
            }));
            let _ = tx.send(crate::app::BimdMsg::Done(r.unwrap_or_else(|e| Err(format!("Internal error: {:?}", e)))));
        });
        self.bimd_jobs.push(crate::app::BimdJob {
            kind: crate::app::BimdKind::Open,
            stamp: file_mtime(&path_for_job),
            path: path_for_job,
            progress: 0.0,
            stage: "Starting".into(),
            current: true,
            rx,
            cancel,
        });
    }

    /// Polls background .bimd jobs (call from the main loop).
    pub fn poll_bimd_jobs(&mut self) {
        let mut done = Vec::new();
        for (i, j) in self.bimd_jobs.iter_mut().enumerate() {
            loop {
                match j.rx.try_recv() {
                    _ if j.cancel.load(std::sync::atomic::Ordering::Relaxed) => {
                        done.push((i, Err("Cancelled".into())));
                        break;
                    }
                    Ok(crate::app::BimdMsg::Progress(f, s)) => {
                        j.progress = f;
                        j.stage = s;
                    }
                    Ok(crate::app::BimdMsg::Done(r)) => {
                        done.push((i, r));
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        done.push((i, Err("Internal error: the .bimd thread stopped unexpectedly.".into())));
                        break;
                    }
                }
            }
        }
        for (i, r) in done.into_iter().rev() {
            let job = self.bimd_jobs.remove(i);
            match r {
                Ok(msg) => {
                    if job.kind == crate::app::BimdKind::Publish {
                        self.bimd_publish_done(&job, msg);
                    } else if job.current {
                        // Open: msg is the path to the unpacked project.bimr
                        self.bimd_opened(&job.path, &msg, job.stamp);
                    }
                }
                Err(e) => self.error(e),
            }
        }
    }

    fn bimd_publish_done(&mut self, job: &crate::app::BimdJob, msg: String) {
        if job.current {
            self.bimd_published(&job.path);
        } else {
            self.settings.add_recent(&with_ext(&job.path, "bimd"));
        }
        self.toast(msg);
    }

    /// Before the window closes: waits for a publish still running, otherwise the process would end with the file
    /// not written. False when it failed - the window should then stay open.
    pub fn wait_bimd_publish(&mut self) -> bool {
        let mut ok = true;
        while let Some(i) = self.bimd_jobs.iter().position(|j| j.kind == crate::app::BimdKind::Publish) {
            let job = self.bimd_jobs.remove(i);
            let r = loop {
                match job.rx.recv() {
                    Ok(crate::app::BimdMsg::Progress(..)) => {}
                    Ok(crate::app::BimdMsg::Done(r)) => break r,
                    Err(_) => break Err("Internal error: the .bimd thread stopped unexpectedly.".into()),
                }
            };
            match r {
                Ok(msg) => self.bimd_publish_done(&job, msg),
                Err(e) => {
                    self.error(e);
                    ok = false;
                }
            }
        }
        ok
    }

    /// Writes the .bimd file (ZIP): project.bimr + each model as .bimc (point clouds and drawings with the original
    /// file). It opens on any PC, without the source files. Takes snapshots (the ProjectFile as JSON, the models, the
    /// origin), so it can run on its own thread.
    fn publish_bimd_with_progress(
        path: &str,
        progress: &dyn Fn(f32, &str),
        pf_json: String,
        models: Vec<Option<std::sync::Arc<model::Model>>>,
        base_models: Vec<Option<std::sync::Arc<model::Model>>>,
        origin: DVec3,
    ) -> Result<String, String> {
        let path = with_ext(path, "bimd");
        // its own names: a cancelled publish may still be running
        static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let run = format!("{}_{}", std::process::id(), RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let tmp = TempFolder(std::env::temp_dir().join(format!("mb_publish_{run}")));
        let tmp = &tmp.0;
        let _ = std::fs::remove_dir_all(tmp);
        std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
        // written next to the target as it is built: only one model at a time is in memory
        let part = PartFile(format!("{path}.{run}.part"));
        let file = std::fs::File::create(&part.0).map_err(|e| format!("Cannot write {path}: {e}"))?;
        let mut zip = crate::zip::Writer::new(std::io::BufWriter::new(file));
        let mut pf: ProjectFile = serde_json::from_str(&pf_json).map_err(|e| e.to_string())?;
        pf.models_rel = Vec::new();
        let mut total: u64 = 0;
        let mut n = 0;
        let model_count = models.len();
        for (slot, m) in models.iter().enumerate() {
            progress(0.1 + 0.7 * (slot as f32 / model_count.max(1) as f32), &format!("Packing model {} of {}", slot + 1, model_count));
            let Some(m) = m.clone() else {
                if let Some(p) = pf.models.get_mut(slot) {
                    p.clear();
                }
                continue;
            };
            // the virtual model of the coordination objects: rebuilt from the project, not packed
            if m.path == COORD_PATH {
                continue;
            }
            let stem: String = std::path::Path::new(&m.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| format!("model{slot}")).chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            // a drawing keeps its lines and texts only in its own file: the original DWG / DXF goes in, like a cloud
            // (without that file the publish stops: a .bimd without its lines would look complete)
            let is_drawing = m.lines.is_some();
            let (name, data) = if m.cloud.is_some() || is_drawing {
                // point cloud / drawing: the original file (E57 / LAS, DWG / DXF)
                let ext = std::path::Path::new(&m.path).extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "e57".into());
                (format!("models/{slot}_{stem}.{ext}"), std::fs::read(&m.path).map_err(|e| format!("{}: {e}", m.name))?)
            } else {
                // the original geometry (without the model transform - that stays in the project)
                let base = base_models.get(slot).cloned().flatten().unwrap_or_else(|| m.clone());
                let raw = crate::bimc::from_model(&base, origin);
                let f = tmp.join(format!("{slot}.bimc"));
                crate::bimc::write(&raw, &f.to_string_lossy()).map_err(|e| format!("{}: {e}", m.name))?;
                (format!("models/{slot}_{stem}.bimc"), std::fs::read(&f).map_err(|e| e.to_string())?)
            };
            total += data.len() as u64;
            if total > 3_900_000_000 {
                return Err("The models are larger than 4 GB together - .bimd cannot hold them (save a .bimr project instead).".into());
            }
            zip.add(&name, &data);
            if let Some(p) = pf.models.get_mut(slot) {
                *p = name;
            }
            n += 1;
        }
        // everything the project reads from other files goes into the package: the 2D drawings (overlay) and the textures
        // of the materials used - on another PC the original path does not exist
        let mut embedded: HashMap<String, String> = HashMap::new();
        let mut not_packed = BTreeSet::new();
        let mut embed = |zip: &mut crate::zip::Writer<std::io::BufWriter<std::fs::File>>, total: &mut u64, dir: &str, src: &str| -> Option<String> {
            if src.trim().is_empty() {
                return None;
            }
            if let Some(n) = embedded.get(src) {
                return Some(n.clone());
            }
            let Ok(data) = std::fs::read(src) else {
                not_packed.insert(crate::file_name(src));
                return None;
            };
            *total += data.len() as u64;
            let fname: String = crate::file_name(src).chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
            let name = format!("{dir}/{}_{fname}", embedded.len());
            zip.add(&name, &data);
            embedded.insert(src.to_string(), name.clone());
            Some(name)
        };
        for ov in pf.overlays.iter_mut() {
            if let Some(n) = embed(&mut zip, &mut total, "overlays", &ov.path) {
                ov.path = n;
            }
        }
        let used: std::collections::HashSet<String> = pf.mat_assign.iter().map(|a| a.material.clone()).collect();
        for m in pf.materials.iter_mut().filter(|m| used.contains(&m.name)) {
            for f in [&mut m.texture, &mut m.normal_map, &mut m.roughness_map, &mut m.metallic_map, &mut m.ao_map, &mut m.height_map] {
                if let Some(n) = embed(&mut zip, &mut total, "textures", f) {
                    *f = n;
                }
            }
        }
        if total > 3_900_000_000 {
            return Err("The project is larger than 4 GB with its models and drawings - .bimd cannot hold it (save a .bimr project instead).".into());
        }
        progress(0.9, "Finalizing package");
        let warn = if not_packed.is_empty() { String::new() } else { format!(" - not found, so not in the file: {}", not_packed.into_iter().collect::<Vec<_>>().join(", ")) };
        let json = serde_json::to_string_pretty(&pf).map_err(|e| e.to_string())?;
        zip.add("project.bimr", json.as_bytes());
        let (file, size) = zip.finish_into().map_err(|e| format!("Cannot write {path}: {e}"))?;
        // on the disk before it takes the place of the old one: a power cut must not leave an empty file
        file.get_ref().sync_all().map_err(|e| format!("Cannot write {path}: {e}"))?;
        drop(file);
        let backup = bimd_backup(&path).ok_or("Not saved: the application data folder was not found.")?;
        replace_keeping_backup(part.0.as_ref(), path.as_ref(), &backup)?;
        if let Some(dir) = backup.parent() {
            prune_backups(dir);
        }
        Ok(format!("Published {} ({n} models, {:.1} MB){warn}", crate::file_name(&path), size as f64 / 1e6))
    }

    /// Unpacks a .bimd into %LOCALAPPDATA%\ManageBIM\Published\<name> and returns the project.bimr in it.
    fn open_bimd_with_progress(path: &str, progress: &dyn Fn(f32, &str)) -> Result<String, String> {
        progress(0.1, "Reading .bimd archive");
        let zip = crate::zip::Archive::open(path).map_err(|e| if e.starts_with("Cannot read") { e } else { format!("{} is not a valid .bimd file.", crate::file_name(path)) })?;
        let stamp = {
            // two files with the same name never share a folder
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::path::absolute(path).unwrap_or_else(|_| path.into()).hash(&mut h);
            std::fs::metadata(path).map(|m| (m.len(), m.modified().ok())).ok().hash(&mut h);
            format!("{:016x}", h.finish())
        };
        let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "project".into());
        let root = published_dir().ok_or("LOCALAPPDATA not set")?;
        let dir = root.join(format!("{stem}-{stamp}"));
        let new = !dir.exists();
        std::fs::create_dir_all(dir.join("models")).map_err(|e| e.to_string())?;
        // the mark of a folder only the .bimd uses, with the date of its last use (see `prune_published`); it is not
        // put back on a folder that a saved .bimr reads its models from (`keep_published`)
        let mark = dir.join(PUBLISHED_MARK);
        if new || mark.is_file() {
            let _ = std::fs::write(&mark, "");
        }
        prune_published(&root);
        let txt = zip.text("project.bimr").ok_or("project.bimr missing in the .bimd file")?;
        let mut pf: ProjectFile = serde_json::from_str(&txt).map_err(|e| format!("Invalid project in the .bimd file: {e}"))?;
        // the coordination objects are not packed: their model is rebuilt from the project
        let packed = |m: &String| !m.is_empty() && m != COORD_PATH;
        let model_count = pf.models.iter().filter(|m| packed(m)).count();
        let mut idx = 0;
        for m in pf.models.iter_mut().filter(|m| packed(m)) {
            idx += 1;
            progress(0.2 + 0.5 * (idx as f32 / model_count.max(1) as f32), &format!("Unpacking model {} of {}", idx, model_count));
            let out = dir.join(packed_rel(m)?);
            // unpacked only once (the same .bimd = the same folder)
            if !out.is_file() {
                let data = zip.read(m).ok_or_else(|| format!("{m} missing in the .bimd file"))?;
                crate::formats::write_atomic(&out, &data, false).map_err(|e| e.to_string())?;
            }
            *m = out.to_string_lossy().to_string();
        }
        // the packed 2D drawings and textures: unpacked next to the models, paths rebuilt
        let extract = |p: &mut String| -> Result<(), String> {
            if !(p.starts_with("overlays/") || p.starts_with("textures/")) {
                return Ok(());
            }
            let out = dir.join(packed_rel(p)?);
            if !out.is_file() {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let data = zip.read(p).ok_or_else(|| format!("{p} missing in the .bimd file"))?;
                crate::formats::write_atomic(&out, &data, false).map_err(|e| e.to_string())?;
            }
            *p = out.to_string_lossy().to_string();
            Ok(())
        };
        for ov in pf.overlays.iter_mut() {
            extract(&mut ov.path)?;
        }
        for m in pf.materials.iter_mut() {
            for f in [&mut m.texture, &mut m.normal_map, &mut m.roughness_map, &mut m.metallic_map, &mut m.ao_map, &mut m.height_map] {
                extract(f)?;
            }
        }
        progress(0.8, "Loading project");
        let bimr = dir.join("project.bimr");
        std::fs::write(&bimr, serde_json::to_string_pretty(&pf).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(bimr.to_string_lossy().to_string())
    }
}

const STILL_LOADING: &str = "The models are still loading - save when they have finished.";

/// The half-written archive: removed unless it was renamed to the real file.
struct PartFile(String);

impl Drop for PartFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The folder of a publish: removed on every way out.
struct TempFolder(std::path::PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const PUBLISHED_MARK: &str = "unpacked.mark";

/// Deletes the unpacked .bimd folders not opened for 30 days. Only those with the mark: the .bimd still holds
/// everything that is in them.
fn prune_published(root: &std::path::Path) {
    for dir in std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()) {
        let age = std::fs::metadata(dir.join(PUBLISHED_MARK)).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a.as_secs() > 30 * 86_400) {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// A project saved as .bimr reads its models from the unpacked folders: these are never deleted.
fn keep_published(models: &[String]) {
    let Some(root) = published_dir() else { return };
    for m in models {
        if let Some(first) = std::path::Path::new(m).strip_prefix(&root).ok().and_then(|r| r.components().next()) {
            let _ = std::fs::remove_file(root.join(first).join(PUBLISHED_MARK));
        }
    }
}
