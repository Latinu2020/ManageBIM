//! Visual regression test of the interface: starts ManageBIM with a temporary profile, lets it save a picture of its
//! own window (`MANAGEBIM_SCREENSHOT`) for a few screens and compares each with the reference image in
//! `tests/ui_reference/`. A menu or an icon that breaks after an egui upgrade changes the picture and fails here.
//!
//!   cargo test --test ui_visual -- --ignored --nocapture
//!   MB_UI_UPDATE=1 cargo test --test ui_visual -- --ignored --nocapture   (writes the reference images)
//!
//! The pictures that differ are written to `target/ui-visual/` (`<name>.actual.png`, `<name>.diff.png`).
//! Ignored by default: it opens a window per screen and the reference images belong to one machine (fonts, display
//! scale), so it is run on demand, like `reference_models`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A pixel differs when a colour channel is off by more than this (anti-aliasing noise stays below it).
const CHANNEL_TOLERANCE: i32 = 24;
/// The test fails when more than this share of the pixels differ.
const MAX_DIFF_SHARE: f64 = 0.005;

/// (name, environment of the screen, settings: None = a fresh profile, Some(romanian) = first run done)
type Screen = (
    &'static str,
    &'static [(&'static str, &'static str)],
    Option<bool>,
);
const SCREENS: &[Screen] = &[
    ("welcome", &[], None),
    ("start", &[], Some(false)),
    // a model was opened before: its picture is on the start page (the whole way: capture, file, texture)
    (
        "start-recent-ro",
        &[("MB_UI_RECENT", "demo_arhitectura.ifc")],
        Some(true),
    ),
    (
        "settings",
        &[("MANAGEBIM_TEST_OPEN_SETTINGS", "1")],
        Some(false),
    ),
    (
        "settings-ro",
        &[("MANAGEBIM_TEST_OPEN_SETTINGS", "1")],
        Some(true),
    ),
    (
        "ribbon-coordination",
        &[("MANAGEBIM_TEST_TAB", "7")],
        Some(false),
    ),
    (
        "dashboard",
        &[("MANAGEBIM_TEST_OPEN", "dashboard")],
        Some(false),
    ),
    (
        "clash-map",
        &[("MANAGEBIM_TEST_OPEN", "clashmap")],
        Some(false),
    ),
    ("review", &[("MANAGEBIM_TEST_OPEN", "review")], Some(false)),
    // a model open: the docked panels, the ribbon and the 3D view side by side (MB_UI_MODEL = a file of tests/fixtures)
    (
        "model",
        &[("MB_UI_MODEL", "demo_arhitectura.ifc")],
        Some(false),
    ),
];

fn reference_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("ui_reference")
}

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("ui-visual")
}

/// Starts the application for one screen and returns the PNG it saved (None: no window / no picture).
fn take(name: &str, env: &[(&str, &str)], settings: Option<bool>) -> Option<PathBuf> {
    // settings and caches in a temporary folder: the real ones are never read or written
    let dir = std::env::temp_dir().join(format!("mb_ui_visual_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("local")).ok()?;
    if let Some(romanian) = settings {
        // the whole settings (a partial file is rejected and the defaults, with the welcome dialog, are used)
        let st = bimrust::theme::Settings {
            first_run: false,
            romanian,
            ..Default::default()
        };
        std::fs::create_dir_all(dir.join("ManageBIM")).ok()?;
        std::fs::write(
            dir.join("ManageBIM").join("settings.json"),
            serde_json::to_string(&st).ok()?,
        )
        .ok()?;
    }
    let png = dir.join("shot.png");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ManageBIM"));
    cmd.env("APPDATA", &dir)
        .env("LOCALAPPDATA", dir.join("local"))
        .env("MANAGEBIM_SCREENSHOT", &png)
        .env("MANAGEBIM_SCREENSHOT_SECS", "3");
    for (k, v) in env {
        if *k == "MB_UI_MODEL" || *k == "MB_UI_RECENT" {
            // a copy in the temporary folder: no cache is written next to the fixture
            let copy = dir.join(v);
            std::fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests")
                    .join("fixtures")
                    .join(v),
                &copy,
            )
            .ok()?;
            if *k == "MB_UI_RECENT" {
                // a first run opens the model; the second one, below, starts empty with the same profile
                let mut first = Command::new(env!("CARGO_BIN_EXE_ManageBIM"));
                first
                    .arg(copy)
                    .env("APPDATA", &dir)
                    .env("LOCALAPPDATA", dir.join("local"))
                    .env("MANAGEBIM_SCREENSHOT", dir.join("first.png"))
                    .env("MANAGEBIM_SCREENSHOT_SECS", "3");
                first.status().ok()?;
                let thumbs = dir.join("local").join("ManageBIM").join("thumbs");
                assert_eq!(
                    std::fs::read_dir(&thumbs).map_or(0, |d| d.count()),
                    1,
                    "one picture for the opened model"
                );
            } else {
                cmd.arg(copy);
            }
        } else {
            cmd.env(k, v);
        }
    }
    let mut app = cmd.spawn().ok()?;
    let start = std::time::Instant::now();
    while app.try_wait().ok()?.is_none() {
        if start.elapsed().as_secs() > 60 {
            let _ = app.kill();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    png.exists().then_some(png)
}

/// (width, height, RGBA bytes) of a PNG written by the screenshot hook.
fn read_png(p: &Path) -> (u32, u32, Vec<u8>) {
    let mut r = png::Decoder::new(std::fs::File::open(p).expect("open png"))
        .read_info()
        .expect("png header");
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).expect("png data");
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

fn write_png(p: &Path, w: u32, h: u32, rgba: &[u8]) {
    let mut enc = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(p).expect("create png")),
        w,
        h,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(rgba)
        .expect("png data");
}

/// Share of the pixels that differ and the picture of them (red on a dimmed copy of the new picture).
fn compare(a: &[u8], b: &[u8]) -> (f64, Vec<u8>) {
    let mut diff = Vec::with_capacity(b.len());
    let mut bad = 0usize;
    for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let off = (0..3).any(|i| (pa[i] as i32 - pb[i] as i32).abs() > CHANNEL_TOLERANCE);
        if off {
            bad += 1;
            diff.extend_from_slice(&[255, 0, 0, 255]);
        } else {
            diff.extend_from_slice(&[pb[0] / 3, pb[1] / 3, pb[2] / 3, 255]);
        }
    }
    (bad as f64 / (b.len() / 4).max(1) as f64, diff)
}

#[test]
#[ignore = "opens a window per screen and the references belong to one machine: run on demand (see the file header)"]
fn ui_screens_match_the_references() {
    let update = std::env::var_os("MB_UI_UPDATE").is_some();
    let (refs, out) = (reference_dir(), out_dir());
    std::fs::create_dir_all(&refs).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let mut failures = Vec::new();
    for &(name, env, settings) in SCREENS {
        // one retry: the window sometimes ends without a picture right after the previous one closed
        let Some(shot) = take(name, env, settings).or_else(|| take(name, env, settings)) else {
            failures.push(format!("{name}: no picture (no window?)"));
            continue;
        };
        let reference = refs.join(format!("{name}.png"));
        if update || !reference.exists() {
            std::fs::copy(&shot, &reference).unwrap();
            println!("{name}: reference written");
            continue;
        }
        let (w, h, new) = read_png(&shot);
        let (rw, rh, old) = read_png(&reference);
        if (w, h) != (rw, rh) {
            failures.push(format!("{name}: size {w}x{h}, the reference is {rw}x{rh}"));
            continue;
        }
        let (share, diff) = compare(&old, &new);
        println!("{name}: {:.3} % of the pixels differ", share * 100.0);
        if share > MAX_DIFF_SHARE {
            write_png(&out.join(format!("{name}.actual.png")), w, h, &new);
            write_png(&out.join(format!("{name}.diff.png")), w, h, &diff);
            failures.push(format!(
                "{name}: {:.2} % differ (see target/ui-visual/{name}.diff.png)",
                share * 100.0
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "the interface changed:\n{}",
        failures.join("\n")
    );
}
