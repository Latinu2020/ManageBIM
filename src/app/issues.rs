//! Section of `impl App` (see the parent file for the rest).
use super::*;

/// A clash or an issue which has notes and photos in the Site updates window.
#[derive(Clone, Copy, PartialEq, Debug, Hash)]
pub enum SiteItem {
    Clash(usize, usize),
    Issue(usize),
}

/// A page or notes file sent from site, as listed in Site updates.
pub struct SiteFile {
    pub name: String,
    pub path: String,
    /// "name@written at": what the project remembers once it is imported
    pub key: String,
    pub issues: Vec<IssueUpdate>,
    pub clashes: Vec<crate::web::ClashNote>,
    stamp: (std::time::SystemTime, u64),
}

impl SiteFile {
    /// When the file arrived, local time "YYYY-MM-DD HH:MM".
    pub fn when(&self) -> String {
        let s = self.stamp.0.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) + crate::ui::local_offset_secs();
        let (y, m, d) = crate::timeline::civil_from_days(s.div_euclid(86_400) as i32);
        format!("{y}-{m:02}-{d:02} {:02}:{:02}", s.rem_euclid(86_400) / 3600, s.rem_euclid(3600) / 60)
    }
}

/// What the project keeps about a photo removed here, so that a file from site does not bring it back.
fn photo_key(b64: &str) -> String {
    format!("photo:{}:{}", b64.len(), &b64[b64.len().saturating_sub(48)..])
}

/// The EXIF orientation of a JPEG (1 = as stored): a phone keeps the sensor's picture and says here how to turn it.
fn jpeg_orientation(data: &[u8]) -> u16 {
    let mut dec = jpeg_decoder::Decoder::new(std::io::Cursor::new(data));
    if dec.read_info().is_err() {
        return 1;
    }
    let Some(t) = dec.exif_data() else { return 1 };
    let le = t.starts_with(b"II");
    let u16_at = |o: usize| t.get(o..o + 2).map(|b| if le { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let u32_at = |o: usize| t.get(o..o + 4).map(|b| if le { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) });
    let Some(dir) = u32_at(4).map(|d| d as usize) else { return 1 };
    let entries = u16_at(dir).unwrap_or(0) as usize;
    (0..entries).map(|i| dir + 2 + i * 12).find(|&e| u16_at(e) == Some(0x0112)).and_then(|e| u16_at(e + 8)).unwrap_or(1)
}

/// An RGB picture turned upright for the EXIF orientations of cameras: 3 (upside down), 6 and 8 (on a side).
// shortcut: the mirrored orientations (2, 4, 5, 7) stay as stored; no camera writes them
fn upright(rgb: Vec<u8>, w: u32, h: u32, orientation: u16) -> (Vec<u8>, u32, u32) {
    let (nw, nh) = match orientation {
        3 => (w, h),
        6 | 8 => (h, w),
        _ => return (rgb, w, h),
    };
    let mut out = Vec::with_capacity(rgb.len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match orientation {
                3 => (w - 1 - x, h - 1 - y),
                6 => (y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let i = (sy * w + sx) as usize * 3;
            out.extend_from_slice(&rgb[i..i + 3]);
        }
    }
    (out, nw, nh)
}

/// The note lines of a clash comment (one note per line).
fn note_lines(comment: &str) -> Vec<String> {
    comment.lines().filter(|l| !l.trim().is_empty()).map(str::to_string).collect()
}

impl App {
    /// The files from site in the shared folder, in Downloads and those chosen by hand, newest first. A file that did
    /// not change since the last look is not read again.
    pub fn refresh_site_files(&mut self) {
        let downloads = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| std::path::PathBuf::from(h).join("Downloads"));
        let mut paths: Vec<std::path::PathBuf> = self.site_picked.iter().map(Into::into).collect();
        for dir in self.shared_dir.iter().map(std::path::PathBuf::from).chain(downloads) {
            let Ok(rd) = std::fs::read_dir(dir) else { continue };
            paths.extend(rd.flatten().map(|e| e.path()).filter(|p| {
                let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                n.starts_with("site-notes") && (n.ends_with(".html") || n.ends_with(".json"))
            }));
        }
        paths.sort();
        paths.dedup();
        let mut old = std::mem::take(&mut self.site_files);
        for p in paths {
            let Some(stamp) = std::fs::metadata(&p).ok().and_then(|m| Some((m.modified().ok()?, m.len()))) else { continue };
            let path = p.to_string_lossy().to_string();
            if let Some(i) = old.iter().position(|f| f.path == path && f.stamp == stamp) {
                self.site_files.push(old.swap_remove(i));
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let Some(issues) = crate::web::parse_notes(&text) else { continue };
            let name = crate::file_name(&path);
            let key = format!("{name}@{}", crate::web::notes_exported(&text));
            self.site_files.push(SiteFile { name, path, key, issues, clashes: crate::web::parse_clash_notes(&text), stamp });
        }
        self.site_files.sort_by_key(|f| std::cmp::Reverse(f.stamp));
    }

    /// Imported before (a project of an older version keeps only the file name).
    pub fn site_done(&self, f: &SiteFile) -> bool {
        self.site_notes_done.iter().any(|d| *d == f.key || *d == f.name)
    }

    /// Puts the notes, photos and statuses of a file from site into the issues and clashes.
    pub fn site_import(&mut self, path: &str) {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let Some(mut ups) = crate::web::parse_notes(&text) else {
            return self.error(format!("{} has no notes from the web viewer (use Save HTML on the page).", crate::file_name(path)));
        };
        let mut cn = crate::web::parse_clash_notes(&text);
        // the page carries its statuses every time it is saved: one already imported does not come over a newer one set here
        for u in &mut ups {
            let here = self.viewpoints.iter().any(|v| v.issue.guid == u.guid);
            if here && !u.status.is_empty() && !self.site_status_new(format!("status:{}:{}:{}", u.guid, u.date, u.status)) {
                u.status.clear();
            }
        }
        for c in &mut cn {
            let here = self.clash.tests.iter().any(|t| t.name == c.test && t.results.iter().any(|r| r.name == c.result));
            if here && !c.status.is_empty() && !self.site_status_new(format!("status:{}#{}:{}:{}", c.test, c.result, c.date, c.status)) {
                c.status.clear();
            }
        }
        let n = ups.iter().filter(|u| self.apply_issue_update(u)).count();
        let m = cn.iter().filter(|c| self.apply_clash_note(c)).count();
        let ph = ups.iter().filter(|u| !u.photo.is_empty()).count() + cn.iter().filter(|c| !c.photo.is_empty()).count();
        let key = format!("{}@{}", crate::file_name(path), crate::web::notes_exported(&text));
        if !self.site_notes_done.contains(&key) {
            self.site_notes_done.push(key);
        }
        self.toast(format!("Site notes: {n} of {} notes applied to the issues, {m} of {} to the clashes ({ph} photos in the file).", ups.len(), cn.len()));
    }

    /// Remembers a status that came from site; false = it came before.
    fn site_status_new(&mut self, key: String) -> bool {
        let new = !self.site_kept.contains(&key);
        self.site_keep(key);
        new
    }

    /// A note of the web viewer edited or deleted here: a file from site no longer changes it (a deletion on site still marks it).
    // shortcut: a later change of the same note made on site is ignored too; compare dates if that is ever needed
    fn site_keep(&mut self, key: String) {
        if !key.is_empty() && !self.site_kept.contains(&key) {
            self.site_kept.push(key);
        }
    }

    /// A note written here, under the notes of the clash or issue.
    pub fn site_add_note(&mut self, it: SiteItem, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let (author, date) = (crate::markup::user_name(), now_string()[..16].to_string());
        match it {
            SiteItem::Clash(t, r) => {
                let Some(r) = self.clash.tests.get_mut(t).and_then(|t| t.results.get_mut(r)) else { return };
                let mut lines = note_lines(&r.comment);
                lines.push(format!("{author} {date}: {}", text.replace('\n', " ")));
                r.comment = lines.join("\n");
            }
            SiteItem::Issue(v) => {
                let Some(v) = self.viewpoints.get_mut(v) else { return };
                v.comments.push(crate::markup::VpComment { id: String::new(), author, date, text: text.to_string(), photo: String::new() });
            }
        }
    }

    /// Changes the text of note `k` (as listed in the window), who and when stay; an empty text deletes the note.
    pub fn site_set_note(&mut self, it: SiteItem, k: usize, text: &str) {
        let text = text.trim();
        match it {
            SiteItem::Clash(t, r) => {
                let Some(r) = self.clash.tests.get_mut(t).and_then(|t| t.results.get_mut(r)) else { return };
                let mut lines = note_lines(&r.comment);
                let Some(old) = lines.get(k).cloned() else { return };
                let ids: Vec<String> = r.note_ids.iter().filter(|n| n.1 == old).map(|n| n.0.clone()).collect();
                if text.is_empty() {
                    lines.remove(k);
                } else {
                    // "author date: " is kept, a comment typed by hand has none
                    let head = &old[..crate::web::note_head(&old).unwrap_or(0)];
                    lines[k] = format!("{head}{}", text.replace('\n', " "));
                    // the web page note keeps finding its line
                    for n in r.note_ids.iter_mut().filter(|n| n.1 == old) {
                        n.1 = lines[k].clone();
                    }
                }
                r.comment = lines.join("\n");
                for id in ids {
                    self.site_keep(id);
                }
            }
            SiteItem::Issue(v) => {
                let Some(v) = self.viewpoints.get_mut(v) else { return };
                let Some(i) = v.comments.iter().enumerate().filter(|c| !c.1.text.trim().is_empty()).nth(k).map(|c| c.0) else { return };
                let id = v.comments[i].id.clone();
                v.comments[i].text = text.to_string();
                if text.is_empty() && v.comments[i].photo.is_empty() {
                    v.comments.remove(i);
                }
                self.site_keep(id);
            }
        }
    }

    pub fn site_delete_photo(&mut self, it: SiteItem, k: usize) {
        match it {
            SiteItem::Clash(t, r) => {
                let Some(r) = self.clash.tests.get_mut(t).and_then(|t| t.results.get_mut(r)) else { return };
                if k < r.photos.len() {
                    let old = r.photos.remove(k);
                    r.note_photos.retain(|n| n.1 != old);
                    self.site_keep(photo_key(&old));
                }
            }
            SiteItem::Issue(v) => {
                let Some(v) = self.viewpoints.get_mut(v) else { return };
                let Some(i) = v.comments.iter().enumerate().filter(|c| !c.1.photo.is_empty()).nth(k).map(|c| c.0) else { return };
                let old = std::mem::take(&mut v.comments[i].photo);
                if v.comments[i].text.trim().is_empty() {
                    v.comments.remove(i);
                }
                self.site_keep(photo_key(&old));
            }
        }
    }

    /// Every note and photo of the clash or issue; the clash and the issue themselves stay.
    pub fn site_clear(&mut self, it: SiteItem) {
        match it {
            SiteItem::Clash(t, r) => {
                let Some(r) = self.clash.tests.get_mut(t).and_then(|t| t.results.get_mut(r)) else { return };
                r.comment.clear();
                let gone: Vec<String> = r.note_ids.iter().map(|n| n.0.clone()).chain(r.photos.drain(..).map(|p| photo_key(&p))).collect();
                r.note_photos.clear();
                for key in gone {
                    self.site_keep(key);
                }
            }
            SiteItem::Issue(v) => {
                let Some(v) = self.viewpoints.get_mut(v) else { return };
                let gone = std::mem::take(&mut v.comments);
                for c in gone {
                    if !c.photo.is_empty() {
                        self.site_keep(photo_key(&c.photo));
                    }
                    self.site_keep(c.id);
                }
            }
        }
    }

    /// A photo from a file of this PC (JPEG / PNG), made as small as those of the web page (at most 1280 px wide).
    pub fn site_add_photo(&mut self, it: SiteItem, path: &str) {
        let photo = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| Ok((jpeg_orientation(&b), crate::materials::decode_bytes(&b)?))).and_then(|(turn, (w, h, px))| {
            let rgb: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            let (rgb, w, h) = upright(rgb, w, h, turn);
            let (rgb, w, h) = crate::markup::downscale_rgb(&rgb, w, h, 1280);
            let mut jpg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpg, 80).encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).map_err(|e| e.to_string())?;
            use base64::Engine;
            Ok(base64::engine::general_purpose::STANDARD.encode(&jpg))
        });
        let photo = match photo {
            Ok(p) => p,
            Err(e) => return self.error(format!("Cannot read the photo {}: {e}", crate::file_name(path))),
        };
        match it {
            SiteItem::Clash(t, r) => {
                let Some(r) = self.clash.tests.get_mut(t).and_then(|t| t.results.get_mut(r)) else { return };
                if !r.photos.contains(&photo) {
                    r.photos.push(photo);
                }
            }
            SiteItem::Issue(v) => {
                let Some(v) = self.viewpoints.get_mut(v) else { return };
                v.comments.push(crate::markup::VpComment { id: String::new(), author: crate::markup::user_name(), date: now_string()[..16].to_string(), text: String::new(), photo });
            }
        }
    }

    /// The issues (viewpoints) for the Revit / Navisworks add-ins ("ManageBIM Issues"), in
    /// %LOCALAPPDATA%\ManageBIM\Outbox\issues.txt - plain text, WORLD coordinates in meters:
    ///   MBISSUES 1
    ///   VIEW <tab> name <tab> status <tab> guid <tab> priority <tab> assignee
    ///   CAM <tab> ex ey ez <tab> fx fy fz <tab> ux uy uz <tab> fov_deg <tab> ortho_height (0 = perspective)
    ///   BOX <tab> minx miny minz <tab> maxx maxy maxz        (if it has a section box)
    ///   SEL <tab> guid <tab> guid ...                        (the selected elements)
    ///   TXT <tab> text (\n encoded as \\n)                   (description + comments)
    ///   END
    /// It is rewritten only when something changes (atomic write).
    pub fn write_issue_outbox(&mut self) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&self.viewpoints).unwrap_or_default().hash(&mut h);
        self.origin_f64().to_array().iter().for_each(|v| v.to_bits().hash(&mut h));
        let sig = h.finish() | 1;
        if sig == self.outbox_sig {
            return;
        }
        self.outbox_sig = sig;
        let Some(dir) = crate::formats::data_root().map(|d| d.join("ManageBIM").join("Outbox")) else { return };
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let clean = |s: &str| s.replace('\\', "\\\\").replace('\t', " ").replace("\r\n", "\\n").replace('\n', "\\n");
        let v3 = |p: DVec3| format!("{:.6} {:.6} {:.6}", p.x, p.y, p.z);
        let mut s = String::from("MBISSUES 1\n");
        for v in &self.viewpoints {
            let c = v.cam;
            s.push_str(&format!("VIEW\t{}\t{}\t{}\t{}\t{}\n", clean(&v.name), clean(&v.issue.status), clean(&v.issue.guid), clean(&v.issue.priority), clean(&v.issue.assigned)));
            if !v.folder.is_empty() {
                s.push_str(&format!("FLD\t{}\n", clean(&v.folder)));
            }
            s.push_str(&format!(
                "CAM\t{}\t{}\t{}\t{:.4}\t{:.6}\n",
                v3(self.world(c.eye())),
                v3(c.fwd().as_dvec3()),
                v3(c.up().as_dvec3()),
                c.fov_deg,
                if c.ortho { 2.0 * c.ortho_half() as f64 } else { 0.0 }
            ));
            if v.section.enabled && v.section.mode == SectionMode::Box {
                s.push_str(&format!("BOX\t{}\t{}\n", v3(self.world(Vec3::from(v.section.bmin))), v3(self.world(Vec3::from(v.section.bmax)))));
            }
            let sel: Vec<String> = v.selected.iter().filter_map(|id| self.elem(*id).map(|(_, e)| e.guid.clone())).filter(|g| !g.is_empty()).take(2000).collect();
            if !sel.is_empty() {
                s.push_str(&format!("SEL\t{}\n", sel.iter().map(|g| clean(g)).collect::<Vec<_>>().join("\t")));
            }
            let mut text = v.comment.clone();
            for k in &v.comments {
                text.push_str(&format!("\n{} ({}): {}", k.author, crate::markup::pretty_date(&k.date), k.text));
            }
            if !text.trim().is_empty() {
                s.push_str(&format!("TXT\t{}\n", clean(text.trim())));
            }
            // markups as polylines (RED) and texts (RTX): color, thickness, points relative to the view center /
            // its height (y down) - the add-ins put them on a plane in front of the camera
            for r in &v.redlines {
                let col = format!("{} {} {}", r.color[0], r.color[1], r.color[2]);
                if r.kind == crate::markup::RedKind::Text {
                    if let Some(p) = r.pts.first() {
                        s.push_str(&format!("RTX\t{col}\t{:.1}\t{:.5} {:.5}\t{}\n", r.width, p[0], p[1], clean(&r.text)));
                    }
                    continue;
                }
                for pl in crate::markup::redline_polylines(r) {
                    if pl.len() >= 2 {
                        let pts: Vec<String> = pl.iter().map(|p| format!("{:.5} {:.5}", p[0], p[1])).collect();
                        s.push_str(&format!("RED\t{col}\t{:.1}\t{}\n", r.width, pts.join(" ")));
                    }
                }
            }
            s.push_str("END\n");
        }
        let path = dir.join("issues.txt");
        let tmp = dir.join("issues.txt.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// The way back: the Revit / Navisworks add-ins write the status and the comments of the issues they received to
    /// %LOCALAPPDATA%\ManageBIM\Return\issue-updates.txt - plain text, one line per update:
    ///   MBUPDATES 1
    ///   UPD <tab> issue guid <tab> status <tab> author <tab> date (ISO) <tab> source <tab> text (\n encoded)
    /// The file is consumed (renamed, read, deleted); each update sets the status of the issue and adds the comment
    /// (a comment already there is not added twice). The updates of issues that are not in this project wait in
    /// issue-updates.waiting until their project is opened, and the ones applied here until it is saved.
    pub(super) fn scan_issue_updates(&mut self) {
        if let Some(dir) = crate::formats::data_root().map(|d| d.join("ManageBIM").join("Return")) {
            self.scan_issue_updates_in(&dir);
        }
    }

    /// The project that holds these updates is on the disk: they no longer wait in the Return folder.
    pub(super) fn forget_updates(&mut self, saved: &[String]) {
        if let Some(dir) = crate::formats::data_root().map(|d| d.join("ManageBIM").join("Return")) {
            self.forget_updates_in(&dir, saved);
        }
    }

    fn forget_updates_in(&mut self, dir: &std::path::Path, saved: &[String]) {
        if saved.is_empty() {
            return;
        }
        let waiting = dir.join("issue-updates.waiting");
        let Ok(old) = std::fs::read_to_string(&waiting) else { return };
        let rest: String = old.lines().filter(|l| !saved.iter().any(|s| s == l)).flat_map(|l| [l, "\n"]).collect();
        if crate::formats::write_atomic(&waiting, rest.as_bytes(), false).is_ok() {
            self.applied_updates.retain(|l| !saved.contains(l));
        }
    }

    fn scan_issue_updates_in(&mut self, dir: &std::path::Path) {
        let (taken, waiting) = (dir.join("issue-updates.reading"), dir.join("issue-updates.waiting"));
        // one still there was not finished (a crash): it goes first; a rename that fails = the add-in is writing: next time
        if !taken.exists() {
            let _ = std::fs::rename(dir.join("issue-updates.txt"), &taken);
        }
        let read = |p: &std::path::Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let (old, new) = (read(&waiting), read(&taken));
        // shortcut: the updates of issues deleted from their project wait forever; limit by date if the file ever grows
        let (mut mine, mut rest) = (String::new(), String::new());
        for l in old.lines().chain(new.lines()) {
            if let Some(u) = parse_issue_updates(l).first() {
                if self.viewpoints.iter().any(|v| v.issue.guid == u.guid) && !self.applied_updates.iter().any(|a| a == l) {
                    mine.push_str(l);
                    mine.push('\n');
                }
                rest.push_str(l);
                rest.push('\n');
            }
        }
        if rest != old && crate::formats::write_atomic(&waiting, rest.as_bytes(), false).is_err() {
            return; // nothing is deleted: tried again at the next check
        }
        let _ = std::fs::remove_file(&taken);
        self.applied_updates.extend(mine.lines().map(String::from));
        let updates = parse_issue_updates(&mine);
        let applied: Vec<IssueUpdate> = updates.iter().filter(|u| self.apply_issue_update(u)).cloned().collect();
        let n = applied.len();
        if n > 0 {
            let src = updates.first().map(|u| u.source.clone()).unwrap_or_default();
            self.toast(format!("{n} issue update(s) from {}", if src.is_empty() { "the add-in".to_string() } else { src }));
            self.recent_issue_updates = applied;
            self.outbox_sig = 0;
        }
    }

    /// One update from an add-in: the status (when it is one of ours and different) and the comment (when it is new).
    /// True when something changed.
    pub fn apply_issue_update(&mut self, u: &IssueUpdate) -> bool {
        let kept = !u.id.is_empty() && !u.deleted && self.site_kept.contains(&u.id);
        let photo = if !u.photo.is_empty() && self.site_kept.contains(&photo_key(&u.photo)) { String::new() } else { u.photo.clone() };
        let Some(v) = self.viewpoints.iter_mut().find(|v| v.issue.guid == u.guid) else { return false };
        let mut changed = false;
        let status = crate::markup::STATUSES.iter().find(|s| s.eq_ignore_ascii_case(u.status.trim())).copied();
        if let Some(st) = status {
            if v.issue.status != st {
                v.issue.status = st.to_string();
                changed = true;
                v.comments.push(crate::markup::VpComment { id: String::new(), photo: String::new(), author: u.author.clone(), date: u.date.clone(), text: format!("Status set to {st} in {}.", if u.source.is_empty() { "the add-in" } else { &u.source }) });
            }
        }
        if kept {
            return changed;
        }
        let t = u.text.trim();
        // a note of the web viewer that is already here (by its id) is edited or marked deleted, never added twice
        if let Some(c) = (!u.id.is_empty()).then(|| v.comments.iter_mut().find(|c| c.id == u.id)).flatten() {
            if u.deleted && !c.text.starts_with(NOTE_DELETED) {
                c.text = format!("{NOTE_DELETED}{}", c.text);
                c.photo.clear();
                return true;
            }
            // the photo was removed or replaced on the page: the old one goes, not kept as history
            if !u.deleted && !c.text.starts_with(NOTE_DELETED) && c.photo != photo {
                c.photo = photo.clone();
                if !t.is_empty() && c.text != t {
                    c.text = t.to_string();
                }
                return true;
            }
            if !u.deleted && !t.is_empty() && c.text != t && !c.text.starts_with(NOTE_DELETED) {
                c.text = t.to_string();
                return true;
            }
            return changed;
        }
        if u.deleted {
            return changed; // deleted on the page before it ever arrived
        }
        if (!t.is_empty() || !photo.is_empty()) && !v.comments.iter().any(|c| c.text.trim() == t && c.author == u.author && c.photo == photo) {
            v.comments.push(crate::markup::VpComment { id: u.id.clone(), author: u.author.clone(), date: u.date.clone(), text: t.to_string(), photo });
            changed = true;
        }
        changed
    }

    /// A note written on a clash in the web viewer: the status (when it is a clash status and different) and the text
    /// (added under the comment, never twice). True when something changed.
    pub fn apply_clash_note(&mut self, c: &crate::web::ClashNote) -> bool {
        let kept = !c.id.is_empty() && !c.deleted && self.site_kept.contains(&c.id);
        let photo_gone = !c.photo.is_empty() && self.site_kept.contains(&photo_key(&c.photo));
        let Some(t) = self.clash.tests.iter_mut().find(|t| t.name == c.test) else { return false };
        let Some(r) = t.results.iter_mut().find(|r| r.name == c.result) else { return false };
        let mut changed = false;
        if let Some(st) = ClashStatus::ALL.iter().find(|s| format!("{s:?}").eq_ignore_ascii_case(c.status.trim())) {
            if r.status != *st {
                r.status = *st;
                changed = true;
            }
        }
        if kept {
            return changed;
        }
        // the photo follows its note: a removed, replaced or deleted note takes its old photo out of the gallery
        let keep = if c.deleted || photo_gone { "" } else { c.photo.as_str() };
        if !c.id.is_empty() {
            if let Some(i) = r.note_photos.iter().position(|(id, _)| *id == c.id) {
                if r.note_photos[i].1 != keep {
                    let old = r.note_photos[i].1.clone();
                    r.photos.retain(|p| *p != old);
                    if keep.is_empty() {
                        r.note_photos.remove(i);
                    } else {
                        r.note_photos[i].1 = keep.to_string();
                    }
                    changed = true;
                }
            } else if !keep.is_empty() {
                r.note_photos.push((c.id.clone(), keep.to_string()));
            }
        }
        if !keep.is_empty() && !r.photos.contains(&keep.to_string()) {
            r.photos.push(keep.to_string());
            changed = true;
        }
        let t = c.text.trim();
        // a note of the web viewer already written here (by its id): its line is changed in place
        if let Some(i) = (!c.id.is_empty()).then(|| r.note_ids.iter().position(|(id, _)| *id == c.id)).flatten() {
            let old = r.note_ids[i].1.clone();
            let line = if c.deleted {
                format!("{} {}: {NOTE_DELETED}{}", c.author, c.date, old.split_once(": ").map_or("", |x| x.1))
            } else if t.is_empty() || old.contains(NOTE_DELETED) {
                return changed;
            } else {
                format!("{} {}: {t}", c.author, c.date)
            };
            if line != old && r.comment.contains(&old) {
                r.comment = r.comment.replacen(&old, &line, 1);
                r.note_ids[i].1 = line;
                return true;
            }
            return changed;
        }
        if c.deleted {
            return changed;
        }
        if !t.is_empty() {
            let line = format!("{} {}: {t}", c.author, c.date);
            if !c.id.is_empty() && !r.note_ids.iter().any(|(id, _)| *id == c.id) {
                r.note_ids.push((c.id.clone(), line.clone()));
            }
            if !r.comment.contains(&line) {
                if !r.comment.is_empty() {
                    r.comment.push('\n');
                }
                r.comment.push_str(&line);
                changed = true;
            }
        }
        changed
    }

    /// "Send to ManageBIM" from Revit / AutoCAD / Plant 3D / Navisworks: the add-in writes the model to
    /// %LOCALAPPDATA%\ManageBIM\Inbox\<source>.bimc (atomic write: .tmp + rename).
    /// A new file is added to the scene; one already open and rewritten reloads by itself (live),
    /// keeping the selection, the hidden items and the colors (matching by GUID).
    pub(super) fn scan_inbox(&mut self) {
        let Some(dir) = inbox_dir() else { return };
        let Ok(rd) = std::fs::read_dir(&dir) else { return };
        static STARTED: std::sync::OnceLock<std::time::SystemTime> = std::sync::OnceLock::new();
        let started = *STARTED.get_or_init(|| std::time::SystemTime::now() - std::time::Duration::from_secs(5));
        let loading: HashSet<String> = self.loads.iter().map(|j| j.path.to_lowercase()).collect();
        let loaded: HashMap<String, usize> = self.loaded_models().map(|(i, m)| (m.path.to_lowercase(), i)).collect();
        let mut new_files = Vec::new();
        for e in rd.flatten() {
            let p = e.path();
            if crate::formats::ext_of(&p.to_string_lossy()) != "bimc" {
                continue;
            }
            let ps = p.to_string_lossy().to_string();
            let key = ps.to_lowercase();
            if loading.contains(&key) {
                continue;
            }
            if let Some(&slot) = loaded.get(&key) {
                if self.changed_files.contains(&slot) {
                    self.changed_files.remove(&slot);
                    self.toast(format!("Live update: {}", file_stem(&ps)));
                    self.reload_model(slot, ps);
                }
            } else if file_mtime(&ps).map(|t| t > started).unwrap_or(false) && !self.inbox_seen.contains(&key) {
                // only what arrived after startup (we do not reopen the old sends at every start)
                self.inbox_seen.insert(key);
                new_files.push(ps);
            }
        }
        for p in new_files {
            self.toast(format!("Received: {}", file_stem(&p)));
            let append = self.loaded_models().next().is_some() || !self.loads.is_empty();
            self.open_path(&p, append);
        }
    }
}

/// What a note deleted in the web viewer shows in front of its text in ManageBIM (the note itself stays).
pub const NOTE_DELETED: &str = "[deleted on site] ";

/// An update of an issue sent back by an add-in.
#[derive(Clone, Debug, PartialEq)]
pub struct IssueUpdate {
    pub guid: String,
    pub status: String,
    pub author: String,
    pub date: String,
    pub source: String,
    pub text: String,
    /// a photo from the site: JPEG, base64 (empty = none)
    pub photo: String,
    /// the id of a web viewer note ("" = none) and whether the note was deleted there
    pub id: String,
    pub deleted: bool,
}

/// The lines `UPD <tab> guid <tab> status <tab> author <tab> date <tab> source <tab> text` of an update file.
pub fn parse_issue_updates(text: &str) -> Vec<IssueUpdate> {
    // in one pass: in `C:\\new` (a path, written with two backslashes) the `\n` is not a line break
    let un = |s: &str| {
        let (mut out, mut it) = (String::with_capacity(s.len()), s.chars());
        while let Some(c) = it.next() {
            match c {
                '\\' => match it.next() {
                    Some('n') => out.push('\n'),
                    Some(x) => out.push(x),
                    None => out.push('\\'),
                },
                c => out.push(c),
            }
        }
        out
    };
    text.lines()
        .filter(|l| l.starts_with("UPD\t"))
        .filter_map(|l| {
            let t: Vec<&str> = l.split('\t').collect();
            (t.len() >= 3 && !t[1].trim().is_empty()).then(|| IssueUpdate { photo: String::new(), id: String::new(), deleted: false,
                guid: t[1].trim().to_string(),
                status: t[2].trim().to_string(),
                author: t.get(3).map(|s| un(s)).unwrap_or_default(),
                date: t.get(4).map(|s| s.trim().to_string()).unwrap_or_default(),
                source: t.get(5).map(|s| un(s)).unwrap_or_default(),
                text: t.get(6).map(|s| un(s)).unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_in_a_comment_stays_whole() {
        let u = parse_issue_updates("UPD\tg\tOpen\tMaria\t\tRevit\tsee C:\\\\new\\nline 2\n");
        assert_eq!(u[0].text, "see C:\\new\nline 2");
    }

    /// The answers for a project that is not open are kept, and applied when it is.
    #[test]
    fn updates_for_another_project_wait_for_it() {
        let d = std::env::temp_dir().join(format!("mb_return_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("issue-updates.txt");
        std::fs::write(&file, "MBUPDATES 1\nUPD\tg1\tResolved\tMaria\t2026-12-10\tRevit\tdone\nUPD\tg2\tOpen\tIon\t\tRevit\tno\n").unwrap();
        // no project: nothing is lost, however often it is checked
        let mut none = App::new(vec![]);
        none.scan_issue_updates_in(&d);
        none.scan_issue_updates_in(&d);
        assert!(!file.exists());
        // the project of g1 is opened, and another answer arrives meanwhile
        std::fs::write(&file, "UPD\tg3\tOpen\tAna\t\tNavisworks\tlater\n").unwrap();
        let mut app = App::new(vec![]);
        app.save_viewpoint();
        app.viewpoints[0].issue.guid = "g1".into();
        app.scan_issue_updates_in(&d);
        assert_eq!(app.viewpoints[0].issue.status, "Resolved");
        assert!(app.viewpoints[0].comments.iter().any(|c| c.text == "done"));
        // closed without saving: the answer comes again; a status changed here meanwhile is not put back
        let mut again = App::new(vec![]);
        again.save_viewpoint();
        again.viewpoints[0].issue.guid = "g1".into();
        again.scan_issue_updates_in(&d);
        assert_eq!(again.viewpoints[0].issue.status, "Resolved");
        app.viewpoints[0].issue.status = "Open".into();
        app.scan_issue_updates_in(&d);
        assert_eq!(app.viewpoints[0].issue.status, "Open");
        // saved: it waits no longer
        let saved = app.applied_updates.clone();
        app.forget_updates_in(&d, &saved);
        assert!(app.applied_updates.is_empty());
        let left = std::fs::read_to_string(d.join("issue-updates.waiting")).unwrap();
        assert!(!left.contains("\tg1\t") && left.contains("\tg2\t") && left.contains("\tg3\t"), "{left}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
