use bimrust::markup::*;

fn item(i: usize) -> ReportItem {
    let rgb: Vec<u8> = (0..64 * 36).flat_map(|k| [(k % 64 * 4) as u8, 120, 200]).collect();
    ReportItem {
        index: i,
        name: format!("Clash at grid B-{i} <pipe & beam>"),
        description: "Duct crosses the beam\nmove 200 mm up".into(),
        issue: Issue::default(),
        comments: vec![VpComment { id: String::new(), photo: String::new(), author: "reviewer".into(), date: now_iso(), text: "Checked on site".into() }],
        redlines: 3,
        eye: [100.5, 200.25, 12.0],
        dir: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
        fov_deg: 50.0,
        ortho_height: if i.is_multiple_of(2) { Some(20.0) } else { None },
        selected_guids: vec!["2O2Fr$t4X7Zf8NOew3FLOH".into()],
        hidden_guids: vec![],
        image: encode_png(&rgb, 64, 36),
        image_w: 64,
        image_h: 36,
        ..Default::default()
    }
}

#[test]
fn reports_are_written() {
    let items: Vec<ReportItem> = (1..=3).map(item).collect();
    let dir = std::env::temp_dir().join("managebim_reports");
    std::fs::create_dir_all(&dir).unwrap();
    let html = html_report("Demo", &items);
    assert!(html.contains("data:image/png;base64,") && html.contains("&lt;pipe &amp; beam&gt;"));
    std::fs::write(dir.join("r.html"), html).unwrap();
    let thumbs: Vec<(Vec<u8>, u32, u32)> = items.iter().map(|i| (i.image.clone(), 64, 36)).collect();
    let x = xlsx_report("Demo", &items, &thumbs);
    assert_eq!(&x[0..2], b"PK");
    std::fs::write(dir.join("r.xlsx"), x).unwrap();
    let b = bcf_zip("Demo", &items);
    std::fs::write(dir.join("r.bcf"), b).unwrap();
    let g = new_guid();
    assert_eq!(g.len(), 36);
    assert_ne!(g, new_guid());
    assert!(now_iso().ends_with('Z'));
}

/// The structure asked by the schemas of buildingSMART (the two versions differ), and the way back.
#[test]
fn bcf_2_1_and_3_0_follow_their_schemas() {
    use bimrust::markup::{bcf_zip_version, parse_bcf, VpComment};
    let mut it = item(1);
    it.selected_guids = vec!["2O2Fr$t4X7Zf8NOew3FLOH".into(), "revit-unique-id-0001".into()];
    it.issue.priority = String::new();
    it.issue.author = String::new();
    it.comments = vec![VpComment { author: String::new(), date: "yesterday".into(), text: "move <it>".into(), ..Default::default() }];
    for version in [2u8, 3] {
        let data = bcf_zip_version("P", std::slice::from_ref(&it), version);
        if let Ok(dir) = std::env::var("MB_BCF_OUT") {
            std::fs::write(format!("{dir}/v{version}.bcf"), &data).unwrap();
        }
        let zip = bimrust::zip::Archive::parse(data.clone()).unwrap();
        let find = |end: &str| zip.names().find(|n| n.ends_with(end)).cloned().and_then(|n| zip.text(&n));
        let (markup, view) = (find("markup.bcf").unwrap(), find(".bcfv").unwrap());
        assert!(view.contains("<Component><AuthoringToolId>revit-unique-id-0001</AuthoringToolId></Component>"), "{view}");
        assert!(!markup.contains("yesterday") && !markup.contains("<Priority></Priority>") && !markup.contains("<Author></Author>"), "{markup}");
        assert_eq!(find("extensions.xml").is_some(), version == 3);
        assert_eq!(view.contains("<AspectRatio>"), version == 3);
        assert_eq!(markup.contains("</ViewPoint></Viewpoints></Topic></Markup>"), version == 3, "{markup}");
        assert_eq!(find("project.bcfp").unwrap().contains("<ProjectInfo>"), version == 3);
        let t = parse_bcf(data).unwrap().remove(0);
        assert_eq!(t.selected, it.selected_guids, "BCF {version}");
        assert!(t.camera.is_some());
        assert_eq!(t.comments.len(), 1);
        assert_eq!(t.comments[0].text, "move <it>");
    }
}

/// Section planes, colours and several viewpoints in one topic, in both versions, written and read back.
#[test]
fn bcf_keeps_the_sections_the_colours_and_every_view() {
    let wall = "2O2Fr$t4X7Zf8NOew3FLOH".to_string();
    let mut it = item(1);
    it.hidden_guids = vec!["revit-1".into()];
    it.clips = vec![([0.0, 0.0, 3.5], [0.0, 0.0, 1.0]), ([10.0, 0.0, 0.0], [-1.0, 0.0, 0.0])];
    it.colors = vec![([255, 0, 0, 255], vec![wall.clone()]), ([0, 128, 255, 64], vec!["revit-1".into(), "revit-2".into()])];
    it.views = vec![
        BcfView { camera: Some(([1.0, 2.0, 3.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], Some(45.0), 0.0)), selected: vec!["revit-2".into()], ..Default::default() },
        BcfView { camera: Some(([4.0, 5.0, 6.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0], None, 12.5)), hidden: vec![wall.clone()], isolate: true, clips: vec![([0.0, 1.0, 0.0], [0.0, 1.0, 0.0])], ..Default::default() },
    ];
    for version in [2u8, 3] {
        let data = bcf_zip_version("P", std::slice::from_ref(&it), version);
        if let Ok(dir) = std::env::var("MB_BCF_OUT") {
            std::fs::write(format!("{dir}/views{version}.bcf"), &data).unwrap();
        }
        let t = parse_bcf(data).unwrap().remove(0);
        assert_eq!(t.views.len(), 3, "BCF {version}");
        let first = &t.views[0];
        assert_eq!((&first.selected, &first.hidden, &first.clips, &first.colors), (&it.selected_guids, &it.hidden_guids, &it.clips, &it.colors));
        assert!(!first.isolate);
        assert_eq!(t.views[1..], it.views[..], "BCF {version}");
        assert_eq!((t.camera, &t.selected), (first.camera, &first.selected));
        assert_eq!(t.comments.len(), 1, "the comment is written once");
    }
}

/// The planes of a section go to BCF and come back; a plane that is not across an axis is counted, not bent.
#[test]
fn a_section_is_rebuilt_from_its_planes() {
    use bimrust::app::{PlaneDef, Section, SectionMode};
    let on = |dir: u8, offset: f32| PlaneDef { enabled: true, dir, offset };
    let planes = Section { enabled: true, planes: vec![on(0, 3.0), on(1, -2.0), on(5, 4.0)], ..Default::default() };
    let (back, left) = Section::from_planes(&planes.gpu_planes());
    assert_eq!((back.gpu_planes(), left), (planes.gpu_planes(), 0));
    let cube = Section { enabled: true, mode: SectionMode::Box, bmin: [-1.0, -2.0, -3.0], bmax: [4.0, 5.0, 6.0], ..Default::default() };
    let (back, left) = Section::from_planes(&cube.gpu_planes());
    assert!(back.mode == SectionMode::Box && back.bmin == cube.bmin && back.bmax == cube.bmax && left == 0);
    let (back, left) = Section::from_planes(&[glam::Vec4::new(0.7071, 0.7071, 0.0, 1.0)]);
    assert!(!back.enabled && left == 1);
    assert!(!Section::from_planes(&[]).0.enabled);
}

/// The web viewer gets only the last note of a clash, not the whole history.
#[test]
fn only_the_last_site_note_of_a_clash_is_exported() {
    use bimrust::web::last_note;
    assert_eq!(last_note("dd 2026-12-17 15:27: ffff\ndd 2026-12-17 21:08: hghg"), "dd 2026-12-17 21:08: hghg");
    assert_eq!(last_note("Ana Pop 2026-12-17 15:27: old\nIon 2026-12-18 08:00: two\nlines"), "Ion 2026-12-18 08:00: two\nlines");
    assert_eq!(last_note("written by hand\nsecond line"), "written by hand\nsecond line");
    assert_eq!(last_note(""), "");
}

/// The element labels of a 2D drawing go on free paper, with an arrow to the element.
#[test]
fn labels_do_not_sit_on_the_drawing_or_on_each_other() {
    // a wall seen in plan: two faces, 0.3 m apart
    let wall = [("CUT".to_string(), [0.0, 0.0, 0.0, 10.0]), ("CUT".to_string(), [0.3, 0.0, 0.3, 10.0])];
    let mut p = bimrust::app::LabelPlacer::new(&wall, 0.26);
    let mut boxes = Vec::new();
    for _ in 0..3 {
        let (at, lines) = p.place(&[wall[0].1, wall[1].1], 2.0, 0.26);
        let b = [at[0], at[1], at[0] + 2.0, at[1] + 0.2];
        assert!(b[0] > 0.3 || b[2] < 0.0, "a label on the wall: {b:?}");
        assert!(boxes.iter().all(|o: &[f64; 4]| !(b[0] < o[2] && o[0] < b[2] && b[1] < o[3] && o[1] < b[3])), "two labels on each other");
        let l = lines[0];
        assert!(l[0] == 0.0 || l[0] == 0.3, "the arrow starts on the element");
        assert!((l[2] - l[0]).hypot(l[3] - l[1]) < 4.0 * 0.26, "a short arrow: {l:?}");
        // in line with the first label: the same column on this side, or the same row across the wall
        let first = boxes.first().copied().unwrap_or(b);
        assert!([0, 1, 2].iter().any(|&i| (b[i] - first[i]).abs() < 1e-9), "not in line: {b:?} {first:?}");
        boxes.push(b);
    }
}

/// Site updates: the notes and photos of an issue are added, edited and deleted in ManageBIM.
#[test]
fn site_notes_are_added_edited_and_deleted() {
    use bimrust::app::{App, SiteItem};
    let mut app = App::new(vec![]);
    app.save_viewpoint();
    let it = SiteItem::Issue(0);
    app.site_add_note(it, "first");
    app.site_add_note(it, "second");
    app.site_set_note(it, 0, "changed");
    app.site_set_note(it, 1, "");
    let texts: Vec<&str> = app.viewpoints[0].comments.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, ["changed"]);
    let dir = std::env::temp_dir().join(format!("mb_site_photo_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("p.jpg");
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 90).encode(&[120u8; 8 * 8 * 3], 8, 8, jpeg_encoder::ColorType::Rgb).unwrap();
    std::fs::write(&file, jpg).unwrap();
    app.site_add_photo(it, &file.to_string_lossy());
    assert_eq!(app.viewpoints[0].comments.iter().filter(|c| !c.photo.is_empty()).count(), 1);
    app.site_delete_photo(it, 0);
    assert_eq!(app.viewpoints[0].comments.len(), 1);
    app.site_clear(it);
    assert!(app.viewpoints[0].comments.is_empty());
    // a phone photo lies on its side with "turn me right" (EXIF orientation 6) in it: it is stored upright
    let mut jpg = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut jpg, 90);
    enc.add_app_segment(1, b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0").unwrap();
    enc.encode(&[120u8; 16 * 8 * 3], 16, 8, jpeg_encoder::ColorType::Rgb).unwrap();
    std::fs::write(&file, jpg).unwrap();
    app.site_add_photo(it, &file.to_string_lossy());
    use base64::Engine;
    let stored = base64::engine::general_purpose::STANDARD.decode(&app.viewpoints[0].comments[0].photo).unwrap();
    let (w, h, _) = bimrust::materials::decode_bytes(&stored).unwrap();
    assert_eq!((w, h), (8, 16));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Only "author date: " is the head of a note: an hour in a comment typed by hand is not.
#[test]
fn a_note_head_needs_a_date() {
    use bimrust::web::note_head;
    assert_eq!(note_head("Ion Pop 2026-12-17 15:27: too low"), Some("Ion Pop 2026-12-17 15:27: ".len()));
    assert_eq!(note_head("check the wall at 12:30: moved"), None);
    assert_eq!(note_head("plain: text"), None);
}
