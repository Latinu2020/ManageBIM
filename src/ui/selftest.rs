//! The self tests started from the command line (screenshot, benchmark) and the restart for the graphics mode.

use super::*;

/// The last screenshot the window gave back: egui 0.38 returns it through a callback, no longer as an event.
static SHOT: std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>> = std::sync::Mutex::new(None);

/// Asks the window for a screenshot of itself; `take_screenshot` has it a frame or two later.
pub(super) fn ask_screenshot(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(|img| {
        if let Ok(mut s) = SHOT.lock() {
            *s = Some(img);
        }
    })));
}

/// The screenshot asked for with `ask_screenshot`, once it has arrived (taken: a second call gives `None`).
pub(super) fn take_screenshot() -> Option<std::sync::Arc<egui::ColorImage>> {
    SHOT.lock().ok().and_then(|mut s| s.take())
}

impl App {
    /// Tests: with MANAGEBIM_SCREENSHOT=<file.png> the window saves a picture of itself once it has been drawn
    /// for a few seconds (models loaded), then closes. Nothing happens without the variable.
    pub(super) fn self_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = std::env::var_os("MANAGEBIM_SCREENSHOT") else {
            return;
        };
        static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let start = *START.get_or_init(Instant::now);
        let shot = take_screenshot();
        if let Some(img) = shot {
            let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32);
            let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Ok(f) = std::fs::File::create(&path) {
                let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                if let Ok(mut wr) = enc.write_header() {
                    let _ = wr.write_image_data(&rgba);
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let wait = std::env::var("MANAGEBIM_SCREENSHOT_SECS")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(6.0);
        if start.elapsed().as_secs_f32() > wait
            && self.loads.is_empty()
            && !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            ask_screenshot(ctx);
        }
        ctx.request_repaint();
    }

    /// Tests: with MANAGEBIM_BENCH=<file.json>, once the models are loaded the 3D view is timed - frames with the
    /// camera still, then frames while it turns around the model (the simplification while moving included) - the
    /// median frame times go to the file as JSON and the window closes. Nothing happens without the variable.
    pub(super) fn self_bench(&mut self, ctx: &egui::Context) {
        let Some(path) = std::env::var_os("MANAGEBIM_BENCH") else {
            return;
        };
        const WARM: usize = 30;
        const STILL: usize = 60;
        const ORBIT: usize = 120;
        struct Bench {
            start: Instant,
            ready: Option<Instant>,
            last: Instant,
            times: Vec<f32>,
            /// the processor time of `draw_lists` in the same frames
            draw: Vec<f32>,
            /// the parts of `ui()` (see `App::prof`) and, last, the processor time of the renderer
            parts: Vec<[f32; 8]>,
            done: bool,
        }
        static B: std::sync::Mutex<Option<Bench>> = std::sync::Mutex::new(None);
        let mut guard = B.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let b = guard.get_or_insert_with(|| Bench {
            start: now,
            ready: None,
            last: now,
            times: Vec::new(),
            draw: Vec::new(),
            parts: Vec::new(),
            done: false,
        });
        if b.done {
            return;
        }
        ctx.request_repaint();
        let loaded = self.loads.is_empty() && self.loaded_models().next().is_some();
        let failed = b.start.elapsed().as_secs() > 600;
        if b.ready.is_none() {
            if loaded {
                b.ready = Some(now);
            } else if !failed {
                return;
            }
        }
        // two seconds for the uploads to the graphics card, then every frame is timed
        if !failed && b.ready.is_some_and(|r| r.elapsed().as_secs_f32() < 2.0) {
            b.last = now;
            return;
        }
        b.times.push((now - b.last).as_secs_f32() * 1000.0);
        b.draw.push(self.draw_ms);
        let mut part = [0.0f32; 8];
        part[..7].copy_from_slice(&self.prof);
        part[7] = crate::render::PAINT_US.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.0;
        b.parts.push(part);
        b.last = now;
        let n = b.times.len();
        if n > WARM + STILL && n <= WARM + STILL + ORBIT {
            // 3 degrees a frame: a full turn in 120 frames
            let pivot = self.cam.target();
            self.cam.orbit(pivot, 3f32.to_radians(), 0.0);
        }
        if n < WARM + STILL + ORBIT + 1 && !failed {
            return;
        }
        let median = |v: &[f32]| {
            let mut v = v.to_vec();
            v.sort_by(|a, b| a.total_cmp(b));
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        };
        let json = if failed {
            serde_json::json!({ "error": "the models did not load within 10 minutes" })
        } else {
            let orbit = &b.times[WARM + STILL + 1..];
            let mut sorted = orbit.to_vec();
            sorted.sort_by(|a, b| a.total_cmp(b));
            serde_json::json!({
                "still_ms": median(&b.times[WARM..WARM + STILL]),
                "orbit_ms": median(orbit),
                "orbit_p95_ms": sorted[sorted.len() * 95 / 100],
                "lod_px": self.lod_px,
                "draw_lists_still_ms": median(&b.draw[WARM..WARM + STILL]),
                "draw_lists_orbit_ms": median(&b.draw[WARM + STILL + 1..]),
                "elements": self.perf.elements,
                "elements_drawn": self.perf.elements_drawn,
                "triangles_drawn": self.perf.triangles_drawn,
                "ranges": self.perf.ranges,
                // ms per part of the frame, median: [ribbon, status bar, panels, viewport, navigation + ticks, windows, start, renderer]
                "parts_still": (0..8).map(|i| median(&b.parts[WARM..WARM + STILL].iter().map(|p| p[i]).collect::<Vec<_>>())).collect::<Vec<_>>(),
                "parts_orbit": (0..8).map(|i| median(&b.parts[WARM + STILL + 1..].iter().map(|p| p[i]).collect::<Vec<_>>())).collect::<Vec<_>>(),
            })
        };
        let _ = std::fs::write(&path, json.to_string());
        b.done = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Starts ManageBIM again with (or without) software rendering and closes this window. The project is
    /// saved first when it has a file; without one, the same models are opened again.
    pub(super) fn restart_for_graphics(&mut self, ctx: &egui::Context, software: bool) {
        let mut args: Vec<String> = Vec::new();
        if let Some(p) = self.bimd_path.clone().or(self.project_path.clone()) {
            // written to the end: the new window opens this file at once
            if !(self.save_before_leaving() && self.wait_bimd_publish()) {
                return;
            }
            args.push(p);
        } else {
            args.extend(
                self.loaded_models()
                    .map(|(_, m)| m.path.clone())
                    .filter(|p| std::path::Path::new(p).is_file()),
            );
        }
        let Ok(exe) = std::env::current_exe() else {
            return self.error("Cannot find ManageBIM.exe to restart it.");
        };
        match std::process::Command::new(exe)
            .args(&args)
            .env(crate::softgl::ENV, if software { "1" } else { "0" })
            .spawn()
        {
            Ok(_) => {
                self.exit_ok = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
            Err(e) => self.error(format!("Could not restart ManageBIM: {e}")),
        }
    }
}
