//! IDS 1.0 (buildingSMART Information Delivery Specification): what a specification says is what the checker does.
//! Each test writes a small .ids document, runs it on a small model and names the elements that must pass and fail.
use bimrust::check::{self, Card, Kind, Value};
use bimrust::model::{Model, Prop, RawElement, RawModel};
use bimrust::*;
use glam::DVec3;

fn element(name: &str, ty: &str, level: &str, x: f64, props: &[(&str, &str, &str)]) -> RawElement {
    let p = |i: usize| {
        DVec3::new(
            x + (i & 1) as f64,
            ((i >> 1) & 1) as f64,
            ((i >> 2) & 1) as f64,
        )
    };
    let tris: Vec<[DVec3; 3]> = [
        [0, 1, 3],
        [0, 3, 2],
        [4, 7, 5],
        [4, 6, 7],
        [0, 4, 5],
        [0, 5, 1],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 3],
    ]
    .iter()
    .map(|t| [p(t[0]), p(t[1]), p(t[2])])
    .collect();
    RawElement {
        name: name.into(),
        ifc_type: ty.into(),
        guid: format!("G-{name}"),
        storey: level.into(),
        props: props
            .iter()
            .map(|(g, n, v)| Prop {
                group: g.to_string().into(),
                name: n.to_string().into(),
                value: v.to_string().into(),
            })
            .collect(),
        colors: vec![[180, 180, 180, 255]; tris.len()],
        tris,
        default_hidden: false,
    }
}

/// W1, W2, W3 walls, D1 a door, S1 a slab, C1..C2 nothing else
fn model() -> Model {
    let raw = RawModel {
        lines: None,
        elements: vec![
            element(
                "W1",
                "IfcWall",
                "Level 1",
                0.0,
                &[
                    ("Pset_WallCommon", "FireRating", "EI60"),
                    ("Pset_WallCommon", "IsExternal", "TRUE"),
                    ("Dimensions", "Thickness", "0.25"),
                    ("Dimensions", "Mark", "A1"),
                    ("Element", "Description", "Outer wall"),
                    ("Element", "PredefinedType", "STANDARD"),
                    ("Classification", "Uniclass 2015", "EF_25_10"),
                    ("Material", "Material", "Concrete"),
                ],
            ),
            element(
                "W2",
                "IfcWall",
                "Level 1",
                3.0,
                &[
                    ("Pset_WallCommon", "FireRating", "EI30"),
                    ("Pset_WallCommon", "IsExternal", "FALSE"),
                    ("Dimensions", "Thickness", "0.10"),
                    ("Dimensions", "Mark", "A2"),
                    ("Material", "Material", "Brick"),
                ],
            ),
            element("W3", "IfcWall", "", 6.0, &[("Dimensions", "Mark", "A2")]),
            element(
                "D1",
                "IfcDoor",
                "Level 1",
                9.0,
                &[("Pset_DoorCommon", "FireRating", "EI60")],
            ),
            element(
                "S1",
                "IfcSlab",
                "Level 2",
                12.0,
                &[("Pset_SlabCommon", "LoadBearing", "TRUE")],
            ),
        ],
        info: vec![],
        warnings: vec![],
    };
    let o = raw.center();
    build_model(raw, "ids_test.ifc", o)
}

fn ids(spec_attrs: &str, applicability: &str, requirements: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ids:ids xmlns:ids="http://standards.buildingsmart.org/IDS" xmlns:xs="http://www.w3.org/2001/XMLSchema">
<ids:info><ids:title>test</ids:title></ids:info>
<ids:specifications>
<ids:specification name="spec" ifcVersion="IFC4" {spec_attrs}>
<ids:applicability {app_attrs}>{applicability}</ids:applicability>
<ids:requirements>{requirements}</ids:requirements>
</ids:specification>
</ids:specifications>
</ids:ids>"#,
        app_attrs = r#"minOccurs="0" maxOccurs="unbounded""#
    )
}

const WALLS: &str =
    r#"<ids:entity><ids:name><ids:simpleValue>IFCWALL</ids:simpleValue></ids:name></ids:entity>"#;

fn prop(set: &str, name: &str, value: &str, card: &str) -> String {
    format!(
        r#"<ids:property cardinality="{card}"><ids:propertySet><ids:simpleValue>{set}</ids:simpleValue></ids:propertySet><ids:baseName><ids:simpleValue>{name}</ids:simpleValue></ids:baseName>{value}</ids:property>"#
    )
}

fn restriction(inner: &str) -> String {
    format!(r#"<ids:value><xs:restriction base="xs:string">{inner}</xs:restriction></ids:value>"#)
}

fn simple(v: &str) -> String {
    format!("<ids:value><ids:simpleValue>{v}</ids:simpleValue></ids:value>")
}

/// the names of the elements that fail the (single) specification of the document, and how many were checked
fn run(doc: &str, m: &Model) -> (Vec<String>, usize, check::RuleResult) {
    let (rules, warns) = check::parse_ids(doc, "test.ids").unwrap_or_else(|e| panic!("{e}\n{doc}"));
    assert!(warns.is_empty(), "unexpected warnings: {warns:?}");
    let res = check::run(&rules, &[(0, m)]);
    let mut failed: Vec<String> = res[0]
        .failed
        .iter()
        .map(|(id, _)| m.elements[id.e as usize].name.clone())
        .collect();
    failed.sort();
    (failed, res[0].checked, res.into_iter().next().unwrap())
}

fn fails(doc: &str) -> Vec<String> {
    run(doc, &model()).0
}

// ------------------------------------------------------------------ values

#[test]
fn a_property_that_must_exist() {
    let d = ids(
        "",
        WALLS,
        &prop("Pset_WallCommon", "FireRating", "", "required"),
    );
    let (f, checked, _) = run(&d, &model());
    assert_eq!(checked, 3, "three walls");
    assert_eq!(f, vec!["W3"], "the wall with no fire rating fails");
}

#[test]
fn a_simple_value_and_an_enumeration() {
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &simple("EI60"), "required")
        )),
        vec!["W2", "W3"]
    );
    let en = restriction(r#"<xs:enumeration value="EI60"/><xs:enumeration value="EI90"/>"#);
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &en, "required")
        )),
        vec!["W2", "W3"]
    );
    // next to other restrictions, whiteSpace "collapse" asks for nothing more
    let en = restriction(r#"<xs:enumeration value="EI60"/><xs:whiteSpace value="collapse"/>"#);
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &en, "required")
        )),
        vec!["W2", "W3"]
    );
}

#[test]
fn a_pattern() {
    let p = restriction(r#"<xs:pattern value="EI[0-9]+"/>"#);
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &p, "required")
        )),
        vec!["W3"],
        "EI60 and EI30 match, the missing one fails"
    );
    let p = restriction(r#"<xs:pattern value="EI[0-5]0"/>"#);
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &p, "required")
        )),
        vec!["W1", "W3"],
        "EI60 does not match [0-5]"
    );
}

#[test]
fn inclusive_and_exclusive_bounds_are_different() {
    let b = |inner: &str| {
        fails(&ids(
            "",
            WALLS,
            &prop("Dimensions", "Thickness", &restriction(inner), "required"),
        ))
    };
    assert_eq!(
        b(r#"<xs:minInclusive value="0.25"/>"#),
        vec!["W2", "W3"],
        "0.25 is allowed by minInclusive 0.25"
    );
    assert_eq!(
        b(r#"<xs:minExclusive value="0.25"/>"#),
        vec!["W1", "W2", "W3"],
        "0.25 is NOT allowed by minExclusive 0.25"
    );
    assert_eq!(b(r#"<xs:maxInclusive value="0.25"/>"#), vec!["W3"]);
    assert_eq!(
        b(r#"<xs:maxExclusive value="0.25"/>"#),
        vec!["W1", "W3"],
        "0.25 is NOT allowed by maxExclusive 0.25"
    );
    assert_eq!(
        b(r#"<xs:minInclusive value="0.05"/><xs:maxInclusive value="0.2"/>"#),
        vec!["W1", "W3"],
        "both bounds"
    );
}

#[test]
fn lengths_are_checked() {
    let l = |inner: &str| {
        fails(&ids(
            "",
            WALLS,
            &prop("Dimensions", "Mark", &restriction(inner), "required"),
        ))
    };
    assert_eq!(
        l(r#"<xs:length value="2"/>"#),
        vec![] as Vec<String>,
        "A1, A2, A2 have two characters"
    );
    assert_eq!(l(r#"<xs:length value="3"/>"#), vec!["W1", "W2", "W3"]);
    assert_eq!(l(r#"<xs:minLength value="3"/>"#), vec!["W1", "W2", "W3"]);
    assert_eq!(l(r#"<xs:maxLength value="1"/>"#), vec!["W1", "W2", "W3"]);
    assert_eq!(
        l(r#"<xs:minLength value="1"/><xs:maxLength value="2"/>"#),
        vec![] as Vec<String>
    );
}

#[test]
fn a_restriction_that_is_not_understood_never_passes() {
    // better a failure that says so than a check that passes without checking
    let d = ids(
        "",
        WALLS,
        &prop(
            "Dimensions",
            "Mark",
            &restriction(r#"<xs:whiteSpace value="collapse"/>"#),
            "required",
        ),
    );
    let (rules, warns) = check::parse_ids(&d, "t").unwrap();
    assert!(
        warns
            .iter()
            .any(|w| w.contains("whiteSpace") || w.contains("restriction")),
        "a warning names it: {warns:?}"
    );
    let res = check::run(&rules, &[(0, &model())]);
    assert_eq!(res[0].failed.len(), 3, "the requirement cannot be met");
}

// ------------------------------------------------------------------ cardinality

#[test]
fn required_optional_and_prohibited_requirements() {
    let p = |card: &str| {
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", "", card),
        ))
    };
    assert_eq!(p("required"), vec!["W3"]);
    assert_eq!(p("optional"), vec![] as Vec<String>);
    assert_eq!(
        p("prohibited"),
        vec!["W1", "W2"],
        "walls that HAVE a fire rating fail"
    );
    // optional with a value: when it is there it must be right
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &prop("Pset_WallCommon", "FireRating", &simple("EI60"), "optional")
        )),
        vec!["W2"]
    );
}

#[test]
fn the_specification_itself_can_be_required_optional_or_prohibited() {
    let columns = r#"<ids:entity><ids:name><ids:simpleValue>IFCCOLUMN</ids:simpleValue></ids:name></ids:entity>"#;
    let req = prop("Pset_ColumnCommon", "Reference", "", "required");
    // there are no columns in the model
    let optional = ids("", columns, &req);
    assert!(
        run(&optional, &model()).2.note.is_empty(),
        "minOccurs 0: nothing to check is fine"
    );
    let required = optional.replace(r#"minOccurs="0""#, r#"minOccurs="1""#);
    let (_, checked, r) = run(&required, &model());
    assert_eq!(checked, 0);
    assert!(
        !r.note.is_empty(),
        "minOccurs 1: a specification that covers nothing is not satisfied"
    );
    // prohibited: maxOccurs 0 - there must be no walls at all
    let prohibited = ids("", WALLS, &req).replace(
        r#"minOccurs="0" maxOccurs="unbounded""#,
        r#"minOccurs="0" maxOccurs="0""#,
    );
    let (f, _, r) = run(&prohibited, &model());
    assert_eq!(
        f,
        vec!["W1", "W2", "W3"],
        "every wall that is there is a failure"
    );
    assert!(!r.note.is_empty() || !f.is_empty());
}

// ------------------------------------------------------------------ the other facets

#[test]
fn attributes_classifications_materials_and_predefined_types() {
    let attr = |name: &str, value: &str| {
        format!(
            r#"<ids:attribute cardinality="required"><ids:name><ids:simpleValue>{name}</ids:simpleValue></ids:name>{value}</ids:attribute>"#
        )
    };
    assert_eq!(
        fails(&ids("", WALLS, &attr("Name", &simple("W1")))),
        vec!["W2", "W3"]
    );
    assert_eq!(
        fails(&ids("", WALLS, &attr("Description", ""))),
        vec!["W2", "W3"],
        "only W1 has a description"
    );
    assert_eq!(
        fails(&ids(
            "",
            WALLS,
            &attr(
                "Description",
                &restriction(r#"<xs:pattern value="Outer.*"/>"#)
            )
        )),
        vec!["W2", "W3"]
    );
    let cls = |sys: &str, val: &str| {
        format!(
            r#"<ids:classification cardinality="required"><ids:value><ids:simpleValue>{val}</ids:simpleValue></ids:value><ids:system><ids:simpleValue>{sys}</ids:simpleValue></ids:system></ids:classification>"#
        )
    };
    assert_eq!(
        fails(&ids("", WALLS, &cls("Uniclass 2015", "EF_25_10"))),
        vec!["W2", "W3"]
    );
    assert_eq!(
        fails(&ids("", WALLS, &cls("OmniClass", "EF_25_10"))),
        vec!["W1", "W2", "W3"],
        "another system"
    );
    let mat = |v: &str| {
        format!(
            r#"<ids:material cardinality="required"><ids:value><ids:simpleValue>{v}</ids:simpleValue></ids:value></ids:material>"#
        )
    };
    assert_eq!(fails(&ids("", WALLS, &mat("Concrete"))), vec!["W2", "W3"]);
    // the predefined type is part of the applicability
    let std = r#"<ids:entity><ids:name><ids:simpleValue>IFCWALL</ids:simpleValue></ids:name><ids:predefinedType><ids:simpleValue>STANDARD</ids:simpleValue></ids:predefinedType></ids:entity>"#;
    let (_, checked, _) = run(
        &ids(
            "",
            std,
            &prop("Pset_WallCommon", "FireRating", "", "required"),
        ),
        &model(),
    );
    assert_eq!(checked, 1, "only W1 is a STANDARD wall");
}

#[test]
fn the_applicability_combines_with_and() {
    // walls that are external
    let app = format!(
        "{WALLS}{}",
        prop("Pset_WallCommon", "IsExternal", &simple("TRUE"), "required")
    );
    let (_, checked, _) = run(
        &ids("", &app, &prop("Dimensions", "Mark", "", "required")),
        &model(),
    );
    assert_eq!(checked, 1, "W1 only");
    // a boolean is TRUE however the model writes it
    let mut m = model();
    for e in m.elements.iter_mut().filter(|e| &*e.name == "W2") {
        for p in e.props.iter_mut().filter(|p| &*p.name == "IsExternal") {
            p.value = "No".into();
        }
    }
    let d = ids(
        "",
        WALLS,
        &prop(
            "Pset_WallCommon",
            "IsExternal",
            &simple("FALSE"),
            "required",
        ),
    );
    assert_eq!(
        run(&d, &m).0,
        vec!["W1", "W3"],
        "No = FALSE; W1 is TRUE, W3 has none"
    );
}

#[test]
fn part_of_a_storey_is_checked() {
    let part = r#"<ids:partOf relation="IFCRELCONTAINEDINSPATIALSTRUCTURE"><ids:entity><ids:name><ids:simpleValue>IFCBUILDINGSTOREY</ids:simpleValue></ids:name></ids:entity></ids:partOf>"#;
    let (rules, warns) = check::parse_ids(&ids("", WALLS, part), "t").unwrap();
    assert!(warns.is_empty(), "storeys are understood: {warns:?}");
    let res = check::run(&rules, &[(0, &model())]);
    let m = model();
    let names: Vec<String> = res[0]
        .failed
        .iter()
        .map(|(id, _)| m.elements[id.e as usize].name.clone())
        .collect();
    assert_eq!(
        names,
        vec!["W3".to_string()],
        "W3 has no level: it is not part of a storey"
    );
    // another relation: the walls are in no assembly
    let nest = r#"<ids:partOf relation="IFCRELNESTS"><ids:entity><ids:name><ids:simpleValue>IFCELEMENTASSEMBLY</ids:simpleValue></ids:name></ids:entity></ids:partOf>"#;
    assert_eq!(fails(&ids("", WALLS, nest)), vec!["W1", "W2", "W3"]);
    // a relation that cannot be checked is reported, and the requirement does not pass
    let other = nest.replace("IFCRELNESTS", "IFCRELCONNECTSELEMENTS");
    let (rules, warns) = check::parse_ids(&ids("", WALLS, &other), "t").unwrap();
    assert!(
        warns.iter().any(|w| w.contains("IFCRELCONNECTSELEMENTS")),
        "{warns:?}"
    );
    assert_eq!(check::run(&rules, &[(0, &model())])[0].failed.len(), 3);
}

// ------------------------------------------------------------------ the file

#[test]
fn the_written_ids_reads_back_the_same_and_keeps_what_it_says() {
    let (mut rules, _) = check::parse_ids(
        &ids(
            "",
            WALLS,
            &format!(
                "{}{}",
                prop(
                    "Dimensions",
                    "Thickness",
                    &restriction(r#"<xs:minExclusive value="0.2"/><xs:maxInclusive value="0.5"/>"#),
                    "required"
                ),
                prop(
                    "Dimensions",
                    "Mark",
                    &restriction(r#"<xs:minLength value="2"/>"#),
                    "required"
                )
            ),
        ),
        "t",
    )
    .unwrap();
    rules[0].name = "Walls: thickness & mark <ok>".into();
    rules[0].min_occurs = 1;
    rules[0].max_occurs = Some(10);
    let xml = check::write_ids(&rules, "T", "2026-12-03");
    assert!(
        xml.contains("minExclusive") && xml.contains("minLength"),
        "the restrictions are written:\n{xml}"
    );
    let (back, warns) = check::parse_ids(&xml, "t").unwrap();
    assert!(warns.is_empty(), "{warns:?}");
    assert_eq!(back[0].name, rules[0].name);
    assert_eq!(back[0].requirements, rules[0].requirements);
    assert_eq!(back[0].applicability, rules[0].applicability);
    assert_eq!((back[0].min_occurs, back[0].max_occurs), (1, Some(10)));
    // and it checks the same
    let (f1, c1) = (
        check::run(&rules, &[(0, &model())]),
        check::run(&back, &[(0, &model())]),
    );
    assert_eq!(
        (f1[0].checked, f1[0].failed.len()),
        (c1[0].checked, c1[0].failed.len())
    );
}

#[test]
fn awkward_documents_are_read_or_refused_cleanly() {
    // a BOM, comments, entities in names, an empty specification list, text that is not XML
    let d = ids(
        "",
        WALLS,
        &prop("Pset_WallCommon", "FireRating", "", "required"),
    );
    let with_bom = format!("\u{feff}{d}");
    assert!(check::parse_ids(&with_bom, "t").is_ok());
    let commented = d.replace(
        "<ids:specifications>",
        "<ids:specifications><!-- a comment -->",
    );
    assert!(check::parse_ids(&commented, "t").is_ok());
    let amp = d.replace(r#"name="spec""#, r#"name="Walls &amp; doors &lt;A&gt;""#);
    assert_eq!(
        check::parse_ids(&amp, "t").unwrap().0[0].name,
        "Walls & doors <A>"
    );
    assert!(check::parse_ids(
        "<ids:ids xmlns:ids=\"x\"><ids:specifications/></ids:ids>",
        "t"
    )
    .is_err());
    assert!(check::parse_ids("hello", "t").is_err());
    assert!(check::parse_ids("<other/>", "t").is_err());
    assert!(check::parse_ids("", "t").is_err());
    let _ = (Card::Required, Kind::Entity, Value::Any);
}

// ------------------------------------------------------------------ digits, several restrictions, the IFC version

#[test]
fn digits_and_several_restrictions_at_once() {
    let b = |inner: &str| {
        fails(&ids(
            "",
            WALLS,
            &prop("Dimensions", "Thickness", &restriction(inner), "required"),
        ))
    };
    // W1 0.25, W2 0.10 (= 0.1), W3 none
    assert_eq!(b(r#"<xs:fractionDigits value="2"/>"#), vec!["W3"]);
    assert_eq!(b(r#"<xs:fractionDigits value="1"/>"#), vec!["W1", "W3"]);
    assert_eq!(b(r#"<xs:totalDigits value="1"/>"#), vec!["W1", "W3"]);
    assert_eq!(b(r#"<xs:totalDigits value="2"/>"#), vec!["W3"]);
    // every restriction counts, not only the first one
    assert_eq!(
        b(r#"<xs:minInclusive value="0.05"/><xs:fractionDigits value="1"/>"#),
        vec!["W1", "W3"]
    );
    assert_eq!(
        b(r#"<xs:minInclusive value="0.2"/><xs:fractionDigits value="1"/>"#),
        vec!["W1", "W2", "W3"]
    );
    let m = |inner: &str| {
        fails(&ids(
            "",
            WALLS,
            &prop("Dimensions", "Mark", &restriction(inner), "required"),
        ))
    };
    assert_eq!(
        m(r#"<xs:pattern value="A.*"/><xs:maxLength value="1"/>"#),
        vec!["W1", "W2", "W3"],
        "the length counts beside the pattern"
    );
    assert_eq!(
        m(r#"<xs:pattern value="A1"/><xs:pattern value="B.*"/>"#),
        vec!["W2", "W3"],
        "one of several patterns is enough"
    );
    for (v, total, fraction) in [
        ("012.50", 3, 1),
        ("0.0123", 4, 4),
        ("-7 m", 1, 0),
        ("0", 1, 0),
        ("1200", 4, 0),
    ] {
        let d = |t: Option<usize>, f: Option<usize>| {
            Value::Digits {
                total: t,
                fraction: f,
            }
            .matches(v)
        };
        assert!(d(Some(total), Some(fraction)), "{v}");
        assert!(!d(Some(total - 1), None), "{v}: total");
        assert!(fraction == 0 || !d(None, Some(fraction - 1)), "{v}");
    }
}

#[test]
fn a_limit_that_is_not_a_number_never_passes() {
    let d = ids(
        "",
        WALLS,
        &prop(
            "Dimensions",
            "Thickness",
            &restriction(r#"<xs:minInclusive value="0.05"/><xs:maxInclusive value="2026-01-01"/>"#),
            "required",
        ),
    );
    let (rules, warns) = check::parse_ids(&d, "t").unwrap();
    assert!(
        warns.iter().any(|w| w.contains("maxInclusive")),
        "{warns:?}"
    );
    assert_eq!(check::run(&rules, &[(0, &model())])[0].failed.len(), 3);
    // a prohibition that cannot be checked does not pass either
    let d = d.replace(r#"cardinality="required""#, r#"cardinality="prohibited""#);
    let (rules, _) = check::parse_ids(&d, "t").unwrap();
    assert_eq!(check::run(&rules, &[(0, &model())])[0].failed.len(), 3);
}

#[test]
fn the_ifc_version_of_the_specification_is_compared_with_the_model() {
    let d = ids("", WALLS, &prop("Dimensions", "Mark", "", "required"));
    let note = |doc: &str, schema: Option<&str>, path: &str| {
        let mut m = model();
        m.path = path.into();
        if let Some(s) = schema {
            m.info.push(("Schema".into(), s.into()));
        }
        let (_, checked, r) = run(doc, &m);
        assert_eq!(checked, 3, "checked all the same");
        assert!(r.note.is_empty());
        r.version_note
    };
    assert_eq!(note(&d, Some("IFC4"), "a.ifc"), "");
    let n = note(&d, Some("IFC2X3"), "a.ifc");
    assert!(n.contains("IFC2X3") && n.contains("IFC4"), "{n}");
    assert!(
        !note(&d, Some("IFC4X3"), "a.ifc").is_empty(),
        "IFC4X3 is not IFC4"
    );
    let d43 = d.replace(r#"ifcVersion="IFC4""#, r#"ifcVersion="IFC2X3 IFC4X3_ADD2""#);
    assert_eq!(note(&d43, Some("IFC4X3"), "a.ifc"), "");
    assert_eq!(note(&d43, Some("IFC2X3_TC1"), "a.ifc"), "");
    assert_eq!(note(&d, None, "a.dwg"), "", "not an IFC model");
    assert_eq!(note(&d, Some("IFC2X3"), "a.rvt"), "", "a Revit model");
    // and it is written back
    let (rules, _) = check::parse_ids(&d43, "t").unwrap();
    assert!(
        check::write_ids(&rules, "T", "2026-12-23").contains(r#"ifcVersion="IFC2X3 IFC4X3_ADD2""#)
    );
}

// ------------------------------------------------------------------ partOf, on a real IFC

/// Wall in a building (no storey), B1 a beam of the truss T1, itself part of the frame F1, all in a space;
/// a door in the opening of the wall; B2 nested in B1; B3 in an assembly that is nowhere; the wall in a system and in a group without a name.
fn assembly_ifc() -> Model {
    // Git on Windows may write the file with CRLF
    let base = std::fs::read_to_string("tests/data/wall_opening.ifc")
        .unwrap()
        .replace("\r\n", "\n");
    let more = "\
#200=IFCBUILDING('b',$,'Building A',$,$,$,$,$,.ELEMENT.,$,$,$);
#201=IFCSPACE('s',$,'Room 1',$,$,$,$,$,.ELEMENT.,.INTERNAL.,$);
#202=IFCELEMENTASSEMBLY('t',$,'T1',$,$,$,$,$,.FACTORY.,.TRUSS.);
#203=IFCELEMENTASSEMBLY('f',$,'F1',$,'Portal',$,$,$,.SITE.,.USERDEFINED.);
#204=IFCBEAM('b1',$,'B1',$,$,#30,#46,$,.BEAM.);
#205=IFCBEAM('b2',$,'B2',$,$,#30,#46,$,.BEAM.);
#206=IFCDOOR('d1',$,'D1',$,$,#30,#46,$,2.,1.,.DOOR.,$,$);
#207=IFCGROUP('g',$,$,$,$);
#208=IFCBEAM('b3',$,'B3',$,$,#30,#46,$,.BEAM.);
#209=IFCELEMENTASSEMBLY('t2',$,'T2',$,$,$,$,$,.SITE.,.NOTDEFINED.);
#217=IFCRELAGGREGATES('r8',$,$,$,#209,(#208));
#210=IFCRELAGGREGATES('r1',$,$,$,#202,(#204));
#211=IFCRELAGGREGATES('r2',$,$,$,#203,(#202));
#212=IFCRELNESTS('r3',$,$,$,#204,(#205));
#213=IFCRELCONTAINEDINSPATIALSTRUCTURE('r4',$,$,$,(#203),#201);
#214=IFCRELCONTAINEDINSPATIALSTRUCTURE('r5',$,$,$,(#50),#200);
#215=IFCRELFILLSELEMENT('r6',$,$,$,#70,#206);
#216=IFCRELASSIGNSTOGROUP('r7',$,$,$,(#50),$,#207);
ENDSEC;
END-ISO";
    let raw = bimrust::ifc::load_ifc_bytes(
        base.replace("ENDSEC;\nEND-ISO", more).into_bytes(),
        &|_, _| {},
    )
    .unwrap();
    let o = raw.center();
    build_model(raw, "assembly.ifc", o)
}

#[test]
fn every_part_of_relation_is_checked() {
    let m = assembly_ifc();
    let all = r#"<ids:entity><ids:name><xs:restriction base="xs:string"><xs:pattern value="IFC.*"/></xs:restriction></ids:name></ids:entity>"#;
    let doc = |rel: &str, entity: &str, predefined: &str, card: &str| {
        let rel = if rel.is_empty() {
            String::new()
        } else {
            format!(r#" relation="{rel}""#)
        };
        let pt = if predefined.is_empty() {
            String::new()
        } else {
            format!("<ids:predefinedType><ids:simpleValue>{predefined}</ids:simpleValue></ids:predefinedType>")
        };
        ids(
            "",
            all,
            &format!(
                r#"<ids:partOf{rel} cardinality="{card}"><ids:entity><ids:name><ids:simpleValue>{entity}</ids:simpleValue></ids:name>{pt}</ids:entity></ids:partOf>"#
            ),
        )
    };
    // the elements that ARE part of it = the ones that fail when it is prohibited
    let part = |rel: &str, entity: &str, predefined: &str| {
        let (yes, checked, _) = run(&doc(rel, entity, predefined, "prohibited"), &m);
        let (no, _, _) = run(&doc(rel, entity, predefined, "required"), &m);
        assert_eq!(
            yes.len() + no.len(),
            checked,
            "required and prohibited are opposites"
        );
        yes
    };
    let none: Vec<String> = Vec::new();
    let agg = "IFCRELAGGREGATES";
    assert_eq!(part(agg, "IFCELEMENTASSEMBLY", ""), vec!["B1", "B3"]);
    assert_eq!(part(agg, "IFCELEMENTASSEMBLY", "TRUSS"), vec!["B1"]);
    assert_eq!(
        part(agg, "IFCELEMENTASSEMBLY", "Portal"),
        vec!["B1"],
        "an ancestor, with a type of the user's own"
    );
    assert_eq!(part(agg, "IFCELEMENTASSEMBLY", "GIRDER"), none);
    assert_eq!(part(agg, "IFCWALL", ""), none);
    assert_eq!(part("IFCRELNESTS", "IFCBEAM", ""), vec!["B2"]);
    let cont = "IFCRELCONTAINEDINSPATIALSTRUCTURE";
    assert_eq!(
        part(cont, "IFCSPACE", "INTERNAL"),
        vec!["B1", "B2"],
        "a part is where its whole is"
    );
    assert_eq!(
        part(cont, "IFCBUILDING", ""),
        vec!["D1", "Wall 1"],
        "a door is where its wall is"
    );
    assert_eq!(
        part(cont, "IFCBUILDINGSTOREY", ""),
        none,
        "a building is not a storey, nor is the assembly of B3, which is nowhere"
    );
    assert_eq!(
        part("", "IFCBUILDINGSTOREY", ""),
        none,
        "nothing is on a storey"
    );
    let group = "IFCRELASSIGNSTOGROUP";
    assert_eq!(
        part(group, "IFCDISTRIBUTIONSYSTEM", "VENTILATION"),
        vec!["Wall 1"]
    );
    assert_eq!(part(group, "IFCGROUP", ""), vec!["Wall 1"], "no name");
    assert_eq!(
        part("IFCRELVOIDSELEMENT IFCRELFILLSELEMENT", "IFCWALL", ""),
        vec!["D1"]
    );
    // no relation: any of them
    assert_eq!(part("", "IFCSPACE", ""), vec!["B1", "B2"]);
    assert_eq!(part("", "IFCWALL", ""), vec!["D1"]);
    // what the reader does not keep is said, and passes neither way
    for card in ["required", "prohibited"] {
        let (rules, warns) = check::parse_ids(&doc("", "IFCSITE", "", card), "t").unwrap();
        assert!(!warns.is_empty());
        let r = &check::run(&rules, &[(0, &m)])[0];
        assert_eq!(r.failed.len(), r.checked, "{card}");
    }
    // written and read back
    let (rules, _) =
        check::parse_ids(&doc(agg, "IFCELEMENTASSEMBLY", "TRUSS", "required"), "t").unwrap();
    let (back, warns) =
        check::parse_ids(&check::write_ids(&rules, "T", "2026-12-23"), "t").unwrap();
    assert!(warns.is_empty(), "{warns:?}");
    assert_eq!(back[0].requirements, rules[0].requirements);
}

#[test]
fn a_rule_saved_before_keeps_its_meaning() {
    // "Part of" from the editor of an older version: on a level, with that name
    let f: check::Facet = serde_json::from_str(
        r#"{"kind":"PartOf","set":"Any","name":"Any","value":{"OneOf":["Level 1"]},"card":"Required","unique":false}"#,
    )
    .unwrap();
    let m = model();
    let ok: Vec<&str> = m
        .elements
        .iter()
        .filter(|e| f.fails(e).is_none())
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(ok, vec!["W1", "W2", "D1"]);
}

#[test]
fn furniture_in_a_room_is_on_the_storey_of_the_room() {
    let raw = RawModel {
        elements: vec![element(
            "Chair",
            "IfcFurniture",
            "Level 1",
            0.0,
            &[(
                check::PART_OF,
                check::REL_CONTAINED,
                "IfcSpace.INTERNAL: Room 1",
            )],
        )],
        lines: None,
        info: vec![],
        warnings: vec![],
    };
    let o = raw.center();
    let m = build_model(raw, "room.ifc", o);
    let failed = |rel: &str| {
        let doc = ids(
            "",
            "<ids:entity><ids:name><ids:simpleValue>IFCFURNITURE</ids:simpleValue></ids:name></ids:entity>",
            &format!(
                r#"<ids:partOf{rel} cardinality="required"><ids:entity><ids:name><ids:simpleValue>IFCBUILDINGSTOREY</ids:simpleValue></ids:name></ids:entity></ids:partOf>"#
            ),
        );
        run(&doc, &m).0.len()
    };
    assert_eq!(failed(""), 0, "any relation: the room is on the storey");
    assert_eq!(
        failed(r#" relation="IFCRELCONTAINEDINSPATIALSTRUCTURE""#),
        1,
        "contained in the room itself"
    );
}
