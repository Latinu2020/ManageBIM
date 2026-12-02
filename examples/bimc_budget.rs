//! Opens a .bimc with the automatic triangle budget and prints what was loaded and how long it took:
//! `cargo run --release --example bimc_budget -- model.bimc [budget in millions of triangles]`
use std::time::Instant;
fn main() {
    let path = std::env::args().nth(1).expect("path");
    if let Some(b) = std::env::args().nth(2) {
        std::env::set_var("MANAGEBIM_TRI_BUDGET", b);
    }
    println!(
        "triangle budget: {} million",
        bimrust::bimc::triangle_budget() / 1_000_000
    );
    let t = Instant::now();
    match bimrust::bimc::read(&path) {
        Ok(m) => {
            let tris: usize = m.elements.iter().map(|e| e.tris.len()).sum();
            println!(
                "read in {:.1} s: {} elements, {} triangles",
                t.elapsed().as_secs_f64(),
                m.elements.len(),
                tris
            );
            for (k, v) in m.info.iter().filter(|(k, _)| k == "Simplified") {
                println!("{k}: {v}");
            }
            let t = Instant::now();
            let o = m.center();
            let model = bimrust::build_model(m, &path, o);
            println!(
                "build_model {:.1} s: {} elements, {} triangles in the model",
                t.elapsed().as_secs_f64(),
                model.elements.len(),
                model.tri_total()
            );
        }
        Err(e) => println!("ERROR after {:.1} s: {e}", t.elapsed().as_secs_f64()),
    }
}
