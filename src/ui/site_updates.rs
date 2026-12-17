//! The Site updates window: what was written on site in the web viewer (notes, statuses, photos) - where it comes
//! from (the shared folder of the project, the notes files in Downloads), and the clashes and issues it reached, each
//! with its photo and its notes.

use super::*;
use egui_phosphor::regular as P;

/// One clash or issue that has something from site.
#[derive(Clone, Copy, PartialEq)]
enum Item {
    Clash(usize, usize),
    Issue(usize),
}

/// The notes files of the web viewer in the Downloads folder (name, path), newest first.
fn downloaded_notes() -> Vec<(String, String)> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    let Some(dir) = home.map(|h| std::path::PathBuf::from(h).join("Downloads")) else {
        return Vec::new();
    };
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(std::time::SystemTime, String, String)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let low = name.to_lowercase();
            (low.starts_with("site-notes") && low.ends_with(".json")).then(|| {
                (
                    e.metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH),
                    name,
                    e.path().to_string_lossy().to_string(),
                )
            })
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.0));
    v.into_iter().take(20).map(|(_, n, p)| (n, p)).collect()
}

impl App {
    pub(super) fn site_window(&mut self, ctx: &egui::Context) {
        if !self.site_open {
            return;
        }
        let mut open = true;
        let id = egui::Id::new("site_updates");
        // the Downloads folder is read when the window opens and on Refresh, not on every frame
        let files: Vec<(String, String)> =
            match ctx.data(|d| d.get_temp::<Vec<(String, String)>>(id.with("files"))) {
                Some(f) => f,
                None => {
                    let f = downloaded_notes();
                    ctx.data_mut(|d| d.insert_temp(id.with("files"), f.clone()));
                    f
                }
            };
        let mut tab: u8 = ctx.data(|d| d.get_temp(id.with("tab")).unwrap_or(0));
        let mut sel: Option<Item> = ctx.data(|d| d.get_temp(id.with("sel")));
        let mut act: Option<Action> = None;
        let mut go_vp: Option<usize> = None;
        let mut import: Option<String> = None;
        let mut pick = false;
        let mut sync = false;
        let mut refresh = false;
        egui::Window::new(crate::theme::icon_job(P::DOWNLOAD_SIMPLE, crate::i18n::tr("Site updates"), 15.0, ctx.style().visuals.strong_text_color()))
            .open(&mut open)
            .default_size([760.0, 520.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                // ---- where the notes come from
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Shared folder").strong());
                        match &self.shared_dir {
                            Some(d) => {
                                ui.label(RichText::new(d).monospace().small());
                                if ui.button("Sync now").on_hover_text("Read the folder now (it is also read by itself every few seconds)").clicked() {
                                    sync = true;
                                }
                                if ui.button("Change…").clicked() {
                                    pick = true;
                                }
                            }
                            None => {
                                ui.label(RichText::new("not set").weak());
                                if ui.button("Choose…").on_hover_text("A OneDrive / Google Drive / network folder: the notes sent from the phone into it arrive by themselves").clicked() {
                                    pick = true;
                                }
                            }
                        }
                    });
                    if self.shared_dir.is_some() && self.project_path.is_none() {
                        ui.label(RichText::new("The folder is kept with the project: save the project (Ctrl+S), or it is forgotten when ManageBIM closes.").small().color(crate::theme::status_warn()));
                    } else if !self.shared.status.is_empty() && self.shared_dir.is_some() {
                        ui.label(RichText::new(&self.shared.status).small().weak());
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Notes files in Downloads").strong());
                        if ui.small_button("Refresh").clicked() {
                            refresh = true;
                        }
                        if ui.button("Import file…").on_hover_text("A notes file received by e-mail or chat (site-notes-....json)").clicked() {
                            import = Some(String::new());
                        }
                    });
                    if files.is_empty() {
                        ui.label(RichText::new("None - in the web viewer use Download notes, or Send notes into the shared folder.").small().weak());
                    }
                    for (name, path) in files.iter().take(5) {
                        ui.horizontal(|ui| {
                            let done = self.site_notes_done.contains(name);
                            ui.label(RichText::new(name).small().monospace());
                            if done {
                                ui.label(RichText::new("imported").small().color(crate::theme::status_ok()));
                            } else if ui.small_button("Import").clicked() {
                                import = Some(path.clone());
                            }
                        });
                    }
                });
                ui.add_space(4.0);
                // ---- Browser (everything from site) / Clashes / Issues
                ui.horizontal(|ui| {
                    for (k, t) in ["Browser", "Clashes", "Issues"].into_iter().enumerate() {
                        if ui.selectable_label(tab == k as u8, t).clicked() {
                            tab = k as u8;
                        }
                    }
                });
                ui.separator();
                let mut items: Vec<(Item, String, String, usize)> = Vec::new();
                if tab != 2 {
                    for (ti, t) in self.clash.tests.iter().enumerate() {
                        for (ri, r) in t.results.iter().enumerate() {
                            if !r.photos.is_empty() || !r.comment.trim().is_empty() {
                                items.push((Item::Clash(ti, ri), r.name.clone(), format!("{} · {}", t.name, r.status.label()), r.photos.len()));
                            }
                        }
                    }
                }
                if tab != 1 {
                    for (vi, v) in self.viewpoints.iter().enumerate() {
                        if !v.comments.is_empty() {
                            items.push((Item::Issue(vi), v.name.clone(), format!("Issue · {}", v.issue.status), v.comments.iter().filter(|c| !c.photo.is_empty()).count()));
                        }
                    }
                }
                if sel.is_some_and(|s| !items.iter().any(|i| i.0 == s)) {
                    sel = None;
                }
                if sel.is_none() {
                    sel = items.first().map(|i| i.0);
                }
                let h = ui.available_height().max(200.0);
                ui.columns(2, |cols| {
                    // the list
                    egui::ScrollArea::vertical().id_salt("site_list").max_height(h).auto_shrink([false, false]).show(&mut cols[0], |ui| {
                        if items.is_empty() {
                            ui.label(RichText::new("Nothing from site yet.").weak());
                        }
                        for (it, name, sub, photos) in &items {
                            let r = ui.horizontal(|ui| {
                                let on = sel == Some(*it);
                                let resp = ui.selectable_label(on, RichText::new(name).strong());
                                if *photos > 0 {
                                    ui.label(crate::theme::icon_job(P::CAMERA, &photos.to_string(), 12.0, accent()));
                                }
                                ui.label(RichText::new(sub).small().weak());
                                resp
                            });
                            if r.inner.clicked() {
                                sel = Some(*it);
                            }
                        }
                    });
                    // the photo and the notes of the chosen item
                    let ui = &mut cols[1];
                    let Some(it) = sel else { return };
                    let (photos, notes, status): (Vec<String>, Vec<(String, String)>, String) = match it {
                        Item::Clash(ti, ri) => {
                            let r = &self.clash.tests[ti].results[ri];
                            (r.photos.clone(), r.comment.lines().filter(|l| !l.trim().is_empty()).map(|l| (String::new(), l.to_string())).collect(), r.status.label().to_string())
                        }
                        Item::Issue(vi) => {
                            let v = &self.viewpoints[vi];
                            (v.comments.iter().filter(|c| !c.photo.is_empty()).map(|c| c.photo.clone()).collect(), v.comments.iter().map(|c| (format!("{} {}", c.author, crate::markup::pretty_date(&c.date)), c.text.clone())).collect(), v.issue.status.clone())
                        }
                    };
                    let pid = id.with(("photo", match it { Item::Clash(a, b) => (0, a, b), Item::Issue(v) => (1, v, 0) }));
                    let mut k: usize = ui.ctx().data(|d| d.get_temp(pid).unwrap_or(0)).min(photos.len().saturating_sub(1));
                    let w = ui.available_width();
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_min_height(h * 0.55);
                        ui.set_width(w - 12.0);
                        match photos.get(k) {
                            Some(p) => {
                                ui.vertical_centered(|ui| super::site_photo(ui, p, (w - 24.0).min(h * 0.5)));
                                if photos.len() > 1 {
                                    ui.horizontal(|ui| {
                                        if ui.small_button("◀").clicked() {
                                            k = (k + photos.len() - 1) % photos.len();
                                        }
                                        ui.label(format!("{} / {}", k + 1, photos.len()));
                                        if ui.small_button("▶").clicked() {
                                            k = (k + 1) % photos.len();
                                        }
                                    });
                                }
                            }
                            None => {
                                ui.label(RichText::new("No photo").weak());
                            }
                        }
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(pid, k));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&status).strong());
                        if ui.button("Go to").on_hover_text("Show it in the 3D view").clicked() {
                            match it {
                                Item::Clash(ti, ri) => act = Some(Action::FocusClash(ti, ri)),
                                Item::Issue(vi) => go_vp = Some(vi),
                            }
                        }
                    });
                    egui::ScrollArea::vertical().id_salt("site_notes").auto_shrink([false, false]).show(ui, |ui| {
                        if notes.is_empty() {
                            ui.label(RichText::new("No notes").weak());
                        }
                        for (who, text) in &notes {
                            if !who.trim().is_empty() {
                                ui.label(RichText::new(who).small().weak());
                            }
                            ui.label(text);
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        ctx.data_mut(|d| {
            d.insert_temp(id.with("tab"), tab);
            match sel {
                Some(s) => d.insert_temp(id.with("sel"), s),
                None => d.remove::<Item>(id.with("sel")),
            }
        });
        if refresh || !open {
            ctx.data_mut(|d| d.remove::<Vec<(String, String)>>(id.with("files")));
        }
        if let Some(a) = act {
            self.apply(a);
        }
        if let Some(vi) = go_vp {
            self.restore_viewpoint(vi);
        }
        if pick {
            self.request_path(Purpose::SharedFolder);
        }
        if sync {
            self.site_updates();
        }
        match import.as_deref() {
            Some("") => self.request_path(Purpose::ImportSiteNotes),
            Some(p) => self.handle_path(Purpose::ImportSiteNotes, p.to_string()),
            None => {}
        }
        if !open {
            self.site_open = false;
        }
    }
}
