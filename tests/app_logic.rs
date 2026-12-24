use bimrust::app::*;
use bimrust::clash::ClashStatus;
use bimrust::*;
use std::sync::Arc;

fn app() -> App {
    let p = |_: f32, _: &str| {};
    let a = load_any("samples/Block_A_Architecture_Structure.ifc", &p, None).unwrap();
    let b = load_any("samples/Block_A_MEP.ifc", &p, None).unwrap();
    let o = a.center();
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(build_model(a, "samples/Block_A_Architecture_Structure.ifc", o))));
    app.models.push(Some(Arc::new(build_model(b, "samples/Block_A_MEP.ifc", o))));
    app
}

fn rule(f: &str, op: SearchOp, v: &str, or: bool) -> SearchRule {
    SearchRule { field: f.into(), op, value: v.into(), or, group: String::new() }
}

#[test]
fn find_and_or_numeric() {
    let app = app();
    let walls_l1 = app.find(&[rule("Level", SearchOp::Equals, "Level 1", false), rule("IFC Type", SearchOp::Equals, "IfcWall", false)]);
    assert_eq!(walls_l1.len(), 7);
    let roof_or_door = app.find(&[rule("IFC Type", SearchOp::Equals, "IfcRoof", false), rule("IFC Type", SearchOp::Equals, "IfcDoor", true)]);
    assert_eq!(roof_or_door.len(), 2);
    let upper = app.find(&[rule("Level elevation", SearchOp::Greater, "3", false)]);
    let all_upper = app.find(&[rule("Level", SearchOp::NotEquals, "Ground Floor", false), rule("Level elevation", SearchOp::Defined, "", false)]);
    assert!(!upper.is_empty());
    assert_eq!(upper.len(), all_upper.len());
    let no_sys = app.find(&[rule("System", SearchOp::Undefined, "", false)]);
    assert_eq!(no_sys.len(), 120); // only MEP items have a System
    println!("walls L1 {}, roof|door {}, elevation>3 {}", walls_l1.len(), roof_or_door.len(), upper.len());
}

#[test]
fn clash_rules_and_groups() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    let n0 = app.clash.tests[0].results.len();
    assert!(n0 > 0);
    // exclude beams: those results disappear (not "Resolved")
    app.clash.tests[0].rules.exclude_rules.push(rule("IFC Type", SearchOp::Equals, "IfcBeam", false));
    app.run_clash_blocking(0);
    let t = &app.clash.tests[0];
    let beams = t.results.iter().filter(|r| app.elem(r.a).map(|x| x.1.ifc_type == "IfcBeam").unwrap_or(false)).count();
    assert_eq!(beams, 0);
    assert_eq!(t.count(ClashStatus::Resolved), 0);
    let n1 = t.results.len();
    assert!(n1 < n0);
    // ignore same level
    app.clash.tests[0].rules.exclude_rules.clear();
    app.clash.tests[0].rules.same_level = true;
    app.run_clash_blocking(0);
    let n2 = app.clash.tests[0].results.iter().filter(|r| r.status != ClashStatus::Resolved).count();
    assert!(n2 < n0);
    // groups
    app.clash.tests[0].rules.same_level = false;
    app.run_clash_blocking(0);
    app.auto_group(0, GroupBy::Level, 5.0);
    let groups = app.group_names(0);
    assert!(groups.len() >= 2, "{groups:?}");
    let csv = app.clash_report_csv(0);
    assert!(csv.lines().nth(1).unwrap().contains("Level:"));
    println!("all {n0}, w/o beams {n1}, w/o same level {n2}, groups {groups:?}");
}

#[test]
fn clash_map_uses_a_top_plan_without_changing_the_2d_view() {
    let mut app = app();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, 0.0];
    app.section.bmax = [40.0, 40.0, 10.0];
    app.settings.section_cut_offset = 1.2;
    // the 2D Drawing Preview is on a FRONT section at a custom position
    app.settings.cad_view = CadView::Front;
    app.settings.cad_view_pos = 0.37;
    let (_, _, axis, value) = app.clash_map_drawing().expect("the Clash Map has a plan drawing");
    assert_eq!(axis, 2, "the Clash Map is always a plan (TOP)");
    assert!((value - 1.2).abs() < 1e-3, "the cut is the section-box floor + offset, got {value}");
    assert_eq!(app.settings.cad_view, CadView::Front, "the 2D view keeps its direction");
    assert!((app.settings.cad_view_pos - 0.37).abs() < 1e-6, "the 2D view keeps its position");
}

#[test]
fn clash_map_top_down_plan_leaves_the_2d_view_untouched() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    assert!(!app.clash.tests[0].results.is_empty());
    // the 2D View window: a FRONT face at a custom position, its own cut height, projection OFF
    app.settings.cad_view = CadView::Front;
    app.settings.cad_view_pos = 0.37;
    app.settings.section_cut_offset = 0.77;
    app.cad_visible_edges = false;
    app.cad_hidden_edges = false;
    let user_section = app.section.clone();

    // opening the Clash Map: a storey cube whose TOP face is the cut plane, above the clash
    app.clash_map_setup(0, 0);
    let (floor, ceil) = app.clash_map_band.expect("the Clash Map owns a storey band");
    assert_eq!(app.section.bmin[2], floor, "the cube starts at the storey floor");
    let top = app.section.bmax[2];
    let clash_z = app.clash.tests[0].results[0].point[2];
    assert!(top > clash_z && top <= ceil, "cut {top} above the clash {clash_z}, inside the storey ..{ceil}");
    assert!((app.clash_map_top_height().unwrap() - (top - floor)).abs() < 1e-5);

    // the plan: cut at the box top AND the projection below it, although the 2D View has it off
    let (segs, _, axis, value) = app.clash_map_drawing().expect("a plan");
    assert_eq!(axis, 2);
    assert!((value - (top - 0.005)).abs() < 1e-3, "plan cut just under the cube top {top}, got {value}");
    assert!(segs.iter().any(|(l, _)| l == "VISIBLE"), "the plan shows what is below the cut");

    // the slider moves the cube's top face down: the cube follows, the clashes shown are those below it
    app.clash_map_set_top(0.3);
    assert!((app.section.bmax[2] - (floor + 0.3)).abs() < 1e-5);
    assert_eq!(app.section.bmin[2], floor, "the cube bottom stays");
    assert_eq!(app.clash_map_zrange(), Some((floor, floor + 0.3)));
    // dragging the cube's top arrow in 3D (the section box itself) moves the slider and the plan
    app.section.bmax[2] = floor + 2.0;
    assert!((app.clash_map_top_height().unwrap() - 2.0).abs() < 1e-5, "the slider follows the cube");
    let (_, _, _, value) = app.clash_map_drawing().expect("a plan");
    assert!((value - (floor + 2.0 - 0.005)).abs() < 1e-3, "the plan follows the cube top, got {value}");
    // the slider reaches the top of the model (not only the storey top)
    app.clash_map_set_top(1000.0);
    let model_top = app.scene_aabb().max.z;
    assert!(app.section.bmax[2] >= model_top.min(ceil.max(model_top)) - 0.01 && app.section.bmax[2] <= model_top + 0.06, "slider top {} vs model top {model_top}", app.section.bmax[2]);

    // nothing of the 2D View changed, at any step
    assert_eq!(app.settings.cad_view, CadView::Front);
    assert!((app.settings.cad_view_pos - 0.37).abs() < 1e-6);
    assert!((app.settings.section_cut_offset - 0.77).abs() < 1e-6, "the 2D View cut height is not touched");
    assert!(!app.cad_visible_edges && !app.cad_hidden_edges, "the 2D View edge settings are not touched");

    // closing the Clash Map gives the user's section back
    app.clash_map_teardown();
    assert!(app.clash_map_band.is_none());
    assert_eq!(app.section.bmax, user_section.bmax);
    assert_eq!(app.section.enabled, user_section.enabled);
}

#[test]
fn clash_map_projection_never_evicts_the_2d_view_cache() {
    let mut app = app();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, 0.0];
    app.section.bmax = [40.0, 40.0, 10.0];
    app.settings.cad_view = CadView::Top;
    app.settings.cad_view_pos = 0.5;
    app.cad_visible_edges = true;
    // the 2D View window draws its projection (its own cache slot)
    let drawing = app.section_drawing().expect("the 2D View has a drawing");
    let key_2d = app.hlr_cache.lock().unwrap().as_ref().map(|c| c.0.clone()).expect("2D View cache filled");
    // the Clash Map draws its plan: another slot, the 2D View's entry is left alone
    app.clash_map_band = Some((0.0, 10.0));
    let _ = app.clash_map_drawing().expect("a plan");
    assert!(app.hlr_cache_map.lock().unwrap().is_some(), "the Clash Map has its own cache");
    let key_after = app.hlr_cache.lock().unwrap().as_ref().map(|c| c.0.clone());
    assert_eq!(key_after, Some(key_2d), "the Clash Map did not touch the 2D View cache");
    // and the 2D View drawing itself is unchanged
    let again = app.section_drawing().expect("the 2D View still has its drawing");
    assert_eq!(drawing.0.len(), again.0.len());
}

#[test]
fn clash_map_drawing_stays_inside_the_section_box() {
    let mut app = app();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, 0.0];
    app.section.bmax = [8.0, 8.0, 10.0];
    let o = app.origin_f64();
    let (segs, texts, _, _) = app.clash_map_drawing().expect("drawing inside the box");
    assert!(!segs.is_empty());
    for (_, s) in &segs {
        for (x, y) in [(s[0], s[1]), (s[2], s[3])] {
            assert!(x >= -8.0 + o.x - 1e-6 && x <= 8.0 + o.x + 1e-6, "x outside the box: {x}");
            assert!(y >= -8.0 + o.y - 1e-6 && y <= 8.0 + o.y + 1e-6, "y outside the box: {y}");
        }
    }
    for t in &texts {
        assert!(t.x >= -8.0 + o.x - 1e-6 && t.x <= 8.0 + o.x + 1e-6, "text outside the box: {}", t.s);
        assert!(t.y >= -8.0 + o.y - 1e-6 && t.y <= 8.0 + o.y + 1e-6, "text outside the box: {}", t.s);
    }
}

#[test]
fn clash_map_exports_sheet_with_markers_and_legend() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    assert!(!app.clash.tests[0].results.is_empty());
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, -1.0];
    app.section.bmax = [40.0, 40.0, 20.0];

    let dir = std::env::temp_dir().join(format!("mb_clashmap_export_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // a small saved cut offset (0.05 m) with a box that starts below the model must still
    // produce a plan: the Clash Map falls back to a real plan height when the cut misses.
    app.settings.section_cut_offset = 0.05;
    let pdf = dir.join("clash_map.pdf");
    app.export_clash_map(pdf.to_string_lossy().as_ref());
    let bytes = std::fs::read(&pdf).expect("PDF written");
    assert!(bytes.starts_with(b"%PDF"));
    let s = String::from_utf8_lossy(&bytes);
    assert!(s.contains("CLASHES"), "the legend must be on the PDF: {s:.200}");
    assert!(s.contains("Clash Map"), "the title must name the sheet");

    let dxf = dir.join("clash_map.dxf");
    app.export_clash_map(dxf.to_string_lossy().as_ref());
    let d = std::fs::read_to_string(&dxf).expect("DXF written");
    assert!(d.contains("CLASH_NEW"), "markers keep their status layer in CAD: {d:.200}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clash_provenance_traces_model_element_level_and_test() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    let n = app.clash.tests[0].results.len();
    assert!(n > 0);
    let p = app.clash_provenance(0, 0).expect("provenance");
    assert_eq!(p.test, app.clash.tests[0].name);
    assert!(p.rule.contains("Hard") || p.rule.contains("Clearance"), "{}", p.rule);
    assert!(p.model_a.contains("Block_A_Architecture_Structure"), "{}", p.model_a);
    assert!(p.model_b.contains("Block_A_MEP"), "{}", p.model_b);
    assert!(!p.elem_a.is_empty() && !p.elem_b.is_empty());
    assert!(!p.guid_a.is_empty() && !p.guid_b.is_empty());
    assert!(!p.level.is_empty() && !p.found.is_empty());
    let text = p.to_string();
    assert!(text.contains(&p.elem_a) && text.contains(&p.elem_b), "{text}");
    // a missing result has no provenance
    assert!(app.clash_provenance(0, n + 10).is_none());
}

#[test]
fn clash_status_follows_navisworks_lifecycle() {
    let mut app = app();
    let mep = "Block_A_MEP.ifc";
    let arch = "Block_A_Architecture_Structure.ifc";
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: arch.into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: mep.into() };

    // first run: everything is New
    app.run_clash_blocking(0);
    let n = app.clash.tests[0].results.len();
    assert!(n > 0);
    assert_eq!(app.clash.tests[0].count(ClashStatus::New), n);

    // second run, identical configuration: the same clashes become Active
    app.run_clash_blocking(0);
    assert_eq!(app.clash.tests[0].results.len(), n);
    assert_eq!(app.clash.tests[0].count(ClashStatus::Active), n);
    assert_eq!(app.clash.tests[0].count(ClashStatus::New), 0);

    // Approved keeps its status on re-run (as in Navisworks)
    app.clash.tests[0].results[0].status = ClashStatus::Approved;
    app.run_clash_blocking(0);
    assert_eq!(app.clash.tests[0].results[0].status, ClashStatus::Approved);

    // if nothing is found anymore, the old clash becomes Resolved
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "no-such-model.ifc".into() };
    app.run_clash_blocking(0);
    assert_eq!(app.clash.tests[0].count(ClashStatus::Resolved), n);

    // if the geometry reappears, Resolved goes back to New
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: mep.into() };
    app.run_clash_blocking(0);
    assert!(app.clash.tests[0].count(ClashStatus::New) > 0);
}

#[test]
fn prop_index_and_multi_type_sets() {
    let mut app = app();
    app.refresh_caches();
    let idx = &app.prop_index;
    assert_eq!(idx.cats[0].0, ITEM_CAT);
    let types = idx.prop(ITEM_CAT, "IFC Type").unwrap();
    println!("categories: {:?}", idx.cats.iter().map(|c| format!("{} ({})", c.0, c.1.len())).collect::<Vec<_>>());
    println!("IFC types: {:?}", types.values);
    // every property of every element is in the index (no limit)
    let total_props: std::collections::HashSet<(String, String)> = app.models.iter().flatten().flat_map(|m| m.elements.iter().flat_map(|e| e.props.iter().map(|p| (p.group.to_string(), p.name.to_string())))).collect();
    let indexed: usize = idx.cats.iter().filter(|c| c.0 != ITEM_CAT).map(|c| c.1.len()).sum();
    assert_eq!(indexed, total_props.len());
    // Navisworks article example: columns OR windows, from all models; plus ducts from the MEP model
    app.prop_checked.insert((ITEM_CAT.into(), "IFC Type".into(), "IfcColumn".into()));
    app.prop_checked.insert((ITEM_CAT.into(), "IFC Type".into(), "IfcWindow".into()));
    app.prop_checked.insert((ITEM_CAT.into(), "IFC Type".into(), "IfcDuctSegment".into()));
    let rules = app.rules_from_checked();
    let ids = app.find_scoped(&rules, false);
    let n_col = app.find(&[SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "IfcColumn", false)]).len();
    let n_win = app.find(&[SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "IfcWindow", false)]).len();
    let n_duct = app.find(&[SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "IfcDuctSegment", false)]).len();
    assert_eq!(ids.len(), n_col + n_win + n_duct);
    assert!(ids.iter().any(|i| i.m == 0) && ids.iter().any(|i| i.m == 1));
    // category-scoped property: Pset_MEP / System = Heating
    let heat = app.find(&[SearchRule::new("Pset_MEP", "System", SearchOp::Equals, "Heating", false)]);
    assert_eq!(heat.len(), 3);
    // model scope
    app.find_models_off.insert(1);
    assert_eq!(app.find_scoped(&rules, false).len(), n_col + n_win);
    println!("columns {n_col} + windows {n_win} + ducts {n_duct} = {}", ids.len());
}

#[test]
fn transforms_and_reset() {
    let mut app = app();
    app.base_models = app.models.clone();
    app.model_xf = vec![ModelXf::default(); 2];
    let b0 = app.models[0].as_ref().unwrap().aabb;
    app.set_model_xf(0, ModelXf { translate: [10.0, -5.0, 1.0], rot_z: 0.0, scale: 1.0, pivot_origin: false });
    let b1 = app.models[0].as_ref().unwrap().aabb;
    assert!((b1.min.x - b0.min.x - 10.0).abs() < 1e-3 && (b1.min.y - b0.min.y + 5.0).abs() < 1e-3 && (b1.min.z - b0.min.z - 1.0).abs() < 1e-3);
    // rotate 90° about the model centre: X and Y extents swap
    app.set_model_xf(0, ModelXf { translate: [0.0; 3], rot_z: 90.0, scale: 1.0, pivot_origin: false });
    let b2 = app.models[0].as_ref().unwrap().aabb;
    assert!((b2.size().x - b0.size().y).abs() < 1e-2 && (b2.size().y - b0.size().x).abs() < 1e-2, "{b0:?} {b2:?}");
    // move one item, then reset it
    app.set_model_xf(0, ModelXf::default());
    let id = bimrust::model::ElemId { m: 1, e: 0 };
    let e0 = app.elem(id).unwrap().1.aabb;
    app.selected.insert(id);
    app.move_selected(glam::Vec3::new(0.0, 0.0, 0.5));
    let e1 = app.elem(id).unwrap().1.aabb;
    assert!((e1.min.z - e0.min.z - 0.5).abs() < 1e-4);
    app.reset_items(&[id]);
    let e2 = app.elem(id).unwrap().1.aabb;
    assert!((e2.min.z - e0.min.z).abs() < 1e-5);
    // project file round trip keeps transforms
    app.set_model_xf(1, ModelXf { translate: [1.0, 2.0, 3.0], rot_z: 15.0, scale: 1.0, pivot_origin: true });
    app.selected.clear();
    app.selected.insert(bimrust::model::ElemId { m: 0, e: 3 });
    app.move_selected(glam::Vec3::new(2.0, 0.0, 0.0));
    let pf = app.project_file();
    let json = serde_json::to_string(&pf).unwrap();
    let back: ProjectFile = serde_json::from_str(&json).unwrap();
    assert_eq!(back.model_xf[1].rot_z, 15.0);
    assert_eq!(back.elem_offsets.len(), 1);
    app.reset_all_transforms();
    assert_eq!(app.models[0].as_ref().unwrap().aabb.min, b0.min);
}

#[test]
fn animation_orbit_and_avi() {
    use bimrust::anim::Animation;
    use bimrust::camera::Camera;
    let mut app = app();
    app.refresh_caches();
    let bb = app.scene_aabb();
    let cam = Camera { eye: [bb.center().x - 30.0, bb.center().y, 10.0], yaw: 0.0, pitch: -0.3, focus: 30.0, fov_deg: 50.0, ortho: false };
    let a = Animation::orbit("o".into(), &cam, &bb, 10.0);
    assert!((a.duration() - 10.0).abs() < 1e-4);
    let s0 = a.sample(0.0).unwrap();
    let s5 = a.sample(5.0).unwrap();
    assert!((s0.eye[0] - cam.eye[0]).abs() < 1e-3);
    assert!((s5.eye[0] - (2.0 * bb.center().x - cam.eye[0])).abs() < 0.5, "{:?}", s5.eye);
    // AVI writer: 12 frames 320x180
    let path = std::env::temp_dir().join("bimrust_test.avi");
    let mut sink = bimrust::video::open_sink(bimrust::video::VideoFormat::Avi, &path, 320, 180, 24, 90).unwrap();
    for i in 0..12u32 {
        let mut rgba = vec![0u8; 320 * 180 * 4];
        for (k, p) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (k % 320) as u32;
            p.copy_from_slice(&[((x + i * 20) % 256) as u8, 80, 200, 255]);
        }
        sink.add(&bimrust::video::Frame { w: 320, h: 180, rgba }).unwrap();
    }
    sink.finish().unwrap();
    let d = std::fs::read(&path).unwrap();
    assert_eq!(&d[0..4], b"RIFF");
    assert_eq!(&d[8..12], b"AVI ");
    assert_eq!(u32::from_le_bytes([d[4], d[5], d[6], d[7]]) as usize, d.len() - 8);
    println!("avi {} bytes at {}", d.len(), path.display());
}

#[test]
fn materials_rules() {
    use bimrust::materials::MatTarget;
    let mut app = app();
    app.refresh_caches();
    app.auto_materials();
    let walls = app.find(&[SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "IfcWall", false)]);
    let plaster = app.materials.iter().position(|m| &*m.name == "Plaster white").unwrap() as u16;
    assert_eq!(app.material_map().get(&walls[0]), Some(&plaster));
    // a later rule on a set wins and stays dynamic
    app.sets.push(SelSet { name: "W".into(), kind: SetKind::Search(vec![SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "IfcWall", false)]) });
    app.assign_material(MatTarget::Set("W".into()), "Brick red");
    let brick = app.materials.iter().position(|m| &*m.name == "Brick red").unwrap() as u16;
    assert_eq!(app.material_map().get(&walls[3]), Some(&brick));
    let pf = serde_json::to_string(&app.project_file()).unwrap();
    assert!(pf.contains("Brick red"));
}

#[test]
fn walk_gravity_and_collision() {
    use bimrust::app::NavMode;
    let mut a = app();
    let bb = a.scene_aabb();
    // start above the middle of the building, in walk mode with gravity
    let c = bb.center();
    a.nav = NavMode::Walk;
    a.settings.gravity = true;
    a.settings.collision = true;
    a.settings.eye_height = 1.7;
    a.cam.eye = [c.x, c.y, bb.max.z + 5.0];
    a.cam.pitch = 0.0;
    for _ in 0..400 {
        a.gravity_tick(1.0 / 60.0);
    }
    let z = a.cam.eye[2];
    // must land on the roof (or top slab), 1.7 m above it
    let (_, t, _, _) = a.pick(a.cam.eye(), glam::Vec3::NEG_Z).expect("ground under the camera");
    assert!((t - 1.7).abs() < 0.08, "eye {z} is {t} m above the ground");
    // walk far towards +X: the parapet / edge must not be passed through when collision hits something
    let start = a.cam.eye();
    a.cam.yaw = 0.0;
    for _ in 0..600 {
        a.walk_move(glam::Vec3::new(0.0, 1.0, 0.0), 0.05, 1.0 / 60.0);
    }
    assert!(a.cam.eye().x > start.x, "walked forward");
}

/// Undo / Redo also redoes the model changes: a written property and a forced colour
#[test]
fn undo_covers_model_changes() {
    let mut app = app();
    for _ in 0..app.models.len() {
        app.trees.push(None);
        app.base_models.push(None);
        app.model_xf.push(Default::default());
    }
    let id = bimrust::model::ElemId { m: 0, e: 3 };
    app.lod_moved = std::time::Instant::now() - std::time::Duration::from_secs(5);
    app.history_tick(false);
    app.set_user_param(&[id], "FireRating", "EI60");
    app.history_tick(false);
    app.overrides.insert(id, [255, 0, 0, 255]);
    app.history_tick(false);
    let has = |a: &App| a.elem(id).map(|(_, e)| e.props.iter().any(|p| &*p.name == "FireRating" && &*p.value == "EI60")).unwrap_or(false);
    assert!(has(&app) && app.overrides.contains_key(&id));
    app.undo_view();
    assert!(!app.overrides.contains_key(&id), "colour undone");
    assert!(has(&app), "property still there");
    app.undo_view();
    assert!(!has(&app), "property undone");
    app.redo_view();
    assert!(has(&app), "property redone");
    app.redo_view();
    assert!(app.overrides.contains_key(&id), "colour redone");
}


#[test]
fn clash_run_reports_the_change_since_the_previous_run() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    assert_eq!(app.clash.tests[0].last_delta, None, "the first run has nothing to compare with");
    let n = app.clash.tests[0].results.len();
    assert!(n > 0);
    // same configuration again: nothing new, nothing resolved, all still open
    app.run_clash_blocking(0);
    assert_eq!(app.clash.tests[0].last_delta, Some([0, n, 0]));
    // excluding the beams: those clashes disappear by rule (not resolved), the others stay
    app.clash.tests[0].rules.exclude_rules.push(rule("IFC Type", SearchOp::Equals, "IfcBeam", false));
    app.run_clash_blocking(0);
    let d = app.clash.tests[0].last_delta.expect("second run compares");
    assert_eq!(d[0], 0);
    assert_eq!(d[1] + d[2], app.clash.tests[0].results.len() - d[0]);
}

#[test]
fn a_markup_is_a_fixed_flag_on_the_clash_map() {
    let mut app = app();
    app.save_viewpoint();
    let i = app.viewpoints.len() - 1;
    // a plain viewpoint is not an issue: no flag
    assert_eq!(app.viewpoints[i].map_pos(), None);
    app.viewpoints[i].redlines.push(bimrust::markup::Redline { kind: bimrust::markup::RedKind::Line, pts: vec![[0.0, 0.0], [0.1, 0.1]], color: [255, 0, 0], width: 2.0, text: String::new() });
    let at = app.viewpoints[i].map_pos().expect("a viewpoint with a markup has a position");
    let cam = app.viewpoints[i].cam;
    let want = cam.eye() + cam.fwd() * cam.focus;
    assert!((glam::Vec3::from(at) - want).length() < 1e-4);
    // dragging the live camera or the section box does not move the flag: it comes from the saved viewpoint
    app.cam.yaw += 0.7;
    app.cam.eye[0] += 25.0;
    app.section.enabled = true;
    app.section.bmax[2] -= 1.0;
    assert_eq!(app.viewpoints[i].map_pos(), Some(at));
}

/// A point cloud in the 2D View / Multi-view: the dots (layer CLOUD) of the points around the cut plane, no hidden lines,
/// and a project without a cloud draws exactly what it drew before.
#[test]
fn point_cloud_contour_dots_in_the_2d_view() {
    use bimrust::app::{CadView, SectionMode};
    use bimrust::e57::RawCloud;
    use bimrust::model::{RawElement, RawModel};
    // 4 levels (z = 0, 0.5, 1.0, 1.5) of a 10 x 10 grid of points, 0.5 m apart
    let mut pos = Vec::new();
    for lv in 0..4 {
        for i in 0..10 {
            for j in 0..10 {
                pos.push([i as f32 * 0.5, j as f32 * 0.5, lv as f32 * 0.5]);
            }
        }
    }
    let n = pos.len() as u32;
    let col = vec![[200u8, 200, 200, 255]; pos.len()];
    let raw = RawModel { lines: None,
        elements: vec![RawElement { name: "Points".into(), ifc_type: "PointCloudScan".into(), guid: String::new(), storey: String::new(), props: vec![], tris: vec![], colors: vec![], default_hidden: false }],
        info: vec![],
        warnings: vec![],
    };
    let origin = glam::DVec3::ZERO;
    let mut m = bimrust::build_model(raw, "scan.las", origin);
    m.attach_cloud(RawCloud { base: origin, pos: pos.clone(), col, scans: vec![(0, 0, n)] }, origin);
    let mut app = App::new(vec![]);
    app.models.push(Some(Arc::new(m)));
    *app.origin.lock().unwrap() = Some(origin);
    // dots, not contour lines: the test must not depend on the settings saved on this computer
    app.settings.cloud_dots = true;
    app.settings.cloud_lines = false;
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-1.0, -1.0, -1.0];
    // the Top view is cut at the top face of the box: z = 1.0 is one of the levels
    app.section.bmax = [6.0, 6.0, 1.0];
    app.settings.cad_view = CadView::Top;
    let (segs, _texts, axis, value) = app.section_drawing().expect("a cloud-only drawing");
    let dots: Vec<_> = segs.iter().filter(|s| s.0 == "CLOUD").collect();
    // no mesh in the drawing: only the cloud layer (and the optional annotations)
    assert!(segs.iter().all(|s| s.0 == "CLOUD" || s.0 != "VISIBLE" && s.0 != "HIDDEN"), "no hidden / visible lines for a cloud");
    let want = pos.iter().filter(|p| (p[axis] - value).abs() <= 0.05 && p.iter().all(|v| *v >= -1.0 && *v <= 6.0)).count();
    assert_eq!(dots.len(), want, "axis {axis} value {value}");
    assert_eq!(want, 100, "one level of the grid");
    // a different cut height gives the points of that level
    app.section.bmax = [6.0, 6.0, 0.5];
    let (segs2, _, _, v2) = app.section_drawing().expect("the next level");
    assert!((v2 - 0.5).abs() < 0.2, "{v2}");
    assert_eq!(segs2.iter().filter(|s| s.0 == "CLOUD").count(), 100);
    // hiding the scan hides its dots
    app.hidden.insert(bimrust::model::ElemId { m: 0, e: 0 });
    let after = app.section_drawing().map(|d| d.0.iter().filter(|s| s.0 == "CLOUD").count()).unwrap_or(0);
    assert_eq!(after, 0);
}

/// Several files picked in the tree are removed together (one action), the others stay.
#[test]
fn remove_several_models_at_once() {
    use bimrust::app::Action;
    use bimrust::model::{RawElement, RawModel};
    let mk = |name: &str| {
        let raw = RawModel { lines: None, elements: vec![RawElement { name: "E".into(), ifc_type: "Wall".into(), guid: String::new(), storey: String::new(), props: vec![], tris: vec![], colors: vec![], default_hidden: false }], info: vec![], warnings: vec![] };
        Arc::new(bimrust::build_model(raw, name, glam::DVec3::ZERO))
    };
    let mut app = App::new(vec![]);
    for n in ["a.ifc", "b.ifc", "c.ifc"] {
        app.models.push(Some(mk(n)));
        app.trees.push(None);
    }
    app.apply(Action::RemoveModels(vec![0, 2]));
    let left: Vec<String> = app.loaded_models().map(|(_, m)| m.name.clone()).collect();
    assert_eq!(left, vec!["b.ifc".to_string()]);
}

/// Files picked in the tree: a click, Ctrl (adds and takes out), Shift (a range); their items follow.
#[test]
fn tree_files_are_picked_with_ctrl_and_shift() {
    use bimrust::model::{ElemId, RawElement, RawModel};
    let mut app = App::new(vec![]);
    for n in 0..4 {
        // the second file has no elements: it can be picked too
        let elements = if n == 1 { vec![] } else { vec![RawElement { name: "E".into(), ifc_type: "Wall".into(), guid: String::new(), storey: String::new(), props: vec![], tris: vec![], colors: vec![], default_hidden: false }] };
        let raw = RawModel { lines: None, elements, info: vec![], warnings: vec![] };
        app.models.push(Some(Arc::new(bimrust::build_model(raw, &format!("{n}.ifc"), glam::DVec3::ZERO))));
        app.trees.push(None);
    }
    let picked = |a: &App| a.picked_models.iter().copied().collect::<Vec<_>>();
    app.pick_model(0, false, false);
    app.pick_model(2, false, true);
    assert_eq!(picked(&app), [0, 1, 2]);
    assert_eq!(app.selected.len(), 2);
    app.pick_model(2, true, false);
    assert_eq!(picked(&app), [0, 1]);
    assert!(!app.selected.contains(&ElemId { m: 2, e: 0 }), "Ctrl takes it out again");
    app.pick_model(3, true, false);
    assert_eq!(picked(&app), [0, 1, 3]);
    app.remove_model(3);
    assert_eq!(picked(&app), [0, 1]);
    app.pick_model(2, false, false);
    assert_eq!(picked(&app), [2]);
    assert_eq!(app.selected.len(), 1);
    // Esc, or selecting something else: no longer a choice of files
    app.clear_selection();
    assert!(picked(&app).is_empty());
    app.pick_model(2, false, false);
    app.apply(bimrust::app::Action::Select(vec![ElemId { m: 0, e: 0 }], false));
    assert!(picked(&app).is_empty());
}

#[test]
fn a_review_proposes_grouping_and_keeps_a_log_in_the_project() {
    // the settings (Recent list) in a test folder, not in the user's
    let d = std::env::temp_dir().join("mb_test_appdata");
    std::env::set_var("APPDATA", &d);
    std::env::set_var("LOCALAPPDATA", d.join("local"));
    let mut a = app();
    // one wall (model 0, element 0) against four MEP elements
    let results: Vec<_> = (0..4)
        .map(|i| serde_json::json!({ "name": format!("C{i}"), "a": { "m": 0, "e": 0 }, "b": { "m": 1, "e": i }, "ga": "", "gb": "", "point": [0.0, 0.0, 0.0], "dist": -0.001, "status": "New", "assigned": "", "comment": "", "found": "" }))
        .collect();
    let mut test = bimrust::app::ClashTest::new("T".into());
    test.results = serde_json::from_value(serde_json::Value::Array(results)).unwrap();
    a.clash.tests = vec![test];
    a.review_offline("clashes", "");
    let group = a.review.steps.iter().find(|s| s.title.starts_with("Group 4 clashes")).expect("a grouping step").id;
    a.review_approve(group);
    assert!(a.clash.tests[0].results.iter().all(|r| !r.group.is_empty()), "{:?}", a.review.get(group));
    assert_eq!(a.review_log.len(), 1);
    assert_eq!(a.review_log[0].status, "done");
    let path = std::env::temp_dir().join(format!("managebim_review_{}.bimr", std::process::id())).to_string_lossy().to_string();
    assert!(a.save_project(&path));
    let mut b = App::new(vec![]);
    b.load_project(&path);
    // the project state is applied after the models are loaded
    let t0 = std::time::Instant::now();
    while !b.loads.is_empty() && t0.elapsed().as_secs() < 60 {
        b.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    b.poll_jobs();
    assert_eq!(b.review_log, a.review_log);
    let _ = std::fs::remove_file(path);
}

#[test]
fn the_2d_view_computes_the_edges_on_a_thread_and_ends_with_the_exported_drawing() {
    let mut app = app();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, 0.0];
    app.section.bmax = [40.0, 40.0, 10.0];
    app.settings.cad_view = CadView::Top;
    app.settings.cad_view_pos = 0.5;
    app.cad_visible_edges = true;
    // the window does not wait: the first answer has the cut, the edges come later
    let first = app.section_drawing_live().expect("a drawing");
    assert!(app.section_edges_busy(), "the edges are computed on a thread");
    assert!(!first.0.iter().any(|s| s.0 == "VISIBLE"), "no edges before the thread ends");
    let start = std::time::Instant::now();
    while app.section_edges_busy() {
        assert!(start.elapsed().as_secs() < 60, "the thread never ended");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let live = app.section_drawing_live().expect("a drawing");
    let exported = app.section_drawing().expect("a drawing");
    assert!(live.0.iter().any(|s| s.0 == "VISIBLE"), "the edges arrived");
    // the labels are placed for the scale: in the window as on the sheet, in model space for 1:100; the elements are the same
    let elements = |d: &[(String, [f64; 4])]| d.iter().filter(|s| s.0 == "VISIBLE" || s.0.starts_with("Ifc")).cloned().collect::<Vec<_>>();
    assert_eq!(elements(&live.0), elements(&exported.0), "the window shows the elements of the model space export");
    app.cad_sheet = true;
    let sheet = app.section_drawing().expect("a drawing");
    app.cad_sheet = false;
    assert_eq!(live.0, sheet.0, "the window shows what the PDF and the sheet get");
    // the box moves: the previous edges stay on screen until the new ones are ready
    app.section.bmax = [30.0, 30.0, 10.0];
    let moved = app.section_drawing_live().expect("a drawing");
    assert!(moved.0.iter().any(|s| s.0 == "VISIBLE"), "the previous edges stay meanwhile");
}

#[test]
fn the_clash_map_computes_its_edges_on_a_thread_and_ends_with_the_exported_plan() {
    let mut app = app();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = [-8.0, -8.0, 0.0];
    app.section.bmax = [40.0, 40.0, 10.0];
    let first = app.clash_map_drawing_live().expect("a plan");
    assert!(app.section_edges_busy(), "the edges are computed on a thread");
    assert!(!first.0.iter().any(|s| s.0 == "VISIBLE"), "no edges before the thread ends");
    let start = std::time::Instant::now();
    while app.section_edges_busy() {
        assert!(start.elapsed().as_secs() < 60, "the thread never ended");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let live = app.clash_map_drawing_live().expect("a plan");
    assert!(live.0.iter().any(|s| s.0 == "VISIBLE"), "the edges arrived");
    assert_eq!(live.0, app.clash_map_drawing().expect("a plan").0, "the window shows what the export writes");
}

#[test]
fn undo_and_redo_cover_the_coordination_data() {
    let mut app = app();
    app.clash.tests[0].a = Selector { kind: SelKind::Model, value: "Block_A_Architecture_Structure.ifc".into() };
    app.clash.tests[0].b = Selector { kind: SelKind::Model, value: "Block_A_MEP.ifc".into() };
    app.run_clash_blocking(0);
    assert!(!app.clash.tests[0].results.is_empty());
    // one history step per edit (the camera has been still long enough)
    let step = |app: &mut App| {
        app.lod_moved = std::time::Instant::now() - std::time::Duration::from_secs(2);
        app.history_tick(false);
    };
    step(&mut app);
    let start = app.hist_pos;
    app.clash.tests[0].results[0].status = ClashStatus::Approved;
    step(&mut app);
    app.save_viewpoint();
    step(&mut app);
    app.viewpoints.clear();
    step(&mut app);
    app.sets.push(SelSet { name: "Doors".into(), kind: SetKind::Explicit(vec![]) });
    step(&mut app);
    app.user_grids.push(UserGrid { name: "A".into(), a: [0.0, 0.0], b: [0.0, 10.0] });
    step(&mut app);
    app.level.user.push(UserLevel { name: "L1".into(), elev: 3.0 });
    step(&mut app);
    app.elem_offsets.insert(bimrust::model::ElemId { m: 0, e: 0 }, [1.0, 0.0, 0.0]);
    step(&mut app);
    app.clash.tests.remove(0);
    step(&mut app);
    assert_eq!(app.hist_pos, start + 8, "every edit is one step");
    // undo, newest first
    app.undo_view();
    assert!(!app.clash.tests.is_empty() && app.clash.tests[0].results[0].status == ClashStatus::Approved, "the deleted test is back");
    app.undo_view();
    assert!(app.elem_offsets.is_empty(), "the move is undone");
    app.undo_view();
    assert!(app.level.user.is_empty(), "the level is undone");
    app.undo_view();
    assert!(app.user_grids.is_empty(), "the grid is undone");
    app.undo_view();
    assert!(app.sets.is_empty(), "the set is undone");
    app.undo_view();
    assert_eq!(app.viewpoints.len(), 1, "the deleted viewpoint is back");
    app.undo_view();
    assert!(app.viewpoints.is_empty(), "the new viewpoint is undone");
    app.undo_view();
    assert_ne!(app.clash.tests[0].results[0].status, ClashStatus::Approved, "the status is undone");
    // redo walks forward again, and an undone step is not recorded once more
    step(&mut app);
    assert_eq!(app.hist_pos, start);
    for _ in 0..8 {
        app.redo_view();
    }
    assert!(app.clash.tests.is_empty(), "the test is deleted again");
    assert_eq!(app.level.user.len(), 1);
    assert_eq!(app.elem_offsets.len(), 1);
}

/// A long terrace of houses like the Revit sample "Snowdon Towers": the grids are close and have long names, there are
/// many walls. The labels used to ask for a smaller scale, grow with it and ask again, until the building was a dot on
/// a sheet of tens of kilometres and each frame of the window took seconds.
#[test]
fn many_close_grids_with_long_names_do_not_push_the_building_off_the_sheet() {
    let p = |_: f32, _: &str| {};
    let mut app = App::new(vec![]);
    for i in 0..8 {
        let m = load_any("samples/Block_A_Architecture_Structure.ifc", &p, None).unwrap();
        let o = m.center() - glam::DVec3::new(0.0, i as f64 * 14.0, 0.0);
        app.models.push(Some(Arc::new(build_model(m, &format!("{i}.ifc"), o))));
    }
    let bb = app.scene_aabb();
    let o = app.origin_f64();
    app.use_user_grids = true;
    app.user_grids = (0..60)
        .map(|k| {
            let y = o.y + bb.min.y as f64 + (k / 2) as f64 * 3.7 + (k % 2) as f64 * 0.3;
            UserGrid { name: format!("Block {} {}", 35 + k / 2, if k % 2 == 0 { "Left" } else { "Right" }), a: [o.x + bb.min.x as f64, y], b: [o.x + bb.max.x as f64, y] }
        })
        .chain((0..40).map(|k| {
            let x = o.x + bb.min.x as f64 + k as f64 * 0.4;
            UserGrid { name: format!("Core Axis {k}"), a: [x, o.y + bb.min.y as f64], b: [x, o.y + bb.max.y as f64] }
        }))
        .collect();
    app.section.enabled = true;
    app.section.mode = SectionMode::Box;
    app.section.bmin = (bb.min - glam::Vec3::splat(0.5)).into();
    app.section.bmax = (bb.max + glam::Vec3::splat(0.5)).into();
    app.section.bmax[2] = bb.min.z + 1.5;
    app.settings.cad_view = CadView::Top;
    app.settings.cad_view_pos = 0.0;
    app.cad_visible_edges = false;
    app.cad_sheet = true;
    let (segs, texts, _, _) = app.section_drawing().expect("a drawing");
    let extent = |s: &mut dyn Iterator<Item = &(String, [f64; 4])>| s.fold([f64::MAX, f64::MIN], |b, (_, p)| [b[0].min(p[1]).min(p[3]), b[1].max(p[1]).max(p[3])]);
    let model = extent(&mut segs.iter().filter(|s| s.0.starts_with("Ifc")));
    let all = extent(&mut segs.iter());
    assert!(model[1] - model[0] > 0.4 * (all[1] - all[0]), "the building is {:.0} m of a drawing of {:.0} m", model[1] - model[0], all[1] - all[0]);
    let (alone, _) = sheet_fit(&segs.iter().filter(|s| s.0.starts_with("Ifc")).cloned().collect::<Vec<_>>(), &[], &app.title_block);
    let (scale, _) = sheet_fit(&segs, &texts, &app.title_block);
    assert!(scale <= alone * 5, "1:{alone} for the building, 1:{scale} with its labels");
    // the window asks for the drawing on every frame: the same one until something changes
    let first = app.section_drawing_live().expect("a drawing");
    assert!(Arc::ptr_eq(&first, &app.section_drawing_live().expect("a drawing")), "nothing changed: not computed again");
    app.section.bmax[2] += 0.2;
    assert!(!Arc::ptr_eq(&first, &app.section_drawing_live().expect("a drawing")), "the cut moved: a new drawing");
    let moved = app.section_drawing_live().expect("a drawing");
    app.user_grids.pop();
    assert!(!Arc::ptr_eq(&moved, &app.section_drawing_live().expect("a drawing")), "a grid was removed: a new drawing");
}
