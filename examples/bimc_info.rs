//! bimc_info: inspect a .bimc exported by an add-in or by ManageBIM itself.
//! Prints element / triangle counts, GUID and level coverage, and a sample of
//! properties so a host export can be verified without opening the GUI.
//!
//!   cargo run --example bimc_info -- "Navisworks - Architecture.bimc"
fn main() {
    let path = std::env::args().nth(1).expect("usage: bimc_info <file.bimc>");
    let m = bimrust::bimc::read(&path).expect("read .bimc");
    let tris: usize = m.elements.iter().map(|e| e.tris.len()).sum();
    let props: usize = m.elements.iter().map(|e| e.props.len()).sum();
    let with_guid = m.elements.iter().filter(|e| !e.guid.is_empty()).count();
    let with_level = m.elements.iter().filter(|e| !e.storey.is_empty()).count();
    let mut levels: Vec<&str> = m.elements.iter().map(|e| e.storey.as_str()).filter(|s| !s.is_empty()).collect();
    levels.sort_unstable();
    levels.dedup();
    println!("{}: {} elements, {} triangles, {} properties, {} warnings", path, m.elements.len(), tris, props, m.warnings.len());
    println!("  GUIDs: {with_guid}, levels: {with_level} ({} distinct)", levels.len());
    println!("  levels: {}", levels.iter().take(12).copied().collect::<Vec<_>>().join(" | "));
    for (k, v) in m.info.iter().take(15) {
        println!("  info {k} = {v}");
    }
    if let Some(e) = m.elements.iter().find(|e| !e.props.is_empty()) {
        println!("  example: {} [{}] level={} guid={}", e.name, e.ifc_type, e.storey, e.guid);
        for p in e.props.iter().take(15) {
            println!("    {}/{} = {}", p.group, p.name, p.value);
        }
    }
}
