//! bimc-convert: converts models (IFC, glTF, STEP, DWG, OBJ, FBX...) to the native ManageBIM format (.bimc),
//! from the command line. The .bimc file opens instantly in ManageBIM.
//!
//!   bimc-convert model.ifc                 -> model.ifc.bimc (next to the model)
//!   bimc-convert model.ifc output.bimc      -> output.bimc
//!   bimc-convert a.ifc b.ifc c.dwg          -> one .bimc for each
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help" || a == "/?") {
        eprintln!("bimc-convert {} - convert models to ManageBIM .bimc", env!("CARGO_PKG_VERSION"));
        eprintln!("usage: bimc-convert <model> [output.bimc]");
        eprintln!("       bimc-convert <model1> <model2> ...   (one .bimc next to each model)");
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }
    // two arguments and the second is .bimc = input + output; otherwise each argument is a model
    let jobs: Vec<(String, String)> = if args.len() == 2 && args[1].to_lowercase().ends_with(".bimc") && !args[0].to_lowercase().ends_with(".bimc") {
        vec![(args[0].clone(), args[1].clone())]
    } else {
        args.iter().map(|a| (a.clone(), bimrust::bimc::cache_path(a))).collect()
    };
    let mut failed = 0;
    for (src, dst) in jobs {
        let t = std::time::Instant::now();
        // on the command line nobody can be asked: a .rvt the built-in reader cannot open goes through Navisworks
        let read = bimrust::load_any(&src, &|_, _| {}, None).or_else(|e| {
            if !src.to_lowercase().ends_with(".rvt") || !bimrust::formats::navisworks_ready() {
                return Err(e);
            }
            eprintln!("{src}: {e}\nconverting through Navisworks");
            bimrust::load_rvt_navisworks(&src, &|_, _| {}).map_err(|n| format!("{e}\nThrough Navisworks: {n}"))
        });
        match read.and_then(|raw| {
            let n = raw.elements.len();
            bimrust::bimc::write(&raw, &dst).map(|bytes| (n, bytes))
        }) {
            Ok((n, bytes)) => println!("{src} -> {dst}: {n} elements, {:.1} MB, {:.1} s", bytes as f64 / 1e6, t.elapsed().as_secs_f32()),
            Err(e) => {
                eprintln!("{src}: {e}");
                failed += 1;
            }
        }
    }
    if failed > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
