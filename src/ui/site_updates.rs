//! The Site updates window: what was written on site in the web viewer (notes, statuses, photos) - where it comes
//! from (the shared folder of the project, the notes files in Downloads), and the clashes and issues it reached, each
//! with its photos and its notes.

use super::*;
use crate::i18n::tr;
use egui_phosphor::regular as P;

use crate::app::SiteItem as Item;

/// A change asked for in the window, done after it is drawn.
enum Change {
    AddNote(Item, String),
    SetNote(Item, usize, String),
    DeletePhoto(Item, usize),
    AddPhoto(Item),
    Clear(Item),
}

/// A delete button: the first click arms it ("Delete?"), the second one deletes.
fn delete_button(ui: &mut egui::Ui, key: egui::Id, label: &str) -> bool {
    let armed_id = armed_id();
    let armed = ui.ctx().data(|d| d.get_temp::<egui::Id>(armed_id)) == Some(key);
    let red = Color32::from_rgb(230, 80, 70);
    let text = if armed {
        crate::theme::icon_job(P::TRASH, tr("Delete?"), 13.0, red)
    } else {
        crate::theme::icon_job(P::TRASH, label, 13.0, ui.visuals().text_color())
    };
    let r = ui.button(text).on_hover_text(tr("Delete"));
    if r.clicked() {
        if armed {
            ui.ctx().data_mut(|d| d.remove::<egui::Id>(armed_id));
            return true;
        }
        ui.ctx().data_mut(|d| d.insert_temp(armed_id, key));
    } else if armed && r.clicked_elsewhere() {
        ui.ctx().data_mut(|d| d.remove::<egui::Id>(armed_id));
    }
    false
}

/// Where the armed delete button is remembered.
fn armed_id() -> egui::Id {
    egui::Id::unique("site_armed")
}

/// A row of the list: what it is, its name, the test / "Issue", the status and its colour, photos, notes.
struct Row {
    it: Item,
    name: String,
    group: String,
    status: String,
    color: Color32,
    photos: usize,
    notes: usize,
}

/// One note of a file from site, as it is shown before the import. `about`: author, date, status, text.
fn preview_note(ui: &mut egui::Ui, on: &str, about: [&String; 4], photo: &str, deleted: bool, here: bool) {
    let [author, date, status, text] = about;
    ui.horizontal(|ui| {
        if !photo.is_empty() {
            super::site_photo(ui, photo, 48.0);
        }
        ui.vertical(|ui| {
            let mut head = format!("{on} · {author} · {}", crate::markup::pretty_date(date));
            if here {
                head = format!("{head} · {}", tr("already in the project"));
            }
            ui.label(RichText::new(head).small().weak());
            if deleted {
                ui.label(RichText::new(tr("deleted on site")).weak());
            } else if !text.is_empty() {
                ui.label(text);
            }
            if !status.is_empty() {
                ui.label(RichText::new(format!("{}: {status}", tr("Status"))).small());
            }
        });
    });
}

/// A clash comment line written by the web viewer import, "<author> <YYYY-MM-DD HH:MM>: <text>", as (header, text);
/// any other line is all text.
fn split_note(line: &str) -> (String, String) {
    let Some(n) = crate::web::note_head(line) else { return (String::new(), line.to_string()) };
    // the 16 bytes of the date are ASCII (checked by note_head)
    let head = &line[..n - 2];
    let (who, date) = head.split_at(head.len() - 16);
    let (who, when) = (who.trim(), crate::markup::pretty_date(date));
    let hdr = if who.is_empty() { when } else { format!("{who} · {when}") };
    (hdr, line[n..].to_string())
}

fn issue_color(s: &str) -> Color32 {
    match s.to_lowercase().as_str() {
        "closed" | "resolved" | "done" => crate::theme::status_ok(),
        "open" | "new" | "active" => crate::theme::status_warn(),
        _ => accent(),
    }
}

/// A small coloured status pill.
fn pill(ui: &mut egui::Ui, text: &str, c: Color32) {
    egui::Frame::new()
        .fill(c.gamma_multiply(0.18))
        .stroke(egui::Stroke::new(1.0_f32, c.gamma_multiply(0.6)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(c));
        });
}

/// A section with a quiet background, used for the sources and the notes.
fn card(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(egui::Stroke::new(1.0_f32, crate::theme::border()))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
}

impl App {
    pub(super) fn site_window(&mut self, ctx: &egui::Context) {
        if !self.site_open {
            ctx.data_mut(|d| {
                d.remove::<egui::Id>(armed_id());
                d.remove::<bool>(egui::Id::unique("site_updates").with("listed"));
            });
            return;
        }
        let mut open = true;
        let id = egui::Id::unique("site_updates");
        // the Downloads folder is read when the window opens and on Refresh, not on every frame
        let mut tab: u8 = ctx.data(|d| d.get_temp(id.with("tab")).unwrap_or(0));
        let mut sel: Option<Item> = ctx.data(|d| d.get_temp(id.with("sel")));
        let mut find: String = ctx.data(|d| d.get_temp(id.with("find")).unwrap_or_default());
        let mut act: Option<Action> = None;
        let mut go_vp: Option<usize> = None;
        let mut import: Vec<String> = Vec::new();
        let mut pick = false;
        let mut sync = false;
        let mut refresh = false;
        let mut change: Option<Change> = None;
        let mut update_page: Option<String> = None;
        // the list of files is made when the window opens; the sync of the shared folder renews it every few seconds
        if !ctx.data(|d| d.get_temp::<bool>(id.with("listed")).unwrap_or(false)) {
            self.refresh_site_files();
            ctx.data_mut(|d| d.insert_temp(id.with("listed"), true));
        }

        // ---- everything that came from site, as rows
        let mut rows: Vec<Row> = Vec::new();
        for (ti, t) in self.clash.tests.iter().enumerate() {
            for (ri, r) in t.results.iter().enumerate() {
                if !r.photos.is_empty() || !r.comment.trim().is_empty() {
                    let [cr, cg, cb] = r.status.color();
                    rows.push(Row {
                        it: Item::Clash(ti, ri),
                        name: r.name.clone(),
                        group: t.name.clone(),
                        status: tr(r.status.label()).to_string(),
                        color: Color32::from_rgb(cr, cg, cb),
                        photos: r.photos.len(),
                        notes: r.comment.lines().filter(|l| !l.trim().is_empty()).count(),
                    });
                }
            }
        }
        for (vi, v) in self.viewpoints.iter().enumerate() {
            if !v.comments.is_empty() {
                rows.push(Row {
                    it: Item::Issue(vi),
                    name: v.name.clone(),
                    group: tr("Issue").to_string(),
                    status: v.issue.status.clone(),
                    color: issue_color(&v.issue.status),
                    photos: v.comments.iter().filter(|c| !c.photo.is_empty()).count(),
                    notes: v
                        .comments
                        .iter()
                        .filter(|c| !c.text.trim().is_empty())
                        .count(),
                });
            }
        }
        let n_clash = rows
            .iter()
            .filter(|r| matches!(r.it, Item::Clash(..)))
            .count();
        let n_issue = rows.len() - n_clash;
        let q = find.trim().to_lowercase();
        let shown: Vec<&Row> = rows
            .iter()
            .filter(|r| match tab {
                1 => matches!(r.it, Item::Clash(..)),
                2 => matches!(r.it, Item::Issue(..)),
                _ => true,
            })
            .filter(|r| {
                q.is_empty()
                    || r.name.to_lowercase().contains(&q)
                    || r.group.to_lowercase().contains(&q)
            })
            .collect();
        if sel.is_some_and(|s| !shown.iter().any(|r| r.it == s)) {
            sel = None;
        }
        if sel.is_none() {
            sel = shown.first().map(|r| r.it);
        }

        let strong = ctx.global_style().visuals.strong_text_color();
        egui::Window::new(crate::theme::icon_job(P::DOWNLOAD_SIMPLE, tr("Site updates"), 15.0, strong))
            .open(&mut open)
            .default_size([900.0, 760.0])
            .min_size([640.0, 420.0])
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                // ---- where the notes come from
                card(ui).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // the shared folder: a dot that says if the notes arrive by themselves
                    let (dot, hint) = match (&self.shared_dir, &self.project_path) {
                        (Some(_), Some(_)) => (crate::theme::status_ok(), tr("Connected: the notes sent into this folder arrive by themselves")),
                        (Some(_), None) => (crate::theme::status_warn(), tr("The folder is kept with the project: save the project (Ctrl+S), or it is forgotten when ManageBIM closes.")),
                        _ => (ui.visuals().weak_text_color(), tr("Not set: choose a OneDrive / Google Drive / network folder, the notes sent into it arrive by themselves")),
                    };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("●").color(dot)).on_hover_text(hint);
                        ui.label(RichText::new(tr("Shared folder")).strong());
                        match &self.shared_dir {
                            Some(d) => {
                                ui.add(egui::Label::new(RichText::new(d).monospace().small()).truncate()).on_hover_text(d.as_str());
                            }
                            None => {
                                ui.label(RichText::new(tr("not set")).weak());
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.shared_dir.is_some() {
                                if ui.button(tr("Change…")).clicked() {
                                    pick = true;
                                }
                                if ui.button(crate::theme::icon_job(P::ARROWS_CLOCKWISE, tr("Sync now"), 13.0, ui.visuals().text_color())).on_hover_text(tr("Read the folder now (it is also read by itself every few seconds)")).clicked() {
                                    sync = true;
                                }
                            } else if ui.button(tr("Choose…")).clicked() {
                                pick = true;
                            }
                        });
                    });
                    let line = if self.shared_dir.is_some() && self.project_path.is_some() && !self.shared.status.is_empty() { self.shared.status.as_str() } else { hint };
                    ui.label(RichText::new(line).small().color(if dot == crate::theme::status_warn() { dot } else { ui.visuals().weak_text_color() }));
                    ui.add_space(6.0);
                    ui.separator();
                    // the files from site: looked at first, imported on a click
                    let waiting = self.site_files.iter().filter(|f| !self.site_done(f)).count();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("Files from site")).strong());
                        let txt = if self.site_files.is_empty() { tr("no notes files").to_string() } else { format!("{} · {} {}", self.site_files.len(), waiting, tr("not imported")) };
                        ui.label(RichText::new(txt).small().weak());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tr("Import file…")).on_hover_text(tr("A page saved with Save HTML, or an older notes file (site-notes-....html / .json)")).clicked() {
                                import.push(String::new());
                            }
                            if ui.button(tr("Refresh")).clicked() {
                                refresh = true;
                            }
                            if let Some(dir) = &self.shared_dir {
                                if ui.button(tr("Update page")).on_hover_text(format!("{} {}", tr("Writes the page for site again, with what is in ManageBIM now:"), std::path::Path::new(dir).join("model.html").display())).clicked() {
                                    update_page = Some(std::path::Path::new(dir).join("model.html").to_string_lossy().to_string());
                                }
                                if ui.button(tr("Open folder")).on_hover_text(dir.as_str()).clicked() {
                                    crate::formats::open_with_system(std::path::Path::new(dir));
                                }
                            }
                        });
                    });
                    if self.site_files.is_empty() && self.shared_dir.is_none() {
                        ui.label(RichText::new(tr("In the web viewer use Send notes (straight into the shared folder) or Save HTML.")).small().weak());
                    }
                    let preview_id = id.with("preview");
                    let mut preview: String = ui.ctx().data(|d| d.get_temp(preview_id)).unwrap_or_default();
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().id_salt(id.with("site files")).max_height(if preview.is_empty() { 120.0 } else { 280.0 }).auto_shrink([false, true]).show(ui, |ui| {
                        for f in &self.site_files {
                            let done = self.site_done(f);
                            let open = preview == f.path;
                            card(ui).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (chip, color) = if done { (tr("Imported"), ui.visuals().weak_text_color()) } else { (tr("New"), accent()) };
                                    egui::Frame::new().stroke(egui::Stroke::new(1.0, color)).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 1)).show(ui, |ui| {
                                        ui.label(RichText::new(chip).small().color(color));
                                    });
                                    let who = f.issues.iter().map(|u| &u.author).chain(f.clashes.iter().map(|c| &c.author)).find(|a| !a.is_empty()).map_or(f.name.as_str(), String::as_str);
                                    ui.label(RichText::new(format!("{who} · {}", f.when())).strong()).on_hover_text(&f.path);
                                    let notes = f.issues.iter().filter(|u| !u.text.is_empty()).count() + f.clashes.iter().filter(|c| !c.text.is_empty()).count();
                                    let photos = f.issues.iter().filter(|u| !u.photo.is_empty()).count() + f.clashes.iter().filter(|c| !c.photo.is_empty()).count();
                                    ui.label(RichText::new(format!("{notes} {} · {photos} {}", tr("notes"), tr("photos"))).small().weak());
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let button = if done { egui::Button::new(tr("Import again")) } else { egui::Button::new(RichText::new(tr("Import")).color(crate::theme::on_accent())).fill(accent()) };
                                        if ui.add(button).clicked() {
                                            import.push(f.path.clone());
                                        }
                                        if ui.selectable_label(open, tr("Preview")).clicked() {
                                            preview = if open { String::new() } else { f.path.clone() };
                                        }
                                    });
                                });
                                if open {
                                    ui.label(RichText::new(&f.path).small().weak());
                                    ui.separator();
                                    for u in &f.issues {
                                        let on = self.viewpoints.iter().find(|v| v.issue.guid == u.guid);
                                        let here = self.site_kept.contains(&u.id) || on.is_some_and(|v| v.comments.iter().any(|c| !u.id.is_empty() && c.id == u.id));
                                        let name = on.map_or(tr("not in this project"), |v| v.name.as_str());
                                        preview_note(ui, name, [&u.author, &u.date, &u.status, &u.text], &u.photo, u.deleted, here);
                                    }
                                    for c in &f.clashes {
                                        let on = self.clash.tests.iter().find(|t| t.name == c.test).and_then(|t| t.results.iter().find(|r| r.name == c.result));
                                        let here = self.site_kept.contains(&c.id) || on.is_some_and(|r| r.note_ids.iter().any(|n| n.0 == c.id));
                                        let name = if on.is_some() { c.result.as_str() } else { tr("not in this project") };
                                        preview_note(ui, name, [&c.author, &c.date, &c.status, &c.text], &c.photo, c.deleted, here);
                                    }
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(preview_id, preview));
                });
                ui.add_space(8.0);

                // ---- filter and search
                ui.horizontal(|ui| {
                    for (k, t, n) in [(0u8, tr("All"), rows.len()), (1, tr("Clashes"), n_clash), (2, tr("Issues"), n_issue)] {
                        if ui.selectable_label(tab == k, format!("{t}  {n}")).clicked() {
                            tab = k;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::TextEdit::singleline(&mut find).hint_text(tr("Search")).desired_width(200.0));
                    });
                });
                ui.add_space(4.0);

                // ---- the list and the chosen item
                let h = ui.available_height().max(240.0);
                ui.horizontal_top(|ui| {
                    let list_w = (ui.available_width() * 0.36).clamp(240.0, 340.0);
                    ui.allocate_ui_with_layout(egui::vec2(list_w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        egui::ScrollArea::vertical().id_salt("site_list").auto_shrink([false, false]).show(ui, |ui| {
                            if shown.is_empty() {
                                ui.add_space(8.0);
                                ui.label(RichText::new(if rows.is_empty() { tr("Nothing from site yet.") } else { tr("Nothing matches the search.") }).weak());
                            }
                            for r in &shown {
                                let on = sel == Some(r.it);
                                let fill = if on { ui.visuals().selection.bg_fill.gamma_multiply(0.45) } else { Color32::TRANSPARENT };
                                let resp = egui::Frame::new()
                                    .fill(fill)
                                    .corner_radius(4.0)
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.add(egui::Label::new(RichText::new(&r.name).strong()).truncate().selectable(false));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let weak = ui.visuals().weak_text_color();
                                                if r.notes > 0 {
                                                    ui.label(crate::theme::icon_job(P::CHAT_TEXT, &r.notes.to_string(), 12.0, weak));
                                                }
                                                if r.photos > 0 {
                                                    ui.label(crate::theme::icon_job(P::CAMERA, &r.photos.to_string(), 12.0, weak));
                                                }
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new("●").small().color(r.color));
                                            ui.label(RichText::new(&r.status).small().color(r.color));
                                            ui.add(egui::Label::new(RichText::new(format!("· {}", r.group)).small().weak()).truncate().selectable(false));
                                        });
                                    })
                                    .response;
                                let resp = ui.interact(resp.rect, id.with(("row", r.name.as_str(), r.group.as_str())), egui::Sense::click());
                                if resp.hovered() && !on {
                                    ui.painter().rect_filled(resp.rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill.gamma_multiply(0.35));
                                }
                                if resp.clicked() {
                                    sel = Some(r.it);
                                }
                                ui.add_space(2.0);
                            }
                        });
                    });
                    ui.separator();

                    // the photos and the notes of the chosen item
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        let Some(it) = sel else {
                            ui.add_space(8.0);
                            ui.label(RichText::new(tr("Choose a clash or an issue on the left.")).weak());
                            return;
                        };
                        let Some(row) = rows.iter().find(|r| r.it == it) else { return };
                        let (photos, notes): (Vec<String>, Vec<(String, String)>) = match it {
                            Item::Clash(ti, ri) => {
                                let r = &self.clash.tests[ti].results[ri];
                                (r.photos.clone(), r.comment.lines().filter(|l| !l.trim().is_empty()).map(split_note).collect())
                            }
                            Item::Issue(vi) => {
                                let v = &self.viewpoints[vi];
                                (
                                    v.comments.iter().filter(|c| !c.photo.is_empty()).map(|c| c.photo.clone()).collect(),
                                    v.comments.iter().filter(|c| !c.text.trim().is_empty()).map(|c| (format!("{} · {}", c.author, crate::markup::pretty_date(&c.date)), c.text.clone())).collect(),
                                )
                            }
                        };
                        // title: name, status, where it belongs, and Show in 3D
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(RichText::new(&row.name).size(16.0).strong()).truncate());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button(crate::theme::icon_job(P::CROSSHAIR, tr("Show in 3D"), 13.0, ui.visuals().text_color())).on_hover_text(tr("Zoom to it in the 3D view")).clicked() {
                                    match it {
                                        Item::Clash(ti, ri) => act = Some(Action::FocusClash(ti, ri)),
                                        Item::Issue(vi) => go_vp = Some(vi),
                                    }
                                }
                                if delete_button(ui, id.with(("all", it)), tr("Delete all")) {
                                    change = Some(Change::Clear(it));
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            pill(ui, &row.status, row.color);
                            ui.label(RichText::new(&row.group).small().weak());
                        });
                        ui.add_space(6.0);

                        // the photo, large, with the thumbnails of the others under it
                        let pid = id.with(("photo", match it { Item::Clash(a, b) => (0, a, b), Item::Issue(v) => (1, v, 0) }));
                        let mut k: usize = ui.ctx().data(|d| d.get_temp(pid).unwrap_or(0)).min(photos.len().saturating_sub(1));
                        let ph = (h * 0.38).clamp(130.0, 300.0);
                        let w = ui.available_width();
                        egui::Frame::new()
                            .fill(ui.visuals().extreme_bg_color)
                            .stroke(egui::Stroke::new(1.0_f32, crate::theme::border()))
                            .corner_radius(6.0)
                            .show(ui, |ui| {
                                ui.set_width(w - 2.0);
                                ui.set_height(ph);
                                ui.centered_and_justified(|ui| match photos.get(k) {
                                    Some(p) => {
                                        super::site_photo_in(ui, p, egui::vec2(w - 24.0, ph - 16.0));
                                    }
                                    None => {
                                        ui.label(crate::theme::icon_job(P::CAMERA_SLASH, tr("No photo from site"), 13.0, ui.visuals().weak_text_color()));
                                    }
                                });
                            });
                        if photos.len() > 1 {
                            ui.add_space(4.0);
                            egui::ScrollArea::horizontal().id_salt(pid.with("thumbs")).max_height(64.0).auto_shrink([false, true]).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    for (i, p) in photos.iter().enumerate() {
                                        let r = super::site_photo(ui, p, 56.0);
                                        let r = ui.interact(r.rect, pid.with(i), egui::Sense::click());
                                        if i == k {
                                            ui.painter().rect_stroke(r.rect.expand(1.5), 4.0, egui::Stroke::new(2.0_f32, accent()), egui::StrokeKind::Middle);
                                        }
                                        if r.clicked() {
                                            k = i;
                                        }
                                    }
                                    ui.label(RichText::new(format!("{} / {}", k + 1, photos.len())).small().weak());
                                });
                            });
                        }
                        ui.ctx().data_mut(|d| d.insert_temp(pid, k));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button(crate::theme::icon_job(P::CAMERA_PLUS, tr("Add photo"), 13.0, ui.visuals().text_color())).clicked() {
                                change = Some(Change::AddPhoto(it));
                            }
                            if !photos.is_empty() && delete_button(ui, pid.with(("del", &photos[k])), tr("Delete photo")) {
                                change = Some(Change::DeletePhoto(it, k));
                            }
                        });
                        ui.add_space(8.0);

                        // the notes, one card each
                        ui.label(RichText::new(format!("{} ({})", tr("Notes"), notes.len())).strong());
                        ui.add_space(2.0);
                        let new_id = pid.with("new");
                        let mut new: String = ui.ctx().data(|d| d.get_temp(new_id)).unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let add = ui.add_enabled(!new.trim().is_empty(), egui::Button::new(tr("Add note"))).clicked();
                                let r = ui.add(egui::TextEdit::singleline(&mut new).hint_text(tr("Write a note…")).desired_width(f32::INFINITY));
                                if add || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !new.trim().is_empty()) {
                                    change = Some(Change::AddNote(it, std::mem::take(&mut new)));
                                }
                            });
                        });
                        ui.ctx().data_mut(|d| d.insert_temp(new_id, new));
                        ui.add_space(4.0);
                        // the note being edited: its number, what it said when Edit was pressed, the text typed so far
                        let edit_id = pid.with("edit");
                        let mut edit: Option<(usize, (String, String), String)> = ui.ctx().data(|d| d.get_temp(edit_id));
                        // a note deleted or moved meanwhile: its place has another one, which must not be overwritten
                        edit = edit.filter(|e| notes.get(e.0) == Some(&e.1));
                        egui::ScrollArea::vertical().id_salt(pid.with("notes")).auto_shrink([false, false]).show(ui, |ui| {
                            if notes.is_empty() {
                                ui.label(RichText::new(tr("No notes")).weak());
                            }
                            for (i, (who, text)) in notes.iter().enumerate() {
                                card(ui).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    let editing = edit.as_ref().is_some_and(|e| e.0 == i);
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(who).small().weak());
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if editing {
                                                return;
                                            }
                                            if delete_button(ui, pid.with(("note", i, who, text)), "") {
                                                change = Some(Change::SetNote(it, i, String::new()));
                                            }
                                            if ui.button(crate::theme::icon_job(P::PENCIL_SIMPLE, "", 13.0, ui.visuals().text_color())).on_hover_text(tr("Edit")).clicked() {
                                                edit = Some((i, (who.clone(), text.clone()), text.clone()));
                                            }
                                        });
                                    });
                                    if let Some((_, _, typed)) = edit.as_mut().filter(|e| e.0 == i) {
                                        ui.add(egui::TextEdit::multiline(typed).desired_rows(2).desired_width(f32::INFINITY));
                                        let typed = typed.clone();
                                        ui.horizontal(|ui| {
                                            if ui.add_enabled(!typed.trim().is_empty(), egui::Button::new(tr("Save"))).clicked() {
                                                change = Some(Change::SetNote(it, i, typed));
                                                edit = None;
                                            }
                                            if ui.button(tr("Cancel")).clicked() {
                                                edit = None;
                                            }
                                        });
                                    } else {
                                        ui.label(text);
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        });
                        ui.ctx().data_mut(|d| match edit {
                            Some(e) => {
                                d.insert_temp(edit_id, e);
                            }
                            None => d.remove::<(usize, (String, String), String)>(edit_id),
                        });
                    });
                });
            });
        ctx.data_mut(|d| {
            d.insert_temp(id.with("tab"), tab);
            d.insert_temp(id.with("find"), find);
            if !open || d.get_temp::<Item>(id.with("sel")) != sel {
                d.remove::<egui::Id>(armed_id());
            }
            match sel {
                Some(s) => {
                    d.insert_temp(id.with("sel"), s);
                }
                None => {
                    d.remove::<Item>(id.with("sel"));
                }
            }
        });
        if refresh {
            self.refresh_site_files();
        }
        if let Some(path) = update_page {
            self.export_web(&path);
        }
        match change {
            Some(Change::AddNote(it, text)) => self.site_add_note(it, &text),
            Some(Change::SetNote(it, k, text)) => self.site_set_note(it, k, &text),
            Some(Change::DeletePhoto(it, k)) => self.site_delete_photo(it, k),
            Some(Change::Clear(it)) => self.site_clear(it),
            Some(Change::AddPhoto(it)) => {
                self.site_target = Some(it);
                self.request_path(Purpose::SitePhoto);
            }
            None => {}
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
        for p in import {
            if p.is_empty() {
                self.request_path(Purpose::ImportSiteNotes);
            } else {
                self.site_import(&p);
            }
        }
        if !open {
            self.site_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_site_note_line_splits_into_who_when_and_text() {
        let (h, t) =
            super::split_note("Ion Pop 2026-12-17 15:27: the duct is 5 cm too low: move it");
        assert!(h.starts_with("Ion Pop · "), "{h}");
        assert_eq!(t, "the duct is 5 cm too low: move it");
        let (h, t) = super::split_note("a plain comment: with a colon");
        assert!(h.is_empty());
        assert_eq!(t, "a plain comment: with a colon");
        assert_eq!(super::split_note("2026-12-17 15:27: x").1, "x");
    }
}
