//! Section of `impl App`: the minutes of a coordination meeting (`crate::minutes`) built from the project - the
//! open issues and clashes by who acts on them, the decisions of the guided review and what was resolved since the
//! last meeting, and what came from site with its photos.

use super::*;
use crate::minutes::{since, ActionItem, Minutes, SiteItem};

/// at most this many open clashes in the minutes (the most severe first); the rest are counted
const MAX_CLASHES: usize = 60;

/// the first site photo, as JPEG bytes with its size
fn photo(b64: &str) -> Option<(Vec<u8>, u32, u32)> {
    use base64::Engine;
    let jpg = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .ok()?;
    let (w, h, _) = crate::materials::decode_bytes(&jpg).ok()?;
    Some((jpg, w, h))
}

impl App {
    pub fn meeting_minutes(&self) -> Minutes {
        let last = self.last_meeting.clone();
        let mut m = Minutes {
            project: self
                .project_path
                .as_deref()
                .map(crate::file_name)
                .unwrap_or_else(|| {
                    self.loaded_models()
                        .next()
                        .map(|(_, m)| m.name.clone())
                        .unwrap_or_default()
                }),
            date: crate::markup::now_iso()
                .get(..10)
                .unwrap_or_default()
                .to_string(),
            author: crate::markup::user_name(),
            since: last.clone(),
            ..Default::default()
        };
        // ---- open issues
        for v in &self.viewpoints {
            let st = v.issue.status.as_str();
            if v.issue.guid.is_empty() && v.comments.is_empty() && st.is_empty() {
                continue;
            }
            if matches!(st, "Closed" | "Resolved") {
                if v.comments.last().is_some_and(|c| since(&c.date, &last)) {
                    m.resolved.push((
                        format!("Issue: {}", v.name),
                        crate::markup::pretty_date(
                            &v.comments
                                .last()
                                .map(|c| c.date.clone())
                                .unwrap_or_default(),
                        ),
                    ));
                }
                continue;
            }
            let rank = match v.issue.priority.as_str() {
                "Critical" => 0,
                "High" => 1,
                "Normal" => 2,
                _ => 3,
            };
            m.actions.push(ActionItem {
                source: "Issue".into(),
                what: v.name.clone(),
                who: v.issue.assigned.clone(),
                status: st.to_string(),
                priority: v.issue.priority.clone(),
                rank,
            });
        }
        // ---- open clashes, the most severe first
        let mut clashes: Vec<(u8, f32, ActionItem)> = Vec::new();
        let mut more = 0usize;
        for t in &self.clash.tests {
            for r in &t.results {
                if r.status == ClashStatus::Resolved || r.status == ClashStatus::Approved {
                    if !r.resolved_at.is_empty() && since(&r.resolved_at, &last) {
                        m.resolved
                            .push((format!("{} · {}", t.name, r.name), r.resolved_at.clone()));
                    }
                    continue;
                }
                let sev = t.severity(r.dist);
                let rank = match sev {
                    Severity::Critical => 0,
                    Severity::Major => 1,
                    Severity::Minor => 2,
                };
                let a = self
                    .elem(r.a)
                    .map(|(_, e)| e.name.clone())
                    .unwrap_or_default();
                let b = if r.b_is_scan {
                    "scan".to_string()
                } else {
                    self.elem(r.b)
                        .map(|(_, e)| e.name.clone())
                        .unwrap_or_default()
                };
                let what = format!(
                    "{}: {a} / {b}{}",
                    r.name,
                    if r.comment.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" - {}", r.comment.lines().last().unwrap_or("").trim())
                    }
                );
                clashes.push((
                    rank,
                    r.dist,
                    ActionItem {
                        source: t.name.to_string(),
                        what,
                        who: r.assigned.clone(),
                        status: r.status.label().into(),
                        priority: sev.label().into(),
                        rank,
                    },
                ));
            }
        }
        clashes.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        if clashes.len() > MAX_CLASHES {
            more = clashes.len() - MAX_CLASHES;
            clashes.truncate(MAX_CLASHES);
        }
        let open_clashes = clashes.len() + more;
        let critical = clashes.iter().filter(|c| c.0 == 0).count();
        m.actions.extend(clashes.into_iter().map(|c| c.2));
        // ---- the decisions of the guided review
        m.decisions = self
            .review_log
            .iter()
            .filter(|e| since(&e.when, &last))
            .map(|e| {
                (
                    e.when.clone(),
                    e.title.clone(),
                    e.status.clone(),
                    e.note.clone(),
                )
            })
            .collect();
        // ---- from site: the clashes and issues with photos or notes from the web viewer
        for t in &self.clash.tests {
            for r in t.results.iter().filter(|r| !r.photos.is_empty()) {
                m.site.push(SiteItem {
                    what: format!("{} · {} ({})", t.name, r.name, r.status.label()),
                    notes: r
                        .comment
                        .lines()
                        .filter(|l| !l.trim().is_empty())
                        .map(str::to_string)
                        .collect(),
                    photo: r.photos.last().and_then(|p| photo(p)),
                });
            }
        }
        for v in &self.viewpoints {
            let site: Vec<&crate::markup::VpComment> = v
                .comments
                .iter()
                .filter(|c| !c.photo.is_empty() || since(&c.date, &last) && !last.is_empty())
                .collect();
            if site.is_empty() {
                continue;
            }
            m.site.push(SiteItem {
                what: format!("Issue: {} ({})", v.name, v.issue.status),
                notes: site
                    .iter()
                    .filter(|c| !c.text.trim().is_empty())
                    .map(|c| {
                        format!(
                            "{} {}: {}",
                            crate::markup::pretty_date(&c.date),
                            c.author,
                            c.text
                        )
                    })
                    .collect(),
                photo: site
                    .iter()
                    .rev()
                    .find(|c| !c.photo.is_empty())
                    .and_then(|c| photo(&c.photo)),
            });
        }
        let open_issues = m.actions.iter().filter(|a| a.source == "Issue").count();
        let unassigned = m.actions.iter().filter(|a| a.who.trim().is_empty()).count();
        m.figures = vec![
            ("Open issues".into(), open_issues.to_string()),
            (
                "Open clashes".into(),
                if more > 0 {
                    format!("{open_clashes} (the {MAX_CLASHES} most severe below)")
                } else {
                    open_clashes.to_string()
                },
            ),
            ("Critical among them".into(), critical.to_string()),
            (
                "Without anyone to act on them".into(),
                unassigned.to_string(),
            ),
            (
                "Resolved since the last meeting".into(),
                m.resolved.len().to_string(),
            ),
            ("Updates from site".into(), m.site.len().to_string()),
        ];
        m
    }

    /// Writes the minutes and remembers today as the date of the last meeting (saved with the project).
    pub fn export_minutes(&mut self, path: &str) {
        let mut p = path.to_string();
        if !p.to_ascii_lowercase().ends_with(".docx") {
            p.push_str(".docx");
        }
        let m = self.meeting_minutes();
        let accent = self.report_template_current().accent;
        match std::fs::write(&p, crate::minutes::docx(&m, accent)) {
            Ok(()) => {
                self.last_meeting = m.date.clone();
                self.toast(format!(
                    "Minutes saved: {} - {} actions, {} from site.",
                    crate::file_name(&p),
                    m.actions.len(),
                    m.site.len()
                ));
                crate::formats::open_with_system(std::path::Path::new(&p));
            }
            Err(e) => self.error(format!("Minutes: {e}")),
        }
    }
}
