//! Extended data (XDATA) of a DWG drawing: what an application (Civil 3D, a pump catalogue, a company add-in) attached
//! to an object comes back as properties. The drawing is written as a real DWG and read the way ManageBIM opens one.
use acadrust::entities::acis::primitives;
use acadrust::entities::solid3d::{AcisData, Solid3D};
use acadrust::tables::AppId;
use acadrust::xdata::{ExtendedDataRecord, XDataValue};
use acadrust::{CadDocument, DwgWriter, DxfVersion, EntityType};
use bimrust::model::RawModel;
use bimrust::*;

/// Builds a DWG with an ACIS solid carrying XData, writes it, reads it back. `None` only when OpenCascade is not
/// built (the solid cannot be meshed) - the caller then skips. When OCCT IS built, a result is always returned, so
/// an empty read is a real regression the caller catches, not a silent skip.
fn drawing(name: &str) -> Option<RawModel> {
    if !occt::available() {
        eprintln!("OpenCascade not available - skipped");
        return None;
    }
    let mut doc = CadDocument::with_version(DxfVersion::AC1018);
    doc.header.insertion_units = 4;
    // a real drawing registers the applications whose data it carries (the APPID table)
    for app in ["PUMPDATA", "AeccDbPipe"] {
        doc.app_ids.add(AppId::new(app)).unwrap();
    }
    let mut s = Solid3D::new();
    s.acis_data = AcisData::from_sat(
        &primitives::build_box([0.0, 0.0, 0.0], 100.0, 50.0, 20.0).to_sat_string(),
    );
    let mut rec = ExtendedDataRecord::new("PUMPDATA");
    rec.add_value(XDataValue::String("Flow=12 m3/h".into()));
    rec.add_value(XDataValue::String("Supplier: Acme \u{21}ărăș".into()));
    rec.add_value(XDataValue::Real(7.5));
    rec.add_value(XDataValue::Integer16(42));
    s.common.extended_data.add_record(rec);
    let mut civil = ExtendedDataRecord::new("AeccDbPipe");
    civil.add_value(XDataValue::String("Pipe network 1".into()));
    s.common.extended_data.add_record(civil);
    doc.add_entity(EntityType::Solid3D(s)).unwrap();
    let dir = std::env::temp_dir().join(format!("mb_dwg_xdata_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, DwgWriter::write_to_vec(&doc).unwrap()).unwrap();
    let r = load_any(&p.to_string_lossy(), &|_, _| {}, None).unwrap_or_else(|e| panic!("{e}"));
    let _ = std::fs::remove_dir_all(&dir);
    Some(r)
}

#[test]
fn xdata_of_a_dwg_solid_comes_back_as_properties() {
    let Some(m) = drawing("x.dwg") else { return };
    assert!(!m.elements.is_empty(), "the ACIS solid round-trip produced no elements - the DWG writer/reader or the OCCT mesh regressed");
    let e = &m.elements[0];
    let has = |g: &str, n: &str, v: &str| {
        e.props
            .iter()
            .any(|p| p.group == g.into() && p.name == n.into() && p.value == v)
    };
    let all: Vec<String> = e
        .props
        .iter()
        .map(|p| format!("{}.{}={}", p.group, p.name, p.value))
        .collect();
    assert!(has("XData PUMPDATA", "Flow", "12 m3/h"), "{all:?}");
    assert!(
        e.props.iter().any(|p| &*p.group == "XData PUMPDATA"
            && &*p.name == "Supplier"
            && p.value.contains("Acme")),
        "{all:?}"
    );
    assert!(
        e.props
            .iter()
            .any(|p| &*p.group == "XData PUMPDATA" && p.value.starts_with("7.5")),
        "the real: {all:?}"
    );
    assert!(
        e.props
            .iter()
            .any(|p| &*p.group == "XData PUMPDATA" && p.value == "42"),
        "the integer: {all:?}"
    );
    // another application's record stays in its own group (Civil 3D objects keep theirs under their own application names)
    assert!(
        e.props
            .iter()
            .any(|p| &*p.group == "XData AeccDbPipe" && p.value == "Pipe network 1"),
        "{all:?}"
    );
}
