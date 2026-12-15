//! The IFC export, checked against the IFC4 EXPRESS schema (third_party/ifc-schema) and by reading it back:
//! the file is valid STEP, every entity exists in IFC4 with the right number of attributes, every reference points
//! at something, the spatial structure is complete, the GUIDs are valid and unique, and what comes back from the
//! IFC reader is what was written (names, classes, levels, every property, the geometry).
use bimrust::model::{Element, Model, RawElement, RawModel};
use bimrust::*;
use glam::{DVec3, Vec3};
use std::collections::{HashMap, HashSet};

const ARCH: &str = "samples/Block_A_Architecture_Structure.ifc";
const MEP: &str = "samples/Block_A_MEP.ifc";

// ---------------------------------------------------------------- a small STEP reader (only for the checks)

#[derive(Debug)]
struct Inst {
    id: u64,
    name: String,
    args: Vec<String>,
}

/// the top-level arguments of "(a,b,(c,d),'e,f')"
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut depth, mut cur, mut in_str) = (0i32, String::new(), false);
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if in_str {
            cur.push(c);
            if c == '\'' {
                if b.get(i + 1) == Some(&'\'') {
                    cur.push('\'');
                    i += 1;
                } else {
                    in_str = false;
                }
            }
        } else {
            match c {
                '\'' => {
                    in_str = true;
                    cur.push(c);
                }
                '(' => {
                    depth += 1;
                    cur.push(c);
                }
                ')' => {
                    depth -= 1;
                    cur.push(c);
                }
                ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
                _ => cur.push(c),
            }
        }
        i += 1;
    }
    if !cur.is_empty() || !out.is_empty() {
        out.push(cur);
    }
    out
}

/// the instances of the DATA section; panics on a line that is not an instance
fn parse_step(text: &str) -> Vec<Inst> {
    let data = text.split("DATA;").nth(1).expect("DATA section").split("ENDSEC;").next().unwrap();
    // an instance can span lines: join until ';' outside a string
    let mut out = Vec::new();
    let (mut cur, mut in_str) = (String::new(), false);
    let chars: Vec<char> = data.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        cur.push(c);
        if c == '\'' {
            if in_str && chars.get(i + 1) == Some(&'\'') {
                cur.push('\'');
                i += 1;
            } else {
                in_str = !in_str;
            }
        }
        if c == ';' && !in_str {
            let line = cur.trim().to_string();
            cur.clear();
            if line.is_empty() {
                i += 1;
                continue;
            }
            let eq = line.find('=').unwrap_or_else(|| panic!("not an instance: {line}"));
            let id: u64 = line[1..eq].trim().parse().unwrap_or_else(|_| panic!("bad id: {line}"));
            let rest = line[eq + 1..].trim();
            let open = rest.find('(').unwrap_or_else(|| panic!("no arguments: {line}"));
            let name = rest[..open].trim().to_string();
            let inner = &rest[open + 1..rest.rfind(')').unwrap_or_else(|| panic!("no closing: {line}"))];
            out.push(Inst { id, name, args: split_args(inner) });
        }
        i += 1;
    }
    assert!(cur.trim().is_empty(), "text after the last instance: {cur}");
    out
}

/// the #n references inside an argument (outside strings)
fn refs(arg: &str) -> Vec<u64> {
    let (mut out, mut in_str) = (Vec::new(), false);
    let c: Vec<char> = arg.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\'' {
            if in_str && c.get(i + 1) == Some(&'\'') {
                i += 1;
            } else {
                in_str = !in_str;
            }
        } else if !in_str && c[i] == '#' {
            let mut j = i + 1;
            while j < c.len() && c[j].is_ascii_digit() {
                j += 1;
            }
            out.push(arg_num(&c[i + 1..j]));
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

fn arg_num(d: &[char]) -> u64 {
    d.iter().collect::<String>().parse().unwrap_or(0)
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches('\'').replace("''", "'")
}

const B64: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

fn valid_guid(g: &str) -> bool {
    g.len() == 22 && g.chars().all(|c| B64.contains(c)) && g.chars().next().is_some_and(|c| ('0'..='3').contains(&c))
}

// ---------------------------------------------------------------- the model to export

fn load(path: &str) -> Model {
    let raw = load_any(path, &|_, _| {}, None).unwrap();
    let o = raw.center();
    build_model(raw, path, o)
}

fn export(m: &Model, map: &[ifc_map::MapRule]) -> (String, ifc_export::ExportStats) {
    let items: Vec<(&Model, &Element)> = m.elements.iter().filter(|e| e.tri_count > 0).map(|e| (m, e)).collect();
    ifc_export::write_ifc_full(&items, DVec3::new(1000.0, 2000.0, 10.0), "Test project", "2026-12-03T10:00:00", ifc_mvd::Mvd::Reference, map, &[])
}

/// a small model with awkward values: quotes, accents, backslashes, long text, numbers, empty values
fn awkward() -> Model {
    let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| [DVec3::from(a), DVec3::from(b), DVec3::from(c)];
    let cube = |x: f64| -> Vec<[DVec3; 3]> {
        let p = |i: usize| DVec3::new(x + (i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64);
        [[0, 1, 3], [0, 3, 2], [4, 7, 5], [4, 6, 7], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]].iter().map(|t| [p(t[0]), p(t[1]), p(t[2])]).collect()
    };
    let _ = tri;
    let mk = |name: &str, ty: &str, level: &str, x: f64, props: Vec<(&str, &str, &str)>| {
        let tris = cube(x);
        RawElement {
            name: name.into(),
            ifc_type: ty.into(),
            guid: String::new(),
            storey: level.into(),
            props: props.into_iter().map(|(g, n, v)| model::Prop { group: g.into(), name: n.into(), value: v.into() }).collect(),
            colors: vec![[200, 100, 50, 255]; tris.len()],
            tris,
            default_hidden: false,
        }
    };
    let raw = RawModel { lines: None,
        elements: vec![
            mk("Perete 'exterior' \"A\"", "IfcWall", "Parter", 0.0, vec![("Pset_WallCommon", "FireRating", "EI60"), ("Pset_WallCommon", "IsExternal", "TRUE"), ("Dimensiuni", "Grosime", "0.25"), ("Dimensiuni", "Notă ăâîșț", "țeavă \\ back'slash")]),
            mk("Ușă", "IfcDoor", "Parter", 3.0, vec![("Pset_DoorCommon", "FireRating", ""), ("Custom", "Text lung", &"x".repeat(900))]),
            mk("Placă", "IfcSlab", "Etaj 1", 6.0, vec![("Pset_SlabCommon", "LoadBearing", "TRUE"), ("Classification", "Uniclass 2015", "EF_25_10")]),
            mk("Piesă fără tip", "", "", 9.0, vec![]),
            mk("Alt obiect", "Generic Models", "Parter", 12.0, vec![("Revit", "Category", "Generic Models")]),
        ],
        info: vec![],
        warnings: vec![],
    };
    let o = raw.center();
    build_model(raw, "awkward.ifc", o)
}

// ---------------------------------------------------------------- the checks on the file

/// Every check that does not need a reference model. Returns the instances.
fn validate(text: &str, what: &str) -> Vec<Inst> {
    assert!(text.starts_with("ISO-10303-21;\nHEADER;"), "{what}: header");
    assert!(text.contains("FILE_SCHEMA(('IFC4'))") && text.trim_end().ends_with("END-ISO-10303-21;"), "{what}: schema / end");
    assert!(text.is_ascii(), "{what}: STEP files are ASCII (other characters are \\X2\\ escapes)");
    let inst = parse_step(text);
    let ids: HashSet<u64> = inst.iter().map(|i| i.id).collect();
    assert_eq!(ids.len(), inst.len(), "{what}: instance numbers are unique");
    let schema = ifc_schema::schema("IFC4");
    let mut bad = Vec::new();
    for i in &inst {
        let up = i.name.to_uppercase();
        if !schema.is_entity(&up) {
            bad.push(format!("#{} {}: not an IFC4 entity", i.id, i.name));
            continue;
        }
        let want = schema.attrs(&up).len();
        if want != i.args.len() {
            bad.push(format!("#{} {}: {} attributes, the schema has {}", i.id, i.name, i.args.len(), want));
        }
        for a in &i.args {
            for r in refs(a) {
                if !ids.contains(&r) {
                    bad.push(format!("#{} {}: dangling reference #{r}", i.id, i.name));
                }
            }
            // numbers must be finite and written the STEP way
            let low = a.to_lowercase();
            if !a.contains('\'') && (low.contains("nan") || low.contains("inf")) {
                bad.push(format!("#{} {}: not a number: {a}", i.id, i.name));
            }
        }
    }
    assert!(bad.is_empty(), "{what}: {} problems, the first ones:\n{}", bad.len(), bad.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    inst
}

fn count(inst: &[Inst], name: &str) -> usize {
    inst.iter().filter(|i| i.name.eq_ignore_ascii_case(name)).count()
}

/// GUIDs: every IfcRoot has a valid, unique GlobalId
fn check_guids(inst: &[Inst], what: &str) {
    let schema = ifc_schema::schema("IFC4");
    let mut seen: HashMap<String, u64> = HashMap::new();
    for i in inst {
        let up = i.name.to_uppercase();
        if schema.is_subtype(&up, "IfcRoot") {
            let g = unquote(&i.args[0]);
            assert!(valid_guid(&g), "{what}: #{} {}: GlobalId {g:?} is not a valid IFC GUID", i.id, i.name);
            if let Some(o) = seen.insert(g.clone(), i.id) {
                panic!("{what}: GlobalId {g} used by #{o} and #{}", i.id);
            }
        }
    }
}

/// the spatial structure: project > site > building > storeys > elements, all linked, units assigned
fn check_structure(inst: &[Inst], what: &str) {
    assert_eq!(count(inst, "IFCPROJECT"), 1, "{what}: one project");
    assert_eq!(count(inst, "IFCSITE"), 1, "{what}: one site");
    assert_eq!(count(inst, "IFCBUILDING"), 1, "{what}: one building");
    let by_id: HashMap<u64, &Inst> = inst.iter().map(|i| (i.id, i)).collect();
    let project = inst.iter().find(|i| &*i.name == "IFCPROJECT").unwrap();
    // IfcProject: UnitsInContext (last attribute) points at an IfcUnitAssignment with units
    let units = refs(project.args.last().unwrap())[0];
    assert_eq!(by_id[&units].name, "IFCUNITASSIGNMENT", "{what}: units");
    assert!(!refs(&by_id[&units].args[0]).is_empty(), "{what}: units are listed");
    // every product is contained in a storey, and every storey belongs to the building
    let schema = ifc_schema::schema("IFC4");
    let contained: HashSet<u64> = inst.iter().filter(|i| &*i.name == "IFCRELCONTAINEDINSPATIALSTRUCTURE").flat_map(|i| refs(&i.args[4])).collect();
    let aggregated: HashSet<u64> = inst.iter().filter(|i| &*i.name == "IFCRELAGGREGATES").flat_map(|i| refs(&i.args[5])).collect();
    for i in inst {
        let up = i.name.to_uppercase();
        if schema.is_subtype(&up, "IfcElement") {
            assert!(contained.contains(&i.id), "{what}: #{} {} ({}) is not contained in a storey", i.id, i.name, unquote(&i.args[2]));
            // it has a placement and a shape
            assert!(i.args[5].starts_with('#') && i.args[6].starts_with('#'), "{what}: #{} has no placement / shape", i.id);
        }
        if up == "IFCBUILDINGSTOREY" {
            assert!(aggregated.contains(&i.id), "{what}: storey #{} is not part of the building", i.id);
        }
    }
    // the shapes: every representation item is a tessellated face set (closed or not), with valid indices
    for i in inst.iter().filter(|i| &*i.name == "IFCTRIANGULATEDFACESET" || &*i.name == "IFCPOLYGONALFACESET") {
        let pts = refs(&i.args[0])[0];
        let plist = by_id[&pts];
        assert_eq!(plist.name, "IFCCARTESIANPOINTLIST3D", "{what}: #{}", i.id);
        let n = split_args(plist.args[0].trim().trim_start_matches('(').trim_end_matches(')')).len();
        assert!(n >= 3, "{what}: #{} has {n} points", i.id);
    }
}

// ---------------------------------------------------------------- the tests

#[test]
fn the_export_of_a_real_model_is_valid_ifc4() {
    let m = load(ARCH);
    let (text, st) = export(&m, &[]);
    assert!(st.elements > 100, "{} elements written", st.elements);
    let inst = validate(&text, "Block A");
    check_guids(&inst, "Block A");
    check_structure(&inst, "Block A");
    // the counts agree with the statistics
    let schema = ifc_schema::schema("IFC4");
    let products = inst.iter().filter(|i| schema.is_subtype(&i.name.to_uppercase(), "IfcElement")).count();
    assert_eq!(products, st.elements, "elements in the file");
}

#[test]
fn awkward_text_values_are_escaped_and_come_back() {
    let m = awkward();
    let (text, st) = export(&m, &[]);
    assert_eq!(st.elements, 5);
    let inst = validate(&text, "awkward");
    check_guids(&inst, "awkward");
    check_structure(&inst, "awkward");
    // read back
    let back = ifc::load_ifc_bytes(text.clone().into_bytes(), &|_, _| {}).expect("the IFC reader reads our own export");
    let names: HashSet<&str> = back.elements.iter().map(|e| e.name.as_str()).collect();
    for want in ["Perete 'exterior' \"A\"", "Ușă", "Placă", "Piesă fără tip", "Alt obiect"] {
        assert!(names.contains(want), "the name {want:?} did not survive: {names:?}");
    }
    let find = |n: &str| back.elements.iter().find(|e| e.name == n).unwrap();
    let prop = |e: &RawElement, g: &str, n: &str| e.props.iter().find(|p| p.group == g.into() && p.name == n.into()).map(|p| p.value.clone());
    let wall = find("Perete 'exterior' \"A\"");
    assert_eq!(wall.ifc_type, "IfcWall");
    assert_eq!(wall.storey, "Parter");
    assert_eq!(prop(wall, "Pset_WallCommon", "FireRating").as_deref(), Some("EI60"));
    // a boolean is shown the way the reader shows booleans everywhere (Yes / No)
    assert!(matches!(prop(wall, "Pset_WallCommon", "IsExternal").as_deref(), Some("TRUE") | Some("Yes")), "{:?}", prop(wall, "Pset_WallCommon", "IsExternal"));
    assert_eq!(prop(wall, "Dimensiuni", "Grosime").as_deref(), Some("0.25"));
    assert_eq!(prop(wall, "Dimensiuni", "Notă ăâîșț").as_deref(), Some("țeavă \\ back'slash"));
    let long = &find("Ușă").props.iter().find(|p| &*p.name == "Text lung").expect("the long text").value;
    assert_eq!(long.len(), 900, "a long text is not cut");
    // a class from the type name, the proxy for what has none, levels kept
    assert_eq!(find("Placă").ifc_type, "IfcSlab");
    assert_eq!(find("Piesă fără tip").ifc_type, "IfcBuildingElementProxy");
    assert_eq!(find("Placă").storey, "Etaj 1");
    assert_eq!(count(&inst, "IFCBUILDINGSTOREY"), 3, "Parter, Etaj 1 and (no level)");
}

#[test]
fn the_geometry_comes_back_the_same() {
    let m = awkward();
    let (text, _) = export(&m, &[]);
    let back = ifc::load_ifc_bytes(text.into_bytes(), &|_, _| {}).unwrap();
    let vol = |tris: &[[DVec3; 3]]| tris.iter().map(|t| t[0].dot(t[1].cross(t[2])) / 6.0).sum::<f64>();
    let area = |tris: &[[DVec3; 3]]| tris.iter().map(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() * 0.5).sum::<f64>();
    for e in &m.elements {
        let want: Vec<[DVec3; 3]> = m.tris(e).chunks(3).map(|t| [t[0].as_dvec3(), t[1].as_dvec3(), t[2].as_dvec3()]).collect();
        let got = &back.elements.iter().find(|b| b.name == e.name).unwrap().tris;
        assert_eq!(got.len(), want.len(), "{}: triangles", e.name);
        // a unit cube: the volume and the area do not depend on where it is (the export is local to the element)
        assert!((vol(got).abs() - 1.0).abs() < 1e-6, "{}: volume {}", e.name, vol(got));
        assert!((area(got) - 6.0).abs() < 1e-6, "{}: area {}", e.name, area(&want));
    }
    // colours
    assert!(back.elements.iter().all(|e| !e.colors.is_empty() && e.colors.iter().all(|c| (c[0] as i32 - 200).abs() <= 2 && (c[1] as i32 - 100).abs() <= 2 && (c[2] as i32 - 50).abs() <= 2)), "the colours of the elements");
}

#[test]
fn a_real_model_round_trips_names_classes_levels_and_properties() {
    let m = load(MEP);
    let (text, st) = export(&m, &[]);
    validate(&text, "MEP");
    let back = ifc::load_ifc_bytes(text.into_bytes(), &|_, _| {}).unwrap();
    assert_eq!(back.elements.len(), st.elements);
    // every exported element is found again by its GUID (or by the "Source GUID" property when the source GUID was not a
    // valid IFC GlobalId and had to be replaced), with its name, class, level and properties
    let src: HashMap<&str, &Element> = m.elements.iter().filter(|e| e.tri_count > 0).map(|e| (e.guid.as_str(), e)).collect();
    let (mut miss, mut name, mut class, mut level, mut props, mut checked) = (0, 0, 0, 0, 0, 0);
    for b in &back.elements {
        let source_guid = b.props.iter().find(|p| &*p.name == "Source GUID").map(|p| p.value.as_str());
        let Some(e) = src.get(b.guid.as_str()).or_else(|| source_guid.and_then(|g| src.get(g))) else {
            miss += 1;
            continue;
        };
        checked += 1;
        name += (b.name != e.name) as usize;
        class += (b.ifc_type != e.ifc_type) as usize;
        level += (b.storey != e.storey) as usize;
        // every property of the source is in the export with the same value
        for p in &e.props {
            if p.name.trim().is_empty() || p.value.trim().is_empty() {
                continue;
            }
            if !b.props.iter().any(|q| q.name == p.name && q.value.trim() == p.value.trim()) {
                props += 1;
            }
        }
    }
    eprintln!("MEP round trip: {checked} elements, not found {miss}, names {name}, classes {class}, levels {level}, properties lost {props}");
    assert!(checked > 20 && miss == 0, "GUIDs are kept: {miss} elements not found among {}", back.elements.len());
    assert_eq!(name, 0, "names");
    assert_eq!(class, 0, "classes");
    assert_eq!(level, 0, "levels");
    assert_eq!(props, 0, "properties lost in the round trip");
}

#[test]
fn the_mapping_changes_the_class_and_not_exported_leaves_the_element_out() {
    let m = awkward();
    let rules = vec![
        ifc_map::MapRule { source: "Generic Models".into(), class: "IfcFurniture".into(), ifc_type: "CHAIR".into(), enabled: true },
        ifc_map::MapRule { source: "IfcSlab".into(), class: "Not Exported".into(), ifc_type: String::new(), enabled: true },
    ];
    let (text, st) = export(&m, &rules);
    assert_eq!(st.elements, 4, "the slab is left out");
    let inst = validate(&text, "mapped");
    check_structure(&inst, "mapped");
    check_guids(&inst, "mapped");
    let furniture = inst.iter().find(|i| &*i.name == "IFCFURNITURE").expect("the generic object became IfcFurniture");
    assert!(furniture.args.iter().any(|a| a.contains("CHAIR")), "ObjectType / PredefinedType: {:?}", furniture.args);
    assert_eq!(count(&inst, "IFCSLAB"), 0);
    // nothing of the left-out element remains: no orphan placement or shape (every instance is used or is a root)
    let used: HashSet<u64> = inst.iter().flat_map(|i| i.args.iter().flat_map(|a| refs(a))).collect();
    let schema = ifc_schema::schema("IFC4");
    let orphans: Vec<String> = inst.iter().filter(|i| !used.contains(&i.id) && !schema.is_subtype(&i.name.to_uppercase(), "IfcRoot") && &*i.name != "IFCOWNERHISTORY" && &*i.name != "IFCSTYLEDITEM").map(|i| format!("#{} {}", i.id, i.name)).collect();
    assert!(orphans.is_empty(), "instances that nothing refers to: {orphans:?}");
    let _ = Vec3::ZERO;
}

#[test]
fn every_view_definition_gives_a_valid_file() {
    let m = awkward();
    let items: Vec<(&Model, &Element)> = m.elements.iter().map(|e| (&m, e)).collect();
    for mvd in ifc_mvd::Mvd::ALL {
        let (text, _) = ifc_export::write_ifc_full(&items, DVec3::ZERO, "P", "2026-12-03T10:00:00", mvd, &[], &[]);
        let inst = validate(&text, &format!("{mvd:?}"));
        check_structure(&inst, &format!("{mvd:?}"));
        check_guids(&inst, &format!("{mvd:?}"));
    }
}

#[test]
fn a_set_gives_its_elements_a_class_a_name_and_properties() {
    use bimrust::ifc_sets::{build, SetRule};
    use bimrust::model::ElemId;
    let m = awkward();
    let items: Vec<(&Model, &Element)> = m.elements.iter().map(|e| (&m, e)).collect();
    let ids: Vec<ElemId> = (0..items.len() as u32).map(|e| ElemId { m: 0, e }).collect();
    let members = |name: &str| -> HashSet<ElemId> {
        let list: &[u32] = match name {
            "Seats" => &[0, 4],
            "Others" => &[1, 2],
            "Dropped" => &[3],
            _ => &[],
        };
        list.iter().map(|e| ElemId { m: 0, e: *e }).collect()
    };
    let rules = vec![
        SetRule { set: "Seats".into(), class: "IfcFurniture".into(), ifc_type: "CHAIR".into(), name: "Seat {n3} - {Level}".into(), props: "Pset_FurnitureTypeCommon.Reference = R-{n}\nCustom.Source = {Name}\n# a comment".into(), ..Default::default() },
        // a class the writer cannot spell becomes a proxy, never an invalid entity
        SetRule { set: "Others".into(), class: "IfcBuilding".into(), ..Default::default() },
        SetRule { set: "Dropped".into(), class: "Not Exported".into(), ..Default::default() },
        // later rules never override an earlier one; a disabled one does nothing
        SetRule { set: "Seats".into(), class: "IfcWall".into(), ..Default::default() },
        SetRule { set: "Dropped".into(), enabled: false, class: "IfcWall".into(), ..Default::default() },
    ];
    let over = build(&rules, &items, &ids, &members);
    assert_eq!(over.len(), items.len());
    assert!(over[2].is_some() && over[3].is_some());
    let (text, st) = ifc_export::write_ifc_sets(&items, DVec3::ZERO, "P", "2026-12-03T10:00:00", ifc_mvd::Mvd::Reference, &[], &over, &[]);
    assert_eq!(st.elements, 4, "the dropped element is left out");
    let inst = validate(&text, "sets");
    check_structure(&inst, "sets");
    check_guids(&inst, "sets");
    assert_eq!(count(&inst, "IFCFURNITURE"), 2, "the first rule won");
    assert_eq!(count(&inst, "IFCWALL"), 0);
    assert_eq!(count(&inst, "IFCDOOR") + count(&inst, "IFCSLAB"), 0, "the door and the slab were re-classed");
    assert_eq!(count(&inst, "IFCBUILDINGELEMENTPROXY"), 2, "the door and the slab; the two others are seats / dropped");
    assert!(text.contains("'Seat 001 - Parter'") && text.contains("'Seat 002 - Parter'"), "the counter and the level are filled in");
    assert!(text.contains("IFCPROPERTYSINGLEVALUE('Reference',$,IFCLABEL('R-1'),$)") && text.contains("IFCPROPERTYSINGLEVALUE('Reference',$,IFCLABEL('R-2'),$)"), "properties of the rule");
    assert!(text.contains("IFCPROPERTYSET(") && text.contains("'Pset_FurnitureTypeCommon'"), "in the property set the rule names");
    // the old name stays findable, with its quotes
    assert!(text.contains("'Source name'") && text.contains("Perete ''exterior''"), "the source name is kept");
    // no orphans from the dropped element
    let used: HashSet<u64> = inst.iter().flat_map(|i| i.args.iter().flat_map(|a| refs(a))).collect();
    let schema = ifc_schema::schema("IFC4");
    let orphans: Vec<String> = inst.iter().filter(|i| !used.contains(&i.id) && !schema.is_subtype(&i.name.to_uppercase(), "IfcRoot") && &*i.name != "IFCOWNERHISTORY" && &*i.name != "IFCSTYLEDITEM").map(|i| format!("#{} {}", i.id, i.name)).collect();
    assert!(orphans.is_empty(), "{orphans:?}");
    // a property of the rule beats the element's own with the same name
    let own = RawElement { name: "X".into(), ifc_type: "IfcWall".into(), guid: String::new(), storey: "L".into(), props: vec![model::Prop { group: "Pset_WallCommon".into(), name: "FireRating".into(), value: "EI30".into() }], colors: vec![[1, 2, 3, 255]; 12], tris: items_cube(), default_hidden: false };
    let raw = RawModel { elements: vec![own], info: vec![], warnings: vec![], lines: None };
    let o = raw.center();
    let m2 = build_model(raw, "x.ifc", o);
    let it2: Vec<(&Model, &Element)> = m2.elements.iter().map(|e| (&m2, e)).collect();
    let r2 = vec![SetRule { set: "S".into(), props: "Pset_WallCommon.FireRating = EI120".into(), ..Default::default() }];
    let over2 = build(&r2, &it2, &[ElemId { m: 0, e: 0 }], &|_| [ElemId { m: 0, e: 0 }].into_iter().collect());
    let (t2, _) = ifc_export::write_ifc_sets(&it2, DVec3::ZERO, "P", "2026-12-03T10:00:00", ifc_mvd::Mvd::Reference, &[], &over2, &[]);
    assert!(t2.contains("'FireRating',$,IFCLABEL('EI120')") || t2.contains("'FireRating',$,IFCTEXT('EI120')") || t2.contains("EI120"), "the set's value is written");
    assert!(!t2.contains("EI30"), "and the element's own value of the same property is not");
}

fn items_cube() -> Vec<[DVec3; 3]> {
    let p = |i: usize| DVec3::new((i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64);
    [[0, 1, 3], [0, 3, 2], [4, 7, 5], [4, 6, 7], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]].iter().map(|t| [p(t[0]), p(t[1]), p(t[2])]).collect()
}
