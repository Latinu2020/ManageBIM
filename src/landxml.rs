//! LandXML reader (Autodesk Civil 3D, Bentley OpenRoads, 12d Model, Trimble...), with no external libraries.
//!
//! Read: TIN surfaces (points + faces), alignments (horizontal geometry + vertical profile) as 3D lines,
//! parcels and plan features as outlines, pipes (circular / elliptical / rectangular) as solids and COGO points
//! as markers. LandXML coordinates are Northing, Easting, Elevation; ManageBIM is X = Easting, Y = Northing, Z up.
//! The file is scanned as a stream: a surface with millions of points does not become an XML tree in memory.
use crate::formats::{prop, valid};
use crate::model::{RawElement, RawLines, RawModel};
use glam::DVec3;
use std::collections::HashMap;

/// Linear unit -> metres (`Units/Metric linearUnit`, `Units/Imperial linearUnit`).
pub fn linear_scale(unit: &str) -> Option<f64> {
    Some(
        match unit
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '_'], "")
            .as_str()
        {
            "meter" | "metre" | "m" => 1.0,
            "millimeter" | "millimetre" | "mm" => 0.001,
            "centimeter" | "centimetre" | "cm" => 0.01,
            "kilometer" | "kilometre" | "km" => 1000.0,
            "foot" | "feet" | "ft" => 0.3048,
            "ussurveyfoot" | "usfoot" | "surveyfoot" => 1200.0 / 3937.0,
            "inch" | "in" => 0.0254,
            "yard" | "yd" => 0.9144,
            "mile" | "mi" => 1609.344,
            _ => return None,
        },
    )
}

pub fn load_landxml(path: &str, progress: &dyn Fn(f32, &str)) -> Result<RawModel, String> {
    progress(0.02, "Reading LandXML");
    let data = std::fs::read(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let cow = String::from_utf8_lossy(&data);
    let text: &str = cow.strip_prefix('\u{feff}').unwrap_or(cow.as_ref());
    check_root(path, text)?;

    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<Frame> = Vec::new();
    let mut ctx = Ctx::new();
    let mut tags = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            let j = text[i..].find('<').map(|j| i + j).unwrap_or(bytes.len());
            let t = &text[i..j];
            if !t.trim().is_empty() {
                on_text(t, &stack, &mut ctx);
            }
            i = j;
            continue;
        }
        if text[i..].starts_with("<!--") {
            match text[i + 4..].find("-->") {
                Some(j) => i += 4 + j + 3,
                None => break,
            }
            continue;
        }
        if text[i..].starts_with("<![CDATA[") {
            let start = i + 9;
            match text[start..].find("]]>") {
                Some(j) => {
                    let t = &text[start..start + j];
                    if !t.trim().is_empty() {
                        on_text(t, &stack, &mut ctx);
                    }
                    i = start + j + 3;
                }
                None => break,
            }
            continue;
        }
        if text[i..].starts_with("<?") || text[i..].starts_with("<!") {
            match text[i..].find('>') {
                Some(j) => i += j + 1,
                None => break,
            }
            continue;
        }
        // the end of the tag, skipping the > inside quoted attributes
        let mut j = i + 1;
        let mut quote = 0u8;
        while j < bytes.len() {
            let c = bytes[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        if j >= bytes.len() {
            break;
        }
        let inner = &text[i + 1..j];
        i = j + 1;
        tags += 1;
        if tags.is_multiple_of(100_000) {
            progress(
                0.05 + 0.85 * (i as f32 / bytes.len().max(1) as f32),
                "Reading LandXML",
            );
        }
        if inner.starts_with('/') {
            if let Some(f) = stack.pop() {
                on_end(f.name, &mut ctx);
            }
        } else {
            let self_closing = inner.trim_end().ends_with('/');
            let inner = if self_closing {
                inner.trim_end().trim_end_matches('/')
            } else {
                inner
            };
            let (name, attrs) = split_tag(inner);
            on_start(name, attrs, &mut ctx);
            if self_closing {
                on_end(name, &mut ctx);
            } else {
                stack.push(Frame { name, attrs });
            }
        }
    }
    if !ctx.cogo.is_empty() {
        finish_cogo(&mut ctx);
    }
    progress(0.98, "Building the LandXML model");

    if ctx.elements.is_empty() {
        return Err(format!(
            "{}: no 3D geometry found in this LandXML (no surfaces, alignments, parcels, plan features or pipes with coordinates).",
            crate::file_name(path)
        ));
    }
    let info = build_info(&ctx);
    let lines = if ctx.lines.segs.is_empty() {
        None
    } else {
        Some(ctx.lines)
    };
    Ok(RawModel {
        lines,
        elements: ctx.elements,
        info,
        warnings: ctx.warnings,
    })
}

/// The properties shown for the model: the file's header and what was read.
fn build_info(ctx: &Ctx) -> Vec<(String, String)> {
    let joined = |(a, b): &(String, String), sep: &str| {
        if b.is_empty() {
            a.clone()
        } else {
            format!("{a}{sep}{b}")
        }
    };
    let mut info = vec![("Format".to_string(), "LandXML".to_string())];
    if !ctx.version.is_empty() {
        info.push(("Version".into(), ctx.version.clone()));
    }
    if !ctx.unit_name.is_empty() {
        info.push((
            "Units".into(),
            format!(
                "{} ({})",
                ctx.unit_name,
                if ctx.metric { "metric" } else { "imperial" }
            ),
        ));
    }
    if !ctx.project.0.is_empty() {
        info.push(("Project".into(), joined(&ctx.project, " - ")));
    }
    if !ctx.application.0.is_empty() {
        info.push(("Application".into(), joined(&ctx.application, " ")));
    }
    if !ctx.coord_sys.is_empty() {
        info.push(("Coordinate system".into(), ctx.coord_sys.clone()));
    }
    info.push((
        "Coordinates".into(),
        "Northing, Easting, Elevation -> X = Easting, Y = Northing, Z = up".into(),
    ));
    let c = &ctx.counts;
    if c.surfaces > 0 {
        info.push((
            "Surfaces".into(),
            format!(
                "{} ({} points, {} triangles)",
                c.surfaces, c.surface_points, c.surface_tris
            ),
        ));
    }
    if c.alignments > 0 {
        info.push((
            "Alignments".into(),
            format!("{} ({} segments)", c.alignments, c.alignment_segments),
        ));
    }
    for (label, n) in [
        ("Parcels", c.parcels),
        ("Plan features", c.features),
        ("Pipes", c.pipes),
        ("Pipe structures", c.structures),
        ("COGO points", c.cogo),
    ] {
        if n > 0 {
            info.push((label.into(), n.to_string()));
        }
    }
    info
}

fn check_root(path: &str, text: &str) -> Result<(), String> {
    let mut s = text.trim_start();
    while s.starts_with("<?") || s.starts_with("<!") {
        match s.find('>') {
            Some(end) => s = s[end + 1..].trim_start(),
            None => break,
        }
    }
    if !s.starts_with('<') {
        return Err(format!("{}: not an XML file.", crate::file_name(path)));
    }
    let (name, _) = split_tag(&s[1..]);
    if !name.eq_ignore_ascii_case("LandXML") {
        return Err(format!(
            "{}: this XML is not a LandXML model (root element <{}>). Open a .landxml / .xml exported from Civil 3D, OpenRoads or 12d Model.",
            crate::file_name(path),
            name
        ));
    }
    Ok(())
}

struct Frame<'a> {
    name: &'a str,
    attrs: &'a str,
}

#[derive(Default)]
struct CoordTemp {
    start: Option<DVec3>,
    end: Option<DVec3>,
    center: Option<DVec3>,
    pi: Option<DVec3>,
    rot: String,
    /// in radians (the `delta` attribute converted with the angular unit)
    delta: Option<f64>,
    radius: Option<f64>,
}

struct SurfBuilder {
    name: String,
    surf_type: String,
    pts: Vec<DVec3>,
    id_map: HashMap<u32, usize>,
    faces: Vec<Vec<u32>>,
}

struct AlignBuilder {
    name: String,
    desc: String,
    sta_start: f64,
    segs: Vec<Vec<DVec3>>,
    profile: Vec<(f64, f64)>,
    profile_name: String,
}

struct LineBuilder {
    name: String,
    desc: String,
    code: String,
    segs: Vec<Vec<DVec3>>,
}

struct PipeBuilder {
    name: String,
    desc: String,
    attrs: Vec<(String, String)>,
    shape: String,
    radius: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    material: String,
    start: Option<DVec3>,
    end: Option<DVec3>,
}

/// A pipe-network structure (manhole, inlet, catch basin).
struct StructBuilder {
    name: String,
    desc: String,
    attrs: Vec<(String, String)>,
    shape: String,
    radius: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    center: Option<DVec3>,
    rim: Option<f64>,
    sump: Option<f64>,
}

#[derive(Default)]
struct Counts {
    surfaces: usize,
    surface_points: usize,
    surface_tris: usize,
    alignments: usize,
    alignment_segments: usize,
    parcels: usize,
    features: usize,
    pipes: usize,
    structures: usize,
    cogo: usize,
}

struct Ctx {
    scale: f64,
    angle: f64,
    unit_name: String,
    metric: bool,
    version: String,
    project: (String, String),
    application: (String, String),
    coord_sys: String,
    elements: Vec<RawElement>,
    lines: RawLines,
    warnings: Vec<String>,
    surf: Option<SurfBuilder>,
    align: Option<AlignBuilder>,
    parcel: Option<LineBuilder>,
    feature: Option<LineBuilder>,
    pipe: Option<PipeBuilder>,
    structure: Option<StructBuilder>,
    geom: Option<Vec<Vec<DVec3>>>,
    temp: CoordTemp,
    cogo: Vec<DVec3>,
    counts: Counts,
}

impl Ctx {
    fn new() -> Self {
        Ctx {
            scale: 1.0,
            angle: std::f64::consts::PI / 180.0,
            unit_name: String::new(),
            metric: true,
            version: String::new(),
            project: (String::new(), String::new()),
            application: (String::new(), String::new()),
            coord_sys: String::new(),
            elements: Vec::new(),
            lines: RawLines::default(),
            warnings: Vec::new(),
            surf: None,
            align: None,
            parcel: None,
            feature: None,
            pipe: None,
            structure: None,
            geom: None,
            temp: CoordTemp::default(),
            cogo: Vec::new(),
            counts: Counts::default(),
        }
    }
}

fn on_start(name: &str, attrs: &str, ctx: &mut Ctx) {
    match name {
        "LandXML" => {
            if let Some(v) = attr(attrs, "version") {
                ctx.version = v.to_string();
            }
        }
        "Metric" | "Imperial" => {
            let default = if name == "Imperial" { "foot" } else { "meter" };
            let unit = attr(attrs, "linearUnit").unwrap_or(default);
            ctx.unit_name = unit.to_string();
            ctx.metric = name == "Metric";
            match linear_scale(unit) {
                Some(s) => ctx.scale = s,
                None => ctx.warnings.push(format!(
                    "Unknown linear unit \"{unit}\" - coordinates are read as metres."
                )),
            }
            if let Some(a) = attr(attrs, "angularUnit") {
                ctx.angle = match a.to_ascii_lowercase().as_str() {
                    "radians" => 1.0,
                    "grads" | "gons" | "gradians" => std::f64::consts::PI / 200.0,
                    _ => std::f64::consts::PI / 180.0,
                };
            }
        }
        "Project" => {
            ctx.project = (
                attr(attrs, "name").unwrap_or("").to_string(),
                attr(attrs, "desc").unwrap_or("").to_string(),
            );
        }
        "Application" => {
            ctx.application = (
                attr(attrs, "name").unwrap_or("").to_string(),
                attr(attrs, "version").unwrap_or("").to_string(),
            );
        }
        "CoordinateSystem" => {
            if let Some(v) = attr(attrs, "epsgCode").or_else(|| attr(attrs, "name")) {
                ctx.coord_sys = v.to_string();
            }
        }
        "Surface" => {
            ctx.surf = Some(SurfBuilder {
                name: attr(attrs, "name").unwrap_or("Surface").to_string(),
                surf_type: String::new(),
                pts: Vec::new(),
                id_map: HashMap::new(),
                faces: Vec::new(),
            });
        }
        "Definition" => {
            if let Some(s) = ctx.surf.as_mut() {
                s.surf_type = attr(attrs, "surfType").unwrap_or("").to_string();
            }
        }
        "Alignment" => {
            let scale = ctx.scale;
            ctx.align = Some(AlignBuilder {
                name: attr(attrs, "name").unwrap_or("Alignment").to_string(),
                desc: attr(attrs, "desc").unwrap_or("").to_string(),
                sta_start: attr_f64(attrs, "staStart").unwrap_or(0.0) * scale,
                segs: Vec::new(),
                profile: Vec::new(),
                profile_name: String::new(),
            });
        }
        "CoordGeom" => {
            ctx.geom = Some(Vec::new());
        }
        "Line" | "Curve" | "Spiral" => {
            ctx.temp = CoordTemp::default();
            if name == "Curve" {
                ctx.temp.rot = attr(attrs, "rot").unwrap_or("").to_string();
                ctx.temp.delta = attr_f64(attrs, "delta").map(|v| v * ctx.angle);
                ctx.temp.radius = attr_f64(attrs, "radius").map(|v| v * ctx.scale);
            }
        }
        "ProfAlign" => {
            if let Some(a) = ctx.align.as_mut() {
                a.profile.clear();
                a.profile_name = attr(attrs, "name").unwrap_or("").to_string();
            }
        }
        "Parcel" => {
            ctx.parcel = Some(LineBuilder {
                name: attr(attrs, "name").unwrap_or("Parcel").to_string(),
                desc: attr(attrs, "desc").unwrap_or("").to_string(),
                code: String::new(),
                segs: Vec::new(),
            });
        }
        "PlanFeature" => {
            ctx.feature = Some(LineBuilder {
                name: attr(attrs, "name").unwrap_or("Plan feature").to_string(),
                desc: attr(attrs, "desc").unwrap_or("").to_string(),
                code: attr(attrs, "code").unwrap_or("").to_string(),
                segs: Vec::new(),
            });
        }
        "Pipe" => {
            ctx.pipe = Some(PipeBuilder {
                name: attr(attrs, "name").unwrap_or("Pipe").to_string(),
                desc: attr(attrs, "desc").unwrap_or("").to_string(),
                attrs: parse_attrs(attrs),
                shape: String::new(),
                radius: None,
                width: None,
                height: None,
                material: String::new(),
                start: None,
                end: None,
            });
        }
        "CircPipe" => {
            let scale = ctx.scale;
            if let Some(p) = ctx.pipe.as_mut() {
                p.shape = "circular".into();
                p.radius = attr_f64(attrs, "radius").map(|v| v * scale);
                p.material = attr(attrs, "material").unwrap_or("").to_string();
            }
        }
        "EllipticalPipe" => {
            let scale = ctx.scale;
            if let Some(p) = ctx.pipe.as_mut() {
                p.shape = "elliptical".into();
                p.width = attr_f64(attrs, "width")
                    .or_else(|| attr_f64(attrs, "majorAxis"))
                    .map(|v| v * scale);
                p.height = attr_f64(attrs, "height")
                    .or_else(|| attr_f64(attrs, "minorAxis"))
                    .map(|v| v * scale);
                p.material = attr(attrs, "material").unwrap_or("").to_string();
            }
        }
        "RectPipe" => {
            let scale = ctx.scale;
            if let Some(p) = ctx.pipe.as_mut() {
                p.shape = "rectangular".into();
                p.width = attr_f64(attrs, "width").map(|v| v * scale);
                p.height = attr_f64(attrs, "height").map(|v| v * scale);
                p.material = attr(attrs, "material").unwrap_or("").to_string();
            }
        }
        "Struct" => {
            ctx.structure = Some(StructBuilder {
                name: attr(attrs, "name").unwrap_or("Structure").to_string(),
                desc: attr(attrs, "desc").unwrap_or("").to_string(),
                attrs: parse_attrs(attrs),
                shape: String::new(),
                radius: None,
                width: None,
                height: None,
                center: None,
                rim: None,
                sump: None,
            });
        }
        "CircStruct" => {
            let scale = ctx.scale;
            if let Some(s) = ctx.structure.as_mut() {
                s.shape = "circular".into();
                s.radius = attr_f64(attrs, "radius").map(|v| v * scale);
            }
        }
        "BoxStruct" => {
            let scale = ctx.scale;
            if let Some(s) = ctx.structure.as_mut() {
                s.shape = "box".into();
                s.width = attr_f64(attrs, "width").map(|v| v * scale);
                s.height = attr_f64(attrs, "length")
                    .or_else(|| attr_f64(attrs, "height"))
                    .map(|v| v * scale);
            }
        }
        _ => {}
    }
}

fn on_text(text: &str, stack: &[Frame], ctx: &mut Ctx) {
    let t = text.trim();
    if t.is_empty() {
        return;
    }
    let Some(last) = stack.last() else { return };
    match last.name {
        "P" | "Pnt" => {
            if ctx.surf.is_some() && !stack.iter().any(|f| f.name == "Faces") {
                let Some(p) = parse_point(t, ctx.scale) else {
                    return;
                };
                if let Some(s) = ctx.surf.as_mut() {
                    let id = attr_u32(last.attrs, "id").unwrap_or(s.pts.len() as u32 + 1);
                    s.id_map.entry(id).or_insert(s.pts.len());
                    s.pts.push(p);
                }
            }
        }
        "F" => {
            if ctx.surf.is_some() && stack.iter().any(|f| f.name == "Faces") {
                let ids: Vec<u32> = t
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                if ids.len() >= 3 {
                    if let Some(s) = ctx.surf.as_mut() {
                        s.faces.push(ids);
                    }
                }
            }
        }
        "Start" | "End" | "Center" | "PI" => {
            let Some(p) = parse_point(t, ctx.scale) else {
                return;
            };
            if ctx.structure.is_some() && stack.iter().any(|f| f.name == "Struct") {
                if last.name == "Center" {
                    if let Some(s) = ctx.structure.as_mut() {
                        s.center = Some(p);
                    }
                }
                return;
            }
            let in_pipe = stack.iter().any(|f| f.name == "Pipe")
                && !stack.iter().any(|f| f.name == "CoordGeom");
            if in_pipe {
                if let Some(pipe) = ctx.pipe.as_mut() {
                    match last.name {
                        "Start" => pipe.start = Some(p),
                        "End" => pipe.end = Some(p),
                        _ => {}
                    }
                }
            } else if let Some(kind) = stack
                .iter()
                .rev()
                .find(|f| matches!(f.name, "Line" | "Curve" | "Spiral"))
                .map(|f| f.name)
            {
                set_temp_point(kind, last.name, p, &mut ctx.temp);
            }
        }
        "PVI" | "CircCurve" | "ParaCurve" => {
            if ctx.align.is_some() && stack.iter().any(|f| f.name == "ProfAlign") {
                let v: Vec<f64> = t
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                if v.len() >= 2 {
                    let scale = ctx.scale;
                    if let Some(a) = ctx.align.as_mut() {
                        a.profile.push((v[0] * scale, v[1] * scale));
                    }
                }
            }
        }
        "Rim" | "Sump" => {
            let scale = ctx.scale;
            if let Some(s) = ctx.structure.as_mut() {
                if let Ok(v) = t.parse::<f64>() {
                    let v = v * scale;
                    if last.name == "Rim" {
                        s.rim = Some(v);
                    } else {
                        s.sump = Some(v);
                    }
                }
            }
        }
        "CgPoint" => {
            if let Some(p) = parse_point(t, ctx.scale) {
                ctx.cogo.push(p);
            }
        }
        _ => {}
    }
}

/// Record one of the points that describe a horizontal geometry segment.
fn set_temp_point(kind: &str, tag: &str, p: DVec3, t: &mut CoordTemp) {
    match (kind, tag) {
        (_, "Start") => t.start = Some(p),
        (_, "End") => t.end = Some(p),
        ("Curve", "Center") => t.center = Some(p),
        ("Spiral", "PI") => t.pi = Some(p),
        _ => {}
    }
}

fn on_end(name: &str, ctx: &mut Ctx) {
    match name {
        "Line" | "Curve" | "Spiral" => {
            if let Some(seg) = build_geom(name, &ctx.temp) {
                ctx.geom.get_or_insert_with(Vec::new).push(seg);
            }
            ctx.temp = CoordTemp::default();
        }
        "CoordGeom" => {
            let segs = ctx.geom.take().unwrap_or_default();
            if let Some(a) = ctx.align.as_mut() {
                a.segs.extend(segs);
            } else if let Some(p) = ctx.parcel.as_mut() {
                p.segs.extend(segs);
            } else if let Some(f) = ctx.feature.as_mut() {
                f.segs.extend(segs);
            }
        }
        "Surface" => {
            if let Some(s) = ctx.surf.take() {
                finish_surface(s, ctx);
            }
        }
        "Alignment" => {
            if let Some(a) = ctx.align.take() {
                finish_alignment(a, ctx);
            }
        }
        "Parcel" => {
            if let Some(p) = ctx.parcel.take() {
                finish_parcel(p, ctx);
            }
        }
        "PlanFeature" => {
            if let Some(f) = ctx.feature.take() {
                finish_feature(f, ctx);
            }
        }
        "Pipe" => {
            if let Some(p) = ctx.pipe.take() {
                finish_pipe(p, ctx);
            }
        }
        "Struct" => {
            if let Some(s) = ctx.structure.take() {
                finish_struct(s, ctx);
            }
        }
        "CgPoints" if !ctx.cogo.is_empty() => finish_cogo(ctx),
        _ => {}
    }
}

fn finish_surface(s: SurfBuilder, ctx: &mut Ctx) {
    if s.pts.is_empty() {
        ctx.warnings
            .push(format!("Surface \"{}\": no points - skipped.", s.name));
        return;
    }
    let color = [122u8, 158, 112, 255];
    let mut tris: Vec<([DVec3; 3], [u8; 4])> = Vec::new();
    let mut missing = 0usize;
    for f in &s.faces {
        let mut idx = Vec::with_capacity(f.len());
        for id in f {
            match s.id_map.get(id) {
                Some(&i) => idx.push(i),
                None => {
                    missing += 1;
                    idx.clear();
                    break;
                }
            }
        }
        if idx.len() < 3 {
            continue;
        }
        for k in 1..idx.len() - 1 {
            let t = [s.pts[idx[0]], s.pts[idx[k]], s.pts[idx[k + 1]]];
            if valid(&t) {
                tris.push((t, color));
            }
        }
    }
    if missing > 0 {
        ctx.warnings.push(format!("Surface \"{}\": {missing} face(s) reference points that are not in the file - skipped.", s.name));
    }
    if tris.is_empty() {
        ctx.warnings.push(format!(
            "Surface \"{}\": no usable triangles ({} points, {} faces) - skipped.",
            s.name,
            s.pts.len(),
            s.faces.len()
        ));
        return;
    }
    let n = tris.len();
    let mut props = vec![
        prop("Element", "Name", s.name.clone()),
        prop("Element", "Type", "LandXML Surface"),
    ];
    if !s.surf_type.is_empty() {
        props.push(prop("LandXML", "Surface type", s.surf_type.clone()));
    }
    props.push(prop("LandXML", "Points", s.pts.len().to_string()));
    props.push(prop("LandXML", "Faces", s.faces.len().to_string()));
    props.push(prop("LandXML", "Triangles", n.to_string()));
    let (t, c): (Vec<_>, Vec<_>) = tris.into_iter().unzip();
    ctx.elements.push(RawElement {
        name: s.name,
        ifc_type: "LandXML Surface".into(),
        guid: String::new(),
        storey: "Surfaces".into(),
        props,
        tris: t,
        colors: c,
        default_hidden: false,
    });
    ctx.counts.surfaces += 1;
    ctx.counts.surface_points += s.pts.len();
    ctx.counts.surface_tris += n;
}

fn finish_alignment(mut a: AlignBuilder, ctx: &mut Ctx) {
    let mut pts: Vec<DVec3> = Vec::new();
    for seg in &a.segs {
        for &p in seg {
            if pts.last().is_none_or(|q| (*q - p).length_squared() > 1e-18) {
                pts.push(p);
            }
        }
    }
    if pts.len() < 2 {
        ctx.warnings.push(format!(
            "Alignment \"{}\": no usable geometry - skipped.",
            a.name
        ));
        return;
    }
    if !a.profile.is_empty() {
        a.profile.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut prof: Vec<(f64, f64)> = Vec::with_capacity(a.profile.len());
        for (s, e) in a.profile {
            if let Some(last) = prof.last_mut() {
                if (s - last.0).abs() < 1e-9 {
                    last.1 = e;
                    continue;
                }
            }
            prof.push((s, e));
        }
        let mut cum = 0.0;
        for i in 0..pts.len() {
            if i > 0 {
                cum += (pts[i] - pts[i - 1]).truncate().length();
            }
            pts[i].z = profile_at(&prof, a.sta_start + cum);
        }
        a.profile = prof;
    }
    let idx = ctx.elements.len() as u32;
    add_polyline(&mut ctx.lines, idx, &pts, [232, 146, 44, 255]);
    let start_sta = a.sta_start;
    let end_sta = a.sta_start
        + pts
            .windows(2)
            .map(|w| (w[1] - w[0]).truncate().length())
            .sum::<f64>();
    let len3 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>();
    let mut props = vec![
        prop("Element", "Name", a.name.clone()),
        prop("Element", "Type", "LandXML Alignment"),
        prop("LandXML", "Start station", format!("{start_sta:.3}")),
        prop("LandXML", "End station", format!("{end_sta:.3}")),
        prop("LandXML", "Length", format!("{len3:.3} m")),
    ];
    if !a.profile_name.is_empty() {
        props.push(prop("LandXML", "Profile", a.profile_name.clone()));
    }
    if !a.desc.is_empty() {
        props.push(prop("LandXML", "Description", a.desc.clone()));
    }
    ctx.elements.push(RawElement {
        name: a.name,
        ifc_type: "LandXML Alignment".into(),
        guid: String::new(),
        storey: "Alignments".into(),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: false,
    });
    ctx.counts.alignments += 1;
    ctx.counts.alignment_segments += pts.len() - 1;
}

fn finish_parcel(p: LineBuilder, ctx: &mut Ctx) {
    if p.segs.is_empty() {
        ctx.warnings
            .push(format!("Parcel \"{}\": no geometry - skipped.", p.name));
        return;
    }
    let idx = ctx.elements.len() as u32;
    let mut n = 0usize;
    let mut outline: Vec<DVec3> = Vec::new();
    for s in &p.segs {
        n += add_polyline(&mut ctx.lines, idx, s, [70, 130, 205, 255]);
        for &q in s {
            if outline
                .last()
                .is_none_or(|l| (*l - q).length_squared() > 1e-18)
            {
                outline.push(q);
            }
        }
    }
    let area = polygon_area(&outline).abs();
    if n == 0 {
        ctx.warnings.push(format!(
            "Parcel \"{}\": no usable geometry - skipped.",
            p.name
        ));
        return;
    }
    let mut props = vec![
        prop("Element", "Name", p.name.clone()),
        prop("Element", "Type", "LandXML Parcel"),
        prop("LandXML", "Area", format!("{area:.3} m²")),
    ];
    if !p.desc.is_empty() {
        props.push(prop("LandXML", "Description", p.desc.clone()));
    }
    ctx.elements.push(RawElement {
        name: p.name,
        ifc_type: "LandXML Parcel".into(),
        guid: String::new(),
        storey: "Parcels".into(),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: false,
    });
    ctx.counts.parcels += 1;
}

fn finish_feature(f: LineBuilder, ctx: &mut Ctx) {
    if f.segs.is_empty() {
        ctx.warnings.push(format!(
            "Plan feature \"{}\": no geometry - skipped.",
            f.name
        ));
        return;
    }
    let idx = ctx.elements.len() as u32;
    let mut n = 0usize;
    for s in &f.segs {
        n += add_polyline(&mut ctx.lines, idx, s, [64, 190, 178, 255]);
    }
    if n == 0 {
        ctx.warnings.push(format!(
            "Plan feature \"{}\": no usable geometry - skipped.",
            f.name
        ));
        return;
    }
    let mut props = vec![
        prop("Element", "Name", f.name.clone()),
        prop("Element", "Type", "LandXML Plan Feature"),
    ];
    if !f.code.is_empty() {
        props.push(prop("LandXML", "Code", f.code.clone()));
    }
    if !f.desc.is_empty() {
        props.push(prop("LandXML", "Description", f.desc.clone()));
    }
    ctx.elements.push(RawElement {
        name: f.name,
        ifc_type: "LandXML Plan Feature".into(),
        guid: String::new(),
        storey: "Plan features".into(),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: false,
    });
    ctx.counts.features += 1;
}

fn finish_pipe(p: PipeBuilder, ctx: &mut Ctx) {
    let (Some(start), Some(end)) = (p.start, p.end) else {
        ctx.warnings.push(format!(
            "Pipe \"{}\": missing Start / End - skipped.",
            p.name
        ));
        return;
    };
    let color = [155u8, 160, 168, 255];
    let tris = match p.shape.as_str() {
        "circular" => p
            .radius
            .map(|r| tube(start, end, r, r, 16, color))
            .unwrap_or_default(),
        "elliptical" => match (p.width, p.height) {
            (Some(w), Some(h)) => tube(start, end, w * 0.5, h * 0.5, 16, color),
            _ => Vec::new(),
        },
        "rectangular" => match (p.width, p.height) {
            (Some(w), Some(h)) => box_prism(start, end, w, h, color),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let idx = ctx.elements.len() as u32;
    if tris.is_empty() {
        add_polyline(&mut ctx.lines, idx, &[start, end], color);
    }
    let mut props = vec![
        prop("Element", "Name", p.name.clone()),
        prop("Element", "Type", "LandXML Pipe"),
    ];
    if !p.shape.is_empty() {
        props.push(prop("LandXML", "Shape", p.shape.clone()));
    }
    if let Some(r) = p.radius {
        props.push(prop("LandXML", "Diameter", format!("{:.3} m", r * 2.0)));
    }
    if let Some(w) = p.width {
        props.push(prop("LandXML", "Width", format!("{:.3} m", w)));
    }
    if let Some(h) = p.height {
        props.push(prop("LandXML", "Height", format!("{:.3} m", h)));
    }
    if !p.material.is_empty() {
        props.push(prop("LandXML", "Material", p.material.clone()));
    }
    if !p.desc.is_empty() {
        props.push(prop("LandXML", "Description", p.desc.clone()));
    }
    for (k, v) in &p.attrs {
        if k != "name" && k != "desc" {
            props.push(prop("LandXML", k, v.clone()));
        }
    }
    let (t, c): (Vec<_>, Vec<_>) = tris.into_iter().unzip();
    ctx.elements.push(RawElement {
        name: p.name,
        ifc_type: "LandXML Pipe".into(),
        guid: String::new(),
        storey: "Pipes".into(),
        props,
        tris: t,
        colors: c,
        default_hidden: false,
    });
    ctx.counts.pipes += 1;
}

fn finish_struct(s: StructBuilder, ctx: &mut Ctx) {
    let Some(center) = s.center else {
        ctx.warnings
            .push(format!("Structure \"{}\": no Center - skipped.", s.name));
        return;
    };
    let color = [176u8, 168, 150, 255];
    let (mut lo, mut hi) = (s.sump.unwrap_or(center.z), s.rim.unwrap_or(center.z));
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    if hi - lo < 0.05 {
        // no rim / sump: a small marker instead of a zero-height solid
        lo = center.z - 0.5;
        hi = center.z + 0.5;
    }
    let a = DVec3::new(center.x, center.y, lo);
    let b = DVec3::new(center.x, center.y, hi);
    let tris = match s.shape.as_str() {
        "circular" => s
            .radius
            .map(|r| tube(a, b, r, r, 16, color))
            .unwrap_or_default(),
        "box" => match (s.width, s.height) {
            (Some(w), Some(h)) => box_prism(a, b, w, h, color),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let idx = ctx.elements.len() as u32;
    if tris.is_empty() {
        let arm = 0.4;
        let segs = [
            [center - DVec3::X * arm, center + DVec3::X * arm],
            [center - DVec3::Y * arm, center + DVec3::Y * arm],
            [center - DVec3::Z * arm, center + DVec3::Z * arm],
        ];
        add_segments(&mut ctx.lines, idx, &segs, color);
    }
    let mut props = vec![
        prop("Element", "Name", s.name.clone()),
        prop("Element", "Type", "LandXML Pipe Structure"),
    ];
    if !s.shape.is_empty() {
        props.push(prop("LandXML", "Shape", s.shape.clone()));
    }
    if let Some(r) = s.radius {
        props.push(prop("LandXML", "Diameter", format!("{:.3} m", r * 2.0)));
    }
    if let Some(w) = s.width {
        props.push(prop("LandXML", "Width", format!("{w:.3} m")));
    }
    if let Some(h) = s.height {
        props.push(prop("LandXML", "Length", format!("{h:.3} m")));
    }
    if let Some(r) = s.rim {
        props.push(prop("LandXML", "Rim", format!("{r:.3} m")));
    }
    if let Some(v) = s.sump {
        props.push(prop("LandXML", "Sump", format!("{v:.3} m")));
    }
    if !s.desc.is_empty() {
        props.push(prop("LandXML", "Description", s.desc.clone()));
    }
    for (k, v) in &s.attrs {
        if k != "name" && k != "desc" {
            props.push(prop("LandXML", k, v.clone()));
        }
    }
    let (t, c): (Vec<_>, Vec<_>) = tris.into_iter().unzip();
    ctx.elements.push(RawElement {
        name: s.name,
        ifc_type: "LandXML Pipe Structure".into(),
        guid: String::new(),
        storey: "Pipe structures".into(),
        props,
        tris: t,
        colors: c,
        default_hidden: false,
    });
    ctx.counts.structures += 1;
}

fn finish_cogo(ctx: &mut Ctx) {
    let pts = std::mem::take(&mut ctx.cogo);
    if pts.is_empty() {
        return;
    }
    let arm = 0.25;
    let mut segs = Vec::with_capacity(pts.len() * 3);
    for p in &pts {
        segs.push([*p - DVec3::X * arm, *p + DVec3::X * arm]);
        segs.push([*p - DVec3::Y * arm, *p + DVec3::Y * arm]);
        segs.push([*p - DVec3::Z * arm, *p + DVec3::Z * arm]);
    }
    let idx = ctx.elements.len() as u32;
    add_segments(&mut ctx.lines, idx, &segs, [230, 200, 60, 255]);
    let props = vec![
        prop("Element", "Name", "COGO points"),
        prop("Element", "Type", "LandXML COGO points"),
        prop("LandXML", "Points", pts.len().to_string()),
    ];
    ctx.elements.push(RawElement {
        name: "COGO points".into(),
        ifc_type: "LandXML COGO points".into(),
        guid: String::new(),
        storey: "COGO points".into(),
        props,
        tris: Vec::new(),
        colors: Vec::new(),
        default_hidden: false,
    });
    ctx.counts.cogo += pts.len();
}

fn build_geom(kind: &str, t: &CoordTemp) -> Option<Vec<DVec3>> {
    let (start, end) = (t.start?, t.end?);
    match kind {
        "Curve" => {
            let Some(center) = t.center else {
                return Some(vec![start, end]);
            };
            let r = t.radius.unwrap_or_else(|| (start - center).length());
            if r <= 1e-12 {
                return Some(vec![start, end]);
            }
            let a0 = (start - center)
                .truncate()
                .y
                .atan2((start - center).truncate().x);
            let a1 = (end - center)
                .truncate()
                .y
                .atan2((end - center).truncate().x);
            let cw = t.rot.eq_ignore_ascii_case("cw");
            let sweep = if let Some(d) = t.delta {
                if cw {
                    -d.abs()
                } else {
                    d.abs()
                }
            } else if t.rot.is_empty() {
                // no direction given: the shorter arc
                let mut d = a1 - a0;
                while d > std::f64::consts::PI {
                    d -= std::f64::consts::TAU;
                }
                while d < -std::f64::consts::PI {
                    d += std::f64::consts::TAU;
                }
                d
            } else {
                let mut d = a1 - a0;
                if cw {
                    while d >= 0.0 {
                        d -= std::f64::consts::TAU;
                    }
                } else {
                    while d <= 0.0 {
                        d += std::f64::consts::TAU;
                    }
                }
                d
            };
            if sweep.abs() < 1e-12 {
                return Some(vec![start, end]);
            }
            let n = ((sweep.abs() / 5f64.to_radians()).ceil() as usize).clamp(4, 256);
            let mut out = Vec::with_capacity(n + 1);
            for k in 0..=n {
                let a = a0 + sweep * (k as f64 / n as f64);
                out.push(DVec3::new(
                    center.x + r * a.cos(),
                    center.y + r * a.sin(),
                    start.z + (end.z - start.z) * (k as f64 / n as f64),
                ));
            }
            out[0] = start;
            if let Some(last) = out.last_mut() {
                *last = end;
            }
            Some(out)
        }
        "Spiral" => {
            if let Some(pi) = t.pi {
                let n = 16;
                let mut out = Vec::with_capacity(n + 1);
                for k in 0..=n {
                    let u = k as f64 / n as f64;
                    out.push(
                        start * ((1.0 - u) * (1.0 - u))
                            + pi * (2.0 * (1.0 - u) * u)
                            + end * (u * u),
                    );
                }
                Some(out)
            } else {
                Some(vec![start, end])
            }
        }
        _ => Some(vec![start, end]),
    }
}

fn profile_at(prof: &[(f64, f64)], station: f64) -> f64 {
    if prof.is_empty() {
        return 0.0;
    }
    if prof.len() == 1 || station <= prof[0].0 {
        return prof[0].1;
    }
    for w in prof.windows(2) {
        let (s0, e0) = w[0];
        let (s1, e1) = w[1];
        if station <= s1 {
            if (s1 - s0).abs() < 1e-9 {
                return e1;
            }
            return e0 + (e1 - e0) * (station - s0) / (s1 - s0);
        }
    }
    prof.last().map(|p| p.1).unwrap_or(0.0)
}

fn polygon_area(pts: &[DVec3]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut a = 0.0;
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

fn add_polyline(lines: &mut RawLines, elem: u32, pts: &[DVec3], color: [u8; 4]) -> usize {
    if pts.len() < 2 {
        return 0;
    }
    let first = lines.segs.len() as u32;
    for w in pts.windows(2) {
        lines.segs.push([w[0], w[1]]);
        lines.col.push(color);
    }
    let n = (pts.len() - 1) as u32;
    lines.groups.push((elem, first, n));
    n as usize
}

fn add_segments(lines: &mut RawLines, elem: u32, segs: &[[DVec3; 2]], color: [u8; 4]) {
    if segs.is_empty() {
        return;
    }
    let first = lines.segs.len() as u32;
    lines.segs.extend_from_slice(segs);
    lines.col.extend(std::iter::repeat_n(color, segs.len()));
    lines.groups.push((elem, first, segs.len() as u32));
}

/// Unit axes perpendicular to `s -> e`, plus the axis vector itself.
fn pipe_axes(s: DVec3, e: DVec3) -> Option<(DVec3, DVec3, DVec3)> {
    let axis = e - s;
    if axis.length() < 1e-9 {
        return None;
    }
    let d = axis.normalize();
    let up = if d.z.abs() < 0.9 { DVec3::Z } else { DVec3::Y };
    let u = d.cross(up).normalize();
    let v = d.cross(u).normalize();
    Some((axis, u, v))
}

/// A closed tube between two points, with elliptical cross-section radii `rx` / `ry`.
fn tube(
    s: DVec3,
    e: DVec3,
    rx: f64,
    ry: f64,
    sides: usize,
    color: [u8; 4],
) -> Vec<([DVec3; 3], [u8; 4])> {
    if rx <= 0.0 || ry <= 0.0 {
        return Vec::new();
    }
    let Some((_, u, v)) = pipe_axes(s, e) else {
        return Vec::new();
    };
    let ring = |c: DVec3| -> Vec<DVec3> {
        (0..sides)
            .map(|i| {
                let a = i as f64 / sides as f64 * std::f64::consts::TAU;
                c + u * (a.cos() * rx) + v * (a.sin() * ry)
            })
            .collect()
    };
    let a = ring(s);
    let b = ring(e);
    let mut out = Vec::with_capacity(sides * 4);
    for i in 0..sides {
        let j = (i + 1) % sides;
        out.push(([a[i], a[j], b[j]], color));
        out.push(([a[i], b[j], b[i]], color));
        out.push(([s, a[j], a[i]], color));
        out.push(([e, b[i], b[j]], color));
    }
    out
}

fn box_prism(s: DVec3, e: DVec3, w: f64, h: f64, color: [u8; 4]) -> Vec<([DVec3; 3], [u8; 4])> {
    if w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let Some((axis, u, v)) = pipe_axes(s, e) else {
        return Vec::new();
    };
    let (hw, hh) = (w * 0.5, h * 0.5);
    let c = [
        s + u * hw + v * hh,
        s - u * hw + v * hh,
        s - u * hw - v * hh,
        s + u * hw - v * hh,
    ];
    let c2 = c.map(|p| p + axis);
    let verts = [c[0], c[1], c[2], c[3], c2[0], c2[1], c2[2], c2[3]];
    let center = (s + e) * 0.5;
    let mut out = Vec::with_capacity(12);
    for f in [
        [0usize, 1, 2, 3],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ] {
        let p = [verts[f[0]], verts[f[1]], verts[f[2]], verts[f[3]]];
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let fc = (p[0] + p[1] + p[2] + p[3]) * 0.25;
        if n.dot(fc - center) >= 0.0 {
            out.push(([p[0], p[1], p[2]], color));
            out.push(([p[0], p[2], p[3]], color));
        } else {
            out.push(([p[0], p[2], p[1]], color));
            out.push(([p[0], p[3], p[2]], color));
        }
    }
    out
}

fn parse_point(s: &str, scale: f64) -> Option<DVec3> {
    let v: Vec<f64> = s
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|x| x.parse().ok())
        .collect();
    if v.len() < 2 {
        return None;
    }
    let z = v.get(2).copied().unwrap_or(0.0);
    // LandXML: Northing, Easting, Elevation
    Some(DVec3::new(v[1], v[0], z) * scale)
}

fn split_tag(inner: &str) -> (&str, &str) {
    let end = inner
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(inner.len());
    let raw = &inner[..end];
    (raw.rsplit(':').next().unwrap_or(raw), &inner[end..])
}

/// Iterate the `name="value"` pairs of a tag's attribute string.
fn attr_pairs(attrs: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = attrs;
    std::iter::from_fn(move || {
        while let Some(eq) = rest.find('=') {
            let name = rest[..eq].split_whitespace().last().unwrap_or("");
            let after = rest[eq + 1..].trim_start();
            let q = after.chars().next()?;
            let (value, tail) = if q == '"' || q == '\'' {
                let end = after[1..].find(q)?;
                (&after[1..1 + end], &after[end + 2..])
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            };
            rest = tail;
            if !name.is_empty() {
                return Some((name, value));
            }
        }
        None
    })
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    attr_pairs(attrs).find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn parse_attrs(attrs: &str) -> Vec<(String, String)> {
    attr_pairs(attrs)
        .filter(|(k, _)| !k.starts_with("xmlns"))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn attr_f64(attrs: &str, key: &str) -> Option<f64> {
    attr(attrs, key).and_then(|v| v.trim().parse().ok())
}

fn attr_u32(attrs: &str, key: &str) -> Option<u32> {
    attr(attrs, key).and_then(|v| v.trim().parse().ok())
}
