//! The stamp next to a .bimc cache: the cache is opened only when it was written by this reader from exactly this
//! source (size + date), not merely because its file date is newer than the source's.
use bimrust::bimc;
use bimrust::model::{Prop, RawElement, RawModel};
use glam::DVec3;

fn dir(name: &str) -> String {
    let d = std::env::temp_dir().join(format!("mb_cache_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d.to_string_lossy().to_string()
}

fn model() -> RawModel {
    let tris = vec![[DVec3::ZERO, DVec3::X, DVec3::Y]];
    RawModel {
        lines: None,
        elements: vec![RawElement {
            name: "Wall".into(),
            ifc_type: "IfcWall".into(),
            guid: "g1".into(),
            storey: "Level 1".into(),
            props: vec![Prop {
                group: "Pset".into(),
                name: "IsExternal".into(),
                value: "true".into(),
            }],
            colors: vec![[200, 200, 200, 255]],
            tris,
            default_hidden: false,
        }],
        info: vec![],
        warnings: vec![],
    }
}

/// A stamp with an explicit reader version (as an older release would have left it).
fn stamp(cache: &str, reader: u32) {
    let meta = format!("{cache}.meta");
    let src = bimc::source_of_cache(cache).unwrap();
    let m = std::fs::metadata(&src).unwrap();
    let t = m
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos() as u64;
    let mut b = b"MBMC".to_vec();
    b.push(1);
    b.extend_from_slice(&[0, 0, 0]);
    b.extend_from_slice(&reader.to_le_bytes());
    b.extend_from_slice(&m.len().to_le_bytes());
    b.extend_from_slice(&t.to_le_bytes());
    std::fs::write(meta, b).unwrap();
}

fn info(v: &str) -> Vec<(String, String)> {
    vec![("Simplified".to_string(), v.to_string())]
}

#[test]
fn a_simplified_cache_is_used_only_when_it_fits_the_budget() {
    // a whole model always fits
    assert!(bimc::cache_fits(&[], 1_000));
    assert_eq!(bimc::simplified_kept(&[]), None);
    // what the model kept is read from the "Simplified" line
    assert_eq!(bimc::simplified_kept(&info("660000000 -> 34314164 triangles")), Some(34_314_164));
    // it fits when it kept no more than the budget, with a quarter to spare
    assert!(bimc::cache_fits(&info("660000000 -> 34314164 triangles"), 34_500_000));
    assert!(bimc::cache_fits(&info("660000000 -> 34314164 triangles"), 28_000_000));
    // a computer with much less memory reads the source again
    assert!(!bimc::cache_fits(&info("660000000 -> 34314164 triangles"), 20_000_000));
    // a "Simplified" line that cannot be read is not trusted
    assert!(!bimc::cache_fits(&info("a lot"), 60_000_000));
}

#[test]
fn a_simplified_model_keeps_its_line_through_the_cache() {
    let d = dir("simplified");
    let src = format!("{d}\\big.nwd");
    std::fs::write(&src, b"x").unwrap();
    let cp = bimc::cache_path(&src);
    let mut m = model();
    m.info = info("100 -> 12 triangles");
    bimc::write(&m, &cp).unwrap();
    assert!(bimc::cache_status(&src).fresh);
    let back = bimc::read(&cp).unwrap();
    assert_eq!(bimc::simplified_kept(&back.info), Some(12));
}

#[test]
fn cache_written_next_to_its_source_is_fresh() {
    let d = dir("fresh");
    let src = format!("{d}\\model.ifc");
    std::fs::write(&src, b"ISO-10303-21; ...").unwrap();
    let cache = bimc::cache_path(&src);
    let n = bimc::write(&model(), &cache).unwrap();
    assert!(n > 0);
    let st = bimc::cache_status(&src);
    assert!(st.exists && st.fresh, "{st:?}");
    assert_eq!(st.reader, Some(bimc::reader_version(&src)));
    assert_eq!(bimc::fresh_cache(&src).as_deref(), Some(cache.as_str()));
    // and it still reads back
    assert_eq!(bimc::read(&cache).unwrap().elements.len(), 1);
}

/// The bug this guards against: the cache was newer than the source, so the old check (date only) opened it even
/// though it had been written by another reader from another version of the model.
#[test]
fn newer_cache_without_a_matching_stamp_is_not_used() {
    let d = dir("newer");
    let src = format!("{d}\\model.ifc");
    std::fs::write(&src, b"v1").unwrap();
    let cache = bimc::cache_path(&src);
    bimc::write(&model(), &cache).unwrap();

    // an older reader: the file dates still say "cache is newer", the stamp says otherwise
    stamp(&cache, bimc::reader_version(&src) + 1);
    let st = bimc::cache_status(&src);
    assert!(st.exists && !st.fresh, "{st:?}");
    assert!(st.reason.unwrap().contains("reader"));
    assert_eq!(bimc::fresh_cache(&src), None);

    // no stamp at all (written before stamps existed): raw encoded bytes, no trailer and no .meta
    std::fs::remove_file(format!("{cache}.meta")).unwrap();
    std::fs::write(&cache, bimc::encode(&model())).unwrap();
    let st = bimc::cache_status(&src);
    assert!(st.exists && !st.fresh, "{st:?}");
    assert!(st.reason.unwrap().contains("stamp"));
    assert_eq!(bimc::fresh_cache(&src), None);
}

#[test]
fn changed_source_invalidates_the_cache() {
    let d = dir("changed");
    let src = format!("{d}\\model.ifc");
    std::fs::write(&src, b"v1").unwrap();
    let cache = bimc::cache_path(&src);
    bimc::write(&model(), &cache).unwrap();
    assert!(bimc::cache_status(&src).fresh);

    // the same number of bytes, another model: the date is what catches it (set explicitly: on Linux two writes
    // a few microseconds apart get the same modification time)
    std::fs::write(&src, b"v2").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(10);
    std::fs::File::options().write(true).open(&src).unwrap().set_modified(later).unwrap();
    let st = bimc::cache_status(&src);
    assert!(!st.fresh, "{st:?}");
    assert_eq!(bimc::fresh_cache(&src), None);

    // another size
    std::fs::write(&src, b"v2 with more bytes").unwrap();
    let st = bimc::cache_status(&src);
    assert!(!st.fresh, "{st:?}");
    assert!(st.reason.unwrap().contains("bytes"));
}

#[test]
fn rebuild_removes_cache_stamp_and_lines() {
    let d = dir("remove");
    let src = format!("{d}\\plan.dwg");
    std::fs::write(&src, b"AC1032").unwrap();
    let cache = bimc::cache_path(&src);
    assert!(cache.ends_with("plan.dwg.v2.bimc"));
    bimc::write(&model(), &cache).unwrap();
    let lines = bimrust::model::RawLines::default();
    bimc::write_lines(&lines, &cache).unwrap();
    assert!(bimc::cache_status(&src).fresh);

    assert!(bimc::remove_cache(&src).unwrap());
    assert!(!std::path::Path::new(&cache).exists());
    assert!(!std::path::Path::new(&format!("{cache}.meta")).exists());
    assert!(!std::path::Path::new(&format!("{cache}.lines")).exists());
    assert!(!bimc::cache_status(&src).exists);
    assert_eq!(bimc::fresh_cache(&src), None);
    // nothing left to delete
    assert!(!bimc::remove_cache(&src).unwrap());
}

#[test]
fn a_cache_without_its_source_gets_no_stamp() {
    let d = dir("lone");
    let src = format!("{d}\\model.ifc");
    std::fs::write(&src, b"x").unwrap();
    let elsewhere = format!("{d}\\export.bimc");
    bimc::write(&model(), &elsewhere).unwrap();
    assert!(!std::path::Path::new(&format!("{elsewhere}.meta")).exists());
    assert_eq!(bimc::source_of_cache(&elsewhere), None);
    assert_eq!(bimc::source_of_cache("C:\\nowhere\\x.ifc.bimc"), None);
}
