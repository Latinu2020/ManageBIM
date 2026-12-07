//! The 2D CAD window: a DWG / DXF drawing (model space) drawn from the segments of `crate::cad2d`. Only what is on
//! screen is drawn (a grid over the segments), the ones smaller than a pixel are skipped, and the drawing is read
//! in the background. It is a window of its own: the 2D Drawing Preview of the section box is not involved.
use super::*;

impl App {
    pub(super) fn cad2d_window(&mut self, ctx: &egui::Context) {
        if !self.cad2d.open {
            return;
        }
        self.cad2d.poll();
        if self.cad2d.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        let mut open = true;
        let mut pick = false;
        let mut bring = false;
        egui::Window::new("📐 2D CAD preview (DWG / DXF)").id(egui::Id::new("cad2d_win")).open(&mut open).default_size([900.0, 600.0]).min_width(320.0).min_height(240.0).resizable(true).collapsible(false).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("📂 Open DWG / DXF…").on_hover_text("Look at a drawing before bringing it in").clicked() {
                    pick = true;
                }
                let has = self.cad2d.drawing.is_some();
                // the drawing itself belongs in the 3D view (lines, texts and properties on the plane Z = 0)
                if ui.add_enabled(has && !self.cad2d.path.is_empty(), egui::Button::new(RichText::new("➕ Bring into the 3D view").strong())).on_hover_text("Adds this drawing to the 3D scene: its lines and texts on the plane Z = 0, with their properties (Display › Lines / Text turn them off)").clicked() {
                    bring = true;
                }
                if ui.add_enabled(has, egui::Button::new("⛶ Fit")).on_hover_text("Zoom to the whole drawing (double-click the drawing does the same)").clicked() {
                    self.cad2d.fit = true;
                }
                ui.checkbox(&mut self.cad2d.show_text, "Text");
                ui.checkbox(&mut self.cad2d.light, "Light background");
                if !self.cad2d.loading.is_empty() {
                    ui.spinner();
                    ui.label(format!("Reading {}…", self.cad2d.loading));
                }
            });
            if !self.cad2d.error.is_empty() {
                ui.colored_label(Color32::from_rgb(235, 85, 85), self.cad2d.error.clone());
            }
            let Some(d) = self.cad2d.drawing.clone() else {
                if self.cad2d.loading.is_empty() {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("A quick look at a DWG or DXF drawing before it goes into the 3D view. Open a drawing, check it, then press Bring into the 3D view.").weak());
                    });
                }
                return;
            };
            ui.separator();
            // Layout with explicit rectangles: a `horizontal()` would constrain every child to a
            // single row, so the drawing area would stay small and would not grow on resize.
            let avail = ui.available_size();
            let top = ui.cursor().top();
            let row_h = (avail.y - 22.0).max(120.0); // room for the status line
            let layers_w = 190.0;
            let gap = 8.0;
            let draw_w = (avail.x - layers_w - gap).max(120.0);

            // ---- layers column (left, fixed width, full available height).
            // Everything lives inside ONE ScrollArea: widgets placed outside it would overflow
            // the window's content rect and force egui to grow the window on every frame.
            let layers_rect = egui::Rect::from_min_size(
                egui::pos2(ui.cursor().min.x, top),
                egui::vec2(layers_w, row_h),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(layers_rect), |ui| {
                ui.strong(format!("Layers ({})", d.layers.len()));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.cad2d.filter).hint_text("Filter…").desired_width(80.0));
                    if ui.small_button("All").clicked() {
                        self.cad2d.layer_on.iter_mut().for_each(|b| *b = true);
                    }
                    if ui.small_button("None").clicked() {
                        self.cad2d.layer_on.iter_mut().for_each(|b| *b = false);
                    }
                });
                let f = self.cad2d.filter.to_lowercase();
                egui::ScrollArea::vertical().id_salt("cad2d_layers").max_height(row_h).show(ui, |ui| {
                    for (i, l) in d.layers.iter().enumerate() {
                        if l.segs == 0 || (!f.is_empty() && !l.name.to_lowercase().contains(&f)) {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if let Some(on) = self.cad2d.layer_on.get_mut(i) {
                                ui.checkbox(on, "");
                            }
                            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
                            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(l.rgb[0], l.rgb[1], l.rgb[2]));
                            ui.label(RichText::new(format!("{} ({})", l.name, l.segs)).small());
                        });
                    }
                    ui.separator();
                    for (k, n) in d.counts.iter().take(8) {
                        ui.label(RichText::new(format!("{k}: {n}")).small().weak());
                    }
                });
            });

            // ---- drawing column (right, takes the remaining width and height)
            let draw_rect = egui::Rect::from_min_size(
                egui::pos2(ui.cursor().min.x + layers_w + gap, top),
                egui::vec2(draw_w, row_h),
            );
            let resp = ui.interact(draw_rect, ui.id().with("cad2d_canvas"), Sense::click_and_drag());
            self.cad2d_draw(ui, &d, draw_rect, &resp);
            let st = &self.cad2d;
            // status painted directly (no widget -> does not grow the window content rect)
            ui.painter_at(egui::Rect::from_min_size(
                egui::pos2(draw_rect.min.x, draw_rect.max.y + 2.0),
                egui::vec2(draw_w, 18.0),
            )).text(
                egui::pos2(draw_rect.min.x, draw_rect.max.y + 4.0),
                egui::Align2::LEFT_TOP,
                format!("{} segments · {} texts · drawn {} in {:.1} ms{}", d.segs.len(), d.texts.len(), st.drawn, st.ms, if d.warnings.is_empty() { String::new() } else { format!(" · ⚠ {}", d.warnings[0]) }),
                egui::FontId::proportional(11.0),
                ui.visuals().weak_text_color(),
            );
        });
        if bring {
            self.pending_drawing_import_all = true;
            let path = self.cad2d.path.clone();
            self.open_path(&path, true);
        }
        if pick {
            #[cfg(any(windows, unix))]
            if let Some(p) = rfd::FileDialog::new()
                .set_title("Open a DWG / DXF drawing")
                .add_filter("AutoCAD drawings (DWG, DXF)", &["dwg", "dxf"])
                .pick_file()
            {
                self.cad2d.start(p.to_string_lossy().to_string());
            }
        }
        self.cad2d.open = open;
    }

    fn cad2d_draw(
        &mut self,
        ui: &mut egui::Ui,
        d: &crate::cad2d::Drawing,
        area: egui::Rect,
        resp: &egui::Response,
    ) {
        let t0 = std::time::Instant::now();
        let painter = ui.painter_at(area);
        let light = self.cad2d.light;
        painter.rect_filled(
            area,
            2.0,
            if light {
                Color32::from_rgb(250, 250, 248)
            } else {
                Color32::from_rgb(24, 26, 30)
            },
        );
        let b = d.bounds;
        let (w, h) = ((b[2] - b[0]).max(1e-6), (b[3] - b[1]).max(1e-6));
        if self.cad2d.fit || self.cad2d.zoom <= 0.0 {
            self.cad2d.zoom = (area.width() / w).min(area.height() / h) * 0.95;
            self.cad2d.center = [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5];
            self.cad2d.fit = false;
        }
        // zoom around the pointer, pan with the drag
        if resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y + (i.zoom_delta() - 1.0) * 400.0);
            if scroll.abs() > 0.1 {
                let old = self.cad2d.zoom;
                let z = (old * (1.0 + scroll * 0.002)).clamp(1e-9, 1e9);
                if let Some(p) = resp.hover_pos() {
                    let c = area.center();
                    // keep the point under the cursor
                    let wx = self.cad2d.center[0] + (p.x - c.x) / old;
                    let wy = self.cad2d.center[1] - (p.y - c.y) / old;
                    self.cad2d.center[0] = wx - (p.x - c.x) / z;
                    self.cad2d.center[1] = wy + (p.y - c.y) / z;
                }
                self.cad2d.zoom = z;
            }
        }
        if resp.dragged() {
            let dl = resp.drag_delta();
            self.cad2d.center[0] -= dl.x / self.cad2d.zoom;
            self.cad2d.center[1] += dl.y / self.cad2d.zoom;
        }
        if resp.double_clicked() {
            self.cad2d.fit = true;
        }
        let z = self.cad2d.zoom;
        let c = area.center();
        let cen = self.cad2d.center;
        let to = |x: f32, y: f32| egui::pos2(c.x + (x - cen[0]) * z, c.y - (y - cen[1]) * z);
        // the visible rectangle in drawing coordinates
        let (hw, hh) = (area.width() * 0.5 / z, area.height() * 0.5 / z);
        let rect = [cen[0] - hw, cen[1] - hh, cen[0] + hw, cen[1] + hh];
        let st = &mut self.cad2d;
        st.stamp = st.stamp.wrapping_add(1).max(1);
        let mut vis = std::mem::take(&mut st.vis);
        d.grid
            .visible(rect, &mut st.seen, st.stamp, d.segs.len(), &mut vis);
        let invert = |rgb: [u8; 3]| {
            let (r, g, bl) = (rgb[0] as u32, rgb[1] as u32, rgb[2] as u32);
            let lum = (r * 3 + g * 6 + bl) / 10;
            // the colours that would vanish on the background (white on white, black on black)
            if light && lum > 215 {
                Color32::from_rgb(20, 20, 20)
            } else if !light && lum < 40 {
                Color32::from_rgb(235, 235, 235)
            } else {
                Color32::from_rgb(rgb[0], rgb[1], rgb[2])
            }
        };
        let stroke_w = 1.0_f32;
        let mut drawn = 0usize;
        let mut shapes: Vec<egui::Shape> = Vec::with_capacity(vis.len().min(400_000));
        for &i in &vis {
            let s = &d.segs[i as usize];
            if !st.layer_on.get(s.layer as usize).copied().unwrap_or(true) {
                continue;
            }
            let (p, q) = (to(s.a[0], s.a[1]), to(s.b[0], s.b[1]));
            // smaller than a pixel: nothing to see
            if (p.x - q.x).abs() < 0.6 && (p.y - q.y).abs() < 0.6 {
                continue;
            }
            shapes.push(egui::Shape::line_segment(
                [p, q],
                Stroke::new(stroke_w, invert(s.rgb)),
            ));
            drawn += 1;
            if drawn >= 600_000 {
                break;
            }
        }
        painter.extend(shapes);
        if st.show_text {
            let mut n = 0;
            for t in &d.texts {
                if !st.layer_on.get(t.layer as usize).copied().unwrap_or(true) {
                    continue;
                }
                let px = t.height * z;
                if px < 5.0
                    || t.p[0] < rect[0] - 50.0 * t.height
                    || t.p[0] > rect[2]
                    || t.p[1] < rect[1] - t.height
                    || t.p[1] > rect[3] + t.height
                {
                    continue;
                }
                let pos = to(t.p[0], t.p[1]);
                if !area.expand(200.0).contains(pos) {
                    continue;
                }
                let galley = painter.layout_no_wrap(
                    t.text.lines().next().unwrap_or("").to_string(),
                    FontId::proportional(px.min(200.0)),
                    invert(t.rgb),
                );
                let anchor = pos - egui::vec2(0.0, galley.size().y);
                if t.rot.abs() > 1e-3 {
                    painter.add(
                        egui::epaint::TextShape::new(pos, galley, invert(t.rgb)).with_angle(-t.rot),
                    );
                } else {
                    painter.galley(anchor, galley, invert(t.rgb));
                }
                n += 1;
                if n > 4000 {
                    break;
                }
            }
        }
        st.vis = vis;
        st.drawn = drawn;
        st.ms = t0.elapsed().as_secs_f32() * 1000.0;
    }
}
