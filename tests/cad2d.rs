//! 2D CAD drawings (src/cad2d.rs): the geometry of DWG and DXF drawings as segments - arcs, bulges, blocks with
//! rotation / scale / arrays, layers and colours - and the speed of reading a big one.
use acadrust::entities::{Arc as AcArc, Circle, Insert, Line, LwPolyline};
use acadrust::tables::{BlockRecord, Layer};
use acadrust::types::{Color, Vector2, Vector3};
use acadrust::{CadDocument, DwgWriter, DxfVersion, DxfWriter, EntityType, TableEntry};
use bimrust::cad2d::{self, Drawing};

/// the real coordinates of the segments (stored + origin)
fn real(d: &Drawing) -> Vec<[f64; 4]> {
    d.segs
        .iter()
        .map(|s| {
            [
                s.a[0] as f64 + d.origin[0],
                s.a[1] as f64 + d.origin[1],
                s.b[0] as f64 + d.origin[0],
                s.b[1] as f64 + d.origin[1],
            ]
        })
        .collect()
}

fn dir() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mb_cad2d_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn dwg(doc: &CadDocument, name: &str) -> Drawing {
    let p = dir().join(name);
    std::fs::write(&p, DwgWriter::write_to_vec(doc).unwrap()).unwrap();
    cad2d::load(&p.to_string_lossy(), &|_, _| {}).unwrap_or_else(|e| panic!("{e}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn lines_circles_arcs_and_bulges() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    doc.add_entity(EntityType::Line(Line::from_coords(
        0.0, 0.0, 0.0, 10.0, 0.0, 0.0,
    )))
    .unwrap();
    doc.add_entity(EntityType::Circle(Circle::from_coords(
        100.0, 100.0, 0.0, 5.0,
    )))
    .unwrap();
    let mut a = AcArc::new();
    a.center = Vector3::new(0.0, 50.0, 0.0);
    a.radius = 2.0;
    a.start_angle = 0.0;
    a.end_angle = std::f64::consts::FRAC_PI_2;
    doc.add_entity(EntityType::Arc(a)).unwrap();
    // a semicircle: bulge 1 from (200,0) to (202,0), counter-clockwise = below the chord; -1 = above
    for (b, y) in [(1.0, 0.0), (-1.0, 10.0)] {
        let mut p = LwPolyline::new();
        p.add_point(Vector2::new(200.0, y));
        p.add_point(Vector2::new(202.0, y));
        p.vertices[0].bulge = b;
        doc.add_entity(EntityType::LwPolyline(p)).unwrap();
    }
    let d = dwg(&doc, "basic.dwg");
    let segs = real(&d);
    assert!(
        segs.iter()
            .any(|s| near(s[0], 0.0) && near(s[2], 10.0) && near(s[1], 0.0)),
        "the line"
    );
    // the circle: every point 5 from its centre, closed, enough segments to look round
    let circ: Vec<&[f64; 4]> = segs
        .iter()
        .filter(|s| (s[0] - 100.0).abs() < 6.0 && (s[1] - 100.0).abs() < 6.0)
        .collect();
    assert!(circ.len() >= 48, "{} segments", circ.len());
    assert!(circ.iter().all(|s| near(
        ((s[0] - 100.0).powi(2) + (s[1] - 100.0).powi(2)).sqrt(),
        5.0
    )));
    // the arc: from (2,50) to (0,52), a quarter turn
    let arc: Vec<&[f64; 4]> = segs
        .iter()
        .filter(|s| s[1] >= 49.9 && s[1] <= 52.1 && s[0] < 2.1 && s[0] > -0.1)
        .collect();
    assert!(
        arc.first()
            .map(|s| near(s[0], 2.0) && near(s[1], 50.0))
            .unwrap_or(false),
        "starts at angle 0: {arc:?}"
    );
    assert!(
        arc.iter().any(|s| near(s[2], 0.0) && near(s[3], 52.0)),
        "ends at angle 90"
    );
    // the bulges: all points on the circle of radius 1 around (201, y), on the right side of the chord
    let below: Vec<&[f64; 4]> = segs
        .iter()
        .filter(|s| {
            s[0] > 199.9 && s[1] < 5.0 && s[0] < 202.1 && !near(s[1], s[3])
                || (s[0] > 199.9 && s[1] < 5.0 && s[0] < 202.1 && s[1] < -1e-6)
        })
        .collect();
    assert!(!below.is_empty());
    assert!(
        below
            .iter()
            .all(|s| near(((s[0] - 201.0).powi(2) + s[1].powi(2)).sqrt(), 1.0)),
        "radius 1 around (201, 0)"
    );
    assert!(
        below.iter().all(|s| s[1] <= 1e-6 && s[3] <= 1e-6),
        "bulge 1 curves below the chord"
    );
    let above: Vec<&[f64; 4]> = segs
        .iter()
        .filter(|s| s[0] > 199.9 && s[1] > 9.0 && s[0] < 202.1)
        .collect();
    assert!(above
        .iter()
        .all(|s| near(((s[0] - 201.0).powi(2) + (s[1] - 10.0).powi(2)).sqrt(), 1.0)));
    assert!(
        above
            .iter()
            .all(|s| s[1] >= 10.0 - 1e-6 && s[3] >= 10.0 - 1e-6),
        "bulge -1 curves above the chord: {above:?}"
    );
}

/// A bulge is the tangent of a quarter of the angle: the arc has that angle, not the rest of the circle.
#[test]
fn a_bulged_segment_is_the_arc_of_its_own_angle() {
    for deg in [1.0f64, 30.0, 90.0, 179.0, 181.0, 270.0, 303.0] {
        for sign in [1.0, -1.0] {
            let mut doc = CadDocument::with_version(DxfVersion::AC1032);
            let mut p = LwPolyline::new();
            p.add_point(Vector2::new(0.0, 0.0));
            p.add_point(Vector2::new(2.0, 0.0));
            p.vertices[0].bulge = sign * (deg.to_radians() / 4.0).tan();
            doc.add_entity(EntityType::LwPolyline(p)).unwrap();
            let segs = real(&dwg(&doc, "bulge.dwg"));
            let len: f64 = segs.iter().map(|s| (s[2] - s[0]).hypot(s[3] - s[1])).sum();
            let half = deg.to_radians() / 2.0;
            let want = 2.0 * half / half.sin();
            assert!((len / want - 1.0).abs() < 0.01, "{sign} x {deg} degrees: length {len}, expected {want}");
            // the farthest point from the chord is at bulge x half the chord; a positive bulge goes below it
            let far = segs.iter().flat_map(|s| [s[1], s[3]]).fold(0.0f64, |m, y| if y.abs() > m.abs() { y } else { m });
            let sagitta = -sign * (half / 2.0).tan();
            assert!((far - sagitta).abs() < 0.01 * sagitta.abs().max(0.1), "{sign} x {deg} degrees: {far}, expected {sagitta}");
        }
    }
}

#[test]
fn blocks_are_placed_rotated_scaled_and_repeated() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    let mut br = BlockRecord::new("B1");
    let h = doc.allocate_handle();
    br.set_handle(h);
    br.block_entity_handle = doc.allocate_handle();
    br.block_end_handle = doc.allocate_handle();
    doc.block_records.add(br).unwrap();
    let mut l = EntityType::Line(Line::from_coords(0.0, 0.0, 0.0, 1.0, 0.0, 0.0));
    l.common_mut().owner_handle = h;
    doc.add_entity(l).unwrap();
    let mut ins = Insert::new("B1", Vector3::new(10.0, 5.0, 0.0));
    ins.set_x_scale(2.0);
    ins.set_y_scale(2.0);
    ins.rotation = std::f64::consts::FRAC_PI_2;
    ins.column_count = 2;
    ins.column_spacing = 5.0;
    doc.add_entity(EntityType::Insert(ins)).unwrap();
    let d = dwg(&doc, "block.dwg");
    let segs = real(&d);
    assert_eq!(segs.len(), 2, "one segment per copy: {segs:?}");
    // length 1 x scale 2, turned 90 degrees: from (10,5) up to (10,7); the second copy 5 further along the turned x axis
    assert!(
        segs.iter()
            .any(|s| near(s[0], 10.0) && near(s[1], 5.0) && near(s[2], 10.0) && near(s[3], 7.0)),
        "{segs:?}"
    );
    assert!(
        segs.iter()
            .any(|s| near(s[0], 10.0) && near(s[1], 10.0) && near(s[2], 10.0) && near(s[3], 12.0)),
        "{segs:?}"
    );
    assert_eq!(
        d.counts
            .iter()
            .find(|c| c.0 == "Block reference")
            .map(|c| c.1),
        Some(1)
    );
}

#[test]
fn layers_colours_and_visibility() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    let mut red = Layer::new("RED");
    red.color = Color::Index(1);
    let mut off = Layer::new("OFF");
    off.flags.off = true;
    doc.layers.add(red).unwrap();
    doc.layers.add(off).unwrap();
    let mut a = Line::from_coords(0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
    a.common.layer = "RED".into();
    let mut b = Line::from_coords(0.0, 1.0, 0.0, 1.0, 1.0, 0.0);
    b.common.layer = "RED".into();
    b.common.color = Color::Rgb {
        r: 10,
        g: 20,
        b: 30,
    };
    let mut c = Line::from_coords(0.0, 2.0, 0.0, 1.0, 2.0, 0.0);
    c.common.layer = "OFF".into();
    for l in [a, b, c] {
        doc.add_entity(EntityType::Line(l)).unwrap();
    }
    let d = dwg(&doc, "layers.dwg");
    let red = d.layers.iter().position(|l| &*l.name == "RED").unwrap();
    let off = d.layers.iter().position(|l| &*l.name == "OFF").unwrap();
    assert_eq!(d.layers[red].rgb, [255, 0, 0], "ACI 1 is red");
    assert!(
        d.layers[red].on && !d.layers[off].on,
        "the off layer is listed and starts hidden"
    );
    assert_eq!(
        d.segs
            .iter()
            .filter(|s| s.layer as usize == red && s.rgb == [255, 0, 0])
            .count(),
        1,
        "by layer"
    );
    assert_eq!(
        d.segs.iter().filter(|s| s.rgb == [10, 20, 30]).count(),
        1,
        "true colour of the entity"
    );
    assert_eq!(d.layers[off].segs, 1);
}

#[test]
fn dxf_and_dwg_give_the_same_drawing_and_the_grid_finds_everything_once() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    for i in 0..2000 {
        let (x, y) = ((i % 50) as f64 * 3.0, (i / 50) as f64 * 3.0);
        doc.add_entity(EntityType::Line(Line::from_coords(
            x,
            y,
            0.0,
            x + 2.0,
            y + 1.0,
            0.0,
        )))
        .unwrap();
    }
    // a long line across everything
    doc.add_entity(EntityType::Line(Line::from_coords(
        -10.0, 60.0, 0.0, 200.0, 61.0, 0.0,
    )))
    .unwrap();
    let a = dwg(&doc, "same.dwg");
    let p = dir().join("same.dxf");
    std::fs::write(&p, DxfWriter::new(&doc).write_to_vec().unwrap()).unwrap();
    let b = cad2d::load(&p.to_string_lossy(), &|_, _| {}).unwrap();
    assert_eq!(a.segs.len(), 2001);
    assert_eq!(a.segs.len(), b.segs.len(), "DWG and DXF");
    let (mut ra, mut rb) = (real(&a), real(&b));
    let key = |s: &[f64; 4]| ((s[0] * 1000.0) as i64, (s[1] * 1000.0) as i64);
    ra.sort_by_key(key);
    rb.sort_by_key(key);
    assert!(ra
        .iter()
        .zip(&rb)
        .all(|(x, y)| x.iter().zip(y).all(|(p, q)| near(*p, *q))));
    // the grid: the whole drawing gives every segment exactly once, a small window gives a few
    let (mut seen, mut out) = (Vec::new(), Vec::new());
    a.grid.visible(
        [
            a.bounds[0] - 1.0,
            a.bounds[1] - 1.0,
            a.bounds[2] + 1.0,
            a.bounds[3] + 1.0,
        ],
        &mut seen,
        1,
        a.segs.len(),
        &mut out,
    );
    let mut all = out.clone();
    all.sort_unstable();
    all.dedup();
    assert_eq!((out.len(), all.len()), (2001, 2001), "every segment once");
    a.grid
        .visible([-0.5, -0.5, 4.0, 2.0], &mut seen, 2, a.segs.len(), &mut out);
    assert!(
        out.len() < 40 && out.len() >= 2,
        "a small window: {}",
        out.len()
    );
    // every segment that really touches the window is among them
    let win = [-0.5f32, -0.5, 4.0, 2.0];
    let touching = a
        .segs
        .iter()
        .enumerate()
        .filter(|(_, s)| {
            s.a[0].min(s.b[0]) <= win[2]
                && s.a[0].max(s.b[0]) >= win[0]
                && s.a[1].min(s.b[1]) <= win[3]
                && s.a[1].max(s.b[1]) >= win[1]
        })
        .count();
    assert!(touching > 0);
    let found: std::collections::HashSet<u32> = out.iter().copied().collect();
    for (i, s) in a.segs.iter().enumerate() {
        if s.a[0].min(s.b[0]) <= win[2]
            && s.a[0].max(s.b[0]) >= win[0]
            && s.a[1].min(s.b[1]) <= win[3]
            && s.a[1].max(s.b[1]) >= win[1]
        {
            assert!(found.contains(&(i as u32)), "segment {i} is in the window");
        }
    }
}

#[test]
fn mtext_codes_are_removed_and_bad_files_are_refused() {
    assert_eq!(
        cad2d::clean_mtext("{\\fArial|b1;Hello}\\Pworld \\H2.5;x"),
        "Hello\nworld x"
    );
    assert_eq!(cad2d::clean_mtext("a\\~b"), "a b");
    let p = dir().join("bad.dwg");
    std::fs::write(&p, b"not a drawing").unwrap();
    assert!(cad2d::load(&p.to_string_lossy(), &|_, _| {}).is_err());
    assert!(cad2d::load("missing.dwg", &|_, _| {}).is_err());
    assert!(cad2d::load("x.pdf", &|_, _| {}).is_err());
}

/// 300,000 entities: the reader, the segments and the grid in a couple of seconds
#[test]
fn a_big_drawing_loads_fast() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    for i in 0..300_000usize {
        let (x, y) = ((i % 600) as f64 * 3.0, (i / 600) as f64 * 3.0);
        if i % 2 == 0 {
            doc.add_entity(EntityType::Line(Line::from_coords(
                x,
                y,
                0.0,
                x + 2.0,
                y + 1.0,
                0.0,
            )))
            .unwrap();
        } else {
            let mut p = LwPolyline::new();
            for k in 0..5 {
                p.add_point(Vector2::new(x + k as f64 * 0.4, y + (k % 2) as f64));
            }
            doc.add_entity(EntityType::LwPolyline(p)).unwrap();
        }
    }
    let path = dir().join("big.dwg");
    std::fs::write(&path, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let d = cad2d::load(&path.to_string_lossy(), &|_, _| {}).unwrap();
    let secs = t.elapsed().as_secs_f64();
    eprintln!("{} segments in {:.2} s", d.segs.len(), secs);
    assert_eq!(d.segs.len(), 150_000 + 150_000 * 4);
    assert!(secs < 12.0, "{secs:.1} s");
    let _ = std::fs::remove_dir_all(dir());
}

/// A drawing in the 3D view (like Navisworks): its lines and texts on the plane Z = 0, one element per entity with
/// its properties, blocks with 3D faces and lines are one element
#[test]
fn a_drawing_comes_into_the_3d_model_with_its_lines_texts_and_properties() {
    use acadrust::entities::{Face3D, Text};
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    doc.header.insertion_units = 4; // mm
    let mut l = Line::from_coords(1000.0, 2000.0, 300.0, 4000.0, 2000.0, 300.0);
    l.common.layer = "WALLS".into();
    doc.layers.add(Layer::new("WALLS")).unwrap();
    doc.add_entity(EntityType::Line(l)).unwrap();
    let mut t = Text::new();
    t.value = "Room 101".into();
    t.insertion_point = Vector3::new(1500.0, 2500.0, 0.0);
    t.height = 250.0;
    doc.add_entity(EntityType::Text(t)).unwrap();
    // a block with a 3D face and a line: one element with both
    let mut br = BlockRecord::new("MIX");
    let h = doc.allocate_handle();
    br.set_handle(h);
    br.block_entity_handle = doc.allocate_handle();
    br.block_end_handle = doc.allocate_handle();
    doc.block_records.add(br).unwrap();
    let mut f = EntityType::Face3D(Face3D::new(
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(100.0, 0.0, 0.0),
        Vector3::new(100.0, 100.0, 50.0),
        Vector3::new(0.0, 100.0, 50.0),
    ));
    f.common_mut().owner_handle = h;
    doc.add_entity(f).unwrap();
    let mut bl = EntityType::Line(Line::from_coords(0.0, 0.0, 0.0, 0.0, 500.0, 0.0));
    bl.common_mut().owner_handle = h;
    doc.add_entity(bl).unwrap();
    doc.add_entity(EntityType::Insert(Insert::new(
        "MIX",
        Vector3::new(5000.0, 0.0, 0.0),
    )))
    .unwrap();
    let p = dir().join("lines3d.dwg");
    std::fs::write(&p, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    let raw = bimrust::load_any(&p.to_string_lossy(), &|_, _| {}, None).unwrap();
    let lines = raw.lines.as_ref().expect("the drawing keeps its lines");
    // millimetres -> metres, the line flat on Z = 0
    let line_el = raw
        .elements
        .iter()
        .position(|e| e.ifc_type == "Line")
        .expect("the line is an element");
    let g = lines
        .groups
        .iter()
        .find(|g| g.0 as usize == line_el)
        .unwrap();
    let s = lines.segs[g.1 as usize];
    assert!(
        (s[0].x - 1.0).abs() < 1e-6 && (s[1].x - 4.0).abs() < 1e-6 && (s[0].y - 2.0).abs() < 1e-6,
        "{s:?}"
    );
    assert_eq!((s[0].z, s[1].z), (0.0, 0.0), "on the plane Z = 0");
    let props = &raw.elements[line_el].props;
    let has = |g: &str, n: &str, v: &str| {
        props
            .iter()
            .any(|p| &*p.group == g && &*p.name == n && &*p.value == v)
    };
    assert!(
        has("Element", "Layer", "WALLS")
            && has("Element", "Entity", "Line")
            && has("Geometry", "Length", "3000.000"),
        "{:?}",
        props
            .iter()
            .map(|p| format!("{}.{}={}", p.group, p.name, p.value))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        raw.elements[line_el].storey, "WALLS",
        "the tree groups by layer"
    );
    // the text: its element, value, height in metres
    let tx = lines
        .texts
        .iter()
        .find(|t| t.text == "Room 101")
        .expect("the text");
    assert!((tx.height - 0.25).abs() < 1e-9 && tx.pos.z == 0.0);
    assert!(raw.elements[tx.elem as usize]
        .props
        .iter()
        .any(|p| &*p.name == "Value" && &*p.value == "Room 101"));
    // the block: one element with the triangles of the 3D face and the line of the block
    let blocks: Vec<usize> = raw
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.ifc_type == "Block")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(blocks.len(), 1, "one element for the block reference");
    assert_eq!(raw.elements[blocks[0]].tris.len(), 2, "the 3D face");
    assert!(
        lines
            .groups
            .iter()
            .any(|g| g.0 as usize == blocks[0] && g.2 == 1),
        "and its line"
    );
    // the 3D face is not drawn as an outline too
    assert_eq!(
        lines.segs.len(),
        2,
        "the line + the block's line: {:?}",
        lines.segs
    );
    // into the model: the boxes include the lines, nothing is lost
    let o = raw.center();
    let m = bimrust::build_model(raw, "lines3d.dwg", o);
    let ls = m.lines.as_ref().unwrap();
    assert_eq!(ls.pos.len(), 4);
    assert!(
        m.elements[line_el].aabb.is_valid(),
        "a line element has a box (zoom to it, select it in the tree)"
    );
}

/// a 2D-only drawing is a model now (it used to be refused as "no 3D model")
#[test]
fn a_2d_only_drawing_opens_as_a_model() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    for i in 0..10 {
        doc.add_entity(EntityType::Line(Line::from_coords(
            i as f64, 0.0, 0.0, i as f64, 5.0, 0.0,
        )))
        .unwrap();
    }
    let p = dir().join("only2d.dwg");
    std::fs::write(&p, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    let raw = bimrust::load_any(&p.to_string_lossy(), &|_, _| {}, None).unwrap();
    assert_eq!(raw.elements.len(), 10);
    assert_eq!(raw.lines.as_ref().map(|l| l.segs.len()), Some(10));
    let p = dir().join("only2d.dxf");
    std::fs::write(&p, DxfWriter::new(&doc).write_to_vec().unwrap()).unwrap();
    let raw = bimrust::load_any(&p.to_string_lossy(), &|_, _| {}, None).unwrap();
    assert_eq!(
        raw.lines.as_ref().map(|l| l.segs.len()),
        Some(10),
        "DXF the same"
    );
}

/// Picking: a click near a line or a text of a drawing selects its element (with its properties), a click far
/// from them does not; hidden layers cannot be picked.
#[test]
fn lines_and_texts_of_a_drawing_can_be_picked() {
    use acadrust::entities::Text;
    use bimrust::app::App;
    use glam::Vec3;
    use std::sync::Arc;
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    doc.header.insertion_units = 6; // metres
    doc.add_entity(EntityType::Line(Line::from_coords(
        0.0, 0.0, 0.0, 10.0, 0.0, 0.0,
    )))
    .unwrap();
    let mut t = Text::new();
    t.value = "ROOM".into();
    t.insertion_point = Vector3::new(2.0, 6.0, 0.0);
    t.height = 0.5;
    doc.add_entity(EntityType::Text(t)).unwrap();
    let p = dir().join("pick.dwg");
    std::fs::write(&p, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    let raw = bimrust::load_any(&p.to_string_lossy(), &|_, _| {}, None).unwrap();
    let o = raw.center();
    let model = Arc::new(bimrust::build_model(raw, "pick.dwg", o));
    let line_e = model
        .elements
        .iter()
        .position(|e| e.ifc_type == "Line")
        .unwrap() as u32;
    let text_e = model
        .elements
        .iter()
        .position(|e| e.ifc_type == "Text")
        .unwrap() as u32;
    let mut app = App::new(vec![]);
    app.models.push(Some(model.clone()));
    *app.origin.lock().unwrap() = Some(o);
    app.vp_rect = [0.0, 0.0, 1600.0, 900.0];
    // the model is centred on the line (x -5..5, y 0): the text sits at local (-3, 6)
    let down = Vec3::NEG_Z;
    let hit = app
        .pick(Vec3::new(0.5, 0.02, 5.0), down)
        .expect("a click on the line");
    assert_eq!(hit.0.e, line_e, "the line");
    assert!(
        (hit.2.z).abs() < 1e-3,
        "the hit point is on the plane Z = 0"
    );
    let hit = app
        .pick(Vec3::new(-3.0, 6.25, 5.0), down)
        .expect("a click on the text");
    assert_eq!(hit.0.e, text_e, "the text");
    assert!(
        app.pick(Vec3::new(0.0, 3.0, 5.0), down).is_none(),
        "nothing between them"
    );
    // turned off in Display: not pickable
    app.show_lines = false;
    assert!(
        app.pick(Vec3::new(0.5, 0.02, 5.0), down).is_none(),
        "Lines off"
    );
    app.show_lines = true;
    app.show_text = false;
    assert!(
        app.pick(Vec3::new(-3.0, 6.25, 5.0), down).is_none(),
        "Text off"
    );
}

/// The lines and texts of a drawing survive the cache (written next to the .bimc, read back the same); a damaged
/// lines file is ignored, not trusted
#[test]
fn the_lines_of_a_drawing_survive_the_cache() {
    use bimrust::model::{RawLines, RawText3};
    use glam::DVec3;
    let l = RawLines {
        segs: vec![
            [DVec3::new(1.0, 2.0, 0.0), DVec3::new(3.0, 4.0, 0.0)],
            [DVec3::new(-1e6, 5.5, 0.0), DVec3::new(7.0, 8.0, 0.0)],
        ],
        col: vec![[1, 2, 3, 255], [4, 5, 6, 255]],
        groups: vec![(0, 0, 1), (3, 1, 1)],
        texts: vec![RawText3 {
            pos: DVec3::new(9.0, 10.0, 0.0),
            height: 0.25,
            rot: 0.5,
            text: "Cameră 101 ăîșț".into(),
            elem: 3,
            col: [7, 8, 9, 255],
        }],
    };
    let cache = dir().join("x.dwg.v2.bimc").to_string_lossy().to_string();
    bimrust::bimc::write_lines(&l, &cache).unwrap();
    let b = bimrust::bimc::read_lines(&cache).expect("read back");
    assert_eq!(b.segs, l.segs);
    assert_eq!(b.col, l.col);
    assert_eq!(b.groups, l.groups);
    assert_eq!(
        (
            b.texts[0].text.as_str(),
            b.texts[0].elem,
            b.texts[0].height,
            b.texts[0].pos
        ),
        ("Cameră 101 ăîșț", 3, 0.25, DVec3::new(9.0, 10.0, 0.0))
    );
    // damaged: cut in the middle -> nothing, not a partial or a crash
    let f = format!("{cache}.lines");
    let bytes = std::fs::read(&f).unwrap();
    std::fs::write(&f, &bytes[..bytes.len() / 2]).unwrap();
    assert!(bimrust::bimc::read_lines(&cache).is_none());
    std::fs::write(&f, b"MBLN1\xff\xff\xff\xff").unwrap();
    assert!(
        bimrust::bimc::read_lines(&cache).is_none(),
        "a huge count is refused"
    );
    // the drawings have a cache name of their own (the old caches without lines are not used)
    assert!(bimrust::bimc::cache_path("a/b.DWG").ends_with(".v2.bimc"));
    assert!(bimrust::bimc::cache_path("a/b.ifc").ends_with("b.ifc.bimc"));
}

/// A polyline drawn on a tilted plane (its normal is not Z) is placed through its OCS, where it really is
#[test]
fn a_polyline_on_a_tilted_plane_lands_where_it_is() {
    let mut doc = CadDocument::with_version(DxfVersion::AC1032);
    let mut p = LwPolyline::new();
    // normal = +X: the OCS x axis is world Y, the OCS y axis is world Z, the elevation is along X
    p.normal = Vector3::new(1.0, 0.0, 0.0);
    p.elevation = 100.0;
    p.add_point(Vector2::new(5.0, 7.0));
    p.add_point(Vector2::new(6.0, 7.0));
    doc.add_entity(EntityType::LwPolyline(p)).unwrap();
    let d = dwg(&doc, "tilted.dwg");
    let s = real(&d)[0];
    assert!(
        near(s[0], 100.0) && near(s[1], 5.0) && near(s[2], 100.0) && near(s[3], 6.0),
        "world x = elevation, world y = OCS x: {s:?}"
    );
}
