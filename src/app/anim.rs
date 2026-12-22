//! Section of `impl App` (see the parent file for the rest).
use super::*;

/// An image overlay: (title, coloured legend rows, visible).
pub type ImageOverlay = (String, Vec<([u8; 4], String)>, bool);

impl App {
    // ------------------------------------------------------------------ timeliner
    pub fn sim_range(&self) -> Option<(i32, i32)> {
        timeline::range(&self.tasks)
    }

    pub fn update_sim(&mut self, dt: f32) {
        if !self.sim_view() {
            self.sim.play = false;
            if !self.sim.cache.is_empty() {
                self.sim.cache.clear();
                self.sim.cache_day = i32::MIN;
                self.colors_dirty = true;
            }
            return;
        }
        let Some((s, e)) = self.sim_range() else { return };
        if self.sim.play {
            self.sim.day += dt * self.sim.speed;
            if self.sim.day >= e as f32 + 1.0 {
                self.sim.day = e as f32 + 1.0;
                self.sim.play = false;
            }
        }
        self.sim.day = self.sim.day.clamp(s as f32 - 1.0, e as f32 + 1.0);
        let d = self.sim.day.floor() as i32;
        if d != self.sim.cache_day {
            self.sim.cache = timeline::state_at(&self.tasks, d);
            self.sim.cache_day = d;
            self.colors_dirty = true;
        }
    }

    pub fn invalidate_sim(&mut self) {
        self.sim.cache_day = i32::MIN;
    }

    // ------------------------------------------------------------------ animation / render
    pub fn sim_sync(&mut self, anim: usize, t: f32) {
        let Some(a) = self.animations.get(anim) else { return };
        if a.sim_4d {
            if let Some((s, e)) = self.sim_range() {
                let dur = a.duration().max(1e-3);
                self.anim_sim_active = true;
                self.sim.day = s as f32 + (e - s + 1) as f32 * (t / dur).clamp(0.0, 1.0);
                return;
            }
        }
        if self.anim_sim_active {
            self.anim_sim_active = false;
            self.colors_dirty = true;
        }
    }

    pub fn goto_anim_time(&mut self, t: f32) {
        self.anim_time = t;
        if let Some(c) = self.animations.get(self.cur_anim).and_then(|a| a.sample(t)) {
            self.cam = c;
        }
        self.sim_sync(self.cur_anim, t);
        self.anim_objects(self.cur_anim, t);
    }

    /// The elements of an animated set.
    pub fn anim_set_items(&self, s: &crate::anim::AnimSet) -> Vec<ElemId> {
        if !s.items.is_empty() {
            return s.items.clone();
        }
        self.resolve_selector(&s.target)
    }

    /// Applies the state of the animated object sets at time t (color, transparency, visibility).
    pub fn anim_objects(&mut self, anim: usize, t: f32) {
        let mut map: HashMap<ElemId, ([u8; 4], bool)> = HashMap::new();
        if let Some(a) = self.animations.get(anim) {
            for s in a.sets.iter().filter(|s| s.enabled) {
                let Some(k) = s.sample(t) else { continue };
                for id in self.anim_set_items(s) {
                    let base = self.elem(id).map(|(m, e)| m.tri_color.get(e.tri_start as usize).copied().unwrap_or([200, 200, 200, 255])).unwrap_or([200, 200, 200, 255]);
                    let c = k.color.unwrap_or([base[0], base[1], base[2]]);
                    let alpha = ((1.0 - k.transparency.clamp(0.0, 1.0)) * base[3] as f32) as u8;
                    // fully transparent = hidden
                    map.insert(id, ([c[0], c[1], c[2], alpha], k.visible && alpha > 2));
                }
            }
        }
        if map != self.anim_obj {
            self.anim_obj = map;
            self.colors_dirty = true;
        }
    }

    /// Real-time preview in the viewport (and Record).
    pub fn anim_tick(&mut self, dt: f32) {
        // Record: a keyframe every 0.2 s when the camera has moved
        if let Some((start, keys)) = &mut self.anim_rec {
            let t = start.elapsed().as_secs_f32();
            let moved = keys.last().is_none_or(|k| {
                let (a, b) = (k.cam, self.cam);
                (a.eye() - b.eye()).length() > 1e-3 || (a.yaw - b.yaw).abs() > 1e-4 || (a.pitch - b.pitch).abs() > 1e-4 || (a.fov_deg - b.fov_deg).abs() > 1e-3
            });
            if keys.last().is_none_or(|k| t - k.t >= 0.2) && moved {
                keys.push(crate::anim::Keyframe { t, cam: self.cam });
            }
        }
        let Some(t) = self.anim_play else { return };
        let dur = self.animations.get(self.cur_anim).map(|a| a.duration()).unwrap_or(0.0);
        let mut t = t + dt * self.anim_dir;
        if t > dur || t < 0.0 {
            if self.anim_pp && dur > 0.0 {
                // ping-pong: reverse direction
                self.anim_dir = -self.anim_dir;
                t = t.clamp(0.0, dur);
            } else if self.anim_loop && dur > 0.0 {
                t = if self.anim_dir > 0.0 { 0.0 } else { dur };
            } else {
                self.anim_play = None;
                self.goto_anim_time(t.clamp(0.0, dur));
                return;
            }
        }
        self.anim_play = Some(t);
        self.goto_anim_time(t);
    }

    /// Playback forward (dir 1) or backward (dir -1) from the current time.
    pub fn play_anim(&mut self, dir: f32) {
        let dur = self.animations.get(self.cur_anim).map(|a| a.duration()).unwrap_or(0.0);
        if dur <= 0.0 {
            return;
        }
        self.anim_dir = dir;
        let mut t = self.anim_time;
        if dir > 0.0 && t >= dur - 1e-3 {
            t = 0.0;
        } else if dir < 0.0 && t <= 1e-3 {
            t = dur;
        }
        self.anim_play = Some(t);
    }

    /// Step to the next (dir 1) or previous (dir -1) keyframe.
    pub fn step_anim(&mut self, dir: i32) {
        let Some(a) = self.animations.get(self.cur_anim) else { return };
        let ts = a.key_times();
        let now = self.anim_time;
        let t = if dir > 0 { ts.iter().copied().find(|x| *x > now + 1e-3) } else { ts.iter().rev().copied().find(|x| *x < now - 1e-3) };
        if let Some(t) = t {
            self.anim_play = None;
            self.goto_anim_time(t);
        }
    }

    /// Record (Navisworks Animation > Record): starts / stops recording the navigation; when stopped
    /// it becomes a new animation.
    pub fn toggle_record(&mut self) {
        match self.anim_rec.take() {
            None => {
                self.stop_anim();
                self.anim_rec = Some((Instant::now(), vec![crate::anim::Keyframe { t: 0.0, cam: self.cam }]));
                self.toast("Recording: navigate in the 3D view (orbit, walk, zoom). Press Record again to stop.");
            }
            Some((start, mut keys)) => {
                let t = start.elapsed().as_secs_f32();
                if keys.last().is_none_or(|k| t - k.t > 0.05) {
                    keys.push(crate::anim::Keyframe { t, cam: self.cam });
                }
                if keys.len() < 2 || t < 0.3 {
                    return self.toast("Recording stopped - nothing recorded (move the camera while recording).");
                }
                let n = self.animations.iter().filter(|a| a.name.starts_with("Recording")).count() + 1;
                let mut a = crate::anim::Animation::new(format!("Recording {n}"));
                a.ease = false;
                a.kind = crate::anim::AnimKind::Recording;
                a.keys = keys;
                self.animations.push(a);
                self.cur_anim = self.animations.len() - 1;
                self.anim_time = 0.0;
                self.toast(format!("Recording saved: {:.1} s, {} keyframes.", t, self.animations[self.cur_anim].keys.len()));
            }
        }
    }

    /// Animation through all saved viewpoints, in order.
    pub fn anim_from_viewpoints(&mut self) {
        if self.viewpoints.is_empty() {
            return self.error("Save some viewpoints first (Viewpoint › Save View).");
        }
        let mut a = crate::anim::Animation::new(format!("Walkthrough {}", self.animations.len() + 1));
        a.kind = crate::anim::AnimKind::Viewpoints;
        for (i, v) in self.viewpoints.iter().enumerate() {
            a.keys.push(crate::anim::Keyframe { t: i as f32 * self.key_step, cam: v.cam });
        }
        if a.keys.len() == 1 {
            // a single viewpoint: the camera stays put for one step
            let k = a.keys[0];
            a.keys.push(crate::anim::Keyframe { t: self.key_step, cam: k.cam });
        }
        self.stop_anim();
        self.animations.push(a);
        self.cur_anim = self.animations.len() - 1;
        self.anim_time = 0.0;
    }

    /// 4D import: the construction sequence from TimeLiner as an animation (camera = the current view). Without
    /// a schedule, one is imported first (CSV, MS Project, Primavera P6).
    pub fn import_4d_animation(&mut self) {
        let Some((s, e)) = self.sim_range() else {
            self.anim_4d_pending = true;
            self.toast("Choose the construction schedule (CSV, MS Project XML or Primavera P6 XML) - the 4D animation is created from it.");
            return self.request_path(Purpose::ImportTasksCsv);
        };
        // ~1 s per site week, between 10 s and 60 s
        let weeks = ((e - s + 1).max(1) as f32) / 7.0;
        let dur = weeks.clamp(10.0, 60.0);
        let mut a = crate::anim::Animation::new(format!("4D sequence {}", self.animations.iter().filter(|a| a.kind == crate::anim::AnimKind::FourD).count() + 1));
        a.kind = crate::anim::AnimKind::FourD;
        a.sim_4d = true;
        a.ease = false;
        a.keys.push(crate::anim::Keyframe { t: 0.0, cam: self.cam });
        a.keys.push(crate::anim::Keyframe { t: dur, cam: self.cam });
        self.stop_anim();
        self.animations.push(a);
        self.cur_anim = self.animations.len() - 1;
        self.anim_time = 0.0;
        self.open_panel(crate::layout::Panel::Animation);
        self.toast(format!("4D animation created: {} tasks over {:.0} s, seen from the current view. Press ▶ to play it.", self.tasks.len(), dur));
    }

    pub fn stop_anim(&mut self) {
        self.anim_play = None;
        self.anim_dir = 1.0;
        if self.anim_sim_active {
            self.anim_sim_active = false;
            self.colors_dirty = true;
        }
        if !self.anim_obj.is_empty() {
            self.anim_obj.clear();
            self.colors_dirty = true;
        }
    }

    pub fn render_bg(&self) -> ([u8; 3], [u8; 3]) {
        let pal = crate::theme::palette(self.settings.theme);
        let c = |c: eframe::egui::Color32| [c.r(), c.g(), c.b()];
        match self.render.background {
            Background::Theme => (c(pal.vp_top), c(pal.vp_bottom)),
            Background::White => ([255, 255, 255], [236, 239, 243]),
            Background::Dark => ([28, 32, 40], [72, 80, 94]),
        }
    }

    pub fn start_render_job(&mut self, path: &str) {
        if self.render_job.is_some() {
            return;
        }
        let Some(anim) = self.animations.get(self.cur_anim) else { return self.error("Create an animation first.") };
        if anim.keys.is_empty() || anim.duration() <= 0.0 {
            return self.error("This animation is empty - record, orbit or capture at least two keyframes.");
        }
        let fmt = self.render.format;
        if fmt == VideoFormat::Mp4 && !self.ffmpeg.unwrap_or(false) {
            return self.error("MP4 needs ffmpeg (https://ffmpeg.org) on the PATH - choose AVI or install ffmpeg.");
        }
        let mut path = std::path::PathBuf::from(path);
        if path.extension().map(|e| e.to_string_lossy().to_lowercase()) != Some(fmt.ext().to_string()) {
            path.set_extension(fmt.ext());
        }
        // the size also comes from the project (unvalidated): the limits from the UI
        let (w, h, fps, q) = (self.render.width.clamp(64, 7680) & !1, self.render.height.clamp(64, 4320) & !1, self.render.fps.clamp(1, 120), self.render.quality);
        let ss = if self.render.supersample && fmt != VideoFormat::Gif { 2 } else { 1 };
        let frames = (anim.duration() * fps as f32).ceil() as u32 + 1;
        let sink = match crate::video::open_sink(fmt, &path, w, h, fps, q) {
            Ok(s) => s,
            Err(e) => return self.error(e),
        };
        // bounded queue: a supersampled 4K frame is ~500 MB; the capture waits for the encoder instead of filling memory
        let (tx, rx) = std::sync::mpsc::sync_channel::<Frame>(2);
        let (dtx, drx) = channel();
        let p2 = path.clone();
        std::thread::spawn(move || {
            // a panic in the encoder becomes an error (otherwise the export would stay „in progress” forever)
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
                let mut sink = sink;
                let mut res = Ok(());
                while let Ok(f) = rx.recv() {
                    let f = if ss > 1 { f.downscale(ss) } else { f };
                    if let Err(e) = sink.add(&f) {
                        res = Err(e);
                        break;
                    }
                }
                if res.is_ok() {
                    res = sink.finish();
                }
                if res.is_ok() && fmt == VideoFormat::Mp4 {
                    res = crate::video::convert_mp4(&p2);
                }
                res
            }))
            .unwrap_or_else(|_| Err("Internal error in the video encoder - the export was stopped.".to_string()));
            let _ = dtx.send(res);
        });
        self.stop_anim();
        let saved_sel = std::mem::take(&mut self.selected);
        self.colors_dirty = true;
        // Render with materials: video in the Realistic style (materials, textures, shadows); the view is restored at the end
        let saved_style = if self.render.with_materials {
            let prev = (self.settings.visual_style, self.materials_on);
            self.settings.visual_style = crate::render::VisualStyle::Realistic;
            if self.mats.assign.is_empty() && self.loaded_models().next().is_some() {
                self.auto_materials();
            }
            self.materials_on = true;
            self.materials_changed();
            Some(prev)
        } else {
            None
        };
        self.render_job = Some(RenderJob { anim: self.cur_anim, frame: 0, frames, fps, ss, w: w * ss, h: h * ss, tx: Some(tx), done: drx, path, waiting: false, started: Instant::now(), saved_sel, saved_style });
    }

    /// What is written on the exported images / frames: (title, color + text rows, bottom).
    /// 4D: the simulation date and the tasks in progress (top); Appearance Profiler: the color legend (bottom).
    pub fn image_overlays(&self) -> Vec<ImageOverlay> {
        let mut out = Vec::new();
        if self.render.overlay_4d && self.sim_view() && !self.tasks.is_empty() {
            let day = self.sim.day.floor() as i32;
            let col = |k: timeline::TaskKind| match k {
                timeline::TaskKind::Construct => timeline::COL_CONSTRUCT,
                timeline::TaskKind::Demolish => timeline::COL_DEMOLISH,
                timeline::TaskKind::Temporary => timeline::COL_TEMP,
            };
            let active: Vec<&timeline::Task> = self.tasks.iter().filter(|t| t.start <= day && day <= t.end).collect();
            let mut rows: Vec<([u8; 4], String)> = active.iter().take(6).map(|t| (col(t.kind), format!("{}  ({} - {})", t.name, timeline::fmt_date(t.start), timeline::fmt_date(t.end)))).collect();
            if active.len() > 6 {
                rows.push(([120, 120, 120, 255], format!("+ {} more tasks", active.len() - 6)));
            }
            if rows.is_empty() {
                rows = [timeline::TaskKind::Construct, timeline::TaskKind::Demolish, timeline::TaskKind::Temporary].into_iter().map(|k| (col(k), k.label().to_string())).collect();
            }
            let (s, e) = self.sim_range().unwrap_or((day, day));
            let pct = if e > s { ((day - s) as f32 / (e - s) as f32 * 100.0).clamp(0.0, 100.0) } else { 100.0 };
            out.push((format!("4D  {}   ({pct:.0}%)", timeline::fmt_date(day)), rows, false));
        }
        if self.render.legend_on_images && self.profile.active && !self.profile.rules.is_empty() {
            let vis: Vec<&crate::profiler::ProfileRule> = self.profile.rules.iter().filter(|r| r.visible).collect();
            let mut rows: Vec<([u8; 4], String)> = vis.iter().take(14).map(|r| (r.color, if r.count > 0 { format!("{}  ({})", r.label, r.count) } else { r.label.clone() })).collect();
            if vis.len() > 14 {
                rows.push(([120, 120, 120, 255], format!("+ {} more", vis.len() - 14)));
            }
            out.push((self.profile.prop.clone(), rows, true));
        }
        out
    }

    pub fn cancel_render(&mut self) {
        if let Some(j) = self.render_job.as_mut() {
            j.frames = j.frame;
            j.tx = None;
        }
    }

    /// Drives the export: one captured frame per UI frame. Called before the viewport is drawn.
    pub fn start_pathtrace(&mut self) {
        // A finished job stays in `self.pt.job` (so we can export the PNG),
        // but it must NOT block a new render.
        if let Some(j) = &self.pt.job {
            if !j.done.load(std::sync::atomic::Ordering::Relaxed) {
                self.toast("Path trace already running.");
                return;
            }
        }
        if self.loaded_models().next().is_none() {
            self.error("Open a model first - path tracing needs geometry.");
            return;
        }
        // „Render with materials”: the materials (auto by IFC type if none exist) enter the scene,
        // then the 3D view returns to how it was
        let restore = if self.render.with_materials && !self.materials_on {
            if self.mats.assign.is_empty() {
                self.auto_materials();
            }
            self.materials_on = true;
            Some(false)
        } else {
            if self.render.with_materials && self.mats.assign.is_empty() {
                self.auto_materials();
            }
            None
        };
        // without the selection tint and with the final appearance computed right now
        self.materials_changed();
        self.rebuild_colors();
        let scene = std::sync::Arc::new(crate::pathtrace::Scene::build(self));
        if let Some(on) = restore {
            self.materials_on = on;
            self.materials_changed();
        }
        let cam = self.cam;
        let sun = self.render.sun_dir();
        let (w, h, samples, tlimit) = self.pt.params;
        self.pt.tex = None;
        (self.pt.preview_count, self.pt.preview_at) = (0, None);
        self.pt.notified = false;
        self.pt.done_at = None;
        let denoise = self.settings.render_denoise && crate::oidn::available().is_ok();
        // the lights: sun, environment (IBL) and the overall exposure
        let env = (self.render.env_mode, self.render.env_intensity.clamp(0.0, 3.0), self.render.env_rotation);
        let light = self.render.sun_power.clamp(0.1, 3.0) * self.render.exposure.clamp(0.1, crate::anim::MAX_BRIGHTNESS);
        let hdri = if self.render.hdri_path.is_empty() { None } else {
            match crate::hdri::load(&self.render.hdri_path) {
                Ok(h) => Some(std::sync::Arc::new(h)),
                Err(e) => {
                    self.error(e);
                    None
                }
            }
        };
        crate::pathtrace::set_night_light(self.render.night_light);
        // on the graphics card when possible (many times faster), otherwise on all processor cores
        let gpu = self.start_gpu_render(scene.clone(), denoise);
        if !gpu {
            self.pt.job = Some(crate::pathtrace::start_arc((w, h, samples, tlimit), scene, cam.eye(), cam.fwd(), cam.up(), cam.right(), cam.fov_deg, sun, light, env, self.render.night, hdri, denoise));
        }
        self.toast(format!("Path tracing {}×{} · {} samples · {} s max{} · {}", w, h, samples, tlimit, if denoise { " · denoise" } else { "" }, if gpu { "GPU" } else { "CPU" }));
    }

    pub fn cancel_pathtrace(&mut self) {
        if let Some(j) = &self.pt.job {
            j.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    pub fn pathtrace_step(&mut self, ctx: &eframe::egui::Context) {
        let Some(job) = self.pt.job.clone() else { return; };
        // test hook (tools / manual): MANAGEBIM_TEST_PT_CANCEL=<seconds> presses Cancel after that time, prints how long
        // the render took to stop, and exits
        if let Some(after) = std::env::var("MANAGEBIM_TEST_PT_CANCEL").ok().and_then(|v| v.parse::<f32>().ok()) {
            let el = job.started.elapsed().as_secs_f32();
            let cancelled = job.cancel.load(std::sync::atomic::Ordering::Relaxed);
            let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
            thread_local!(static AT: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) });
            if !cancelled && !done && el >= after {
                AT.with(|a| a.set(el));
                eprintln!("PT_CANCEL pressed at {el:.1} s, samples {}", job.count.load(std::sync::atomic::Ordering::Relaxed));
                self.cancel_pathtrace();
            }
            if cancelled && done {
                let at = AT.with(|a| a.get());
                eprintln!("PT_CANCEL stopped {:.2} s after the press, samples {}, denoise state {}", el.min(self.pt.done_at.unwrap_or(el)) - at, job.count.load(std::sync::atomic::Ordering::Relaxed), job.denoise_state.load(std::sync::atomic::Ordering::Relaxed));
                std::process::exit(0);
            }
        }

        // The worker holds the mutex while it renders a whole sample. With try_lock
        // we do not block the UI thread (at 512/1024 px the app would otherwise seem frozen).
        let done = job.done.load(std::sync::atomic::Ordering::Relaxed);
        // Freeze the elapsed time as soon as the render is done, even when it finished
        // with 0 samples (e.g. the GPU job ended before the first read-back). Otherwise
        // `done_at` stays None and the progress label keeps counting up for ever.
        if done && self.pt.done_at.is_none() {
            self.pt.done_at = Some(job.started.elapsed().as_secs_f32());
        }
        let count = job.count.load(std::sync::atomic::Ordering::Relaxed);
        // the samples actually summed in `buf` (the GPU counter runs ahead between read-backs)
        let buf_count = match job.buf_count.load(std::sync::atomic::Ordering::Relaxed) { 0 => count, n => n };
        // keep painting while the render runs: the GPU render advances inside the paint callback
        // (gpu_job_step), so fewer frames would mean a slower render. Only the preview is throttled.
        if count == 0 {
            if !done { ctx.request_repaint(); }
            return;
        }
        // after it finishes the image no longer changes: we do not rebuild the texture every frame
        if done && self.pt.notified && self.pt.tex.is_some() {
            return;
        }
        let w = job.width as usize;
        let h = job.height as usize;
        // While rendering, refresh the preview only when new samples are in the buffer, and at most
        // every 250 ms above ~2 MP: tone mapping + uploading a 4K image every frame on the UI thread
        // made the app stutter and competed with the renderer for the buffer.
        if !done {
            let big = w * h > 2_100_000;
            let recent = self.pt.preview_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(if big { 250 } else { 60 }));
            if self.pt.tex.is_some() && (buf_count == self.pt.preview_count || recent) {
                ctx.request_repaint();
                return;
            }
        }
        // ACES tonemap identical to the PNG export (what you see = what you save), shown at most
        // 2048 px wide - the exported PNG keeps the full resolution
        // the image cleaned by OIDN, if there is one; otherwise the mean of the samples
        let den = if done { job.denoised.lock().ok().and_then(|d| d.clone()) } else { None };
        let (pixels, pw, ph) = if let Some(img) = den {
            crate::pathtrace::preview_rgba(&img, 1.0, w, h, 2048)
        } else {
            let Ok(buf) = job.buf.try_lock() else {
                ctx.request_repaint();
                return;
            };
            crate::pathtrace::preview_rgba(&buf, 1.0 / buf_count.max(1) as f32, w, h, 2048)
        };
        self.pt.preview_count = buf_count;
        self.pt.preview_at = Some(std::time::Instant::now());
        let img = eframe::egui::ColorImage::from_rgba_unmultiplied([pw, ph], &pixels);
        if let Some(tex) = &mut self.pt.tex {
            tex.set(img, eframe::egui::TextureOptions::default());
        } else {
            self.pt.tex = Some(ctx.load_texture("pathtrace", img, eframe::egui::TextureOptions::default()));
        }
        if job.done.load(std::sync::atomic::Ordering::Relaxed)
            && !self.pt.notified {
                self.pt.notified = true;
                self.pt.done_at = Some(job.started.elapsed().as_secs_f32());
                self.toast(format!("✅ {} · {} {} · {:.1}s — {}", crate::i18n::tr("Path trace FINISHED"), job.count.load(std::sync::atomic::Ordering::Relaxed), crate::i18n::tr("samples"), self.pt.done_at.unwrap_or(0.0), crate::i18n::tr("Export PNG is ready")));
                // test hook (MANAGEBIM_TEST_RENDER): save the image, report the timing, exit
                if let Some(out) = crate::app::test_hook("render").then(|| std::env::var("MANAGEBIM_TEST_RENDER_OUT").ok()).flatten() {
                    self.export_pathtrace(&out);
                    eprintln!("render test: {}x{} · {} samples · {:.1} s · {} · {}", job.width, job.height, job.count.load(std::sync::atomic::Ordering::Relaxed), self.pt.done_at.unwrap_or(0.0), if self.settings.pt_gpu { "GPU" } else { "CPU" }, job.denoise_msg.lock().map(|m| m.clone()).unwrap_or_default());
                    std::process::exit(0);
                }
            }
        // Repaint only while the render is active. If we request it after
        // it finishes too, egui stays in a permanent loop and the app "runs" continuously.
        if !job.done.load(std::sync::atomic::Ordering::Relaxed) {
            ctx.request_repaint();
        }
    }

    pub fn export_pathtrace(&mut self, path: &str) {
        let job = self.pt.job.clone();
        let Some(job) = job else {
            self.error("No path trace running.");
            return;
        };
        // the cleaned image (already averaged) or the sum of the samples / count
        let den = job.denoised.lock().ok().and_then(|d| d.clone());
        let r = match den {
            Some(img) => crate::pathtrace::save_png(path, &img, 1, job.width, job.height),
            None => {
                let buf = job.buf.lock().unwrap_or_else(|e| e.into_inner());
                let count = job.count.load(std::sync::atomic::Ordering::Relaxed).max(1);
                crate::pathtrace::save_png(path, &buf, count, job.width, job.height)
            }
        };
        match r {
            Ok(()) => self.toast(format!("Path trace saved: {}", crate::file_name(path))),
            Err(e) => self.error(e),
        }
    }
    pub fn render_step(&mut self) {
        let captured = self.renderer.lock().unwrap_or_else(|e| e.into_inner()).captured.take();
        if let Some(r) = captured {
            // the picture of the Recent list comes first: without legends, and never taken for a user's image
            if self.recent_thumb_done(&r) {
                return;
            }
            let overlay = self.image_overlays();
            let r = r.map(|mut f| {
                for (title, rows, bottom) in &overlay {
                    f.draw_legend(title, rows, *bottom);
                }
                f
            });
            // capture for the clash cards of the Dashboard report
            if self.still_path.is_none() && self.render_job.is_none() && self.dashboard_capture_done(&r) {
                return;
            }
            // capture requested by an AI assistant (MCP capture_view)
            if self.still_path.is_none() && self.render_job.is_none() && self.mcp.capture.is_some() {
                self.mcp_capture_done(&r);
                return;
            }
            if let Some(p) = self.still_path.take() {
                // the view returns to how it was (style, materials, selection)
                if let Some((style, mat, sel)) = self.still_restore.take() {
                    let changed = self.settings.visual_style != style || self.materials_on != mat;
                    self.settings.visual_style = style;
                    self.materials_on = mat;
                    self.selected = sel;
                    if changed {
                        self.materials_changed();
                    }
                    self.colors_dirty = true;
                }
                match r {
                    Ok(f) => {
                        let f = if self.render.supersample { f.downscale(2) } else { f };
                        match crate::video::save_png(std::path::Path::new(&p), &f) {
                            Ok(()) => self.toast(format!("Image saved: {} ({}×{})", crate::file_name(&p), f.w, f.h)),
                            Err(e) => self.error(e),
                        }
                    }
                    Err(e) => self.error(e),
                }
            } else if let Some(j) = self.render_job.as_mut() {
                j.waiting = false;
                match r {
                    Ok(f) => {
                        if let Some(tx) = &j.tx {
                            let _ = tx.send(f);
                        }
                        j.frame += 1;
                    }
                    Err(e) => {
                        j.frames = j.frame;
                        j.tx = None;
                        self.error(e);
                    }
                }
            }
        }
        let Some(j) = self.render_job.as_ref() else { return };
        if j.frame >= j.frames {
            // all frames sent: close the encoder and wait for the result
            if let Some(j) = self.render_job.as_mut() {
                j.tx = None;
            }
            let res = match self.render_job.as_ref().map(|j| j.done.try_recv()) {
                Some(Ok(r)) => Some(r),
                // the encoder thread disappeared without a result: the export closes with an error, the view is restored
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => Some(Err("The video encoder stopped unexpectedly.".to_string())),
                _ => None,
            };
            if let Some(r) = res {
                let Some(j) = self.render_job.take() else { return };
                self.selected = j.saved_sel;
                if let Some((style, mat)) = j.saved_style {
                    self.settings.visual_style = style;
                    self.materials_on = mat;
                    self.materials_changed();
                }
                self.anim_sim_active = false;
                self.colors_dirty = true;
                match r {
                    Ok(()) => {
                        let secs = j.started.elapsed().as_secs_f32();
                        let target = if self.render.format == VideoFormat::PngSequence { crate::video::png_dir(&j.path) } else { j.path.clone() };
                        self.toast(format!("Animation exported: {} ({} frames in {:.0} s)", target.display(), j.frame, secs));
                    }
                    Err(e) => self.error(e),
                }
            }
            return;
        }
        if !j.waiting {
            let (anim, t, w, h) = (j.anim, j.frame as f32 / j.fps as f32, j.w, j.h);
            if let Some(c) = self.animations.get(anim).and_then(|a| a.sample(t)) {
                self.cam = c;
            }
            self.anim_time = t;
            self.sim_sync(anim, t);
            self.anim_objects(anim, t);
            self.pending_capture = Some((w, h, false));
            if let Some(j) = self.render_job.as_mut() {
                j.waiting = true;
            }
        }
    }
}
