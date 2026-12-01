//! sync_sel: writes a Live Link selection file exactly as ManageBIM does when you select
//! elements (the same identifiers, `sync::ids_of`), for the Navisworks / Revit Live Link test:
//!
//!   cargo run --example sync_sel -- <model.ifc> <out.sel> <element name> [more names]
use bimrust::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: sync_sel <model> <out.sel> <element name> [more names]");
        std::process::exit(2);
    }
    let raw = load_any(&args[0], &|_, _| {}).expect("load the model");
    let model = build_model(raw, &args[0], glam::DVec3::ZERO);
    let mut s = String::from("MBSEL1\n");
    let mut n = 0;
    for e in model
        .elements
        .iter()
        .filter(|e| args[2..].iter().any(|w| e.name == *w))
    {
        let ids = sync::ids_of(e);
        if !ids.is_empty() {
            s.push_str(&ids.join("|"));
            s.push('\n');
            n += 1;
        }
    }
    std::fs::write(&args[1], s).expect("write the selection file");
    println!("{n} element(s) -> {}", args[1]);
    if n == 0 {
        std::process::exit(1);
    }
}
