//! ManageBIM-Setup.exe - un singur fisier: aplicatia, OpenCascade, exemplele si add-in-urile (Revit, AutoCAD /
//! Plant 3D, Navisworks). Instaleaza pentru utilizatorul curent, FARA drepturi de administrator:
//! despacheteaza pachetul intr-un folder temporar si ruleaza install.ps1 (aceeasi logica ca Install-ManageBIM.cmd).
//!   ManageBIM-Setup.exe                asistent grafic: Bun venit > Componente > Instalare > Finish
//!   ManageBIM-Setup.exe /S             fara intrebari (instalare silentioasa)
//!   ManageBIM-Setup.exe /NoAddins      doar aplicatia
//!   ManageBIM-Setup.exe /TestRoot=dir  totul intr-un folder de test (fara registru) - pentru verificare
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, RichText};
use std::io::{BufRead, Read};

// the same icon as the application exe and the README (tools/util/icon_gen.rs)
include!("../../tools/util/icon_gen.rs");
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// one highlight per line, from this version's CHANGELOG section (see build.rs)
const WHATS_NEW: &str = include_str!(concat!(env!("OUT_DIR"), "/whats_new.txt"));

#[cfg(windows)]
mod win {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    pub const ICON_ERROR: u32 = 0x10;
    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    pub fn msg(text: &str, kind: u32) -> i32 {
        unsafe { MessageBoxW(std::ptr::null_mut(), w(text).as_ptr(), w("ManageBIM Setup").as_ptr(), kind | 0x10000) }
    }
}

fn unpack(dest: &Path) -> Result<usize, String> {
    let b = PAYLOAD;
    if b.len() < 9 || &b[..5] != b"MBPK1" {
        return Err("The installer is empty or damaged (built without a package).".into());
    }
    let n = u32::from_le_bytes(b[5..9].try_into().unwrap()) as usize;
    let mut p = 9;
    let rd = |p: &mut usize, k: usize| -> Result<&[u8], String> {
        let s = b.get(*p..*p + k).ok_or("damaged installer")?;
        *p += k;
        Ok(s)
    };
    for _ in 0..n {
        let nl = u16::from_le_bytes(rd(&mut p, 2)?.try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(rd(&mut p, nl)?).to_string();
        let orig = u64::from_le_bytes(rd(&mut p, 8)?.try_into().unwrap()) as usize;
        let cl = u64::from_le_bytes(rd(&mut p, 8)?.try_into().unwrap()) as usize;
        let comp = rd(&mut p, cl)?;
        if name.contains("..") || name.starts_with('/') {
            return Err(format!("invalid path in package: {name}"));
        }
        let data = miniz_oxide::inflate::decompress_to_vec_with_limit(comp, orig).map_err(|e| format!("{name}: {e:?}"))?;
        let path = dest.join(name.replace('/', "\\"));
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(n)
}

/// Ce instalam.
#[derive(Clone)]
struct Options {
    /// None = toate add-in-urile gasite; Some(lista) = doar acestea (revit / acad / navis); lista goala = niciunul
    addins: Option<Vec<&'static str>>,
    desktop: bool,
    test_root: Option<PathBuf>,
    /// folder ales in asistent (None = cel implicit)
    install_dir: Option<PathBuf>,
}

struct Paths {
    local: PathBuf,
    app_dir: PathBuf,
}

/// Despacheteaza si ruleaza install.ps1; fiecare linie de iesire ajunge la `on_line` (progres in fereastra).
fn install(paths: &Paths, opt: &Options, on_line: &dyn Fn(String)) -> Result<String, String> {
    let tmp = std::env::temp_dir().join(format!("ManageBIM-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let result = (|| -> Result<String, String> {
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        on_line("Unpacking the files…".into());
        let n = unpack(&tmp)?;
        on_line(format!("{n} files unpacked"));
        let script = tmp.join("install.ps1");
        let mut c = std::process::Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script);
        match &opt.addins {
            Some(v) if v.is_empty() => {
                c.arg("-NoAddins");
            }
            Some(v) => {
                c.arg("-Addins").arg(v.join(","));
            }
            None => {}
        }
        if !opt.desktop {
            c.arg("-NoDesktop");
        }
        if let Some(d) = &opt.install_dir {
            c.arg("-InstallDir").arg(d);
        }
        if let Some(t) = &opt.test_root {
            c.arg("-TestRoot").arg(t);
        }
        c.current_dir(&tmp).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // fara fereastra de consola
        }
        let mut child = c.spawn().map_err(|e| format!("PowerShell could not be started: {e}"))?;
        // stderr pe un fir separat (altfel un buffer plin poate bloca procesul)
        let ep = child.stderr.take();
        let et = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(mut e) = ep {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let mut log = String::new();
        if let Some(out) = child.stdout.take() {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                let l = line.trim().to_string();
                if !l.is_empty() {
                    on_line(l.clone());
                }
                log.push_str(&line);
                log.push('\n');
            }
        }
        let status = child.wait().map_err(|e| e.to_string())?;
        let err = et.join().unwrap_or_default();
        let _ = std::fs::create_dir_all(&paths.local);
        let _ = std::fs::write(paths.local.join("ManageBIM-setup.log"), format!("{log}\n{err}"));
        if !status.success() || !paths.app_dir.join("ManageBIM.exe").is_file() {
            let tail: Vec<&str> = err.lines().chain(log.lines()).filter(|l| !l.trim().is_empty()).take(12).collect();
            return Err(tail.join("\n"));
        }
        // avertismentele PowerShell (stderr) apar si ele in rezumat
        for l in err.lines().filter(|l| l.contains("WARNING")) {
            log.push_str(l);
            log.push('\n');
        }
        Ok(log)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

// ------------------------------------------------------------------ ce e instalat pe PC

struct Found {
    revit: Vec<String>,
    acad: Vec<String>,
    navis: Vec<String>,
}

fn find_programs() -> Found {
    let pf = PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into())).join("Autodesk");
    let dirs: Vec<String> = std::fs::read_dir(&pf).map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    let pick = |prefix: &str, strip: &str| {
        // doar folderele cu un an in nume (ex. "AutoCAD 2025", "Navisworks Manage 2025"), nu "AutoCAD Activity Insights"
        let mut v: Vec<String> = dirs.iter().filter(|d| d.starts_with(prefix) && d.split_whitespace().any(|w| w.len() == 4 && w.starts_with("20") && w.chars().all(|c| c.is_ascii_digit()))).map(|d| d.trim_start_matches(strip).trim().to_string()).collect();
        v.sort();
        v
    };
    let revit: Vec<String> = (2023..=2027).map(|y| y.to_string()).filter(|y| dirs.iter().any(|d| d == &format!("Revit {y}"))).collect();
    Found { revit, acad: pick("AutoCAD", "AutoCAD"), navis: pick("Navisworks", "Navisworks") }
}

/// Versiunea deja instalata (din uninstall.ps1: $version = 'x.y.z').
fn installed_version(app_dir: &Path) -> Option<String> {
    if !app_dir.join("ManageBIM.exe").is_file() {
        return None;
    }
    let s = std::fs::read_to_string(app_dir.join("uninstall.ps1")).unwrap_or_default();
    let v = s.lines().find_map(|l| l.trim().strip_prefix("$version = '").and_then(|r| r.split('\'').next()).map(|v| v.to_string()));
    Some(v.unwrap_or_else(|| "an earlier version".into()))
}

// ------------------------------------------------------------------ asistentul grafic

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Welcome,
    Components,
    Installing,
    Finish,
}

#[derive(Default)]
struct Job {
    lines: Vec<String>,
    done: Option<Result<String, String>>,
}

struct Wizard {
    page: Page,
    paths: Arc<Paths>,
    test_root: Option<PathBuf>,
    old: Option<String>,
    found: Found,
    revit: bool,
    acad: bool,
    navis: bool,
    desktop: bool,
    launch: bool,
    /// folderul de instalare (editabil, cu Browse)
    dir: String,
    running_programs: Vec<String>,
    job: Arc<Mutex<Job>>,
    started: bool,
    /// folderul aplicatiei de pornit dupa Finish (None = nu porni)
    pub launch_now: Arc<Mutex<Option<PathBuf>>>,
    /// the ManageBIM icon (blue tile + white cube, the same drawing as the exe icon) for the sidebar
    logo: Option<egui::TextureHandle>,
}

// The look of a technical drawing: graphite neutrals, hairlines, square corners, one accent (the application's blue).
const BG: Color32 = Color32::from_rgb(24, 26, 30);
const PANEL: Color32 = Color32::from_rgb(31, 34, 39);
const SHEET: Color32 = Color32::from_rgb(20, 22, 26);
const LINE: Color32 = Color32::from_rgb(54, 59, 68);
const GRID: Color32 = Color32::from_rgb(31, 35, 42);
const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
const TEXT: Color32 = Color32::from_rgb(224, 228, 234);
const MUTED: Color32 = Color32::from_rgb(140, 148, 160);
const OK: Color32 = Color32::from_rgb(108, 188, 138);
const WARN: Color32 = Color32::from_rgb(218, 172, 82);
const BAD: Color32 = Color32::from_rgb(224, 112, 112);

fn running(names: &[&str]) -> Vec<String> {
    // tasklist (fara consola): programele care trebuie inchise inainte de actualizare
    let mut c = std::process::Command::new("tasklist.exe");
    c.args(["/FO", "CSV", "/NH"]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default();
    names.iter().filter(|n| out.contains(&format!("\"{}\"", n.to_lowercase()))).map(|n| n.trim_end_matches(".exe").to_string()).collect()
}

/// Folderul unei instalari anterioare (Settings > Apps: InstallLocation), daca a fost ales altul.
fn previous_location() -> Option<PathBuf> {
    let mut c = std::process::Command::new("reg.exe");
    c.args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\ManageBIM", "/v", "InstallLocation"]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = String::from_utf8_lossy(&c.output().ok()?.stdout).to_string();
    let line = out.lines().find(|l| l.contains("InstallLocation"))?;
    let v = line.split("REG_SZ").nth(1)?.trim();
    let p = PathBuf::from(v);
    // never offered: a test installation in the temporary folder, which Windows may empty
    let temp = std::env::temp_dir().to_string_lossy().to_lowercase();
    (p.join("ManageBIM.exe").is_file() && !p.to_string_lossy().to_lowercase().starts_with(&temp)).then_some(p)
}

/// Folder in care un utilizator obisnuit (fara administrator) nu poate scrie.
fn needs_admin(p: &Path) -> bool {
    let s = p.to_string_lossy().to_lowercase();
    ["program files", "\\windows\\", "programdata"].iter().any(|k| s.contains(k))
}

/// Buton principal (albastru plin, text alb) / secundar (contur).
fn primary(t: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(t.to_string()).size(14.0).color(Color32::WHITE)).fill(ACCENT).corner_radius(2.0).min_size(egui::vec2(112.0, 32.0))
}
fn secondary(t: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(t.to_string()).size(14.0).color(TEXT)).fill(Color32::TRANSPARENT).stroke(egui::Stroke::new(1.0_f32, LINE)).corner_radius(2.0).min_size(egui::vec2(96.0, 32.0))
}

fn mono(s: f32) -> egui::FontId {
    egui::FontId::monospace(s)
}
fn prop(s: f32) -> egui::FontId {
    egui::FontId::proportional(s)
}

/// The fonts of Windows made for drawings and data: Bahnschrift (DIN) for the text, Consolas for figures.
/// Without them the built-in egui fonts stay.
fn fonts(ctx: &egui::Context) {
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    let mut f = egui::FontDefinitions::default();
    for (file, family) in [("bahnschrift.ttf", egui::FontFamily::Proportional), ("consola.ttf", egui::FontFamily::Monospace)] {
        if let Ok(data) = std::fs::read(dir.join(file)) {
            f.font_data.insert(file.into(), std::sync::Arc::new(egui::FontData::from_owned(data)));
            f.families.entry(family).or_default().insert(0, file.into());
        }
    }
    ctx.set_fonts(f);
}

/// The unpacked size of the package in bytes, read from the file headers of the payload.
fn payload_size() -> u64 {
    let b = PAYLOAD;
    let le = |p: usize, k: usize| b.get(p..p + k).map(|s| s.iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64));
    if b.len() < 9 || &b[..5] != b"MBPK1" {
        return 0;
    }
    let (mut p, mut total) = (9usize, 0u64);
    for _ in 0..le(5, 4).unwrap_or(0) {
        let Some(nl) = le(p, 2) else { break };
        p += 2 + nl as usize;
        let (Some(orig), Some(cl)) = (le(p, 8), le(p + 8, 8)) else { break };
        total += orig;
        p += 16 + cl as usize;
    }
    total
}

/// A table row: the key in the first column, the value after it, a hairline under both.
fn row(ui: &mut egui::Ui, key: &str, value: &str, key_w: f32, key_col: Color32, value_col: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    p.text(egui::pos2(r.left() + 2.0, r.center().y), egui::Align2::LEFT_CENTER, key, prop(13.0), key_col);
    p.text(egui::pos2(r.left() + key_w, r.center().y), egui::Align2::LEFT_CENTER, value, prop(12.5), value_col);
    p.hline(r.x_range(), r.bottom() - 0.5, egui::Stroke::new(1.0_f32, LINE));
}

/// A section heading with the rule of a table header.
fn section(ui: &mut egui::Ui, t: &str) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
    let p = ui.painter();
    p.text(egui::pos2(r.left() + 2.0, r.center().y - 1.0), egui::Align2::LEFT_CENTER, t, mono(11.5), MUTED);
    p.hline(r.x_range(), r.bottom() - 0.5, egui::Stroke::new(1.0_f32, MUTED.gamma_multiply(0.6)));
}

/// The drawing of the welcome page: an isometric frame with grid bubbles and level marks, a duct run, and the one
/// clash between the duct and a beam. Drawn here, so it is sharp at every scale and never shows an old version.
fn drawing(ui: &mut egui::Ui, height: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    p.rect(r, 2.0, SHEET, egui::Stroke::new(1.0_f32, LINE), egui::StrokeKind::Middle);
    let mut x = r.left() + 16.0;
    while x < r.right() {
        p.vline(x, r.y_range(), egui::Stroke::new(1.0_f32, GRID));
        x += 16.0;
    }
    let mut y = r.top() + 16.0;
    while y < r.bottom() {
        p.hline(r.x_range(), y, egui::Stroke::new(1.0_f32, GRID));
        y += 16.0;
    }
    // 4 x 3 columns, 3 storeys; grid units -> isometric screen points
    let (nx, ny, nz) = (3, 2, 3);
    let (bx, by, h) = (egui::vec2(58.0, 12.0), egui::vec2(46.0, -20.0), 29.0);
    let origin = egui::pos2(r.center().x - (bx.x * nx as f32 + by.x * ny as f32) / 2.0, r.bottom() - 66.0);
    let at = |i: f32, j: f32, k: f32| origin + bx * i + by * j - egui::vec2(0.0, h * k);
    let thin = egui::Stroke::new(1.0_f32, TEXT.gamma_multiply(0.45));
    let edge = egui::Stroke::new(1.5_f32, TEXT.gamma_multiply(0.8));
    for k in 0..=nz {
        let k = k as f32;
        for j in 0..=ny {
            let s = if j == 0 && k > 0.0 { edge } else { thin };
            p.line_segment([at(0.0, j as f32, k), at(nx as f32, j as f32, k)], s);
        }
        for i in 0..=nx {
            let s = if i == nx && k > 0.0 { edge } else { thin };
            p.line_segment([at(i as f32, 0.0, k), at(i as f32, ny as f32, k)], s);
        }
    }
    for i in 0..=nx {
        for j in 0..=ny {
            p.line_segment([at(i as f32, j as f32, 0.0), at(i as f32, j as f32, nz as f32)], if j == 0 || i == nx { edge } else { thin });
        }
    }
    // grid axes with their bubbles
    let bubble = |c: egui::Pos2, t: &str| {
        p.circle(c, 9.0, SHEET, egui::Stroke::new(1.0_f32, MUTED));
        p.text(c, egui::Align2::CENTER_CENTER, t, mono(10.5), TEXT);
    };
    for (i, t) in ["A", "B", "C", "D"].iter().enumerate() {
        let a = at(i as f32, 0.0, 0.0);
        let b = a - by * 0.5;
        p.extend(egui::Shape::dashed_line(&[a, b], egui::Stroke::new(1.0_f32, MUTED), 4.0, 3.0));
        bubble(b - by.normalized() * 9.0, t);
    }
    for (j, t) in ["1", "2", "3"].iter().enumerate() {
        let a = at(nx as f32, j as f32, 0.0);
        let b = a + bx * 0.45;
        p.extend(egui::Shape::dashed_line(&[a, b], egui::Stroke::new(1.0_f32, MUTED), 4.0, 3.0));
        bubble(b + bx.normalized() * 9.0, t);
    }
    // level marks
    for (k, t) in ["+0.00", "+3.30", "+6.60", "+9.90"].iter().enumerate() {
        let a = at(0.0, 0.0, k as f32);
        let b = a - egui::vec2(46.0, 0.0);
        p.line_segment([a, b], egui::Stroke::new(1.0_f32, MUTED.gamma_multiply(0.7)));
        p.text(b - egui::vec2(6.0, 0.0), egui::Align2::RIGHT_CENTER, *t, mono(11.0), MUTED);
    }
    // the duct run under the second floor, and where it meets the beam
    let duct = egui::Stroke::new(3.0_f32, ACCENT);
    let z = 1.8;
    p.line_segment([at(0.0, 1.0, z), at(2.0, 1.0, z)], duct);
    p.line_segment([at(2.0, 1.0, z), at(2.0, 0.0, z)], duct);
    p.line_segment([at(2.0, 0.0, z), at(3.0, 0.0, z)], duct);
    let c = at(2.0, 0.0, z);
    let red = egui::Stroke::new(1.5_f32, BAD);
    p.circle_stroke(c, 9.0, red);
    p.line_segment([c - egui::vec2(14.0, 0.0), c + egui::vec2(14.0, 0.0)], red);
    p.line_segment([c - egui::vec2(0.0, 14.0), c + egui::vec2(0.0, 14.0)], red);
    let l = egui::pos2(r.right() - 110.0, r.top() + 26.0);
    p.line_segment([c + egui::vec2(7.0, -7.0), l + egui::vec2(-6.0, 0.0)], egui::Stroke::new(1.0_f32, BAD));
    p.text(l, egui::Align2::LEFT_CENTER, "CLASH 01", mono(11.5), BAD);
    p.text(l + egui::vec2(0.0, 14.0), egui::Align2::LEFT_CENTER, "duct / beam", mono(10.5), MUTED);
    p.text(r.right_bottom() + egui::vec2(-10.0, -10.0), egui::Align2::RIGHT_CENTER, "FIG. 1  Structure + services", mono(10.5), MUTED);
}

impl Wizard {
    fn new(paths: Paths, test_root: Option<PathBuf>, no_addins: bool) -> Wizard {
        // actualizare: acelasi folder ca instalarea anterioara (si cand a fost ales altul decat cel implicit)
        let prev = if test_root.is_none() { previous_location() } else { None };
        let app_dir = prev.unwrap_or_else(|| paths.app_dir.clone());
        let old = installed_version(&app_dir);
        let found = find_programs();
        let (revit, acad, navis) = (!no_addins && !found.revit.is_empty(), !no_addins && !found.acad.is_empty(), !no_addins && !found.navis.is_empty());
        Wizard {
            page: Page::Welcome,
            dir: app_dir.display().to_string(),
            paths: Arc::new(Paths { app_dir, local: paths.local }),
            test_root,
            old,
            found,
            revit,
            acad,
            navis,
            desktop: true,
            launch: true,
            running_programs: Vec::new(),
            job: Arc::new(Mutex::new(Job::default())),
            started: false,
            launch_now: Arc::new(Mutex::new(None)),
            logo: None,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.started {
            return;
        }
        self.started = true;
        let mut list = Vec::new();
        if self.revit {
            list.push("revit");
        }
        if self.acad {
            list.push("acad");
        }
        if self.navis {
            list.push("navis");
        }
        // folderul ales in asistent
        let dir = PathBuf::from(self.dir.trim());
        let custom = dir != self.paths.app_dir || self.paths.app_dir != self.paths.local.join("Programs").join("ManageBIM");
        self.paths = Arc::new(Paths { app_dir: dir.clone(), local: self.paths.local.clone() });
        let opt = Options { addins: Some(list), desktop: self.desktop, test_root: self.test_root.clone(), install_dir: custom.then_some(dir) };
        let (job, paths, ctx) = (self.job.clone(), self.paths.clone(), ctx.clone());
        std::thread::spawn(move || {
            let j2 = job.clone();
            let c2 = ctx.clone();
            let r = install(&paths, &opt, &move |l| {
                j2.lock().unwrap().lines.push(l);
                c2.request_repaint();
            });
            job.lock().unwrap().done = Some(r);
            ctx.request_repaint();
        });
    }

    /// Sidebar: the logo, the four steps and the title block of a drawing.
    fn steps(&mut self, ui: &mut egui::Ui) {
        ui.add_space(20.0);
        // the current ManageBIM icon, drawn by tools/icon_gen.rs (high resolution, shown at 30 px)
        let logo = self.logo.get_or_insert_with(|| {
            let n = 128usize;
            let img = egui::ColorImage::from_rgba_unmultiplied([n, n], &icon_rgba(n as u32));
            ui.ctx().load_texture("managebim-logo", img, egui::TextureOptions::LINEAR)
        });
        let logo = egui::load::SizedTexture::new(logo.id(), egui::vec2(30.0, 30.0));
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(logo));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("ManageBIM").size(18.0).color(TEXT));
                ui.label(RichText::new("Setup").size(11.5).color(MUTED));
            });
        });
        ui.add_space(26.0);
        let steps = [(Page::Welcome, "Overview"), (Page::Components, "Options"), (Page::Installing, "Installation"), (Page::Finish, "Finish")];
        for (i, (page, name)) in steps.iter().enumerate() {
            let cur = *page == self.page;
            let done = (*page as u8) < (self.page as u8);
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
            let p = ui.painter();
            if cur {
                p.rect_filled(r, 0.0, ACCENT.gamma_multiply(0.14));
                p.rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(2.0, r.height())), 0.0, ACCENT);
            }
            p.text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, format!("{:02}", i + 1), mono(11.5), if cur { ACCENT } else { MUTED });
            p.text(egui::pos2(r.left() + 40.0, r.center().y), egui::Align2::LEFT_CENTER, *name, prop(14.0), if cur || done { TEXT } else { MUTED });
            if done {
                p.text(egui::pos2(r.right() - 6.0, r.center().y), egui::Align2::RIGHT_CENTER, "OK", mono(10.5), OK);
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(8.0);
            // the title block
            let cells = [("PRODUCT", "ManageBIM"), ("VERSION", VERSION), ("PLATFORM", "Windows x64"), ("SCOPE", "Current user"), ("LICENCE", "MIT")];
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0 * cells.len() as f32), egui::Sense::hover());
            let p = ui.painter();
            let s = egui::Stroke::new(1.0_f32, LINE);
            p.rect_stroke(r, 0.0, s, egui::StrokeKind::Middle);
            p.vline(r.left() + 66.0, r.y_range(), s);
            for (i, (k, v)) in cells.iter().enumerate() {
                let y = r.top() + 20.0 * i as f32;
                if i > 0 {
                    p.hline(r.x_range(), y, s);
                }
                p.text(egui::pos2(r.left() + 6.0, y + 10.0), egui::Align2::LEFT_CENTER, *k, mono(10.0), MUTED);
                p.text(egui::pos2(r.left() + 72.0, y + 10.0), egui::Align2::LEFT_CENTER, *v, mono(10.5), TEXT);
            }
        });
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let title = |ui: &mut egui::Ui, t: &str, sub: &str| {
            ui.add_space(10.0);
            ui.label(RichText::new(t).size(22.0).color(TEXT));
            if !sub.is_empty() {
                ui.label(RichText::new(sub).size(12.5).color(MUTED));
            }
            ui.add_space(10.0);
        };
        match self.page {
            Page::Welcome => {
                let (t, sub) = match &self.old {
                    Some(v) if v == VERSION => ("Repair ManageBIM".to_string(), format!("ManageBIM {v} is already installed and will be reinstalled. Settings, projects and models are kept.")),
                    Some(v) => ("Upgrade ManageBIM".to_string(), format!("ManageBIM {v} is installed and will be upgraded to {VERSION}. Settings, projects and models are kept.")),
                    None => ("Install ManageBIM".to_string(), format!("Federated BIM review, coordination and clash detection. Installs for {} without administrator rights.", std::env::var("USERNAME").unwrap_or_else(|_| "you".into()))),
                };
                title(ui, &t, &sub);
                drawing(ui, 210.0);
                ui.add_space(8.0);
                section(ui, "CAPABILITIES");
                for (k, v) in [
                    ("Formats", "IFC, Revit, Navisworks, DWG, STEP, point clouds"),
                    ("Coordination", "Hard and clearance clash tests, voids, BCF issues"),
                    ("Documentation", "2D views, PDF / DWG sheets, reports, meeting minutes"),
                    ("Open BIM", "IFC4 with MVD, bSDD, IDS, COBie"),
                    ("Presentation", "Path-traced render, PBR materials, 4D TimeLiner"),
                ] {
                    row(ui, k, v, 112.0, TEXT, MUTED);
                }
                // this version's highlights, taken from CHANGELOG.md when the installer is built
                let notes: Vec<&str> = WHATS_NEW.lines().filter(|l| !l.trim().is_empty()).collect();
                if !notes.is_empty() {
                    ui.add_space(8.0);
                    section(ui, &format!("CHANGES IN {VERSION}"));
                    for n in notes {
                        ui.add(egui::Label::new(RichText::new(n).size(12.0).color(MUTED)).truncate());
                    }
                }
            }
            Page::Components => {
                title(ui, "Installation options", "Destination folder and the add-ins for the programs found on this PC.");
                section(ui, "DESTINATION");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(ui.available_width() - 196.0).font(mono(12.0)).margin(egui::Margin::symmetric(8, 8)));
                    if ui.add(secondary("Browse…")).clicked() {
                        let start = PathBuf::from(self.dir.trim());
                        let mut d = rfd::FileDialog::new().set_title("Choose the ManageBIM installation folder");
                        if let Some(parent) = start.parent().filter(|p| p.is_dir()) {
                            d = d.set_directory(parent);
                        }
                        if let Some(p) = d.pick_folder() {
                            // un subfolder ManageBIM, ca sa nu se amestece cu alte fisiere
                            let p = if p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ManageBIM")) { p } else { p.join("ManageBIM") };
                            self.dir = p.display().to_string();
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("Default").color(MUTED)).frame(false)).on_hover_text("Your user folder, no administrator rights").clicked() {
                        self.dir = self.paths.local.join("Programs").join("ManageBIM").display().to_string();
                    }
                });
                let dir = PathBuf::from(self.dir.trim());
                let mb = payload_size() / 1_000_000;
                if needs_admin(&dir) {
                    ui.label(RichText::new("This folder needs administrator rights: choose a folder in your user profile or on a data drive.").size(12.0).color(WARN));
                } else if self.test_root.is_none() && dir != self.paths.local.join("Programs").join("ManageBIM") {
                    ui.label(RichText::new(format!("Custom folder, upgrades will install here too. Required space: {mb} MB.")).size(12.0).color(MUTED));
                } else {
                    ui.label(RichText::new(format!("No administrator rights needed. Required space: {mb} MB.")).size(12.0).color(MUTED));
                }
                ui.add_space(14.0);
                section(ui, "COMPONENTS");
                let comp = |ui: &mut egui::Ui, on: &mut bool, enabled: bool, name: &str, desc: &str, state: &str, state_col: Color32| {
                    let top = ui.cursor().top();
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_enabled(enabled, egui::Checkbox::without_text(on));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            ui.label(RichText::new(name).size(13.5).color(if enabled || *on { TEXT } else { MUTED }));
                            ui.label(RichText::new(desc).size(11.5).color(MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(state).font(mono(11.0)).color(state_col));
                        });
                    });
                    ui.add_space(4.0);
                    let r = ui.max_rect();
                    ui.painter().hline(r.x_range(), ui.cursor().top().max(top), egui::Stroke::new(1.0_f32, LINE));
                };
                comp(ui, &mut true, false, "ManageBIM application", "Viewer, clash detection, 2D drawings, render, PBR materials, OpenCascade", "required", MUTED);
                comp(ui, &mut self.desktop, true, "Desktop shortcut", "The Start menu entry is always created", "optional", MUTED);
                let state = |found: &[String]| if found.is_empty() { ("not found".to_string(), MUTED) } else { (format!("found {}", found.join(", ")), OK) };
                let (rf, af, nf) = (self.found.revit.clone(), self.found.acad.clone(), self.found.navis.clone());
                if rf.is_empty() {
                    self.revit = false;
                }
                if af.is_empty() {
                    self.acad = false;
                }
                if nf.is_empty() {
                    self.navis = false;
                }
                let (s, c) = state(&rf);
                comp(ui, &mut self.revit, !rf.is_empty(), "Revit add-in", "Export, Send to ManageBIM, issues", &s, c);
                let (s, c) = state(&af);
                comp(ui, &mut self.acad, !af.is_empty(), "AutoCAD / Plant 3D add-in", "Send to ManageBIM with Plant 3D properties", &s, c);
                let (s, c) = state(&nf);
                comp(ui, &mut self.navis, !nf.is_empty(), "Navisworks add-in", "Export, Send to ManageBIM, issues", &s, c);
                if !self.running_programs.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!("Close these programs before installing: {}", self.running_programs.join(", "))).color(WARN));
                }
            }
            Page::Installing => {
                title(ui, if self.old.is_some() { "Upgrading ManageBIM" } else { "Installing ManageBIM" }, &format!("Into {}", self.dir.trim()));
                self.start(ctx);
                let j = self.job.lock().unwrap();
                // ~14 linii de progres la o instalare completa
                let frac = ((j.lines.len() as f32) / 14.0).min(0.97);
                ui.horizontal(|ui| {
                    ui.add(egui::ProgressBar::new(frac).desired_width(ui.available_width() - 48.0).desired_height(6.0).fill(ACCENT).corner_radius(0.0));
                    ui.label(RichText::new(format!("{:>3.0}%", frac * 100.0)).font(mono(12.0)).color(TEXT));
                });
                ui.add_space(4.0);
                if let Some(last) = j.lines.last() {
                    ui.label(RichText::new(last.trim_start_matches("[OK]").trim()).size(13.0).color(TEXT));
                }
                ui.add_space(8.0);
                section(ui, "LOG");
                egui::ScrollArea::vertical().max_height(320.0).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                    for (i, l) in j.lines.iter().enumerate() {
                        let (t, c) = if let Some(r) = l.strip_prefix("[OK]") { (r.trim(), TEXT) } else if l.contains("WARNING") { (l.as_str(), WARN) } else { (l.as_str(), MUTED) };
                        ui.add(egui::Label::new(RichText::new(format!("{:02}  {t}", i + 1)).font(mono(11.5)).color(c)).truncate());
                    }
                });
                let finished = j.done.is_some();
                drop(j);
                if finished {
                    self.page = Page::Finish;
                }
            }
            Page::Finish => {
                let j = self.job.lock().unwrap();
                match &j.done {
                    Some(Ok(log)) => {
                        title(ui, if self.old.is_some() { "ManageBIM has been upgraded" } else { "ManageBIM is installed" }, &format!("Version {VERSION} in {}", self.dir.trim()));
                        section(ui, "RESULT");
                        for l in log.lines().filter(|l| l.contains("[OK]")) {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("OK").font(mono(11.0)).color(OK));
                                let t = l.trim().trim_start_matches("[OK]").trim();
                                ui.add(egui::Label::new(RichText::new(t).size(12.5).color(TEXT)).truncate()).on_hover_text(t);
                            });
                        }
                        for w in log.lines().filter(|l| l.contains("WARNING")) {
                            ui.label(RichText::new(w.trim()).color(WARN).size(12.0));
                        }
                        ui.add_space(12.0);
                        section(ui, "FIRST STEPS");
                        row(ui, "Help › Demo", "Open a sample federated project", 180.0, TEXT, MUTED);
                        row(ui, "Ctrl+K", "Search any command or element", 180.0, TEXT, MUTED);
                        row(ui, "Render › Materials", "Auto by IFC type, photoreal materials in one click", 180.0, TEXT, MUTED);
                        drop(j);
                        ui.add_space(12.0);
                        ui.checkbox(&mut self.launch, RichText::new("Start ManageBIM now").size(13.5));
                    }
                    Some(Err(e)) => {
                        title(ui, "The installation failed", "Nothing was changed in your existing installation.");
                        section(ui, "ERROR");
                        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                            ui.label(RichText::new(e).color(BAD).font(mono(11.5)));
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Details: {}", self.paths.local.join("ManageBIM-setup.log").display())).size(12.0).color(MUTED));
                    }
                    None => {}
                }
            }
        }
    }
}

impl eframe::App for Wizard {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        // verificare automata (MB_SETUP_AUTO=welcome|components|install): sare la pagina ceruta, fara clicuri
        if let Ok(a) = std::env::var("MB_SETUP_AUTO") {
            if self.page == Page::Welcome && (a == "components" || a == "install") {
                self.page = Page::Components;
            }
            if self.page == Page::Components && a == "install" {
                self.page = Page::Installing;
            }
        }
        egui::Panel::bottom("buttons")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(18, 12)))
            .show(ui, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    match self.page {
                        Page::Welcome => {
                            if ui.add(primary("Next")).clicked() {
                                self.running_programs = running(&["ManageBIM.exe", "Revit.exe", "acad.exe", "Roamer.exe"]);
                                self.page = Page::Components;
                            }
                            if ui.add(secondary("Cancel")).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        Page::Components => {
                            let label = if self.old.is_some() { "Upgrade" } else { "Install" };
                            let dir = PathBuf::from(self.dir.trim());
                            let blocked = self.running_programs.iter().any(|p| p.eq_ignore_ascii_case("ManageBIM")) || self.dir.trim().is_empty() || needs_admin(&dir);
                            if ui.add_enabled(!blocked, primary(label)).clicked() {
                                self.page = Page::Installing;
                            }
                            if ui.add(secondary("Back")).clicked() {
                                self.page = Page::Welcome;
                            }
                            if ui.add(secondary("Cancel")).clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                if ui.add(secondary("Check again")).on_hover_text("Check again which programs are still open").clicked() {
                                    self.running_programs = running(&["ManageBIM.exe", "Revit.exe", "acad.exe", "Roamer.exe"]);
                                }
                            });
                        }
                        Page::Installing => {
                            ui.add_enabled(false, secondary("Please wait…"));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.spinner();
                            });
                        }
                        Page::Finish => {
                            if ui.add(primary("Finish")).clicked() {
                                let ok = matches!(self.job.lock().unwrap().done, Some(Ok(_)));
                                *self.launch_now.lock().unwrap() = (ok && self.launch).then(|| PathBuf::from(self.dir.trim()));
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                });
            });
        egui::Panel::left("steps").exact_size(196.0).resizable(false).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| self.steps(ui));
        egui::CentralPanel::default_margins().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24, 6))).show(ui, |ui| {
            let c = ui.ctx().clone();
            egui::ScrollArea::vertical().show(ui, |ui| self.page_ui(ui, &c));
        });
        // un clic pe X in timpul instalarii nu opreste instalarea la jumatate
        if ctx.input(|i| i.viewport().close_requested()) && self.page == Page::Installing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }
}

fn icon() -> egui::IconData {
    let n = 128u32;
    egui::IconData { rgba: icon_rgba(n), width: n, height: n }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).map(|a| a.to_lowercase()).collect();
    let silent = args.iter().any(|a| a == "/s" || a == "--silent" || a == "-s");
    let no_addins = args.iter().any(|a| a.trim_start_matches(['/', '-']) == "noaddins");
    let test_root: Option<PathBuf> = std::env::args().skip(1).find_map(|a| {
        let l = a.to_lowercase();
        l.starts_with("/testroot=").then(|| PathBuf::from(&a["/testroot=".len()..]))
    });
    let local = match &test_root {
        Some(t) => t.join("LocalAppData"),
        None => std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default(),
    };
    let paths = Paths { app_dir: local.join("Programs").join("ManageBIM"), local };

    if silent {
        let opt = Options { addins: if no_addins { Some(Vec::new()) } else { None }, desktop: true, test_root, install_dir: None };
        if install(&paths, &opt, &|_| {}).is_err() {
            std::process::exit(1);
        }
        return;
    }

    let app_dir = paths.app_dir.clone();
    let wiz = Wizard::new(paths, test_root, no_addins);
    let launch = wiz.launch_now.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("ManageBIM {VERSION} Setup"))
            .with_inner_size([860.0, 620.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    let r = eframe::run_native(
        "ManageBIM Setup",
        options,
        Box::new(|cc| {
            fonts(&cc.egui_ctx);
            let mut v = egui::Visuals::dark();
            v.panel_fill = BG;
            v.window_fill = PANEL;
            v.extreme_bg_color = SHEET;
            v.override_text_color = Some(TEXT);
            v.selection.bg_fill = ACCENT.gamma_multiply(0.5);
            for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
                w.corner_radius = egui::CornerRadius::same(2);
            }
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(52, 58, 68);
            v.widgets.inactive.bg_fill = Color32::from_rgb(52, 58, 68);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(66, 73, 86);
            cc.egui_ctx.set_visuals(v);
            Ok(Box::new(wiz))
        }),
    );
    if let Err(e) = r {
        // fara OpenGL (ex. sesiune remote veche): instalare directa, cu mesaj la final
        #[cfg(windows)]
        win::msg(&format!("The setup window could not be opened ({e}).\nManageBIM will be installed with the default options."), 0x40);
        let opt = Options { addins: if no_addins { Some(Vec::new()) } else { None }, desktop: true, test_root: None, install_dir: None };
        let p = Paths { app_dir: app_dir.clone(), local: app_dir.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_default() };
        if let Err(e) = install(&p, &opt, &|_| {}) {
            #[cfg(windows)]
            win::msg(&format!("The installation failed:\n\n{e}"), win::ICON_ERROR);
            std::process::exit(1);
        }
        return;
    }
    // folderul ales in asistent (poate fi altul decat cel implicit)
    let dir = launch.lock().unwrap().clone();
    if let Some(dir) = dir {
        let _ = std::process::Command::new(dir.join("ManageBIM.exe")).current_dir(&dir).spawn();
    }
}
