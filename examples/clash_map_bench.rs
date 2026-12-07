//! clash_map_bench: times the Clash Map on real models, the way the window uses it every frame -
//! open (storey section box), the plan drawing (cached), and moving the cut plane slider.
//!
//!   cargo run --release --example clash_map_bench -- <model A> <model B>
use bimrust::app::*;
use bimrust::*;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let p = |_: f32, _: &str| {};
    let t = Instant::now();
    let a = load_any(&args[0], &p, None).expect("model A");
    let o = a.center();
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(build_model(a, &args[0], o))));
    let second = args.get(1).filter(|b| *b != &args[0]).cloned();
    if let Some(bp) = &second {
        let b = load_any(bp, &p, None).expect("model B");
        app.models.push(Some(Arc::new(build_model(b, bp, o))));
    }
    let tris: usize = app.loaded_models().map(|(_, m)| m.tri_total()).sum();
    println!(
        "loaded in {:.1} s, {tris} triangles",
        t.elapsed().as_secs_f32()
    );
    let name = |p: &str| {
        std::path::Path::new(p)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string()
    };
    app.clash.tests[0].a = Selector {
        kind: SelKind::Model,
        value: name(&args[0]),
    };
    app.clash.tests[0].b = Selector {
        kind: SelKind::Model,
        value: name(second.as_deref().unwrap_or(&args[0])),
    };
    let t = Instant::now();
    app.run_clash_blocking(0);
    println!(
        "clash test: {} results in {:.1} s",
        app.clash.tests[0].results.len(),
        t.elapsed().as_secs_f32()
    );
    if app.clash.tests[0].results.is_empty() {
        return;
    }
    let t = Instant::now();
    let pick: usize = std::env::var("MB_CLASH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
        .min(app.clash.tests[0].results.len() - 1);
    println!(
        "clash #{} at z {:.3} (local)",
        pick + 1,
        app.clash.tests[0].results[pick].point[2]
    );
    let lv = app.scene_grids().levels;
    println!(
        "levels: {}",
        lv.iter()
            .map(|(n, z)| format!("{n} {z:.2}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    app.clash_map_setup(0, pick);
    println!(
        "open (setup): {:.0} ms, band {:?}, top {:.2}",
        t.elapsed().as_secs_f64() * 1e3,
        app.clash_map_band,
        app.section.bmax[2]
    );
    for k in 0..3 {
        let t = Instant::now();
        let d = app.clash_map_drawing();
        println!(
            "frame {k}: plan {:.0} ms, {} segments",
            t.elapsed().as_secs_f64() * 1e3,
            d.map(|x| x.0.len()).unwrap_or(0)
        );
    }
    let h0 = app.clash_map_top_height().unwrap_or(1.0);
    for (step, h) in [h0 + 1.0, h0 + 2.0, h0 - 0.5, 0.2].into_iter().enumerate() {
        app.clash_map_set_top(h);
        println!(
            "  asked {h:.2} -> top height {:.2} (box top z {:.2})",
            app.clash_map_top_height().unwrap_or(-1.0),
            app.section.bmax[2]
        );
        let t = Instant::now();
        let d = app.clash_map_drawing();
        println!(
            "slider {step}: plan {:.0} ms, {} segments",
            t.elapsed().as_secs_f64() * 1e3,
            d.map(|x| x.0.len()).unwrap_or(0)
        );
    }
}
