//! Diagnostic: export a Revit file to IFC with the built-in rvt reader.
//! `cargo run --example rvt_dump -- model.rvt out.ifc`
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().ok_or("usage: rvt_dump model.rvt out.ifc")?;
    let out = args.next().ok_or("usage: rvt_dump model.rvt out.ifc")?;
    let mut rf = rvt::RevitFile::open(&path)?;
    let result = rvt::ifc::RvtDocExporter.export_with_diagnostics(&mut rf)?;
    println!("entities: {}", result.model.entities.len());
    println!(
        "diagnostics: {}",
        serde_json::to_string(&result.diagnostics)?
    );
    std::fs::write(out, rvt::ifc::write_step(&result.model))?;
    Ok(())
}
