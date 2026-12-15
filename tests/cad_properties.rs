//! What a STEP / IGES file says about its parts, beyond the shape: material and density, volume, area and mass,
//! user attributes and the product data. (props.step: three 100 x 50 x 20 mm boxes - steel 7.85 g/cm3, aluminium
//! 2.70 g/cm3, and one without a material; the steel one carries a text, a real and an integer attribute.)
use bimrust::model::{RawElement, RawModel};
use bimrust::*;

fn load(f: &str) -> Option<RawModel> {
    if !occt::available() {
        eprintln!("OpenCascade not available - skipped");
        return None;
    }
    let path = format!("tests/fixtures/cad/{f}");
    let kind = occt::CadKind::from_ext(&formats::ext_of(&path)).unwrap();
    Some(
        occt::load_inprocess(&path, kind, occt::MeshQuality::default(), &|_, _| {})
            .unwrap_or_else(|e| panic!("{f}: {e}")),
    )
}

fn prop<'a>(e: &'a RawElement, group: &str, name: &str) -> Option<&'a str> {
    e.props
        .iter()
        .find(|p| p.group == group.into() && p.name == name.into())
        .map(|p| p.value.as_str())
}

fn part<'a>(m: &'a RawModel, name: &str) -> &'a RawElement {
    m.elements
        .iter()
        .find(|e| prop(e, "CAD", "Part name") == Some(name))
        .unwrap_or_else(|| {
            panic!(
                "no part {name}: {:?}",
                m.elements.iter().map(|e| &e.name).collect::<Vec<_>>()
            )
        })
}

fn number(s: &str) -> f64 {
    check::num(s).unwrap_or_else(|| panic!("not a number: {s}"))
}

#[test]
fn material_density_quantities_and_mass() {
    let Some(m) = load("props.step") else { return };
    assert_eq!(m.elements.len(), 3);
    for e in &m.elements {
        eprintln!(
            "{}: {:?}",
            e.name,
            e.props
                .iter()
                .map(|p| format!("{}.{}={}", p.group, p.name, p.value))
                .collect::<Vec<_>>()
        );
    }
    let steel = part(&m, "Steel block");
    assert_eq!(prop(steel, "Material", "Material"), Some("Steel S355"));
    assert_eq!(
        prop(steel, "Material", "Description"),
        Some("Structural steel")
    );
    assert!(
        (number(prop(steel, "Material", "Density").unwrap()) - 7850.0).abs() < 1.0,
        "kg/m3: {:?}",
        prop(steel, "Material", "Density")
    );
    // 100 x 50 x 20 mm = 1e-4 m3, area 2 (5000 + 2000 + 1000) mm2 = 0.016 m2, mass = 1e-4 * 7850 = 0.785 kg
    assert!(
        (number(prop(steel, "Quantities", "Volume").unwrap()) - 1.0e-4).abs() < 1e-8,
        "{:?}",
        prop(steel, "Quantities", "Volume")
    );
    assert!((number(prop(steel, "Quantities", "Surface area").unwrap()) - 0.016).abs() < 1e-6);
    assert!(
        (number(prop(steel, "Quantities", "Mass").unwrap()) - 0.785).abs() < 1e-3,
        "{:?}",
        prop(steel, "Quantities", "Mass")
    );
    let alu = part(&m, "Aluminium block");
    assert_eq!(prop(alu, "Material", "Material"), Some("Aluminium 6061"));
    assert!((number(prop(alu, "Quantities", "Mass").unwrap()) - 0.270).abs() < 1e-3);
    // no material: the geometry is still measured, but there is no mass to guess
    let plain = part(&m, "Plain block");
    assert!(
        prop(plain, "Material", "Material").is_none()
            && prop(plain, "Quantities", "Mass").is_none()
    );
    assert!(prop(plain, "Quantities", "Volume").is_some());
}

/// the same parts as a CAD system writes the density: kg / m3 with the right exponents (mass^1 x length^-3)
#[test]
fn a_density_in_kilograms_per_cubic_metre_is_read_too() {
    let Some(m) = load("props_si.step") else {
        return;
    };
    let steel = part(&m, "Steel block");
    assert_eq!(prop(steel, "Material", "Material"), Some("Steel S355"));
    assert!(
        (number(prop(steel, "Material", "Density").unwrap()) - 7850.0).abs() < 1.0,
        "{:?}",
        prop(steel, "Material", "Density")
    );
    assert!((number(prop(steel, "Quantities", "Mass").unwrap()) - 0.785).abs() < 1e-3);
    assert!(
        (number(prop(part(&m, "Aluminium block"), "Quantities", "Mass").unwrap()) - 0.270).abs()
            < 1e-3
    );
}

#[test]
fn user_attributes_and_product_data() {
    let Some(m) = load("props.step") else { return };
    let steel = part(&m, "Steel block");
    assert_eq!(prop(steel, "STEP attributes", "Supplier"), Some("Acme Ltd"));
    assert!((number(prop(steel, "STEP attributes", "Load limit").unwrap()) - 12.5).abs() < 1e-9);
    assert_eq!(
        number(prop(steel, "STEP attributes", "Batch").unwrap()),
        42.0
    );
    assert!(
        prop(steel, "STEP product", "ProductName").is_some(),
        "the product name"
    );
    // the other parts do not borrow them
    assert!(prop(part(&m, "Plain block"), "STEP attributes", "Supplier").is_none());
}

#[test]
fn the_new_properties_are_found_by_the_checker_and_the_ids() {
    let Some(raw) = load("props.step") else {
        return;
    };
    let o = raw.center();
    let model = build_model(raw, "props.step", o);
    // the material is a material for IDS, the mass a property
    let rules = vec![{
        let mut r = check::Rule::new("steel has a mass");
        r.applicability.push(check::Facet {
            kind: check::Kind::Material,
            value: check::Value::one("Steel S355"),
            ..Default::default()
        });
        r.requirements.push(check::Facet::property(
            "Quantities",
            "Mass",
            check::Value::Range {
                min: Some(0.5),
                max: Some(1.0),
            },
        ));
        r
    }];
    let res = check::run(&rules, &[(0, &model)]);
    assert_eq!(
        (res[0].checked, res[0].failed.len()),
        (1, 0),
        "one steel part, 0.785 kg"
    );
    // parts with no material fail a "must have a material" requirement
    let mut r = check::Rule::new("material");
    r.requirements.push(check::Facet {
        kind: check::Kind::Material,
        ..Default::default()
    });
    let res = check::run(&[r], &[(0, &model)]);
    assert_eq!(
        (res[0].checked, res[0].failed.len()),
        (3, 1),
        "only the plain block has no material"
    );
}

#[test]
fn files_without_properties_still_open_as_before() {
    for f in ["asm.step", "asm_m.step", "asm.igs", "parts.brep"] {
        let Some(m) = load(f) else { return };
        assert!(!m.elements.is_empty(), "{f}");
        for e in &m.elements {
            assert!(
                prop(e, "Material", "Material").is_none(),
                "{f}: nothing invented"
            );
            // the quantities come from the geometry
            if let Some(v) = prop(e, "Quantities", "Volume") {
                assert!(number(v) > 0.0, "{f}: {v}");
            }
        }
    }
}
