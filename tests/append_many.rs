//! Many files appended at once: they wait for their turn, all of them arrive, and the lists for search are complete.
//! Also a .rvt the built-in reader cannot open: Navisworks is not started without asking.
use bimrust::app::App;

fn app(name: &str) -> (App, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("mb_many_{name}_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("local")).unwrap();
    std::env::set_var("APPDATA", &dir);
    std::env::set_var("LOCALAPPDATA", dir.join("local"));
    (App::new(vec![]), dir)
}

/// the largest number of files read at the same time until the queue is empty
fn wait(a: &mut App) -> usize {
    let (t0, mut most) = (std::time::Instant::now(), 0);
    while !a.loads.is_empty() {
        assert!(t0.elapsed().as_secs() < 120, "the queue is stuck");
        most = most.max(a.loads.iter().filter(|j| !j.is_waiting()).count());
        a.poll_jobs();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    most
}

fn write_objs(dir: &std::path::Path, n: usize) -> Vec<String> {
    (0..n)
        .map(|i| {
            let f = dir.join(format!("part{i}.obj"));
            std::fs::write(
                &f,
                format!("o Part{i}\nv {i} 0 0\nv {i} 1 0\nv {i} 0 1\nf 1 2 3\n"),
            )
            .unwrap();
            f.to_string_lossy().to_string()
        })
        .collect()
}

/// one test: the settings folder is an environment variable, shared by the whole process
#[test]
fn many_files_wait_their_turn_and_a_failed_rvt_asks() {
    let (mut a, dir) = app("queue");
    let files = write_objs(&dir, 25);
    for (i, f) in files.iter().enumerate() {
        a.open_path(f, i > 0);
    }
    assert_eq!(a.loads.len(), 25);
    assert!(a.loads.iter().filter(|j| !j.is_waiting()).count() <= 8);
    assert!(
        a.loads.iter().any(|j| j.is_waiting()),
        "25 files do not all start at once"
    );
    assert!(wait(&mut a) <= 8);
    assert_eq!(a.loaded_models().count(), 25);
    // each file is in its own place, in the order they were chosen
    for (i, f) in files.iter().enumerate() {
        assert_eq!(a.models[i].as_ref().unwrap().path, *f);
    }
    assert!(
        !a.cache_types.is_empty(),
        "the lists for search are built after the last file"
    );

    // a damaged file in the middle and a cancelled one that still waits do not stop the rest
    std::fs::write(&files[2], "not a model").unwrap();
    for (i, f) in files.iter().take(8).enumerate() {
        a.open_path(f, i > 0);
    }
    a.loads[7]
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    wait(&mut a);
    assert_eq!(a.loaded_models().count(), 6);

    // Open while others load: the old queue is gone, only the new file arrives
    for f in &files[3..20] {
        a.open_path(f, true);
    }
    a.open_path(&files[0], false);
    assert_eq!(a.loads.len(), 1);
    wait(&mut a);
    assert_eq!(a.loaded_models().count(), 1);

    // a model removed while it waits for its turn does not come back
    for (i, f) in files[3..20].iter().enumerate() {
        a.open_path(f, i > 0);
    }
    a.remove_model(16);
    wait(&mut a);
    assert!(a.models[16].is_none());
    assert_eq!(a.loaded_models().count(), 16);
    a.open_path(&files[0], false);
    wait(&mut a);

    // Revit: the reason is shown; without a Navisworks there is nothing to ask
    let rvt = "tests/fixtures/fmt/empty_2024.rvt";
    a.open_path(rvt, true);
    wait(&mut a);
    assert!(a.rvt_failed.is_empty());
    assert!(a.log.iter().any(|l| l.contains("no building elements")));

    // with a converter: it is not started, the user is asked
    let mark = dir.join("started");
    let exe = dir.join("nwd2bimc.exe");
    std::fs::write(
        &exe,
        format!("#!/bin/sh\ntouch '{}'\nexit 1\n", mark.display()),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    bimrust::formats::set_tools(bimrust::formats::Tools {
        navisworks: exe.to_string_lossy().to_string(),
        navis_year: 0,
    });
    a.open_path(rvt, true);
    wait(&mut a);
    assert_eq!(a.rvt_failed.len(), 1);
    assert!(a.rvt_failed[0].reason.contains("no building elements"));
    assert!(!mark.exists(), "Navisworks was started without asking");
    // the user agrees: now it runs (this one fails), and the question does not come back
    #[cfg(unix)]
    {
        a.convert_failed_rvt(0);
        wait(&mut a);
        assert!(mark.exists());
        assert!(a.rvt_failed.is_empty());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
