//! Update check: the latest release published on GitHub (Latinu2020/ManageBIM).
//! The HTTPS request is made with `curl` (included in Windows 10 / 11) on a separate thread; nothing
//! about the user is sent - only the public release page is read.
//! The installer is started only after its SHA-256 matches the checksum published with the release (asset
//! ManageBIM-Setup-<v>.exe.sha256, plain or `sha256sum` format). A release without a valid checksum is not
//! installed automatically: the user is sent to the release page instead.
use serde::Deserialize;
use std::sync::mpsc::{channel, Receiver};
use std::fs::File;
use std::io::Read;

pub const REPO: &str = "Latinu2020/ManageBIM";

#[derive(Clone, Debug, Default)]
pub struct UpdateInfo {
    /// the new version (without "v")
    pub version: String,
    /// the release page (release notes)
    pub page: String,
    /// the Windows installer (ManageBIM-Setup-<v>.exe), if any
    pub setup_url: String,
    pub setup_name: String,
    /// the published checksum of the installer (ManageBIM-Setup-<v>.exe.sha256); empty = none published
    pub sha256_url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Release {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

/// "0.27.32" < "0.28.0": numeric comparison by components; for the same numbers a release candidate
/// ("0.29.0-rc3") is older than the release ("0.29.0"), so rc users are offered the stable version.
pub fn newer(remote: &str, local: &str) -> bool {
    let pre = |s: &str| s.trim().trim_start_matches('v').contains('-');
    let parse = |s: &str| -> Vec<u64> {
        s.trim().trim_start_matches('v').split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
    };
    let (a, b) = (parse(remote), parse(local));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    // same numbers: only a release replaces a release candidate
    pre(local) && !pre(remote)
}

/// The GitHub API response -> the update information, if it is newer than `local`.
pub fn parse_latest(json: &str, local: &str) -> Result<Option<UpdateInfo>, String> {
    let r: Release = serde_json::from_str(json).map_err(|e| format!("GitHub answer not understood: {e}"))?;
    if r.draft || r.prerelease || r.tag_name.is_empty() || !newer(&r.tag_name, local) {
        return Ok(None);
    }
    let setup = r.assets.iter().find(|a| a.name.to_ascii_lowercase().starts_with("managebim-setup") && a.name.to_ascii_lowercase().ends_with(".exe"));
    // the checksum of that installer (ManageBIM-Setup-<v>.exe.sha256); it is downloaded with the installer
    let sha256 = setup.and_then(|s| r.assets.iter().find(|a| a.name.eq_ignore_ascii_case(&format!("{}.sha256", s.name))));
    Ok(Some(UpdateInfo {
        version: r.tag_name.trim_start_matches('v').to_string(),
        page: r.html_url,
        setup_url: setup.map(|a| https_only(&a.browser_download_url)).unwrap_or_default(),
        setup_name: setup.map(|a| a.name.clone()).unwrap_or_default(),
        sha256_url: sha256.map(|a| https_only(&a.browser_download_url)).unwrap_or_default(),
    }))
}

/// An address from the release data is used only when it is https (an empty one means: not available).
fn https_only(url: &str) -> String {
    if url.starts_with("https://") { url.to_string() } else { String::new() }
}

/// The file name of the installer, from the release data: only the last part, never a folder (`..\x.exe`, `C:\x.exe`).
fn safe_setup_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or("");
    if last.is_empty() || last == ".." || last.contains(':') { "ManageBIM-Setup.exe".to_string() } else { last.to_string() }
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    // shared runner (crate::net); keep the updater's own message for a failed request
    crate::net::curl(args).map_err(|e| if e.contains("curl is not available") { e } else { "GitHub did not answer - check the internet connection.".into() })
}

/// The SHA-256 in a checksum file: the first 64-hex-digit word, as written by `sha256sum` ("<hash>  <file>"),
/// PowerShell `Get-FileHash` (upper case) or a bare hash. None when there is no valid hash in it.
pub fn parse_sha256(text: &str) -> Option<String> {
    let t = text.trim_start_matches('\u{feff}').split_whitespace().next()?;
    (t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_ascii_lowercase())
}

/// Ok when the file's SHA-256 is `expected` (lower or upper case).
pub fn verify_sha256(path: &std::path::Path, expected: &str) -> Result<(), String> {
    let actual = sha256_file(path).map_err(|e| format!("Failed to verify the installer checksum: {e}"))?;
    if actual.eq_ignore_ascii_case(expected.trim()) {
        Ok(())
    } else {
        Err(format!("Installer checksum mismatch: expected {expected}, got {actual}. The file may be damaged or tampered with, so it was not started."))
    }
}

/// Computes SHA-256 of a file.
fn sha256_file(path: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = File::open(path).map_err(|e| format!("Cannot open file for hashing: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];
    loop {
        let n = file.read(&mut buffer).map_err(|e| format!("Read error while hashing: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub type CheckResult = Result<Option<UpdateInfo>, String>;

/// Checks on a separate thread; the result comes on the channel.
pub fn spawn_check() -> Receiver<CheckResult> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let r = curl(&["-s", "-S", "-f", "-L", "-m", "15", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: ManageBIM", &url])
            .and_then(|b| parse_latest(&String::from_utf8_lossy(&b), env!("CARGO_PKG_VERSION")));
        let _ = tx.send(r);
    });
    rx
}

/// Downloads the installer to Downloads, verifies its SHA-256, and starts it (the installer upgrades, keeping the folder and the settings).
pub fn spawn_download_and_run(info: UpdateInfo) -> Receiver<Result<std::path::PathBuf, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let r = (|| -> Result<std::path::PathBuf, String> {
            if info.setup_url.is_empty() {
                return Err("This release has no Windows installer - open the release page instead.".into());
            }
            // the checksum first: without one the installer is not even downloaded (never run unverified)
            if info.sha256_url.is_empty() {
                return Err("This release has no published checksum for its installer, so it is not installed automatically - download it from the release page.".into());
            }
            let sums = curl(&["-s", "-S", "-f", "-L", "-m", "30", "-H", "User-Agent: ManageBIM", &info.sha256_url])?;
            let expected = parse_sha256(&String::from_utf8_lossy(&sums)).ok_or("The checksum published with this release is not valid - download the installer from the release page.")?;
            let dir = std::env::var_os("USERPROFILE").map(|h| std::path::PathBuf::from(h).join("Downloads")).filter(|d| d.is_dir()).unwrap_or_else(std::env::temp_dir);
            let dest = dir.join(safe_setup_name(&info.setup_name));
            let d = dest.to_string_lossy().to_string();
            curl(&["-s", "-S", "-f", "-L", "-m", "900", "-o", &d, &info.setup_url])?;
            if let Err(e) = verify_sha256(&dest, &expected) {
                let _ = std::fs::remove_file(&dest);
                return Err(e);
            }
            std::process::Command::new(&dest).spawn().map_err(|e| format!("The installer was downloaded to {d} but could not be started: {e}"))?;
            Ok(dest)
        })();
        let _ = tx.send(r);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_order() {
        assert!(newer("v0.28.0", "0.27.32"));
        assert!(newer("0.27.33", "0.27.32"));
        assert!(!newer("v0.27.32", "0.27.32"));
        assert!(!newer("0.27.9", "0.27.32"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(!newer("0.28.0-rc1", "0.28.0"));
        // a release candidate is older than its release
        assert!(newer("v0.29.0", "0.29.0-rc3"));
        assert!(!newer("v0.29.0-rc3", "0.29.0-rc3"));
    }

    #[test]
    fn parses_release_and_finds_the_setup() {
        let j = r#"{"tag_name":"v9.0.0","html_url":"https://github.com/Latinu2020/ManageBIM/releases/tag/v9.0.0","draft":false,"prerelease":false,
            "assets":[{"name":"ManageBIM-9.0.0-x86_64.AppImage","browser_download_url":"https://x/a"},{"name":"ManageBIM-Setup-9.0.0.exe","browser_download_url":"https://x/setup.exe"}]}"#;
        let u = parse_latest(j, "0.28.0").unwrap().expect("newer");
        assert_eq!(u.version, "9.0.0");
        assert_eq!(u.setup_url, "https://x/setup.exe");
        assert!(parse_latest(j, "9.0.0").unwrap().is_none());
    }

    #[test]
    fn parses_release_with_sha256_asset() {
        let j = r#"{"tag_name":"v9.0.0","html_url":"https://github.com/Latinu2020/ManageBIM/releases/tag/v9.0.0","draft":false,"prerelease":false,
            "assets":[{"name":"ManageBIM-Setup-9.0.0.exe","browser_download_url":"https://x/setup.exe"},{"name":"ManageBIM-Setup-9.0.0.exe.sha256","browser_download_url":"https://x/setup.sha256"}]}"#;
        let u = parse_latest(j, "0.28.0").unwrap().expect("newer");
        assert_eq!(u.version, "9.0.0");
        assert_eq!(u.setup_url, "https://x/setup.exe");
        assert_eq!(u.sha256_url, "https://x/setup.sha256");
    }

    /// the checksum belongs to THIS installer: another file's .sha256 (or none) is not taken
    #[test]
    fn the_checksum_must_be_the_installers_own() {
        let j = r#"{"tag_name":"v9.0.0","html_url":"h","draft":false,"prerelease":false,
            "assets":[{"name":"ManageBIM-Setup-9.0.0.exe","browser_download_url":"https://x/setup.exe"},{"name":"ManageBIM-9.0.0-windows-x64-portable.zip.sha256","browser_download_url":"https://x/zip.sha256"}]}"#;
        assert_eq!(parse_latest(j, "0.28.0").unwrap().unwrap().sha256_url, "");
    }

    #[test]
    fn checksum_files_in_every_common_format() {
        let h = "a".repeat(64);
        assert_eq!(parse_sha256(&h), Some(h.clone()));
        assert_eq!(parse_sha256(&format!("{h}  ManageBIM-Setup-9.0.0.exe\n")), Some(h.clone()), "sha256sum format");
        assert_eq!(parse_sha256(&format!("\u{feff}{}\r\n", h.to_uppercase())), Some(h.clone()), "PowerShell, with BOM");
        assert_eq!(parse_sha256(""), None);
        assert_eq!(parse_sha256("not a hash"), None);
        assert_eq!(parse_sha256(&"g".repeat(64)), None);
        assert_eq!(parse_sha256(&"a".repeat(63)), None);
    }

    #[test]
    fn the_installer_runs_only_when_its_checksum_matches() {
        let p = std::env::temp_dir().join(format!("mb_update_{}.bin", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        // sha256("abc")
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(verify_sha256(&p, good).is_ok());
        assert!(verify_sha256(&p, &good.to_uppercase()).is_ok());
        let e = verify_sha256(&p, &"0".repeat(64)).unwrap_err();
        assert!(e.contains("mismatch"));
        let _ = std::fs::remove_file(&p);
    }

    /// the release data is not trusted: the installer name stays in the folder, only https addresses are used
    #[test]
    fn the_release_data_cannot_leave_the_folder_or_leave_https() {
        for bad in ["..\\..\\evil.exe", "../evil.exe", "C:\\Windows\\evil.exe", "\\\\server\\share\\evil.exe", "", ".."] {
            let n = safe_setup_name(bad);
            assert!(!n.contains(['/', '\\', ':']) && n != ".." && !n.is_empty(), "{bad:?} -> {n:?}");
        }
        assert_eq!(safe_setup_name("ManageBIM-Setup-9.0.0.exe"), "ManageBIM-Setup-9.0.0.exe");
        assert_eq!(safe_setup_name("..\\evil.exe"), "evil.exe");
        // addresses: only https
        assert_eq!(https_only("https://x/a.exe"), "https://x/a.exe");
        for bad in ["http://x/a.exe", "file:///C:/a.exe", "-o C:\\a.exe", "ftp://x/a"] {
            assert_eq!(https_only(bad), "", "{bad}");
        }
        let j = r#"{"tag_name":"v9.0.0","html_url":"https://x","draft":false,"prerelease":false,"assets":[{"name":"ManageBIM-Setup-9.0.0.exe","browser_download_url":"http://x/setup.exe"},{"name":"ManageBIM-Setup-9.0.0.exe.sha256","browser_download_url":"file:///etc/passwd"}]}"#;
        let u = parse_latest(j, "0.28.0").unwrap().unwrap();
        assert_eq!((u.setup_url.as_str(), u.sha256_url.as_str()), ("", ""));
    }

    /// no checksum published: refused before anything is downloaded or started
    #[test]
    fn a_release_without_a_checksum_is_not_installed() {
        let info = UpdateInfo { version: "9.0.0".into(), setup_url: "https://x/setup.exe".into(), ..Default::default() };
        let r = spawn_download_and_run(info).recv().unwrap();
        assert!(r.unwrap_err().contains("no published checksum"));
    }
}
