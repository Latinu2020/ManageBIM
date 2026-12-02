//! Times opening a LAS / LAZ point cloud: `cargo run --release --example las_bench -- file.laz`
use std::time::Instant;
fn main() {
    let path = std::env::args().nth(1).expect("path");
    let t = Instant::now();
    let last = std::cell::Cell::new(0.0f32);
    let prog = |f: f32, s: &str| {
        if f - last.get() > 0.1 || f > 0.98 {
            last.set(f);
            println!(
                "  {:>5.1}s  {:>3.0}%  {s}",
                t.elapsed().as_secs_f64(),
                f * 100.0
            );
        }
    };
    match bimrust::e57::read_las(&path, &prog) {
        Ok((raw, c)) => println!(
            "read OK in {:.1}s: {} elements, cloud base {:?}",
            t.elapsed().as_secs_f64(),
            raw.elements.len(),
            c.base
        ),
        Err(e) => println!("ERROR after {:.1}s: {e}", t.elapsed().as_secs_f64()),
    }
}
