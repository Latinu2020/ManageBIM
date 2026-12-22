//! The pictures of the recent files on the start page: a small capture of the 3D view, taken after a file is opened or
//! saved and kept in the application's own folder (never beside the user's files).
use super::*;
use std::path::PathBuf;

/// The size of a picture; also how a finished capture is recognised as one of ours.
const SIZE: (u32, u32) = (320, 200);

fn thumbs_dir() -> Option<PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("thumbs"))
}

/// The picture of a file: the same one for `/` or `\` and any letter case, like the entries of the Recent list.
pub fn recent_thumb_path(path: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::theme::recent_key(path).hash(&mut h);
    thumbs_dir().map(|d| d.join(format!("{:016x}.png", h.finish())))
}

/// Deletes the pictures of the files that are no longer in the Recent list.
pub fn prune_recent_thumbs(recent: &[String]) {
    let keep: Vec<PathBuf> = recent.iter().filter_map(|p| recent_thumb_path(p)).collect();
    for f in thumbs_dir()
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
    {
        if !keep.contains(&f.path()) {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

impl App {
    /// Asks for the picture of the files opened / saved since the last one, once the view is ready and free.
    pub(crate) fn recent_thumb_step(&mut self, ctx: &eframe::egui::Context) {
        if self.settings.thumb_due.is_empty()
            || self.start_screen()
            || !self.loads.is_empty()
            || self.cam_anim.is_some()
            || self.pending_capture.is_some()
            || self.still_path.is_some()
            || self.render_job.is_some()
            || self.dash_job.is_some()
            || self.report_job.is_some()
            || self.mcp.capture.is_some()
            || self.rt.on
            || self.loaded_models().next().is_none()
            || std::env::var_os("MANAGEBIM_BENCH").is_some()
        {
            return;
        }
        self.thumb_wait = std::mem::take(&mut self.settings.thumb_due);
        self.pending_capture = Some((SIZE.0, SIZE.1, false));
        ctx.request_repaint();
    }

    /// A finished capture: true when it was the picture for the Recent list (written here).
    pub(crate) fn recent_thumb_done(&mut self, r: &Result<crate::video::Frame, String>) -> bool {
        let files = std::mem::take(&mut self.thumb_wait);
        let Ok(f) = r else {
            return !files.is_empty() && self.still_path.is_none() && self.mcp.capture.is_none();
        };
        if files.is_empty() || (f.w, f.h) != SIZE {
            return false;
        }
        // private mode may have been turned on meanwhile
        if !self.settings.private_mode {
            for p in files.iter().filter(|p| self.settings.recent.contains(p)) {
                if let Some(t) = recent_thumb_path(p) {
                    let _ = t.parent().map(std::fs::create_dir_all);
                    // a picture is a convenience: without it the card shows the type of the file
                    let _ = crate::video::save_png(&t, f);
                }
                self.recent_thumbs.remove(p);
            }
            prune_recent_thumbs(&self.settings.recent);
        }
        true
    }

    /// The picture of a recent file as a texture (read once; None = there is none).
    pub(crate) fn recent_thumb(
        &mut self,
        ctx: &eframe::egui::Context,
        path: &str,
    ) -> Option<eframe::egui::TextureHandle> {
        use eframe::egui;
        self.recent_thumbs
            .entry(path.to_string())
            .or_insert_with(|| {
                let (w, h, px) =
                    crate::materials::decode_file(&recent_thumb_path(path)?.to_string_lossy())
                        .ok()?;
                let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &px);
                Some(ctx.load_texture(format!("recent_{path}"), img, egui::TextureOptions::LINEAR))
            })
            .clone()
    }
}
