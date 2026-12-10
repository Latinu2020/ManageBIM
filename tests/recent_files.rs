//! The Recent list: the same file reached with `/` (command line) or `\` (dialog) is one entry.
use bimrust::theme::Settings;

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_same_file_with_slash_or_backslash_is_one_recent_entry() {
    // the settings are saved on every change: keep this test away from the real profile
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("mb_recent_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_var("APPDATA", &dir);
    std::env::set_var("XDG_CONFIG_HOME", &dir);

    let mut s = Settings::default();
    s.add_recent("C:/Users/x/Point Cloud/scan.laz");
    s.add_recent("C:\\Users\\x\\Point Cloud\\scan.laz");
    s.add_recent("c:\\users\\x\\point cloud\\SCAN.LAZ");
    assert_eq!(s.recent.len(), 1, "{:?}", s.recent);
    // the newest spelling is kept, at the top
    assert_eq!(s.recent[0], "c:\\users\\x\\point cloud\\SCAN.LAZ");

    s.add_recent("C:/models/a.ifc");
    s.add_recent("C:/Users/x/Point Cloud/scan.laz");
    assert_eq!(s.recent.len(), 2);
    assert!(
        s.recent[0].ends_with("scan.laz"),
        "reopened file moves to the top"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two windows: a save in one keeps what the other changed (each writes only its own changes).
#[test]
fn a_save_keeps_the_settings_changed_in_another_window() {
    let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("mb_two_win_{}", std::process::id()));
    std::env::set_var("APPDATA", &dir);
    let f = dir.join("ManageBIM").join("settings.json");
    bimrust::theme::Settings::default().save();
    let mut s = bimrust::theme::Settings::load();
    // the other window changes the font size
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    v["font_size"] = 21.0.into();
    std::fs::write(&f, v.to_string()).unwrap();
    s.add_recent("C:/x.ifc");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!(v["font_size"], 21.0);
    assert_eq!(v["recent"][0], "C:/x.ifc");
    // what this window changes is written
    s.font_size = 18.0;
    s.save();
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
    assert_eq!(v["font_size"], 18.0);
    let _ = std::fs::remove_dir_all(&dir);
}
