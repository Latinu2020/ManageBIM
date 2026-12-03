//! Models placed far from 0,0,0 (survey grids: millions of metres): the geometry must stay exact.
use bimrust::app::*;
use bimrust::model::{placement_origin, RawElement, RawModel, FAR_FROM_ORIGIN_M};
use glam::DVec3;
use std::sync::Arc;

fn cube(c: DVec3, s: f64) -> Vec<[DVec3; 3]> {
    let h = s / 2.0;
    let p = |x: f64, y: f64, z: f64| c + DVec3::new(x * h, y * h, z * h);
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

fn raw(name: &str, c: DVec3, s: f64) -> RawModel {
    RawModel { lines: None,
        elements: vec![RawElement {
            name: name.into(),
            ifc_type: "IfcWall".into(),
            guid: format!("g-{name}"),
            storey: "L1".into(),
            props: vec![],
            tris: cube(c, s),
            colors: vec![],
            default_hidden: false,
        }],
        info: vec![],
        warnings: vec![],
    }
}

/// the world position of the first vertex of a model: origin + the 32-bit local coordinates
fn first_vertex_world(m: &bimrust::model::Model, origin: DVec3) -> DVec3 {
    origin + m.pos[0].as_dvec3()
}

#[test]
fn a_model_far_from_the_origin_keeps_its_precision_when_it_is_the_first() {
    // a survey-grid position: the origin is the model's own centre, the local coordinates are small
    let w = DVec3::new(6_500_000.123, 5_600_000.456, 400.789);
    let r = raw("a", w, 10.0);
    let o = r.center();
    let want = r.elements[0].tris[0][0];
    let m = bimrust::build_model(r, "a.ifc", o);
    assert!(
        m.pos.iter().all(|p| p.x.abs() < 10.0 && p.y.abs() < 10.0),
        "local x / y are small (the height is kept as it is up to 5 km)"
    );
    assert!(
        (first_vertex_world(&m, o) - want).length() < 1e-4,
        "{:?} vs {:?}",
        first_vertex_world(&m, o),
        want
    );
}

#[test]
fn a_second_model_in_another_coordinate_system_is_placed_at_the_origin() {
    // the project starts at 0,0,0 (a local model); the second file is in a national grid, 6 500 km away
    let first = raw("a", DVec3::new(10.0, 20.0, 3.0), 10.0);
    let project = first.center();
    let far_world = DVec3::new(6_500_000.123, 5_600_000.456, 400.789);
    let second = raw("b", far_world, 10.0);
    let want = second.elements[0].tris[0][0];

    // before: built with the project origin, the local coordinates are millions of metres and a float is 0.5 m coarse
    let naive = bimrust::build_model(raw("b", far_world, 10.0), "b.ifc", project);
    let err_naive = (first_vertex_world(&naive, project) - want).length();
    assert!(
        err_naive > 0.1,
        "the old way was half a metre coarse: {err_naive}"
    );

    // now: the model is placed at the project origin and keeps its shape to the 0.1 mm
    let (o, moved) = placement_origin(second.center(), project);
    let d = moved.expect("it is farther than the limit");
    assert!(d.length() > FAR_FROM_ORIGIN_M);
    let m = bimrust::build_model(second, "b.ifc", o);
    assert!(
        m.pos.iter().all(|p| p.x.abs() < 10.0 && p.y.abs() < 10.0),
        "placed at the origin: small local x / y"
    );
    assert!((first_vertex_world(&m, o) - want).length() < 1e-4);
    // the size of the model is exact (a 10 m cube)
    let (mn, mx) = m.pos.iter().fold(
        (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
        |(a, b), p| (a.min(*p), b.max(*p)),
    );
    assert!(((mx - mn) - glam::Vec3::splat(10.0)).abs().max_element() < 1e-3);
}

#[test]
fn models_near_each_other_or_the_origin_are_not_moved() {
    let p = DVec3::new(500.0, 300.0, 10.0);
    assert_eq!(
        placement_origin(p + DVec3::new(1000.0, 0.0, 0.0), p).1,
        None
    );
    assert_eq!(
        placement_origin(p + DVec3::new(19_000.0, 0.0, 0.0), p).1,
        None
    );
    assert!(placement_origin(p + DVec3::new(25_000.0, 0.0, 0.0), p)
        .1
        .is_some());
    // a damaged (not finite) centre is never "moved"
    assert_eq!(placement_origin(DVec3::new(f64::NAN, 0.0, 0.0), p).1, None);
}

#[test]
fn clash_detection_is_exact_at_a_million_metres() {
    // two overlapping 2 m cubes in a survey grid: the clash point must lie inside their overlap, to the millimetre
    let w = DVec3::new(1_234_567.891, 7_654_321.012, 250.5);
    let a = raw("a", w, 2.0);
    let b = raw("b", w + DVec3::new(1.0, 0.0, 0.0), 2.0);
    let o = a.center();
    let mut app = App::new(vec![]);
    app.models
        .push(Some(Arc::new(bimrust::build_model(a, "a.ifc", o))));
    app.models
        .push(Some(Arc::new(bimrust::build_model(b, "b.ifc", o))));
    *app.origin.lock().unwrap() = Some(o);
    app.clash.tests[0].a = Selector {
        kind: SelKind::Model,
        value: "a.ifc".into(),
    };
    app.clash.tests[0].b = Selector {
        kind: SelKind::Model,
        value: "b.ifc".into(),
    };
    app.run_clash_blocking(0);
    let res = &app.clash.tests[0].results;
    assert!(!res.is_empty(), "the overlapping cubes clash");
    for r in res {
        let world = o + glam::Vec3::from(r.point).as_dvec3();
        // the overlap is x in [w.x, w.x + 1], y in [w.y - 1, w.y + 1], z in [w.z - 1, w.z + 1]
        assert!(
            world.x >= w.x - 1e-3 && world.x <= w.x + 1.0 + 1e-3,
            "x {world:?}"
        );
        assert!(
            (world.y - w.y).abs() <= 1.0 + 1e-3 && (world.z - w.z).abs() <= 1.0 + 1e-3,
            "{world:?}"
        );
    }
}
