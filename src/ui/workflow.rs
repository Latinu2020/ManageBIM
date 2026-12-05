//! The Workflow window: a canvas of nodes you can pan and zoom. Drag a node by its title, draw a wire from the dot on the
//! right of one node to the dot on the left of another, choose the types, levels, properties and values from the lists
//! of the model (the ▾ buttons), take the elements you selected in the model into a Selection node, then press
//! Preview (nothing changes) or Run. A workflow is saved in the library (the Workflows folder next to the scripts) or in
//! any file.

use super::*;
use crate::workflow::{split_values, Kind, NodeResult, Op, PickFrom};
use egui::emath::TSTransform;
use egui::epaint::CubicBezierShape;
use egui_phosphor::regular as P;

const W: f32 = 240.0;
const HEAD: f32 = 28.0;
const ROW: f32 = 26.0;
const MIN_ZOOM: f32 = 0.3;
const MAX_ZOOM: f32 = 2.5;

fn kind_color(k: Kind) -> Color32 {
    match k {
        Kind::Pick => Color32::from_rgb(214, 150, 20),
        Kind::Find => Color32::from_rgb(59, 130, 246),
        Kind::Filter | Kind::Limit | Kind::Sort | Kind::ExpandType => Color32::from_rgb(20, 150, 140),
        Kind::SetProperty | Kind::Color | Kind::ClearColor => Color32::from_rgb(220, 130, 40),
        Kind::Select | Kind::Zoom | Kind::Section | Kind::Viewpoint => Color32::from_rgb(120, 100, 220),
        Kind::Hide | Kind::ShowAll => Color32::from_rgb(110, 118, 130),
        Kind::Issue => Color32::from_rgb(210, 70, 70),
        Kind::Report | Kind::Count | Kind::ExportCsv => Color32::from_rgb(34, 160, 90),
    }
}

/// the height of a node: the title, a row per parameter, and the lines of its result
fn node_height(k: Kind, res: Option<&NodeResult>) -> f32 {
    let lines = res.map(|r| if r.error.is_some() { 2 } else if r.text.is_empty() { 1 } else { r.text.lines().count().min(10) + 1 }).unwrap_or(0);
    HEAD + k.rows() as f32 * ROW + 8.0 + if lines > 0 { lines as f32 * 15.0 + 8.0 } else { 0.0 }
}

impl App {
    pub(super) fn workflow_window(&mut self, ctx: &egui::Context) {
        if !self.wf_open {
            return;
        }
        let mut open = true;
        let mut run: Option<bool> = None;
        let mut add: Option<Kind> = None;
        let mut example = false;
        let mut clear = false;
        let mut save_library = false;
        let mut save_as = false;
        let mut export_rhai = false;
        let mut open_file = false;
        let mut load: Option<std::path::PathBuf> = None;
        let mut zoom: Option<f32> = None;
        let screen = ctx.screen_rect();
        egui::Window::new(crate::theme::icon_job(P::GRAPH, crate::i18n::tr("Workflow"), 15.0, ctx.style().visuals.strong_text_color()))
            .open(&mut open)
            .default_size([(screen.width() * 0.75).clamp(720.0, 1300.0), (screen.height() * 0.7).max(460.0)])
            .min_width(600.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.menu_button(crate::i18n::tr("+ Add node"), |ui| {
                        for k in Kind::ALL {
                            if ui.button(crate::i18n::tr(k.title())).on_hover_text(crate::i18n::tr(k.about())).clicked() {
                                add = Some(k);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button(crate::i18n::tr("Preview")).on_hover_text(crate::i18n::tr("Runs the finding and the filtering and says what each action would do - nothing in the model changes")).clicked() {
                        run = Some(false);
                    }
                    if ui.button(RichText::new(crate::i18n::tr("▶ Run")).strong()).on_hover_text(crate::i18n::tr("Runs the workflow: the actions change the model (properties, selection, visibility, issues)")).clicked() {
                        run = Some(true);
                    }
                    ui.separator();
                    ui.add(egui::TextEdit::singleline(&mut self.workflow.name).hint_text(crate::i18n::tr("Name of the workflow")).desired_width(150.0));
                    if ui.button(crate::i18n::tr("Save")).on_hover_text(crate::i18n::tr("Saves it in the library: the Workflows folder next to the scripts")).clicked() {
                        save_library = true;
                    }
                    if ui.button(crate::i18n::tr("Save as…")).on_hover_text(crate::i18n::tr("Saves it in a file, in any folder")).clicked() {
                        save_as = true;
                    }
                    if ui.button("Rhai").on_hover_text(crate::i18n::tr("Exports the workflow as a .rhai script: Script › Run does the same as Run here")).clicked() {
                        export_rhai = true;
                    }
                    ui.menu_button(crate::theme::icon_job(P::BOOKS, crate::i18n::tr("Library"), 13.0, ui.visuals().text_color()), |ui| {
                        let lib = self.workflow_library();
                        if lib.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("The library is empty - press Save")).weak());
                        }
                        for p in &lib {
                            let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                            if ui.button(name).clicked() {
                                load = Some(p.clone());
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button(crate::i18n::tr("Open a file…")).clicked() {
                            open_file = true;
                            ui.close_menu();
                        }
                        if ui.button(crate::i18n::tr("Open the library folder")).clicked() {
                            let d = self.workflow_library_dir();
                            let _ = std::fs::create_dir_all(&d);
                            crate::formats::open_with_system(&d);
                            ui.close_menu();
                        }
                    });
                    ui.separator();
                    if ui.small_button("−").on_hover_text(crate::i18n::tr("Zoom out (mouse wheel)")).clicked() {
                        zoom = Some(self.wf_view.1 / 1.2);
                    }
                    ui.label(format!("{:.0}%", self.wf_view.1 * 100.0));
                    let plus = ui.small_button("+");
                    if plus.on_hover_text(crate::i18n::tr("Zoom in (mouse wheel)")).clicked() {
                        zoom = Some(self.wf_view.1 * 1.2);
                    }
                    if ui.small_button(crate::i18n::tr("Fit")).on_hover_text(crate::i18n::tr("Shows the whole workflow")).clicked() {
                        self.wf_fit = true;
                    }
                    ui.separator();
                    if ui.button(crate::i18n::tr("Example")).on_hover_text(crate::i18n::tr("The walls of Level 2: find, filter, select, issue, report")).clicked() {
                        example = true;
                    }
                    if ui.button(crate::i18n::tr("Clear")).clicked() {
                        clear = true;
                    }
                });
                ui.label(RichText::new(crate::i18n::tr("Drag a node by its title; drag the background to move the canvas, the wheel zooms. Draw a wire from the dot on the right of a node to the dot on the left of the next one; click a left dot to remove the wire. The small arrows choose from what the model has. A Selection node takes the elements you selected in the model.")).small().weak());
                ui.separator();
                self.workflow_canvas(ui);
            });
        if let Some(k) = add {
            let n = self.workflow.nodes.len() as f32;
            // a new node appears in the middle of what is on screen
            let (pan, z) = (self.wf_view.0, self.wf_view.1.max(0.1));
            let at = [(self.wf_canvas[0] * 0.5 - pan[0]) / z - W * 0.5 + (n % 5.0) * 24.0, (self.wf_canvas[1] * 0.5 - pan[1]) / z - 60.0 + (n % 5.0) * 24.0];
            self.workflow.add(k, at);
            self.wf_results.clear();
        }
        if let Some(z) = zoom {
            let z = z.clamp(MIN_ZOOM, MAX_ZOOM);
            // around the middle of the canvas
            let (pan, old) = (self.wf_view.0, self.wf_view.1.max(0.1));
            let mid = [self.wf_canvas[0] * 0.5, self.wf_canvas[1] * 0.5];
            self.wf_view = ([mid[0] - (mid[0] - pan[0]) / old * z, mid[1] - (mid[1] - pan[1]) / old * z], z);
        }
        if example {
            self.workflow = crate::workflow::Graph::example();
            self.wf_results.clear();
            self.wf_fit = true;
        }
        if clear {
            self.workflow = Default::default();
            self.wf_results.clear();
        }
        if save_library {
            self.workflow_save_library();
        }
        if save_as {
            self.request_path(Purpose::SaveWorkflow);
        }
        if export_rhai {
            self.request_path(Purpose::ExportWorkflowRhai);
        }
        if open_file {
            self.request_path(Purpose::OpenWorkflow);
        }
        if let Some(p) = load {
            self.workflow_open(&p.to_string_lossy());
        }
        if let Some(id) = self.wf_take.take() {
            self.workflow_take_selection(id);
        }
        if let Some(id) = self.wf_show.take() {
            self.workflow_show_pick(id);
        }
        if let Some(apply) = run {
            self.workflow_run(apply);
        }
        self.workflow_picker(ctx);
        if !open {
            self.wf_open = false;
            self.wf_picker = None;
        }
    }

    fn workflow_canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(ui.available_size().max(egui::vec2(300.0, 200.0)), Sense::hover());
        self.wf_canvas = [rect.width(), rect.height()];
        let mut view = self.wf_view;
        // the whole workflow in view
        if self.wf_fit {
            self.wf_fit = false;
            if self.workflow.nodes.is_empty() {
                view = ([40.0, 30.0], 1.0);
            } else {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for n in &self.workflow.nodes {
                    let h = node_height(n.kind, self.wf_results.get(&n.id));
                    x0 = x0.min(n.pos[0]);
                    y0 = y0.min(n.pos[1]);
                    x1 = x1.max(n.pos[0] + W);
                    y1 = y1.max(n.pos[1] + h);
                }
                let z = ((rect.width() - 60.0) / (x1 - x0).max(1.0)).min((rect.height() - 60.0) / (y1 - y0).max(1.0)).clamp(MIN_ZOOM, 1.0);
                view = ([30.0 - x0 * z + (rect.width() - 60.0 - (x1 - x0) * z).max(0.0) * 0.5, 30.0 - y0 * z + (rect.height() - 60.0 - (y1 - y0) * z).max(0.0) * 0.5], z);
            }
        }
        let tf = TSTransform::new(rect.min.to_vec2() + egui::vec2(view.0[0], view.0[1]), view.1);
        let inv = tf.inverse();
        let local = inv * rect;
        // The nodes live in an Area (egui finds the widgets under the pointer only in areas) that is scaled and moved by
        // the transform, directly above the Workflow window: their widgets scale with it and take the clicks.
        let ctx = ui.ctx().clone();
        let parent = ui.layer_id();
        let area_id = ui.id().with("wf_area");
        let inner = egui::Area::new(area_id).order(egui::Order::Middle).fixed_pos(local.min).constrain(false).movable(false).show(&ctx, |aui| {
            aui.set_clip_rect(local);
            // the background: drag it to move the canvas, the wheel scrolls, Ctrl + wheel zooms
            let bg = aui.interact(local, area_id.with("bg"), Sense::click_and_drag());
            // the nodes are drawn in a child, so the area is exactly the visible canvas (a node outside it does not
            // cover the toolbar)
            let mut cui = aui.new_child(egui::UiBuilder::new().max_rect(local));
            cui.set_clip_rect(local);
            self.workflow_nodes(&mut cui, local, view.1, inv);
            aui.expand_to_include_rect(local);
            bg
        });
        ctx.set_transform_layer(inner.response.layer_id, tf);
        ctx.set_sublayer(parent, inner.response.layer_id);
        let bg = inner.inner;
        if bg.hovered() {
            // the wheel zooms around the pointer, like Dynamo or Grasshopper (Ctrl + wheel and a pinch too); the canvas
            // moves by dragging its background
            let (zd, s) = ctx.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
            let f = zd * (s.y * 0.0015).exp();
            if let Some(p) = ctx.input(|i| i.pointer.hover_pos()) {
                if (f - 1.0).abs() > 1e-4 {
                    let z = (view.1 * f).clamp(MIN_ZOOM, MAX_ZOOM);
                    let loc = [(p.x - rect.min.x - view.0[0]) / view.1, (p.y - rect.min.y - view.0[1]) / view.1];
                    view = ([p.x - rect.min.x - loc[0] * z, p.y - rect.min.y - loc[1] * z], z);
                }
            }
        }
        if bg.dragged() {
            // the drag is in screen points, like the pan
            let d = bg.drag_delta() * view.1;
            view.0 = [view.0[0] + d.x, view.0[1] + d.y];
        }
        self.wf_view = view;
    }

    /// The nodes, the wires and the grid, in canvas units (the area of the canvas scales them).
    fn workflow_nodes(&mut self, ui: &mut egui::Ui, local: Rect, zoom: f32, inv: TSTransform) {
        let painter = ui.painter().clone();
        // a grid
        let grid = ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.35);
        let mut x = (local.left() / 40.0).floor() * 40.0;
        while x < local.right() {
            painter.line_segment([Pos2::new(x, local.top()), Pos2::new(x, local.bottom())], Stroke::new(1.0_f32 / zoom.max(0.5), grid));
            x += 40.0;
        }
        let mut y = (local.top() / 40.0).floor() * 40.0;
        while y < local.bottom() {
            painter.line_segment([Pos2::new(local.left(), y), Pos2::new(local.right(), y)], Stroke::new(1.0_f32 / zoom.max(0.5), grid));
            y += 40.0;
        }
        // the geometry of every node
        struct Geo {
            id: u32,
            kind: Kind,
            rect: Rect,
            input: Pos2,
            output: Pos2,
        }
        let geos: Vec<Geo> = self
            .workflow
            .nodes
            .iter()
            .map(|n| {
                let rect = Rect::from_min_size(Pos2::new(n.pos[0], n.pos[1]), egui::vec2(W, node_height(n.kind, self.wf_results.get(&n.id))));
                Geo { id: n.id, kind: n.kind, rect, input: Pos2::new(rect.left(), rect.top() + HEAD * 0.5), output: Pos2::new(rect.right(), rect.top() + HEAD * 0.5) }
            })
            .collect();
        let find = |id: u32| geos.iter().find(|g| g.id == id);
        let wire = |painter: &egui::Painter, a: Pos2, b: Pos2, col: Color32| {
            let d = ((b.x - a.x).abs() * 0.5).clamp(40.0, 160.0);
            painter.add(egui::Shape::CubicBezier(CubicBezierShape::from_points_stroke([a, a + egui::vec2(d, 0.0), b - egui::vec2(d, 0.0), b], false, Color32::TRANSPARENT, Stroke::new(2.5_f32, col))));
        };
        for (a, b) in &self.workflow.links {
            if let (Some(ga), Some(gb)) = (find(*a), find(*b)) {
                let failed = self.wf_results.get(b).is_some_and(|r| r.error.is_some());
                wire(&painter, ga.output, gb.input, if failed { Color32::from_rgb(210, 70, 70) } else { kind_color(ga.kind) });
            }
        }
        let mut moves: Vec<(u32, egui::Vec2)> = Vec::new();
        let mut remove: Option<u32> = None;
        let mut unlink: Option<u32> = None;
        let mut link_to: Option<(u32, u32)> = None;
        let mut edited = false;
        // the pointer in the canvas (the input of egui is in screen points)
        let pointer = ui.input(|i| i.pointer.interact_pos()).map(|p| inv * p);
        for g in &geos {
            let col = kind_color(g.kind);
            let fill = ui.visuals().window_fill();
            painter.rect_filled(g.rect, 8.0, fill);
            painter.rect_stroke(g.rect, 8.0, Stroke::new(1.5_f32, col));
            let head = Rect::from_min_size(g.rect.min, egui::vec2(W, HEAD));
            painter.rect_filled(head, egui::Rounding { nw: 8.0, ne: 8.0, sw: 0.0, se: 0.0 }, col);
            painter.text(head.left_center() + egui::vec2(14.0, 0.0), Align2::LEFT_CENTER, crate::i18n::tr(g.kind.title()), FontId::proportional(13.5), Color32::WHITE);
            // move: the title (the drag is in screen points: divided by the zoom it is canvas units)
            let drag = ui.interact(Rect::from_min_max(head.min + egui::vec2(10.0, 0.0), head.max - egui::vec2(46.0, 0.0)), ui.id().with(("wf_head", g.id)), Sense::drag());
            if drag.dragged() {
                moves.push((g.id, drag.drag_delta() / zoom));
            }
            drag.on_hover_text(crate::i18n::tr(g.kind.about()));
            let x_rect = Rect::from_center_size(head.right_center() - egui::vec2(34.0, 0.0), egui::vec2(18.0, 18.0));
            if ui.put(x_rect, egui::Button::new(RichText::new("×").color(Color32::WHITE)).frame(false)).clicked() {
                remove = Some(g.id);
            }
            let Some(node) = self.workflow.nodes.iter_mut().find(|n| n.id == g.id) else { continue };
            if g.kind == Kind::Pick {
                // the Selection node: the elements you selected in the model
                if node.params.is_empty() {
                    node.params.push(String::new());
                }
                let n = split_values(&node.params[0]).len();
                let row0 = Rect::from_min_size(g.rect.min + egui::vec2(10.0, HEAD + 4.0), egui::vec2(W - 20.0, ROW - 4.0));
                painter.text(row0.left_center(), Align2::LEFT_CENTER, if n == 0 { crate::i18n::tr("Nothing taken yet").to_string() } else { format!("{n} {}", crate::i18n::tr("elements taken")) }, FontId::proportional(12.0), ui.visuals().weak_text_color());
                let row1 = Rect::from_min_size(g.rect.min + egui::vec2(10.0, HEAD + 4.0 + ROW), egui::vec2(W - 20.0, ROW - 4.0));
                let (b1, b2) = (Rect::from_min_size(row1.min, egui::vec2(132.0, row1.height())), Rect::from_min_size(row1.min + egui::vec2(138.0, 0.0), egui::vec2(row1.width() - 138.0, row1.height())));
                if ui.put(b1, egui::Button::new(crate::i18n::tr("Take selection"))).on_hover_text(crate::i18n::tr("Select elements in the model with the mouse (click, or a window), then press this: they are kept in the node")).clicked() {
                    self.wf_take = Some(g.id);
                }
                if ui.put(b2, egui::Button::new(crate::i18n::tr("Show"))).on_hover_text(crate::i18n::tr("Selects them in the model again")).clicked() {
                    self.wf_show = Some(g.id);
                }
            }
            for (i, prm) in g.kind.params().iter().enumerate() {
                let row = Rect::from_min_size(g.rect.min + egui::vec2(10.0, HEAD + 4.0 + i as f32 * ROW), egui::vec2(W - 20.0, ROW - 4.0));
                let (lab, val) = (Rect::from_min_size(row.min, egui::vec2(86.0, row.height())), Rect::from_min_max(row.min + egui::vec2(90.0, 0.0), row.max));
                painter.text(lab.left_center(), Align2::LEFT_CENTER, crate::i18n::tr(prm.label), FontId::proportional(11.5), ui.visuals().weak_text_color());
                if node.params.len() <= i {
                    node.params.resize(g.kind.params().len(), String::new());
                }
                if !prm.opts.is_empty() {
                    let cur = node.params[i].clone();
                    egui::ComboBox::from_id_salt(("wf_opt", g.id, i)).width(val.width() - 8.0).selected_text(if cur.is_empty() { prm.opts[0].to_string() } else { cur }).show_ui(&mut ui.new_child(egui::UiBuilder::new().max_rect(val).layout(*ui.layout())), |ui| {
                        for o in prm.opts {
                            if ui.selectable_label(node.params[i] == *o, *o).clicked() {
                                node.params[i] = o.to_string();
                                edited = true;
                            }
                        }
                    });
                } else if prm.pick != PickFrom::None {
                    // a text with a ▾ that chooses from what the model has
                    let (t, b) = (Rect::from_min_max(val.min, val.max - egui::vec2(24.0, 0.0)), Rect::from_min_size(val.max - egui::vec2(22.0, val.height()), egui::vec2(22.0, val.height())));
                    let r = ui.put(t, egui::TextEdit::singleline(&mut node.params[i]).hint_text(prm.hint).font(FontId::proportional(12.0)));
                    edited |= r.changed();
                    let open = self.wf_picker == Some((g.id, i));
                    if ui.put(b, egui::Button::new(crate::theme::icon_job(P::CARET_DOWN, "", 12.0, ui.visuals().text_color())).selected(open)).on_hover_text(crate::i18n::tr("Choose from the lists of the model")).clicked() {
                        self.wf_picker = if open { None } else { Some((g.id, i)) };
                        self.wf_filter.clear();
                    }
                } else {
                    let r = ui.put(val, egui::TextEdit::singleline(&mut node.params[i]).hint_text(prm.hint).font(FontId::proportional(12.0)));
                    edited |= r.changed();
                }
            }
            // the result of the last run
            if let Some(r) = self.wf_results.get(&g.id) {
                let mut y = g.rect.top() + HEAD + g.kind.rows() as f32 * ROW + 10.0;
                if let Some(e) = &r.error {
                    painter.text(Pos2::new(g.rect.left() + 12.0, y), Align2::LEFT_TOP, format!("⚠ {e}"), FontId::proportional(11.5), Color32::from_rgb(235, 90, 80));
                } else {
                    painter.text(Pos2::new(g.rect.left() + 12.0, y), Align2::LEFT_TOP, format!("{} {}", r.count, crate::i18n::tr("elements")), FontId::proportional(12.5), col);
                    y += 15.0;
                    for l in r.text.lines().take(10) {
                        painter.text(Pos2::new(g.rect.left() + 12.0, y), Align2::LEFT_TOP, l, FontId::proportional(11.0), ui.visuals().weak_text_color());
                        y += 15.0;
                    }
                }
            }
            // the ports
            if g.kind.has_input() {
                let r = Rect::from_center_size(g.input, egui::vec2(18.0, 18.0));
                let resp = ui.interact(r, ui.id().with(("wf_in", g.id)), Sense::click());
                let linked = self.workflow.input_of(g.id).is_some();
                painter.circle_filled(g.input, 6.5, if linked { col } else { fill });
                painter.circle_stroke(g.input, 6.5, Stroke::new(2.0_f32, col));
                if resp.clicked() && linked {
                    unlink = Some(g.id);
                }
                resp.on_hover_text(crate::i18n::tr("The elements come in here - click to remove the wire"));
            }
            let r = Rect::from_center_size(g.output, egui::vec2(18.0, 18.0));
            let resp = ui.interact(r, ui.id().with(("wf_out", g.id)), Sense::drag());
            painter.circle_filled(g.output, 6.5, col);
            painter.circle_stroke(g.output, 6.5, Stroke::new(2.0_f32, Color32::WHITE));
            if resp.drag_started() {
                self.wf_link = Some(g.id);
            }
            if resp.drag_stopped() {
                if let (Some(from), Some(p)) = (self.wf_link.take(), pointer) {
                    // the node whose input is under the pointer (the whole node counts)
                    if let Some(to) = geos.iter().filter(|t| t.kind.has_input() && t.id != from).find(|t| t.input.distance(p) < 22.0 || t.rect.contains(p)) {
                        link_to = Some((from, to.id));
                    }
                }
            }
            resp.on_hover_text(crate::i18n::tr("Drag to the next node to connect"));
        }
        if let (Some(from), Some(p)) = (self.wf_link, pointer) {
            if let Some(g) = find(from) {
                wire(&painter, g.output, p, kind_color(g.kind).gamma_multiply(0.7));
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.wf_link = None;
        }
        for (id, d) in moves {
            if let Some(n) = self.workflow.nodes.iter_mut().find(|n| n.id == id) {
                n.pos = [n.pos[0] + d.x, n.pos[1] + d.y];
            }
        }
        if let Some(id) = unlink {
            self.workflow.disconnect_input(id);
            self.wf_results.clear();
        }
        if let Some((a, b)) = link_to {
            if self.workflow.connect(a, b) {
                self.wf_results.clear();
            }
        }
        if let Some(id) = remove {
            self.workflow.remove(id);
            self.wf_results.clear();
            if self.wf_picker.is_some_and(|p| p.0 == id) {
                self.wf_picker = None;
            }
        }
        if edited {
            self.wf_results.clear();
        }
        if self.workflow.nodes.is_empty() {
            painter.text(local.center(), Align2::CENTER_CENTER, crate::i18n::tr("Empty - press Example, or Add node"), FontId::proportional(15.0), ui.visuals().weak_text_color());
        }
    }

    /// The list of the model for the parameter being edited: check the values, or build a property rule.
    fn workflow_picker(&mut self, ctx: &egui::Context) {
        let Some((node, idx)) = self.wf_picker else { return };
        let Some((kind, param)) = self.workflow.node(node).map(|n| (n.kind, n.params.get(idx).cloned().unwrap_or_default())) else {
            self.wf_picker = None;
            return;
        };
        let Some(pick) = kind.params().get(idx).map(|p| p.pick) else {
            self.wf_picker = None;
            return;
        };
        self.workflow_scan();
        let Some(scan) = self.wf_scan.clone() else { return };
        let mut open = true;
        let mut new_text: Option<String> = None;
        let mut filter = std::mem::take(&mut self.wf_filter);
        let title = match pick {
            PickFrom::Types => crate::i18n::tr("Choose the types"),
            PickFrom::Levels => crate::i18n::tr("Choose the levels"),
            PickFrom::Props => crate::i18n::tr("Choose the property"),
            _ => crate::i18n::tr("Property rule"),
        };
        // in front of the canvas of nodes (a layer of the Workflow window)
        egui::Window::new(title).id(egui::Id::new("wf_picker")).order(egui::Order::Foreground).open(&mut open).default_size([360.0, 460.0]).resizable(true).collapsible(false).show(ctx, |ui| {
            ui.add(egui::TextEdit::singleline(&mut filter).hint_text(crate::i18n::tr("🔍 Filter the list")).desired_width(f32::INFINITY));
            let f = filter.to_lowercase();
            let list = |ui: &mut egui::Ui, items: &[(String, usize)], chosen: &[String]| -> Option<Vec<String>> {
                let mut now: Vec<String> = chosen.to_vec();
                let mut changed = false;
                egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (v, n) in items.iter().filter(|(v, _)| f.is_empty() || v.to_lowercase().contains(&f)).take(600) {
                        let mut on = now.iter().any(|c| c.eq_ignore_ascii_case(v));
                        if ui.checkbox(&mut on, format!("{v}   ({n})")).changed() {
                            if on {
                                now.push(v.clone());
                            } else {
                                now.retain(|c| !c.eq_ignore_ascii_case(v));
                            }
                            changed = true;
                        }
                    }
                });
                changed.then_some(now)
            };
            match pick {
                PickFrom::Types | PickFrom::Levels => {
                    let items = if pick == PickFrom::Types { &scan.types } else { &scan.levels };
                    ui.label(RichText::new(format!("{} {}", items.len(), crate::i18n::tr("in the model"))).small().weak());
                    if let Some(v) = list(ui, items, &split_values(&param)) {
                        new_text = Some(v.join("; "));
                    }
                    if ui.small_button(crate::i18n::tr("Clear")).clicked() {
                        new_text = Some(String::new());
                    }
                }
                PickFrom::Props => {
                    let mut items: Vec<(String, usize)> = ["Name", "Type", "Level", "GUID"].iter().map(|s| (s.to_string(), 0)).collect();
                    items.extend(scan.props.iter().cloned());
                    ui.label(RichText::new(crate::i18n::tr("The property to use - click one")).small().weak());
                    egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                        for (p, n) in items.iter().filter(|(p, _)| f.is_empty() || p.to_lowercase().contains(&f)).take(600) {
                            let label = if *n > 0 { format!("{p}   ({n})") } else { p.clone() };
                            if ui.selectable_label(param.eq_ignore_ascii_case(p), label).clicked() {
                                new_text = Some(p.clone());
                            }
                        }
                    });
                }
                _ => {
                    // the rule: the property, the operator, the values
                    let rule = crate::workflow::parse_rule(&param);
                    let (prop, op, vals) = match &rule {
                        Some(r) => (r.prop.clone(), r.op.clone(), split_values(&r.value)),
                        None => (String::new(), Op::Eq, Vec::new()),
                    };
                    let build = |p: &str, o: &Op, v: &[String]| format!("{p} {} {}", match o { Op::Eq => "=", Op::Ne => "!=", Op::Contains => "~" }, v.join("; ")).trim_end().to_string();
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Property"));
                        ui.label(RichText::new(if prop.is_empty() { "-".to_string() } else { prop.clone() }).strong());
                        egui::ComboBox::from_id_salt("wf_op").width(110.0).selected_text(match op { Op::Eq => crate::i18n::tr("is"), Op::Ne => crate::i18n::tr("is not"), Op::Contains => crate::i18n::tr("contains") }).show_ui(ui, |ui| {
                            for (o, l) in [(Op::Eq, "is"), (Op::Ne, "is not"), (Op::Contains, "contains")] {
                                if ui.selectable_label(op == o, crate::i18n::tr(l)).clicked() && !prop.is_empty() {
                                    new_text = Some(build(&prop, &o, &vals));
                                }
                            }
                        });
                    });
                    ui.label(RichText::new(crate::i18n::tr("Properties of the model - click one, then check its values (none checked = the elements that have no value)")).small().weak());
                    // the properties: Name, Type, Level, GUID and the ones of the model
                    let mut items: Vec<(String, usize)> = ["Name", "Type", "Level", "GUID"].iter().map(|s| (s.to_string(), 0)).collect();
                    items.extend(scan.props.iter().cloned());
                    egui::ScrollArea::vertical().id_salt("wf_props").max_height(150.0).auto_shrink([false, true]).show(ui, |ui| {
                        for (p, n) in items.iter().filter(|(p, _)| f.is_empty() || p.to_lowercase().contains(&f)).take(500) {
                            let label = if *n > 0 { format!("{p}   ({n})") } else { p.clone() };
                            if ui.selectable_label(prop.eq_ignore_ascii_case(p), label).clicked() {
                                new_text = Some(build(p, &op, &[]));
                            }
                        }
                    });
                    if !prop.is_empty() {
                        ui.separator();
                        let values = scan.values_of(&prop);
                        if values.is_empty() {
                            ui.label(RichText::new(crate::i18n::tr("This property has too many values (or none) to list: write the value in the node.")).small().weak());
                        } else if let Some(v) = list(ui, values, &vals) {
                            new_text = Some(build(&prop, &op, &v));
                        }
                    }
                    if ui.small_button(crate::i18n::tr("Clear")).clicked() {
                        new_text = Some(String::new());
                    }
                }
            }
        });
        self.wf_filter = filter;
        if let Some(t) = new_text {
            if let Some(n) = self.workflow.nodes.iter_mut().find(|n| n.id == node) {
                if n.params.len() <= idx {
                    n.params.resize(kind.params().len(), String::new());
                }
                n.params[idx] = t;
            }
            self.wf_results.clear();
        }
        if !open {
            self.wf_picker = None;
        }
    }
}
