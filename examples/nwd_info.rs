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
    // the time of every stage of the read (a stage changes when the text of the progress, without its numbers, changes)
    let last = std::cell::RefCell::new((String::new(), std::time::Instant::now()));
    let stage = |_: f32, s: &str| {
        let stem: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
        let mut l = last.borrow_mut();
        if l.0 != stem {
            if !l.0.is_empty() {
                println!("[stage] {:<34} {:6.1} s", l.0.trim(), l.1.elapsed().as_secs_f32());
            }
            *l = (stem, std::time::Instant::now());
        }
    };
    let m = bimrust::nwd::load(&p, bud, &stage).unwrap_or_else(|e| panic!("{e}"));
    println!("[stage] {:<34} {:6.1} s", last.borrow().0.trim(), last.borrow().1.elapsed().as_secs_f32());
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
        // where the memory of the finished model is, by part (the vectors' capacity, not counting shared texts)
        let gb = |b: usize| b as f64 / 1e9;
        let props: usize = built.elements.iter().map(|e| e.props.capacity() * std::mem::size_of::<bimrust::model::Prop>()).sum();
        let names: usize = built.elements.iter().map(|e| e.name.capacity() + e.ifc_type.capacity() + e.guid.capacity() + e.storey.capacity()).sum();
        println!(
            "[parts] properties {:.2} GB ({} props), element texts {:.2} GB, elements {:.2} GB, positions {:.2} GB, colours {:.2} GB",
            gb(props),
            built.elements.iter().map(|e| e.props.len()).sum::<usize>(),
            gb(names),
            gb(built.elements.capacity() * std::mem::size_of::<bimrust::model::Element>()),
            gb(built.pos.capacity() * 12),
            gb(built.tri_color.capacity() * 4)
        );
        // how often the values repeat: allocations now against distinct texts
        let mut ptrs = std::collections::HashSet::new();
        let mut texts = std::collections::HashSet::new();
        let (mut shared_bytes, mut unique_bytes) = (0usize, 0usize);
        for p in built.elements.iter().flat_map(|e| e.props.iter()) {
            if ptrs.insert(p.value.as_ptr()) {
                shared_bytes += p.value.len();
            }
            if texts.insert(p.value.as_ref()) {
                unique_bytes += p.value.len();
            }
        }
        println!("[values] {} allocations ({:.2} GB of text), {} distinct ({:.2} GB)", ptrs.len(), gb(shared_bytes), texts.len(), gb(unique_bytes));
        drop((ptrs, texts));
        let mut built = built;
        for e in &mut built.elements {
            e.props = Vec::new();
        }
        report("after dropping every property (what keeping them on disk would save)");
        drop(built);
        report("after dropping the model");
        #[cfg(windows)]
        {
            extern "system" {
                fn GetProcessHeap() -> isize;
                fn HeapCompact(h: isize, f: u32) -> usize;
            }
            unsafe { HeapCompact(GetProcessHeap(), 0) };
            report("after HeapCompact");
        }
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
