//! The MCP server tools, run on the interface thread (they have access to `App`).

use super::*;
use serde_json::{json, Value};

const MAX_PROPS_ELEMS: usize = 50;

impl App {
    /// Starts / stops the server according to the settings and answers the incoming requests (called every frame).
    pub fn mcp_step(&mut self, ctx: &eframe::egui::Context) {
        let want = self.settings.mcp.enabled;
        if want && self.mcp.server.is_none() && self.mcp.status.is_empty() {
            self.mcp_start(ctx);
        } else if !want && self.mcp.server.is_some() {
            self.mcp.server = None;
            self.mcp.status.clear();
        }
        let mut calls = Vec::new();
        if let Some(s) = &self.mcp.server {
            while let Ok(c) = s.rx.try_recv() {
                calls.push(c);
            }
        }
        for c in calls {
            // the view image: the answer is sent from render_step, when the captured frame is ready
            if c.tool == "capture_view" {
                match self.mcp_capture_start(&c.args) {
                    Ok(()) => {
                        self.mcp.capture = Some(c.reply);
                        ctx.request_repaint();
                    }
                    Err(e) => {
                        let _ = c.reply.send(Err(e));
                    }
                }
                continue;
            }
            let r = if crate::mcp::is_edit(&c.tool) && !self.settings.mcp.allow_edit {
                Err("Changes from AI assistants are turned off in ManageBIM (Collaborate › AI connection › Allow changes).".to_string())
            } else if self.review.active && crate::review::allowed_action(&c.tool) && !matches!(c.tool.as_str(), "zoom_to" | "focus_clash" | "select_elements") {
                // a guided review is running: every change goes through a proposal the user approves
                Err(format!("A guided review is running: propose this change with propose_step (action {{\"tool\": \"{}\", \"args\": ...}}) and wait for the approval (get_step_status).", c.tool))
            } else {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.mcp_tool(&c.tool, &c.args))).unwrap_or_else(|_| Err("internal error".into()))
            };
            let _ = c.reply.send(r);
        }
    }

    pub fn mcp_start(&mut self, ctx: &eframe::egui::Context) {
        if self.settings.mcp.token.is_empty() {
            self.settings.mcp.token = crate::mcp::new_token();
            self.settings.save();
        }
        let c = ctx.clone();
        match crate::mcp::start(self.settings.mcp.port, &self.settings.mcp.token, move || c.request_repaint()) {
            Ok(s) => {
                self.mcp.server = Some(s);
                self.mcp.status.clear();
            }
            Err(e) => {
                // we do not retry every frame: the user changes the port or presses Restart
                self.mcp.status = e;
            }
        }
    }

    pub fn mcp_restart(&mut self, ctx: &eframe::egui::Context) {
        self.mcp.server = None;
        self.mcp.status.clear();
        if self.settings.mcp.enabled {
            self.mcp_start(ctx);
        }
    }

    fn mcp_ids(&self, args: &Value) -> Result<Vec<ElemId>, String> {
        match args.get("ids").and_then(|v| v.as_array()) {
            Some(a) if !a.is_empty() => {
                let mut out = Vec::new();
                for v in a {
                    let s = v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string());
                    let id = parse_id(&s).ok_or_else(|| format!("bad id {s:?} (expected \"model:element\")"))?;
                    if self.elem(id).is_none() {
                        return Err(format!("no element {s}"));
                    }
                    out.push(id);
                }
                Ok(out)
            }
            _ => Ok(self.selected.iter().copied().collect()),
        }
    }

    fn mcp_elem_brief(&self, id: ElemId) -> Value {
        match self.elem(id) {
            Some((_, e)) => json!({ "id": fmt_id(id), "name": e.name, "category": e.ifc_type, "level": e.storey, "guid": e.guid }),
            None => json!({ "id": fmt_id(id) }),
        }
    }

    pub fn mcp_tool(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        match tool {
            "get_model_info" => {
                let mut models = Vec::new();
                for (mi, m) in self.loaded_models() {
                    let mut cats: std::collections::BTreeMap<&str, usize> = Default::default();
                    let mut levels: std::collections::BTreeSet<&str> = Default::default();
                    for e in &m.elements {
                        *cats.entry(e.ifc_type.as_str()).or_default() += 1;
                        if !e.storey.is_empty() {
                            levels.insert(e.storey.as_str());
                        }
                    }
                    let size = m.aabb.max - m.aabb.min;
                    models.push(json!({
                        "model": mi,
                        "name": m.name,
                        "file": m.path,
                        "elements": m.elements.len(),
                        "triangles": m.pos.len() / 3,
                        "points": m.cloud.as_ref().map(|c| c.pos.len()).unwrap_or(0),
                        "size_m": [r3(size.x), r3(size.y), r3(size.z)],
                        "levels": levels,
                        "categories": cats,
                    }));
                }
                Ok(json!({
                    "app": format!("ManageBIM {}", env!("CARGO_PKG_VERSION")),
                    "models": models,
                    "selected": self.selected.len(),
                    "hidden": self.hidden.len(),
                    "clash_tests": self.clash.tests.len(),
                    "units": "metres",
                }))
            }
            "find_elements" => {
                let low = |k: &str| s(k).to_lowercase();
                let (text, cat, lvl, prop, val) = (low("text"), low("category"), low("level"), low("property"), low("value"));
                let vis_only = args.get("visible_only").and_then(|v| v.as_bool()).unwrap_or(false);
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100).clamp(1, 5000) as usize;
                let mut found = Vec::new();
                let mut total = 0usize;
                for (mi, m) in self.loaded_models() {
                    for (ei, e) in m.elements.iter().enumerate() {
                        let id = ElemId { m: mi as u32, e: ei as u32 };
                        if vis_only && !self.is_visible(id) {
                            continue;
                        }
                        if !cat.is_empty() && !e.ifc_type.to_lowercase().contains(&cat) {
                            continue;
                        }
                        if !lvl.is_empty() && !e.storey.to_lowercase().contains(&lvl) {
                            continue;
                        }
                        if !prop.is_empty() {
                            let hit = e.props.iter().any(|p| {
                                let n = p.name.to_lowercase();
                                let gn = format!("{}|{}", p.group.to_lowercase(), n);
                                (n == prop || gn == prop) && (val.is_empty() || p.value.to_lowercase().contains(&val))
                            });
                            if !hit {
                                continue;
                            }
                        } else if !val.is_empty() && !e.props.iter().any(|p| p.value.to_lowercase().contains(&val)) {
                            continue;
                        }
                        if !text.is_empty() {
                            let hit = e.name.to_lowercase().contains(&text)
                                || e.ifc_type.to_lowercase().contains(&text)
                                || e.storey.to_lowercase().contains(&text)
                                || e.guid.to_lowercase() == text
                                || e.props.iter().any(|p| p.value.to_lowercase().contains(&text));
                            if !hit {
                                continue;
                            }
                        }
                        total += 1;
                        if found.len() < limit {
                            found.push(id);
                        }
                    }
                }
                let items: Vec<Value> = found.iter().map(|i| self.mcp_elem_brief(*i)).collect();
                Ok(json!({ "total": total, "returned": items.len(), "elements": items }))
            }
            "get_properties" => {
                let ids = self.mcp_ids(args)?;
                if ids.is_empty() {
                    return Err("nothing selected - pass ids".into());
                }
                let mut out = Vec::new();
                for id in ids.iter().take(MAX_PROPS_ELEMS) {
                    let Some((m, e)) = self.elem(*id) else { continue };
                    let mut groups: std::collections::BTreeMap<&str, serde_json::Map<String, Value>> = Default::default();
                    for p in &e.props {
                        groups.entry(if p.group.is_empty() { "General" } else { &*p.group }).or_default().insert(p.name.to_string(), Value::String(p.value.to_string()));
                    }
                    let size = e.aabb.max - e.aabb.min;
                    out.push(json!({
                        "id": fmt_id(*id),
                        "model": m.name,
                        "name": e.name,
                        "category": e.ifc_type,
                        "level": e.storey,
                        "guid": e.guid,
                        "bbox_size_m": [r3(size.x), r3(size.y), r3(size.z)],
                        "properties": groups,
                    }));
                }
                Ok(json!({ "count": ids.len(), "returned": out.len(), "elements": out }))
            }
            "get_selection" => {
                let items: Vec<Value> = self.selected.iter().take(500).map(|i| self.mcp_elem_brief(*i)).collect();
                Ok(json!({ "count": self.selected.len(), "elements": items }))
            }
            "select_elements" => {
                let ids = self.mcp_ids(args)?;
                if args.get("ids").and_then(|v| v.as_array()).map(|a| a.is_empty()).unwrap_or(true) {
                    self.apply(Action::Select(Vec::new(), false));
                    return Ok(json!("Selection cleared."));
                }
                let n = ids.len();
                self.apply(Action::Select(ids.clone(), false));
                if args.get("zoom").and_then(|v| v.as_bool()).unwrap_or(false) {
                    self.apply(Action::Focus(ids));
                }
                Ok(json!(format!("Selected {n} element(s).")))
            }
            "set_visibility" => {
                let action = s("action");
                let ids = if action == "show_all" { Vec::new() } else { self.mcp_ids(args)? };
                if action != "show_all" && ids.is_empty() {
                    return Err("no elements (pass ids or select something)".into());
                }
                let n = ids.len();
                match action.as_str() {
                    "hide" => self.apply(Action::Hide(ids)),
                    "show" => self.apply(Action::Show(ids)),
                    "isolate" => self.apply(Action::Isolate(ids)),
                    "show_all" => self.apply(Action::ShowAll),
                    a => return Err(format!("unknown action {a:?} (hide, show, isolate, show_all)")),
                }
                Ok(json!(format!("{action}: {n} element(s); hidden now: {}", self.hidden.len())))
            }
            "get_render_status" => {
                let r = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
                let s = r.gpu_live.status;
                Ok(json!({
                    "ray_trace": self.rt.on,
                    "samples": s.samples,
                    "max_samples": s.max,
                    "width": s.w,
                    "height": s.h,
                    "denoising": s.denoising,
                    "denoised": s.denoised,
                    "light_bounces": self.settings.light_bounces,
                    "denoise_enabled": self.settings.render_denoise,
                    "building_scene": self.rt.pending.is_some(),
                    "gpu_error": r.gpu_live.error.clone(),
                }))
            }
            "get_performance" => {
                let r = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
                Ok(json!({
                    "fps": (self.fps * 10.0).round() / 10.0,
                    "moving": self.lod_moving(),
                    "lod_px": self.lod_px,
                    "full_detail": self.settings.no_lod,
                    "cloud_density": self.cloud.density,
                    "draw": self.perf,
                    "loads": self.loads.iter().map(|l| json!({
                        "slot": l.slot,
                        "model": crate::file_name(&l.path),
                        "progress": (l.progress * 1000.0).round() / 1000.0,
                        "stage": l.stage,
                    })).collect::<Vec<_>>(),
                    "gpu_error": r.error.clone(),
                }))
            }
            "set_performance" => {
                if let Some(on) = args.get("full_detail").and_then(|v| v.as_bool()) {
                    self.settings.no_lod = on;
                    self.settings.save();
                }
                if let Some(v) = args.get("lod_px").and_then(|v| v.as_f64()) {
                    self.lod_px = (v as f32).clamp(0.5, 48.0);
                }
                if let Some(v) = args.get("cloud_density").and_then(|v| v.as_f64()) {
                    self.cloud.density = (v as f32).clamp(0.01, 1.0);
                }
                Ok(json!({
                    "full_detail": self.settings.no_lod,
                    "lod_px": self.lod_px,
                    "cloud_density": self.cloud.density,
                }))
            }
            "run_check" => {
                let mode = args.get("mode").and_then(|v| v.as_str()).unwrap_or("quick");
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).clamp(1, 500) as usize;
                let mut out = json!({});
                if mode != "rules" {
                    self.run_quick_checks();
                    let checks: Vec<Value> = self.quick_checks.iter().map(|c| json!({
                        "name": c.name,
                        "about": c.about,
                        "checked": c.result.checked,
                        "failed": c.result.failed.len(),
                        "failures": c.result.failed.iter().take(limit).map(|(id, why)| json!({
                            "id": fmt_id(*id),
                            "element": self.elem(*id).map(|(_, e)| e.name.clone()).unwrap_or_default(),
                            "reason": why,
                        })).collect::<Vec<_>>(),
                    })).collect();
                    out["quick"] = json!(checks);
                }
                if mode != "quick" {
                    if self.check_rules.is_empty() {
                        out["rules_error"] = json!("No rules loaded - import an IDS file or load the starter rules first.");
                    } else {
                        self.run_check();
                        let rules: Vec<Value> = self.check_results.as_ref().map(|res| res.iter().enumerate().map(|(i, r)| json!({
                            "rule": self.check_rules.get(i).map(|x| x.name.clone()).unwrap_or_default(),
                            "checked": r.checked,
                            "failed": r.failed.len(),
                            "specification": r.note,
                            "ifc_version": r.version_note,
                            "failures": r.failed.iter().take(limit).map(|(id, why)| json!({
                                "id": fmt_id(*id),
                                "element": self.elem(*id).map(|(_, e)| e.name.clone()).unwrap_or_default(),
                                "reason": why,
                            })).collect::<Vec<_>>(),
                        })).collect()).unwrap_or_default();
                        out["rules"] = json!(rules);
                    }
                }
                Ok(out)
            }
            "get_log" => {
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(100).clamp(1, 1000) as usize;
                let start = self.log.len().saturating_sub(limit);
                let toasts: Vec<Value> = self.toasts.iter().rev().take(20).map(|(m, t, err)| json!({
                    "message": m,
                    "age_s": (t.elapsed().as_secs_f32() * 10.0).round() / 10.0,
                    "error": err,
                })).collect();
                let r = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
                Ok(json!({
                    "log": &self.log[start..],
                    "toasts": toasts,
                    "mcp_status": self.mcp.status,
                    "gpu_error": r.error.clone(),
                }))
            }
            "load_price_catalog" => {
                let path = args.get("path").and_then(|v| v.as_str()).ok_or("path is required")?;
                let c = crate::cost::PriceCatalog::load(path)?;
                let (n, name) = (c.items.len(), c.name.clone());
                let warn = c.warning();
                self.cost.catalog = Some(c);
                self.qto_update();
                if let Some(r) = &self.qto_result {
                    self.cost.column = crate::cost::default_column(r);
                }
                self.toast(format!("Price catalog loaded: {name} ({n} items)"));
                Ok(json!({ "catalog": name, "items": n, "column": self.cost.column, "warning": warn }))
            }
            "get_cost" => {
                if self.cost.catalog.is_none() {
                    return Err("No price catalog loaded - use load_price_catalog with an Excel / CSV file.".into());
                }
                self.qto_update();
                if let Some(c) = args.get("column").and_then(|v| v.as_u64()) {
                    self.cost.column = c as usize;
                }
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(200).clamp(1, 2000) as usize;
                let Some(p) = self.cost_update() else { return Err("No quantities - load a model first.".into()) };
                let r2 = |v: f64| (v * 100.0).round() / 100.0;
                Ok(json!({
                    "catalog": p.catalog,
                    "currency": p.currency,
                    "column": p.column,
                    "amount_total": r2(p.amount_total),
                    "budget_total": r2(p.budget_total),
                    "variance_total": r2(p.variance_total),
                    "matched": p.matched,
                    "unmatched": p.unmatched,
                    "missing_quantity": p.missing_quantity,
                    "unit_mismatch": p.unit_mismatch,
                    "rows": p.rows.iter().take(limit).map(|r| json!({
                        "group": r.keys.join(" / "),
                        "code": r.code,
                        "description": r.description,
                        "quantity": r.quantity.map(r2),
                        "unit": r.unit,
                        "price": r.price.map(r2),
                        "amount": r.amount.map(r2),
                        "budget": r.budget.map(r2),
                        "variance": r.variance.map(r2),
                        "matched": r.matched,
                        "unit_mismatch": r.unit_mismatch,
                    })).collect::<Vec<_>>(),
                    "truncated": p.rows.len() > limit,
                }))
            }
            "export_cost" => {
                let path = args.get("path").and_then(|v| v.as_str()).ok_or("path is required")?;
                let fmt = args.get("format").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| if path.to_lowercase().ends_with(".csv") { "csv".into() } else { "xlsx".into() });
                let Some(p) = self.cost_update() else { return Err("Load a price catalog first.".into()) };
                let title = self.project_path.as_deref().map(crate::file_name).unwrap_or_else(|| "ManageBIM".into());
                let (p2, bytes) = if fmt == "csv" {
                    (with_ext(path, "csv"), p.to_csv().into_bytes())
                } else {
                    (with_ext(path, "xlsx"), p.to_xlsx(&title))
                };
                std::fs::write(&p2, bytes).map_err(|e| format!("Cannot write {p2}: {e}"))?;
                Ok(json!({ "path": p2, "rows": p.rows.len(), "amount_total": p.amount_total, "budget_total": p.budget_total }))
            }
            "render_settings" => {
                let num = |k: &str| args.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
                if let Some(on) = args.get("ray_trace").and_then(|v| v.as_bool()) {
                    if on != self.rt.on {
                        if on && self.loaded_models().next().is_none() {
                            return Err("Open a model first - ray tracing needs geometry.".into());
                        }
                        self.toggle_raytrace();
                    }
                }
                if let Some(b) = args.get("light_bounces").and_then(|v| v.as_u64()) {
                    self.settings.light_bounces = (b as u32).clamp(1, crate::pathtrace::MAX_BOUNCES);
                    crate::pathtrace::set_light_bounces(self.settings.light_bounces);
                    self.settings.save();
                }
                if let Some(v) = num("brightness") {
                    self.render.exposure = v.clamp(0.1, crate::anim::MAX_BRIGHTNESS);
                }
                if let Some(v) = num("sun_azimuth") {
                    self.render.sun_az = v.clamp(-180.0, 180.0);
                }
                if let Some(v) = num("sun_elevation") {
                    self.render.sun_el = v.clamp(1.0, 90.0);
                }
                if let Some(v) = num("sun_power") {
                    self.render.sun_power = v.clamp(0.0, 3.0);
                }
                Ok(json!({
                    "ray_trace": self.rt.on,
                    "light_bounces": self.settings.light_bounces,
                    "brightness": self.render.exposure,
                    "sun_azimuth": self.render.sun_az,
                    "sun_elevation": self.render.sun_el,
                    "sun_power": self.render.sun_power,
                }))
            }
            "zoom_to" => {
                let all = args.get("all").and_then(|v| v.as_bool()).unwrap_or(false);
                let ids = if all { Vec::new() } else { self.mcp_ids(args)? };
                self.apply(Action::Focus(ids));
                Ok(json!("View fitted."))
            }
            "set_property" => {
                let (name, value) = (s("name"), args.get("value").map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default());
                if name.is_empty() {
                    return Err("name is required".into());
                }
                let ids = self.mcp_ids(args)?;
                if ids.is_empty() {
                    return Err("no elements (pass ids or select something)".into());
                }
                let n = self.set_user_param(&ids, &name, &value);
                self.toast(format!("AI assistant: set {name} on {n} element(s)."));
                Ok(json!(format!("Set {name} = {value:?} on {n} element(s).")))
            }
            "list_clash_tests" => {
                let tests: Vec<Value> = self.clash.tests.iter().enumerate().map(|(i, t)| self.mcp_clash_summary(i, t, 0)).collect();
                Ok(json!({ "tests": tests }))
            }
            "run_clash_test" => {
                let key = args.get("test").map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default();
                let idx = key
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < self.clash.tests.len())
                    .or_else(|| self.clash.tests.iter().position(|t| t.name.eq_ignore_ascii_case(key.trim())))
                    .ok_or_else(|| format!("no clash test {key:?}; use list_clash_tests"))?;
                if self.clash.job.is_some() {
                    return Err("a clash test is already running in ManageBIM".into());
                }
                self.run_clash_blocking(idx);
                self.cur_test = idx;
                self.colors_dirty = true;
                let max = args.get("max_results").and_then(|v| v.as_u64()).unwrap_or(25).min(500) as usize;
                Ok(self.mcp_clash_summary(idx, &self.clash.tests[idx], max))
            }
            "get_clash_results" => {
                let ti = self.mcp_test_idx(args)?;
                let t = &self.clash.tests[ti];
                let st = s("status").to_lowercase();
                let sev = s("severity").to_lowercase();
                let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(50).clamp(1, 500) as usize;
                let hits: Vec<usize> = (0..t.results.len())
                    .filter(|&i| {
                        let r = &t.results[i];
                        (st.is_empty() || format!("{:?}", r.status).to_lowercase() == st) && (sev.is_empty() || t.severity(r.dist).label().to_lowercase() == sev)
                    })
                    .collect();
                let items: Vec<Value> = hits.iter().skip(offset).take(limit).map(|&i| self.mcp_clash_item(ti, i)).collect();
                Ok(json!({ "test": t.name, "matching": hits.len(), "offset": offset, "returned": items.len(), "results": items }))
            }
            "update_clash_results" => {
                let ti = self.mcp_test_idx(args)?;
                let idx = self.mcp_result_idx(ti, args)?;
                let status = match s("status").to_lowercase().as_str() {
                    "" => None,
                    x => Some(ClashStatus::ALL.into_iter().find(|c| c.label().to_lowercase() == x).ok_or_else(|| format!("unknown status {x:?} (new, active, reviewed, approved, resolved)"))?),
                };
                let assignee = args.get("assignee").and_then(|v| v.as_str()).map(|s| s.trim().to_string());
                let comment = args.get("comment").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                let group = args.get("group").and_then(|v| v.as_str()).map(|s| s.trim().to_string());
                if status.is_none() && assignee.is_none() && comment.is_none() && group.is_none() {
                    return Err("nothing to change: give status, assignee, comment and / or group".into());
                }
                let t = &mut self.clash.tests[ti];
                for &i in &idx {
                    let r = &mut t.results[i];
                    if let Some(st) = status {
                        crate::app::clash_logic::apply_status(r, st);
                    }
                    if let Some(a) = &assignee {
                        r.assigned = a.clone();
                    }
                    if let Some(c) = &comment {
                        // comments are appended (history), as in Navisworks
                        if r.comment.is_empty() {
                            r.comment = c.clone();
                        } else {
                            r.comment = format!("{}\n{c}", r.comment);
                        }
                    }
                    if let Some(g) = &group {
                        r.group = g.clone();
                    }
                }
                self.colors_dirty = true;
                self.toast(format!("AI assistant updated {} clash result(s) in {}.", idx.len(), self.clash.tests[ti].name));
                Ok(json!(format!("Updated {} result(s).", idx.len())))
            }
            "focus_clash" => {
                let ti = self.mcp_test_idx(args)?;
                let idx = self.mcp_result_idx(ti, args)?;
                self.cur_test = ti;
                // Clash panel open = clash display mode (the two elements coloured, the rest dimmed)
                self.open_panel(Panel::Clash);
                self.apply(Action::FocusClashes(ti, idx.clone()));
                Ok(json!(format!("Showing {} clash result(s) - call capture_view to see them.", idx.len())))
            }
            "export_clash_bcf" => {
                let ti = self.mcp_test_idx(args)?;
                let p = s("path");
                if p.is_empty() || !p.to_ascii_lowercase().ends_with(".bcf") && !p.to_ascii_lowercase().ends_with(".bcfzip") {
                    return Err("path must end with .bcf or .bcfzip".into());
                }
                if std::path::Path::new(&p).parent().map(|d| !d.as_os_str().is_empty() && !d.is_dir()).unwrap_or(false) {
                    return Err(format!("folder does not exist for {p}"));
                }
                self.cur_test = ti;
                let errors = self.notes.iter().filter(|n| n.1).count();
                self.export_clash_bcf(&p);
                if self.notes.iter().filter(|n| n.1).count() > errors {
                    return Err(self.notes.last().map(|n| n.2.clone()).unwrap_or_else(|| "export failed".into()));
                }
                Ok(json!(format!("BCF written: {p}")))
            }
            "run_script" => {
                let src = s("source");
                if src.is_empty() {
                    return Err("source is required".into());
                }
                let input = self.script_input();
                let out = crate::scripting::run(&src, &input)?;
                let logs = out.logs.clone();
                let n = out.actions.len();
                // run_source would run the Rhai code a second time (double actions and duplicate logs)
                self.apply_script_result(out, &input);
                Ok(json!({ "log": logs, "actions": n, "selected": self.selected.len() }))
            }
            "propose_step" => {
                // the elements must exist (a proposal about nothing is useless)
                if let Some(a) = args.get("elements").and_then(|v| v.as_array()) {
                    for v in a {
                        let s = v.as_str().unwrap_or("");
                        if parse_id(s).and_then(|id| self.elem(id)).is_none() {
                            return Err(format!("element {s:?} not found (ids \"model:element\" from find_elements)"));
                        }
                    }
                }
                let id = self.review.propose(args)?;
                if self.review.flow.is_empty() {
                    self.review.flow = self.mcp.server.as_ref().and_then(|s| s.client.lock().ok().map(|c| c.clone())).unwrap_or_default();
                }
                self.review_open = true;
                Ok(json!({ "id": id, "status": "pending", "message": "Waiting for the user to approve it in ManageBIM (Assistant review window). Poll get_step_status." }))
            }
            "get_step_status" => self.review.status_json(args.get("id").and_then(|v| v.as_u64()).map(|v| v as u32)),
            "get_model_health" => {
                let want = args.get("model").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let rows = self.health_rows();
                let out: Vec<Value> = rows
                    .iter()
                    .filter(|r| want.is_empty() || r.model.eq_ignore_ascii_case(&want))
                    .map(|r| {
                        let since = crate::health::last_row(&self.health_history, &r.model).map(|b| crate::health::trend_text(&crate::health::trend(r, b)));
                        json!({
                            "model": r.model, "elements": r.elements, "score": r.score, "grade": r.grade(), "since_last_snapshot": since,
                            "checks": r.checks.iter().map(|c| json!({ "check": c.name, "about": c.about, "failing": c.failed, "checked": c.checked, "weight": crate::health::weight(&c.name) })).collect::<Vec<_>>()
                        })
                    })
                    .collect();
                Ok(json!({ "project_score": crate::health::project_score(&rows), "models": out, "method": crate::health::method() }))
            }
            "create_issue" => {
                let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                if title.is_empty() {
                    return Err("create_issue needs a title".into());
                }
                let ids = match args.get("elements").and_then(|v| v.as_array()) {
                    Some(a) if !a.is_empty() => {
                        let mut v = Vec::new();
                        for x in a {
                            let s = x.as_str().unwrap_or("");
                            v.push(parse_id(s).filter(|id| self.elem(*id).is_some()).ok_or_else(|| format!("element {s:?} not found"))?);
                        }
                        v
                    }
                    _ => self.selected.iter().copied().collect(),
                };
                // framed on the elements, at once (the viewpoint keeps the camera of the moment)
                if !ids.is_empty() {
                    self.apply(Action::Select(ids.clone(), false));
                    self.apply(Action::Focus(ids.clone()));
                    if let Some((_, to, _)) = self.cam_anim.take() {
                        self.cam = to;
                    }
                }
                self.save_viewpoint();
                let i = self.viewpoints.len() - 1;
                let v = &mut self.viewpoints[i];
                v.name = title;
                v.comment = args.get("description").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if let Some(p) = args.get("priority").and_then(|v| v.as_str()) {
                    v.issue.priority = p.to_string();
                }
                if let Some(a) = args.get("assigned").and_then(|v| v.as_str()) {
                    v.issue.assigned = a.to_string();
                }
                v.issue.author = format!("{} ({})", crate::markup::user_name(), args.get("source").and_then(|v| v.as_str()).unwrap_or("AI assistant"));
                Ok(json!({ "issue": v.name, "guid": v.issue.guid, "elements": ids.len() }))
            }
            "open_model" => {
                let p = s("path");
                if !std::path::Path::new(&p).is_file() {
                    return Err(format!("file not found: {p}"));
                }
                self.open_path(&p, true);
                Ok(json!(format!("Opening {p} - call get_model_info in a few seconds to see it.")))
            }
            t => Err(format!("unknown tool {t}")),
        }
    }

    fn mcp_clash_summary(&self, i: usize, t: &ClashTest, max: usize) -> Value {
        let mut by_status: std::collections::BTreeMap<String, usize> = Default::default();
        let mut by_sev: std::collections::BTreeMap<&str, usize> = Default::default();
        for r in &t.results {
            *by_status.entry(format!("{:?}", r.status)).or_default() += 1;
            *by_sev.entry(t.severity(r.dist).label()).or_default() += 1;
        }
        let results: Vec<Value> = t
            .results
            .iter()
            .take(max)
            .map(|r| {
                json!({
                    "name": r.name,
                    "a": self.mcp_elem_brief(r.a),
                    "b": self.mcp_elem_brief(r.b),
                    "distance_mm": (r.dist * 1000.0 * 10.0).round() / 10.0,
                    "point": r.point,
                    "status": format!("{:?}", r.status),
                    "severity": t.severity(r.dist).label(),
                    "group": r.group,
                })
            })
            .collect();
        let mut v = json!({
            "index": i,
            "name": t.name,
            "type": format!("{:?}", t.ty),
            "tolerance_mm": t.tol_mm,
            "last_run": t.last_run,
            "results": t.results.len(),
            "by_status": by_status,
            "by_severity": by_sev,
        });
        if max > 0 {
            v["first_results"] = Value::Array(results);
        }
        v
    }
}

pub(super) fn fmt_id(id: ElemId) -> String {
    format!("{}:{}", id.m, id.e)
}

pub(super) fn parse_id(s: &str) -> Option<ElemId> {
    let (a, b) = s.trim().trim_matches('"').split_once(':')?;
    Some(ElemId { m: a.trim().parse().ok()?, e: b.trim().parse().ok()? })
}

/// metres with 3 decimals (mm) - without the f32 noise in JSON
fn r3(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}

impl App {
    /// capture_view: prepares the camera (optional) and asks for a capture at the desired size.
    fn mcp_capture_start(&mut self, args: &Value) -> Result<(), String> {
        if self.mcp.capture.is_some() || self.pending_capture.is_some() || self.render_job.is_some() || self.still_path.is_some() {
            return Err("ManageBIM is busy capturing another image - try again in a moment".into());
        }
        if self.loaded_models().next().is_none() {
            return Err("no model is open".into());
        }
        let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1280).clamp(256, 2048) as u32;
        let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(w as u64 * 9 / 16).clamp(256, 2048) as u32;
        // the view: the requested elements (zoom), the whole model, or what the user sees now
        let ids = match args.get("ids").and_then(|v| v.as_array()) {
            Some(a) if !a.is_empty() => self.mcp_ids(args)?,
            _ => Vec::new(),
        };
        if !ids.is_empty() {
            let bb = self.ids_aabb(&ids);
            if bb.is_valid() {
                self.cam.fit(&bb);
            }
        } else if args.get("fit_all").and_then(|v| v.as_bool()).unwrap_or(false) {
            let bb = self.scene_aabb();
            if bb.is_valid() {
                self.cam.fit(&bb);
            }
        }
        if let Some(v) = args.get("view").and_then(|v| v.as_str()) {
            let bb = if ids.is_empty() { self.scene_aabb() } else { self.ids_aabb(&ids) };
            let (yaw, pitch) = match v.to_ascii_lowercase().as_str() {
                "top" => (0.0, -1.5607),
                "front" => (0.0, 0.0),
                "back" => (std::f32::consts::PI, 0.0),
                "left" => (-std::f32::consts::FRAC_PI_2, 0.0),
                "right" => (std::f32::consts::FRAC_PI_2, 0.0),
                "iso" | "isometric" => (std::f32::consts::FRAC_PI_4, -0.6),
                _ => return Err(format!("unknown view {v:?} (top, front, back, left, right, iso)")),
            };
            if bb.is_valid() {
                self.cam.set_view(yaw, pitch, &bb);
            }
        }
        // a camera animation in progress (focus_clash, zoom) finishes before the capture
        if let Some((_, to, _)) = self.cam_anim.take() {
            self.cam = to;
        }
        // ray_trace: a path-traced image (turns the Ray Trace view on, as the user would)
        if args.get("ray_trace").and_then(|v| v.as_bool()).unwrap_or(false) {
            if !self.rt.on {
                self.toggle_raytrace();
                // only for this image: the user's view goes back to normal afterwards
                self.rt.off_after_capture = true;
            }
            self.rt_scene_now();
        }
        let live = args.get("live").and_then(|v| v.as_bool()).unwrap_or(false) && self.rt.on;
        self.pending_capture = Some((w, h, live));
        Ok(())
    }

    /// The captured image -> the MCP answer (JPEG in base64). Returns true if it was used.
    pub fn mcp_capture_done(&mut self, r: &Result<crate::video::Frame, String>) -> bool {
        let Some(tx) = self.mcp.capture.take() else { return false };
        if std::mem::take(&mut self.rt.off_after_capture) && self.rt.on {
            self.rt.on = false;
            self.rt.scene = None;
            self.rt.pending = None;
            self.rt.key = 0;
        }
        let res = match r {
            Ok(f) => {
                let rgb = f.rgb();
                let mut jpg = Vec::new();
                match jpeg_encoder::Encoder::new(&mut jpg, 85).encode(&rgb, f.w as u16, f.h as u16, jpeg_encoder::ColorType::Rgb) {
                    Ok(()) => {
                        use base64::Engine;
                        let sel = self.selected.len();
                        let hid = self.hidden.len();
                        Ok(json!({
                            "__image": base64::engine::general_purpose::STANDARD.encode(&jpg),
                            "mime": "image/jpeg",
                            "text": format!("3D view {}×{} px · {} selected (highlighted) · {} hidden", f.w, f.h, sel, hid),
                        }))
                    }
                    Err(e) => Err(format!("JPEG: {e}")),
                }
            }
            Err(e) => Err(e.clone()),
        };
        let _ = tx.send(res);
        true
    }
}

impl App {
    /// the clash test by name or index
    fn mcp_test_idx(&self, args: &Value) -> Result<usize, String> {
        let key = args.get("test").map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_else(|| v.to_string())).unwrap_or_default();
        let key = key.trim();
        if key.is_empty() && self.clash.tests.len() == 1 {
            return Ok(0);
        }
        key.parse::<usize>()
            .ok()
            .filter(|i| *i < self.clash.tests.len())
            .or_else(|| self.clash.tests.iter().position(|t| t.name.eq_ignore_ascii_case(key)))
            .ok_or_else(|| format!("no clash test {key:?}; use list_clash_tests"))
    }

    /// the requested results: "results" = indices / names, or "all", or the "status" filter
    fn mcp_result_idx(&self, ti: usize, args: &Value) -> Result<Vec<usize>, String> {
        let t = &self.clash.tests[ti];
        let mut out = Vec::new();
        match args.get("results") {
            Some(Value::String(s)) if s.eq_ignore_ascii_case("all") => out.extend(0..t.results.len()),
            Some(Value::Array(a)) => {
                for v in a {
                    let i = match v {
                        Value::Number(n) => n.as_u64().map(|x| x as usize).filter(|i| *i < t.results.len()),
                        Value::String(s) => s.trim().parse::<usize>().ok().filter(|i| *i < t.results.len()).or_else(|| t.results.iter().position(|r| r.name.eq_ignore_ascii_case(s.trim()))),
                        _ => None,
                    };
                    out.push(i.ok_or_else(|| format!("no clash result {v} in {}", t.name))?);
                }
            }
            _ => return Err("results is required: an array of result indexes / names, or \"all\"".into()),
        }
        if out.is_empty() {
            return Err("no clash results selected".into());
        }
        Ok(out)
    }

    fn mcp_clash_item(&self, ti: usize, i: usize) -> Value {
        let t = &self.clash.tests[ti];
        let r = &t.results[i];
        json!({
            "index": i,
            "name": r.name,
            "a": self.mcp_elem_brief(r.a),
            "b": self.mcp_elem_brief(r.b),
            "distance_mm": (r.dist * 1000.0 * 10.0).round() / 10.0,
            "point": r.point,
            "status": format!("{:?}", r.status),
            "severity": t.severity(r.dist).label(),
            "assigned": r.assigned,
            "comment": r.comment,
            "group": r.group,
        })
    }
}
