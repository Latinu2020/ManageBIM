//! bimc_info: inspect a .bimc exported by an add-in or by ManageBIM itself.
//! Prints element / triangle counts, GUID and level coverage, the category
//! summary and a sample of properties so a host export can be verified without
//! opening the GUI.
//!
//!   cargo run --example bimc_info -- "Navisworks - Architecture.bimc"
//!   cargo run --example bimc_info -- "Navisworks - Architecture.bimc" glaz
//!
//! The optional second argument filters elements by name / category / level /
//! GUID / property text (case-insensitive) and also reports their alpha range,
//! so "missing glass" exports can be checked without the GUI.
fn main() {
    let path = std::env::args().nth(1).expect("usage: bimc_info <file.bimc> [filter]");
    let filter = std::env::args().nth(2).map(|s| s.to_lowercase());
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

    // category summary: the quickest way to see whether a whole Revit category
    // (Curtain Wall Panels, Windows, ...) is missing from an export
    let mut cats: std::collections::BTreeMap<(&str, &str), (usize, usize)> = std::collections::BTreeMap::new();
    for e in &m.elements {
        let c = cats.entry((e.ifc_type.as_str(), e.name.as_str())).or_default();
        c.0 += 1;
        c.1 += e.tris.len();
    }
    let mut by_type: std::collections::BTreeMap<&str, (usize, usize)> = std::collections::BTreeMap::new();
    for e in &m.elements {
        let c = by_type.entry(if e.ifc_type.is_empty() { "(no category)" } else { e.ifc_type.as_str() }).or_default();
        c.0 += 1;
        c.1 += e.tris.len();
    }
    let mut types: Vec<_> = by_type.into_iter().collect();
    types.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then_with(|| a.0.cmp(b.0)));
    println!("  categories ({}):", types.len());
    for (t, (n, tr)) in types.iter().take(40) {
        println!("    {t}: {n} elements, {tr} triangles");
    }

    if let Some(f) = filter {
        let hit = |e: &bimrust::model::RawElement| {
            e.name.to_lowercase().contains(&f)
                || e.ifc_type.to_lowercase().contains(&f)
                || e.storey.to_lowercase().contains(&f)
                || e.guid.to_lowercase().contains(&f)
                || e.props.iter().any(|p| format!("{}/{}/{}", p.group, p.name, p.value).to_lowercase().contains(&f))
        };
        let found: Vec<_> = m.elements.iter().filter(|e| hit(e)).collect();
        println!("  filter '{f}': {} elements", found.len());
        for e in found.iter().take(60) {
            let (mut lo, mut hi) = (255u8, 0u8);
            for c in &e.colors {
                lo = lo.min(c[3]);
                hi = hi.max(c[3]);
            }
            let hidden = if e.default_hidden { " hidden" } else { "" };
            println!("    {} [{}] level={} tris={} alpha={}..{}{}", e.name, e.ifc_type, e.storey, e.tris.len(), lo, hi, hidden);
        }
        // also list the element names that contain the filter but no geometry
        let names: Vec<_> = cats.keys().filter(|(t, n)| t.to_lowercase().contains(&f) || n.to_lowercase().contains(&f)).collect();
        if !names.is_empty() {
            println!("  matching names in the category map: {names:?}");
        }
    }
}
