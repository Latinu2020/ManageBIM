//! Revit (`.rvt`) import through the pure-Rust [`rvt`] crate (rvt-rs).
//!
//! The crate reads the Revit project file directly (no Revit installation) and builds the model in memory; we pass it
//! on as IFC text to the normal IFC reader (nothing is written to disk), so the elements, colours and properties
//! arrive in ManageBIM like any other model. When the file cannot be read (a damaged file, a format the crate does
//! not know yet, no element with a shape) the error says why; the application then offers the installed Navisworks,
//! and starts it only when the user agrees.

use crate::model::RawModel;
use rvt::ifc::{ExportNote, ExportOptions, ExportRun, SavedMeshChoice};

/// Opens a `.rvt` file with the built-in reader. `path` stays the model path (the name, the folder of textures).
pub fn load_rvt(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    // whatever went wrong, the way to open the model without this reader
    read(path, progress).map_err(|e| format!("{e}. Export it to IFC from Revit, or send it with the ManageBIM add-in for Revit."))
}

fn read(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.02, "Reading the Revit file");
    // a bug in the reader must not close the application; `progress` (which cancels by unwinding) stays outside
    let run = std::panic::catch_unwind(|| export(path)).unwrap_or_else(|_| {
        Err("the built-in Revit reader stopped on an internal error in this file".into())
    })?;
    progress(0.40, "Building the Revit geometry");
    // IFC keeps the element types, names, levels and properties; glTF is the fallback (geometry and colours only)
    let step = rvt::ifc::write_step(&run.model);
    let mut m = match crate::ifc::load_ifc_bytes(step.into(), progress) {
        Ok(m) if !m.elements.is_empty() => m,
        _ => {
            progress(0.55, "Building the Revit geometry (glTF)");
            let glb = rvt::ifc::gltf::model_to_glb(&run.model);
            crate::gltf_load::load_gltf_bytes(&glb, path, progress, None)
                .ok()
                .filter(|m| !m.elements.is_empty())
                .ok_or_else(|| nothing_to_show(&run))?
        }
    };
    m.info.push((
        crate::IMPORTED_WITH.into(),
        "the built-in Revit reader (rvt)".into(),
    ));
    m.warnings.extend(warnings(&run));
    Ok(m)
}

/// The model the way the `rvt-ifc` tool of the crate builds it, with the limits of its `--large-model`.
fn export(path: &str) -> Result<ExportRun, String> {
    // the default limits leave out, without an error, a part of the file over 256 MB: a large project lost elements
    let limits = rvt::cli::open_limits(None, None, true);
    let walker = rvt::walker::WalkerLimits {
        max_scan_bytes: limits.inflate_limits.max_output_bytes,
        ..Default::default()
    };
    let mut rf = rvt::RevitFile::open_with_limits(path, limits)
        .map_err(|e| format!("the built-in Revit reader cannot open the file: {e}"))?;
    // the geometry Revit saved for display; without it doors, windows, furniture, railings... are their bounding boxes
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::All);
    rvt::ifc::run_export_with_limits(&mut rf, &options, walker)
        .map_err(|e| format!("the built-in Revit reader cannot read the model: {e}"))
}

/// Why a file that was read gives an empty model: which elements it holds (their shape is missing), or none at all.
/// Typical for a site / civil model, whose terrain the reader cannot draw in every case.
fn nothing_to_show(run: &ExportRun) -> String {
    let mut types: std::collections::BTreeMap<&str, usize> = Default::default();
    for e in &run.model.entities {
        if let rvt::ifc::entities::IfcEntity::BuildingElement { ifc_type, .. } = e {
            *types.entry(ifc_type).or_default() += 1;
        }
    }
    let mut why = if types.is_empty() {
        String::from("the built-in Revit reader found no building elements in this file (it may be a family, an empty project, a file that only holds links, or a Revit version the reader does not know yet)")
    } else {
        let mut list: Vec<(&str, usize)> = types.iter().map(|(t, n)| (*t, *n)).collect();
        list.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let names: Vec<String> = list.iter().take(5).map(|(t, n)| format!("{t}: {n}")).collect();
        format!("the built-in Revit reader found {} elements, but none with a shape it can read ({})", types.values().sum::<usize>(), names.join(", "))
    };
    for w in warnings(run) {
        why.push_str("; ");
        why.push_str(w.trim_end_matches('.'));
    }
    why
}

/// What the reader left out or simplified: the user must know before measuring or running a clash test.
fn warnings(run: &ExportRun) -> Vec<String> {
    let mut out = Vec::new();
    if !run.unread.is_empty() {
        let parts: Vec<String> = run.unread.iter().map(|u| u.to_string()).collect();
        out.push(format!(
            "The Revit file was not read whole, elements may be missing: {}",
            parts.join("; ")
        ));
    }
    if let Some(stops) = run.diagnostics.work_budget_stops() {
        let readers: Vec<&str> = stops.keys().map(String::as_str).collect();
        out.push(format!(
            "The Revit reader stopped at its work limit, elements or details may be missing: {}",
            readers.join(", ")
        ));
    }
    for note in &run.notes {
        match note {
            ExportNote::SavedMeshes { candidates, replaced, .. } if replaced < candidates => out.push(format!(
                "{} Revit elements are shown as their bounding box (their exact geometry could not be read). For exact geometry send the model from Revit with the ManageBIM add-in.",
                candidates - replaced
            )),
            ExportNote::SavedMeshesSkipped { error, .. } => out.push(format!(
                "The exact geometry saved by Revit could not be read ({error}): doors, windows, furniture and equipment are shown as their bounding box. For exact geometry send the model from Revit with the ManageBIM add-in."
            )),
            _ => {}
        }
    }
    out
}
