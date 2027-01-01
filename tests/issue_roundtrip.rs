//! The issue round trip: an element fixed in Revit / Navisworks and sent again closes its issue in ManageBIM.
use bimrust::app::*;
use bimrust::clash::ClashStatus;
use bimrust::model::{ElemId, Prop, RawElement, RawModel};
use glam::DVec3;
use std::sync::Arc;

fn cube(c: DVec3) -> Vec<[DVec3; 3]> {
    let p = |x: f64, y: f64, z: f64| c + DVec3::new(x, y, z) * 0.5;
    let q = [
        p(-1., -1., -1.),
        p(1., -1., -1.),
        p(1., 1., -1.),
        p(-1., 1., -1.),
        p(-1., -1., 1.),
        p(1., -1., 1.),
        p(1., 1., 1.),
        p(-1., 1., 1.),
    ];
    let f = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    f.iter().map(|t| [q[t[0]], q[t[1]], q[t[2]]]).collect()
}

fn el(guid: &str, at: DVec3, mark: &str) -> RawElement {
    RawElement {
        name: format!("Duct {guid}"),
        ifc_type: "IfcDuctSegment".into(),
        guid: guid.into(),
        storey: "L1".into(),
        props: vec![Prop {
            group: "Pset".into(),
            name: "Mark".into(),
            value: mark.into(),
        }],
        tris: cube(at),
        colors: vec![],
        default_hidden: false,
    }
}

fn model(els: Vec<RawElement>) -> bimrust::model::Model {
    bimrust::build_model(
        RawModel { lines: None,
            elements: els,
            info: vec![],
            warnings: vec![],
        },
        "mep.ifc",
        DVec3::ZERO,
    )
}

fn app_with_issues(v1: &Arc<bimrust::model::Model>) -> App {
    let mut app = App::new(vec![]);
    app.models.push(Some(v1.clone()));
    // (selected element index, status)
    for (sel, status) in [
        (vec![0u32], "Open"),
        (vec![1], "Open"),
        (vec![2], "In Progress"),
        (vec![1], "Closed"),
        (vec![0, 1], "Open"),
    ] {
        app.save_viewpoint();
        let v = app.viewpoints.last_mut().unwrap();
        v.selected = sel.into_iter().map(|e| ElemId { m: 0, e }).collect();
        v.issue.status = status.into();
    }
    app
}

fn versions() -> (Arc<bimrust::model::Model>, bimrust::model::Model) {
    let v1 = Arc::new(model(vec![
        el("g1", DVec3::new(0., 0., 0.), "A"),
        el("g2", DVec3::new(5., 0., 0.), "B"),
        el("g3", DVec3::new(10., 0., 0.), "C"),
    ]));
    // the new version: g2 moved 300 mm (the fix), g3 got another mark, g1 is untouched
    let v2 = model(vec![
        el("g1", DVec3::new(0., 0., 0.), "A"),
        el("g2", DVec3::new(5.3, 0., 0.), "B"),
        el("g3", DVec3::new(10., 0., 0.), "C2"),
    ]);
    (v1, v2)
}

#[test]
fn issues_whose_elements_changed_are_resolved_with_a_comment() {
    let (v1, v2) = versions();
    let mut app = app_with_issues(&v1);
    let n = app.auto_resolve_issues(0, &v1, &v2);
    let st: Vec<&str> = app
        .viewpoints
        .iter()
        .map(|v| v.issue.status.as_str())
        .collect();
    // untouched element: stays Open; moved: Resolved; only a property changed: stays In Progress;
    // already Closed: untouched; two elements, one of them moved: Resolved
    assert_eq!(st, ["Open", "Resolved", "In Progress", "Closed", "Resolved"]);
    assert_eq!(n, 2);
    let c = &app.viewpoints[1]
        .comments
        .last()
        .expect("the audit comment")
        .text;
    assert!(c.contains("Duct g2 moved 300 mm"), "{c}");
    assert!(app.viewpoints[2]
        .comments
        .last()
        .unwrap()
        .text
        .contains("properties were changed"));
    assert!(app.viewpoints[0].comments.is_empty() && app.viewpoints[3].comments.is_empty());
    // it is a round trip, not a loop: the same two versions again change nothing (the issues are Resolved now)
    assert_eq!(app.auto_resolve_issues(0, &v1, &v2), 0);
}

#[test]
fn an_element_that_left_the_model_resolves_its_issue() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let v2 = model(vec![
        el("g2", DVec3::new(5., 0., 0.), "B"),
        el("g3", DVec3::new(10., 0., 0.), "C"),
    ]); // g1 is gone
    assert_eq!(
        app.auto_resolve_issues(0, &v1, &v2),
        1 + 1,
        "the issues of g1 (alone, and with g2)"
    );
    assert!(app.viewpoints[0]
        .comments
        .last()
        .unwrap()
        .text
        .contains("no longer in the model"));
}

#[test]
fn the_same_version_changes_nothing_and_the_setting_can_turn_it_off() {
    let (v1, v2) = versions();
    let mut app = app_with_issues(&v1);
    let same = model(vec![
        el("g1", DVec3::new(0., 0., 0.), "A"),
        el("g2", DVec3::new(5., 0., 0.), "B"),
        el("g3", DVec3::new(10., 0., 0.), "C"),
    ]);
    assert_eq!(
        app.auto_resolve_issues(0, &v1, &same),
        0,
        "a refresh of an unchanged file"
    );
    app.settings.issues_auto_resolve = false;
    assert_eq!(
        app.auto_resolve_issues(0, &v1, &v2),
        0,
        "the setting is off"
    );
    assert_eq!(app.viewpoints[1].issue.status, "Open");
}

#[test]
fn updates_from_the_add_ins_set_the_status_and_add_the_comment_once() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let guid = app.viewpoints[0].issue.guid.clone();
    // what Navisworks writes: a status (Navisworks "Active" = In Progress) and a comment with a line break
    let file = format!("MBUPDATES 1\nUPD\t{guid}\tIn Progress\tMaria\t2026-12-02T10:00:00\tNavisworks\tRerouting the duct\\nunder the beam\nUPD\tnot-an-issue\tResolved\tMaria\t\tNavisworks\tx\nnoise\n");
    let ups = bimrust::app::parse_issue_updates(&file);
    assert_eq!(ups.len(), 2);
    assert_eq!(ups[0].text, "Rerouting the duct\nunder the beam");
    assert_eq!(
        ups.iter().filter(|u| app.apply_issue_update(u)).count(),
        1,
        "only the known issue changes"
    );
    let v = &app.viewpoints[0];
    assert_eq!(v.issue.status, "In Progress");
    assert!(v
        .comments
        .iter()
        .any(|c| c.text == "Rerouting the duct\nunder the beam" && c.author == "Maria"));
    assert!(v.comments.iter().any(|c| c
        .text
        .starts_with("Status set to In Progress in Navisworks")));
    // the same file read again changes nothing: no duplicated comments
    let n = v.comments.len();
    assert_eq!(ups.iter().filter(|u| app.apply_issue_update(u)).count(), 0);
    assert_eq!(app.viewpoints[0].comments.len(), n);
    // a status that is not ours is ignored, the comment still arrives
    let u = bimrust::app::IssueUpdate { photo: String::new(), id: String::new(), deleted: false,
        guid,
        status: "whatever".into(),
        author: "Ion".into(),
        date: String::new(),
        source: "Revit".into(),
        text: "checked on site".into(),
    };
    assert!(app.apply_issue_update(&u));
    assert_eq!(app.viewpoints[0].issue.status, "In Progress");
}

#[test]
fn site_notes_from_the_web_viewer_reach_the_clashes() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let mut t = ClashTest::new("S vs A".into());
    t.results.push(ClashResult { photos: Vec::new(), note_ids: Vec::new(), note_photos: Vec::new(),
        name: "Clash 3".into(),
        a: ElemId { m: 0, e: 0 },
        b: ElemId { m: 0, e: 1 },
        ga: String::new(),
        gb: String::new(),
        point: [0.0; 3],
        dist: -0.1,
        status: ClashStatus::New,
        assigned: String::new(),
        comment: "Old comment".into(),
        found: String::new(),
        group: String::new(),
        approved_by: String::new(),
        approved_at: String::new(),
        resolved_by: String::new(),
        resolved_at: String::new(),
        b_is_scan: false,
        view: None,
        zone: None,
    });
    app.clash.tests.push(t);
    let file = r#"{"managebim_notes":1,"author":"Ion","notes":[
        {"clash":{"test":"S vs A","result":"Clash 3"},"text":"Columns checked on site","date":"2026-12-02 19:31","author":"","status":""},
        {"clash":{"test":"S vs A","result":"Clash 3"},"text":"","date":"2026-12-02 19:32","author":"Ion","status":"Active"},
        {"clash":{"test":"S vs A","result":"Clash 99"},"text":"no such clash","date":"d","author":"Ion","status":""}]}"#;
    let notes = bimrust::web::parse_clash_notes(file);
    assert_eq!(notes.len(), 3);
    let applied: Vec<bool> = notes.iter().map(|n| app.apply_clash_note(n)).collect();
    assert_eq!(applied, vec![true, true, false]);
    let r = &app.clash.tests.iter().find(|t| &*t.name == "S vs A").unwrap().results[0];
    assert_eq!(r.status, ClashStatus::Active);
    assert_eq!(r.comment, "Old comment\nIon 2026-12-02 19:31: Columns checked on site");
    // the same file imported twice adds nothing
    assert!(!notes.iter().any(|n| app.apply_clash_note(n)));
    // a photo taken in the browser (a real JPEG, as the canvas of the viewer makes it) reaches the clash and can be shown
    let (w, h) = (48u16, 32u16);
    let rgb: Vec<u8> = (0..w as usize * h as usize).flat_map(|k| [(k % 256) as u8, 120, 200]).collect();
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 70).encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb).unwrap();
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg);
    let file = format!(r#"{{"managebim_notes":1,"author":"Ion","notes":[{{"clash":{{"test":"S vs A","result":"Clash 3"}},"text":"","photo":"data:image/jpeg;base64,{b64}","date":"2026-12-17 08:00","author":"Ion","status":""}}]}}"#);
    let notes = bimrust::web::parse_clash_notes(&file);
    assert!(app.apply_clash_note(&notes[0]), "a note with only a photo is applied");
    let r = &app.clash.tests.iter().find(|t| &*t.name == "S vs A").unwrap().results[0];
    assert_eq!(r.photos, vec![b64.clone()]);
    let px = base64::engine::general_purpose::STANDARD.decode(&r.photos[0]).unwrap();
    let (dw, dh, rgba) = bimrust::materials::decode_bytes(&px).expect("the photo decodes for the panel");
    assert_eq!((dw, dh, rgba.len()), (48, 32, 48 * 32 * 4));
    assert!(!notes.iter().any(|n| app.apply_clash_note(n)), "the same photo is not added twice");
}

#[test]
fn a_note_edited_or_deleted_in_the_web_viewer_changes_the_same_comment() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let guid = app.viewpoints[0].issue.guid.clone();
    let send = |app: &mut bimrust::app::App, id: &str, text: &str, deleted: bool| {
        let f = format!(r#"{{"managebim_notes":1,"author":"Ion","notes":[{{"guid":"{guid}","id":"{id}","deleted":{deleted},"text":"{text}","date":"2026-12-02 10:00"}}]}}"#);
        bimrust::web::parse_notes(&f).unwrap().iter().filter(|u| app.apply_issue_update(u)).count()
    };
    let n = app.viewpoints[0].comments.len();
    assert_eq!(send(&mut app, "n1", "first", false), 1);
    assert_eq!(send(&mut app, "n1", "first", false), 0, "the same note twice changes nothing");
    assert_eq!(send(&mut app, "n1", "second", false), 1, "an edit changes the comment, it adds none");
    assert_eq!(app.viewpoints[0].comments.len(), n + 1);
    assert_eq!(app.viewpoints[0].comments[n].text, "second");
    assert_eq!(send(&mut app, "n1", "", true), 1);
    assert_eq!(app.viewpoints[0].comments[n].text, "[deleted on site] second");
    assert_eq!(send(&mut app, "n1", "third", false), 0, "a deleted note is not brought back");
    assert_eq!(send(&mut app, "never-arrived", "x", true), 0, "deleted before it was ever sent");

    // the same for a clash: the line of the note is changed in place
    let mut t = ClashTest::new("S vs A".into());
    t.results.push(ClashResult { photos: Vec::new(), note_ids: Vec::new(), note_photos: Vec::new(), name: "Clash 3".into(), a: ElemId { m: 0, e: 0 }, b: ElemId { m: 0, e: 1 }, ga: String::new(), gb: String::new(), point: [0.0; 3], dist: -0.1, status: ClashStatus::New, assigned: String::new(), comment: "Old".into(), found: String::new(), group: String::new(), approved_by: String::new(), approved_at: String::new(), resolved_by: String::new(), resolved_at: String::new(), b_is_scan: false, view: None, zone: None });
    app.clash.tests.push(t);
    let clash = |app: &mut bimrust::app::App, text: &str, deleted: bool| {
        let f = format!(r#"{{"managebim_notes":1,"author":"Ion","notes":[{{"clash":{{"test":"S vs A","result":"Clash 3"}},"id":"c1","deleted":{deleted},"text":"{text}","date":"2026-12-02 10:00"}}]}}"#);
        bimrust::web::parse_clash_notes(&f).iter().filter(|c| app.apply_clash_note(c)).count()
    };
    assert_eq!(clash(&mut app, "seen", false), 1);
    assert_eq!(clash(&mut app, "seen again", false), 1);
    assert_eq!(app.clash.tests.iter().find(|t| &*t.name == "S vs A").unwrap().results[0].comment, "Old\nIon 2026-12-02 10:00: seen again");
    // edited in ManageBIM (Site updates): who and when stay, and the web note still finds its line
    let ti = app.clash.tests.iter().position(|t| &*t.name == "S vs A").unwrap();
    app.site_set_note(SiteItem::Clash(ti, 0), 1, "mine");
    app.site_set_note(SiteItem::Clash(ti, 0), 0, "");
    assert_eq!(app.clash.tests[ti].results[0].comment, "Ion 2026-12-02 10:00: mine");
    assert_eq!(clash(&mut app, "", true), 1);
    assert_eq!(app.clash.tests[ti].results[0].comment, "Ion 2026-12-02 10:00: [deleted on site] mine");
}

#[test]
fn a_photo_removed_or_replaced_on_site_leaves_no_history_in_managebim() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let guid = app.viewpoints[0].issue.guid.clone();
    let issue = |app: &mut bimrust::app::App, photo: &str, deleted: bool| {
        let f = format!(r#"{{"managebim_notes":1,"author":"Ion","notes":[{{"guid":"{guid}","id":"n1","deleted":{deleted},"text":"wall","photo":"{}","date":"2026-12-02 10:00"}}]}}"#, if photo.is_empty() { String::new() } else { format!("data:image/jpeg;base64,{photo}") });
        bimrust::web::parse_notes(&f).unwrap().iter().filter(|u| app.apply_issue_update(u)).count()
    };
    let n = app.viewpoints[0].comments.len();
    assert_eq!(issue(&mut app, "/9j/AAAA", false), 1);
    assert_eq!(issue(&mut app, "/9j/BBBB", false), 1, "a new photo replaces the old one");
    assert_eq!(app.viewpoints[0].comments[n].photo, "/9j/BBBB");
    assert_eq!(issue(&mut app, "", false), 1, "a removed photo is removed here too");
    assert_eq!(app.viewpoints[0].comments[n].photo, "");
    assert_eq!(app.viewpoints[0].comments.len(), n + 1);

    let mut t = ClashTest::new("S vs A".into());
    t.results.push(ClashResult { photos: Vec::new(), note_ids: Vec::new(), note_photos: Vec::new(), name: "Clash 3".into(), a: ElemId { m: 0, e: 0 }, b: ElemId { m: 0, e: 1 }, ga: String::new(), gb: String::new(), point: [0.0; 3], dist: -0.1, status: ClashStatus::New, assigned: String::new(), comment: String::new(), found: String::new(), group: String::new(), approved_by: String::new(), approved_at: String::new(), resolved_by: String::new(), resolved_at: String::new(), b_is_scan: false, view: None, zone: None });
    app.clash.tests.push(t);
    let clash = |app: &mut bimrust::app::App, photo: &str, deleted: bool| {
        let f = format!(r#"{{"managebim_notes":1,"author":"Ion","notes":[{{"clash":{{"test":"S vs A","result":"Clash 3"}},"id":"c1","deleted":{deleted},"text":"x","photo":"{}","date":"2026-12-02 10:00"}}]}}"#, if photo.is_empty() { String::new() } else { format!("data:image/jpeg;base64,{photo}") });
        bimrust::web::parse_clash_notes(&f).iter().filter(|c| app.apply_clash_note(c)).count()
    };
    let photos = |app: &bimrust::app::App| app.clash.tests.iter().find(|t| &*t.name == "S vs A").unwrap().results[0].photos.clone();
    clash(&mut app, "/9j/AAAA", false);
    clash(&mut app, "/9j/BBBB", false);
    assert_eq!(photos(&app), vec!["/9j/BBBB".to_string()], "the replaced photo is gone from the gallery");
    clash(&mut app, "", false);
    assert!(photos(&app).is_empty(), "a removed photo is gone from the gallery");
    clash(&mut app, "/9j/CCCC", false);
    clash(&mut app, "/9j/CCCC", true);
    assert!(photos(&app).is_empty(), "a deleted note takes its photo with it");
}

#[test]
fn a_status_from_site_comes_in_once() {
    let (v1, _) = versions();
    let mut app = app_with_issues(&v1);
    let guid = app.viewpoints[0].issue.guid.clone();
    let path = std::env::temp_dir().join(format!("mb_site_status_{}.json", std::process::id()));
    let import = |app: &mut App, exported: &str, date: &str, status: &str| {
        let note = format!(
            r#"{{"managebim_notes":1,"exported":"{exported}","author":"Ion","notes":[{{"guid":"{guid}","text":"","date":"{date}","status":"{status}"}}]}}"#
        );
        std::fs::write(&path, note).unwrap();
        app.site_import(&path.to_string_lossy());
        app.viewpoints[0].issue.status.clone()
    };
    assert_eq!(import(&mut app, "1", "2026-12-20 08:00", "Resolved"), "Resolved");
    // opened again in the office; the page is saved again on site with the same status and another note
    app.viewpoints[0].issue.status = "Open".into();
    assert_eq!(import(&mut app, "2", "2026-12-20 08:00", "Resolved"), "Open");
    assert_eq!(import(&mut app, "3", "2026-12-21 09:00", "Resolved"), "Resolved");
    let _ = std::fs::remove_file(&path);
}
