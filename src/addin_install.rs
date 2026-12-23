//! Installing / uninstalling the ManageBIM add-ins for the current user, without
//! administrator rights. The add-in files are embedded in the installer binary
//! at compile time (build.rs reads them from `installers\payload`); here they are only copied into
//! the Revit / AutoCAD / Navisworks versions found on the computer.
//!
//! The logic is separate from the binaries (`src/bin/addin/*.rs`) so it can be tested without
//! the registry and without real installs: all paths come in as parameters.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Revit,
    Acad,
    Navisworks,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Revit => "Revit",
            Kind::Acad => "AutoCAD",
            Kind::Navisworks => "Navisworks",
        }
    }
}

/// An install operation: which add-in, with which files, where and in which direction.
pub struct Job<'a> {
    pub kind: Kind,
    /// the files in the package: relative name with '/' (e.g. "2025/ManageBIM.NwExporter.dll")
    pub files: &'a [(&'a str, &'a [u8])],
    /// %APPDATA% (or the test folder)
    pub appdata: &'a Path,
    /// %ProgramFiles% (or the test folder)
    pub program_files: &'a Path,
    pub uninstall: bool,
}

/// Runs the install and returns the report lines (the same form as before:
/// "Revit 2024: installed" / "AutoCAD: removed").
pub fn run(job: &Job) -> Vec<String> {
    let mut out = Vec::new();
    match job.kind {
        Kind::Revit => revit(job, &mut out),
        Kind::Acad => acad(job, &mut out),
        Kind::Navisworks => navisworks(job, &mut out),
    }
    out
}

/// What the command line of an installer asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Uninstall,
    List,
}

/// No argument = install (double click). An argument that is not known changes nothing on the computer.
pub fn action(args: &[String]) -> Result<Action, String> {
    let mut out = Action::Install;
    for a in args {
        out = match a.to_ascii_lowercase().as_str() {
            "--install" | "/install" => Action::Install,
            "--uninstall" | "/uninstall" => Action::Uninstall,
            "--list" | "/list" => Action::List,
            _ => return Err(format!("unknown argument: {a}")),
        };
    }
    Ok(out)
}

/// An Autodesk program on this computer and whether it has the ManageBIM add-in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    pub program: String,
    pub installed: bool,
}

/// The programs found for one add-in; writes nothing.
pub fn found(kind: Kind, appdata: &Path, program_files: &Path) -> Vec<Found> {
    let autodesk = appdata.join("Autodesk");
    match kind {
        Kind::Revit => autodesk_years(program_files, "Revit ")
            .into_iter()
            .map(|y| Found {
                kind,
                program: format!("Revit {y}"),
                installed: autodesk.join("Revit").join("Addins").join(y.to_string()).join("ManageBIM.addin").is_file(),
            })
            .collect(),
        Kind::Acad => {
            let installed = autodesk.join("ApplicationPlugins").join("ManageBIM.bundle").join("PackageContents.xml").is_file();
            autodesk_years(program_files, "AutoCAD ").into_iter().map(|y| Found { kind, program: format!("AutoCAD {y}"), installed }).collect()
        }
        Kind::Navisworks => navisworks_installed(program_files)
            .into_iter()
            .map(|(edition, y)| {
                let installed = [autodesk.join(format!("Navisworks {edition} {y}")), appdata.join(format!("Autodesk Navisworks {edition} {y}"))]
                    .iter()
                    .any(|r| r.join("Plugins").join("ManageBIM.NwExporter").join("ManageBIM.NwExporter.dll").is_file());
                Found { kind, program: format!("Navisworks {edition} {y}"), installed }
            })
            .collect(),
    }
}

/// The report of `--list`; writes nothing.
pub fn list(job: &Job) -> Vec<String> {
    let all = found(job.kind, job.appdata, job.program_files);
    if all.is_empty() {
        return vec![format!("{}: no installed version found", job.kind.label())];
    }
    all.iter().map(|f| format!("{}: {}", f.program, if f.installed { "add-in installed" } else { "add-in not installed" })).collect()
}

/// All the programs on this computer that can have the add-in (for the Add-ins window).
pub fn on_this_computer() -> Vec<Found> {
    let Some(appdata) = std::env::var_os("APPDATA").map(PathBuf::from) else { return Vec::new() };
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    [Kind::Revit, Kind::Acad, Kind::Navisworks].into_iter().flat_map(|k| found(k, &appdata, &pf)).collect()
}

/// Runs the add-in installer that comes with the application (`AddIns\ManageBIM-<program>-AddIn.exe`), on the user's click.
/// Ok = its report. An installer that is not in this package or a program without a DLL is an error.
pub fn install_from_app(kind: Kind) -> Result<String, String> {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("AddIns").join(format!("ManageBIM-{}-AddIn.exe", kind.label()))))
        .filter(|p| p.is_file())
        .ok_or_else(|| crate::i18n::tr("The add-in installer is not in this package. Run ManageBIM-Setup again.").to_string())?;
    let mut c = std::process::Command::new(exe);
    c.arg("--install");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let o = c.output().map_err(|e| e.to_string())?;
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).trim().to_string();
    if o.status.success() && text.lines().any(|l| l.ends_with(": installed")) {
        Ok(text)
    } else {
        Err(text)
    }
}

// ------------------------------------------------------------------ utilities

/// the file in the package (the name is relative, with '/' as separator)
fn payload<'a>(files: &'a [(&str, &[u8])], name: &str) -> Option<&'a [u8]> {
    files.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, b)| *b)
}

fn write(path: &Path, data: &[u8]) -> bool {
    if let Some(dir) = path.parent() {
        if std::fs::create_dir_all(dir).is_err() {
            return false;
        }
    }
    std::fs::write(path, data).is_ok()
}

fn remove(path: &Path) -> bool {
    if path.is_dir() {
        std::fs::remove_dir_all(path).is_ok()
    } else if path.is_file() {
        std::fs::remove_file(path).is_ok()
    } else {
        false
    }
}

/// The `<prefix><year>` subfolders of %ProgramFiles%\Autodesk (e.g. "Revit 2024").
fn autodesk_years(program_files: &Path, prefix: &str) -> Vec<u32> {
    let root = program_files.join("Autodesk");
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<u32> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let rest = name.strip_prefix(prefix)?;
            rest.trim().parse().ok()
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

// ------------------------------------------------------------------ Revit

fn revit(job: &Job, out: &mut Vec<String>) {
    let addins = job.appdata.join("Autodesk").join("Revit").join("Addins");
    let installed = autodesk_years(job.program_files, "Revit ");
    let years: Vec<u32> = if job.uninstall { (2023..=2027).collect() } else { installed.clone() };
    if !job.uninstall && installed.is_empty() {
        out.push("Revit: no installed version found".into());
        return;
    }
    for y in years {
        let dir = addins.join(y.to_string());
        let target = dir.join("ManageBIM");
        if job.uninstall {
            let a = remove(&target);
            let b = remove(&dir.join("ManageBIM.addin"));
            if a || b {
                out.push(format!("Revit {y}: removed"));
            }
            continue;
        }
        // Revit 2026 and newer use the API / DLL for 2026
        let dll_year = y.min(2026);
        let Some(dll) = payload(job.files, &format!("ManageBIM.RevitExporter.{dll_year}.dll")) else {
            out.push(format!("Revit {y}: no DLL for {dll_year} in this package"));
            continue;
        };
        let Some(addin) = payload(job.files, "ManageBIM.addin") else {
            out.push(format!("Revit {y}: ManageBIM.addin missing from this package"));
            continue;
        };
        // an upgrade starts from an empty folder: nothing of an older version stays behind
        remove(&target);
        remove(&dir.join("ManageBIM.addin"));
        let mut ok = write(&target.join("ManageBIM.RevitExporter.dll"), dll);
        ok &= write(&dir.join("ManageBIM.addin"), addin);
        for png in ["managebim16.png", "managebim32.png"] {
            if let Some(b) = payload(job.files, png) {
                ok &= write(&target.join(png), b);
            }
        }
        if ok {
            out.push(format!("Revit {y}: installed"));
        } else {
            out.push(format!("Revit {y}: could not write to {}", dir.display()));
        }
    }
}

// ------------------------------------------------------------------ AutoCAD / Plant 3D

fn acad(job: &Job, out: &mut Vec<String>) {
    let bundle = job.appdata.join("Autodesk").join("ApplicationPlugins").join("ManageBIM.bundle");
    if job.uninstall {
        let _ = acad_trust(&bundle, job, false);
        if remove(&bundle) {
            out.push("AutoCAD: removed".into());
        }
        return;
    }
    // We do not leave a half-made bundle: without at least one DLL AutoCAD has nothing to load.
    let has_dll = ["ManageBIM.AcadExporter.R24.dll", "ManageBIM.AcadExporter.R25.dll"]
        .iter()
        .any(|d| payload(job.files, d).is_some());
    if !has_dll {
        out.push("AutoCAD: no add-in DLL in this package".into());
        return;
    }
    // an upgrade starts from an empty bundle: nothing of an older version stays behind
    remove(&bundle);
    let mut xml_ok = false;
    if let Some(xml) = payload(job.files, "PackageContents.xml") {
        xml_ok = write(&bundle.join("PackageContents.xml"), xml);
    }
    // PackageContents.xml loads ./Contents/R24/ManageBIM.AcadExporter.dll (and R25)
    let mut dll_ok = false;
    for (r, dll) in [("R24", "ManageBIM.AcadExporter.R24.dll"), ("R25", "ManageBIM.AcadExporter.R25.dll")] {
        if let Some(b) = payload(job.files, dll) {
            dll_ok |= write(&bundle.join("Contents").join(r).join("ManageBIM.AcadExporter.dll"), b);
        }
    }
    // Reporting success when only the XML was written left AutoCAD with no loadable add-in.
    if xml_ok && dll_ok {
        out.push("AutoCAD: installed".into());
        // no "Unsigned Executable File - Always Load" dialog on every start: the folder becomes trusted
        if let Some(n) = acad_trust(&bundle, job, true) {
            if n > 0 {
                out.push(format!("AutoCAD: add-in folder trusted in {n} profile(s)"));
            }
        }
    } else {
        out.push("AutoCAD: no add-in DLL in this package".into());
    }
}

/// Adds (or removes) the bundle folder to TRUSTEDPATHS in each AutoCAD profile of the user
/// (HKCU\Software\Autodesk\AutoCAD\R*\ACAD-*\Profiles\*\Variables). Only for the real %APPDATA% (not in tests).
/// AutoCAD must be closed: on exit it rewrites its profile.
fn acad_trust(bundle: &Path, job: &Job, add: bool) -> Option<usize> {
    let real = std::env::var_os("APPDATA").map(PathBuf::from)?;
    // install.ps1 -TestRoot redirects APPDATA into a test folder: the real AutoCAD profiles are not touched
    if real != job.appdata || std::env::var_os("MANAGEBIM_ADDIN_TEST").is_some() {
        return None;
    }
    if !cfg!(windows) {
        return None;
    }
    let entry = format!("{}\\...", bundle.display());
    let q = std::process::Command::new("reg").args(["query", "HKCU\\Software\\Autodesk\\AutoCAD", "/s", "/f", "Variables", "/k"]).output().ok()?;
    let keys: Vec<String> = String::from_utf8_lossy(&q.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| l.starts_with("HKEY_CURRENT_USER") && l.contains("\\Profiles\\") && l.ends_with("\\Variables"))
        .collect();
    let mut n = 0;
    for k in keys {
        let cur = std::process::Command::new("reg").args(["query", &k, "/v", "TRUSTEDPATHS"]).output().ok();
        let value = cur
            .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find(|l| l.contains("TRUSTEDPATHS")).and_then(|l| l.split("REG_SZ").nth(1)).map(|v| v.trim().to_string()))
            .unwrap_or_default();
        let mut parts: Vec<String> = value.split(';').filter(|p| !p.trim().is_empty()).map(|p| p.trim().to_string()).collect();
        let has = parts.iter().any(|p| p.eq_ignore_ascii_case(&entry));
        if add == has {
            continue;
        }
        if add {
            parts.push(entry.clone());
        } else {
            parts.retain(|p| !p.eq_ignore_ascii_case(&entry));
        }
        let ok = std::process::Command::new("reg").args(["add", &k, "/v", "TRUSTEDPATHS", "/t", "REG_SZ", "/d", &parts.join(";"), "/f"]).output().map(|o| o.status.success()).unwrap_or(false);
        if ok {
            n += 1;
        }
    }
    Some(n)
}

// ------------------------------------------------------------------ Navisworks

/// (edition, year) for each installed "Navisworks <Manage|Simulate> <year>".
fn navisworks_installed(program_files: &Path) -> Vec<(String, u32)> {
    let root = program_files.join("Autodesk");
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<(String, u32)> = rd
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let rest = name.strip_prefix("Navisworks ")?;
            let (edition, year) = rest.rsplit_once(' ')?;
            Some((edition.to_string(), year.trim().parse().ok()?))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    out.dedup();
    out
}

/// All Navisworks add-in folders in %APPDATA% (for uninstall).
fn navisworks_roots(appdata: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(appdata.join("Autodesk")) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("Navisworks ") && e.path().is_dir() {
                out.push(e.path());
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir(appdata) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("Autodesk Navisworks ") && e.path().is_dir() {
                out.push(e.path());
            }
        }
    }
    out
}

fn navisworks(job: &Job, out: &mut Vec<String>) {
    if job.uninstall {
        let mut any = false;
        for root in navisworks_roots(job.appdata) {
            any |= remove(&root.join("Plugins").join("ManageBIM.NwExporter"));
        }
        if any {
            out.push("Navisworks: removed".into());
        }
        return;
    }
    let installed = navisworks_installed(job.program_files);
    if installed.is_empty() {
        out.push("Navisworks: no installed version found".into());
        return;
    }
    // an upgrade starts clean: older copies (in either the new or the old folder layout) go first
    for root in navisworks_roots(job.appdata) {
        remove(&root.join("Plugins").join("ManageBIM.NwExporter"));
    }
    for (edition, year) in installed {
        let Some(dll) = payload(job.files, &format!("{year}/ManageBIM.NwExporter.dll")) else {
            out.push(format!("Navisworks {edition} {year}: no DLL for {year} in this package"));
            continue;
        };
        // 2024+ writes to "Autodesk\Navisworks ..."; older versions to "Autodesk Navisworks ..."
        let new = job.appdata.join("Autodesk").join(format!("Navisworks {edition} {year}"));
        let old = job.appdata.join(format!("Autodesk Navisworks {edition} {year}"));
        let base = if year >= 2024 || new.is_dir() { new } else { old };
        let dir = base.join("Plugins").join("ManageBIM.NwExporter");
        let mut ok = write(&dir.join("ManageBIM.NwExporter.dll"), dll);
        // the ManageBIM ribbon tab: en-US/ManageBIM.xaml + the icons, the same for every year
        for (name, data) in job.files.iter().filter(|(n, _)| n.starts_with("common/")) {
            ok &= write(&dir.join(&name["common/".len()..]), data);
        }
        if ok {
            out.push(format!("Navisworks {edition} {year}: installed"));
        } else {
            out.push(format!("Navisworks {edition} {year}: could not write to {}", dir.display()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_arguments_do_something() {
        let a = |v: &[&str]| action(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&[]), Ok(Action::Install));
        assert_eq!(a(&["--install"]), Ok(Action::Install));
        assert_eq!(a(&["/uninstall"]), Ok(Action::Uninstall));
        assert_eq!(a(&["--list"]), Ok(Action::List));
        assert!(a(&["--help"]).is_err());
    }

    #[test]
    fn list_writes_nothing() {
        let root = tmp("list");
        let (appdata, pf) = (root.join("appdata"), root.join("pf"));
        std::fs::create_dir_all(&appdata).unwrap();
        std::fs::create_dir_all(pf.join("Autodesk").join("Navisworks Manage 2025")).unwrap();
        std::fs::create_dir_all(pf.join("Autodesk").join("Revit 2025")).unwrap();
        let files: &[(&str, &[u8])] = &[("2025/ManageBIM.NwExporter.dll", b"x")];
        let job = |kind| Job { kind, files, appdata: &appdata, program_files: &pf, uninstall: false };
        assert_eq!(list(&job(Kind::Navisworks)), ["Navisworks Manage 2025: add-in not installed"]);
        assert_eq!(list(&job(Kind::Revit)), ["Revit 2025: add-in not installed"]);
        assert_eq!(list(&job(Kind::Acad)), ["AutoCAD: no installed version found"]);
        assert_eq!(std::fs::read_dir(&appdata).unwrap().count(), 0, "nothing was written");
        run(&job(Kind::Navisworks));
        assert_eq!(list(&job(Kind::Navisworks)), ["Navisworks Manage 2025: add-in installed"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("managebim_addin_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const REVIT: &[(&str, &[u8])] = &[
        ("ManageBIM.addin", b"<RevitAddIns/>"),
        ("managebim16.png", b"png16"),
        ("managebim32.png", b"png32"),
        ("ManageBIM.RevitExporter.2024.dll", b"dll2024"),
        ("ManageBIM.RevitExporter.2026.dll", b"dll2026"),
    ];

    #[test]
    fn revit_installs_only_in_installed_versions_and_reuses_2026_for_2027() {
        let root = tmp("revit");
        let appdata = root.join("appdata");
        let pf = root.join("pf");
        std::fs::create_dir_all(pf.join("Autodesk/Revit 2024")).unwrap();
        std::fs::create_dir_all(pf.join("Autodesk/Revit 2027")).unwrap();
        let msgs = run(&Job { kind: Kind::Revit, files: REVIT, appdata: &appdata, program_files: &pf, uninstall: false });
        assert_eq!(msgs, vec!["Revit 2024: installed", "Revit 2027: installed"]);
        let d24 = appdata.join("Autodesk/Revit/Addins/2024");
        assert_eq!(std::fs::read(d24.join("ManageBIM/ManageBIM.RevitExporter.dll")).unwrap(), b"dll2024");
        assert!(d24.join("ManageBIM.addin").is_file());
        assert!(d24.join("ManageBIM/managebim16.png").is_file());
        // 2027 uses the 2026 DLL
        let d27 = appdata.join("Autodesk/Revit/Addins/2027");
        assert_eq!(std::fs::read(d27.join("ManageBIM/ManageBIM.RevitExporter.dll")).unwrap(), b"dll2026");
        // uninstall: everything goes, in all versions
        let msgs = run(&Job { kind: Kind::Revit, files: REVIT, appdata: &appdata, program_files: &pf, uninstall: true });
        assert!(msgs.contains(&"Revit 2024: removed".to_string()));
        assert!(!d24.join("ManageBIM").exists() && !d24.join("ManageBIM.addin").exists());
        assert!(!d27.join("ManageBIM").exists() && !d27.join("ManageBIM.addin").exists());
    }

    #[test]
    fn revit_without_versions_says_so() {
        let root = tmp("revit_none");
        let pf = root.join("pf");
        std::fs::create_dir_all(&pf).unwrap();
        let msgs = run(&Job { kind: Kind::Revit, files: REVIT, appdata: &root.join("a"), program_files: &pf, uninstall: false });
        assert_eq!(msgs, vec!["Revit: no installed version found"]);
    }

    #[test]
    fn acad_writes_the_paths_from_package_contents() {
        let root = tmp("acad");
        let files: &[(&str, &[u8])] = &[
            ("PackageContents.xml", b"<ApplicationPackage/>"),
            ("ManageBIM.AcadExporter.R24.dll", b"r24"),
            ("ManageBIM.AcadExporter.R25.dll", b"r25"),
        ];
        let msgs = run(&Job { kind: Kind::Acad, files, appdata: &root, program_files: &root, uninstall: false });
        assert_eq!(msgs, vec!["AutoCAD: installed"]);
        let b = root.join("Autodesk/ApplicationPlugins/ManageBIM.bundle");
        assert!(b.join("PackageContents.xml").is_file());
        assert_eq!(std::fs::read(b.join("Contents/R24/ManageBIM.AcadExporter.dll")).unwrap(), b"r24");
        assert_eq!(std::fs::read(b.join("Contents/R25/ManageBIM.AcadExporter.dll")).unwrap(), b"r25");
        assert_eq!(run(&Job { kind: Kind::Acad, files, appdata: &root, program_files: &root, uninstall: true }), vec!["AutoCAD: removed"]);
        assert!(!b.exists());
    }

    #[test]
    fn navisworks_uses_the_legacy_folder_for_old_versions() {
        let root = tmp("navis");
        let pf = root.join("pf");
        std::fs::create_dir_all(pf.join("Autodesk/Navisworks Manage 2023")).unwrap();
        std::fs::create_dir_all(pf.join("Autodesk/Navisworks Simulate 2025")).unwrap();
        let files: &[(&str, &[u8])] = &[
            ("2023/ManageBIM.NwExporter.dll", b"n23"),
            ("2025/ManageBIM.NwExporter.dll", b"n25"),
            ("common/en-US/ManageBIM.xaml", b"<RibbonControl/>"),
            ("common/mb_send_32.png", b"png"),
        ];
        let msgs = run(&Job { kind: Kind::Navisworks, files, appdata: &root, program_files: &pf, uninstall: false });
        // the ribbon layout and the icons go next to every DLL
        for v in ["Autodesk Navisworks Manage 2023", "Autodesk/Navisworks Simulate 2025"] {
            let d = root.join(v).join("Plugins/ManageBIM.NwExporter");
            assert_eq!(std::fs::read(d.join("en-US/ManageBIM.xaml")).unwrap(), b"<RibbonControl/>");
            assert!(d.join("mb_send_32.png").is_file());
        }
        assert_eq!(msgs, vec!["Navisworks Manage 2023: installed", "Navisworks Simulate 2025: installed"]);
        // 2023 -> the old folder, without "Autodesk\"
        assert_eq!(
            std::fs::read(root.join("Autodesk Navisworks Manage 2023/Plugins/ManageBIM.NwExporter/ManageBIM.NwExporter.dll")).unwrap(),
            b"n23"
        );
        // 2025 -> the new folder
        assert_eq!(
            std::fs::read(root.join("Autodesk/Navisworks Simulate 2025/Plugins/ManageBIM.NwExporter/ManageBIM.NwExporter.dll")).unwrap(),
            b"n25"
        );
        assert_eq!(run(&Job { kind: Kind::Navisworks, files, appdata: &root, program_files: &pf, uninstall: true }), vec!["Navisworks: removed"]);
        assert!(!root.join("Autodesk Navisworks Manage 2023/Plugins/ManageBIM.NwExporter").exists());
    }

    #[test]
    fn upgrade_leaves_nothing_of_the_old_version() {
        let root = tmp("upgrade");
        let pf = root.join("pf");
        std::fs::create_dir_all(pf.join("Autodesk/Revit 2024")).unwrap();
        std::fs::create_dir_all(pf.join("Autodesk/Navisworks Manage 2025")).unwrap();
        // files an older version left behind
        let stale = [
            root.join("Autodesk/Revit/Addins/2024/ManageBIM/Old.Helper.dll"),
            root.join("Autodesk/ApplicationPlugins/ManageBIM.bundle/Contents/R23/ManageBIM.AcadExporter.dll"),
            root.join("Autodesk/Navisworks Manage 2025/Plugins/ManageBIM.NwExporter/Old.dll"),
            root.join("Autodesk Navisworks Manage 2025/Plugins/ManageBIM.NwExporter/ManageBIM.NwExporter.dll"),
        ];
        for f in &stale {
            assert!(write(f, b"old"));
        }
        let acad: &[(&str, &[u8])] = &[("PackageContents.xml", b"<ApplicationPackage/>"), ("ManageBIM.AcadExporter.R25.dll", b"r25")];
        let navis: &[(&str, &[u8])] = &[("2025/ManageBIM.NwExporter.dll", b"n25")];
        run(&Job { kind: Kind::Revit, files: REVIT, appdata: &root, program_files: &pf, uninstall: false });
        run(&Job { kind: Kind::Acad, files: acad, appdata: &root, program_files: &pf, uninstall: false });
        run(&Job { kind: Kind::Navisworks, files: navis, appdata: &root, program_files: &pf, uninstall: false });
        for f in &stale {
            assert!(!f.exists(), "left behind: {}", f.display());
        }
        assert!(root.join("Autodesk/Revit/Addins/2024/ManageBIM/ManageBIM.RevitExporter.dll").is_file());
        assert!(root.join("Autodesk/ApplicationPlugins/ManageBIM.bundle/Contents/R25/ManageBIM.AcadExporter.dll").is_file());
        assert!(root.join("Autodesk/Navisworks Manage 2025/Plugins/ManageBIM.NwExporter/ManageBIM.NwExporter.dll").is_file());
    }

    #[test]
    fn missing_payload_is_reported_not_written() {
        let root = tmp("empty");
        let pf = root.join("pf");
        std::fs::create_dir_all(pf.join("Autodesk/Revit 2024")).unwrap();
        let msgs = run(&Job { kind: Kind::Revit, files: &[], appdata: &root, program_files: &pf, uninstall: false });
        assert_eq!(msgs, vec!["Revit 2024: no DLL for 2024 in this package"]);
        // AutoCAD: only PackageContents.xml, no DLL -> the bundle is not created
        let files: &[(&str, &[u8])] = &[("PackageContents.xml", b"<ApplicationPackage/>")];
        let msgs = run(&Job { kind: Kind::Acad, files, appdata: &root, program_files: &pf, uninstall: false });
        assert_eq!(msgs, vec!["AutoCAD: no add-in DLL in this package"]);
        assert!(!root.join("Autodesk/ApplicationPlugins/ManageBIM.bundle").exists());
    }
}
