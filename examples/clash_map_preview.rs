//! clash_map_preview: build a real clash test on the sample models, put a section
//! box around the first clash and export the Clash Map exactly as the UI / PDF
//! button does. Useful to verify visually what the 2D TOP plan cuts and draws.
//!
//!   cargo run --release --example clash_map_preview -- out.pdf
use bimrust::app::*;
use bimrust::*;
use std::sync::Arc;

fn app() -> App {
    let p = |_: f32, _: &str| {};
    let a = load_any("samples/Block_A_Architecture_Structure.ifc", &p, None).unwrap();
    let b = load_any("samples/Block_A_MEP.ifc", &p, None).unwrap();
    let o = a.center();
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(build_model(
        a,
        "samples/Block_A_Architecture_Structure.ifc",
        o,
    ))));
    app.models
        .push(Some(Arc::new(build_model(b, "samples/Block_A_MEP.ifc", o))));
    app
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| std::env::temp_dir().join("clash_map_preview.pdf").to_string_lossy().into_owned());
    let mut app = app();
    app.clash.tests[0].a = Selector {
        kind: SelKind::Model,
        value: "Block_A_Architecture_Structure.ifc".into(),
    };
    app.clash.tests[0].b = Selector {
        kind: SelKind::Model,
        value: "Block_A_MEP.ifc".into(),
    };
    app.run_clash_blocking(0);
    let r = app.clash.tests[0]
        .results
        .first()
        .expect("sample has clashes")
        .clone();
    let q = r.point;
    let half: f32 = std::env::var("MB_CM_HALF")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3.0);
    println!("clash point = {:?}, box half = {half}", q);
    // a box around the first clash: everything outside must be clipped away
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [q[0] - half, q[1] - half, q[2] - 1.5];
    app.section.bmax = [q[0] + half, q[1] + half, q[2] + 1.5];
    app.settings.section_cut_offset = 1.0;
    app.settings.cad_view = CadView::Front; // must NOT influence the Clash Map
    app.settings.cad_view_pos = 0.7;
    // the on-screen map asks for this drawing every frame: report what one call costs
    let t0 = std::time::Instant::now();
    for _ in 0..10 {
        let _ = app.clash_map_drawing();
    }
    println!("clash_map_drawing: {:.1} ms per call", t0.elapsed().as_secs_f64() * 100.0);
    if let Some((segs, texts, axis, value)) = app.clash_map_drawing() {
        println!("plan: {} segments, axis={axis}, cut={value}", segs.len());
        let mut outside = 0;
        for (_, s) in &segs {
            for (x, y) in [(s[0], s[1]), (s[2], s[3])] {
                if x < app.section.bmin[0] as f64 - 1e-3
                    || x > app.section.bmax[0] as f64 + 1e-3
                    || y < app.section.bmin[1] as f64 - 1e-3
                    || y > app.section.bmax[1] as f64 + 1e-3
                {
                    outside += 1;
                }
            }
        }
        println!("endpoints outside the section box (local coords): {outside}");
        // an SVG twin of the sheet, so it can be inspected visually in a browser
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (_, s) in &segs {
            x0 = x0.min(s[0]).min(s[2]);
            x1 = x1.max(s[0]).max(s[2]);
            y0 = y0.min(s[1]).min(s[3]);
            y1 = y1.max(s[1]).max(s[3]);
        }
        let pad = 0.5;
        let svg_path = std::path::PathBuf::from(&out).with_extension("svg");
        let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.3} {:.3} {:.3} {:.3}\" width=\"1400\">\n<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"#f6f3e8\"/>\n<g transform=\"matrix(1,0,0,-1,0,{:.3})\">\n",
            x0 - pad, y0 - pad, (x1 - x0) + 2.0 * pad, (y1 - y0) + 2.0 * pad,
            x0 - pad, y0 - pad, (x1 - x0) + 2.0 * pad, (y1 - y0) + 2.0 * pad, y0 + y1);
        for (layer, s) in &segs {
            let col = if layer == "CLASH_NEW" {
                "#e0483a"
            } else if layer == "HIDDEN" || layer == "BEHIND" {
                "#777b84"
            } else if layer == "GRIDS" || layer == "DIMS" || layer == "HATCH" {
                "#51689c"
            } else {
                "#1a1c22"
            };
            let dash = if layer == "HIDDEN" || layer == "BEHIND" {
                " stroke-dasharray=\"0.12 0.08\""
            } else {
                ""
            };
            svg.push_str(&format!("<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"{col}\" stroke-width=\"0.035\"{dash}/>\n", s[0], s[1], s[2], s[3]));
        }
        for t in &texts {
            svg.push_str(&format!(
                "<text x=\"{:.3}\" y=\"{:.3}\" font-size=\"0.32\" fill=\"#333\">{:?}</text>\n",
                t.x, t.y, t.s
            ));
        }
        svg.push_str("</g>\n</svg>\n");
        std::fs::write(&svg_path, svg).unwrap();
        println!("wrote {}", svg_path.display());
    } else {
        println!("NO PLAN drawing");
    }
    app.export_clash_map(&out);
    println!("wrote {out}");
}
