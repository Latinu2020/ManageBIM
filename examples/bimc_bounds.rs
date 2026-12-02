//! Prints the bounding box of a .bimc in world coordinates and what a 32-bit float can still resolve there:
//! `cargo run --release --example bimc_bounds -- model.bimc [budget in millions of triangles]`
fn main() {
    let path = std::env::args().nth(1).expect("path");
    if let Some(b) = std::env::args().nth(2) {
        std::env::set_var("MANAGEBIM_TRI_BUDGET", b);
    }
    let m = bimrust::bimc::read(&path).expect("read");
    let (mut lo, mut hi) = (
        glam::DVec3::splat(f64::INFINITY),
        glam::DVec3::splat(f64::NEG_INFINITY),
    );
    for e in &m.elements {
        for t in &e.tris {
            for v in t {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
    }
    let c = (lo + hi) * 0.5;
    println!(
        "{} elements; world bounding box: min {lo:.3} max {hi:.3}",
        m.elements.len()
    );
    println!(
        "size {:.1} x {:.1} x {:.1} m, centre {c:.3}",
        hi.x - lo.x,
        hi.y - lo.y,
        hi.z - lo.z
    );
    let ulp = |v: f64| (v as f32).next_up() as f64 - (v as f32) as f64;
    println!("a 32-bit float step at the world coordinates: x {:.4} m, y {:.4} m, z {:.4} m (at the centre of a local model: ~0.0001 m)", ulp(c.x.abs().max(hi.x.abs())), ulp(c.y.abs().max(hi.y.abs())), ulp(c.z.abs().max(hi.z.abs())));

    // the elements far from the bulk of the model: the centre of each element against the median centre
    let mut centres: Vec<(usize, glam::DVec3)> = Vec::new();
    for (i, e) in m.elements.iter().enumerate() {
        if e.tris.is_empty() {
            continue;
        }
        let (mut l, mut h) = (
            glam::DVec3::splat(f64::INFINITY),
            glam::DVec3::splat(f64::NEG_INFINITY),
        );
        for t in &e.tris {
            for v in t {
                l = l.min(*v);
                h = h.max(*v);
            }
        }
        centres.push((i, (l + h) * 0.5));
    }
    let med = |f: &dyn Fn(&glam::DVec3) -> f64| {
        let mut v: Vec<f64> = centres.iter().map(|c| f(&c.1)).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    let mc = glam::DVec3::new(med(&|c| c.x), med(&|c| c.y), med(&|c| c.z));
    let mut far: Vec<(f64, usize)> = centres
        .iter()
        .map(|(i, c)| ((*c - mc).length(), *i))
        .collect();
    far.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    println!("median centre {mc:.1}");
    for r in [50.0, 100.0, 300.0, 1000.0] {
        println!(
            "  elements further than {r} m from the median centre: {}",
            far.iter().filter(|f| f.0 > r).count()
        );
    }
    for (d, i) in far.iter().take(12) {
        let e = &m.elements[*i];
        println!(
            "  {:>7.1} m  {}  [{}]  level {}",
            d, e.name, e.ifc_type, e.storey
        );
    }
}
