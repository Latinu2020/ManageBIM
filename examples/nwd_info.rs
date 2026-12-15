//! What ManageBIM reads from a NWD / NWC: `cargo run --example nwd_info -- file.nwd [millions of triangles] [build]`
/// (working set, peak working set, private commit) of this process in GB - Windows only, 0 elsewhere
#[cfg(windows)]
fn mem() -> (f64, f64, f64) {
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_faults: u32,
        peak_ws: usize,
        ws: usize,
        _a: [usize; 4],
        commit: usize,
        peak_commit: usize,
    }
    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(h: isize, c: *mut Counters, cb: u32) -> i32;
        fn GetCurrentProcess() -> isize;
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, page_faults: 0, peak_ws: 0, ws: 0, _a: [0; 4], commit: 0, peak_commit: 0 };
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    let g = |b: usize| b as f64 / 1e9;
    (g(c.ws), g(c.peak_ws), g(c.peak_commit))
}
#[cfg(not(windows))]
fn mem() -> (f64, f64, f64) {
    (0.0, 0.0, 0.0)
}

fn report(step: &str) {
    let (ws, peak, commit) = mem();
    println!("[memory] {step}: now {ws:.2} GB, peak {peak:.2} GB, peak commit {commit:.2} GB");
}

fn main() {
    let p = std::env::args().nth(1).expect("file");
    // no number given: the budget the application uses (from the free memory, or MANAGEBIM_TRI_BUDGET)
    let bud = Some(
        std::env::args()
            .nth(2)
            .and_then(|v| v.parse::<f64>().ok())
            .map(|m| (m * 1e6) as usize)
            .unwrap_or_else(bimrust::bimc::triangle_budget),
    );
    println!("triangle budget {:?}", bud);
    let t = std::time::Instant::now();
    let m = bimrust::nwd::load(&p, bud, &|_, _| {}).unwrap_or_else(|e| panic!("{e}"));
    report("after the read");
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
        report("after build_model");
        drop(built);
        report("after dropping the model");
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
