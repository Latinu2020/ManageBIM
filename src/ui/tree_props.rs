//! Section of `impl App` (see the parent file for the rest).
use super::*;

/// The elements of one tree group, not copied: a slice of element numbers of the model, or every element of it
/// (`es` None). Copying them into a `Vec<ElemId>` for every node on every frame cost 17 ms on a 728 000 element model.
#[derive(Clone, Copy)]
pub(super) struct Group<'a> {
    mi: u32,
    n: u32,
    es: Option<&'a [u32]>,
}

impl<'a> Group<'a> {
    fn len(&self) -> usize {
        self.es.map_or(self.n as usize, |e| e.len())
    }

    fn iter(&self) -> Box<dyn Iterator<Item = ElemId> + 'a> {
        let mi = self.mi;
        match self.es {
            Some(e) => Box::new(e.iter().map(move |&e| ElemId { m: mi, e })),
            None => Box::new((0..self.n).map(move |e| ElemId { m: mi, e })),
        }
    }

    /// The copy, only when something is clicked or a menu is opened.
    fn to_vec(self) -> Vec<ElemId> {
        self.iter().collect()
    }
}

/// Draws the show / hide eye of a tree row for the given elements.
type EyeButton<'a> = dyn Fn(&mut egui::Ui, Group<'_>, &mut Vec<Action>) + 'a;
/// The right-click menu of a tree group.
type GroupMenu<'a> = dyn Fn(&egui::Response, Group<'_>, &mut Vec<Action>) + 'a;

impl App {
    pub(super) fn tree_ui(&self, ui: &mut egui::Ui) -> Vec<Action> {
        let mut acts = Vec::new();
        let ctrl = ui.input(|i| i.modifiers.command);
        if self.loaded_models().next().is_none() {
            ui.label(RichText::new(crate::i18n::tr("No model loaded.")).weak());
        }
        let eye_btn = |ui: &mut egui::Ui, g: Group<'_>, acts: &mut Vec<Action>| {
            let all_hidden = g.len() > 0 && g.iter().all(|i| self.hidden.contains(&i));
            let t = if all_hidden { RichText::new(egui_phosphor::regular::EYE_SLASH).font(crate::theme::icon_font(13.0)).weak() } else { RichText::new(egui_phosphor::regular::EYE).font(crate::theme::icon_font(13.0)).color(ui.visuals().weak_text_color()) };
            if ui.add(egui::Button::new(t).small().frame(false)).on_hover_text(if all_hidden { crate::i18n::tr("Unhide") } else { crate::i18n::tr("Hide") }).clicked() {
                if all_hidden {
                    acts.push(Action::Show(g.to_vec()));
                } else {
                    acts.push(Action::Hide(g.to_vec()));
                }
            }
        };
        let group_menu = |r: &egui::Response, g: Group<'_>, acts: &mut Vec<Action>| {
            r.context_menu(|ui| {
                if ui.button(crate::i18n::tr("Select")).clicked() {
                    acts.push(Action::Select(g.to_vec(), false));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Hide")).clicked() {
                    acts.push(Action::Hide(g.to_vec()));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Hide Unselected")).clicked() {
                    acts.push(Action::Isolate(g.to_vec()));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Unhide")).clicked() {
                    acts.push(Action::Show(g.to_vec()));
                    ui.close();
                }
                if ui.button(crate::i18n::tr("Focus")).clicked() {
                    acts.push(Action::Focus(g.to_vec()));
                    ui.close();
                }
            });
        };
        for (mi, m) in self.loaded_models() {
            let Some(tree) = self.trees.get(mi).and_then(|t| t.as_ref()) else { continue };
            let all = Group { mi: mi as u32, n: m.elements.len() as u32, es: None };
            let id = ui.make_persistent_id(("model", mi));
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
                .show_header(ui, |ui| {
                    eye_btn(ui, all, &mut acts);
                    // colored dot per model (like the disciplines: architecture, structure, MEP...)
                    let mc = crate::profiler::palette(mi);
                    let (dr, _) = ui.allocate_exact_size(EV::splat(10.0), Sense::hover());
                    ui.painter().circle_filled(dr.center(), 4.5, Color32::from_rgb(mc[0], mc[1], mc[2]));
                    let r = ui.add(egui::Button::selectable(self.picked_models.contains(&mi), RichText::new(&m.name).strong()).truncate()).on_hover_text(&m.name);
                    if r.clicked() {
                        acts.push(Action::PickModel(mi, ctrl, ui.input(|i| i.modifiers.shift)));
                    }
                    r.context_menu(|ui| {
                        if ui.button(crate::i18n::tr("Select")).clicked() {
                            acts.push(Action::Select(all.to_vec(), false));
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("Hide")).clicked() {
                            acts.push(Action::Hide(all.to_vec()));
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("Hide Unselected")).clicked() {
                            acts.push(Action::Isolate(all.to_vec()));
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("Unhide")).clicked() {
                            acts.push(Action::Show(all.to_vec()));
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("Focus")).clicked() {
                            acts.push(Action::Focus(all.to_vec()));
                            ui.close();
                        }
                        ui.separator();
                        let picked: Vec<usize> = if self.picked_models.contains(&mi) { self.picked_models.iter().copied().collect() } else { vec![mi] };
                        let label = if picked.len() > 1 { crate::trf!("🗑 Remove {} selected models from project", picked.len()) } else { crate::i18n::tr("🗑 Remove model from project").into() };
                        if ui.button(label).on_hover_text(crate::i18n::tr("Closed in ManageBIM only. The files on disk are not touched.")).clicked() {
                            acts.push(Action::RemoveModels(picked));
                            ui.close();
                        }
                    });
                })
                .body(|ui| {
                    let single = tree.roots.len() == 1;
                    if tree.roots.is_empty() {
                        // no grouping levels: the elements directly under the model
                        Self::tree_elems(self, ui, mi, m, all, ctrl, &eye_btn, &group_menu, &mut acts);
                    }
                    for (k, node) in tree.roots.iter().enumerate() {
                        let key = ui.make_persistent_id(("tree", mi, k, &node.label));
                        Self::tree_node(self, ui, mi, m, node, key, single, ctrl, &eye_btn, &group_menu, &mut acts);
                    }
                });
        }
        acts
    }

    /// A tree node (recursive: the groups below it, or the elements at the last level).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tree_node(
        &self,
        ui: &mut egui::Ui,
        mi: usize,
        m: &crate::model::Model,
        node: &crate::app::TreeNode,
        key: egui::Id,
        open: bool,
        ctrl: bool,
        eye_btn: &EyeButton<'_>,
        group_menu: &GroupMenu<'_>,
        acts: &mut Vec<Action>,
    ) {
        let g = Group { mi: mi as u32, n: node.ids.len() as u32, es: Some(&node.ids) };
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), key, open)
            .show_header(ui, |ui| {
                eye_btn(ui, g, acts);
                let all_sel = g.iter().all(|i| self.selected.contains(&i));
                // last-level groups (categories / types) have a colored dot; those with subgroups (levels) are bold
                let leaf = node.children.is_empty();
                let r = tree_row(ui, &node.label, Some(g.len()), if leaf { Some(cat_color(&node.label)) } else { None }, all_sel, !leaf, false);
                if r.clicked() {
                    acts.push(Action::Select(g.to_vec(), ctrl));
                }
                group_menu(&r, g, acts);
            })
            .body(|ui| {
                if node.children.is_empty() {
                    Self::tree_elems(self, ui, mi, m, g, ctrl, eye_btn, group_menu, acts);
                } else {
                    let single = node.children.len() == 1;
                    for (k, ch) in node.children.iter().enumerate() {
                        let ck = key.with((k, &ch.label));
                        Self::tree_node(self, ui, mi, m, ch, ck, single, ctrl, eye_btn, group_menu, acts);
                    }
                }
            });
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn tree_elems(
        &self,
        ui: &mut egui::Ui,
        _mi: usize,
        m: &crate::model::Model,
        g: Group<'_>,
        ctrl: bool,
        eye_btn: &EyeButton<'_>,
        group_menu: &GroupMenu<'_>,
        acts: &mut Vec<Action>,
    ) {
        for (k, id) in g.iter().enumerate() {
            if k >= 1500 {
                ui.label(RichText::new(crate::trf!("… {} more elements (use Find)", g.len() - k)).weak());
                break;
            }
            let e = &m.elements[id.e as usize];
            ui.horizontal(|ui| {
                let one = Group { mi: id.m, n: 1, es: Some(std::slice::from_ref(&id.e)) };
                eye_btn(ui, one, acts);
                // the dot has the element's color from the model
                let c = m.tri_color.get(e.tri_start as usize).copied().unwrap_or([160, 160, 160, 255]);
                let r = tree_row(ui, &e.name, None, Some(Color32::from_rgb(c[0], c[1], c[2])), self.selected.contains(&id), false, self.hidden.contains(&id));
                if r.clicked() {
                    acts.push(Action::Select(vec![id], ctrl));
                }
                if r.double_clicked() {
                    acts.push(Action::Focus(vec![id]));
                }
                group_menu(&r, one, acts);
            });
        }
    }

    /// The top bar of the tree: the current grouping + the level editor (any property).
    pub(super) fn tree_config_ui(&mut self, ui: &mut egui::Ui) {
        let levels = self.settings.tree_levels.clone();
        let desc = if levels.is_empty() { crate::i18n::tr("(flat list)").to_string() } else { levels.iter().map(|l| l.prop.clone()).collect::<Vec<_>>().join(" › ") };
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Group by")).small().weak());
            if ui.selectable_label(self.tree_edit, RichText::new(format!("⚙ {desc}")).small()).on_hover_text(crate::i18n::tr("Choose how the Selection Tree is grouped (any property, any order)")).clicked() {
                self.tree_edit = !self.tree_edit;
            }
        });
        if !self.tree_edit {
            return;
        }
        let cats: Vec<String> = self.prop_index.cats.iter().map(|c| c.0.clone()).collect();
        let mut new = levels.clone();
        let mut action: Option<(usize, i32)> = None; // (index, -1 up / +1 down / 0 delete)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::Grid::new("tree_levels").num_columns(4).show(ui, |ui| {
                for (i, lv) in new.iter_mut().enumerate() {
                    ui.label(RichText::new(format!("{}.", i + 1)).weak());
                    egui::ComboBox::from_id_salt(("tl_cat", i)).width(110.0).selected_text(&lv.cat).show_ui(ui, |ui| {
                        for c in &cats {
                            if ui.selectable_label(*c == lv.cat, c).clicked() && *c != lv.cat {
                                lv.cat = c.clone();
                                lv.prop = self.prop_index.props(c).and_then(|v| v.first()).map(|p| p.name.clone()).unwrap_or_default();
                            }
                        }
                    });
                    let props: Vec<String> = self.prop_index.props(&lv.cat).map(|v| v.iter().map(|p| p.name.clone()).collect()).unwrap_or_default();
                    egui::ComboBox::from_id_salt(("tl_prop", i)).width(150.0).selected_text(&lv.prop).show_ui(ui, |ui| {
                        for p in &props {
                            ui.selectable_value(&mut lv.prop, p.clone(), p);
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.small_button("⬆").clicked() {
                            action = Some((i, -1));
                        }
                        if ui.small_button("⬇").clicked() {
                            action = Some((i, 1));
                        }
                        if ui.small_button("🗑").clicked() {
                            action = Some((i, 0));
                        }
                    });
                    ui.end_row();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(crate::i18n::tr("➕ Level")).clicked() {
                    new.push(TreeLevel::new(ITEM_CAT, "Name"));
                }
                ui.menu_button(RichText::new(crate::i18n::tr("Presets")).small(), |ui| {
                    let presets: [(&str, Vec<TreeLevel>); 5] = [
                        ("Level › IFC Type (default)", crate::app::default_tree_levels()),
                        ("IFC Type › Level", vec![TreeLevel::new(ITEM_CAT, "IFC Type"), TreeLevel::new(ITEM_CAT, "Level")]),
                        ("Level › IFC Type › Type Name", vec![TreeLevel::new(ITEM_CAT, "Level"), TreeLevel::new(ITEM_CAT, "IFC Type"), TreeLevel::new("Type", "Type Name")]),
                        ("Level › Material", vec![TreeLevel::new(ITEM_CAT, "Level"), TreeLevel::new("Material", "Material")]),
                        ("Flat list (no grouping)", Vec::new()),
                    ];
                    for (name, lv) in presets {
                        if ui.button(crate::i18n::tr(name)).clicked() {
                            new = lv;
                            ui.close();
                        }
                    }
                });
                if ui.small_button(crate::i18n::tr("💾 Export…")).on_hover_text(crate::i18n::tr("Save this grouping (.bimtree) to reuse it")).clicked() {
                    self.request_path(Purpose::ExportTree);
                }
                if ui.small_button(crate::i18n::tr("📂 Import…")).clicked() {
                    self.request_path(Purpose::ImportTree);
                }
                if ui.small_button(crate::i18n::tr("Done")).clicked() {
                    self.tree_edit = false;
                }
            });
        });
        if let Some((i, d)) = action {
            match d {
                0 => {
                    new.remove(i);
                }
                -1 if i > 0 => new.swap(i, i - 1),
                1 if i + 1 < new.len() => new.swap(i, i + 1),
                _ => {}
            }
        }
        if new != self.settings.tree_levels {
            self.set_tree_levels(new);
        }
    }

    pub(super) fn sets_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(crate::i18n::tr("➕ Selection Set"))).on_hover_text(crate::i18n::tr("Fixed list of the selected items (from any model)")).clicked() {
                let n = self.sets.len() + 1;
                self.sets.push(SelSet { name: format!("Selection {n}"), kind: SetKind::Explicit(self.selected.iter().copied().collect()) });
            }
            if ui.button(RichText::new(crate::i18n::tr("✨ Smart set…")).strong()).on_hover_text(crate::i18n::tr("Pick property values with live counts, get suggestions from the selection, or type what you want (\"ducts level 2\")")).clicked() {
                self.smart.open = !self.smart.open;
            }
            if ui.button(crate::i18n::tr("➕ Search Set")).on_hover_text(crate::i18n::tr("Define conditions in Find Items, then Save Search Set")).clicked() {
                self.open_panel(Panel::Find);
            }
            if ui.add_enabled(!self.sets.is_empty(), egui::Button::new(crate::i18n::tr("Export…"))).on_hover_text(crate::i18n::tr("Share sets with other projects")).clicked() {
                self.request_path(Purpose::ExportSets);
            }
            if ui.button(crate::i18n::tr("Import…")).clicked() {
                self.request_path(Purpose::ImportSets);
            }
            if ui.add_enabled(!self.sets.is_empty(), egui::Button::new("🗺 Navisworks…")).on_hover_text(crate::i18n::tr("Export as Navisworks search sets XML (Sets > Import Search Sets)")).clicked() {
                self.request_path(Purpose::ExportNavisSets);
            }
        });
        ui.separator();
        if self.sets.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("No sets yet.\n\n• Properties tab: tick values (e.g. several IFC types) → Save as Search Set\n• Find Items: conditions → Save Search Set\n• Select items → ➕ Selection Set\n\nSets work across all loaded models and can be used in Clash Detective and TimeLiner.")).weak());
        }
        let mut acts = Vec::new();
        let mut del = None;
        let mut edit = None;
        let ctrl = ui.input(|i| i.modifiers.command);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for i in 0..self.sets.len() {
                let ids = self.resolve_set(&self.sets[i]);
                let all_sel = !ids.is_empty() && ids.iter().all(|x| self.selected.contains(x));
                ui.horizontal(|ui| {
                    let (icon, tip) = match &self.sets[i].kind {
                        SetKind::Explicit(_) => ("📋", crate::i18n::tr("Selection set (fixed items)").to_string()),
                        SetKind::Search(r) => ("🔍", crate::trf!("Search set (updates automatically)\n\n{}", Self::describe_rules(r))),
                    };
                    if ui.selectable_label(all_sel, icon).on_hover_text(crate::trf!("{tip}\n\nClick: select {} items", ids.len())).clicked() {
                        acts.push(Action::Select(ids.clone(), ctrl));
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.sets[i].name).desired_width(118.0));
                    if ui.small_button(format!("{}", ids.len())).on_hover_text(crate::i18n::tr("Select these items")).clicked() {
                        acts.push(Action::Select(ids.clone(), ctrl));
                    }
                    // search set: what it gained / lost since the last confirmation (updated models)
                    if matches!(self.sets[i].kind, SetKind::Search(_)) && self.loads.is_empty() {
                        let key = |id: &ElemId| self.elem(*id).map(|(m, e)| format!("{}|{}", m.name, if e.guid.is_empty() { e.name.clone() } else { e.guid.clone() })).unwrap_or_default();
                        let now: std::collections::HashSet<String> = ids.iter().map(key).collect();
                        let name = self.sets[i].name.clone();
                        match self.set_snap.get(&name) {
                            None => {
                                self.set_snap.insert(name, now);
                            }
                            Some(old) if *old != now => {
                                let added: Vec<&String> = now.difference(old).collect();
                                let removed: Vec<&String> = old.difference(&now).collect();
                                let show = |v: &[&String]| v.iter().take(10).map(|s| s.split_once('|').map(|x| x.1).unwrap_or(s)).collect::<Vec<_>>().join(", ");
                                let tip = crate::trf!(
                                    "Changed since the models were updated:\n+{} added: {}\n-{} removed: {}\n\nClick to accept the new content",
                                    added.len(),
                                    show(&added),
                                    removed.len(),
                                    show(&removed)
                                );
                                let lbl = RichText::new(format!("+{} -{}", added.len(), removed.len())).small().strong().color(crate::theme::status_warn());
                                if ui.add(egui::Button::new(lbl).small()).on_hover_text(tip).clicked() {
                                    self.set_snap.insert(name, now);
                                }
                            }
                            _ => {}
                        }
                    }
                    if ui.small_button("👁").on_hover_text(crate::i18n::tr("Hide / unhide")).clicked() {
                        if ids.iter().all(|x| self.hidden.contains(x)) {
                            acts.push(Action::Show(ids.clone()));
                        } else {
                            acts.push(Action::Hide(ids.clone()));
                        }
                    }
                    match self.sets[i].kind {
                        SetKind::Search(_) => {
                            if ui.small_button("✏").on_hover_text(crate::i18n::tr("Edit the conditions in Find Items")).clicked() {
                                edit = Some(i);
                            }
                        }
                        SetKind::Explicit(_) => {
                            if ui.add_enabled(!self.selected.is_empty(), egui::Button::new("⟳").small()).on_hover_text(crate::i18n::tr("Update: replace the items with the current selection")).clicked() {
                                self.sets[i].kind = SetKind::Explicit(self.selected.iter().copied().collect());
                            }
                        }
                    }
                    // using the set in Clash Detective with one click
                    let set_name = self.sets[i].name.clone();
                    ui.menu_button("⛔", |ui| {
                        ui.label(RichText::new(crate::i18n::tr("Use in Clash Detective")).small().weak());
                        if self.clash.tests.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("No clash tests yet")).weak());
                        }
                        for ti in 0..self.clash.tests.len() {
                            let excluded = self.clash.tests[ti].rules.exclude_sets.contains(&set_name);
                            let label = crate::trf!("{} Exclude from \"{}\"", if excluded { "✔" } else { "  " }, self.clash.tests[ti].name);
                            if ui.button(label).clicked() {
                                let ex = &mut self.clash.tests[ti].rules.exclude_sets;
                                if excluded {
                                    ex.retain(|s| s != &set_name);
                                } else {
                                    ex.push(set_name.clone());
                                }
                                ui.close();
                            }
                        }
                        if !self.clash.tests.is_empty() {
                            ui.separator();
                            let ti = self.cur_test.min(self.clash.tests.len() - 1);
                            let tname = self.clash.tests[ti].name.clone();
                            if ui.button(crate::trf!("Selection A of \"{tname}\"")).clicked() {
                                self.clash.tests[ti].a = Selector { kind: SelKind::Set, value: set_name.clone() };
                                ui.close();
                            }
                            if ui.button(crate::trf!("Selection B of \"{tname}\"")).clicked() {
                                self.clash.tests[ti].b = Selector { kind: SelKind::Set, value: set_name.clone() };
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(crate::i18n::tr("Exclude this set from a clash test, or use it as Selection A / B"));
                    if ui.small_button("🗑").on_hover_text(crate::i18n::tr("Delete set")).clicked() {
                        del = Some(i);
                    }
                });
            }
        });
        if let Some(i) = edit {
            if let SetKind::Search(r) = &self.sets[i].kind {
                self.find_rules = r.clone();
                self.editing_set = Some(i);
                self.open_panel(Panel::Find);
            }
        }
        if let Some(i) = del {
            self.sets.remove(i);
            self.editing_set = None;
        }
        for a in acts {
            self.apply(a);
        }
    }

    pub(super) fn find_items_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            // ---- search in (models)
            ui.vertical(|ui| {
                ui.set_width(220.0);
                ui.strong(crate::i18n::tr("Search in"));
                let ids: Vec<(usize, String)> = self.loaded_models().map(|(i, m)| (i, m.name.clone())).collect();
                ui.horizontal(|ui| {
                    if ui.small_button(crate::i18n::tr("All")).clicked() {
                        self.find_models_off.clear();
                    }
                    if ui.small_button(crate::i18n::tr("None")).clicked() {
                        self.find_models_off = ids.iter().map(|x| x.0).collect();
                    }
                });
                egui::ScrollArea::vertical().id_salt("fmodels").max_height(ui.available_height() - 40.0).show(ui, |ui| {
                    for (i, n) in &ids {
                        let mut on = !self.find_models_off.contains(i);
                        if ui.checkbox(&mut on, n.as_str()).on_hover_text(n.as_str()).changed() {
                            if on {
                                self.find_models_off.remove(i);
                            } else {
                                self.find_models_off.insert(*i);
                            }
                        }
                    }
                    if ids.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("No models loaded.")).weak());
                    }
                });
                ui.checkbox(&mut self.find_in_selection, crate::i18n::tr("Current selection only"));
            });
            ui.separator();
            // ---- conditions
            ui.vertical(|ui| {
                if let Some(si) = self.editing_set {
                    let name = self.sets.get(si).map(|s| s.name.clone()).unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(crate::trf!("Editing search set “{name}”")).strong().color(accent()));
                        if ui.button(crate::i18n::tr("💾 Update set")).clicked() {
                            if let Some(s) = self.sets.get_mut(si) {
                                s.kind = SetKind::Search(self.find_rules.clone());
                            }
                            self.toast(format!("Search set “{name}” updated."));
                            self.editing_set = None;
                        }
                        if ui.button(crate::i18n::tr("Stop editing")).clicked() {
                            self.editing_set = None;
                        }
                    });
                }
                if self.find_rules.is_empty() {
                    self.find_rules.push(SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false));
                }
                // ---- the conditions as "chips": Level = 2 ×  Type = Wall ×  + Condition   [Find All]
                let mut remove: Option<usize> = None;
                let mut chip_go = false;
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    let chip_bg = card_fill(ui.visuals());
                    for (i, r) in self.find_rules.iter().enumerate() {
                        if r.or && i > 0 {
                            ui.label(RichText::new(crate::i18n::tr("OR")).small().strong().color(accent()));
                        }
                        let val = if r.op.needs_value() { if r.value.is_empty() { "…".to_string() } else { r.value.clone() } } else { String::new() };
                        egui::Frame::new().fill(chip_bg).corner_radius(7.0).inner_margin(egui::Margin { left: 9, right: 4, top: 3, bottom: 3 }).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                ui.label(RichText::new(&r.field).size(12.5).color(ui.visuals().weak_text_color()));
                                ui.label(RichText::new(crate::i18n::tr(r.op.label())).size(12.5).color(ui.visuals().weak_text_color()));
                                if !val.is_empty() {
                                    ui.label(RichText::new(val).size(12.5).monospace().strong());
                                }
                                if ui.add(egui::Button::new(RichText::new(egui_phosphor::regular::X).font(crate::theme::icon_font(11.0)).color(ui.visuals().weak_text_color())).frame(false)).on_hover_text(crate::i18n::tr("Remove this condition")).clicked() {
                                    remove = Some(i);
                                }
                            });
                        });
                    }
                    if ui.add(egui::Button::new(RichText::new(crate::i18n::tr("+ Condition")).size(12.5)).fill(chip_bg).stroke(Stroke::NONE).corner_radius(7.0)).on_hover_text(crate::i18n::tr("Add a condition (AND) - set it in the rows below")).clicked() {
                        let last = self.find_rules.last().cloned();
                        let r = match last {
                            Some(l) if !l.group.is_empty() => SearchRule::new(&l.group, &l.field, SearchOp::Equals, "", false),
                            _ => SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false),
                        };
                        self.find_rules.push(r);
                    }
                    ui.add_space(8.0);
                    chip_go = ui.add(egui::Button::new(RichText::new(crate::i18n::tr("Find All")).strong().color(crate::theme::on_accent())).fill(accent()).corner_radius(7.0).min_size(EV::new(96.0, 24.0))).clicked();
                });
                if let Some(i) = remove {
                    self.find_rules.remove(i);
                    if self.find_rules.is_empty() {
                        self.find_rules.push(SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false));
                    }
                }
                let nm = self.loaded_models().filter(|(i, _)| !self.find_models_off.contains(i)).count();
                let scope: usize = self.loaded_models().filter(|(i, _)| !self.find_models_off.contains(i)).map(|(_, m)| m.elements.len()).sum();
                ui.label(RichText::new(crate::trf!("{} conditions · {} elements in scope ({} models){}", self.find_rules.len(), thousands(scope), nm, self.find_count.map(|n| crate::trf!(" · {n} found")).unwrap_or_default())).small().weak());
                ui.horizontal(|ui| {
                    ui.add_space(46.0);
                    for (w, t) in [(156.0, "Category"), (176.0, "Property"), (116.0, "Condition"), (180.0, "Value")] {
                        ui.add_sized([w, 16.0], egui::Label::new(RichText::new(crate::i18n::tr(t)).strong()));
                    }
                });
                ui.add_space(4.0);
                let enter = egui::ScrollArea::vertical()
                    .id_salt("findrules")
                    .max_height((ui.available_height() - 70.0).max(60.0))
                    .show(ui, |ui| Self::rule_rows(ui, "find", &mut self.find_rules, &self.prop_index, true))
                    .inner;
                // "+ Condition" and "Find All" are at the top, with the chips; here remain OR, Clear and the sets
                ui.horizontal_wrapped(|ui| {
                    if ui.button(crate::i18n::tr("➕ OR Condition")).on_hover_text(crate::i18n::tr("Start an OR block: items matching either block are found")).clicked() {
                        let last = self.find_rules.last().cloned();
                        let r = match last {
                            Some(l) if !l.group.is_empty() => SearchRule::new(&l.group, &l.field, SearchOp::Equals, "", true),
                            _ => SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", true),
                        };
                        self.find_rules.push(r);
                    }
                    if enter || chip_go {
                        let r = self.find_scoped(&self.find_rules.clone(), self.find_in_selection);
                        self.find_count = Some(r.len());
                        self.apply(Action::Select(r, false));
                    }
                    if ui.button(crate::i18n::tr("Clear")).clicked() {
                        self.find_rules = vec![SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false)];
                        self.find_count = None;
                    }
                    ui.separator();
                    if ui.button(crate::i18n::tr("💾 Save Search Set")).on_hover_text(crate::i18n::tr("Saves the conditions: the set re-evaluates itself on every model, also after models are updated")).clicked() {
                        let n = self.sets.len() + 1;
                        self.sets.push(SelSet { name: Self::rules_name(&self.find_rules).unwrap_or(format!("Search {n}")), kind: SetKind::Search(self.find_rules.clone()) });
                        self.open_panel(Panel::Sets);
                        self.toast("Search set saved (Sets panel).");
                    }
                    if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(crate::i18n::tr("💾 Save Selection Set"))).on_hover_text(crate::i18n::tr("Saves the currently selected items as a fixed list")).clicked() {
                        let n = self.sets.len() + 1;
                        self.sets.push(SelSet { name: format!("Selection {n}"), kind: SetKind::Explicit(self.selected.iter().copied().collect()) });
                        self.open_panel(Panel::Sets);
                    }
                    if let Some(n) = self.find_count {
                        ui.label(RichText::new(crate::trf!("{n} items found")).strong());
                    }
                });
            });
        });
    }

    /// A readable name for a set made from rules ("IfcColumn + IfcWindow").
    pub(super) fn rules_name(rules: &[SearchRule]) -> Option<String> {
        let vals: Vec<&str> = rules.iter().filter(|r| r.op == SearchOp::Equals && !r.value.is_empty()).map(|r| r.value.as_str()).collect();
        if vals.is_empty() || vals.len() != rules.len() {
            return None;
        }
        let mut s = vals.iter().take(4).cloned().collect::<Vec<_>>().join(" + ");
        if vals.len() > 4 {
            s.push_str(&format!(" +{}", vals.len() - 4));
        }
        Some(s)
    }

    /// Selection Tree in "Properties" mode: tick values (several categories / types / levels…)
    /// from all models, then save them as a search set.
    pub(super) fn props_tree_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.prop_filter).hint_text(crate::i18n::tr("🔍 filter categories, properties, values")).desired_width(f32::INFINITY));
        });
        let nchk = self.prop_checked.len();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(nchk > 0, egui::Button::new(crate::i18n::tr("💾 Save as Search Set"))).on_hover_text(crate::i18n::tr("Ticked values are combined with OR, from all models")).clicked() {
                let rules = self.rules_from_checked();
                let n = self.sets.len() + 1;
                self.sets.push(SelSet { name: Self::rules_name(&rules).unwrap_or(format!("Search {n}")), kind: SetKind::Search(rules) });
                self.toast("Search set saved (Sets).");
            }
            if ui.add_enabled(!self.selected.is_empty(), egui::Button::new(crate::i18n::tr("Save Selection Set"))).clicked() {
                let n = self.sets.len() + 1;
                self.sets.push(SelSet { name: format!("Selection {n}"), kind: SetKind::Explicit(self.selected.iter().copied().collect()) });
            }
            if ui.add_enabled(nchk > 0, egui::Button::new(crate::i18n::tr("🔍 Edit in Find Items"))).on_hover_text(crate::i18n::tr("Open these conditions in Find Items to refine them")).clicked() {
                self.find_rules = self.rules_from_checked();
                self.open_panel(Panel::Find);
            }
            if ui.add_enabled(nchk > 0, egui::Button::new(crate::i18n::tr("Clear"))).clicked() {
                self.prop_checked.clear();
                self.clear_selection();
            }
        });
        if nchk > 0 {
            ui.label(RichText::new(crate::trf!("{nchk} values ticked · {} items selected", self.selected.len())).color(accent()));
        } else {
            ui.label(RichText::new(crate::i18n::tr("Tick values to select items from all models (e.g. several IFC types).")).weak().small());
        }
        ui.separator();
        let fl = self.prop_filter.trim().to_lowercase();
        let mut changed = false;
        let idx = std::mem::take(&mut self.prop_index);
        egui::ScrollArea::vertical().id_salt("proptree").auto_shrink([false, false]).show(ui, |ui| {
            if idx.cats.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("No model loaded.")).weak());
            }
            for (ci, (cat, props)) in idx.cats.iter().enumerate() {
                let cat_hit = fl.is_empty() || cat.to_lowercase().contains(&fl);
                let shown: Vec<&PropValues> = props
                    .iter()
                    .filter(|p| cat_hit || p.name.to_lowercase().contains(&fl) || p.values.iter().any(|(v, _)| v.to_lowercase().contains(&fl)))
                    .collect();
                if shown.is_empty() {
                    continue;
                }
                let checked_in_cat = self.prop_checked.iter().filter(|k| &k.0 == cat).count();
                let mut head = RichText::new(format!("{cat}  ({})", props.len())).strong();
                if checked_in_cat > 0 {
                    head = head.color(accent());
                }
                egui::CollapsingHeader::new(head).id_salt(("pc", ci)).default_open(ci == 0 || !fl.is_empty()).show(ui, |ui| {
                    for (pi, p) in shown.iter().enumerate() {
                        let prop_hit = cat_hit || p.name.to_lowercase().contains(&fl);
                        let mut ph = RichText::new(crate::trf!("{}  ({} values)", p.name, p.distinct));
                        if self.prop_checked.iter().any(|k| &k.0 == cat && k.1 == p.name) {
                            ph = ph.color(accent());
                        }
                        egui::CollapsingHeader::new(ph).id_salt(("pp", ci, pi, &p.name)).default_open(!fl.is_empty() && !prop_hit).show(ui, |ui| {
                            if p.values.is_empty() {
                                ui.label(RichText::new(crate::trf!("{} distinct values - use Find Items with 'contains'.", p.distinct)).weak().small());
                                return;
                            }
                            let vals: Vec<&(String, u32)> = p.values.iter().filter(|(v, _)| prop_hit || v.to_lowercase().contains(&fl)).collect();
                            for (k, (v, n)) in vals.iter().enumerate() {
                                if k >= 500 {
                                    ui.label(RichText::new(crate::trf!("… {} more - use the filter", vals.len() - k)).weak().small());
                                    break;
                                }
                                let key = (cat.clone(), p.name.clone(), v.clone());
                                let mut on = self.prop_checked.contains(&key);
                                if ui.checkbox(&mut on, format!("{v}   ({n})")).changed() {
                                    if on {
                                        self.prop_checked.insert(key);
                                    } else {
                                        self.prop_checked.remove(&key);
                                    }
                                    changed = true;
                                }
                            }
                        });
                    }
                });
            }
        });
        self.prop_index = idx;
        if changed {
            if self.prop_checked.is_empty() {
                self.clear_selection();
            } else {
                let rules = self.rules_from_checked();
                let ids = self.find_scoped(&rules, false);
                self.apply(Action::Select(ids, false));
            }
        }
    }

    /// The project health for the overview, computed once for the models that are open.
    fn overview_health(&mut self) -> Option<crate::health::Overview> {
        // shortcut: not computed by itself above this size, it would hold the window; the Health button does it
        const MAX_ELEMENTS: usize = 200_000;
        let key: Vec<usize> = self.loaded_models().flat_map(|(_, m)| [std::sync::Arc::as_ptr(m) as usize, m.elements.len()]).collect();
        if self.overview_health.as_ref().is_none_or(|h| h.0 != key) {
            let models: Vec<_> = self.loaded_models().map(|(i, m)| (i, &**m)).collect();
            let small = models.iter().map(|(_, m)| m.elements.len()).sum::<usize>() <= MAX_ELEMENTS;
            let rows = if small { crate::health::compute(&models) } else { Vec::new() };
            let low = rows.iter().min_by_key(|r| r.score).map(|r| (r.model.clone(), r.score));
            let v = crate::health::project_score(&rows).zip(low).map(|(p, (n, s))| (p, n, s));
            self.overview_health = Some((key, v));
        }
        self.overview_health.as_ref().and_then(|h| h.1.clone())
    }

    /// Properties without a selection: the state of the project; each line opens its panel.
    fn project_overview(&mut self, ui: &mut egui::Ui) {
        use crate::i18n::tr;
        let (n_models, n_elems) = self.loaded_models().fold((0, 0), |a, (_, m)| (a.0 + 1, a.1 + m.elements.len()));
        if n_models == 0 {
            ui.label(RichText::new(tr("Select an element in the 3D view or in the tree.")).weak());
            return;
        }
        let name = self.project_path.as_deref().map(crate::file_name).or_else(|| self.loaded_models().next().map(|(_, m)| m.name.clone())).unwrap_or_default();
        ui.add(egui::Label::new(RichText::new(&name).font(crate::theme::semibold(15.0)).color(ui.visuals().strong_text_color())).truncate());
        ui.label(RichText::new(crate::trf!("{n_models} models · {n_elems} elements")).weak());
        ui.add_space(8.0);
        let (mut total, mut open, mut critical) = (0usize, 0usize, 0usize);
        for t in &self.clash.tests {
            total += t.results.len();
            for r in t.results.iter().filter(|r| matches!(r.status, ClashStatus::New | ClashStatus::Active | ClashStatus::Reviewed)) {
                open += 1;
                critical += usize::from(t.severity(r.dist) == crate::app::Severity::ALL[0]);
            }
        }
        let issues = self.viewpoints.iter().filter(|v| !matches!(v.issue.status.to_ascii_lowercase().as_str(), "closed" | "resolved" | "done")).count();
        let failed: Option<usize> = self.check_results.as_ref().map(|r| r.iter().map(|x| x.failed.len()).sum());
        let health = self.overview_health();
        let (strong, weak, bad) = (ui.visuals().strong_text_color(), ui.visuals().weak_text_color(), crate::theme::status_bad());
        let dash = || "–".to_string();
        let line = |ui: &mut egui::Ui, num: String, title: &str, detail: String, col: Color32| -> bool {
            let (r, resp) = ui.allocate_exact_size(EV::new(ui.available_width(), 46.0), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{title}: {num}")));
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, crate::theme::RADIUS_MD, ui.visuals().widgets.hovered.weak_bg_fill);
            }
            ui.painter().text(r.left_center() + EV::new(42.0, 0.0), Align2::RIGHT_CENTER, num, crate::theme::semibold(19.0), col);
            let text = |ui: &mut egui::Ui, top: f32, t: RichText| {
                let area = Rect::from_min_max(r.min + EV::new(54.0, top), Pos2::new(r.max.x - 4.0, r.min.y + top + 18.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| ui.add(egui::Label::new(t).truncate().selectable(false).sense(Sense::hover())));
            };
            text(ui, 5.0, RichText::new(tr(title)).font(crate::theme::semibold(13.0)).color(strong));
            text(ui, 24.0, RichText::new(&detail).size(11.5).color(weak));
            resp.on_hover_text(detail).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        let clash_text = if self.clash.tests.is_empty() {
            tr("no clash test yet").to_string()
        } else if critical > 0 {
            crate::trf!("{critical} critical")
        } else {
            crate::trf!("of {total} found")
        };
        if line(ui, if self.clash.tests.is_empty() { dash() } else { open.to_string() }, "Open clashes", clash_text, if critical > 0 { bad } else { strong }) {
            self.open_panel(Panel::Clash);
        }
        if line(ui, issues.to_string(), "Open issues", crate::trf!("saved views: {}", self.viewpoints.len()), strong) {
            self.open_panel(Panel::Viewpoints);
        }
        let (score, low) = match health {
            Some((p, n, s)) => (p.to_string(), crate::trf!("lowest: {n} ({s})")),
            None => (dash(), tr("open the Dashboard for the score").to_string()),
        };
        if line(ui, score, "Model health", low, strong) {
            self.dash_open = true;
        }
        let checks = match failed {
            Some(_) => tr("failed checks").to_string(),
            None => tr("not run yet").to_string(),
        };
        if line(ui, failed.map_or_else(dash, |f| f.to_string()), "Model Checker", checks, if failed.is_some_and(|f| f > 0) { bad } else { strong }) {
            self.open_panel(Panel::Check);
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Select an element in the 3D view or in the tree.")).weak());
    }

    pub(super) fn properties_panel(&mut self, ui: &mut egui::Ui) {
        let Some(pid) = self.primary.or_else(|| self.selected.iter().next().copied()) else {
            self.project_overview(ui);
            return;
        };
        let sel: Vec<ElemId> = self.selected.iter().copied().collect();
        if sel.len() > 1 {
            ui.label(crate::trf!("{} elements selected — showing the last one.", sel.len()));
        }
        let mut acts = Vec::new();
        // the filter is right below the panel title, before any card
        let filter_id = ui.make_persistent_id("prop_filter");
        let mut filter: String = ui.data_mut(|d| d.get_temp(filter_id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::i18n::tr("🔍 Filter properties")).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        // the main action at the top, not at the bottom
        let b = egui::Button::new(RichText::new(crate::i18n::tr("🎯  Show in Model")).strong().size(13.0).color(crate::theme::on_accent())).fill(accent()).corner_radius(7.0);
        if ui.add_sized([ui.available_width(), 28.0], b).on_hover_text(crate::i18n::tr("Zoom to the selected item(s)")).clicked() {
            acts.push(Action::Focus(sel.clone()));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(crate::i18n::tr("Hide")).clicked() {
                acts.push(Action::Hide(sel.clone()));
            }
            if ui.small_button(crate::i18n::tr("Hide Unselected")).clicked() {
                acts.push(Action::Isolate(sel.clone()));
            }
            if ui.small_button(crate::i18n::tr("Focus")).clicked() {
                acts.push(Action::Focus(sel.clone()));
            }
            if sel.len() == 2 && ui.small_button(crate::i18n::tr("Min. distance")).clicked() {
                self.min_distance_selected();
            }
        });
        // ---- user data as in Navisworks: Custom > Add / Delete / Rename User Data Tab, Insert New Property
        self.user_data_ui(ui, pid, &sel);
        // appearance
        egui::CollapsingHeader::new(crate::i18n::tr("Appearance override")).default_open(false).show(ui, |ui| {
            let mut c = Color32::from_rgba_unmultiplied(self.override_color[0], self.override_color[1], self.override_color[2], 255);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Colour"));
                if egui::color_picker::color_edit_button_srgba(ui, &mut c, egui::color_picker::Alpha::Opaque).changed() {
                    self.override_color = [c.r(), c.g(), c.b(), self.override_color[3]];
                }
            });
            let mut tr = 100.0 - self.override_color[3] as f32 / 255.0 * 100.0;
            if ui.add(egui::Slider::new(&mut tr, 0.0..=90.0).text(crate::i18n::tr("Transparency %"))).changed() {
                self.override_color[3] = ((100.0 - tr) / 100.0 * 255.0) as u8;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("Apply to selection")).clicked() {
                    for id in &sel {
                        self.overrides.insert(*id, self.override_color);
                    }
                    self.colors_dirty = true;
                }
                if ui.button(crate::i18n::tr("Reset")).clicked() {
                    for id in &sel {
                        self.overrides.remove(id);
                    }
                    self.colors_dirty = true;
                }
                if ui.button(crate::i18n::tr("Reset all")).clicked() {
                    self.overrides.clear();
                    self.colors_dirty = true;
                }
            });
        });
        ui.separator();
        let Some((m, e)) = self.elem(pid) else { return };
        let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
        groups.push(("File".into(), vec![
            ("Model".into(), m.name.clone()),
            ("Path".into(), m.path.clone()),
            ("GlobalId".into(), e.guid.clone()),
            ("IFC Type".into(), e.ifc_type.clone()),
            ("Level".into(), e.storey.clone()),
        ]));
        let user_g: HashSet<(String, String)> = self.user_params.iter().map(|p| (p.group.to_string(), p.name.to_lowercase())).collect();
        for p in &e.props {
            if &*p.group == USER_GROUP || user_g.contains(&(p.group.to_string(), p.name.to_lowercase())) {
                continue;
            }
            match groups.iter_mut().find(|g| *g.0 == *p.group) {
                Some(g) => g.1.push((p.name.to_string(), p.value.to_string())),
                None => groups.push((p.group.to_string(), vec![(p.name.to_string(), p.value.to_string())])),
            }
        }
        let bb = e.aabb;
        let oz = self.origin.lock().unwrap_or_else(|e| e.into_inner()).map(|o| o.z as f32).unwrap_or(0.0);
        groups.push((
            "Geometry".into(),
            vec![
                ("Triangles".into(), e.tri_count.to_string()),
                ("Size X×Y×Z (m)".into(), format!("{:.3} × {:.3} × {:.3}", bb.size().x, bb.size().y, bb.size().z)),
                ("Elevation min / max Z (m)".into(), format!("{:.3} / {:.3}", bb.min.z + oz, bb.max.z + oz)),
            ],
        ));
        let mut copy = None;
        // compact cards, with a barely visible border
        let card_fill = ui.visuals().faint_bg_color;
        let card_stroke = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color);
        let weak = ui.visuals().weak_text_color();
        {
                egui::Frame::new().fill(card_fill).stroke(card_stroke).corner_radius(6.0).inner_margin(5.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let c = m.tri_color.get(e.tri_start as usize).copied().unwrap_or([200, 200, 200, 255]);
                        let (r, _) = ui.allocate_exact_size(EV::splat(9.0), Sense::hover());
                        ui.painter().circle_filled(r.center(), 4.5, Color32::from_rgb(c[0], c[1], c[2]));
                        let name = ui.add(egui::Label::new(RichText::new(&e.name).strong().size(16.0)).truncate());
                        name.on_hover_text(format!("{}\n{}\n{}\n{}", e.name, e.ifc_type, e.guid, m.name));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&e.ifc_type).size(12.5).strong().color(accent()));
                        if !e.storey.is_empty() {
                            ui.label(RichText::new(format!("· {}", e.storey)).small().color(weak));
                        }
                    });
                });
                let q = filter.trim().to_lowercase();
                egui::ScrollArea::vertical().id_salt("prop_scroll").auto_shrink([false, false]).min_scrolled_height(ui.available_height()).show(ui, |ui| {
                    for (gi, (g, rows)) in groups.iter().enumerate() {
                        let rows: Vec<&(String, String)> = rows.iter().filter(|(n, v)| q.is_empty() || n.to_lowercase().contains(&q) || v.to_lowercase().contains(&q) || g.to_lowercase().contains(&q)).collect();
                        if rows.is_empty() {
                            continue;
                        }
                        egui::Frame::new().fill(card_fill).stroke(card_stroke).corner_radius(6.0).inner_margin(egui::Margin { left: 6, right: 6, top: 3, bottom: 3 }).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let id = ui.make_persistent_id(("pcard", g));
                            let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
                            let open = st.is_open();
                            let head = ui.horizontal(|ui| {
                                ui.label(RichText::new(g.to_uppercase()).small().strong());
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(if open { "⏷" } else { "⏵" }).color(weak));
                                    ui.label(RichText::new(rows.len().to_string()).small().color(weak));
                                });
                            });
                            if ui.interact(head.response.rect, id.with("h"), Sense::click()).clicked() {
                                st.toggle(ui);
                            }
                            st.store(ui.ctx());
                            if open {
                                ui.add_space(2.0);
                                // a long name leaves room for the value
                                let name_w = ui.available_width() * 0.45;
                                egui::Grid::new(("pgrid", gi, g)).num_columns(2).spacing([6.0, 0.0]).show(ui, |ui| {
                                    for (n, v) in rows {
                                        ui.scope(|ui| {
                                            ui.set_max_width(name_w);
                                            ui.add(egui::Label::new(RichText::new(n).small().color(weak)).truncate());
                                        });
                                        let r = ui.add(egui::Label::new(v.as_str()).truncate().sense(Sense::click()));
                                        let r = r.on_hover_text(v.as_str());
                                        r.context_menu(|ui| {
                                            if ui.button(crate::i18n::tr("Copy value")).clicked() {
                                                copy = Some(v.clone());
                                                ui.close();
                                            }
                                        });
                                        ui.end_row();
                                    }
                                });
                            }
                        });
                        ui.add_space(2.0);
                    }
                });
        }
        ui.data_mut(|d| d.insert_temp(filter_id, filter));
        if let Some(c) = copy {
            ui.ctx().copy_text(c);
        }
        for a in acts {
            self.apply(a);
        }
    }

    pub(super) fn selector_combo(&self, ui: &mut egui::Ui, id: &str, s: &mut Selector) {
        egui::ComboBox::from_id_salt(id).width(190.0).selected_text(s.shown()).show_ui(ui, |ui| {
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.selectable_value(s, Selector { kind: SelKind::All, value: String::new() }, crate::i18n::tr("All elements"));
                ui.selectable_value(s, Selector { kind: SelKind::Selection, value: String::new() }, crate::i18n::tr("Current selection"))
                    .on_hover_text(crate::i18n::tr("Use the elements currently selected in the model / tree as this side of the test"));
                ui.separator();
                for dsc in ["Structure", "Architecture", "MEP - HVAC", "MEP - Plumbing", "MEP - Electrical"] {
                    let v = Selector { kind: SelKind::Discipline, value: dsc.to_string() };
                    let l = v.shown();
                    ui.selectable_value(s, v, l);
                }
                ui.separator();
                for (_, m) in self.loaded_models() {
                    let v = Selector { kind: SelKind::Model, value: m.name.clone() };
                    let l = v.shown();
                    ui.selectable_value(s, v, l);
                }
                if !self.sets.is_empty() {
                    ui.separator();
                }
                for set in &self.sets {
                    let v = Selector { kind: SelKind::Set, value: set.name.clone() };
                    let l = v.shown();
                    ui.selectable_value(s, v, l);
                }
                ui.separator();
                for t in &self.cache_types {
                    let v = Selector { kind: SelKind::Type, value: t.clone() };
                    let l = v.shown();
                    ui.selectable_value(s, v, l);
                }
            });
        });
    }

    /// The element's user data tabs (Navisworks: the Custom button in Properties):
    /// properties with values written on all selected elements, saved in the project.
    pub(super) fn user_data_ui(&mut self, ui: &mut egui::Ui, pid: ElemId, sel: &[ElemId]) {
        let mut tabs: Vec<(String, Vec<(String, String)>)> = self.user_tabs_of(pid);
        for t in &self.user_tabs_new {
            if !tabs.iter().any(|x| &x.0 == t) {
                tabs.push((t.clone(), Vec::new()));
            }
        }
        if !tabs.iter().any(|t| t.0 == self.user_tab) {
            self.user_tab = tabs.first().map(|t| t.0.clone()).unwrap_or_default();
        }
        let cur = self.user_tab.clone();
        let card_fill = ui.visuals().faint_bg_color;
        let card_stroke = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color);
        let weak = ui.visuals().weak_text_color();
        enum Op {
            AddTab,
            DelTab,
            Rename(String),
            Insert,
            Set(String, String),
            RenameProp(String, String),
            Del(String),
        }
        let mut ops: Vec<Op> = Vec::new();
        egui::Frame::new().fill(card_fill).stroke(card_stroke).corner_radius(8.0).inner_margin(egui::Margin { left: 10, right: 10, top: 8, bottom: 8 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(crate::i18n::tr("USER DATA")).small().strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button(crate::i18n::tr("Custom ⏷"), |ui| {
                        if ui.button(crate::i18n::tr("Add User Data Tab")).clicked() {
                            ops.push(Op::AddTab);
                            ui.close();
                        }
                        if ui.add_enabled(!cur.is_empty(), egui::Button::new(crate::i18n::tr("Delete User Data Tab"))).clicked() {
                            ops.push(Op::DelTab);
                            ui.close();
                        }
                        if ui.add_enabled(!cur.is_empty(), egui::Button::new(crate::i18n::tr("Rename User Data Tab"))).clicked() {
                            self.user_tab_rename = Some(cur.clone());
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("Insert New Property")).clicked() {
                            ops.push(Op::Insert);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button(crate::i18n::tr("📥 Import properties (Excel / CSV)…")).on_hover_text(crate::i18n::tr("Write properties onto elements from a table: one row per element, matched by GlobalId, Name or any property; every other column becomes a property")).clicked() {
                            self.request_path(Purpose::ImportUserProps);
                            ui.close();
                        }
                        if ui.button(crate::i18n::tr("📤 Export properties (Excel)…")).on_hover_text(crate::i18n::tr("One row per element (selection, or all visible) with its key - fill in values or add columns, then import")).clicked() {
                            self.request_path(Purpose::ExportUserProps);
                            ui.close();
                        }
                    });
                    if sel.len() > 1 {
                        let count = RichText::new(crate::trf!("· {} selected items", sel.len())).small().color(weak);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(count).truncate()));
                    }
                });
            });
            if tabs.is_empty() {
                ui.label(RichText::new(crate::i18n::tr("No user data. Custom › Add User Data Tab, then Insert New Property.")).small().color(weak));
                return;
            }
            // the tabs, as in Navisworks
            ui.horizontal_wrapped(|ui| {
                for (t, _) in &tabs {
                    if ui.selectable_label(*t == cur, t).clicked() {
                        self.user_tab = t.clone();
                    }
                }
            });
            if let Some(mut nm) = self.user_tab_rename.clone() {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Rename tab"));
                    let r = ui.add(egui::TextEdit::singleline(&mut nm).desired_width(150.0));
                    r.request_focus();
                    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    if ui.button("OK").clicked() || enter {
                        ops.push(Op::Rename(nm.clone()));
                    } else if ui.button(crate::i18n::tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.user_tab_rename = None;
                    } else {
                        self.user_tab_rename = Some(nm);
                    }
                });
            }
            let rows = tabs.iter().find(|t| t.0 == cur).map(|t| t.1.clone()).unwrap_or_default();
            egui::Grid::new(("udgrid", &cur)).num_columns(3).spacing([8.0, 3.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Property")).small().color(weak));
                ui.label(RichText::new(crate::i18n::tr("Value")).small().color(weak));
                ui.label("");
                ui.end_row();
                for (k, (n, v)) in rows.iter().enumerate() {
                    // the text being edited is kept between frames; it is written on Enter / leaving the field
                    let nid = egui::Id::unique(("udn", &cur, k, pid));
                    let vid = egui::Id::unique(("udv", &cur, k, pid));
                    let mut nn: String = ui.data(|d| d.get_temp(nid)).unwrap_or_else(|| n.clone());
                    let mut vv: String = ui.data(|d| d.get_temp(vid)).unwrap_or_else(|| v.clone());
                    // field width by the panel width (Properties is usually narrow)
                    let w = (ui.available_width() - 40.0).max(120.0);
                    let rn = ui.add(egui::TextEdit::singleline(&mut nn).desired_width((w * 0.42).clamp(70.0, 180.0)).hint_text(crate::i18n::tr("property")));
                    let rv = ui.add(egui::TextEdit::singleline(&mut vv).desired_width((w * 0.58).clamp(80.0, 260.0)).hint_text(crate::i18n::tr("value")));
                    if rn.has_focus() || rn.changed() {
                        ui.data_mut(|d| d.insert_temp(nid, nn.clone()));
                    }
                    if rv.has_focus() || rv.changed() {
                        ui.data_mut(|d| d.insert_temp(vid, vv.clone()));
                    }
                    if rn.lost_focus() {
                        ui.data_mut(|d| d.remove::<String>(nid));
                        if nn.trim() != n {
                            ops.push(Op::RenameProp(n.clone(), nn.trim().to_string()));
                        }
                    }
                    if rv.lost_focus() {
                        ui.data_mut(|d| d.remove::<String>(vid));
                        if vv != *v {
                            ops.push(Op::Set(n.clone(), vv.clone()));
                        }
                    }
                    if ui.small_button("✖").on_hover_text(crate::i18n::tr("Delete property")).clicked() {
                        ops.push(Op::Del(n.clone()));
                    }
                    ui.end_row();
                }
            });
            if ui.small_button(crate::i18n::tr("➕ Property")).on_hover_text(crate::i18n::tr("Insert New Property")).clicked() {
                ops.push(Op::Insert);
            }
        });
        ui.add_space(4.0);
        for op in ops {
            match op {
                Op::AddTab => {
                    let mut n = 1;
                    let name = loop {
                        let c = if n == 1 { "User Data".to_string() } else { format!("User Data {n}") };
                        if !tabs.iter().any(|t| t.0 == c) && !self.user_tabs_new.contains(&c) {
                            break c;
                        }
                        n += 1;
                    };
                    self.user_tabs_new.push(name.clone());
                    self.user_tab = name;
                }
                Op::DelTab => {
                    self.remove_user_param(sel, &cur, "");
                    self.user_tabs_new.retain(|t| *t != cur);
                    self.user_tab.clear();
                }
                Op::Rename(nm) => {
                    let nm = nm.trim().to_string();
                    if !nm.is_empty() {
                        self.rename_user_tab(sel, &cur, &nm);
                        for t in self.user_tabs_new.iter_mut() {
                            if *t == cur {
                                *t = nm.clone();
                            }
                        }
                        self.user_tab = nm;
                    }
                    self.user_tab_rename = None;
                }
                Op::Insert => {
                    let tab = if cur.is_empty() {
                        self.user_tabs_new.push("User Data".into());
                        "User Data".to_string()
                    } else {
                        cur.clone()
                    };
                    let mut k = 1;
                    let name = loop {
                        let c = if k == 1 { "New Property".to_string() } else { format!("New Property {k}") };
                        if !rows_has(&tabs, &tab, &c) {
                            break c;
                        }
                        k += 1;
                    };
                    self.set_user_prop(sel, &tab, &name, "");
                    self.user_tab = tab;
                }
                Op::Set(n, v) => {
                    self.set_user_prop(sel, &cur, &n, &v);
                }
                Op::RenameProp(o, n) => {
                    if !n.is_empty() {
                        self.rename_user_prop(sel, &cur, &o, &n);
                    }
                }
                Op::Del(n) => {
                    self.remove_user_param(sel, &cur, &n);
                }
            }
            self.refresh_caches();
        }
    }

    /// The property import window: key column, how it matches, the target tab.
    pub(super) fn prop_import_window(&mut self, ctx: &egui::Context) {
        let Some(mut imp) = self.prop_import.clone() else { return };
        let mut open = true;
        let mut run = false;
        let mut cancel = false;
        let (ok_rows, n_el) = self.prop_import_preview(&imp);
        egui::Window::new(crate::i18n::tr("📥 Import properties")).open(&mut open).collapsible(false).default_width(560.0).anchor(Align2::CENTER_CENTER, EV::ZERO).show(ctx, |ui| {
            ui.label(RichText::new(crate::file_name(&imp.path)).strong());
            let head: Vec<String> = imp.rows[imp.header].iter().map(|c| c.trim().trim_start_matches('\u{feff}').to_string()).collect();
            egui::Grid::new("pimp").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label(crate::i18n::tr("Element key column"));
                egui::ComboBox::from_id_salt("pimp_key").selected_text(head.get(imp.key_col).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                    for (i, h) in head.iter().enumerate() {
                        ui.selectable_value(&mut imp.key_col, i, h);
                    }
                });
                ui.end_row();
                ui.label(crate::i18n::tr("matches the element's"));
                let mut opts: Vec<String> = vec!["Key".into(), "GlobalId".into(), "Name".into()];
                for p in &self.cache_props {
                    if !opts.contains(p) {
                        opts.push(p.clone());
                    }
                }
                egui::ComboBox::from_id_salt("pimp_by").width(220.0).selected_text(crate::i18n::tr(&imp.match_by)).show_ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        for o in &opts {
                            let tip = match o.as_str() {
                                "Key" => "The Key column of an exported properties template (GUID, or #index for items without one)",
                                "GlobalId" => "IFC GlobalId / GUID / Revit UniqueId",
                                "Name" => "Element name",
                                _ => "Value of this property",
                            };
                            ui.selectable_value(&mut imp.match_by, o.clone(), crate::i18n::tr(o)).on_hover_text(crate::i18n::tr(tip));
                        }
                    });
                });
                ui.end_row();
                ui.label(crate::i18n::tr("Write into tab"));
                ui.add(egui::TextEdit::singleline(&mut imp.tab).desired_width(200.0));
                ui.end_row();
                ui.label("");
                ui.checkbox(&mut imp.only_selected, crate::trf!("Only the selected items ({})", self.selected.len()));
                ui.end_row();
            });
            ui.add_space(4.0);
            let props: Vec<&String> = head.iter().enumerate().filter(|(i, h)| *i != imp.key_col && !h.is_empty()).map(|(_, h)| h).collect();
            ui.label(RichText::new(crate::trf!("Properties (one per column): {}", props.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))).small());
            let total = imp.rows.len() - imp.header - 1;
            let col = if ok_rows == 0 { crate::theme::status_bad() } else { crate::theme::status_ok() };
            ui.label(RichText::new(crate::trf!("{ok_rows} of {total} rows match {n_el} elements")).strong().color(col));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(ok_rows > 0, egui::Button::new(RichText::new(crate::i18n::tr("Import")).strong())).clicked() {
                    run = true;
                }
                if ui.button(crate::i18n::tr("Cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if !open || cancel {
            self.prop_import = None;
        } else {
            self.prop_import = Some(imp);
            if run {
                self.run_prop_import();
            }
        }
    }
}
