//! Revit (`.rvt`) import through the pure-Rust [`rvt`] crate.
//!
//! The crate reads the Revit project file directly (no Revit installation) and exports the model as IFC / glTF.
//! We take the glTF (GLB) export and load it with the normal glTF reader, so the elements, colours and properties
//! arrive in ManageBIM like any other model. When the file cannot be read (a damaged file, a format the crate does
//! not know yet) the caller falls back to the installed Navisworks, exactly as before.

use crate::model::RawModel;

/// Opens a `.rvt` file with the built-in reader. `path` stays the model path (the name, the folder of textures).
pub fn load_rvt(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.02, "Reading the Revit file");
    let mut rf = rvt::RevitFile::open(path)
        .map_err(|e| format!("the built-in Revit reader cannot open the file: {e}"))?;
    progress(0.12, "Reading the Revit model");
    let exported = rvt::ifc::RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .map_err(|e| format!("the built-in Revit reader cannot export the model: {e}"))?;
    progress(0.40, "Building the Revit geometry");
    // IFC keeps the element types, names, levels and properties; glTF is the fallback (geometry and colours only)
    let step = rvt::ifc::write_step(&exported.model);
    let bytes: Vec<u8> = step.into();
    let mut m = match crate::ifc::load_ifc_bytes(bytes, progress) {
        Ok(m) if !m.elements.is_empty() => m,
        _ => {
            progress(0.55, "Building the Revit geometry (glTF)");
            let glb = rvt::ifc::gltf::model_to_glb(&exported.model);
            crate::gltf_load::load_gltf_bytes(&glb, path, progress, None)?
        }
    };
    if m.elements.is_empty() {
        m.warnings.push("The built-in Revit reader found no building elements in this file (it may be a family, or a project version the reader does not know yet).".into());
    } else {
        m.info.push((
            "Imported with".into(),
            "the built-in Revit reader (rvt)".into(),
        ));
    }
    Ok(m)
}
