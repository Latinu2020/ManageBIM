//! The windows opened from the ribbon and the menus: one call per window, each draws itself when it is open.

use super::*;

impl App {
    pub(super) fn windows(&mut self, ctx: &egui::Context) {
        self.manual_window(ctx);
        self.view_templates_window(ctx);
        self.section_preview_window(ctx);
        self.multiview_window(ctx);
        self.overlay_window(ctx);
        self.title_block_window(ctx);
        self.classification_window(ctx);
        self.coord_objects_window(ctx);
        self.prop_editor_window(ctx);
        self.poll_updates(ctx);
        self.update_window(ctx);
        self.mcp_window(ctx);
        self.materials_window(ctx);
        self.keys_window(ctx);
        self.smart_sets_window(ctx);
        self.dashboard_window(ctx);
        self.report_template_window(ctx);
        self.health_window(ctx);
        self.site_window(ctx);
        self.review_window(ctx);
        self.workflow_window(ctx);
        self.command_palette(ctx);
        self.asbuilt_window(ctx);
        if let Some(pr) = &mut self.prompt {
            let mut ok = false;
            let mut cancel = false;
            let title = match pr.purpose {
                Purpose::OpenModel { append: false } => "Open Model",
                Purpose::OpenModel { append: true } => "Append Model",
                Purpose::OpenProject => "Open Project",
                Purpose::SaveProject => "Save Project",
                Purpose::ExportClashHtml => "Export HTML Report",
                Purpose::ExportClashCsv => "Export CSV Report",
                Purpose::ExportClashPdf => "Export PDF Report",
                Purpose::ExportClashExcel(_) => "Clashes with images (Excel)",
                Purpose::ExportClashBcf => "Export clashes as BCF",
                Purpose::ExportIfc => "Export to IFC4",
                Purpose::ExportGlb => "Export to glTF (GLB)",
                Purpose::SharedFolder => "Shared issues folder",
                Purpose::SelectScriptsDir => "Scripts folder",
                Purpose::PublishBimd => "Publish project (.bimd)",
                Purpose::ExportGrids => "Export grid axes",
                Purpose::ImportGridsCad => "Import grid axes (DWG / DXF)",
                Purpose::ExportReference => "Reference for Revit / AutoCAD",
                Purpose::ExportClashMatrix => "Clash matrix (Excel)",
                Purpose::ImportClashRules => "Import clash rules (Excel / CSV)",
                Purpose::ExportClashRules => "Export clash rules (Excel)",
                Purpose::ImportClashTests => "Import Clash Tests (XML / CSV / Excel)",
                Purpose::ImportUserProps => "Import properties onto elements (Excel / CSV)",
                Purpose::ExportUserProps => "Export properties (Excel template)",
                Purpose::ExportClashTestsCsv => "Export Clash Tests (CSV)",
                Purpose::ExportWeb => "Web viewer (HTML)",
                Purpose::ImportSiteNotes => "Import site notes (web viewer)",
                Purpose::SitePhoto => "Add a photo",
                Purpose::SaveWorkflow => "Save the workflow",
                Purpose::OpenWorkflow => "Open a workflow",
                Purpose::ExportWorkflowRhai => "Export the workflow as a .rhai script",
                Purpose::ExportAsBuilt => "As-built report (Excel)",
                Purpose::ExportSectionCad => "Section cut (DWG / DXF)",
                Purpose::ExportSectionPdf => "Section cut on sheet (PDF)",
                Purpose::ExportClashMapCad => "Clash Map (DWG / DXF)",
                Purpose::ExportClashMapPdf => "Clash Map on sheet (PDF)",
                Purpose::ExportMultiView => "Multi-view drawing",
                Purpose::ExportCobie => "COBie handover (Excel)",
                Purpose::ImportOverlay => "DWG overlay",
                Purpose::ImportCheckRules => "Import IDS or rules",
                Purpose::ExportCheckRules => "Save rules",
                Purpose::ExportIds => "Export IDS",
                Purpose::ExportCheckXlsx => "Model check report (Excel)",
                Purpose::ExportCheckBcf => "Model check issues (BCF)",
                Purpose::ExportClashNavis => "Export clashes as Navisworks viewpoints",
                Purpose::ImportBcf => "Import BCF issues",
                Purpose::ImportTasksCsv => {
                    "Import Schedule (CSV, MS Project XML, Primavera P6 XML)"
                }
                Purpose::ExportTasksCsv => "Export CSV Schedule",
                Purpose::ExportCache(_) => "Export ManageBIM Cache (.bimc)",
                Purpose::ExportSets => "Export Sets",
                Purpose::ImportTextures => "Import image as material",
                Purpose::ImportPbr => "Import PBR material packs",
                Purpose::ImportPbrFolder => "Import PBR folder",
                Purpose::ExportVpHtml => "Viewpoints report (HTML)",
                Purpose::ExportVpXlsx => "Viewpoints report (Excel .xlsx)",
                Purpose::ExportHealthXlsx => "Model health (Excel .xlsx)",
                Purpose::HealthCompareProject => "Compare health with another project",
                Purpose::ExportVpPdf => "Sheets (PDF)",
                Purpose::ExportBatch => "Batch export folder (PDF, HTML, Excel, BCF)",
                Purpose::ExportSettingsProfile => "Export settings profile (.mbprofile)",
                Purpose::ImportSettingsProfile => "Import settings profile (.mbprofile)",
                Purpose::ExportBcf => "Export BCF 2.1 issues",
                Purpose::ExportNavisXml => "Export viewpoints for Navisworks (XML)",
                Purpose::ImportNavisXml => "Import Navisworks viewpoints (XML)",
                Purpose::ExportNavisSets => "Export sets for Navisworks (XML)",
                Purpose::ExportNavisClash => "Export clash tests for Navisworks (XML)",
                Purpose::MaterialTexture => "Texture image",
                Purpose::MaterialNormal => "Normal map",
                Purpose::MaterialRoughness => "Roughness map",
                Purpose::MaterialMetallic => "Metallic map",
                Purpose::MaterialAo => "Ambient occlusion map",
                Purpose::MaterialHeight => "Height map",
                Purpose::ExportMaterialX => "Export MaterialX",
                Purpose::ExportMaterialOne => "Save material as file",
                Purpose::ExportDashboardPdf => "Export dashboard (PDF)",
                Purpose::ExportDashboardDocx => "Export dashboard (Word)",
                Purpose::ExportMinutes => "Meeting minutes (Word)",
                Purpose::ImportMaterialX => "Import MaterialX",
                Purpose::LoadHdri => "Environment map",
                Purpose::ExportIfcMap => "Export IFC mapping",
                Purpose::ImportIfcMap => "Import IFC mapping",
                Purpose::ImportClassifications => "Import classifications",
                Purpose::ExportClassifications => "Export classifications",
                Purpose::ExportMaterials => "Export material library",
                Purpose::ImportMaterials => "Import material library",
                Purpose::ExportVideo => "Export Animation",
                Purpose::RenderImage => "Render Image",
                Purpose::ExportPathTrace => "Export Path Trace",
                Purpose::ImportSets => "Import Sets",
                Purpose::ExportProfile => "Export Appearance Profile",
                Purpose::ImportProfile => "Import Appearance Profile",
                Purpose::ExportCompare => "Save Comparison",
                Purpose::ImportCompare => "Open Comparison",
                Purpose::ExportCompareCsv => "Comparison report (CSV)",
                Purpose::ExportCompareParamsCsv => "Parameter changes (CSV)",
                Purpose::ExportQuickChecksCsv => "Quick checks report (CSV)",
                Purpose::ExportTree => "Export Tree Layout",
                Purpose::ImportTree => "Import Tree Layout",
                Purpose::ExportQtoXlsx => "Export Quantities (Excel)",
                Purpose::ExportQtoCsv => "Export Quantities (CSV)",
                Purpose::ExportQtoTemplate => "Save Quantification Template",
                Purpose::ImportQtoTemplate => "Open Quantification Template",
                Purpose::ImportPriceCatalog => "Open Price Catalog",
                Purpose::ExportCostXlsx => "Export 5D Cost (Excel)",
                Purpose::ExportCostCsv => "Export 5D Cost (CSV)",
            };
            egui::Window::new(crate::i18n::tr(title))
                .collapsible(false)
                .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(crate::i18n::tr("File path:"));
                    let r = ui.add(egui::TextEdit::singleline(&mut pr.text).desired_width(420.0));
                    r.request_focus();
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        ok = true;
                    }
                    ui.horizontal(|ui| {
                        ok |= ui.button("OK").clicked();
                        cancel = ui.button(crate::i18n::tr("Cancel")).clicked();
                    });
                });
            if ok {
                let pr = self.prompt.take().unwrap();
                self.handle_path(pr.purpose, pr.text);
            } else if cancel {
                self.prompt = None;
            }
        }
        if self.show_help {
            egui::Window::new(crate::i18n::tr("ManageBIM Controls")).open(&mut self.show_help).default_width(520.0).show(ctx, |ui| {
                egui::Grid::new("help").striped(true).num_columns(2).show(ui, |ui| {
                    for (k, v) in [
                        ("Left click", "Select element (Ctrl+click: add / remove)"),
                        ("Left drag", "Orbit around the point under the cursor"),
                        ("Shift + drag / middle drag", "Pan"),
                        ("Right drag", "Look around"),
                        ("Mouse wheel", "Zoom towards the cursor"),
                        ("W A S D / arrows", "Walk (Shift = fast), Q / E down / up"),
                        ("Double click", "Focus on element"),
                        ("F", "Focus on selection / all"),
                        ("Ctrl+F", "Find Items"),
                        ("H / I", "Hide selection / hide unselected"),
                        ("Esc", "Clear selection / finish measuring"),
                        ("Ctrl+A", "Select all"),
                        ("Ctrl+O / Ctrl+S", "Open model / save project"),
                        ("F5 / Ctrl+F5", "Refresh changed models / reload all models"),
                        ("Page Up / Down", "Previous / next clash result"),
                        ("Drag files", ".ifc, .bimc, .glb, .gltf, .bimr, .csv into the window"),
                    ] {
                        ui.strong(crate::i18n::tr(k));
                        ui.label(crate::i18n::tr(v));
                        ui.end_row();
                    }
                });
                ui.separator();
                ui.label(crate::i18n::tr("Formats: IFC, Revit (RVT), Navisworks (NWD / NWC), DWG / DXF, glTF, point clouds and ManageBIM (.bimc) open directly. For exact Revit geometry send the model from Revit with the ManageBIM add-in."));
            });
        }
        if self.confirm_overwrite {
            let target = self
                .bimd_path
                .clone()
                .or(self.project_path.clone())
                .unwrap_or_default();
            let (mut over, mut other, mut cancel) = (false, false, false);
            egui::Window::new(crate::i18n::tr("The project was changed by someone else")).collapsible(false).resizable(false).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(crate::trf!("{} was saved from another window or computer after you opened it.\nSaving over it loses those changes.", crate::file_name(&target)));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    other = ui.button(crate::i18n::tr("💾 Save as…")).clicked();
                    over = ui.button(crate::i18n::tr("Replace it")).clicked();
                    cancel = ui.button(crate::i18n::tr("Cancel")).clicked();
                });
            });
            if over || other || cancel {
                self.confirm_overwrite = false;
            }
            if over {
                self.disk_stamp = None;
                self.save_now();
            }
            if other {
                self.request_path(if self.bimd_path.is_some() {
                    Purpose::PublishBimd
                } else {
                    Purpose::SaveProject
                });
            }
        }
        if self.confirm_start {
            let pending = self
                .start_pending
                .clone()
                .unwrap_or(crate::app::StartAction::Close);
            if !self.has_open_project() {
                self.run_start_action(pending);
            } else {
                let mut action = 0u8;
                egui::Window::new(crate::i18n::tr("Save the project?"))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        let name = self
                            .bimd_path
                            .as_ref()
                            .or(self.project_path.as_ref())
                            .map(|p| crate::file_name(p))
                            .unwrap_or_else(|| crate::i18n::tr("the current project").into());
                        ui.label(crate::trf!("Save the changes to {name}?"));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr("💾 Save")).clicked() {
                                action = 1;
                            }
                            if ui.button(crate::i18n::tr("Don't save")).clicked() {
                                action = 2;
                            }
                            if ui.button(crate::i18n::tr("Cancel")).clicked() {
                                action = 3;
                            }
                        });
                    });
                match action {
                    1 => {
                        if self.project_path.is_some() || self.bimd_path.is_some() {
                            if self.save_before_leaving() {
                                self.run_start_action(pending);
                            }
                        } else {
                            // no file yet: Save As; the action then resumes from the start page
                            self.confirm_start = false;
                            self.start_pending = None;
                            self.show_start = false;
                            self.request_path(Purpose::SaveProject);
                        }
                    }
                    2 => self.run_start_action(pending),
                    3 => {
                        self.confirm_start = false;
                        self.start_pending = None;
                    }
                    _ => {}
                }
            }
        }
        if self.show_clash_map {
            self.clash_map_window(ctx);
        }
        if self.show_clash_matrix {
            self.clash_matrix_window(ctx);
        }
        if self.update_summary.is_some() {
            self.update_summary_window(ctx);
        }
        if self.prop_import.is_some() {
            self.prop_import_window(ctx);
        }
        if self.show_grids_editor {
            let mut open = true;
            let mut export = false;
            egui::Window::new(crate::i18n::tr("# Grids")).open(&mut open).collapsible(false).default_size([1040.0, 560.0]).min_width(760.0).show(ctx, |ui| {
                // the tools first: the list below is read after they have changed it
                ui.horizontal_wrapped(|ui| {
                        if ui.button(crate::i18n::tr("➕ Add axis")).clicked() {
                            let n = self.user_grids.len();
                            let last = self.user_grids.last().cloned();
                            let g = match last {
                                Some(l) => {
                                    // parallel to the last one, 6 m away
                                    let d = glam::DVec2::from(l.b) - glam::DVec2::from(l.a);
                                    let nrm = glam::DVec2::new(-d.y, d.x).normalize_or_zero() * 6.0;
                                    crate::app::UserGrid { name: crate::app::grid_label(&l.name, 1), a: (glam::DVec2::from(l.a) + nrm).into(), b: (glam::DVec2::from(l.b) + nrm).into() }
                                }
                                None => {
                                    let o = self.origin_f64();
                                    crate::app::UserGrid { name: format!("{}", n + 1), a: [o.x, o.y - 10.0], b: [o.x, o.y + 10.0] }
                                }
                            };
                            self.user_grids.push(g);
                            self.use_user_grids = true;
                        }
                        if ui.button(crate::i18n::tr("⤓ Edit the model's grids")).on_hover_text(crate::i18n::tr("Start from the grids found in the loaded models (then change or delete them)")).clicked() {
                            let saved = self.use_user_grids;
                            self.use_user_grids = false;
                            let g = self.grids_world();
                            self.use_user_grids = saved;
                            if !g.is_empty() {
                                self.user_grids = g;
                                self.use_user_grids = true;
                            }
                        }
                        if ui.button(crate::i18n::tr("🗑 Remove all grids")).on_hover_text(crate::i18n::tr("Hides every grid in the view (the model itself is not changed)")).clicked() {
                            self.user_grids.clear();
                            self.use_user_grids = true;
                        }
                    if ui.button(crate::i18n::tr("📤 Export DXF / DWG…")).on_hover_text(crate::i18n::tr("Lines on layer GRID, bubbles and tags on GRID_TAGS, real coordinates in metres")).clicked() {
                        export = true;
                    }
                    });
                    // import from DWG / DXF (the architect's / structural engineer's grid plan)
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(crate::i18n::tr("📥 Import from DWG / DXF…")).on_hover_text(crate::i18n::tr("Grid lines from the drawing (layer GRID / AXE / AX…) with the tags from their bubbles; units from the drawing")).clicked() {
                            self.request_path(Purpose::ImportGridsCad);
                        }
                        if let Some((path, layers, cur)) = self.grid_import.clone() {
                            ui.label(RichText::new(crate::i18n::tr("Layer")).weak());
                            let mut pick: Option<String> = None;
                            egui::ComboBox::from_id_salt("grid_layer").width(150.0).selected_text(if cur.is_empty() { crate::i18n::tr("choose…").to_string() } else { cur.clone() }).show_ui(ui, |ui| {
                                for (l, n) in layers.iter().take(200) {
                                    if ui.selectable_label(*l == cur, crate::trf!("{l}  ({n} lines)")).clicked() {
                                        pick = Some(l.clone());
                                    }
                                }
                            });
                            if let Some(l) = pick {
                                self.import_grids_cad(&path, Some(&l));
                            }
                        }
                    });
                ui.separator();
                let avail = ui.available_size();
                ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(egui::vec2(480.0, avail.y.max(300.0)), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.checkbox(&mut self.use_user_grids, crate::i18n::tr("Use my grids (instead of the grids in the models)")).on_hover_text(crate::i18n::tr("An empty list means no grids: Remove all grids hides them without changing the models"));
                if !self.use_user_grids {
                    ui.label(RichText::new(crate::i18n::tr("The grids come from the models - use Edit the model's grids below to change or delete them.")).small().weak());
                }
                ui.add_space(4.0);
                // generator: origin and rotation can be picked with a click in the model (snap to corners)
                egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("Generate a grid")).strong()).default_open(self.user_grids.is_empty()).show(ui, |ui| {
                    let gg = &mut self.grid_gen;
                    egui::Grid::new("gg").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label(crate::i18n::tr("Origin X / Y (real, m)"));
                        ui.add(egui::DragValue::new(&mut gg.origin[0]).speed(0.1).fixed_decimals(3));
                        ui.add(egui::DragValue::new(&mut gg.origin[1]).speed(0.1).fixed_decimals(3));
                        ui.label("");
                        ui.end_row();
                        ui.label(crate::i18n::tr("Rotation"));
                        ui.add(egui::DragValue::new(&mut gg.angle_deg).speed(0.1).range(-360.0..=360.0).fixed_decimals(2).suffix("°"));
                        ui.label("");
                        ui.label("");
                        ui.end_row();
                        let bays = "Bays in m, written short: 3x6, 7.5 = three bays of 6 m, then one of 7.5 m (5 axes). Empty = no axes.";
                        for (label, s, f) in [("Numbered axes (bays m, first)", &mut gg.sx, &mut gg.fx), ("Lettered axes (bays m, first)", &mut gg.sy, &mut gg.fy)] {
                            ui.label(crate::i18n::tr(label));
                            ui.add(egui::TextEdit::singleline(s).desired_width(130.0).hint_text("3x6, 7.5")).on_hover_text(crate::i18n::tr(bays));
                            ui.label(match crate::app::parse_axes(s) {
                                Ok(a) => RichText::new(crate::trf!("{} axes", a.len())).small().weak(),
                                Err(e) => RichText::new(e).small().color(crate::theme::status_bad()),
                            });
                            ui.add(egui::TextEdit::singleline(f).desired_width(40.0));
                            ui.end_row();
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(crate::i18n::tr("🎯 Pick origin + direction in 3D")).on_hover_text(crate::i18n::tr("Click the grid origin in the model (snaps to corners), then a point along the first lettered axis")).clicked() {
                            self.grid_pick = 1;
                        }
                        if ui.small_button(crate::i18n::tr("Model corner")).on_hover_text(crate::i18n::tr("Origin at the lower-left corner of the loaded models")).clicked() {
                            let bb = self.scene_aabb();
                            if bb.is_valid() {
                                let o = self.origin_f64();
                                self.grid_gen.origin = [(bb.min.x as f64 + o.x).round(), (bb.min.y as f64 + o.y).round()];
                            }
                        }
                        if ui.button(crate::i18n::tr("⚙ Generate (replaces my grids)")).clicked() {
                            self.generate_user_grid();
                        }
                    });
                    if self.grid_pick > 0 {
                        ui.label(RichText::new(if self.grid_pick == 1 { crate::i18n::tr("Click the origin in the 3D view…") } else { crate::i18n::tr("Click a point along the first axis direction…") }).color(accent()));
                    }
                });
                // moving / rotating the existing grids
                egui::CollapsingHeader::new(RichText::new(crate::i18n::tr("Move / rotate my axes")).strong()).default_open(false).show(ui, |ui| {
                    let id = ui.make_persistent_id("gridmove");
                    let mut mv: (f64, f64, f64) = ui.data_mut(|d| d.get_temp(id)).unwrap_or((0.0, 0.0, 0.0));
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Move X / Y"));
                        ui.add(egui::DragValue::new(&mut mv.0).speed(0.05).fixed_decimals(3).suffix(" m"));
                        ui.add(egui::DragValue::new(&mut mv.1).speed(0.05).fixed_decimals(3).suffix(" m"));
                        ui.label(crate::i18n::tr("Rotate"));
                        ui.add(egui::DragValue::new(&mut mv.2).speed(0.1).fixed_decimals(2).suffix("°"));
                        if ui.button(crate::i18n::tr("Apply")).on_hover_text(crate::i18n::tr("Rotation around the generator origin, then the move")).clicked() {
                            let c = self.grid_gen.origin;
                            crate::app::transform_grids(&mut self.user_grids, c, mv.2, [mv.0, mv.1]);
                            mv = (0.0, 0.0, 0.0);
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, mv));
                });
                // list
                egui::CollapsingHeader::new(RichText::new(crate::trf!("My axes ({})", self.user_grids.len())).strong()).default_open(true).show(ui, |ui| {
                    let mut del = None;
                    egui::ScrollArea::vertical().max_height((ui.available_height() - 110.0).max(140.0)).show(ui, |ui| {
                        egui::Grid::new("ug").num_columns(6).striped(true).spacing([6.0, 3.0]).show(ui, |ui| {
                            for h in ["Tag", "X1", "Y1", "X2", "Y2", ""] {
                                ui.label(RichText::new(crate::i18n::tr(h)).small().strong());
                            }
                            ui.end_row();
                            for (i, g) in self.user_grids.iter_mut().enumerate() {
                                ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(40.0));
                                let [a0, a1] = &mut g.a;
                                let [b0, b1] = &mut g.b;
                                for v in [a0, a1, b0, b1] {
                                    ui.add(egui::DragValue::new(v).speed(0.05).fixed_decimals(2));
                                }
                                if ui.small_button("✖").clicked() {
                                    del = Some(i);
                                }
                                ui.end_row();
                            }
                        });
                    });
                    if let Some(i) = del {
                        self.user_grids.remove(i);
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Bubble size"));
                    ui.add(egui::Slider::new(&mut self.grid_bubble, 6.0..=30.0).suffix(" px").fixed_decimals(0));
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Extend lines"));
                    ui.add(egui::Slider::new(&mut self.grid_ext, 0.0..=50.0).suffix(" m").fixed_decimals(1)).on_hover_text(crate::i18n::tr("Draw the axes longer than they are, so they stay visible from far away"));
                });
                    ui.label(RichText::new(crate::i18n::tr("Saved with the project (.bimr).")).weak().small());
                });
                ui.separator();
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width().max(260.0), avail.y.max(300.0)), egui::Layout::top_down(egui::Align::Min), |ui| self.grids_plan(ui));
                });
            });
            self.show_grids_editor = open;
            if export {
                self.request_path(Purpose::ExportGrids);
            }
        }
        self.levels_manager(ctx);
        if self.cloud.show {
            let mut open = true;
            let total: usize = self
                .loaded_models()
                .filter_map(|(_, m)| m.cloud.as_ref().map(|c| c.pos.len()))
                .sum();
            egui::Window::new(crate::i18n::tr("☁ Point Cloud")).open(&mut open).collapsible(false).resizable(false).default_width(320.0).show(ctx, |ui| {
                let mut pct = (self.cloud.density * 100.0).round();
                egui::Grid::new("cloud").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label(crate::i18n::tr("Density"));
                    if ui.add(egui::Slider::new(&mut pct, 1.0..=100.0).suffix(" %").integer()).changed() {
                        self.cloud.density = pct / 100.0;
                    }
                    ui.end_row();
                    ui.label(crate::i18n::tr("Point size"));
                    ui.add(egui::Slider::new(&mut self.cloud.point_size, 1.0..=8.0).suffix(" px").fixed_decimals(0).step_by(1.0)).on_hover_text(crate::i18n::tr("Smallest size on screen (far away)"));
                    ui.end_row();
                    ui.label(crate::i18n::tr("Real size"));
                    ui.add(egui::Slider::new(&mut self.cloud.world_mm, 0.0..=50.0).suffix(" mm").fixed_decimals(0)).on_hover_text(crate::i18n::tr("Size of a point in the model: close up the points grow and close the gaps (continuous surface). 0 = always the pixel size above."));
                    ui.end_row();
                    ui.label(crate::i18n::tr("Colour"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.cloud.mode, 0, crate::i18n::tr("Scan RGB"));
                        ui.selectable_value(&mut self.cloud.mode, 1, crate::i18n::tr("Elevation")).on_hover_text(crate::i18n::tr("Blue (low) → red (high): read heights at a glance"));
                        ui.selectable_value(&mut self.cloud.mode, 2, crate::i18n::tr("Grey"));
                    });
                    ui.end_row();
                    ui.label(crate::i18n::tr("Shape"));
                    ui.checkbox(&mut self.cloud.round, crate::i18n::tr("Round points with relief")).on_hover_text(crate::i18n::tr("Each point drawn as a small lit sphere - smoother, more realistic surfaces"));
                    ui.end_row();
                });
                ui.label(RichText::new(crate::i18n::tr("Measure snaps exactly onto scan points (the tool picks the nearest visible point under the cursor).")).weak().small());
                let shown = (total as f64 * self.cloud.density as f64) as usize;
                ui.label(RichText::new(crate::trf!("{} of {} points shown. While the camera moves only about a third of them are drawn.", fmt_count(shown), fmt_count(total))).weak().small());
                ui.label(RichText::new(crate::i18n::tr("Each scan is an item in the Selection Tree: hide it, isolate it or cut it with the section box.")).weak().small());
            });
            self.cloud.show = open;
        }
        if self.show_light {
            let mut open = true;
            let mut changed = false;
            egui::Window::new(crate::i18n::tr("💡 Lighting"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(330.0)
                .show(ctx, |ui| {
                    changed |= self.sun_settings_ui(ui, "light");
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr("⟲ Default")).clicked() {
                            self.render.reset_light();
                            changed = true;
                        }
                        ui.label(
                            RichText::new(crate::i18n::tr("Applies to the 3D view, images and videos."))
                                .weak()
                                .small(),
                        );
                    });
                });
            self.show_light = open;
            if changed {
                ctx.request_repaint();
            }
        }
        if self.show_about {
            egui::Window::new(crate::i18n::tr("About ManageBIM")).open(&mut self.show_about).collapsible(false).show(ctx, |ui| {
                ui.heading(format!("ManageBIM {}", env!("CARGO_PKG_VERSION")));
                ui.label(crate::i18n::tr("Review and coordination of federated BIM models, written in Rust."));
                ui.label(RichText::new(crate::trf!("Build {} · OpenCascade: {}", env!("MB_BUILD_DATE"), crate::occt::status().unwrap_or_else(|e| e))).weak().small());
                ui.label(RichText::new(crate::i18n::tr("What's new: see docs\\CHANGELOG.md")).weak().small());
                ui.label(crate::i18n::tr("Modules: 3D viewer, selection tree, properties, find items & sets, Clash Detective, TimeLiner 4D, sectioning, measuring, viewpoints, .bimr projects, .bimc model cache."));
                ui.label(RichText::new(crate::i18n::tr("Independent project, not affiliated with Autodesk.")).weak());
            });
        }
        self.addins_window(ctx);
    }

    /// Opens or closes the Add-ins window; the programs are looked up when it opens.
    pub(super) fn toggle_addins(&mut self) {
        self.addins_error.clear();
        self.addins_found = if self.addins_found.is_some() { None } else { Some(crate::addin_install::on_this_computer()) };
    }

    /// The Autodesk programs found and their add-in: for a program installed after ManageBIM.
    fn addins_window(&mut self, ctx: &egui::Context) {
        use crate::i18n::tr;
        let Some(found) = &self.addins_found else { return };
        let (mut open, mut install) = (true, None);
        egui::Window::new(tr("Autodesk add-ins")).open(&mut open).collapsible(false).default_width(420.0).show(ctx, |ui| {
            if found.is_empty() {
                ui.label(tr("No Revit, AutoCAD or Navisworks was found on this computer."));
                return;
            }
            egui::Grid::new("addins_grid").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                for f in found {
                    ui.label(&f.program);
                    if f.installed {
                        ui.label(RichText::new(tr("add-in installed")).weak());
                    } else if ui.button(tr("Install the add-in")).clicked() {
                        install = Some(f.kind);
                    }
                    ui.end_row();
                }
            });
            ui.label(RichText::new(tr("Close the Autodesk program first; the add-in appears at its next start.")).weak().small());
            if !self.addins_error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.addins_error);
            }
        });
        if let Some(kind) = install {
            self.addins_error = crate::addin_install::install_from_app(kind).err().unwrap_or_default();
            self.addins_found = Some(crate::addin_install::on_this_computer());
        }
        if !open {
            self.addins_found = None;
        }
    }
}
