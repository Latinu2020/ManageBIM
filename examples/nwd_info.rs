//! What ManageBIM reads from a NWD / NWC: `cargo run --example nwd_info -- file.nwd [millions of triangles] [build]`
fn main() {
    let p = std::env::args().nth(1).expect("file");
    let bud = std::env::args()
        .nth(2)
        .and_then(|v| v.parse::<f64>().ok())
        .map(|m| (m * 1e6) as usize);
    let t = std::time::Instant::now();
    let m = bimrust::nwd::load(&p, bud, &|_, _| {}).unwrap_or_else(|e| panic!("{e}"));
    let (mut lo, mut hi) = (glam::DVec3::MAX, glam::DVec3::MIN);
    for v in m.elements.iter().flat_map(|e| e.tris.iter().flatten()) {
        lo = lo.min(*v);
        hi = hi.max(*v);
    }
    println!(
        "{:.1} s, {} elements, {} triangles, {} properties",
        t.elapsed().as_secs_f32(),
        m.elements.len(),
        m.elements.iter().map(|e| e.tris.len()).sum::<usize>(),
        m.elements.iter().map(|e| e.props.len()).sum::<usize>()
    );
    println!("from {lo:.3} to {hi:.3}\n{:?}\n{:?}", m.info, m.warnings);
    // the third argument `build` also times what the application does after the read (the 99 % step)
    if std::env::args().nth(3).as_deref() == Some("build") {
        let t = std::time::Instant::now();
        let built = bimrust::build_model(m, &p, glam::DVec3::ZERO);
        println!(
            "build_model {:.1} s, {} triangles",
            t.elapsed().as_secs_f32(),
            built.tri_total()
        );
        return;
    }
    for e in m.elements.iter().step_by((m.elements.len() / 4).max(1)) {
        println!(
            "- {} [{}] {} {} tris {} hidden {}",
            e.name,
            e.ifc_type,
            e.storey,
            e.guid,
            e.tris.len(),
            e.default_hidden
        );
        for p in e.props.iter().take(40) {
            println!("    {} / {} = {}", p.group, p.name, p.value);
        }
    }
}
