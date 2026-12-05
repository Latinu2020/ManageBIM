//! Diagnostic: load an IFC with the ManageBIM reader and print the result.
fn main() {
    let path = std::env::args().nth(1).expect("usage: ifc_check model.ifc");
    match bimrust::ifc::load_ifc(&path, &|_, _| {}) {
        Ok(m) => {
            println!("{} elements", m.elements.len());
            for e in m.elements.iter().take(5) {
                println!("  {} | {} | {} props", e.ifc_type, e.name, e.props.len());
            }
            for w in &m.warnings {
                println!("warning: {w}");
            }
        }
        Err(e) => println!("ERROR: {e}"),
    }
}
