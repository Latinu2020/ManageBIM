//! OpenCascade in a worker process (src/occt_worker.rs): the same models as in the process, the properties intact,
//! and a reader that crashes, hangs, prints noise or is cancelled does not take ManageBIM with it.
//! The worker is the real ManageBIM.exe (`--occt-worker`). The tests are skipped when ManageBIM was built without
//! OpenCascade. They run one at a time: the environment (the fault to inject, the program to start) is shared.
use acadrust::entities::acis::primitives;
use acadrust::entities::solid3d::{AcisData, Solid3D};
use acadrust::tables::Layer;
use acadrust::types::Color;
use acadrust::{CadDocument, DwgWriter, DxfVersion, EntityType};
use bimrust::model::{RawElement, RawModel};
use bimrust::*;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

/// Runs `f` with the worker program set, optionally with a fault injected into the workers, then cleans up.
/// None when OpenCascade is not built.
fn with_worker<R>(fault: Option<&str>, timeout: Option<&str>, f: impl FnOnce() -> R) -> Option<R> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if !occt::BUILT_WITH_OCCT {
        eprintln!("OpenCascade not built - skipped");
        return None;
    }
    assert!(occt::available(), "OCCT built but not loadable: {:?}", occt::status());
    std::env::set_var("MANAGEBIM_WORKER_EXE", env!("CARGO_BIN_EXE_ManageBIM"));
    match fault {
        Some(v) => std::env::set_var("MANAGEBIM_OCCT_WORKER_FAULT", v),
        None => std::env::remove_var("MANAGEBIM_OCCT_WORKER_FAULT"),
    }
    match timeout {
        Some(v) => std::env::set_var("MANAGEBIM_OCCT_TIMEOUT_SECS", v),
        None => std::env::remove_var("MANAGEBIM_OCCT_TIMEOUT_SECS"),
    }
    let r = f();
    for k in ["MANAGEBIM_WORKER_EXE", "MANAGEBIM_OCCT_WORKER_FAULT", "MANAGEBIM_OCCT_TIMEOUT_SECS"] {
        std::env::remove_var(k);
    }
    occt_worker::close_pool();
    Some(r)
}

fn kind_of(f: &str) -> occt::CadKind {
    occt::CadKind::from_ext(&formats::ext_of(f)).unwrap()
}

fn fixture(f: &str) -> String {
    format!("tests/fixtures/cad/{f}")
}

/// how many worker processes of ManageBIM.exe are running (Windows)
fn workers_running() -> usize {
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "@(Get-CimInstance Win32_Process -Filter \"Name='ManageBIM.exe'\" | Where-Object { $_.CommandLine -like '*--occt-worker*' }).Count"])
        .output()
        .expect("powershell");
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(0)
}

/// the error of a result that must be one (RawModel has no Debug)
fn err_of(r: Result<RawModel, String>, what: &str) -> String {
    match r {
        Err(e) => e,
        Ok(m) => panic!("{what}: a model with {} elements instead of an error", m.elements.len()),
    }
}

/// Two models are the same: every field of every element (the triangles to the last bit), the info and the warnings
/// (the load time differs).
fn assert_same(a: &RawModel, b: &RawModel, what: &str) {
    assert_eq!(a.elements.len(), b.elements.len(), "{what}: number of elements");
    for (i, (x, y)) in a.elements.iter().zip(&b.elements).enumerate() {
        let w = format!("{what}: element {i} ({})", x.name);
        assert_eq!((&x.name, &x.ifc_type, &x.guid, &x.storey, x.default_hidden), (&y.name, &y.ifc_type, &y.guid, &y.storey, y.default_hidden), "{w}");
        assert_eq!(x.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>(), y.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>(), "{w}: properties");
        assert_eq!(x.tris, y.tris, "{w}: triangles");
        assert_eq!(x.colors, y.colors, "{w}: colours");
    }
    let info = |m: &RawModel| m.info.iter().filter(|(k, _)| k != "Load time").cloned().collect::<Vec<_>>();
    assert_eq!(info(a), info(b), "{what}: info");
    assert_eq!(a.warnings, b.warnings, "{what}: warnings");
}

fn prop<'a>(e: &'a RawElement, n: &str) -> &'a str {
    e.props.iter().find(|p| &*p.name == n).map(|p| p.value.as_str()).unwrap_or("")
}

#[test]
fn the_worker_gives_the_same_model_as_the_process() {
    for f in ["asm.step", "asm_m.step", "asm.igs", "parts.brep"] {
        let p = fixture(f);
        let local = with_worker(None, None, || occt::load_inprocess(&p, kind_of(f), Default::default(), &|_, _| {}).unwrap());
        let Some(local) = local else { return };
        let remote = with_worker(None, None, || occt::load(&p, kind_of(f), Default::default(), &|_, _| {}).unwrap()).unwrap();
        assert!(!remote.elements.is_empty(), "{f}");
        assert_same(&local, &remote, f);
    }
}

#[test]
fn the_properties_of_the_parts_come_through_the_worker() {
    let p = fixture("asm.step");
    let Some(m) = with_worker(None, None, || occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {}).unwrap()) else { return };
    assert!(m.info.iter().any(|(k, v)| k == "Converted from" && v.contains("STEP")), "{:?}", m.info);
    assert!(m.info.iter().any(|(k, _)| k == "Parts") && m.info.iter().any(|(k, _)| k == "Triangles"));
    for e in &m.elements {
        let w = &e.name;
        // what the reader says about every part
        for n in ["Assembly path", "Shape type", "Solids", "Faces", "Source format", "XCAF id"] {
            assert!(e.props.iter().any(|p| &*p.name == n && &*p.group == "CAD" && !p.value.is_empty()), "{w}: property {n} missing: {:?}", e.props);
        }
        assert_eq!(e.ifc_type, "Part", "{w}");
        assert!(e.guid.starts_with("STEP:"), "{w}: stable id {:?}", e.guid);
        assert!(!e.storey.is_empty(), "{w}: the parent assembly is the level");
        assert!(prop(e, "Assembly path").contains(&e.name) || prop(e, "Assembly path").contains(&e.storey), "{w}: the path {:?}", prop(e, "Assembly path"));
        assert!(prop(e, "Faces").parse::<usize>().unwrap() >= 1 && prop(e, "Solids").parse::<usize>().unwrap() >= 1, "{w}");
        assert_eq!(prop(e, "Source format"), "STEP");
        assert_eq!(e.tris.len(), e.colors.len(), "{w}: a colour for every triangle");
        assert!(e.tris.iter().flatten().all(|p| p.is_finite()), "{w}");
    }
    // the ids are unique (Refresh and Compare match the parts between versions by them)
    let mut ids: Vec<&String> = m.elements.iter().map(|e| &e.guid).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), m.elements.len());
    // the IGES and BREP files keep their own kind
    let g = with_worker(None, None, || occt::load(&fixture("asm.igs"), occt::CadKind::Iges, Default::default(), &|_, _| {}).unwrap()).unwrap();
    assert!(g.elements.iter().all(|e| prop(e, "Source format") == "IGES" && e.guid.starts_with("IGES:")));
}

#[test]
fn the_progress_of_the_worker_reaches_the_caller() {
    let p = fixture("asm.step");
    let Some(seen) = with_worker(None, None, || {
        let seen = Mutex::new(Vec::<(f32, String)>::new());
        occt::load(&p, occt::CadKind::Step, Default::default(), &|f, s| seen.lock().unwrap().push((f, s.to_string()))).unwrap();
        seen.into_inner().unwrap()
    }) else {
        return;
    };
    assert!(!seen.is_empty(), "no progress");
    assert!(seen.iter().all(|(f, _)| (0.0..=1.0).contains(f)), "{seen:?}");
    assert!(seen.windows(2).all(|w| w[1].0 >= w[0].0 - 1e-6), "the progress goes forward: {seen:?}");
    assert_eq!(seen.last().unwrap().0, 1.0);
}

#[test]
fn a_reader_that_crashes_does_not_take_the_program_down() {
    let p = fixture("asm.step");
    let Some(r) = with_worker(Some("crash"), None, || occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {})) else { return };
    let e = err_of(r, "a crashed reader");
    assert!(e.contains("OpenCascade stopped") && e.contains("not affected"), "{e}");
    // the next file reads normally (the worker that crashed is gone)
    let ok = with_worker(None, None, || occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {})).unwrap();
    assert!(ok.is_ok(), "the next file after a crash: {:?}", ok.err());
}

#[test]
fn a_reader_that_hangs_is_stopped_after_the_time_limit() {
    let p = fixture("asm.step");
    let Some((r, secs, before, after)) = with_worker(Some("hang"), Some("2"), || {
        // (counted while no other test runs: they wait for the lock)
        let before = workers_running();
        let t = std::time::Instant::now();
        let r = occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {});
        let secs = t.elapsed().as_secs_f32();
        std::thread::sleep(std::time::Duration::from_millis(500));
        (r, secs, before, workers_running())
    }) else {
        return;
    };
    let e = err_of(r, "a stuck reader");
    assert!(e.contains("did not answer") && e.contains("stopped"), "{e}");
    assert!((1.5..15.0).contains(&secs), "stopped after {secs} s");
    assert_eq!(after, before, "the stuck worker is still running");
}

#[test]
fn noise_on_the_output_of_the_worker_does_no_harm() {
    let p = fixture("asm.step");
    let Some(local) = with_worker(None, None, || occt::load_inprocess(&p, occt::CadKind::Step, Default::default(), &|_, _| {}).unwrap()) else { return };
    let noisy = with_worker(Some("garbage"), None, || occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {}).unwrap()).unwrap();
    assert_same(&local, &noisy, "with noise on the output");
}

#[test]
fn an_answer_that_is_cut_short_is_an_error() {
    let p = fixture("asm.step");
    let Some(r) = with_worker(Some("cut"), None, || occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| {})) else { return };
    assert!(r.is_err(), "a cut answer must be an error");
}

#[test]
fn cancelling_a_load_ends_the_worker() {
    let p = fixture("asm.step");
    let Some((unwound, before, after)) = with_worker(None, None, || {
        let before = workers_running();
        // the application cancels by unwinding from the progress callback (project.rs)
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = occt::load(&p, occt::CadKind::Step, Default::default(), &|_, _| std::panic::resume_unwind(Box::new("cancelled by the user")));
        }))
        .is_err();
        std::thread::sleep(std::time::Duration::from_millis(500));
        (unwound, before, workers_running())
    }) else {
        return;
    };
    assert!(unwound, "the cancel did not unwind");
    assert_eq!(after, before, "the worker of a cancelled load is still running");
}

#[test]
fn damaged_files_are_errors_through_the_worker() {
    let dir = std::env::temp_dir().join(format!("mb_occt_worker_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty.step", vec![]),
        ("noise.step", (0..4000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect()),
        ("cut.step", std::fs::read(fixture("asm.step")).unwrap()[..400].to_vec()),
        ("noise.igs", b"not an iges file\nat all\n".to_vec()),
        ("noise.brep", b"DBRep_DrawableShape\nCASCADE Topology V1\n garbage".to_vec()),
    ];
    for (name, bytes) in cases {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        let Some(r) = with_worker(None, None, || occt::load(&p.to_string_lossy(), kind_of(name), Default::default(), &|_, _| {})) else { return };
        assert!(r.is_err(), "{name} should be an error, not a model");
    }
    // a file that does not exist
    let r = with_worker(None, None, || occt::load("tests/fixtures/cad/nothing.step", occt::CadKind::Step, Default::default(), &|_, _| {})).unwrap();
    assert!(r.is_err());
}

#[test]
fn a_path_with_accents_and_spaces_reaches_the_worker() {
    let dir = std::env::temp_dir().join(format!("mb occt ăâîșț {}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("Clădire țeavă.step");
    std::fs::copy(fixture("asm.step"), &p).unwrap();
    let Some(r) = with_worker(None, None, || occt::load(&p.to_string_lossy(), occt::CadKind::Step, Default::default(), &|_, _| {})) else { return };
    let m = r.expect("a Unicode path");
    assert!(!m.elements.is_empty());
    assert!(m.warnings.iter().all(|w| !w.contains("could not")), "{:?}", m.warnings);
}

#[test]
fn freecad_files_go_through_the_worker_too() {
    let p = fixture("PartDesignExample.FCStd");
    let Some(local) = with_worker(None, None, || {
        std::env::set_var("MANAGEBIM_OCCT_INPROCESS", "1");
        let r = load_any(&p, &|_, _| {}, None).unwrap();
        std::env::remove_var("MANAGEBIM_OCCT_INPROCESS");
        r
    }) else {
        return;
    };
    let remote = with_worker(None, None, || load_any(&p, &|_, _| {}, None).unwrap()).unwrap();
    assert_same(&local, &remote, "FCStd");
}

// ------------------------------------------------------------------ the solids of a DWG, in the pool

/// A drawing with `n` solids (boxes and cylinders on two layers).
fn drawing(n: usize) -> std::path::PathBuf {
    let mut doc = CadDocument::with_version(DxfVersion::AC1018);
    doc.header.insertion_units = 4; // mm
    for layer in ["Steel", "Pipes"] {
        doc.layers.add(Layer::new(layer)).unwrap();
    }
    for i in 0..n {
        let (sat, layer, color) = if i % 2 == 0 { (primitives::build_box([i as f64 * 150.0, 0.0, 0.0], 100.0, 50.0, 20.0 + i as f64), "Steel", 1) } else { (primitives::build_cylinder([i as f64 * 150.0, 0.0, 0.0], 10.0 + i as f64, 40.0), "Pipes", 5) };
        let mut s = Solid3D::new();
        s.acis_data = AcisData::from_sat(&sat.to_sat_string());
        s.common.layer = layer.to_string();
        s.common.color = Color::from_index(color);
        doc.add_entity(EntityType::Solid3D(s)).unwrap();
    }
    let dir = std::env::temp_dir().join(format!("mb_occt_worker_dwg_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(format!("solids_{n}.dwg"));
    std::fs::write(&p, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    p
}

fn sorted(m: &RawModel) -> Vec<&RawElement> {
    let mut v: Vec<&RawElement> = m.elements.iter().collect();
    v.sort_by(|a, b| (&a.name, &a.guid, a.tris.len()).cmp(&(&b.name, &b.guid, b.tris.len())));
    v
}

#[test]
fn the_solids_of_a_dwg_are_the_same_through_the_pool_and_keep_their_properties() {
    let p = drawing(14);
    let s = p.to_string_lossy().to_string();
    let Some(local) = with_worker(None, None, || {
        std::env::set_var("MANAGEBIM_OCCT_INPROCESS", "1");
        let r = formats::convert_dwg_native(&s, &|_, _| {}, None).unwrap();
        std::env::remove_var("MANAGEBIM_OCCT_INPROCESS");
        r
    }) else {
        return;
    };
    let (remote, before, after) = with_worker(None, None, || {
        let before = workers_running();
        let r = formats::convert_dwg_native(&s, &|_, _| {}, None).unwrap();
        // the pool is closed when the drawing is done
        std::thread::sleep(std::time::Duration::from_millis(500));
        (r, before, workers_running())
    })
    .unwrap();
    assert_eq!(local.elements.len(), 14);
    assert_eq!(remote.elements.len(), 14);
    // the same solids, with the same properties and the same triangles (the order of the pool may differ)
    for (x, y) in sorted(&local).into_iter().zip(sorted(&remote)) {
        assert_eq!((&x.name, &x.ifc_type, &x.guid, &x.storey), (&y.name, &y.ifc_type, &y.guid, &y.storey));
        assert_eq!(x.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>(), y.props.iter().map(|p| (&p.group, &p.name, &p.value)).collect::<Vec<_>>(), "{}", x.name);
        assert_eq!(x.tris, y.tris, "{}: triangles", x.name);
        assert_eq!(x.colors, y.colors, "{}: colours", x.name);
    }
    // what a solid of a drawing says about itself
    for e in &remote.elements {
        assert_eq!(e.ifc_type, "3D Solid");
        assert!(e.storey == "Steel" || e.storey == "Pipes", "layer: {:?}", e.storey);
        assert!(!e.guid.is_empty() && prop(e, "Faces").parse::<usize>().unwrap() >= 3, "{}: {:?}", e.name, e.props);
        assert_eq!(e.tris.len(), e.colors.len());
    }
    assert!(remote.info.iter().any(|(k, v)| k == "ACIS solids" && v.starts_with("14 of 14")), "{:?}", remote.info);
    assert_eq!(after, before, "workers left over after the drawing");
}

#[test]
fn a_worker_that_crashes_on_a_solid_costs_that_solid_only() {
    let p = drawing(16);
    let s = p.to_string_lossy().to_string();
    // every worker crashes on its 2nd request: some solids are lost, the others are meshed, the drawing opens
    let Some(m) = with_worker(Some("crash_nth:2"), None, || formats::convert_dwg_native(&s, &|_, _| {}, None).unwrap()) else { return };
    let ok = m.elements.iter().filter(|e| e.ifc_type == "3D Solid").count();
    assert!((1..16).contains(&ok), "{ok} of 16 solids: some lost, some kept");
    let failed = m.info.iter().chain(&m.warnings.iter().map(|w| ("warning".to_string(), w.clone())).collect::<Vec<_>>()).any(|(_, v)| v.contains("OpenCascade stopped"));
    assert!(failed, "the lost solids are reported: info {:?} warnings {:?}", m.info, m.warnings);
    // and the next drawing is fine
    let again = with_worker(None, None, || formats::convert_dwg_native(&s, &|_, _| {}, None).unwrap()).unwrap();
    assert_eq!(again.elements.iter().filter(|e| e.ifc_type == "3D Solid").count(), 16);
}

// ------------------------------------------------------------------ one worker for several files; a parent that dies

#[test]
fn one_session_reads_several_files_with_the_same_worker() {
    let p = fixture("asm.step");
    // the fault crashes a worker on its 2nd request: only a reused worker ever gets one
    let Some((first, second, third)) = with_worker(Some("crash_nth:2"), None, || {
        let mut s = occt_worker::Session::default();
        let mut go = || s.load(&p, occt::CadKind::Step, Default::default(), &|_, _| {});
        (go(), go(), go())
    }) else {
        return;
    };
    assert!(first.is_ok(), "the first file");
    assert!(second.is_err(), "the second one reached the same worker");
    assert!(third.is_ok(), "a new worker after the crash");
}

/// Not a test of its own: the "application" that `the_worker_dies_with_its_parent` kills.
#[test]
#[ignore = "helper process of the_worker_dies_with_its_parent"]
fn parent_with_a_busy_worker() {
    if std::env::var_os("MB_PARENT_HELPER").is_some() {
        let _ = occt::load(&fixture("asm.step"), occt::CadKind::Step, Default::default(), &|_, _| {});
    }
}

#[test]
fn the_worker_dies_with_its_parent() {
    if !cfg!(windows) {
        return;
    }
    let Some((before, during, after)) = with_worker(Some("hang"), None, || {
        let before = workers_running();
        let mut parent = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "parent_with_a_busy_worker", "--ignored"])
            .env("MB_PARENT_HELPER", "1")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let t0 = std::time::Instant::now();
        let mut during = before;
        while during <= before && t0.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            during = workers_running();
        }
        // as from Task Manager: nothing in the parent gets to clean up
        parent.kill().unwrap();
        parent.wait().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1000));
        (before, during, workers_running())
    }) else {
        return;
    };
    assert!(during > before, "the helper did not start a worker");
    assert_eq!(after, before, "the worker outlived the process that started it");
}
