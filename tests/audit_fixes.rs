//! Data that was lost without a message: found by the audit of 2026-12-31.
use bimrust::app::App;
use bimrust::model::{ElemId, Prop, RawElement, RawModel};
use glam::DVec3;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

/// A folder of its own for each test, also for the settings and the data of the application.
fn folder(name: &str) -> (MutexGuard<'static, ()>, PathBuf) {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("mb_audit_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("shared")).unwrap();
    std::env::set_var("APPDATA", d.join("roaming"));
    std::env::set_var("LOCALAPPDATA", d.join("local"));
    (g, d)
}

fn cube(name: &str, guid: &str, at: DVec3) -> RawElement {
    let p = |x: f64, y: f64, z: f64| at + DVec3::new(x, y, z);
    let q = [
        p(0., 0., 0.),
        p(1., 0., 0.),
        p(1., 1., 0.),
        p(0., 1., 0.),
        p(0., 0., 1.),
        p(1., 0., 1.),
        p(1., 1., 1.),
        p(0., 1., 1.),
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
    RawElement {
        name: name.into(),
        ifc_type: "IfcWall".into(),
        guid: guid.into(),
        storey: String::new(),
        props: vec![Prop {
            group: "P".into(),
            name: "Mark".into(),
            value: "1".into(),
        }],
        tris: f.iter().map(|t| [q[t[0]], q[t[1]], q[t[2]]]).collect(),
        colors: vec![],
        default_hidden: false,
    }
}

fn raw(elements: Vec<RawElement>) -> RawModel {
    RawModel {
        lines: None,
        elements,
        info: vec![],
        warnings: vec![],
    }
}

fn text(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn wait(a: &mut App) {
    let t = std::time::Instant::now();
    while !a.loads.is_empty() || !a.bimd_jobs.is_empty() {
        a.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(t.elapsed().as_secs() < 60, "still loading");
    }
}

/// A project on the disk with one model, two shared issues and the shared folder.
fn shared_project(d: &Path) -> (App, String) {
    let model = text(&d.join("walls.bimc"));
    bimrust::bimc::write(
        &raw(vec![
            cube("W", "g1", DVec3::new(0.1, 0.2, 0.3)),
            cube("W", "g2", DVec3::new(5.0, 0.0, 0.0)),
        ]),
        &model,
    )
    .unwrap();
    let mut a = App::new(vec![]);
    a.open_path(&model, false);
    wait(&mut a);
    for name in ["one", "two"] {
        a.cam.eye = [0.1, 1.7, 0.3];
        a.save_viewpoint();
        let v = a.viewpoints.last_mut().unwrap();
        v.name = name.into();
        v.selected = vec![ElemId { m: 0, e: 1 }];
    }
    a.shared_dir = Some(text(&d.join("shared")));
    a.shared_sync(true);
    let p = text(&d.join("p.bimr"));
    assert!(a.save_project(&p));
    (a, p)
}

fn open(p: &str) -> App {
    let mut a = App::new(vec![]);
    assert!(a.load_project(p));
    wait(&mut a);
    a
}

fn names(a: &App) -> Vec<&str> {
    let mut v: Vec<&str> = a.viewpoints.iter().map(|v| v.name.as_str()).collect();
    v.sort();
    v
}

#[test]
fn a_new_project_does_not_delete_the_shared_issues() {
    let (_g, d) = folder("reset");
    let (mut a, p) = shared_project(&d);
    a.new_project();
    assert!(a.shared_dir.is_none());
    a.open_path(&text(&d.join("walls.bimc")), false);
    wait(&mut a);
    a.shared_sync(true);
    assert!(a.viewpoints.is_empty());
    let mut b = open(&p);
    b.shared_sync(true);
    assert_eq!(names(&b), ["one", "two"]);
}

#[test]
fn what_changed_while_the_shared_folder_was_away_is_not_lost() {
    let (_g, d) = folder("offline");
    let (_, p) = shared_project(&d);
    // nothing changed: nothing is sent again after the project is opened
    let stamps = || {
        let mut v: Vec<_> = std::fs::read_dir(d.join("shared"))
            .unwrap()
            .flatten()
            .map(|e| std::fs::read_to_string(e.path()).unwrap())
            .collect();
        v.sort();
        v
    };
    let before = stamps();
    let mut mine = open(&p);
    mine.shared_sync(true);
    assert_eq!(stamps(), before, "reopened, not changed");

    // changed and deleted offline, saved
    let away = d.join("away");
    std::fs::rename(d.join("shared"), &away).unwrap();
    std::fs::write(d.join("shared"), "not reachable").unwrap();
    let mut off = open(&p);
    off.viewpoints[0].name = "mine".into();
    off.viewpoints.remove(1);
    off.shared_sync(true);
    assert!(off.save_project(&p));
    std::fs::remove_file(d.join("shared")).unwrap();
    std::fs::rename(&away, d.join("shared")).unwrap();

    // a colleague changes the first one meanwhile
    mine.viewpoints[0].name = "theirs".into();
    mine.shared_sync(true);

    let mut back = open(&p);
    back.shared_sync(true);
    assert_eq!(names(&back), ["mine (my copy)", "theirs"]);
    mine.shared_sync(true);
    assert_eq!(names(&mine), ["mine (my copy)", "theirs"]);

    // the folder was emptied: the issues go back into it
    for f in std::fs::read_dir(d.join("shared")).unwrap().flatten() {
        std::fs::remove_file(f.path()).unwrap();
    }
    assert!(back.save_project(&p));
    let mut again = open(&p);
    again.shared_sync(true);
    assert_eq!(again.viewpoints.len(), 2);
    assert_eq!(stamps().len(), 2);
}

#[test]
fn clashes_of_elements_with_the_same_name_keep_their_own_status() {
    let (_g, _d) = folder("clash");
    let els = (0..3)
        .flat_map(|i| {
            [
                cube("Wall", "", DVec3::new(10.0 * i as f64, 0., 0.)),
                cube("Pipe", "", DVec3::new(10.0 * i as f64 + 0.5, 0.5, 0.5)),
            ]
        })
        .collect();
    let mut a = App::new(vec![]);
    a.models.push(Some(Arc::new(bimrust::build_model(
        raw(els),
        "a.ifc",
        DVec3::ZERO,
    ))));
    let ids = |k: u32| (0..3).map(|i| ElemId { m: 0, e: i * 2 + k }).collect();
    let (walls, pipes): (Vec<ElemId>, Vec<ElemId>) = (ids(0), ids(1));
    let run = |a: &mut App| {
        let found = bimrust::clash::run(
            &a.models,
            &walls,
            &pipes,
            bimrust::clash::ClashType::Hard,
            0.0,
            false,
            &bimrust::clash::Progress::new(),
        );
        assert_eq!(found.len(), 3);
        a.merge_clash(0, found, 0.0);
    };
    run(&mut a);
    for r in &mut a.clash.tests[0].results {
        r.comment = format!("at {}", r.a.e);
        r.status = bimrust::clash::ClashStatus::Approved;
    }
    run(&mut a);
    for r in &a.clash.tests[0].results {
        assert_eq!(r.status, bimrust::clash::ClashStatus::Approved);
        assert_eq!(r.comment, format!("at {}", r.a.e));
    }
}

#[test]
fn a_bimd_is_not_written_without_the_lines_of_a_drawing() {
    let (_g, d) = folder("drawing");
    let dxf = d.join("plan.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nWALLS\n10\n0.0\n20\n0.0\n30\n0.0\n11\n1.0\n21\n0.0\n31\n0.0\n0\nENDSEC\n0\nEOF\n").unwrap();
    let m = bimrust::load_any(&text(&dxf), &|_, _| {}, None).unwrap();
    let mut a = App::new(vec![]);
    a.models.push(Some(Arc::new(bimrust::build_model(
        m,
        &text(&dxf),
        DVec3::ZERO,
    ))));
    let out = text(&d.join("p.bimd"));
    a.publish_bimd(&out).unwrap();
    let before = std::fs::read(&out).unwrap();
    std::fs::remove_file(&dxf).unwrap();
    assert!(a.publish_bimd(&out).unwrap_err().contains("plan.dxf"));
    assert_eq!(
        std::fs::read(&out).unwrap(),
        before,
        "the previous one stays"
    );
}

#[test]
fn a_damaged_project_opens_from_the_copy_kept_by_the_application() {
    let (_g, d) = folder("backup");
    let (mut a, p) = shared_project(&d);
    assert!(a.save_project(&p));
    assert!(!Path::new(&format!("{p}.bak")).exists());
    std::fs::write(&p, "{").unwrap();
    assert_eq!(open(&p).viewpoints.len(), 2);
}

#[test]
fn the_same_cache_written_by_several_windows_is_whole() {
    let (_g, d) = folder("cache");
    let p = text(&d.join("c.bimc"));
    let m = raw(vec![cube("W", "g", DVec3::ZERO)]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..20 {
                    bimrust::bimc::write(&m, &p).unwrap();
                }
            });
        }
    });
    assert_eq!(bimrust::bimc::read(&p).unwrap().elements.len(), 1);
    assert!(std::fs::read_dir(&d)
        .unwrap()
        .flatten()
        .all(|f| !text(&f.path()).ends_with(".tmp")));
}
