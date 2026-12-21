//! The self tests started from the command line (screenshot, benchmark) and the restart for the graphics mode.

use super::*;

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
        let shot = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            let (w, h) = (img.size[0] as u32, img.size[1] as u32);
            let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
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
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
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
