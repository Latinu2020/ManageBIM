//! Impacheteaza folderul pachetului (MB_PACKAGE_DIR: install.ps1 + ManageBIM\...) intr-un singur blob
//! comprimat (deflate) inclus in ManageBIM-Setup.exe, si pune iconita programului pe exe.
//! Format: "MBPK1", u32 numar fisiere, apoi per fisier: u16 lungime nume, nume UTF-8 (cale relativa cu '/'),
//! u64 marime originala, u64 marime comprimata, datele.
use std::path::{Path, PathBuf};

include!("../../tools/util/icon_gen.rs");

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).expect("package dir").flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, base, out);
        } else {
            let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
            out.push((rel, p));
        }
    }
}

/// The highlights of `version` from the changelog: the **bold** lead of each bullet in its
/// "## <version>" section (or the bullet's first sentence), at most `n`.
fn whats_new(log: &str, version: &str, n: usize) -> Vec<String> {
    let head = format!("## {version}");
    let mut out = Vec::new();
    let mut inside = false;
    for line in log.lines() {
        if line.starts_with("## ") {
            if inside {
                break;
            }
            inside = line == head || line.starts_with(&format!("{head} "));
            continue;
        }
        let Some(item) = line.strip_prefix("- ").filter(|_| inside) else { continue };
        // "**Web viewer**: ..." names only the part of the application: a title that short says nothing by itself
        if item.strip_prefix("**").and_then(|r| r.split_once("**")).is_some_and(|(b, rest)| rest.starts_with(':') && b.split_whitespace().count() < 3) {
            continue;
        }
        let text = match item.strip_prefix("**").and_then(|r| r.split_once("**")) {
            Some((bold, _)) => bold.trim_end_matches([':', ' ']).to_string(),
            None => item.split(". ").next().unwrap_or(item).to_string(),
        };
        let text = text.replace('`', "");
        if !text.is_empty() {
            out.push(text);
        }
        if out.len() == n {
            break;
        }
    }
    out
}

fn main() {
    println!("cargo:rerun-if-env-changed=MB_PACKAGE_DIR");
    println!("cargo:rerun-if-changed=build.rs");
    let pkg = PathBuf::from(std::env::var("MB_PACKAGE_DIR").unwrap_or_else(|_| "../../target/setup-package".into()));
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let mut files = Vec::new();
    if pkg.join("install.ps1").is_file() {
        walk(&pkg, &pkg, &mut files);
        println!("cargo:rerun-if-changed={}", pkg.display());
        for (_, p) in &files {
            println!("cargo:rerun-if-changed={}", p.display());
        }
    } else {
        println!("cargo:warning=MB_PACKAGE_DIR ({}) has no install.ps1 - building an empty installer (run tools\\make-setup.ps1)", pkg.display());
    }
    // the files are compressed in parallel (one thread per core) and written in their order: the same payload as
    // before, several times faster. Images and archives are already compressed: level 1 (deflate gains nothing there)
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<(u64, Vec<u8>)>>> = files.iter().map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((rel, p)) = files.get(i) else { break };
                let data = std::fs::read(p).unwrap();
                let ext = rel.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                let level = if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "zip" | "gz" | "7z" | "mp4" | "webp" | "ktx2") { 1 } else { 9 };
                let comp = miniz_oxide::deflate::compress_to_vec(&data, level);
                *results[i].lock().unwrap() = Some((data.len() as u64, comp));
            });
        }
    });
    let mut blob = b"MBPK1".to_vec();
    blob.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for ((rel, _), r) in files.iter().zip(results) {
        let (len, comp) = r.into_inner().unwrap().expect("compressed");
        blob.extend_from_slice(&(rel.len() as u16).to_le_bytes());
        blob.extend_from_slice(rel.as_bytes());
        blob.extend_from_slice(&len.to_le_bytes());
        blob.extend_from_slice(&(comp.len() as u64).to_le_bytes());
        blob.extend_from_slice(&comp);
    }
    std::fs::write(out.join("payload.bin"), blob).unwrap();
    // "What's new" on the welcome page: the bold titles of this version's CHANGELOG section,
    // so the installer can never show the notes of an older release
    println!("cargo:rerun-if-changed=../../CHANGELOG.md");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let log = std::fs::read_to_string("../../CHANGELOG.md").unwrap_or_default();
    let notes = whats_new(&log, &version, 4);
    std::fs::write(out.join("whats_new.txt"), notes.join("\n")).unwrap();
    // iconita + informatiile de versiune afisate de Windows (Properties > Details), din Cargo.toml
    let v = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let num = v.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    let ver = format!(
        r#"
1 VERSIONINFO
FILEVERSION {num}
PRODUCTVERSION {num}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "ManageBIM Setup"
      VALUE "ProductName", "ManageBIM"
      VALUE "FileVersion", "{v}"
      VALUE "ProductVersion", "{v}"
      VALUE "OriginalFilename", "ManageBIM-Setup.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let ver = ver.as_str();
    match compile_icon_res(&out, ver) {
        Some(res) => println!("cargo:rustc-link-arg-bins={}", res.display()),
        None => println!("cargo:warning=rc.exe not found - setup built without an icon"),
    }
}
