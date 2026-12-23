//! The layer dialog of a DWG / DXF: what is ticked is what gets loaded, and a partial import never becomes the cache.
use bimrust::app::App;

fn wait(a: &mut App) {
    let t0 = std::time::Instant::now();
    while !a.loads.is_empty() && t0.elapsed().as_secs() < 60 {
        a.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    a.poll_jobs();
}

/// the layers of the elements of model `i`
fn layers_of(a: &App, i: usize) -> std::collections::BTreeSet<String> {
    let m = a.models[i].as_ref().expect("the drawing loaded");
    m.elements
        .iter()
        .flat_map(|e| e.props.iter())
        .filter(|p| &*p.name == "Layer")
        .map(|p| p.value.to_string())
        .collect()
}

#[test]
fn the_ticked_layers_are_imported() {
    let dir = std::env::temp_dir().join(format!("mb_layers_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("local")).unwrap();
    std::env::set_var("APPDATA", &dir);
    std::env::set_var("LOCALAPPDATA", dir.join("local"));
    let file = dir.join("test.dxf");
    std::fs::copy("tests/fixtures/fmt/test.dxf", &file).unwrap();
    let path = file.to_string_lossy().to_string();
    let cache = std::path::PathBuf::from(bimrust::bimc::cache_path(&path));

    let mut a = App::new(vec![]);
    // Cancel: nothing is loaded, and the next open asks again
    a.open_path(&path, false);
    assert!(a.show_drawing_layer_dialog && a.loads.is_empty());
    a.cancel_drawing_layers();
    assert!(!a.show_drawing_layer_dialog && a.loads.is_empty());

    // every layer is ticked at first; one of them is unticked
    a.open_path(&path, false);
    let all = a.pending_drawing_available_layers.clone();
    assert!(
        all.iter().any(|l| l == "A-WALL") && all.iter().any(|l| l == "M-DUCT"),
        "{all:?}"
    );
    assert_eq!(a.pending_drawing_selected.len(), all.len());
    a.pending_drawing_selected.remove("M-DUCT");
    a.import_drawing_layers();
    assert!(!a.show_drawing_layer_dialog);
    wait(&mut a);
    let part = layers_of(&a, 0);
    assert!(
        part.contains("A-WALL") && !part.contains("M-DUCT"),
        "{part:?}"
    );
    assert!(
        !cache.exists(),
        "a part of the drawing must not be written as its cache"
    );

    // Open again with every layer: the whole drawing, instead of the first one, with its cache
    a.open_path(&path, false);
    a.import_drawing_layers();
    wait(&mut a);
    assert_eq!(a.loaded_models().count(), 1, "Open replaces the open model");
    let whole = layers_of(&a, 0);
    assert!(
        whole.contains("A-WALL") && whole.contains("M-DUCT"),
        "{whole:?}"
    );
    assert!(cache.exists());

    // the cache of the whole drawing does not hide the choice
    a.open_path(&path, true);
    a.pending_drawing_selected.remove("A-WALL");
    a.import_drawing_layers();
    wait(&mut a);
    assert_eq!(a.loaded_models().count(), 2, "Append keeps the open model");
    let part = layers_of(&a, 1);
    assert!(
        part.contains("M-DUCT") && !part.contains("A-WALL"),
        "{part:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
