//! C1 measurement: how long does `draw_lists` (culling + LOD + range merging) take on a synthetic model of
//! N repeated elements (columns/bolts style)? Usage: `cargo run --release --example draw_bench -- 200000`
use bimrust::app::App;
use bimrust::model::{RawElement, RawModel};
use glam::DVec3;
use std::sync::Arc;
use std::time::Instant;

fn cube(x: f64, y: f64, z: f64, s: f64) -> Vec<[DVec3; 3]> {
    let p = |dx: f64, dy: f64, dz: f64| DVec3::new(x + dx * s, y + dy * s, z + dz * s);
    let q = [
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(1., 1., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(1., 0., 1.),
        p(1., 1., 1.),
        p(0., 1., 1.),
    ];
    let f = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    f.iter().map(|t| [q[t[0]], q[t[1]], q[t[2]]]).collect()
}

fn main() {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(200_000);
    let side = (n as f64).cbrt().ceil() as usize;
    let mut elements = Vec::with_capacity(n);
    for i in 0..n {
        let (x, y, z) = (
            (i % side) as f64 * 3.0,
            ((i / side) % side) as f64 * 3.0,
            (i / (side * side)) as f64 * 3.0,
        );
        elements.push(RawElement {
            name: format!("E{i}"),
            ifc_type: "IfcColumn".into(),
            guid: format!("g{i}"),
            storey: String::new(),
            props: vec![],
            tris: cube(x, y, z, 1.0),
            colors: vec![],
            default_hidden: false,
        });
    }
    let raw = RawModel { lines: None,
        elements,
        info: vec![],
        warnings: vec![],
    };
    let o = raw.center();
    let t = Instant::now();
    let model = bimrust::build_model(raw, "synthetic.ifc", o);
    println!(
        "{n} elements, {} triangles: build_model {:.0} ms",
        n * 12,
        t.elapsed().as_secs_f64() * 1e3
    );
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(model)));
    *app.origin.lock().unwrap() = Some(o);
    let bb = app.scene_aabb();
    for (label, inside) in [
        ("whole model in view", false),
        ("camera inside the model", true),
    ] {
        app.cam.fit(&bb);
        if inside {
            app.cam.eye = (bb.center() + glam::Vec3::new(0.0, 0.0, 0.0)).into();
        }
        let p = app.frame_params(1.6);
        let mut times = vec![];
        let mut drawn = 0;
        for _ in 0..5 {
            let t = Instant::now();
            let l = app.draw_lists(&p, 1080.0);
            times.push(t.elapsed().as_secs_f64() * 1e3);
            drawn = l
                .values()
                .flat_map(|l| l.all.iter().map(|r| r.1 as i64))
                .sum::<i64>()
                / 3;
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "  {label}: draw_lists median {:.1} ms, drawn {} of {} triangles",
            times[2],
            drawn,
            n * 12
        );
    }
}
