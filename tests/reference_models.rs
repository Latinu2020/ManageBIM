//! Reference models (manual, on demand): real models from small to very large, measured in a fresh process each:
//! elements, triangles, loading time and the peak memory. The counts must equal the baseline (an element lost or
//! added is a change in the readers); the time and the memory may grow by a margin, more than that is a regression.
//!
//!   cargo test --test reference_models -- --ignored --nocapture
//!   MB_REF_UPDATE=1 cargo test --test reference_models -- --ignored --nocapture   (writes the baseline)
//!   MB_REFERENCE_DIR=D:\models ...   (default: Documents\Sample); a model that is not there is skipped
//!
//! The models are not in the repository (size, licences): see tests/reference/README.md.
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

/// (name in the baseline, path under the reference folder; `repo:` = under the repository)
const MODELS: &[(&str, &str)] = &[
    (
        "block_a_arch",
        "repo:samples/Block_A_Architecture_Structure.ifc",
    ),
    ("building_architecture", "Building-Architecture.ifc"),
    ("infra_road", "Infra-Road.ifc"),
    (
        "snowdon_structural_rvt",
        "Snowdon Towers Sample Structural.rvt",
    ),
    ("nbu_arch", "NBU_MedicalClinic/NBU_MedicalClinic_Arch.ifc"),
    (
        "nbu_mep",
        "NBU_MedicalClinic/NBU_MedicalClinic_Eng-MEP-Optimized.ifc",
    ),
    ("fojab", "FOJAB_Landsarkivet.ifc"),
    ("enviro_dome_nwd", "enviro-dome.nwd"),
    (
        "trakai_rcs",
        "Trakai Castle drone mapping/Trakai Castle drone mapping_Project_Files/Recap/GridSkelet4RCP Support/GridSkelet4RCP.rcs",
    ),
    ("palac_moszna_laz", "pointclouds/Palac_Moszna.laz"),
    ("canford_e57", "Canford School E57 files/External_000.e57"),
];

/// 1.3 GB, minutes and ~9 GB of memory: only with MB_REF_HUGE=1
const HUGE: (&str, &str) = ("bcp_fm_nwd", "BCP-FM.nwd");

/// time may grow by this factor (plus a second), memory by this factor, before it counts as a regression
const TIME_MARGIN: f64 = 1.5;
const MEM_MARGIN: f64 = 1.25;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Measure {
    elements: usize,
    triangles: usize,
    #[serde(default)]
    points: usize,
    load_s: f64,
    peak_mb: f64,
    /// median frame time in the application, camera still / turning (0 = not measured)
    #[serde(default)]
    still_ms: f64,
    #[serde(default)]
    orbit_ms: f64,
}

/// Opens the model in ManageBIM (`MANAGEBIM_BENCH`, settings in a temporary folder) and returns the median frame
/// times (camera still, camera turning). None when the window could not run or did not finish in 10 minutes.
fn frame_times(path: &std::path::Path) -> Option<(f64, f64)> {
    let dir = std::env::temp_dir().join(format!("mb_ref_bench_{}", std::process::id()));
    let json = dir.join("bench.json");
    std::fs::create_dir_all(dir.join("local")).ok()?;
    let _ = std::fs::remove_file(&json);
    let mut app = Command::new(env!("CARGO_BIN_EXE_ManageBIM"))
        .arg(path)
        .env("MANAGEBIM_BENCH", &json)
        .env("APPDATA", &dir)
        .env("LOCALAPPDATA", dir.join("local"))
        .env("MANAGEBIM_TRI_BUDGET", "34.5")
        .env("MANAGEBIM_POINT_BUDGET", "40")
        .spawn()
        .ok()?;
    let start = Instant::now();
    while app.try_wait().ok()?.is_none() {
        if start.elapsed().as_secs() > 600 {
            let _ = app.kill();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json).ok()?).ok()?;
    let _ = std::fs::remove_dir_all(&dir);
    Some((v["still_ms"].as_f64()?, v["orbit_ms"].as_f64()?))
}

#[cfg(windows)]
fn peak_working_set_mb() -> f64 {
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set: usize,
        rest: [usize; 7],
    }
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(h: isize, c: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters {
        cb: std::mem::size_of::<Counters>() as u32,
        page_fault_count: 0,
        peak_working_set: 0,
        rest: [0; 7],
    };
    // SAFETY: `c` is a PROCESS_MEMORY_COUNTERS-sized buffer with `cb` set; the pseudo-handle of the current process is always valid.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    if ok == 0 {
        return 0.0;
    }
    c.peak_working_set as f64 / 1048576.0
}

#[cfg(not(windows))]
fn peak_working_set_mb() -> f64 {
    // VmHWM of /proc/self/status, in kB
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok())
        })
        .map(|kb| kb / 1024.0)
        .unwrap_or(0.0)
}

/// The child: loads one model (MB_REF_FILE) and prints its measure as one line `MEASURE {json}`.
#[test]
#[ignore = "run by reference_models"]
fn reference_one() {
    let Ok(path) = std::env::var("MB_REF_FILE") else {
        return;
    };
    let t = Instant::now();
    let quiet = |_: f32, _: &str| {};
    let lower = path.to_lowercase();
    let cloud = |r: Result<(bimrust::model::RawModel, bimrust::e57::RawCloud), String>| {
        r.map(|(raw, c)| (raw, c.col.len()))
    };
    let (raw, points) = if lower.ends_with(".rcs") {
        cloud(bimrust::rcs::read(&path, &quiet))
    } else if lower.ends_with(".e57") {
        cloud(bimrust::e57::read(&path, &quiet))
    } else if lower.ends_with(".las") || lower.ends_with(".laz") {
        cloud(bimrust::e57::read_las(&path, &quiet))
    } else {
        bimrust::load_any(&path, &quiet, None).map(|raw| (raw, 0))
    }
    .unwrap_or_else(|e| panic!("{path}: {e}"));
    let triangles: usize = raw.elements.iter().map(|e| e.tris.len()).sum();
    let m = bimrust::build_model(raw, &path, glam::DVec3::ZERO);
    let load_s = t.elapsed().as_secs_f64();
    let me = Measure {
        elements: m.elements.len(),
        triangles,
        points,
        load_s,
        peak_mb: peak_working_set_mb(),
        still_ms: 0.0,
        orbit_ms: 0.0,
    };
    println!("MEASURE {}", serde_json::to_string(&me).unwrap());
}

fn reference_dir() -> PathBuf {
    if let Ok(d) = std::env::var("MB_REFERENCE_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    PathBuf::from(home).join("Documents").join("Sample")
}

fn baseline_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("reference")
        .join("baseline.json")
}

#[test]
#[ignore = "heavy, needs the reference models: run on demand or at a release"]
fn reference_models() {
    let dir = reference_dir();
    let update = std::env::var("MB_REF_UPDATE").is_ok();
    let baseline: BTreeMap<String, Measure> = std::fs::read_to_string(baseline_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let exe = std::env::current_exe().unwrap();
    let mut now: BTreeMap<String, Measure> = baseline.clone();
    let mut problems: Vec<String> = Vec::new();
    println!(
        "{:<26} {:>9} {:>11} {:>10} {:>9} {:>9} {:>9} {:>9}   vs baseline",
        "model", "elements", "triangles", "points", "load s", "peak MB", "still ms", "orbit ms"
    );
    let huge = std::env::var("MB_REF_HUGE").is_ok().then_some(&HUGE);
    for (name, rel) in MODELS.iter().chain(huge) {
        let path = match rel.strip_prefix("repo:") {
            Some(r) => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r),
            None => dir.join(rel),
        };
        if !path.exists() {
            println!("{name:<26} skipped (not found: {})", path.display());
            continue;
        }
        let out = Command::new(&exe)
            .args(["reference_one", "--exact", "--ignored", "--nocapture"])
            .env("MB_REF_FILE", &path)
            // a fixed budget: the counts must not depend on the free memory of the moment
            .env("MANAGEBIM_TRI_BUDGET", "34.5")
            .env("MANAGEBIM_POINT_BUDGET", "40")
            .output()
            .expect("start the measuring process");
        let text = String::from_utf8_lossy(&out.stdout);
        let Some(mut m) = text
            .lines()
            .find_map(|l| l.strip_prefix("MEASURE "))
            .and_then(|j| serde_json::from_str::<Measure>(j).ok())
        else {
            problems.push(format!(
                "{name}: the model did not load\n{}",
                String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .take(6)
                    .collect::<Vec<_>>()
                    .join("\n")
            ));
            println!("{name:<26} FAILED to load");
            continue;
        };
        match frame_times(&path) {
            Some((still, orbit)) => (m.still_ms, m.orbit_ms) = (still, orbit),
            None => problems.push(format!("{name}: the frame times could not be measured")),
        }
        let mut note = String::from("new");
        if let Some(b) = baseline.get(*name) {
            note = format!(
                "time x{:.2}, memory x{:.2}",
                m.load_s / b.load_s.max(0.01),
                m.peak_mb / b.peak_mb.max(1.0)
            );
            if (m.elements, m.triangles, m.points) != (b.elements, b.triangles, b.points) {
                problems.push(format!(
                    "{name}: elements {} -> {}, triangles {} -> {}, points {} -> {}",
                    b.elements, m.elements, b.triangles, m.triangles, b.points, m.points
                ));
            }
            if m.load_s > b.load_s * TIME_MARGIN + 1.0 {
                problems.push(format!(
                    "{name}: loading {:.1} s -> {:.1} s",
                    b.load_s, m.load_s
                ));
            }
            // a frame may be 2 ms slower before it counts (timer and driver noise on small models)
            for (what, was, is) in [("camera still", b.still_ms, m.still_ms), ("camera turning", b.orbit_ms, m.orbit_ms)] {
                if was > 0.0 && is > was * TIME_MARGIN + 2.0 {
                    problems.push(format!("{name}: frame time, {what}: {was:.1} ms -> {is:.1} ms"));
                }
            }
            if m.peak_mb > b.peak_mb * MEM_MARGIN {
                problems.push(format!(
                    "{name}: peak memory {:.0} MB -> {:.0} MB",
                    b.peak_mb, m.peak_mb
                ));
            }
        }
        println!(
            "{name:<26} {:>9} {:>11} {:>10} {:>9.2} {:>9.0} {:>9.1} {:>9.1}   {note}",
            m.elements, m.triangles, m.points, m.load_s, m.peak_mb, m.still_ms, m.orbit_ms
        );
        now.insert((*name).to_string(), m);
    }
    if update {
        std::fs::create_dir_all(baseline_path().parent().unwrap()).unwrap();
        std::fs::write(
            baseline_path(),
            serde_json::to_string_pretty(&now).unwrap() + "\n",
        )
        .unwrap();
        println!("baseline written: {}", baseline_path().display());
        return;
    }
    assert!(
        problems.is_empty(),
        "regressions against the baseline:\n{}",
        problems.join("\n")
    );
}
