//! Export of viewpoints + markups in the Navisworks XML format (nw-exchange-12.0.xsd).
use bimrust::markup::{navis_viewpoints_xml, nw_quaternion, NwView, RedKind, Redline};

// APPDATA is process-global: tests that redirect it must not run in parallel.
/// The settings and the data of the tests stay out of the user's own folders (call it with ENV_LOCK held).
fn test_folders() {
    let d = std::env::temp_dir().join("mb_test_appdata");
    std::env::set_var("APPDATA", &d);
    std::env::set_var("LOCALAPPDATA", d.join("local"));
}

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn rot(q: [f64; 4], v: [f64; 3]) -> [f64; 3] {
    // v' = q v q*  (q = x, y, z, w)
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let m = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
}

fn close(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6)
}

#[test]
fn camera_quaternion_maps_navisworks_axes() {
    // Navisworks camera: looks towards local -Z, up = local +Y
    for (fwd, up) in [([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]), ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]), ([0.6, 0.0, -0.8], [0.8, 0.0, 0.6]), ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0])] {
        let q = nw_quaternion(fwd, up);
        let n = (q.iter().map(|v| v * v).sum::<f64>()).sqrt();
        assert!((n - 1.0).abs() < 1e-9, "unit quaternion");
        assert!(close(rot(q, [0.0, 0.0, -1.0]), fwd), "view direction for {fwd:?}");
        assert!(close(rot(q, [0.0, 1.0, 0.0]), up), "up for {fwd:?}");
    }
}

#[test]
fn xml_contains_camera_section_comments_and_markups() {
    let red = |kind, pts: Vec<[f32; 2]>, text: &str| Redline { kind, pts, color: [255, 0, 0], width: 3.0, text: text.into() };
    let v = NwView {
        name: "Clash <1> & pipe".into(),
        guid: "5d0f2c9e-0000-4000-8000-000000000001".into(),
        eye: [10.0, -5.0, 3.0],
        fwd: [1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        fov_deg: 50.0,
        ortho_height: None,
        aspect: 1.6,
        focal: 8.0,
        near: 0.1,
        far: 500.0,
        scene_min: [0.0; 3],
        scene_max: [50.0, 30.0, 12.0],
        section_box: Some(([1.0, 2.0, 0.0], [5.0, 6.0, 3.0])),
        comments: vec![("ana".into(), "Move the pipe".into(), "2026-11-18T10:20:30Z".into(), "active")],
        redlines: vec![
            red(RedKind::Line, vec![[-0.2, -0.1], [0.2, 0.1]], ""),
            red(RedKind::Arrow, vec![[0.0, 0.0], [0.1, 0.1]], ""),
            red(RedKind::Rect, vec![[-0.1, -0.1], [0.1, 0.1]], ""),
            red(RedKind::Ellipse, vec![[-0.1, -0.1], [0.1, 0.1]], ""),
            red(RedKind::Cloud, vec![[-0.1, -0.1], [0.1, 0.1]], ""),
            red(RedKind::Freehand, (0..200).map(|i| [i as f32 * 0.001, 0.0]).collect(), ""),
            red(RedKind::Text, vec![[0.3, -0.2]], "check <here>"),
        ],
        folder: String::new(),
    };
    let x = navis_viewpoints_xml(&[v], "m");
    assert!(x.starts_with("<?xml") && x.contains("<exchange") && x.trim_end().ends_with("</exchange>"));
    assert!(x.contains("name=\"Clash &lt;1&gt; &amp; pipe\""), "escaped names");
    assert!(x.contains("projection=\"persp\"") && x.contains("<pos3f x=\"10.000000\" y=\"-5.000000\" z=\"3.000000\"/>"));
    assert!(x.contains("mode=\"box\"") && x.contains("<box><box3f><min><pos3f x=\"1.000000\""));
    assert!(x.contains("<comment id=\"1\" status=\"active\"><user>ana</user><body>Move the pipe</body><createddate><date year=\"2026\" month=\"11\" day=\"18\" hour=\"10\" minute=\"20\" second=\"30\"/>"));
    for tag in ["<rlline", "<rlarrow", "<rlellipse", "<rlcloud", "<rltext"] {
        assert!(x.contains(tag), "{tag}");
    }
    assert!(x.contains("<text>check &lt;here&gt;</text>"));
    // y up in Navisworks: the top point of the screen (negative y for us) has a positive y
    assert!(x.contains("<pos2f x=\"0.37500\" y=\"0.40000\"/>"), "text position in Navisworks screen coordinates");
    // the sample file, validated separately with the official schema (tools / manual check)
    let _ = std::fs::write(std::env::temp_dir().join("managebim_navis_test.xml"), &x);
}

// ---- on the real application: export -> import (viewpoints), sets and clash tests
use bimrust::app::*;
use std::sync::Arc;

fn app() -> App {
    let p = |_: f32, _: &str| {};
    let a = bimrust::load_any("samples/Block_A_Architecture_Structure.ifc", &p, None).unwrap();
    let b = bimrust::load_any("samples/Block_A_MEP.ifc", &p, None).unwrap();
    let o = a.center();
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(bimrust::build_model(a, "samples/Block_A_Architecture_Structure.ifc", o))));
    app.models.push(Some(Arc::new(bimrust::build_model(b, "samples/Block_A_MEP.ifc", o))));
    *app.origin.lock().unwrap() = Some(o);
    app
}

#[test]
fn viewpoints_roundtrip_and_sets_clash_export() {
    let dir = std::env::temp_dir().join(format!("mb_nw_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = app();
    app.vp_rect = [0.0, 0.0, 1600.0, 900.0];
    app.cam.eye = [3.0, -12.0, 4.0];
    app.cam.yaw = 1.2;
    app.cam.pitch = -0.3;
    app.cam.focus = 9.0;
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-2.0, -3.0, 0.0];
    app.section.bmax = [4.0, 5.0, 3.0];
    app.save_viewpoint();
    {
        let v = &mut app.viewpoints[0];
        v.name = "Ușă / perete".into();
        v.comment = "Mută ușa 200 mm".into();
        v.issue.status = "In Progress".into();
        v.issue.priority = "High".into();
        v.redlines.push(bimrust::markup::Redline { kind: RedKind::Arrow, pts: vec![[-0.2, -0.1], [0.3, 0.2]], color: [255, 0, 0], width: 3.0, text: String::new() });
        v.redlines.push(bimrust::markup::Redline { kind: RedKind::Text, pts: vec![[0.1, 0.1]], color: [0, 0, 255], width: 2.0, text: "aici".into() });
    }
    let x = dir.join("vp.xml");
    app.export_navis_xml(&x.to_string_lossy());
    app.import_navis_xml(&x.to_string_lossy());
    assert_eq!(app.viewpoints.len(), 2, "imported next to the original");
    let (a, b) = (&app.viewpoints[0], &app.viewpoints[1]);
    assert_eq!(b.name, a.name);
    assert!((b.cam.eye() - a.cam.eye()).length() < 1e-3, "{:?} vs {:?}", b.cam.eye, a.cam.eye);
    assert!((b.cam.fwd() - a.cam.fwd()).length() < 1e-4);
    assert!((b.cam.fov_deg - a.cam.fov_deg).abs() < 1e-3);
    assert!(b.section.enabled && b.section.mode == SectionMode::Box);
    assert!((glam::Vec3::from(b.section.bmin) - glam::Vec3::from(a.section.bmin)).length() < 1e-3);
    assert_eq!(b.comment, a.comment);
    assert_eq!((b.issue.status.as_str(), b.issue.priority.as_str()), ("In Progress", "High"));
    assert_eq!(b.issue.guid, a.issue.guid);
    assert_eq!(b.redlines.len(), 2);
    for (r, s) in a.redlines.iter().zip(&b.redlines) {
        assert_eq!(r.kind, s.kind);
        for (p, q) in r.pts.iter().zip(&s.pts) {
            assert!((p[0] - q[0]).abs() < 1e-3 && (p[1] - q[1]).abs() < 1e-3, "markup position {p:?} {q:?}");
        }
    }
    assert_eq!(b.redlines[1].text, "aici");

    // sets + clash tests
    let doors = app.find(&[SearchRule::new("", "IFC Type", SearchOp::Equals, "IfcDoor", false)]);
    app.sets.push(SelSet { name: "Uși".into(), kind: SetKind::Search(vec![SearchRule::new("", "IFC Type", SearchOp::Equals, "IfcDoor", false), SearchRule::new("", "Level", SearchOp::Equals, "Level 1", true)]) });
    app.sets.push(SelSet { name: "Explicit".into(), kind: SetKind::Explicit(doors.clone()) });
    let (xml, warn) = app.navis_selectionsets_xml();
    assert!(warn.is_empty(), "{warn:?}");
    assert!(xml.contains("name=\"Uși\"") && xml.contains("LcOaSceneBaseClassUserName") && xml.contains("flags=\"74\""));
    assert_eq!(xml.matches("LcOaNodeGuid").count(), doors.len());
    app.clash.tests[0].a = Selector { kind: SelKind::Set, value: "Uși".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.clash.tests[0].tol_mm = 10.0;
    app.export_navis_sets(&dir.join("sets.xml").to_string_lossy());
    app.export_navis_clash(&dir.join("clash.xml").to_string_lossy());
    let c = std::fs::read_to_string(dir.join("clash.xml")).unwrap();
    assert!(c.contains("<batchtest") && c.contains("test_type=\"hard\"") && c.contains("tolerance=\"0.010000\"") && c.contains("lcop_selection_set_tree/Uși"));
    // copies for validation with the Navisworks schema (see the verification report)
    for f in ["vp.xml", "sets.xml", "clash.xml"] {
        let _ = std::fs::copy(dir.join(f), std::env::temp_dir().join(format!("managebim_nw_{f}")));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clashes_to_bcf_and_navisworks_and_bcf_import() {
    let dir = std::env::temp_dir().join(format!("mb_bcf_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    app.cur_test = 0;
    let n = app.clash.tests[0].results.len();
    assert!(n > 0);
    let bcf = dir.join("clashes.bcf");
    app.export_clash_bcf(&bcf.to_string_lossy());
    app.export_clash_navis(&dir.join("clashes.xml").to_string_lossy());
    let topics = bimrust::markup::parse_bcf(std::fs::read(&bcf).unwrap()).unwrap();
    assert_eq!(topics.len(), n, "one topic per open clash");
    assert!(topics.iter().all(|t| t.camera.is_some() && t.selected.len() == 2 && t.title.starts_with("Clash")));
    let x = std::fs::read_to_string(dir.join("clashes.xml")).unwrap();
    assert_eq!(x.matches("<view ").count(), n);
    assert_eq!(x.matches("mode=\"box\"").count(), n, "section box around every clash");
    // import back: the clash elements are found by GUID
    let before = app.viewpoints.len();
    app.import_bcf(&bcf.to_string_lossy());
    assert_eq!(app.viewpoints.len(), before + n);
    // the order of the topics in BCF follows the GUIDs (random): I look for the viewpoint of clash 0
    assert!(app.viewpoints[before..].iter().all(|v| v.selected.len() == 2), "both clashing elements selected");
    let r = &app.clash.tests[0].results[0];
    let v = app.viewpoints[before..].iter().find(|v| v.selected.contains(&r.a) && v.selected.contains(&r.b)).expect("viewpoint for clash 0");
    let p = glam::Vec3::from(r.point);
    assert!(v.cam.fwd().dot((p - v.cam.eye()).normalize()) > 0.99, "camera looks at the clash");
    let _ = std::fs::copy(dir.join("clashes.xml"), std::env::temp_dir().join("managebim_nw_clashes.xml"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn draw_lists_cull_safely() {
    let mut app = app();
    let bb = app.scene_aabb();
    app.cam.fit(&bb);
    let p = app.frame_params(1.6);
    let lists = app.draw_lists(&p, 900.0);
    for (slot, m) in app.loaded_models() {
        let l = &lists[&(slot as u32)];
        let total = m.tri_total() as i32 * 3;
        assert!(l.all.iter().all(|&(f, n)| f >= 0 && n > 0 && f + n <= total), "ranges inside the buffer");
        // full view, nothing hidden: every element is covered
        for e in &m.elements {
            if e.tri_count == 0 {
                continue;
            }
            let f = e.tri_start as i32 * 3;
            assert!(l.all.iter().any(|&(a, n)| f >= a && f < a + n), "element {} drawn", e.name);
        }
    }
    // camera turned around: almost nothing to draw
    let mut away = app.cam;
    away.yaw += std::f32::consts::PI;
    away.eye = (bb.center() + (bb.center() - app.cam.eye())).into();
    app.cam = away;
    let p2 = app.frame_params(1.6);
    let l2 = app.draw_lists(&p2, 900.0);
    let drawn: i32 = l2.values().flat_map(|l| l.all.iter().map(|r| r.1)).sum();
    let full: i32 = lists.values().flat_map(|l| l.all.iter().map(|r| r.1)).sum();
    assert!(drawn < full, "frustum culling: {drawn} < {full}");
}

#[test]
fn ifc_export_roundtrip_keeps_items_guids_and_properties() {
    let mut app = app();
    let path = std::env::temp_dir().join(format!("mb_export_{}.ifc", std::process::id()));
    let p = path.to_string_lossy().to_string();
    app.export_ifc(&p);
    let raw = bimrust::load_any(&p, &|_, _| {}, None).expect("our own IFC reads back");
    let src: Vec<&bimrust::model::Element> = app.loaded_models().flat_map(|(_, m)| m.elements.iter().filter(|e| e.tri_count > 0 && !e.default_hidden)).collect();
    assert_eq!(raw.elements.len(), src.len(), "every item exported");
    let back: std::collections::HashMap<&str, &bimrust::model::RawElement> = raw.elements.iter().map(|e| (e.guid.as_str(), e)).collect();
    let mut checked = 0;
    for e in src.iter().filter(|e| e.guid.len() == 22 && matches!(e.guid.as_bytes()[0], b'0'..=b'3')) {
        let b = back.get(e.guid.as_str()).unwrap_or_else(|| panic!("GUID {} kept", e.guid));
        assert_eq!(b.name, e.name);
        assert_eq!(b.storey, e.storey, "level of {}", e.name);
        assert!(!b.tris.is_empty(), "geometry of {}", e.name);
        // the properties from the IFC sets (not the computed ones) are found again
        for pr in e.props.iter().filter(|p| p.group.starts_with("Pset_")) {
            assert!(b.props.iter().any(|q| q.group == pr.group && q.name == pr.name && q.value == pr.value), "{} / {} = {} on {}", pr.group, pr.name, pr.value, e.name);
        }
        checked += 1;
    }
    assert!(checked > 5, "checked {checked}"); // only valid GUIDs (first character 0-3) are kept as they are
    let _ = std::fs::remove_file(&path);
}

#[test]
fn markups_become_polylines_for_revit_and_navisworks() {
    use bimrust::markup::{redline_polylines, RedKind, Redline};
    let r = |kind, pts: Vec<[f32; 2]>| Redline { kind, pts, color: [255, 0, 0], width: 3.0, text: "Fix".into() };
    let a = [-0.2f32, -0.1];
    let b = [0.3f32, 0.2];
    assert_eq!(redline_polylines(&r(RedKind::Line, vec![a, b])), vec![vec![a, b]]);
    assert_eq!(redline_polylines(&r(RedKind::Arrow, vec![a, b])).len(), 2, "shaft + head");
    let rect = &redline_polylines(&r(RedKind::Rect, vec![a, b]))[0];
    assert_eq!(rect.len(), 5);
    assert_eq!(rect[0], rect[4], "closed rectangle");
    let cloud = &redline_polylines(&r(RedKind::Cloud, vec![a, b]))[0];
    assert!(cloud.len() > 40, "scalloped cloud");
    // the cloud scallops go outside the rectangle, but only slightly
    assert!(cloud.iter().all(|p| p[0] > a[0] - 0.05 && p[0] < b[0] + 0.05 && p[1] > a[1] - 0.05 && p[1] < b[1] + 0.05));
    assert!(redline_polylines(&r(RedKind::Text, vec![a])).is_empty());
}

#[test]
fn ifc_grids_and_levels_give_clash_locations() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/samples/Block_A_Architecture_Structure.ifc")).unwrap();
    // two grids: A (along Y, at x=0) and 1 (along X, at y=0), in the file units
    let unit = if src.contains(".MILLI.") { 1000.0 } else { 1.0 };
    let extra = format!(
        "#900001=IFCCARTESIANPOINT((0.,{n}));\n#900002=IFCCARTESIANPOINT((0.,{p}));\n#900003=IFCCARTESIANPOINT(({n},0.));\n#900004=IFCCARTESIANPOINT(({p},0.));\n\
         #900010=IFCCARTESIANPOINT((0.,0.,0.));\n#900011=IFCAXIS2PLACEMENT3D(#900010,$,$);\n#900012=IFCLOCALPLACEMENT($,#900011);\n\
         #900020=IFCPOLYLINE((#900001,#900002));\n#900021=IFCGRIDAXIS('A',#900020,.T.);\n#900022=IFCPOLYLINE((#900003,#900004));\n#900023=IFCGRIDAXIS('1',#900022,.T.);\n\
         #900030=IFCGRID('3$aaaaaaaaaaaaaaaaaaaa',$,'Grid',$,$,#900012,$,(#900021),(#900023),$);\n",
        n = -50.0 * unit,
        p = 50.0 * unit
    );
    let i = src.rfind("ENDSEC;").unwrap();
    let data = format!("{}{}{}", &src[..i], extra, &src[i..]);
    let raw = bimrust::ifc::load_ifc_bytes(data.into_bytes(), &|_, _| {}).unwrap();
    let grids = &raw.info.iter().find(|(k, _)| k == "~grids").expect("grids read").1;
    assert!(grids.contains("\"A\"") && grids.contains("\"1\""), "{grids}");
    let levels = &raw.info.iter().find(|(k, _)| k == "~levels").expect("levels read").1;
    assert!(levels.contains("Level 1"), "{levels}");
    // the location of a point near the intersection, above the first level
    let g = bimrust::app::GridData {
        grids: vec![("A".into(), glam::Vec3::new(0.0, -50.0, 0.0), glam::Vec3::new(0.0, 50.0, 0.0)), ("1".into(), glam::Vec3::new(-50.0, 0.0, 0.0), glam::Vec3::new(50.0, 0.0, 0.0)), ("2".into(), glam::Vec3::new(-50.0, 6.0, 0.0), glam::Vec3::new(50.0, 6.0, 0.0))],
        levels: vec![("Ground".into(), 0.0), ("Level 1".into(), 3.0)],
    };
    assert_eq!(bimrust::app::grid_location_in(&g, glam::Vec3::new(0.4, 1.0, 3.5)), "A-1 / Level 1");
    assert_eq!(bimrust::app::grid_location_in(&g, glam::Vec3::new(-0.4, 5.0, 1.0)), "A-2 / Ground");
}

#[test]
fn shared_issues_sync_between_two_colleagues() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("mb_shared_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let d = dir.to_string_lossy().to_string();
    let mut a = app();
    let mut b = app();
    a.shared_dir = Some(d.clone());
    b.shared_dir = Some(d.clone());
    // A: an issue with two selected elements and a dimension
    let ids: Vec<_> = (0..2).map(|e| bimrust::model::ElemId { m: 0, e }).collect();
    a.selected = ids.iter().copied().collect();
    a.save_viewpoint();
    a.viewpoints[0].name = "Pipe through beam".into();
    a.viewpoints[0].comment = "move the pipe".into();
    a.shared_sync(true);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "one file per issue");
    // B takes the issue, with the same elements (by GUID) and the same camera
    b.shared_sync(true);
    assert_eq!(b.viewpoints.len(), 1);
    assert_eq!(b.viewpoints[0].name, "Pipe through beam");
    let mut sel = b.viewpoints[0].selected.clone();
    sel.sort();
    assert_eq!(sel, ids);
    assert!((glam::Vec3::from(b.viewpoints[0].cam.eye) - glam::Vec3::from(a.viewpoints[0].cam.eye)).length() < 1e-3);
    // B changes the status -> A sees it
    std::thread::sleep(std::time::Duration::from_millis(20));
    b.viewpoints[0].issue.status = "Resolved".into();
    b.shared_sync(true);
    a.shared_sync(true);
    assert_eq!(a.viewpoints[0].issue.status, "Resolved");
    // B's clock is behind A's: B's next change carries an older stamp, and A still takes it
    b.viewpoints[0].issue.status = "Closed".into();
    b.shared_sync(true);
    let f = std::fs::read_dir(&dir).unwrap().flatten().find(|e| e.path().extension().is_some_and(|x| x == "json")).unwrap().path();
    let mut j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
    j["modified"] = serde_json::json!(1);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&f, j.to_string()).unwrap();
    a.shared_sync(true);
    b.shared_sync(true);
    assert_eq!(a.viewpoints[0].issue.status, "Closed", "a change with an older clock is not lost");
    // A adds a comment while B deletes the issue: A keeps its work as "(my copy)", and B gets it
    a.viewpoints[0].comment = "moved 20 cm up".into();
    b.viewpoints.clear();
    // the deletion gets the same file date as the version A has read (coarse dates: Linux, network folders)
    let seen = std::fs::metadata(&f).unwrap().modified().unwrap();
    b.shared_sync(true);
    std::fs::File::options().write(true).open(&f).unwrap().set_modified(seen).unwrap();
    a.shared_sync(true);
    assert_eq!(a.viewpoints.len(), 1);
    assert!(a.viewpoints[0].name.ends_with("(my copy)") && a.viewpoints[0].comment == "moved 20 cm up", "{}", a.viewpoints[0].name);
    b.shared_sync(true);
    assert_eq!(b.viewpoints.len(), 1, "the copy reaches the colleague");
    // A deletes -> it disappears for B too
    std::thread::sleep(std::time::Duration::from_millis(20));
    a.viewpoints.clear();
    a.shared_sync(true);
    b.shared_sync(true);
    assert!(b.viewpoints.is_empty(), "deletion reaches the colleague");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tools_grids_levels_sections_and_project_roundtrip() {
    use bimrust::app::{generate_grid, grid_dxf, grid_label, SectionMode};
    assert_eq!((grid_label("A", 0), grid_label("A", 25), grid_label("A", 26), grid_label("1", 4)), ("A".into(), "Z".into(), "AA".into(), "5".into()));
    let g = generate_grid([100.0, 200.0], 4, 6.0, "1", 3, 5.0, "A", 2.0);
    assert_eq!(g.len(), 7);
    assert_eq!(g[3].name, "4");
    assert_eq!(g[3].a, [118.0, 198.0]);
    assert_eq!(g[6].name, "C");
    let dxf = grid_dxf(&g, 0.5);
    assert_eq!(dxf.matches("\nLINE\n").count(), 7);
    assert_eq!(dxf.matches("\nCIRCLE\n").count(), 14);
    assert!(dxf.ends_with("EOF\n"));

    let mut app = app();
    // own grids around the model -> the clash location uses them
    let bb = app.scene_aabb();
    let o = app.origin_f64();
    app.user_grids = generate_grid([bb.min.x as f64 + o.x, bb.min.y as f64 + o.y], 3, 5.0, "1", 3, 5.0, "A", 1.0);
    app.use_user_grids = true;
    let loc = app.grid_location(glam::Vec3::new(bb.min.x + 0.2, bb.min.y + 0.3, bb.min.z + 0.5));
    assert!(loc.starts_with("A-1"), "{loc}");
    // section on a level and plan cut
    let levels = app.scene_grids().levels;
    assert!(levels.len() >= 2, "levels from the models");
    app.section_level_box(0);
    assert!(app.section.enabled && app.section.mode == SectionMode::Box);
    assert!((app.section.bmin[2] - (levels[0].1 - 0.01)).abs() < 1e-4 && app.section.bmax[2] < levels[1].1);
    // adjustable margins: the slab below the level included
    app.sec.level_below = 0.3;
    app.section_level_box(0);
    assert!((app.section.bmin[2] - (levels[0].1 - 0.31)).abs() < 1e-4);
    app.section_level_step(1);
    assert_eq!(app.sec.level, Some(1));
    app.section_plan_cut(1, 1.2);
    assert_eq!(app.section.mode, SectionMode::Planes);
    assert!((app.section.planes[0].offset - (levels[1].1 + 1.2)).abs() < 1e-4);
    // own levels + project saved / reopened
    app.level.user = vec![bimrust::app::UserLevel { name: "P0".into(), elev: 0.0 }, bimrust::app::UserLevel { name: "P1".into(), elev: 3.5 }];
    app.level.custom = true;
    app.level.zero = 12.0;
    let path = std::env::temp_dir().join(format!("mb_tools_{}.bimr", std::process::id()));
    let p = path.to_string_lossy().to_string();
    // the settings (Recent list) in a test folder, not in the user's
    test_folders();
    app.save_project(&p);
    let mut b = App::new(vec![]);
    b.load_project(&p);
    // the project state is applied after the models are loaded
    let t0 = std::time::Instant::now();
    while !b.loads.is_empty() && t0.elapsed().as_secs() < 60 {
        b.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    b.poll_jobs();
    assert_eq!(b.user_grids.len(), 6);
    assert!(b.use_user_grids && b.level.custom);
    assert_eq!(b.level.user[1].elev, 3.5);
    assert_eq!(b.level.zero, 12.0);
    let _ = std::fs::remove_file(&path);
    // new project: empty, no start page
    b.new_project();
    assert!(b.blank_project && b.project_path.is_none() && b.loaded_models().next().is_none());
}

#[test]
fn grid_alignment_by_picking_and_rotation() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    use bimrust::app::{transform_grids, UserGrid};
    let mut g = vec![UserGrid { name: "1".into(), a: [10.0, 0.0], b: [10.0, 20.0] }];
    transform_grids(&mut g, [10.0, 0.0], 90.0, [1.0, 2.0]);
    assert!((g[0].a[0] - 11.0).abs() < 1e-9 && (g[0].a[1] - 2.0).abs() < 1e-9);
    assert!((g[0].b[0] - (-9.0)).abs() < 1e-9 && (g[0].b[1] - 2.0).abs() < 1e-9);
    // picking in 3D: the origin, then the direction at 30 degrees -> the rotated grid
    let mut app = app();
    let o = app.origin_f64();
    app.grid_gen.sx = "6".into();
    app.grid_gen.sy = "6".into();
    app.grid_pick = 1;
    app.grid_pick_point(glam::Vec3::new(1.0, 1.0, 0.0));
    assert_eq!(app.grid_pick, 2);
    let a = 30f32.to_radians();
    app.grid_pick_point(glam::Vec3::new(1.0 + 10.0 * a.cos(), 1.0 + 10.0 * a.sin(), 0.0));
    assert_eq!(app.grid_pick, 0);
    assert!((app.grid_gen.angle_deg - 30.0).abs() < 0.02, "{}", app.grid_gen.angle_deg);
    assert_eq!(app.user_grids.len(), 4);
    // grid "A" (the first with a letter) passes through the origin, at 30 degrees
    let ga = app.user_grids.iter().find(|g| &*g.name == "A").unwrap();
    let d = (ga.b[1] - ga.a[1]).atan2(ga.b[0] - ga.a[0]).to_degrees();
    assert!((d - 30.0).abs() < 0.05, "{d}");
    let (ox, oy) = (1.0 + o.x, 1.0 + o.y);
    let cross = (ga.b[0] - ga.a[0]) * (oy - ga.a[1]) - (ga.b[1] - ga.a[1]) * (ox - ga.a[0]);
    assert!(cross.abs() < 1e-3, "axis A through the picked origin");
}

/// Demo project for visual checking (run manually): cargo test --release --test navis_xml demo_grid_project -- --ignored
#[test]
#[ignore = "manual demo project for visual checking"]
fn demo_grid_project() {
    let mut app = app();
    let bb = app.scene_aabb();
    let o = app.origin_f64();
    app.grid_gen.origin = [bb.min.x as f64 + o.x, bb.min.y as f64 + o.y];
    app.grid_gen.sx = format!("4x{:.3}", (bb.size().x as f64 / 4.0).max(1.0));
    app.grid_gen.sy = format!("2x{:.3}", (bb.size().y as f64 / 2.0).max(1.0));
    app.generate_user_grid();
    app.grid_ext = 3.0;
    app.cam.fit(&bb);
    let out = std::env::var("MB_DEMO_PROJECT").unwrap_or_else(|_| std::env::temp_dir().join("mb_demo_grid.bimr").to_string_lossy().to_string());
    test_folders();
    let abs = |p: &str| std::fs::canonicalize(p).unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let mut pf = app.project_file();
    pf.models = vec![abs("samples/Block_A_Architecture_Structure.ifc"), abs("samples/Block_A_MEP.ifc")];
    std::fs::write(&out, serde_json::to_string_pretty(&pf).unwrap()).unwrap();
}

#[test]
fn bimd_holds_project_and_models_in_one_file() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let mut a = app();
    a.save_viewpoint();
    a.viewpoints[0].name = "Check duct".into();
    a.user_grids = bimrust::app::generate_grid([0.0, 0.0], 2, 5.0, "1", 2, 5.0, "A", 1.0);
    a.use_user_grids = true;
    let path = std::env::temp_dir().join(format!("mb_pub_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    let msg = a.publish_bimd(&p).unwrap();
    assert!(msg.contains("2 models"), "{msg}");
    // opened on "another PC": without the source files, only .bimd
    let mut b = App::new(vec![]);
    b.open_bimd(&p);
    let t0 = std::time::Instant::now();
    while !b.loads.is_empty() && t0.elapsed().as_secs() < 60 {
        b.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    b.poll_jobs();
    let count = |x: &App| x.loaded_models().map(|(_, m)| m.elements.len()).sum::<usize>();
    assert_eq!(count(&b), count(&a), "every element back");
    assert!(b.loaded_models().all(|(_, m)| m.path.to_lowercase().ends_with(".bimc")), "models from inside the .bimd");
    assert_eq!(b.viewpoints.len(), 1);
    assert_eq!(b.viewpoints[0].name, "Check duct");
    assert_eq!(b.user_grids.len(), 4);
    assert_eq!(b.bimd_path.as_deref(), Some(p.as_str()), "Save goes back into the .bimd");
    assert!(b.project_path.is_none());
    let _ = std::fs::remove_file(&path);
}

/// Runs the application's own loop until the .bimd job and the model loads it starts are done.
fn finish_bimd_jobs(a: &mut bimrust::app::App) {
    let t0 = std::time::Instant::now();
    while (!a.bimd_jobs.is_empty() || !a.loads.is_empty()) && t0.elapsed().as_secs() < 60 {
        a.poll_bimd_jobs();
        a.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    a.poll_jobs();
}

// The window opens and publishes .bimd files on a background thread: the same must hold there.
#[test]
fn bimd_opened_in_the_window_saves_back_into_the_bimd() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let mut a = app();
    let typed = std::env::temp_dir().join(format!("mb_pub_bg_{}", std::process::id()));
    let path = typed.with_extension("bimd");
    let p = path.to_string_lossy().to_string();

    // published from a name typed without the extension
    a.publish_bimd_bg(&typed.to_string_lossy());
    finish_bimd_jobs(&mut a);
    assert_eq!(a.bimd_path.as_deref(), Some(p.as_str()), "the file that was really written");
    assert!(a.settings.recent.contains(&p), "published file in Recent");

    let mut b = App::new(vec![]);
    b.open_path(&p, false);
    finish_bimd_jobs(&mut b);
    assert!(b.loaded_models().next().is_some(), "models loaded");
    assert_eq!(b.bimd_path.as_deref(), Some(p.as_str()), "Save goes back into the .bimd");
    assert!(b.project_path.is_none(), "not into the unpacked copy");
    assert!(b.settings.recent.contains(&p), "opened file in Recent");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_publish_that_ends_after_the_project_closed_does_not_take_the_save_target() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let mut a = app();
    let path = std::env::temp_dir().join(format!("mb_pub_closed_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    a.publish_bimd_bg(&p);
    a.close_to_start(); // closed before the window has seen the end of the publish
    finish_bimd_jobs(&mut a);
    assert!(path.is_file(), "the publish itself still finishes");
    assert_eq!(a.bimd_path, None, "Save of the next project must not overwrite this file");
    assert!(a.settings.recent.contains(&p), "still listed in Recent");
    let _ = std::fs::remove_file(&path);
}

// "Save and close": the window may not go away while the file is still being written
#[test]
fn closing_waits_for_the_publish_to_be_written() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let mut a = app();
    let path = std::env::temp_dir().join(format!("mb_pub_exit_{}.bimd", std::process::id()));
    a.publish_bimd_bg(&path.to_string_lossy());
    assert!(a.wait_bimd_publish());
    assert!(path.is_file(), "written before the call returns");
    assert!(a.bimd_jobs.is_empty());
    let _ = std::fs::remove_file(&path);

    // a publish that fails keeps the window open
    a.publish_bimd_bg(&std::env::temp_dir().join("mb_no_such_folder").join("x.bimd").to_string_lossy());
    assert!(!a.wait_bimd_publish());
}

#[test]
fn start_page_actions_ask_before_closing_an_open_project() {
    use bimrust::app::StartAction;
    let mut a = app();
    a.show_start = true;
    a.start_action(StartAction::New);
    assert!(a.confirm_start, "an open project asks to save first");
    assert!(a.loaded_models().next().is_some(), "nothing closed yet");
    let pending = a.start_pending.clone().unwrap();
    a.run_start_action(pending);
    assert!(a.blank_project && !a.show_start && a.loaded_models().next().is_none());
    // no project open: the action is done directly
    let mut b = App::new(vec![]);
    b.start_action(StartAction::New);
    assert!(!b.confirm_start && b.blank_project);
}

#[test]
fn grids_import_back_from_dxf() {
    use bimrust::app::{generate_grid, grid_dxf};
    let g = generate_grid([1000.0, 2000.0], 3, 7.5, "1", 2, 6.0, "A", 1.5);
    let path = std::env::temp_dir().join(format!("mb_grid_imp_{}.dxf", std::process::id()));
    std::fs::write(&path, grid_dxf(&g, 0.5)).unwrap();
    let r = bimrust::formats::grids_from_cad(&path.to_string_lossy(), None).unwrap();
    assert_eq!(r.layer, "GRID");
    assert_eq!(r.grids.len(), 5, "{:?}", r.grids.iter().map(|x| &x.0).collect::<Vec<_>>());
    for a in &g {
        let b = r.grids.iter().find(|x| x.0 == a.name).unwrap_or_else(|| panic!("axis {} with its tag", a.name));
        let close = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-3;
        assert!((close(a.a, b.1) && close(a.b, b.2)) || (close(a.a, b.2) && close(a.b, b.1)), "{} position", a.name);
    }
    // another layer picked manually
    assert!(bimrust::formats::grids_from_cad(&path.to_string_lossy(), Some("GRID_TAGS")).is_err());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn relocate_model_point_to_point_and_rotate() {
    use bimrust::app::XformMode;
    let mut a = app();
    // base_models = the loaded models (as after loading), so the transforms can be redone
    a.base_models = a.models.clone();
    while a.model_xf.len() < a.models.len() {
        a.model_xf.push(Default::default());
    }
    let id = bimrust::model::ElemId { m: 0, e: 0 };
    let before = a.models[0].as_ref().unwrap().aabb;
    a.xform_start(XformMode::Move, false);
    a.xform_point(glam::Vec3::new(0.0, 0.0, 0.0), glam::Vec3::Z, id);
    a.xform_point(glam::Vec3::new(10.0, -5.0, 2.0), glam::Vec3::Z, id);
    assert!(a.xform.is_none());
    let after = a.models[0].as_ref().unwrap().aabb;
    assert!((after.min - before.min - glam::Vec3::new(10.0, -5.0, 2.0)).length() < 1e-3, "moved by the picked vector");
    // 90 degree rotation around a point: the point stays in place
    let p = before.center() + glam::Vec3::new(10.0, -5.0, 2.0);
    a.xform_start(XformMode::Rotate, false);
    a.xform_point(p, glam::Vec3::Z, id);
    a.xform_point(p + glam::Vec3::X, glam::Vec3::Z, id);
    a.xform_point(p + glam::Vec3::Y, glam::Vec3::Z, id);
    assert!((a.model_xf[0].rot_z - 90.0).abs() < 1e-3, "{}", a.model_xf[0].rot_z);
    let c = a.models[0].as_ref().unwrap().aabb.center();
    assert!((c.truncate() - p.truncate()).length() < 1e-2, "rotated about the picked pivot");
}

#[test]
fn clash_matrix_counts_pairs_of_models() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    let n = app.clash.tests[0].results.len();
    assert!(n > 0);
    app.clash.tests[0].results[0].status = bimrust::clash::ClashStatus::Resolved;
    let m = app.clash_matrix();
    assert_eq!(m.models, vec!["Block_A_Architecture_Structure".to_string(), "Block_A_MEP".to_string()]);
    let c = m.get(1, 0);
    assert_eq!(c[0] + c[1] + c[2], n);
    assert_eq!(c[2], 1, "the resolved one");
    let p = std::env::temp_dir().join(format!("mb_matrix_{}.xlsx", std::process::id()));
    app.export_clash_matrix(&p.to_string_lossy());
    let rows = bimrust::tables::xlsx_rows(std::fs::read(&p).unwrap()).unwrap();
    assert!(rows.iter().any(|r| r.first().map(|s| s == "Block_A_Architecture_Structure").unwrap_or(false)));
    let _ = std::fs::remove_file(&p);
}

// Models that are still loading are not in the project yet: a Save then would write it without them
#[test]
fn saving_while_the_models_load_does_not_touch_the_bimd() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_pub_early_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    app().publish_bimd(&p).unwrap();
    let before = std::fs::read(&path).unwrap();

    let mut b = App::new(vec![]);
    b.open_bimd(&p); // the loads have started, none has arrived
    assert!(!b.loads.is_empty());
    assert!(b.publish_bimd(&p).is_err());
    b.publish_bimd_bg(&p);
    assert!(b.bimd_jobs.is_empty(), "no publish was started");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the file is untouched");

    finish_bimd_jobs(&mut b);
    b.publish_bimd(&p).unwrap();
    let backup = bimrust::app::bimd_backup(&p).unwrap();
    assert_eq!(std::fs::read(&backup).unwrap(), before, "the previous file is kept in the application's folder");
    assert!(!std::path::Path::new(&format!("{p}.bak")).exists(), "nothing is left beside the file");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&backup);
}

#[test]
fn a_bimd_that_finishes_opening_late_does_not_replace_the_project_in_use() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_pub_late_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    app().publish_bimd(&p).unwrap();

    let mut b = App::new(vec![]);
    b.open_bimd_bg(&p);
    b.close_to_start(); // the user moved on before the file was unpacked
    finish_bimd_jobs(&mut b);
    assert!(b.loaded_models().next().is_none(), "the late .bimd did not load over it");
    assert_eq!(b.bimd_path, None);
    let _ = std::fs::remove_file(&path);
}

// "Save and close" while an earlier Save is still being written: the changes made since must reach the file
#[test]
fn leaving_waits_for_the_running_publish_and_saves_again() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_pub_leave_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    let mut a = app();
    a.publish_bimd(&p).unwrap(); // from now on Save goes into this file
    assert!(a.save_now(), "a publish is running");
    a.save_viewpoint();
    a.viewpoints[0].name = "late".into();
    assert!(a.save_before_leaving());
    assert!(a.wait_bimd_publish());

    let mut b = App::new(vec![]);
    b.open_bimd(&p);
    finish_bimd_jobs(&mut b);
    assert_eq!(b.viewpoints.first().map(|v| v.name.as_str()), Some("late"));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(bimrust::app::bimd_backup(&p).unwrap());
}

// A .bimr saved while its models load, or into a folder that does not exist: it says so, and "Save and close" stays
#[test]
fn a_project_that_is_not_saved_keeps_the_window_open() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_save_{}.bimr", std::process::id()));
    let p = path.to_string_lossy().to_string();
    let mut a = app();
    a.bimd_path = Some("old.bimd".into());
    assert!(a.save_project(&p));
    assert_eq!(a.bimd_path, None, "Save As: the next Save goes into the new file");
    // also when a publish started before it ends after it
    let d = path.with_extension("bimd");
    assert!(a.publish_bimd_bg(&d.to_string_lossy()));
    assert!(a.save_project(&p));
    assert!(a.wait_bimd_publish());
    assert_eq!(a.bimd_path, None);
    let _ = std::fs::remove_file(&d);
    let before = std::fs::read(&path).unwrap();

    let mut b = App::new(vec![]);
    b.load_project(&p);
    assert!(!b.loads.is_empty());
    assert!(!b.save_project(&p), "still loading");
    assert_eq!(std::fs::read(&path).unwrap(), before);

    a.project_path = Some(std::env::temp_dir().join("mb_no_such_folder").join("x.bimr").to_string_lossy().to_string());
    assert!(!a.save_before_leaving(), "could not be written");
    let _ = std::fs::remove_file(&path);
}

// A model whose file is not there (a network drive that is off) stays in the project when it is saved
#[test]
fn a_model_that_does_not_load_is_not_lost_on_save() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_missing_{}.bimr", std::process::id()));
    let p = path.to_string_lossy().to_string();
    let gone = std::env::temp_dir().join("mb_no_such_folder").join("gone.ifc").to_string_lossy().to_string();
    let mut a = app();
    assert!(a.save_project(&p));
    let json = || -> serde_json::Value { serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap() };
    let mut v = json();
    v["models"][0] = gone.clone().into();
    v["models_rel"][0] = "sub/gone.ifc".into();
    std::fs::write(&path, v.to_string()).unwrap();

    let mut b = App::new(vec![]);
    b.load_project(&p);
    finish_bimd_jobs(&mut b);
    assert!(b.save_project(&p) && b.save_project(&p));
    assert_eq!(json()["models"][0], gone, "still in the project");
    assert_eq!(json()["models_rel"][0], "sub/gone.ifc", "found again on another computer");
    let d = path.with_extension("bimd").to_string_lossy().to_string();
    assert!(b.publish_bimd(&d).unwrap_err().contains("gone.ifc"), "a .bimd would lose it");
    b.remove_model(0); // taken out on purpose
    assert!(b.publish_bimd(&d).is_ok());
    for f in [&p, &d, &format!("{p}.bak")] {
        let _ = std::fs::remove_file(f);
    }
}

#[test]
fn the_previous_bimd_is_never_lost() {
    use bimrust::app::{bimd_backup, replace_keeping_backup};
    let d = std::env::temp_dir().join(format!("mb_backup_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (new, path, bak) = (d.join("p.part"), d.join("p.bimd"), d.join("kept").join("p.bak"));
    std::fs::write(&path, b"old").unwrap();
    // the new file cannot take its place (it is not there): the old one is put back
    assert!(replace_keeping_backup(&new, &path, &bak).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    // no copy possible (a file where the folder should be): nothing is replaced
    std::fs::write(&new, b"new").unwrap();
    std::fs::write(d.join("file"), b"").unwrap();
    assert!(replace_keeping_backup(&new, &path, &d.join("file").join("p.bak")).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    // the normal case
    replace_keeping_backup(&new, &path, &bak).unwrap();
    assert_eq!((std::fs::read(&path).unwrap(), std::fs::read(&bak).unwrap()), (b"new".to_vec(), b"old".to_vec()));
    // the copy of an old file counts as new; a copy older than 30 days goes
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::SystemTime::UNIX_EPOCH).unwrap();
    std::fs::write(&new, b"newer").unwrap();
    replace_keeping_backup(&new, &path, &bak).unwrap();
    let stale = bak.with_file_name("stale.bak");
    std::fs::write(&stale, b"").unwrap();
    std::fs::File::options().write(true).open(&stale).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(31 * 86_400)).unwrap();
    bimrust::app::prune_backups(bak.parent().unwrap());
    assert!(bak.is_file() && !stale.exists());
    // the same name in two folders
    let at = |f: &str| bimd_backup(&d.join(f).join("p.bimd").to_string_lossy());
    assert_ne!(at("a"), at("b"));
    let _ = std::fs::remove_dir_all(&d);
}

// The coordination objects are not packed in a .bimd (their model is rebuilt): opening must not look for it
#[test]
fn a_bimd_with_coordination_objects_opens() {
    use bimrust::coord_objects::{CoordKind, CoordObject};
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let path = std::env::temp_dir().join(format!("mb_pub_coord_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    let mut a = App::new(vec![]);
    a.open_path("samples/Block_A_Architecture_Structure.ifc", true);
    finish_bimd_jobs(&mut a);
    a.coord_objects.push(CoordObject::new(1, CoordKind::Clearance, glam::Vec3::ZERO, glam::Vec3::ONE, 1));
    a.rebuild_coord_model();
    a.publish_bimd(&p).unwrap();

    let mut b = App::new(vec![]);
    b.open_bimd(&p);
    finish_bimd_jobs(&mut b);
    assert_eq!(b.bimd_path.as_deref(), Some(p.as_str()), "{:?}", b.log.last());
    assert_eq!(b.coord_objects.len(), 1);
    assert_eq!(b.loaded_models().count(), 2, "the IFC and the coordination objects");
    let _ = std::fs::remove_file(&path);
}

// A .bimd whose unpacking stopped half way (no temporary file left as the real one), and the folders nobody uses
#[test]
fn unpacked_folders_are_whole_and_old_ones_are_deleted() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let root = bimrust::app::published_dir().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    let mk = |n: &str, mark: bool| {
        let d = root.join(n);
        std::fs::create_dir_all(&d).unwrap();
        if mark {
            std::fs::write(d.join("unpacked.mark"), "").unwrap();
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(31 * 86_400);
            std::fs::File::options().write(true).open(d.join("unpacked.mark")).unwrap().set_modified(old).unwrap();
        }
        d
    };
    let (old, unknown) = (mk("old-1", true), mk("older-version-2", false));
    let path = std::env::temp_dir().join(format!("mb_pub_clean_{}.bimd", std::process::id()));
    let p = path.to_string_lossy().to_string();
    app().publish_bimd(&p).unwrap();
    let mut b = App::new(vec![]);
    b.open_bimd(&p);
    finish_bimd_jobs(&mut b);
    assert!(!old.exists() && unknown.exists(), "only a folder known to belong to a .bimd is deleted");
    let m = std::path::PathBuf::from(&b.loaded_models().next().unwrap().1.path);
    let dir = m.parent().unwrap().parent().unwrap().to_path_buf();
    assert!(dir.starts_with(&root) && dir.join("unpacked.mark").is_file());
    // saved as a .bimr, the project reads its models from here: the folder is kept for good
    let bimr = path.with_extension("bimr");
    assert!(b.save_project(&bimr.to_string_lossy()));
    assert!(!dir.join("unpacked.mark").exists());
    let mut c = App::new(vec![]);
    c.open_bimd(&p);
    finish_bimd_jobs(&mut c);
    assert!(!dir.join("unpacked.mark").exists(), "also after the .bimd is opened again");
    for f in [&path, &bimr] {
        let _ = std::fs::remove_file(f);
    }
}

// A colleague saved the same file meanwhile: Save asks instead of replacing it
#[test]
fn save_asks_when_the_file_changed_on_the_disk() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    test_folders();
    let base = std::env::temp_dir().join(format!("mb_both_{}", std::process::id()));
    let later = |p: &std::path::Path| {
        let t = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
    };
    // .bimr
    let f = base.with_extension("bimr");
    let p = f.to_string_lossy().to_string();
    assert!(app().save_project(&p));
    let mut a = App::new(vec![]);
    a.load_project(&p);
    finish_bimd_jobs(&mut a);
    assert!(a.save_now() && a.save_now(), "its own saves do not count");
    later(&f);
    assert!(!a.save_before_leaving() && a.confirm_overwrite);
    a.disk_stamp = None; // "Replace it"
    assert!(a.save_now());
    // .bimd
    let f2 = base.with_extension("bimd");
    let p2 = f2.to_string_lossy().to_string();
    app().publish_bimd(&p2).unwrap();
    let mut b = App::new(vec![]);
    b.open_bimd_bg(&p2);
    finish_bimd_jobs(&mut b);
    assert!(b.save_now() && b.wait_bimd_publish() && b.save_now() && b.wait_bimd_publish());
    later(&f2);
    let before = std::fs::read(&f2).unwrap();
    assert!(!b.save_now() && b.confirm_overwrite && b.bimd_jobs.is_empty());
    assert_eq!(std::fs::read(&f2).unwrap(), before);
    for f in [&f, &f2] {
        let _ = std::fs::remove_file(f);
        let _ = std::fs::remove_file(bimrust::formats::backup_path(f));
    }
}

/// Notes sent from the web viewer into the shared folder are applied by themselves, with their photo, and only once:
/// a status changed here afterwards is not put back by the same file, also after the project is saved and reopened.
#[test]
fn site_notes_in_the_shared_folder_are_applied_once() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("mb_site_notes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = app();
    a.shared_dir = Some(dir.to_string_lossy().to_string());
    a.save_viewpoint();
    a.viewpoints[0].issue.guid = "11111111-2222".into();
    // a tiny JPEG (only the start marker is checked) and a fake one, which is dropped
    use base64::Engine;
    let jpg = base64::engine::general_purpose::STANDARD.encode([0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10]);
    let notes = format!(
        r#"{{"managebim_notes":1,"author":"Ion","notes":[
        {{"guid":"11111111-2222","text":"crack in the slab","photo":"data:image/jpeg;base64,{jpg}","date":"2026-12-16 09:00","author":"","status":""}},
        {{"guid":"11111111-2222","text":"","photo":"data:image/png;base64,AAAA","date":"2026-12-16 09:01","author":"Ion","status":"Resolved"}}]}}"#
    );
    std::fs::write(dir.join("site-notes-Ion-20261216-0900.json"), notes).unwrap();
    a.shared_sync(true);
    assert!(a.viewpoints[0].comments.is_empty(), "nothing comes in before Import");
    let file = a.site_files.iter().find(|f| f.name == "site-notes-Ion-20261216-0900.json").expect("the file is listed");
    assert!(!a.site_done(file));
    let path = file.path.clone();
    a.site_import(&path);
    let v = &a.viewpoints[0];
    assert_eq!(v.issue.status, "Resolved");
    let c = v.comments.iter().find(|c| c.text == "crack in the slab").expect("the note is applied");
    assert_eq!(c.photo, jpg, "the photo travels with the note");
    assert!(v.comments.iter().all(|c| c.photo.is_empty() || c.photo == jpg), "only a JPEG is kept");
    // changed here; the same file seen again (a new date on the file) does not undo it
    a.viewpoints[0].issue.status = "Open".into();
    let pf = serde_json::to_string(&a.project_file()).unwrap();
    std::fs::write(dir.join("site-notes-Ion-20261216-0900.json"), std::fs::read(dir.join("site-notes-Ion-20261216-0900.json")).unwrap()).unwrap();
    a.shared.mtimes.clear();
    a.shared_sync(true);
    assert_eq!(a.viewpoints[0].issue.status, "Open");
    assert!(a.site_files.iter().filter(|f| f.name == "site-notes-Ion-20261216-0900.json").all(|f| a.site_done(f)), "shown as imported");
    // edited here, then the same file imported once more: the edit stays
    a.viewpoints[0].comments.iter_mut().for_each(|c| c.id = "w1".into());
    let kept = a.viewpoints[0].comments.len();
    a.site_clear(bimrust::app::SiteItem::Issue(0));
    a.site_import(&path);
    assert!(a.viewpoints[0].comments.iter().all(|c| c.photo.is_empty()), "a removed photo does not come back ({kept} notes before)");
    assert_eq!(a.viewpoints[0].comments.iter().filter(|c| c.text == "crack in the slab").count(), 1);
    // the list of applied files is saved with the project
    assert!(pf.contains("site-notes-Ion-20261216-0900.json"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The whole round trip as on site: the web viewer exported by ManageBIM, a note with a photo written in it on a
/// clash and on an issue (the notes file exactly as the page writes it), then the file imported back.
#[test]
fn site_notes_round_trip_from_the_exported_web_viewer() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("MANAGEBIM_NO_OPEN", "1");
    let dir = std::env::temp_dir().join(format!("mb_site_rt_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = app();
    a.save_viewpoint();
    let mut t = ClashTest::new("MEP vs Structure".into());
    t.results.push(ClashResult {
        photos: Vec::new(), note_ids: Vec::new(), note_photos: Vec::new(),
        name: "Clash 1".into(),
        a: bimrust::model::ElemId { m: 0, e: 0 },
        b: bimrust::model::ElemId { m: 1, e: 0 },
        ga: String::new(),
        gb: String::new(),
        point: [0.0; 3],
        dist: -0.05,
        status: bimrust::clash::ClashStatus::New,
        assigned: String::new(),
        comment: String::new(),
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
    a.clash.tests.push(t);
    let html = dir.join("model.html");
    a.export_web(&html.to_string_lossy());
    let (_, _, meta) = bimrust::web::read_back(&std::fs::read_to_string(&html).unwrap()).unwrap();
    let c = &meta["clashes"][0];
    let guid = meta["views"][0]["guid"].as_str().unwrap().to_string();
    assert!(!guid.is_empty(), "the issue travels with its guid");
    // a photo as the canvas of the page makes it
    let rgb: Vec<u8> = (0..64 * 48).flat_map(|k: usize| [(k % 256) as u8, 90, 160]).collect();
    let mut jpg = Vec::new();
    jpeg_encoder::Encoder::new(&mut jpg, 70).encode(&rgb, 64, 48, jpeg_encoder::ColorType::Rgb).unwrap();
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg);
    let photo = format!("data:image/jpeg;base64,{b64}");
    let notes = serde_json::json!({"managebim_notes":1,"project":meta["title"],"exported":"2026-12-17T08:00:00Z","author":"Ion","notes":[
        {"clash":{"test":c["test"],"result":c["name"]},"text":"pipe moved 10 cm","photo":photo,"date":"2026-12-17 08:00","author":"Ion","status":""},
        {"clash":{"test":c["test"],"result":c["name"]},"text":"","date":"2026-12-17 08:01","author":"Ion","status":"Resolved"},
        {"guid":guid,"text":"see the crack","photo":photo,"date":"2026-12-17 08:02","author":"Ion","status":""}]});
    // the page itself, as "Save HTML" writes it: the notes are inside
    let empty = "id=\"siteNotes\"></script>";
    let page = std::fs::read_to_string(&html).unwrap();
    assert!(page.contains(empty) && bimrust::web::parse_notes(&page).is_none(), "a page without notes has none to import");
    let inside = serde_json::to_string_pretty(&notes).unwrap().replace('<', "\\u003c");
    let file = dir.join("site-notes-Ion-20261217-0800.html");
    std::fs::write(&file, page.replacen(empty, &format!("id=\"siteNotes\">{inside}</script>"), 1)).unwrap();
    a.site_import(&file.to_string_lossy());
    let r = &a.clash.tests.iter().find(|t| &*t.name == "MEP vs Structure").unwrap().results[0];
    assert_eq!(r.photos, vec![b64.clone()], "the clash photo arrives");
    assert!(r.comment.contains("pipe moved 10 cm"));
    assert_eq!(r.status, bimrust::clash::ClashStatus::Resolved);
    let v = &a.viewpoints[0];
    assert!(v.comments.iter().any(|c| c.text == "see the crack" && c.photo == b64), "the issue photo arrives: {:?}", v.comments.iter().map(|c| &c.text).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The minutes of a meeting and the handover check, on the same project: an open issue, an open clash assigned to
/// MEP, one nobody took, and one resolved.
#[test]
fn meeting_minutes_and_handover_check() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("MANAGEBIM_NO_OPEN", "1");
    let mut a = app();
    a.save_viewpoint();
    a.viewpoints[0].issue.assigned = "Ana".into();
    let mut t = ClashTest::new("MEP vs Structure".into());
    let r = |name: &str, who: &str, status: bimrust::clash::ClashStatus, at: &str| ClashResult {
        photos: Vec::new(), note_ids: Vec::new(), note_photos: Vec::new(),
        name: name.into(),
        a: bimrust::model::ElemId { m: 0, e: 0 },
        b: bimrust::model::ElemId { m: 1, e: 0 },
        ga: String::new(),
        gb: String::new(),
        point: [0.0; 3],
        dist: -0.05,
        status,
        assigned: who.into(),
        comment: String::new(),
        found: String::new(),
        group: String::new(),
        approved_by: String::new(),
        approved_at: String::new(),
        resolved_by: String::new(),
        resolved_at: at.into(),
        b_is_scan: false,
        view: None,
        zone: None,
    };
    use bimrust::clash::ClashStatus as S;
    t.results.push(r("Clash 1", "MEP", S::Active, ""));
    t.results.push(r("Clash 2", "", S::New, ""));
    t.results.push(r("Clash 3", "MEP", S::Resolved, "2026-12-17 09:00"));
    a.clash.tests.push(t);
    let m = a.meeting_minutes();
    assert_eq!(m.actions.len(), 3, "the issue and the two open clashes: {:?}", m.actions);
    let people = bimrust::minutes::by_person(&m.actions);
    assert_eq!(people.iter().map(|(w, l)| (w.as_str(), l.len())).collect::<Vec<_>>(), [("MEP", 1), ("Ana", 1), ("", 1)], "the critical clash first, nobody last");
    assert_eq!(m.resolved.len(), 1, "the first minutes take everything resolved");
    let dir = std::env::temp_dir().join(format!("mb_minutes_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("minutes.docx");
    a.export_minutes(&file.to_string_lossy());
    assert!(std::fs::read(&file).unwrap().starts_with(b"PK"));
    if let Ok(out) = std::env::var("MB_MINUTES_OUT") {
        std::fs::copy(&file, out).unwrap();
    }
    assert_eq!(a.last_meeting.len(), 10, "today is remembered as the last meeting");
    // the next minutes: only what is resolved from today on
    a.last_meeting = "2026-12-18".into();
    assert!(a.meeting_minutes().resolved.is_empty());
    // the handover check: the issue and the clash test are open
    a.review_offline("handover", "");
    let titles: Vec<String> = a.review.steps.iter().map(|s| s.title.clone()).collect();
    assert!(titles.iter().any(|t| t.starts_with("Issue still open")), "{titles:?}");
    assert!(titles.iter().any(|t| t.contains("2 clashes not resolved or approved")), "{titles:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
