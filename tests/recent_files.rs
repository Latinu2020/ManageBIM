//! The Recent list: the same file reached with `/` (command line) or `\` (dialog) is one entry.
use bimrust::theme::Settings;

#[test]
fn the_same_file_with_slash_or_backslash_is_one_recent_entry() {
    // the settings are saved on every change: keep this test away from the real profile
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
