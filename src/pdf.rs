//! PDF sheets from viewpoints: one A3 landscape page per viewpoint - the large image, the description and
//! the comments, the title block (project, viewpoint, status, assignee, date, sheet number).
//! Minimal PDF writer, no dependencies: JPEG images (DCTDecode), the standard Helvetica fonts.

use crate::markup::ReportItem;

const W: f32 = 1190.55; // A3 landscape, points
const H: f32 = 841.89;
const M: f32 = 28.0;
const STRIP: f32 = 150.0;

/// the text in WinAnsi (the standard fonts do not have the Romanian diacritics s, t with comma)
pub(crate) fn ansi(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for c in s.chars() {
        let c = match c {
            'ă' | 'â' => 'a',
            'Ă' | 'Â' => 'A',
            'î' => 'i',
            'Î' => 'I',
            'ș' | 'ş' => 's',
            'Ș' | 'Ş' => 'S',
            'ț' | 'ţ' => 't',
            'Ț' | 'Ţ' => 'T',
            '–' | '—' => '-',
            '“' | '”' | '„' => '"',
            '‘' | '’' => '\'',
            '·' => '-',
            '×' => 'x',
            c => c,
        };
        let b = c as u32;
        let b = if b < 256 { b as u8 } else { b'?' };
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        if b == b'\n' || b == b'\r' {
            out.push(b' ');
            continue;
        }
        out.push(b);
    }
    out
}

/// the approximate width of Helvetica text (points)
pub(crate) fn text_w(s: &str, size: f32) -> f32 {
    s.chars().map(|c| if c.is_ascii_uppercase() || c == 'm' || c == 'w' { 0.68 } else if c == ' ' || c == 'i' || c == 'l' || c == '.' || c == ',' { 0.28 } else { 0.52 }).sum::<f32>() * size
}

/// splits the text into lines of at most `max_w` points
pub(crate) fn wrap(s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_w(&cand, size) > max_w && !line.is_empty() {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}

pub(crate) struct Page {
    pub(crate) content: Vec<u8>,
    pub(crate) image: Option<(Vec<u8>, u32, u32)>,
}

pub(crate) fn text(c: &mut Vec<u8>, x: f32, y: f32, size: f32, bold: bool, s: &str) {
    c.extend_from_slice(format!("BT /{} {size:.1} Tf {x:.1} {y:.1} Td (", if bold { "F2" } else { "F1" }).as_bytes());
    c.extend_from_slice(&ansi(s));
    c.extend_from_slice(b") Tj ET\n");
}

/// PDF report for Clash Detective: header, a table with the results of the current test and a title block.
/// Uses the same PDF writer as the viewpoint sheets (standard fonts, no dependencies).
pub fn clash_report_pdf(project: &str, test: &str, rows: &[(String, String, String, String, String)], date: &str, tb: &TitleBlock) -> Vec<u8> {
    const PW: f32 = 841.89; // A4 landscape
    const PH: f32 = 595.28;
    const MG: f32 = 28.0;
    const ROW: f32 = 13.0;
    const TOP: f32 = PH - 100.0; // the first data row
    const BOTTOM: f32 = 70.0; // above the title block
    let per_page = (((TOP - BOTTOM) / ROW) as usize).max(1);
    let n_pages = rows.len().div_ceil(per_page).max(1);
    let cols = [MG, MG + 35.0, MG + 115.0, MG + 195.0, MG + 455.0, MG + 545.0];
    let heads = ["No", "Status", "Severity", "Elements", "Distance", "Group"];
    // text that would run over the next column is shortened with "..."
    let fit = |s: &str, w: f32| -> String {
        if text_w(s, 7.5) <= w {
            return s.to_string();
        }
        let mut t: String = s.to_string();
        while !t.is_empty() && text_w(&format!("{t}..."), 7.5) > w {
            t.pop();
        }
        format!("{t}...")
    };
    let mut pages = Vec::new();
    for p in 0..n_pages {
        let mut c = Vec::new();
        // header (on every page)
        text(&mut c, MG, PH - 34.0, 15.0, true, "CLASH DETECTIVE - REPORT");
        text(&mut c, MG, PH - 50.0, 9.0, false, &format!("Project: {}", tb.project_or(project)));
        text(&mut c, MG, PH - 62.0, 9.0, false, &format!("Test: {test}    Date: {date}    Clashes: {}", rows.len()));
        c.extend_from_slice(format!("0.5 w {MG} {:.1} m {:.1} {:.1} l S\n", PH - 70.0, PW - MG, PH - 70.0).as_bytes());
        for (x, h) in cols.iter().zip(heads) {
            text(&mut c, *x, PH - 86.0, 8.5, true, h);
        }
        let mut y = TOP;
        for (i, r) in rows.iter().enumerate().skip(p * per_page).take(per_page) {
            let vals = [format!("{}", i + 1), r.0.clone(), r.1.clone(), r.2.clone(), r.3.clone(), r.4.clone()];
            for (k, (x, v)) in cols.iter().zip(vals).enumerate() {
                let w = cols.get(k + 1).map_or(PW - MG - x, |nx| nx - x - 6.0);
                text(&mut c, *x, y, 7.5, false, &fit(&v, w));
            }
            y -= ROW;
        }
        // title block
        let ty = 24.0;
        c.extend_from_slice(format!("0.5 w {MG} {ty} m {:.1} {ty} l {:.1} {:.1} l {MG} {:.1} l h S\n", PW - MG, PW - MG, ty + 30.0, ty + 30.0).as_bytes());
        text(&mut c, MG + 6.0, ty + 18.0, 10.0, true, tb.project_or(project));
        text(&mut c, MG + 6.0, ty + 7.0, 7.5, false, &format!("Clash report - {test}"));
        text(&mut c, PW - MG - 150.0, ty + 18.0, 8.0, false, &format!("Page {} / {n_pages}  |  {}", p + 1, tb.paper));
        text(&mut c, PW - MG - 150.0, ty + 7.0, 8.0, false, &format!("Rev {}  |  {}", tb.revision, date));
        pages.push(Page { content: c, image: None });
    }
    write_pdf(&pages, tb.project_or(project), PW, PH)
}

/// The PDF with one sheet for each viewpoint.
pub fn sheets(project: &str, items: &[ReportItem], date: &str, tb: &TitleBlock) -> Vec<u8> {
    let mut pages: Vec<Page> = Vec::new();
    let n = items.len();
    for (k, it) in items.iter().enumerate() {
        let mut c: Vec<u8> = Vec::new();
        // the sheet border
        c.extend_from_slice(format!("0.15 0.17 0.2 RG 1.2 w {M} {M} {:.1} {:.1} re S\n", W - 2.0 * M, H - 2.0 * M).as_bytes());
        // the line above the bottom band
        c.extend_from_slice(format!("0.6 w {M} {:.1} m {:.1} {:.1} l S\n", M + STRIP, W - M, M + STRIP).as_bytes());
        // the image: fitted into the top area, with the proportions kept
        let (aw, ah) = (W - 2.0 * M - 16.0, H - 2.0 * M - STRIP - 16.0);
        let img = crate::app::png_rgb(&it.image).and_then(|(rgb, w, h)| {
            let mut jpg = Vec::new();
            let enc = jpeg_encoder::Encoder::new(&mut jpg, 88);
            enc.encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).ok()?;
            Some((jpg, w, h))
        });
        if let Some((_, w, h)) = &img {
            let s = (aw / *w as f32).min(ah / *h as f32);
            let (iw, ih) = (*w as f32 * s, *h as f32 * s);
            let x = M + 8.0 + (aw - iw) / 2.0;
            let y = M + STRIP + 8.0 + (ah - ih) / 2.0;
            c.extend_from_slice(format!("q {iw:.2} 0 0 {ih:.2} {x:.2} {y:.2} cm /Im1 Do Q\n").as_bytes());
        } else {
            text(&mut c, M + 20.0, H / 2.0, 14.0, false, "(no image)");
        }
        // ---- the title block (bottom right): company / project, viewpoint, status, drawn / checked, number and revision
        let tb_w = 380.0;
        let tx = W - M - tb_w;
        c.extend_from_slice(format!("0.6 w {tx:.1} {M} m {tx:.1} {:.1} l S\n", M + STRIP).as_bytes());
        for y in [M + STRIP - 38.0, M + 78.0, M + 40.0] {
            c.extend_from_slice(format!("0.4 w {tx:.1} {y:.1} m {:.1} {y:.1} l S\n", W - M).as_bytes());
        }
        let sx = W - M - 90.0;
        c.extend_from_slice(format!("0.4 w {sx:.1} {M} m {sx:.1} {:.1} l S\n", M + 40.0).as_bytes());
        if !tb.company.trim().is_empty() {
            text(&mut c, tx + 10.0, M + STRIP - 13.0, 7.5, false, &tb.company.to_uppercase());
        }
        text(&mut c, tx + 10.0, M + STRIP - 30.0, 14.0, true, tb.project_or(project));
        if !tb.client.trim().is_empty() {
            text(&mut c, tx + 230.0, M + STRIP - 13.0, 7.5, false, &format!("Client: {}", tb.client));
        }
        text(&mut c, tx + 10.0, M + STRIP - 52.0, 7.5, false, "VIEWPOINT");
        let title = format!("{}. {}", it.index, it.name);
        text(&mut c, tx + 10.0, M + STRIP - 67.0, 12.0, true, &wrap(&title, 12.0, tb_w - 20.0).into_iter().next().unwrap_or_default());
        let meta = format!("Status: {}   Priority: {}   Assigned: {}", it.issue.status, it.issue.priority, if it.issue.assigned.is_empty() { "-" } else { &it.issue.assigned });
        text(&mut c, tx + 10.0, M + 64.0, 8.0, false, &meta);
        let who = format!("Drawn: {}   Checked: {}", if tb.drawn.is_empty() { &it.issue.author } else { &tb.drawn }, if tb.checked.is_empty() { "-" } else { &tb.checked });
        text(&mut c, tx + 10.0, M + 51.0, 8.0, false, &who);
        text(&mut c, tx + 10.0, M + 25.0, 8.0, false, &format!("Date: {}   Rev: {}", date.get(..10).unwrap_or(date), if tb.revision.is_empty() { "-" } else { &tb.revision }));
        if !tb.notes.trim().is_empty() {
            text(&mut c, tx + 10.0, M + 12.0, 7.0, false, &wrap(&tb.notes, 7.0, 260.0).into_iter().next().unwrap_or_default());
        } else {
            text(&mut c, tx + 10.0, M + 12.0, 7.0, false, "ManageBIM");
        }
        let sheet = format!("{}{:02}", tb.number_prefix, k + 1);
        text(&mut c, W - M - 45.0 - text_w(&sheet, 16.0) / 2.0, M + 18.0, 16.0, true, &sheet);
        text(&mut c, W - M - 60.0, M + 6.0, 6.5, false, &format!("sheet {} of {}", k + 1, n));
        // ---- description and comments (bottom left)
        let lw = W - 2.0 * M - tb_w - 24.0;
        let mut y = M + STRIP - 20.0;
        text(&mut c, M + 12.0, y, 8.0, true, "DESCRIPTION");
        y -= 13.0;
        let mut lines: Vec<(String, bool)> = wrap(if it.description.is_empty() { "-" } else { &it.description }, 9.0, lw).into_iter().map(|l| (l, false)).collect();
        if !it.comments.is_empty() {
            lines.push((String::new(), false));
            lines.push(("COMMENTS".into(), true));
            for cm in &it.comments {
                for (i, l) in wrap(&format!("{} ({}): {}", cm.author, cm.date.get(..10).unwrap_or(&cm.date), cm.text), 9.0, lw).into_iter().enumerate() {
                    lines.push((if i == 0 { l } else { format!("   {l}") }, false));
                }
            }
        }
        for (l, bold) in lines {
            if y < M + 10.0 {
                break;
            }
            text(&mut c, M + 12.0, y, if bold { 8.0 } else { 9.0 }, bold, &l);
            y -= if bold { 13.0 } else { 11.5 };
        }
        // the chosen format (A2 / A1 / A0 have the same proportions as A3): the whole sheet is scaled
        let s = (paper_mm(&tb.paper).0 / 420.0) as f32;
        let mut full = format!("q {s:.4} 0 0 {s:.4} 0 0 cm\n").into_bytes();
        full.extend_from_slice(&c);
        full.extend_from_slice(b"Q\n");
        pages.push(Page { content: full, image: img });
    }
    let s = (paper_mm(&tb.paper).0 / 420.0) as f32;
    write_pdf(&pages, tb.project_or(project), W * s, H * s)
}

/// Status colours for the `CLASH_*` layers of an exported Clash Map sheet.
fn clash_pdf_color(layer: &str) -> (f32, f32, f32) {
    match layer.to_ascii_uppercase().as_str() {
        "CLASH_NEW" => (0.90, 0.27, 0.24),
        "CLASH_ACTIVE" => (0.94, 0.59, 0.16),
        "CLASH_REVIEWED" => (0.31, 0.59, 0.90),
        "CLASH_APPROVED" => (0.27, 0.75, 0.35),
        "CLASH_RESOLVED" => (0.59, 0.59, 0.59),
        "CLASH_SELECTED" => (1.0, 0.84, 0.0),
        _ => (0.08, 0.09, 0.11),
    }
}

/// PDF sheet with the 2D cut of the section (vector lines + labels), with a title block.
/// Uses the same segments and texts as `cut_dxf_annot`, so the position of the annotations
/// is exactly the one in the DWG. `CLASH_*` layers (exported Clash Map) get the status colour.
pub fn section_sheet(segs: &[(String, [f64; 4])], texts: &[crate::app::CadText], tb: &TitleBlock, project: &str, title: &str, date: &str) -> Vec<u8> {
    // everything below is laid out on A3; a larger paper is the same page enlarged
    let s = (paper_mm(&tb.paper).0 / 420.0) as f32;
    let mut c: Vec<u8> = format!("{s:.4} 0 0 {s:.4} 0 0 cm\n").into_bytes();
    let mut scale = "Fit".to_string();
    // the sheet border and the line above the bottom band
    c.extend_from_slice(format!("0.15 0.17 0.2 RG 1.2 w {M} {M} {:.1} {:.1} re S\n", W - 2.0 * M, H - 2.0 * M).as_bytes());
    c.extend_from_slice(format!("0.6 w {M} {:.1} m {:.1} {:.1} l S\n", M + STRIP, W - M, M + STRIP).as_bytes());

    if !segs.is_empty() {
        let aw = (W - 2.0 * M - 32.0) as f64;
        let ah = (H - 2.0 * M - STRIP - 32.0) as f64;
        // the labels count too: level names, bubbles and dimensions stay inside the frame
        let size = |t: &crate::app::CadText| {
            let pt = t.mm * 72.0 / 25.4 / s as f64;
            (t.s.chars().count() as f64 * pt * 0.55, pt)
        };
        let (fit_box, fit) = crate::app::fit_with_texts(segs, texts, size, |w, h| (aw / w).min(ah / h));
        // the scale chosen in the title block (points per metre), unless the drawing would not fit on the page;
        // at that scale the texts cover other metres, so the drawing is centred on their extent at that scale
        let want = 72000.0 / 25.4 / tb.scale.max(1) as f64 / s as f64;
        let ([x0, y0, x1, y1], sc) = if tb.scale > 0 && want <= fit {
            scale = format!("1:{}", tb.scale);
            (crate::app::fit_with_texts(segs, texts, size, |_, _| want).0, want)
        } else {
            (fit_box, fit)
        };
        let ox = M as f64 + 16.0 + (aw - (x1 - x0) * sc) / 2.0 - x0 * sc;
        let oy = (M + STRIP) as f64 + 16.0 + (ah - (y1 - y0) * sc) / 2.0 - y0 * sc;
        let map = |x: f64, y: f64| -> (f32, f32) { ((x * sc + ox) as f32, (y * sc + oy) as f32) };
        // line weights as in technical drawing (ISO 128, Inventor style): the cut outline thick, the visible edges
        // medium, the hidden ones thin and dashed, hatch / dimensions / grids fine.
        // The order: first the fine lines, at the end the thick outlines (they stay on top).
        let rank = |l: &str| match l.to_ascii_uppercase().as_str() {
            "HATCH" | "GRIDS" | "LEVELS" | "LEVEL_MARKS" | "DIMS" => 0,
            "HIDDEN" | "BEHIND" => 1,
            "VISIBLE" => 2,
            _ => 3,
        };
        let mut order: Vec<usize> = (0..segs.len()).collect();
        order.sort_by_key(|&i| rank(&segs[i].0));
        // rounded caps and joins: the thick lines join cleanly
        c.extend_from_slice(b"1 J 1 j
");
        let mut last = String::new();
        for i in order {
            let (layer, p) = &segs[i];
            let (ax, ay) = map(p[0], p[1]);
            let (bx, by) = map(p[2], p[3]);
            // the cloud contour (CLOUD_LINES) is a cut line: black, like on screen
            let style: String = if layer.eq_ignore_ascii_case("CLOUD") {
                "[] 0 d 0.55 0.60 0.70 RG 0.3 w ".to_string()
            } else if layer.to_ascii_uppercase().starts_with("CLASH_") {
                let (r, g, b) = clash_pdf_color(layer);
                format!("[] 0 d {r:.3} {g:.3} {b:.3} RG 1.0 w ")
            } else {
                match rank(layer) {
                    // the levels: dashed, in a green no other layer uses
                    0 if layer == "LEVELS" => "[4 2.5] 0 d 0.0 0.55 0.35 RG 0.35 w ",
                    0 if layer == "LEVEL_MARKS" => "[] 0 d 0.0 0.55 0.35 RG 0.35 w ",
                    0 if layer.eq_ignore_ascii_case("HATCH") => "[] 0 d 0.62 0.64 0.68 RG 0.25 w ",
                    0 => "[] 0 d 0.35 0.40 0.50 RG 0.3 w ",
                    1 => "[2.4 1.6] 0 d 0.40 0.42 0.46 RG 0.4 w ",
                    2 => "[] 0 d 0.08 0.09 0.11 RG 0.55 w ",
                    _ => "[] 0 d 0.0 0.0 0.0 RG 1.1 w ",
                }.to_string()
            };
            if style != last {
                c.extend_from_slice(style.as_bytes());
                last = style;
            }
            c.extend_from_slice(format!("{ax:.2} {ay:.2} m {bx:.2} {by:.2} l S\n").as_bytes());
        }
        c.extend_from_slice(b"[] 0 d\n");
        // the labels: CadText.mm is the height on paper (1 mm = 72/25.4 pt)
        for t in texts {
            let (x, y) = map(t.x, t.y);
            let size = (t.mm * 72.0 / 25.4) as f32 / s;
            let r = (t.rot as f32).to_radians();
            let (co, si) = (r.cos(), r.sin());
            let fill = if t.layer == "LEVELS_TEXT" { "0.0 0.55 0.35 rg " } else { "0 g " };
            c.extend_from_slice(format!("{fill}BT /F1 {size:.1} Tf {co:.4} {si:.4} {:.4} {co:.4} {x:.1} {y:.1} Tm (", -si).as_bytes());
            c.extend_from_slice(&ansi(&t.s));
            c.extend_from_slice(b") Tj ET\n");
        }
        c.extend_from_slice(b"0 g\n");
    }
    // ---- the title block (the same content as on the viewpoint sheets)
    let tb_w = 380.0;
    let tx = W - M - tb_w;
    c.extend_from_slice(format!("0.6 w {tx:.1} {M} m {tx:.1} {:.1} l S\n", M + STRIP).as_bytes());
    for y in [M + STRIP - 38.0, M + 78.0, M + 40.0] {
        c.extend_from_slice(format!("0.4 w {tx:.1} {y:.1} m {:.1} {y:.1} l S\n", W - M).as_bytes());
    }
    c.extend_from_slice(format!("0.4 w {:.1} {M} m {:.1} {:.1} l S\n", W - M - 90.0, W - M - 90.0, M + 40.0).as_bytes());
    if !tb.company.trim().is_empty() {
        text(&mut c, tx + 10.0, M + STRIP - 13.0, 7.5, false, &tb.company.to_uppercase());
    }
    text(&mut c, tx + 10.0, M + STRIP - 30.0, 14.0, true, tb.project_or(project));
    if !tb.client.trim().is_empty() {
        text(&mut c, tx + 230.0, M + STRIP - 13.0, 7.5, false, &format!("Client: {}", tb.client));
    }
    text(&mut c, tx + 10.0, M + STRIP - 52.0, 7.5, false, "SECTION");
    text(&mut c, tx + 10.0, M + STRIP - 67.0, 12.0, true, &wrap(title, 12.0, tb_w - 20.0).into_iter().next().unwrap_or_default());
    text(&mut c, tx + 10.0, M + 64.0, 8.0, false, &format!("Drawn: {}   Checked: {}", if tb.drawn.is_empty() { "-" } else { &tb.drawn }, if tb.checked.is_empty() { "-" } else { &tb.checked }));
    text(&mut c, tx + 10.0, M + 46.0, 8.0, false, &format!("Scale: {scale}   Date: {}   Rev: {}", date.get(..10).unwrap_or(date), if tb.revision.is_empty() { "-" } else { &tb.revision }));
    if !tb.notes.trim().is_empty() {
        text(&mut c, tx + 10.0, M + 25.0, 7.0, false, &wrap(&tb.notes, 7.0, 260.0).into_iter().next().unwrap_or_default());
    } else {
        text(&mut c, tx + 10.0, M + 25.0, 7.0, false, "ManageBIM");
    }
    text(&mut c, W - M - 45.0, M + 18.0, 16.0, true, &format!("{}{:02}", tb.number_prefix, 1));

    write_pdf(&[Page { content: c, image: None }], tb.project_or(project), W * s, H * s)
}

pub(crate) fn write_pdf(pages: &[Page], title: &str, pw: f32, ph: f32) -> Vec<u8> {
    write_pdf_with_logo(pages, title, pw, ph, None)
}

/// As [`write_pdf`], plus one shared image (`/Lg`, a JPEG) that every page can draw - the report logo.
/// It is stored once, after the pages, whatever the number of pages.
pub(crate) fn write_pdf_with_logo(pages: &[Page], title: &str, pw: f32, ph: f32, logo: Option<&(Vec<u8>, u32, u32)>) -> Vec<u8> {
    let logo_id = 6 + pages.len() * 3;
    let logo_res = if logo.is_some() { format!("/Lg {logo_id} 0 R ") } else { String::new() };
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs: Vec<usize> = Vec::new();
    // objects: 1 catalog, 2 pages, 3 F1, 4 F2, 5 info, then per page: page, content, image
    let page_ids: Vec<usize> = (0..pages.len()).map(|i| 6 + i * 3).collect();
    let obj = |out: &mut Vec<u8>, offs: &mut Vec<usize>, id: usize, body: &[u8]| {
        while offs.len() < id {
            offs.push(0);
        }
        offs[id - 1] = out.len();
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    obj(&mut out, &mut offs, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = page_ids.iter().map(|i| format!("{i} 0 R")).collect();
    obj(&mut out, &mut offs, 2, format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).as_bytes());
    obj(&mut out, &mut offs, 3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    obj(&mut out, &mut offs, 4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>");
    let mut info = b"<< /Producer (ManageBIM) /Title (".to_vec();
    info.extend_from_slice(&ansi(title));
    info.extend_from_slice(b") >>");
    obj(&mut out, &mut offs, 5, &info);
    for (i, p) in pages.iter().enumerate() {
        let pid = page_ids[i];
        let im = if p.image.is_some() { format!("/Im1 {} 0 R ", pid + 2) } else { String::new() };
        let res = if im.is_empty() && logo_res.is_empty() { String::new() } else { format!("/XObject << {im}{logo_res}>> ") };
        obj(&mut out, &mut offs, pid, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> {res}>> /Contents {} 0 R >>", pid + 1).as_bytes());
        let mut body = format!("<< /Length {} >>\nstream\n", p.content.len()).into_bytes();
        body.extend_from_slice(&p.content);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offs, pid + 1, &body);
        let mut ib: Vec<u8> = Vec::new();
        if let Some((jpg, w, h)) = &p.image {
            ib.extend_from_slice(format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpg.len()).as_bytes());
            ib.extend_from_slice(jpg);
            ib.extend_from_slice(b"\nendstream");
        } else {
            ib.extend_from_slice(b"null");
        }
        obj(&mut out, &mut offs, pid + 2, &ib);
    }
    if let Some((jpg, w, h)) = logo {
        let mut lb = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", jpg.len()).into_bytes();
        lb.extend_from_slice(jpg);
        lb.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offs, logo_id, &lb);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len() + 1).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn wraps_and_escapes() {
        assert_eq!(super::ansi("a(b)"), b"a\\(b\\)".to_vec());
        assert_eq!(super::ansi("ș"), b"s".to_vec());
        assert!(super::wrap("one two three four five six", 9.0, 40.0).len() > 1);
    }

    /// a 10 m line at 1:100 is 100 mm on paper, on any paper size; what does not fit is made smaller and says so
    #[test]
    fn section_sheet_follows_the_scale() {
        let segs = [("CUT".to_string(), [0.0, 0.0, 10.0, 0.0])];
        for paper in ["A3", "A1"] {
            for (scale, ok) in [(100, true), (5, false)] {
                let tb = super::TitleBlock { paper: paper.into(), scale, ..Default::default() };
                let pdf = String::from_utf8_lossy(&super::section_sheet(&segs, &[], &tb, "P", "T", "2026-12-10")).to_string();
                assert_eq!(pdf.contains(&format!("Scale: 1:{scale}")), ok, "{paper} 1:{scale}");
                let k: f32 = pdf.split(" 0 0 ").next().unwrap().rsplit('\n').next().unwrap().parse().unwrap();
                let l: Vec<f32> = pdf.lines().find(|l| l.contains("1.1 w")).unwrap().split("1.1 w ").nth(1).unwrap().split(' ').filter_map(|v| v.parse().ok()).collect();
                let mm = (l[2] - l[0]) * k * 25.4 / 72.0;
                assert_eq!((mm - 100.0).abs() < 0.1, ok, "{paper} 1:{scale}: {mm}");
            }
        }
    }

    /// a long level label right of the drawing stays inside the frame, at the automatic and at a fixed scale
    #[test]
    fn labels_stay_inside_the_sheet_frame() {
        let segs = [("CUT".to_string(), [0.0, 0.0, 40.0, 0.0]), ("CUT".to_string(), [0.0, 0.0, 0.0, 12.0])];
        let label = "L1_43_High  +237.896 level of the structural slab";
        let texts = [crate::app::CadText::new("LEVELS_TEXT", 40.5, 3.0, 2.5, 0.0, label)];
        for scale in [0, 200] {
            let tb = super::TitleBlock { scale, ..Default::default() };
            let pdf = String::from_utf8_lossy(&super::section_sheet(&segs, &texts, &tb, "P", "T", "2026-12-15")).to_string();
            let line = pdf.lines().find(|l| l.contains(label)).expect("the label is drawn");
            // "... Tf a b c d X Y Tm (label)": X is the start of the label in A3 points
            let v: Vec<f32> = line.split(" Tm (").next().unwrap().split(' ').filter_map(|v| v.parse().ok()).collect();
            let (x, size) = (v[v.len() - 2], v[0]);
            let right = x + label.chars().count() as f32 * size * 0.55;
            assert!(right <= super::W - super::M, "1:{scale}: the label ends at {right}, the frame at {}", super::W - super::M);
            assert!(line.starts_with("0.0 0.55 0.35 rg"), "level labels are green");
        }
    }

    /// the clash report continues on new pages (before, it stopped after the first page)
    #[test]
    fn clash_report_has_all_pages() {
        let rows: Vec<(String, String, String, String, String)> = (0..120).map(|i| ("New".into(), "Major".into(), format!("Very long element name number {i} that would not fit in the column <-> another long name"), "-12 mm".into(), String::new())).collect();
        let pdf = super::clash_report_pdf("P", "T", &rows, "2026-11-23", &super::TitleBlock::default());
        let s = String::from_utf8_lossy(&pdf);
        let pages = s.matches("/Type /Page ").count() + s.matches("/Type /Page/").count() + s.matches("/Type /Page>").count();
        assert!(s.contains("/Count 4") || pages >= 4, "expected 4 pages");
        assert!(s.contains("Page 4 / 4"));
        assert!(s.contains("(120)"), "last row number present");
    }
}

/// The title block of the sheets (PDF and DWG), editable and saved in the project.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TitleBlock {
    pub company: String,
    /// empty = the project name (.bimr)
    pub project: String,
    pub client: String,
    pub drawn: String,
    pub checked: String,
    /// the sheet number prefix: "S-" -> S-01, S-02...
    pub number_prefix: String,
    pub revision: String,
    pub notes: String,
    /// the sheet format: "A3", "A2", "A1", "A0"
    pub paper: String,
    /// the DWG scale on the sheet: 0 = automatic (the largest that fits), otherwise 1:N
    pub scale: u32,
}

impl Default for TitleBlock {
    fn default() -> Self {
        TitleBlock { company: String::new(), project: String::new(), client: String::new(), drawn: String::new(), checked: String::new(), number_prefix: "S-".into(), revision: "A".into(), notes: String::new(), paper: "A3".into(), scale: 0 }
    }
}

impl TitleBlock {
    /// the displayed project name (the one in the title block or the given one)
    pub fn project_or<'a>(&'a self, fallback: &'a str) -> &'a str {
        if self.project.trim().is_empty() { fallback } else { self.project.trim() }
    }
}

pub const PAPERS: [&str; 4] = ["A3", "A2", "A1", "A0"];
pub const SCALES: [u32; 12] = [20, 25, 50, 75, 100, 150, 200, 250, 500, 1000, 2000, 5000];

/// the sheet size (landscape) in millimetres
pub fn paper_mm(p: &str) -> (f64, f64) {
    match p {
        "A2" => (594.0, 420.0),
        "A1" => (841.0, 594.0),
        "A0" => (1189.0, 841.0),
        _ => (420.0, 297.0),
    }
}
