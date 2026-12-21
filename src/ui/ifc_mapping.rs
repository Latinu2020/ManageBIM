//! IFC Mapping window (BIM › Map classes): which IFC class and type the non-IFC categories
//! (STEP, OBJ, glTF, DWG, Revit categories...) get on IFC export, and the MVD. Moved out of Settings,
//! which now holds only application preferences.
use super::*;

impl App {
    /// Sets → IFC: the class, name and properties a set gets on IFC export (saved with the project)
    fn set_ifc_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(RichText::new("Sets → IFC").strong()).default_open(!self.set_ifc.is_empty()).show(ui, |ui| {
            ui.label(RichText::new("A set (Sets panel) can be exported as other entities: its own IFC class, a new name and extra properties. The first rule, from the top, whose set contains the element wins. The model is not changed, only the IFC file.").small().weak());
            ui.label(RichText::new("Name: {Name} {Type} {Level} {Model} {GlobalId} {n} {n3} {Property} {Pset.Property}.   Properties, one per line: Pset_DoorCommon.FireRating = EI60").small().weak());
            let names: Vec<String> = self.sets.iter().map(|s| s.name.clone()).collect();
            if names.is_empty() {
                ui.label(RichText::new("There are no sets yet: select elements or search, then press \"Save as set\" in the Sets panel.").weak());
            }
            let mut del: Option<usize> = None;
            let mut up: Option<usize> = None;
            let mut preview: Option<usize> = None;
            for i in 0..self.set_ifc.len() {
                let missing = !names.iter().any(|n| *n == self.set_ifc[i].set);
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.set_ifc[i].enabled, "");
                        let shown = if self.set_ifc[i].set.is_empty() { "(choose a set)".to_string() } else { self.set_ifc[i].set.clone() };
                        egui::ComboBox::from_id_salt(("sifc_set", i)).width(170.0).selected_text(if missing && !self.set_ifc[i].set.is_empty() { format!("⚠ {shown}") } else { shown }).show_ui(ui, |ui| {
                            for n in &names {
                                ui.selectable_value(&mut self.set_ifc[i].set, n.clone(), n);
                            }
                        });
                        ui.label("→");
                        let cur = if self.set_ifc[i].class.is_empty() { "(keep class)".to_string() } else { self.set_ifc[i].class.clone() };
                        egui::ComboBox::from_id_salt(("sifc_class", i)).width(190.0).selected_text(cur).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.set_ifc[i].class, String::new(), "(keep class)");
                            for (code, label) in crate::ifc_map::CLASSES {
                                ui.selectable_value(&mut self.set_ifc[i].class, code.to_string(), format!("{code} — {label}"));
                            }
                        });
                        if ui.small_button("⬆").on_hover_text("Higher priority").clicked() {
                            up = Some(i);
                        }
                        if ui.small_button("👁").on_hover_text("Preview the first elements").clicked() {
                            preview = Some(i);
                        }
                        if ui.small_button("✖").on_hover_text("Delete this rule").clicked() {
                            del = Some(i);
                        }
                    });
                    egui::Grid::new(("sifc_grid", i)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut self.set_ifc[i].name).hint_text("e.g. Door {n3} - {Level}   (empty = keep)").desired_width(380.0));
                        ui.end_row();
                        ui.label("IFC type");
                        ui.add(egui::TextEdit::singleline(&mut self.set_ifc[i].ifc_type).hint_text("PredefinedType / ObjectType (optional)").desired_width(380.0));
                        ui.end_row();
                        ui.label("Properties");
                        ui.add(egui::TextEdit::multiline(&mut self.set_ifc[i].props).hint_text("Pset_DoorCommon.FireRating = EI60").desired_rows(2).desired_width(380.0));
                        ui.end_row();
                    });
                    let key = egui::Id::unique(("sifc_preview", i));
                    if let Some(t) = ui.data(|d| d.get_temp::<String>(key)) {
                        ui.label(RichText::new(t).small().weak());
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("➕ Add set rule").clicked() {
                    self.set_ifc.push(crate::ifc_sets::SetRule { set: names.first().cloned().unwrap_or_default(), ..Default::default() });
                }
                ui.label(RichText::new(format!("{} rules", self.set_ifc.len())).weak().small());
            });
            if let Some(i) = up.filter(|i| *i > 0) {
                self.set_ifc.swap(i, i - 1);
            }
            if let Some(i) = del {
                self.set_ifc.remove(i);
            }
            if let Some(i) = preview.filter(|i| *i < self.set_ifc.len()) {
                let r = self.set_ifc[i].clone();
                let ids = self.sets.iter().find(|s| s.name == r.set).map(|s| self.resolve_set(s)).unwrap_or_default();
                let mut text = format!("{} elements in the set.", ids.len());
                for (k, id) in ids.iter().take(3).enumerate() {
                    if let Some((m, e)) = self.elem(*id) {
                        let name = if r.name.trim().is_empty() { e.name.clone() } else { crate::ifc_sets::template(r.name.trim(), m, e, k + 1) };
                        let props: Vec<String> = crate::ifc_sets::parse_props(&r.props).iter().map(|(g, n, v)| format!("{g}.{n} = {}", crate::ifc_sets::template(v, m, e, k + 1))).collect();
                        text.push_str(&format!("\n  {} → {}{}", e.name, name, if props.is_empty() { String::new() } else { format!("   [{}]", props.join("; ")) }));
                    }
                }
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(("sifc_preview", i)), text));
            }
        });
    }

    pub(super) fn ifc_mapping_window(&mut self, ctx: &egui::Context) {
        if !self.ifc_map_open {
            return;
        }
        let mut open = true;
        let mut io: Option<Purpose> = None;
        egui::Window::new(format!("{} IFC Mapping", egui_phosphor::regular::TREE_STRUCTURE))
            .open(&mut open)
            .default_size([620.0, 460.0])
            .min_width(480.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("On IFC export, elements that are not IFC (STEP, OBJ, glTF, DWG...) get the IFC class and type of the first rule whose source category matches, like the IFC export mapping in Revit.").small().weak());
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("MVD").on_hover_text("Model View Definition: which properties and fields are written in the IFC file");
                    egui::ComboBox::from_id_salt("map_ifc_mvd").width(200.0).selected_text(self.settings.ifc_mvd.code()).show_ui(ui, |ui| {
                        for m in crate::ifc_mvd::Mvd::ALL {
                            if ui.selectable_value(&mut self.settings.ifc_mvd, m, m.label()).on_hover_text(m.tip()).clicked() {
                                self.settings.save();
                            }
                        }
                    });
                    ui.separator();
                    let fid = egui::Id::unique("ifc_map_filter");
                    let mut filter: String = ui.data(|d| d.get_temp(fid)).unwrap_or_default();
                    ui.add(egui::TextEdit::singleline(&mut filter).hint_text("Filter rules…").desired_width(160.0));
                    ui.data_mut(|d| d.insert_temp(fid, filter));
                });
                ui.separator();
                let filter = ui.data(|d| d.get_temp::<String>(egui::Id::unique("ifc_map_filter"))).unwrap_or_default().to_lowercase();
                // separator + button row below the table (with spacing); too little here makes the window creep taller
                let bottom = 56.0;
                let mut changed = false;
                let mut del: Option<usize> = None;
                egui::ScrollArea::vertical().id_salt("ifc_map_rules").max_height((ui.available_height() - bottom).clamp(120.0, 900.0)).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("ifc_map_grid_win").num_columns(4).striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                        ui.strong("Source category");
                        ui.strong("IFC class");
                        ui.strong("IFC type (PredefinedType)");
                        ui.strong("");
                        ui.end_row();
                        for (i, r) in self.settings.ifc_map.iter_mut().enumerate() {
                            if !filter.is_empty() && !r.source.to_lowercase().contains(&filter) && !r.class.to_lowercase().contains(&filter) && !r.ifc_type.to_lowercase().contains(&filter) {
                                continue;
                            }
                            changed |= ui.add(egui::TextEdit::singleline(&mut r.source).desired_width(160.0)).lost_focus();
                            egui::ComboBox::from_id_salt(("icw", i)).width(200.0).selected_text(r.class.clone()).show_ui(ui, |ui| {
                                for (code, label) in crate::ifc_map::CLASSES {
                                    changed |= ui.selectable_value(&mut r.class, code.to_string(), format!("{code} — {label}")).clicked();
                                }
                            });
                            changed |= ui.add(egui::TextEdit::singleline(&mut r.ifc_type).desired_width(120.0)).lost_focus();
                            if ui.small_button("✖").on_hover_text("Delete this rule").clicked() {
                                del = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                });
                if let Some(i) = del {
                    self.settings.ifc_map.remove(i);
                    changed = true;
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("➕ Add rule").clicked() {
                        self.settings.ifc_map.push(crate::ifc_map::MapRule::default());
                        changed = true;
                    }
                    if ui.button("📥 Import CSV…").on_hover_text("Load a mapping table from CSV (Source Category; IFC Class Name; IFC Type)").clicked() {
                        io = Some(Purpose::ImportIfcMap);
                    }
                    if ui.button("📤 Export CSV…").on_hover_text("Save the mapping table to CSV").clicked() {
                        io = Some(Purpose::ExportIfcMap);
                    }
                    if ui.button("↺ Default").on_hover_text("Restore the default mapping for non-IFC geometry").clicked() {
                        self.settings.ifc_map = crate::ifc_map::default_rules();
                        changed = true;
                    }
                    ui.label(RichText::new(format!("{} rules", self.settings.ifc_map.len())).weak().small());
                });
                if changed {
                    self.settings.save();
                }
                ui.separator();
                self.set_ifc_section(ui);
                self.user_tab_map_section(ui);
            });
        if let Some(p) = io {
            self.request_path(p);
        }
        self.ifc_map_open = open;
    }

    /// User tabs → IFC PropertySets: map custom user data tabs to specific IFC PropertySet names on export.
    fn user_tab_map_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        egui::CollapsingHeader::new(RichText::new("User tabs → IFC PropertySets").strong()).default_open(false).show(ui, |ui| {
            ui.label(RichText::new("Each custom tab (User data) is exported as an IfcPropertySet. Here you can rename the PropertySet on export (e.g. tab \"Fire Safety\" → pset \"Pset_FireRating\"). The tab name is the group in element properties.").small().weak());
            let mut del: Option<usize> = None;
            for (i, r) in self.settings.user_tab_map.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut r.enabled, "");
                        ui.add(egui::TextEdit::singleline(&mut r.user_tab).hint_text("User tab name (e.g. Fire Safety)").desired_width(180.0));
                        ui.label("→");
                        ui.add(egui::TextEdit::singleline(&mut r.pset_name).hint_text("IFC PropertySet name (e.g. Pset_FireRating)").desired_width(180.0));
                        if ui.small_button("✖").on_hover_text("Delete this rule").clicked() {
                            del = Some(i);
                        }
                    });
                });
            }
            if let Some(i) = del {
                self.settings.user_tab_map.remove(i);
                self.settings.save();
            }
            ui.horizontal(|ui| {
                if ui.button("➕ Add rule").clicked() {
                    self.settings.user_tab_map.push(crate::theme::UserTabMapRule { user_tab: String::new(), pset_name: String::new(), enabled: true });
                    self.settings.save();
                }
                ui.label(RichText::new(format!("{} rules", self.settings.user_tab_map.len())).weak().small());
            });
        });
    }
}
