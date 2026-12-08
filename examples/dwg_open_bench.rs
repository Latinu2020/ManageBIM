//! 0b.7: where the time goes when a DWG is opened. Usage:
//! `cargo run --release --example dwg_open_bench -- [drawing.dwg]` (without a file, a large drawing is generated).
use acadrust::entities::{Line, Text};
use acadrust::types::Vector3;
use acadrust::{CadDocument, DwgReader, DwgWriter, DxfVersion, EntityType};
use std::time::Instant;

fn generated() -> std::path::PathBuf {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    for i in 0..200_000usize {
        let (x, y) = ((i % 500) as f64 * 3.0, (i / 500) as f64 * 3.0);
        doc.add_entity(EntityType::Line(Line::from_coords(
            x,
            y,
            0.0,
            x + 2.0,
            y + 1.0,
            0.0,
        )))
        .unwrap();
        if i % 10 == 0 {
            let mut t = Text::new();
            t.value = format!("P-{i}");
            t.insertion_point = Vector3::new(x, y, 0.0);
            t.height = 0.5;
            doc.add_entity(EntityType::Text(t)).unwrap();
        }
    }
    let path = std::env::temp_dir().join("mb_dwg_open_bench.dwg");
    std::fs::write(&path, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    path
}

fn step<R>(label: &str, f: impl FnOnce() -> R) -> R {
    let t = Instant::now();
    let r = f();
    println!("{label:<44}{:>9.0} ms", t.elapsed().as_secs_f64() * 1e3);
    r
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| step("generate the drawing", generated));
    let p = path.to_string_lossy().to_string();
    println!(
        "{p}: {:.1} MB",
        std::fs::metadata(&path)
            .map(|m| m.len() as f64 / 1e6)
            .unwrap_or(0.0)
    );
    let doc = step("1. read the file (acadrust)", || {
        DwgReader::from_file(&p).unwrap().read().unwrap()
    });
    step("2. mesh the ACIS solids", || {
        bimrust::acis::mesh_document(&doc, &|_, _| {})
    });
    let d = step("3. lines and texts (2D reader)", || {
        bimrust::cad2d::from_document_3d(&doc, "bench")
    });
    println!("   {} segments, {} texts", d.segs.len(), d.texts.len());
    drop(doc);
    let raw = step("the whole conversion to a 3D model", || {
        bimrust::formats::convert_dwg_native(&p, &|_, _| {}, None).unwrap()
    });
    let origin = raw.center();
    step("build the display model", || {
        bimrust::build_model(raw, &p, origin)
    });
}
