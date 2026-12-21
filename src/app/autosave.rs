//! Section of `impl App` (see the parent file for the rest).
use super::*;

impl App {
    /// Every 3 minutes, if the project changed: a copy in Autosave (the user's .bimr file stays untouched).
    pub fn autosave_tick(&mut self) {
        if self.loaded_models().next().is_none() || self.still_loading() {
            return;
        }
        let due = self.autosave.last.is_none_or(|t| t.elapsed().as_secs() >= 180);
        if !due {
            return;
        }
        self.autosave.last = Some(Instant::now());
        let Ok(json) = serde_json::to_string(&self.project_file()) else { return };
        let sig = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            json.hash(&mut h);
            h.finish() | 1
        };
        if sig == self.autosave.sig {
            return;
        }
        let Some(dir) = autosave_dir() else { return };
        let pid = std::process::id();
        let f = dir.join(format!("autosave-{pid}.bimr"));
        if crate::formats::write_atomic(&f, json.as_bytes(), false).is_ok() {
            let _ = std::fs::write(dir.join(format!("autosave-{pid}.txt")), self.project_path.clone().unwrap_or_default());
            self.autosave.sig = sig;
            // this session has its own copy now: the recovered one is no longer needed
            if let Some(old) = self.autosave.recovered.take().filter(|o| std::path::Path::new(o) != f) {
                self.autosave.forget(&old);
            }
        }
    }

    /// Opens the autosaved project; the normal save then goes to the original project (if it exists).
    pub fn autosave_recover(&mut self) {
        let Some((file, orig, _)) = self.autosave.recover.clone() else { return };
        // an unreadable copy: the project in use and its Save target stay as they are, and nothing is deleted
        if !self.load_project(&file) {
            return;
        }
        self.project_path = orig.clone();
        self.autosave.recover = None;
        // deleted by `autosave_tick`, which runs as soon as the models are loaded (a crash while loading loses nothing)
        self.autosave.recovered = Some(file);
        self.autosave.last = None;
        self.autosave.sig = 0;
        self.toast(match orig {
            Some(p) => format!("Recovered. Save (Ctrl+S) to keep the changes in {}.", crate::file_name(&p)),
            None => "Recovered. Use Save As to keep the project.".to_string(),
        });
    }

    pub fn autosave_discard(&mut self) {
        if let Some((file, _, _)) = self.autosave.recover.take() {
            self.autosave.forget(&file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("mb_autosave_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A second window must not take the copy of a session that still runs; after a crash each copy is offered, and
    /// stays until the user decides.
    #[test]
    fn only_the_copies_of_dead_sessions_are_offered() {
        let d = temp("lock");
        for pid in ["a1", "a2"] {
            std::fs::write(d.join(format!("autosave-{pid}.bimr")), "{}").unwrap();
            std::fs::write(d.join(format!("session-{pid}.lock")), "").unwrap();
        }
        let hold = |pid: &str| {
            let f = std::fs::File::options().write(true).open(d.join(format!("session-{pid}.lock"))).unwrap();
            f.try_lock().unwrap();
            f
        };
        let (r1, r2) = (hold("a1"), hold("a2"));
        assert!(Autosave::start_in(&d).recover.is_none(), "both sessions still run");
        assert!(d.join("session-a1.lock").exists() && d.join("session-a2.lock").exists());
        drop((r1, r2));
        // both crashed: one is offered; nothing is decided, so at the next start it is offered again
        let first = Autosave::start_in(&d).recover.unwrap().0;
        let mut a = Autosave::start_in(&d);
        assert_eq!(a.recover.as_ref().unwrap().0, first);
        a.forget(&first);
        assert!(!std::path::Path::new(&first).exists());
        drop(a);
        let second = Autosave::start_in(&d).recover.unwrap().0;
        assert_ne!(first, second, "the other copy is not lost");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An unreadable copy: nothing is deleted, and Save does not go to the original project.
    #[test]
    fn a_damaged_copy_does_not_touch_the_original() {
        let d = temp("bad");
        let f = d.join("autosave-b1.bimr");
        std::fs::write(&f, "").unwrap();
        let mut app = App::new(vec![]);
        app.autosave.recover = Some((f.to_string_lossy().to_string(), Some("C:/original.bimr".into()), String::new()));
        app.autosave_recover();
        assert_eq!(app.project_path, None);
        assert!(f.exists() && app.autosave.recover.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A good copy stays on the disk until this session has an autosave of its own.
    #[test]
    fn a_recovered_copy_is_not_deleted_at_once() {
        let d = temp("good");
        let f = d.join("autosave-c1.bimr");
        let mut app = App::new(vec![]);
        std::fs::write(&f, serde_json::to_string(&app.project_file()).unwrap()).unwrap();
        app.autosave.recover = Some((f.to_string_lossy().to_string(), Some("C:/original.bimr".into()), String::new()));
        app.autosave_recover();
        assert_eq!(app.project_path.as_deref(), Some("C:/original.bimr"));
        assert!(f.exists() && app.autosave.recover.is_none() && app.autosave.recovered.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
}

// ------------------------------------------------------------------ autosave
/// %LOCALAPPDATA%\ManageBIM\Autosave
pub fn autosave_dir() -> Option<std::path::PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Autosave"))
}

/// The autosave state: the session lock (kept open while the application runs) and what can be recovered.
#[derive(Default)]
pub struct Autosave {
    pub lock: Option<std::fs::File>,
    pub last: Option<Instant>,
    pub sig: u64,
    /// (the autosaved file, the original project if any, the date)
    pub recover: Option<(String, Option<String>, String)>,
    /// the lock of the session that `recover` belongs to: held, so that another window does not offer the same copy
    pub recover_lock: Option<std::fs::File>,
    /// the copy being recovered: deleted only after this session has made its own
    pub recovered: Option<String>,
}

impl Autosave {
    /// At startup: a lock left by a session that did not close normally = that session stopped abruptly.
    /// A running session holds an exclusive lock on its file (an open file alone can be deleted, even on Windows).
    pub fn start() -> Autosave {
        autosave_dir().map(|d| Self::start_in(&d)).unwrap_or_default()
    }

    pub fn start_in(dir: &std::path::Path) -> Autosave {
        let mut a = Autosave::default();
        let _ = std::fs::create_dir_all(dir);
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let Some(pid) = n.strip_prefix("session-").and_then(|s| s.strip_suffix(".lock")) else { continue };
                let Ok(lock) = std::fs::File::options().write(true).open(e.path()) else { continue };
                if lock.try_lock().is_err() {
                    continue; // still running
                }
                let save = dir.join(format!("autosave-{pid}.bimr"));
                if !save.is_file() {
                    drop(lock);
                    let _ = std::fs::remove_file(e.path());
                } else if a.recover.is_none() {
                    // one copy at a time: the lock file stays until the copy is recovered or discarded, so this one
                    // and the others are offered again at the next start
                    let orig = std::fs::read_to_string(dir.join(format!("autosave-{pid}.txt"))).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                    let when = std::fs::metadata(&save).and_then(|m| m.modified()).map(crate::app::fmt_time).unwrap_or_default();
                    a.recover = Some((save.to_string_lossy().to_string(), orig, when));
                    a.recover_lock = Some(lock);
                }
            }
        }
        a.lock = std::fs::File::create(dir.join(format!("session-{}.lock", std::process::id()))).ok().filter(|f| f.try_lock().is_ok());
        a
    }

    /// Deletes an autosaved copy and the files of its session.
    pub fn forget(&mut self, file: &str) {
        self.recover_lock = None;
        let p = std::path::Path::new(file);
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_file(p.with_extension("txt"));
        if let Some(pid) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.strip_prefix("autosave-")) {
            let _ = std::fs::remove_file(p.with_file_name(format!("session-{pid}.lock")));
        }
    }

    /// On a normal exit: the session lock and autosave are deleted.
    pub fn finish(&mut self) {
        self.lock = None;
        if let Some(dir) = autosave_dir() {
            let pid = std::process::id();
            for f in [format!("session-{pid}.lock"), format!("autosave-{pid}.bimr"), format!("autosave-{pid}.txt")] {
                let _ = std::fs::remove_file(dir.join(f));
            }
        }
    }
}

/// Short local date (for messages).
pub fn fmt_time(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=89 => "just now".into(),
        90..=5399 => format!("{} minutes ago", (secs + 30) / 60),
        5400..=172_799 => format!("{} hours ago", (secs + 1800) / 3600),
        _ => format!("{} days ago", secs / 86_400),
    }
}
