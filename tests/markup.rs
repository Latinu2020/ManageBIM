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
    bcf_versions_follow_their_schema(&items);
    let b = bcf_zip("Demo", &items);
    std::fs::write(dir.join("r.bcf"), b).unwrap();
    let g = new_guid();
    assert_eq!(g.len(), 36);
    assert_ne!(g, new_guid());
    assert!(now_iso().ends_with('Z'));
}

/// The layout the official XSD asks for, and both versions read back (comments, camera, selection).
fn bcf_versions_follow_their_schema(items: &[ReportItem]) {
    let mut items: Vec<ReportItem> = items.iter().take(1).map(|_| item(1)).collect();
    items[0].selected_guids = vec!["1234567".into(), "0123456789012345678901".into()];
    items[0].comments = vec![VpComment { author: "a".into(), date: now_iso(), text: "check".into(), ..Default::default() }];
    for version in [2u8, 3] {
        let data = bcf_zip_version("Demo", &items, version);
        let zip = bimrust::zip::Archive::parse(data.clone()).unwrap();
        let text = |end: &str| zip.text(zip.names().find(|n| n.ends_with(end)).unwrap()).unwrap();
        let (markup, view, project) = (text("markup.bcf"), text("viewpoint.bcfv"), text("project.bcfp"));
        let v3 = version == 3;
        assert_eq!(zip.names().any(|n| n == "extensions.xml"), v3);
        assert_eq!(project.contains("<ProjectInfo"), v3);
        assert_eq!(markup.contains("</Viewpoints></Topic></Markup>"), v3);
        assert_eq!(view.contains("<AspectRatio>"), v3);
        assert!(view.contains("<Component><AuthoringToolId>1234567</AuthoringToolId></Component>"));
        let t = &parse_bcf(data).unwrap()[0];
        assert_eq!(t.comments.len(), 1, "BCF {version}");
        assert!(t.camera.is_some());
        assert_eq!(t.selected, items[0].selected_guids);
    }
}
