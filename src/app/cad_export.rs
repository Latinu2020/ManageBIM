//! DXF export of cuts and sheets: layers, hatches, text fitting, grid and level annotations.

use super::*;

/// the DXF layer name for an element type (without characters forbidden in AutoCAD)
pub fn cad_layer(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let t = t.trim().to_string();
    if t.is_empty() {
        "Model".into()
    } else {
        t
    }
}

/// DXF R12 with lines on layers (a different AutoCAD color per layer), units: meters
pub fn cut_dxf(segs: &[(String, [f64; 4])]) -> String {
    cut_dxf_layers(segs, &[])
}

/// like `cut_dxf`, with extra layers defined in the table (e.g. for texts added afterwards)
pub fn cut_dxf_layers(segs: &[(String, [f64; 4])], extra: &[&str]) -> String {
    let mut layers: Vec<&str> = segs
        .iter()
        .map(|s| s.0.as_str())
        .chain(extra.iter().copied())
        .collect();
    layers.sort();
    layers.dedup();
    // LTYPE table: solid +Hidden (dashed) for the „BEHIND" layer
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n");
    s.push_str("0\nTABLE\n2\nLTYPE\n70\n2\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n0\nLTYPE\n2\nHIDDEN\n70\n0\n3\nHidden line __ __\n72\n65\n73\n2\n40\n1.0\n49\n0.5\n74\n0\n49\n-0.5\n74\n0\n0\nENDTAB\n");
    s.push_str("0\nTABLE\n2\nLAYER\n");
    s.push_str(&format!("70\n{}\n", layers.len()));
    for l in layers.iter() {
        let behind = l.eq_ignore_ascii_case("BEHIND") || l.eq_ignore_ascii_case("HIDDEN");
        // the level lines: dashed, like on the screen and in the PDF
        let ltype = if behind || l.eq_ignore_ascii_case("LEVELS") {
            "HIDDEN"
        } else {
            "CONTINUOUS"
        };
        // 27.11: technical drawing palette (Inventor style), not random colors:
        //   7 = white/black (context), 8 = gray, 5 = blue, 1 = red (accents).
        let lower = l.to_ascii_lowercase();
        let color = if behind {
            8
        } else if lower.starts_with("clash_") {
            // Clash Map markers / legend: AutoCAD colour index per status
            match lower.as_str() {
                "clash_new" => 1,      // red
                "clash_active" => 30,  // orange
                "clash_reviewed" => 5, // blue
                "clash_approved" => 3, // green
                "clash_resolved" => 8, // grey
                "clash_selected" => 2, // yellow
                _ => 7,
            }
        } else {
            match lower.as_str() {
                "dims" | "dims_text" => 5,                      // dimensions: blue
                "sheet" | "sheet_text" => 7,                    // border / title block: black
                "tags" => 1,                                    // labels: subtle red
                "cloud" => 8,                                   // point cloud dots: grey
                "levels" | "level_marks" | "levels_text" => 94, // levels: dark green, no other layer has it
                "hatch" | "grids" | "grid_text" => 8,           // hatch, grids: gray
                _ => 7,                                         // the cut and the elements: black
            }
        };
        s.push_str(&format!(
            "0\nLAYER\n2\n{l}\n70\n0\n62\n{color}\n6\n{ltype}\n"
        ));
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (l, p) in segs {
        s.push_str(&format!(
            "0\nLINE\n8\n{l}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n11\n{:.4}\n21\n{:.4}\n31\n0.0\n",
            p[0], p[1], p[2], p[3]
        ));
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// The cut lines placed on a sheet (A3 / A2 / A1 / A0, millimeters) at the chosen or automatic scale
/// (the largest standard scale at which it fits), with border and the editable title block.
/// `segs` are in meters (real coordinates). Returns the DXF and the scale (1:N).
pub fn cut_sheet_dxf(
    segs: &[(String, [f64; 4])],
    tb: &crate::pdf::TitleBlock,
    project: &str,
    title: &str,
    date: &str,
) -> (String, u32) {
    cut_sheet_dxf_annot(segs, &[], tb, project, title, date)
}

/// The drawing order of a 2D layer (the same in the 2D preview, the Multi-view, the clash map and the PDF):
/// 0 fine lines (point cloud dots, hatch, grids, levels, dimensions), 1 hidden, 2 visible, 3 the cut outline - the
/// thick lines come last and stay on top. A layer not listed here is a cut outline.
pub fn layer_rank(l: &str) -> u8 {
    // called for every line of a drawing: no allocation
    let is = |names: &[&str]| names.iter().any(|n| l.eq_ignore_ascii_case(n));
    if is(&["VISIBLE"]) {
        2
    } else if is(&["CLOUD", "HATCH", "GRIDS", "LEVELS", "LEVEL_MARKS", "DIMS", "LEADERS"]) {
        0
    } else if is(&["HIDDEN", "BEHIND"]) {
        1
    } else {
        3
    }
}

/// Fits the lines AND the texts of a drawing in an area: `size(t)` = a text's width and height in the output units
/// (screen pixels, PDF points), `fit(w, h)` = output units per metre that make a w x h m drawing fit. Returns the
/// extent in metres and the units per metre. A few rounds: as the drawing shrinks, a text covers more metres.
pub fn fit_with_texts(
    segs: &[(String, [f64; 4])],
    texts: &[CadText],
    size: impl Fn(&CadText) -> (f64, f64),
    fit: impl Fn(f64, f64) -> f64,
) -> ([f64; 4], f64) {
    let mut g = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (_, p) in segs {
        g = [
            g[0].min(p[0]).min(p[2]),
            g[1].min(p[1]).min(p[3]),
            g[2].max(p[0]).max(p[2]),
            g[3].max(p[1]).max(p[3]),
        ];
    }
    if g[0] > g[2] {
        return ([0.0, 0.0, 1.0, 1.0], fit(1.0, 1.0));
    }
    let mut sc = fit((g[2] - g[0]).max(1e-3), (g[3] - g[1]).max(1e-3));
    let mut b = g;
    for _ in 0..16 {
        b = g;
        for t in texts {
            let (w, h) = size(t);
            let (w, h) = (w / sc, h / sc);
            let (s, c) = t.rot.to_radians().sin_cos();
            // the text box from its bottom-left corner, turned by its angle
            for (dx, dy) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
                let (x, y) = (t.x + dx * c - dy * s, t.y + dx * s + dy * c);
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        let next = fit((b[2] - b[0]).max(1e-3), (b[3] - b[1]).max(1e-3));
        let done = (next - sc).abs() <= sc * 1e-3;
        sc = next;
        if done {
            break;
        }
    }
    (b, sc)
}

/// The sheet scale (1:N) and the extent in metres of the lines AND the texts: the largest standard scale at which
/// everything fits in the drawing area of the sheet (or the scale set in the title block).
pub fn sheet_fit(
    segs: &[(String, [f64; 4])],
    texts: &[CadText],
    tb: &crate::pdf::TitleBlock,
) -> (u32, [f64; 4]) {
    let (sw, sh) = crate::pdf::paper_mm(&tb.paper);
    let (aw, ah) = (sw - 30.0, sh - 20.0 - 48.0 - 10.0);
    let size = |t: &CadText| (t.s.chars().count() as f64 * t.mm * 0.8, t.mm);
    let scale = if tb.scale > 0 {
        tb.scale
    } else {
        // mm of paper per metre that would just fit, then the standard scale at or under it
        let (_, f) = fit_with_texts(segs, texts, size, |w, h| (aw / w).min(ah / h));
        crate::pdf::SCALES
            .into_iter()
            .find(|n| 1000.0 / *n as f64 <= f * (1.0 + 1e-9))
            .unwrap_or(10000)
    };
    let (b, _) = fit_with_texts(segs, texts, size, |_, _| 1000.0 / scale as f64);
    (scale, b)
}

/// like `cut_sheet_dxf`, plus the plan texts (labels, dimensions, grids, levels) moved onto the sheet (height in paper mm).
pub fn cut_sheet_dxf_annot(
    segs: &[(String, [f64; 4])],
    texts: &[CadText],
    tb: &crate::pdf::TitleBlock,
    project: &str,
    title: &str,
    date: &str,
) -> (String, u32) {
    let (sw, sh) = crate::pdf::paper_mm(&tb.paper);
    const MARGIN: f64 = 10.0;
    const TB_W: f64 = 185.0;
    const TB_H: f64 = 48.0;
    // drawing area: the sheet without margins and without the title block strip
    let (aw, ah) = (sw - 2.0 * MARGIN - 10.0, sh - 2.0 * MARGIN - TB_H - 10.0);
    // the drawing at 1:N on the paper (mm), centred with its texts, so the labels stay inside the frame
    let (scale, [x0, y0, x1, y1]) = sheet_fit(segs, texts, tb);
    let k = 1000.0 / scale as f64;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (ox, oy) = (MARGIN + 5.0 + aw / 2.0, MARGIN + TB_H + 5.0 + ah / 2.0);
    let mut out: CadSegs = segs
        .iter()
        .map(|(l, p)| {
            (
                l.clone(),
                [
                    ox + (p[0] - cx) * k,
                    oy + (p[1] - cy) * k,
                    ox + (p[2] - cx) * k,
                    oy + (p[3] - cy) * k,
                ],
            )
        })
        .collect();
    let mut line = |a: f64, b: f64, c: f64, d: f64| out.push(("SHEET".to_string(), [a, b, c, d]));
    let rect = |l: &mut dyn FnMut(f64, f64, f64, f64), a: f64, b: f64, c: f64, d: f64| {
        l(a, b, c, b);
        l(c, b, c, d);
        l(c, d, a, d);
        l(a, d, a, b);
    };
    rect(&mut line, 0.0, 0.0, sw, sh);
    rect(&mut line, MARGIN, MARGIN, sw - MARGIN, sh - MARGIN);
    // the title block: bottom right, 185 x 48 mm - company / project | title | drawn, checked | date, rev | scale | no
    let (tx, ty) = (sw - MARGIN - TB_W, MARGIN);
    let r = sw - MARGIN;
    rect(&mut line, tx, ty, r, ty + TB_H);
    line(tx, ty + 34.0, r, ty + 34.0);
    line(tx, ty + 22.0, r, ty + 22.0);
    line(tx, ty + 11.0, r, ty + 11.0);
    line(tx + 120.0, ty, tx + 120.0, ty + 22.0);
    line(tx + 150.0, ty, tx + 150.0, ty + 22.0);
    let mut extra: Vec<&str> = vec!["SHEET_TEXT"];
    extra.extend(texts.iter().map(|t| t.layer.as_str()));
    let mut dxf = cut_dxf_layers(&out, &extra);
    let plan_txt: String = texts
        .iter()
        .map(|t| {
            CadText {
                x: ox + (t.x - cx) * k,
                y: oy + (t.y - cy) * k,
                ..t.clone()
            }
            .dxf(1.0)
        })
        .collect();
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &plan_txt);
    }
    let txt = |x: f64, y: f64, hgt: f64, s: &str| {
        format!(
            "0\nTEXT\n8\nSHEET_TEXT\n10\n{x:.2}\n20\n{y:.2}\n30\n0.0\n40\n{hgt:.2}\n1\n{}\n",
            s.replace('\n', " ")
        )
    };
    let or = |s: &str, d: &str| {
        if s.trim().is_empty() {
            d.to_string()
        } else {
            s.trim().to_string()
        }
    };
    let mut t = String::new();
    if !tb.company.trim().is_empty() {
        t.push_str(&txt(tx + 3.0, ty + 43.0, 2.5, &tb.company.to_uppercase()));
    }
    t.push_str(&txt(tx + 3.0, ty + 37.0, 4.5, tb.project_or(project)));
    if !tb.client.trim().is_empty() {
        t.push_str(&txt(
            tx + 120.0,
            ty + 43.0,
            2.5,
            &format!("Client: {}", tb.client),
        ));
    }
    t.push_str(&txt(tx + 3.0, ty + 26.0, 4.0, title));
    t.push_str(&txt(
        tx + 3.0,
        ty + 15.0,
        2.5,
        &format!(
            "Drawn: {}    Checked: {}",
            or(&tb.drawn, "-"),
            or(&tb.checked, "-")
        ),
    ));
    t.push_str(&txt(
        tx + 3.0,
        ty + 4.0,
        2.5,
        &format!(
            "Date: {}    {}",
            date.get(..10).unwrap_or(date),
            or(&tb.notes, "ManageBIM")
        ),
    ));
    t.push_str(&txt(tx + 122.0, ty + 15.0, 2.2, "SCALE"));
    t.push_str(&txt(tx + 122.0, ty + 4.0, 3.5, &format!("1:{scale}")));
    t.push_str(&txt(
        tx + 152.0,
        ty + 15.0,
        2.2,
        &format!("REV {}", or(&tb.revision, "-")),
    ));
    t.push_str(&txt(
        tx + 152.0,
        ty + 3.5,
        4.5,
        &format!("{}01", tb.number_prefix),
    ));
    t.push_str(&txt(
        MARGIN + 3.0,
        MARGIN + 3.0,
        2.2,
        &format!("{} - 1:{scale}", tb.paper),
    ));
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &t);
    }
    // the sheet is in millimeters
    let dxf = dxf.replacen("$INSUNITS\n70\n6\n", "$INSUNITS\n70\n4\n", 1);
    (dxf, scale)
}

/// A text of the 2D plan (label, dimension, grid, level). `mm` = the height on paper;
/// in Model space it is multiplied by `u` (meters per paper mm). `rot` in degrees.
#[derive(Clone, Debug)]
pub struct CadText {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub mm: f64,
    pub rot: f64,
    pub s: String,
}

impl CadText {
    pub fn new(layer: &str, x: f64, y: f64, mm: f64, rot: f64, s: impl Into<String>) -> Self {
        CadText {
            layer: layer.into(),
            x,
            y,
            mm,
            rot,
            s: s.into(),
        }
    }
    /// the TEXT entity; `k` = drawing units per paper mm
    pub fn dxf(&self, k: f64) -> String {
        let s: String = self
            .s
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .collect();
        format!(
            "0\nTEXT\n8\n{}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n40\n{:.4}\n1\n{}\n50\n{:.2}\n",
            self.layer,
            self.x,
            self.y,
            self.mm * k,
            s,
            self.rot
        )
    }
}

/// DXF in Model space (meters) with the lines and the plan texts - `u` = meters per paper mm (0.1 = 1:100).
pub fn cut_dxf_annot(segs: &[(String, [f64; 4])], texts: &[CadText], u: f64) -> String {
    let extra: Vec<&str> = texts.iter().map(|t| t.layer.as_str()).collect();
    let mut dxf = cut_dxf_layers(segs, &extra);
    let t: String = texts.iter().map(|t| t.dxf(u)).collect();
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &t);
    }
    dxf
}

/// The labels of a drawing in model space are sized for 1:100 (metres per mm on paper).
pub const MODEL_U: f64 = 0.1;

/// Places the element labels of a 2D drawing on free paper: not over a line of the drawing, another label or
/// another arrow. Segments are kept in a grid of cells, so that each try looks only around itself.
pub struct LabelPlacer {
    /// one label high: a wide label looks at a few cells, each with a few lines
    cell: f64,
    lines: std::collections::HashMap<(i64, i64), Vec<[f64; 4]>>,
    boxes: Vec<[f64; 4]>,
}

/// True when the segment touches the rectangle [x0, y0, x1, y1] (Liang-Barsky).
fn seg_hits(s: [f64; 4], r: [f64; 4]) -> bool {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, s[0] - r[0]), (dx, r[2] - s[0]), (-dy, s[1] - r[1]), (dy, r[3] - s[1])] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    t0 <= t1
}

impl LabelPlacer {
    /// `h` = the height of a label.
    pub fn new(segs: &[(String, [f64; 4])], h: f64) -> Self {
        let mut me = LabelPlacer { cell: h.max(1e-6), lines: Default::default(), boxes: Vec::new() };
        for (_, s) in segs {
            me.add(*s);
        }
        me
    }

    fn cells(&self, r: [f64; 4]) -> impl Iterator<Item = (i64, i64)> + use<> {
        let c = |v: f64| (v / self.cell).floor() as i64;
        let (x0, y0, x1, y1) = (c(r[0]), c(r[1]), c(r[2]), c(r[3]));
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }

    /// The cells of a line, cell by cell along it, so a long diagonal does not take its whole rectangle.
    fn cells_along(&self, s: [f64; 4]) -> Vec<(i64, i64)> {
        let n = ((s[2] - s[0]).hypot(s[3] - s[1]) / self.cell).ceil().clamp(1.0, 4000.0) as usize;
        let p = |k: usize| (s[0] + (s[2] - s[0]) * k as f64 / n as f64, s[1] + (s[3] - s[1]) * k as f64 / n as f64);
        let mut out = Vec::with_capacity(n + 4);
        for i in 0..n {
            let (a, b) = (p(i), p(i + 1));
            out.extend(self.cells([a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn add(&mut self, s: [f64; 4]) {
        // a cell with this many lines has no free paper left for a label: the next ones change nothing
        // (at a small scale a railing puts thousands of lines in one cell, and each try would read them all)
        const FULL: usize = 24;
        for key in self.cells_along(s) {
            let v = self.lines.entry(key).or_default();
            if v.len() < FULL {
                v.push(s);
            }
        }
    }

    fn free(&self, r: [f64; 4]) -> bool {
        !self.boxes.iter().any(|o| r[0] < o[2] && o[0] < r[2] && r[1] < o[3] && o[1] < r[3])
            && !self.cells(r).any(|k| self.lines.get(&k).is_some_and(|v| v.iter().any(|s| seg_hits(*s, r))))
    }

    fn crossed(&self, l: [f64; 4]) -> usize {
        let mut hit: Vec<[u64; 4]> = self.cells_along(l).into_iter().filter_map(|c| self.lines.get(&c)).flatten().filter(|s| crosses(**s, l)).map(|s| s.map(f64::to_bits)).collect();
        hit.sort_unstable();
        hit.dedup();
        hit.len()
    }

    /// Keeps a rectangle free of labels (a grid bubble).
    pub fn keep_free(&mut self, r: [f64; 4]) {
        self.boxes.push(r);
    }

    /// A label of `w` x `h` for an element (its lines): the lower left corner of the text and the lines of its arrow
    /// (the leader, the shelf under the text, the two sides of the head). As on a technical drawing: the shortest arrow
    /// which crosses nothing, and texts in line with their neighbours, one under another or on the same row.
    pub fn place(&mut self, own: &[[f64; 4]], w: f64, h: f64) -> ([f64; 2], Vec<[f64; 4]>) {
        // no free paper near the element: up and out, over what is there
        self.try_place(own, w, h, 24).unwrap_or_else(|| {
            let p = own.iter().max_by(|a, b| (a[2] - a[0]).hypot(a[3] - a[1]).total_cmp(&(b[2] - b[0]).hypot(b[3] - b[1]))).map(|s| [(s[0] + s[2]) * 0.5, (s[1] + s[3]) * 0.5]).unwrap_or_default();
            let (x, y) = (p[0] + 2.0 * h, p[1] + 2.0 * h);
            self.put(([x, y, x + h * 0.3 + w, y + h], [p[0], p[1], x, y], 1.0), h)
        })
    }

    /// The same, but None when there is no free paper within `rings` tries around the element (each 0.6 `h` further):
    /// for a drawing with more labels than room, where the ones without a place are left out.
    pub fn try_place(&mut self, own: &[[f64; 4]], w: f64, h: f64, rings: usize) -> Option<([f64; 2], Vec<[f64; 4]>)> {
        // where the arrow may touch the element: on its two longest lines (the two faces of a wall)
        let mut long: Vec<[f64; 4]> = own.to_vec();
        long.sort_by(|a, b| (b[2] - b[0]).hypot(b[3] - b[1]).total_cmp(&(a[2] - a[0]).hypot(a[3] - a[1])));
        let on = |s: &[f64; 4], t: f64| [s[0] + (s[2] - s[0]) * t, s[1] + (s[3] - s[1]) * t];
        let touch: Vec<[f64; 2]> = long.iter().take(2).flat_map(|s| [on(s, 0.5), on(s, 0.25), on(s, 0.75)]).collect();
        let gap = h * 0.3;
        // white paper around the text, so it does not touch a wall
        let clear = |b: [f64; 4]| [b[0], b[1] - h * 0.4, b[2], b[3] + h * 0.4];
        // the box kept free and the leader, for a shelf which starts at (x, y) and goes to one `side`
        let spot = |p: [f64; 2], x: f64, y: f64, side: f64| {
            let far = x + side * (gap + w);
            ([x.min(far), y, x.max(far), y + h], [p[0], p[1], x, y], side)
        };
        const WAYS: [(f64, f64); 7] = [(1.0, 0.0), (1.0, 1.0), (1.0, -1.0), (0.5, 1.0), (0.5, -1.0), (0.0, 1.0), (0.0, -1.0)];
        let reach = |k: usize| 1.2 + 0.6 * k as f64;
        let mut best: Option<(f64, Spot)> = None;
        for k in 0..rings {
            // an arrow from the next ring is longer than the best one found, even when it is in line (-1.5)
            if best.as_ref().is_some_and(|b| b.0 <= reach(k) - 1.5) {
                break;
            }
            for p in &touch {
                for side in [1.0, -1.0] {
                    for (dx, dy) in WAYS {
                        let (x, y) = (p[0] + side * dx * reach(k) * h, p[1] + dy * reach(k) * h);
                        let own_spot = spot(*p, x, y, side);
                        let b = own_spot.0;
                        // moved a little, in line with a label already placed near it
                        let near = |o: &&[f64; 4]| (o[1] - b[1]).abs() < 10.0 * h && o[0] < b[2] + 6.0 * h && b[0] < o[2] + 6.0 * h;
                        let col = self.boxes.iter().filter(near).map(|o| if side > 0.0 { o[0] - b[0] } else { o[2] - b[2] }).filter(|d| d.abs() < 2.0 * h).min_by(|a, b| a.abs().total_cmp(&b.abs()));
                        let row = self.boxes.iter().filter(near).map(|o| o[1] - b[1]).filter(|d| d.abs() < 1.2 * h).min_by(|a, b| a.abs().total_cmp(&b.abs()));
                        let tries = [Some((own_spot, 0.0)), col.map(|d| (spot(*p, x + d, y, side), 1.0)), row.map(|d| (spot(*p, x, y + d, side), 0.5)), col.zip(row).map(|(c, r)| (spot(*p, x + c, y + r, side), 1.5))];
                        for (s, bonus) in tries.into_iter().flatten() {
                            let l = s.1;
                            let len = (l[2] - l[0]).hypot(l[3] - l[1]) / h;
                            // room for the arrow head; and nothing better can come from a longer one
                            if len < 1.0 || best.as_ref().is_some_and(|b| len - bonus >= b.0) || !self.free(clear(s.0)) {
                                continue;
                            }
                            let cost = len - bonus + 5.0 * self.crossed(l) as f64 + 30.0 * self.boxes.iter().filter(|o| seg_hits(l, **o)).count() as f64;
                            if best.as_ref().is_none_or(|b| cost < b.0) {
                                best = Some((cost, s));
                            }
                        }
                    }
                }
            }
        }
        best.map(|b| self.put(b.1, h))
    }

    /// Takes the place of a label: where its text starts and the lines of its arrow.
    fn put(&mut self, (b, l, side): Spot, h: f64) -> ([f64; 2], Vec<[f64; 4]>) {
        let gap = h * 0.3;
        let shelf = [l[2], l[3], if side > 0.0 { b[2] } else { b[0] }, l[3]];
        let back = (l[3] - l[1]).atan2(l[2] - l[0]);
        let head = |turn: f64| [l[0], l[1], l[0] + (back + turn).cos() * h * 0.6, l[1] + (back + turn).sin() * h * 0.6];
        let lines = vec![l, shelf, head(0.3), head(-0.3)];
        self.boxes.push(b);
        for s in &lines {
            self.add(*s);
        }
        ([if side > 0.0 { b[0] + gap } else { b[0] }, b[1] + h * 0.15], lines)
    }
}

/// A try for a label: the box kept free, the leader and the side of the shelf (1 = to the right).
type Spot = ([f64; 4], [f64; 4], f64);

/// True when the two segments cross each other (touching ends do not count).
fn crosses(a: [f64; 4], b: [f64; 4]) -> bool {
    let side = |s: [f64; 4], x: f64, y: f64| (s[2] - s[0]) * (y - s[1]) - (s[3] - s[1]) * (x - s[0]);
    side(a, b[0], b[1]) * side(a, b[2], b[3]) < -1e-12 && side(b, a[0], a[1]) * side(b, a[2], a[3]) < -1e-12
}

/// ANSI31 hatch (lines at 45 degrees, step `spacing`) inside the cut outline of an element.
/// The outline comes from cutting the triangles of a closed surface, so the even / odd rule delimits the interior.
pub fn hatch_lines(contour: &[[f64; 4]], spacing: f64) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    if contour.len() < 3 || spacing <= 0.0 {
        return out;
    }
    let r = std::f64::consts::FRAC_1_SQRT_2;
    // u along the hatch, v perpendicular
    let uv = |x: f64, y: f64| ((x + y) * r, (y - x) * r);
    let xy = |u: f64, v: f64| ((u - v) * r, (u + v) * r);
    let e: Vec<((f64, f64), (f64, f64))> = contour
        .iter()
        .map(|s| (uv(s[0], s[1]), uv(s[2], s[3])))
        .collect();
    let (vmin, vmax) = e.iter().fold((f64::MAX, f64::MIN), |(a, b), (p, q)| {
        (a.min(p.1).min(q.1), b.max(p.1).max(q.1))
    });
    if (vmax - vmin) / spacing > 4000.0 {
        return out;
    }
    // the lines on a global grid: the hatches of neighboring elements continue
    let mut v = (vmin / spacing).ceil() * spacing;
    let mut xs: Vec<f64> = Vec::new();
    while v <= vmax {
        xs.clear();
        for (p, q) in &e {
            if (p.1 < v) != (q.1 < v) {
                xs.push(p.0 + (q.0 - p.0) * (v - p.1) / (q.1 - p.1));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for w in xs.as_chunks::<2>().0 {
            if w[1] - w[0] > 1e-6 {
                let (a, b) = (xy(w[0], v), xy(w[1], v));
                out.push([a.0, a.1, b.0, b.1]);
            }
        }
        v += spacing;
    }
    out
}

/// The elements hatched in plan / section (structure and walls).
pub fn cut_is_hatched(ifc_type: &str) -> bool {
    let t = ifc_type.to_lowercase();
    [
        "wall", "column", "slab", "beam", "footing", "pile", "stair", "ramp", "roof",
    ]
    .iter()
    .any(|k| t.contains(k))
        && !t.contains("opening")
}

/// The label of a cut element: doors / windows -> the number (Mark / Number / Tag or the last part of the name),
/// walls -> the type. None for the rest.
pub fn cut_tag(e: &crate::model::Element) -> Option<String> {
    let t = e.ifc_type.to_lowercase();
    let prop = |names: &[&str]| {
        e.props
            .iter()
            .find(|p| {
                names.iter().any(|n| p.name.eq_ignore_ascii_case(n)) && !p.value.trim().is_empty()
            })
            .map(|p| p.value.trim().to_string())
    };
    let parts: Vec<&str> = e
        .name
        .split(':')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    if t.contains("door") || t.contains("window") {
        let v = prop(&["Mark", "Number", "Nr", "Tag"])
            .or_else(|| parts.last().map(|s| s.to_string()))?;
        return Some(v.chars().take(24).collect());
    }
    if t.contains("wall") {
        let v = prop(&["Type Name", "Type", "ObjectType"]).or_else(|| {
            if parts.len() >= 2 {
                Some(parts[1].to_string())
            } else {
                parts.first().map(|s| s.to_string())
            }
        })?;
        // Revit writes "Basic Wall:Interior - 5\" Partition": the family says nothing on a drawing
        let v = v.rsplit(':').map(str::trim).find(|s| !s.is_empty()).unwrap_or(&v).to_string();
        return Some(v.chars().take(32).collect());
    }
    None
}

fn circle_segs(layer: &str, c: [f64; 2], r: f64, out: &mut CadSegs) {
    const N: usize = 20;
    for i in 0..N {
        let (a, b) = (
            i as f64 / N as f64 * std::f64::consts::TAU,
            (i + 1) as f64 / N as f64 * std::f64::consts::TAU,
        );
        out.push((
            layer.into(),
            [
                c[0] + r * a.cos(),
                c[1] + r * a.sin(),
                c[0] + r * b.cos(),
                c[1] + r * b.sin(),
            ],
        ));
    }
}

/// the angle of a text readable from the bottom / from the right: (-90, 90]
pub fn read_angle(dx: f64, dy: f64) -> f64 {
    let mut a = dy.atan2(dx).to_degrees();
    if a > 90.0 + 1e-6 {
        a -= 180.0;
    } else if a <= -90.0 + 1e-6 {
        a += 180.0;
    }
    a
}

/// the approximate width of a text (meters), `u` = meters per paper mm
pub(super) fn text_w(s: &str, mm: f64, u: f64) -> f64 {
    s.chars().count() as f64 * mm * u * 0.8
}

/// The grids in plan: the grid line, the bubble with the label at one end and dimension chains between the parallel grids
/// (plus the overall dimension) at the other end. Coordinates in meters.
pub fn plan_grid_annotations(
    grids: &[UserGrid],
    u: f64,
    segs: &mut CadSegs,
    texts: &mut Vec<CadText>,
) {
    let r_b = 4.5 * u;
    type DimItem<'a> = ([f64; 2], [f64; 2], [f64; 2], &'a str);
    let mut items: Vec<DimItem<'_>> = Vec::new();
    for g in grids {
        let (dx, dy) = (g.b[0] - g.a[0], g.b[1] - g.a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-6 {
            continue;
        }
        items.push((g.a, g.b, [dx / l, dy / l], g.name.as_str()));
    }
    // groups of parallel grids
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..items.len() {
        let d = items[i].2;
        match groups.iter_mut().find(|gr| {
            let e = items[gr[0]].2;
            (d[0] * e[0] + d[1] * e[1]).abs() > 0.9998
        }) {
            Some(gr) => gr.push(i),
            None => groups.push(vec![i]),
        }
    }
    for gr in &groups {
        let d = items[gr[0]].2;
        let n = [-d[1], d[0]];
        // each grid: (offset along the normal, min t, max t, label) in the system of the first grid in the group
        let mut rows: Vec<(f64, f64, f64, &str)> = gr
            .iter()
            .map(|&i| {
                let (a, b, _, name) = items[i];
                let (ta, tb) = (a[0] * d[0] + a[1] * d[1], b[0] * d[0] + b[1] * d[1]);
                (a[0] * n[0] + a[1] * n[1], ta.min(tb), ta.max(tb), name)
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let p = |o: f64, t: f64| [n[0] * o + d[0] * t, n[1] * o + d[1] * t];
        // a bubble at both ends; grids closer than a bubble get their bubbles one row further out, on a leader
        // a long name ("Block 43 Right") is wider than its bubble: the room it needs, across the grids and along them
        // (at most 20 mm, so the rows of bubbles leave the sheet to the drawing)
        let name_w = rows.iter().map(|r| text_w(r.3, 2.5, u) * 0.7).fold(0.0, f64::max).min(20.0 * u);
        let lane = stagger(
            &rows.iter().map(|r| r.0).collect::<Vec<_>>(),
            (2.0 * r_b).max(n[0].abs() * name_w) + 0.5 * u,
        );
        let step = (2.0 * r_b).max(d[0].abs() * name_w);
        let out = |k: usize| step * lane[k] as f64;
        for (k, &(o, t0, t1, name)) in rows.iter().enumerate() {
            let (a, b) = (p(o, t0 - out(k)), p(o, t1 + out(k)));
            segs.push(("GRIDS".into(), [a[0], a[1], b[0], b[1]]));
            for c in [p(o, t0 - out(k) - r_b), p(o, t1 + out(k) + r_b)] {
                circle_segs("GRIDS", c, r_b, segs);
                texts.push(CadText::new(
                    "GRID_TEXT",
                    c[0] - text_w(name, 2.5, u) / 2.0,
                    c[1] - 1.25 * u,
                    2.5,
                    0.0,
                    name,
                ));
            }
        }
        if rows.len() < 2 {
            continue;
        }
        // the dimensions: beyond the bubbles at the far end
        let tmax = rows
            .iter()
            .enumerate()
            .map(|(k, r)| r.2 + out(k) + 2.0 * r_b)
            .fold(f64::MIN, f64::max)
            - 3.0 * u;
        let rot = read_angle(n[0], n[1]);
        let (rc, rs) = (rot.to_radians().cos(), rot.to_radians().sin());
        let chain = |t: f64, idx: &[usize], segs: &mut CadSegs, texts: &mut Vec<CadText>| {
            let (a, b) = (p(rows[idx[0]].0, t), p(rows[idx[idx.len() - 1]].0, t));
            segs.push(("DIMS".into(), [a[0], a[1], b[0], b[1]]));
            for &k in idx {
                let o = rows[k].0;
                // extension line from the grid end and the 45 degree tick
                let (e0, e1) = (
                    p(o, rows[k].2 + out(k) + 2.0 * r_b + 1.0 * u),
                    p(o, t + 1.5 * u),
                );
                segs.push(("DIMS".into(), [e0[0], e0[1], e1[0], e1[1]]));
                let q = p(o, t);
                let s = [(d[0] + n[0]) * u, (d[1] + n[1]) * u];
                segs.push((
                    "DIMS".into(),
                    [q[0] - s[0], q[1] - s[1], q[0] + s[0], q[1] + s[1]],
                ));
            }
            for w in idx.windows(2) {
                let (oa, ob) = (rows[w[0]].0, rows[w[1]].0);
                let mm = ((ob - oa) * 1000.0).round();
                if mm < 1.0 {
                    continue;
                }
                let label = format!("{mm:.0}");
                let half = text_w(&label, 2.5, u) / 2.0;
                let m = p((oa + ob) / 2.0, t);
                // above the dimension line, in the reading direction of the text
                let m = [m[0] - rs * 0.8 * u, m[1] + rc * 0.8 * u];
                texts.push(CadText::new(
                    "DIMS_TEXT",
                    m[0] - half * rc,
                    m[1] - half * rs,
                    2.5,
                    rot,
                    label,
                ));
            }
        };
        let all: Vec<usize> = (0..rows.len()).collect();
        chain(tmax + 12.0 * u, &all, segs, texts);
        if rows.len() > 2 {
            chain(tmax + 20.0 * u, &[0, rows.len() - 1], segs, texts);
        }
    }
}

/// On a vertical section: the level lines with name and elevation (m) and the grids cut by the plane (with the bubble on top).
/// `axis` = 0 (plane at X = value, horizontal = Y) or 1 (plane at Y = value, horizontal = X);
/// `bbox` = [x0, y0, x1, y1] of the cut in the drawing coordinates.
#[allow(clippy::too_many_arguments)]
pub fn section_annotations(
    levels: &[(String, f64)],
    grids: &[UserGrid],
    axis: usize,
    value: f64,
    bbox: [f64; 4],
    u: f64,
    dims: bool,
    levels_on: bool,
    segs: &mut CadSegs,
    texts: &mut Vec<CadText>,
) {
    let [x0, y0, x1, y1] = bbox;
    if levels_on {
        let shown: Vec<&(String, f64)> = levels
            .iter()
            .filter(|(_, z)| *z >= y0 - 5.0 && *z <= y1 + 5.0)
            .collect();
        // levels a few cm apart: the labels slide up so none overlap, with a leader from the marker
        let ty = slide_apart(
            &shown.iter().map(|(_, z)| *z + 0.5 * u).collect::<Vec<_>>(),
            3.5 * u,
        );
        for ((name, z), ty) in shown.into_iter().zip(ty) {
            segs.push(("LEVELS".into(), [x0 - 10.0 * u, *z, x1 + 10.0 * u, *z]));
            // the elevation marker (triangle with its tip on the line)
            let tx = x1 + 10.0 * u;
            segs.push(("LEVEL_MARKS".into(), [tx, *z, tx + 2.0 * u, *z + 2.5 * u]));
            segs.push((
                "LEVEL_MARKS".into(),
                [tx + 2.0 * u, *z + 2.5 * u, tx - 2.0 * u, *z + 2.5 * u],
            ));
            segs.push(("LEVEL_MARKS".into(), [tx - 2.0 * u, *z + 2.5 * u, tx, *z]));
            if ty > *z + 0.5 * u + 1e-9 {
                segs.push((
                    "LEVEL_MARKS".into(),
                    [tx + 2.0 * u, *z + 2.5 * u, tx + 3.0 * u, ty + 1.25 * u],
                ));
            }
            texts.push(CadText::new(
                "LEVELS_TEXT",
                tx + 3.5 * u,
                ty,
                2.5,
                0.0,
                format!("{name}  {}{:.3}", if *z >= 0.0 { "+" } else { "" }, z),
            ));
        }
    }
    let mut grid_x: Vec<f64> = Vec::new();
    let mut cut: Vec<(f64, &str)> = Vec::new();
    if levels_on {
        for g in grids {
            // the intersection of the grid (2D) with the section plane
            let (a, b) = (g.a[axis] - value, g.b[axis] - value);
            if (a > 1e-9 && b > 1e-9) || (a < -1e-9 && b < -1e-9) || (b - a).abs() < 1e-9 {
                continue;
            }
            let t = -a / (b - a);
            let o = 1 - axis;
            let h = g.a[o] + (g.b[o] - g.a[o]) * t;
            if h < x0 - 2.0 || h > x1 + 2.0 {
                continue;
            }
            grid_x.push(h);
            cut.push((h, g.name.as_str()));
        }
    }
    // the bubbles on top; grids closer than a bubble get theirs one row higher
    let lane = stagger(&cut.iter().map(|c| c.0).collect::<Vec<_>>(), 9.5 * u);
    for (&(h, name), row) in cut.iter().zip(lane) {
        let up = 9.0 * u * row as f64;
        segs.push(("GRIDS".into(), [h, y0 - 5.0 * u, h, y1 + 10.0 * u + up]));
        circle_segs("GRIDS", [h, y1 + 14.5 * u + up], 4.5 * u, segs);
        texts.push(CadText::new(
            "GRID_TEXT",
            h - text_w(name, 2.5, u) / 2.0,
            y1 + 13.25 * u + up,
            2.5,
            0.0,
            name,
        ));
    }
    // ---- CHAIN DIMENSIONS (technical drawing): dimension line + extension lines + 45° tick + text.
    // Vertical: between consecutive levels; Horizontal: between the grid lines cut by the plane.
    if !dims {
        return;
    }
    let tick = |x: f64, y: f64, segs: &mut CadSegs| {
        segs.push((
            "DIMS".into(),
            [x - 1.2 * u, y - 1.2 * u, x + 1.2 * u, y + 1.2 * u],
        ));
    };
    // vertical (left of the drawing)
    let mut zs: Vec<f64> = levels
        .iter()
        .map(|(_, z)| *z)
        .filter(|z| *z > y0 - 5.0 && *z < y1 + 5.0)
        .collect();
    zs.sort_by(|a, b| a.total_cmp(b));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    if zs.len() >= 2 {
        let dx = x0 - 14.0 * u;
        segs.push(("DIMS".into(), [dx, zs[0], dx, zs[zs.len() - 1]]));
        for &z in &zs {
            segs.push(("DIMS".into(), [dx - 2.0 * u, z, x0 - 1.0 * u, z]));
            tick(dx, z, segs);
        }
        for w in zs.windows(2) {
            let d = (w[1] - w[0]).abs();
            if d < 0.01 {
                continue;
            }
            let label = format!("{:.2}", d);
            texts.push(CadText::new(
                "DIMS_TEXT",
                dx - 1.5 * u,
                (w[0] + w[1]) * 0.5,
                2.5,
                90.0,
                label,
            ));
        }
    }
    // horizontal (below the drawing)
    grid_x.sort_by(|a, b| a.total_cmp(b));
    grid_x.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    if grid_x.len() >= 2 {
        let dy = y0 - 16.0 * u;
        segs.push(("DIMS".into(), [grid_x[0], dy, grid_x[grid_x.len() - 1], dy]));
        for &x in &grid_x {
            segs.push(("DIMS".into(), [x, dy - 2.0 * u, x, y0 - 2.0 * u]));
            tick(x, dy, segs);
        }
        for w in grid_x.windows(2) {
            let d = (w[1] - w[0]).abs();
            if d < 0.01 {
                continue;
            }
            let label = format!("{:.2}", d);
            let half = text_w(&label, 2.5, u) / 2.0;
            texts.push(CadText::new(
                "DIMS_TEXT",
                (w[0] + w[1]) * 0.5 - half,
                dy - 4.0 * u,
                2.5,
                0.0,
                label,
            ));
        }
    }
}
