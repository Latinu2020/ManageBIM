//! The minutes of a coordination meeting: what is open and who acts on it, what was decided and resolved since the
//! last meeting, and what came from site - one Word file, ready to send after the meeting.

use crate::dashboard::{docx_package, w_image, w_par, w_table, W_PAGE_BREAK};

/// One open item somebody has to act on: an issue or a clash.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActionItem {
    /// "Issue" / the clash test name
    pub source: String,
    pub what: String,
    /// who acts on it ("" = nobody yet)
    pub who: String,
    pub status: String,
    /// "Critical" / "High" ... - the most urgent first
    pub priority: String,
    /// lower = more urgent (sorting only)
    pub rank: u8,
}

/// Something written on site in the web viewer.
#[derive(Clone, Debug, Default)]
pub struct SiteItem {
    pub what: String,
    pub notes: Vec<String>,
    /// JPEG bytes and size of the first photo
    pub photo: Option<(Vec<u8>, u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Minutes {
    pub project: String,
    pub date: String,
    pub author: String,
    /// the date of the previous meeting (YYYY-MM-DD), "" = the first one
    pub since: String,
    /// (indicator, value)
    pub figures: Vec<(String, String)>,
    pub actions: Vec<ActionItem>,
    /// (when, title, decision, note) from the decision log of the guided review
    pub decisions: Vec<(String, String, String, String)>,
    /// (what, when) resolved since the last meeting
    pub resolved: Vec<(String, String)>,
    pub site: Vec<SiteItem>,
}

/// `date` (any "YYYY-MM-DD..." text) is on or after `since`; everything counts when there is no previous meeting.
pub fn since(date: &str, since: &str) -> bool {
    since.is_empty()
        || date
            .get(..10)
            .is_some_and(|d| d >= since.get(..10).unwrap_or(since))
}

/// The open items grouped by who acts on them, the person with the most urgent work first; "(nobody)" last.
pub fn by_person(actions: &[ActionItem]) -> Vec<(String, Vec<&ActionItem>)> {
    let mut map: std::collections::BTreeMap<String, Vec<&ActionItem>> = Default::default();
    for a in actions {
        map.entry(a.who.trim().to_string()).or_default().push(a);
    }
    let mut v: Vec<(String, Vec<&ActionItem>)> = map.into_iter().collect();
    for (_, l) in &mut v {
        l.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.what.cmp(&b.what)));
    }
    v.sort_by_key(|(who, l)| {
        (
            who.is_empty(),
            l.first().map_or(u8::MAX, |a| a.rank),
            std::cmp::Reverse(l.len()),
        )
    });
    v
}

/// The minutes as a Word file.
pub fn docx(m: &Minutes, accent: [u8; 3]) -> Vec<u8> {
    let mut b = String::new();
    let mut media: Vec<Vec<u8>> = Vec::new();
    b.push_str(&w_par("Coordination meeting - minutes", "Title"));
    let since = if m.since.is_empty() {
        "first meeting".to_string()
    } else {
        format!("since {}", m.since)
    };
    b.push_str(&w_par(
        &format!("{} · {} · {} · {since}", m.project, m.date, m.author),
        "Subtitle",
    ));
    b.push_str(&w_par("Present", "Heading1"));
    b.push_str(&w_table(
        &["Name", "Company / discipline"],
        &[
            vec![String::new(), String::new()],
            vec![String::new(), String::new()],
            vec![String::new(), String::new()],
        ],
    ));
    if !m.figures.is_empty() {
        b.push_str(&w_par("Where we stand", "Heading1"));
        let rows: Vec<Vec<String>> = m
            .figures
            .iter()
            .map(|(a, v)| vec![a.clone(), v.clone()])
            .collect();
        b.push_str(&w_table(&["Indicator", "Value"], &rows));
    }
    b.push_str(&w_par("Actions", "Heading1"));
    if m.actions.is_empty() {
        b.push_str(&w_par("Nothing open.", "Normal"));
    }
    for (who, list) in by_person(&m.actions) {
        let name = if who.is_empty() {
            "Not assigned yet - to decide in the meeting".to_string()
        } else {
            who
        };
        b.push_str(&w_par(&format!("{name} ({})", list.len()), "Heading2"));
        let rows: Vec<Vec<String>> = list
            .iter()
            .map(|a| {
                vec![
                    a.what.clone(),
                    a.source.clone(),
                    a.priority.clone(),
                    a.status.clone(),
                    String::new(),
                ]
            })
            .collect();
        b.push_str(&w_table(
            &["What", "From", "Priority", "Status", "Due"],
            &rows,
        ));
    }
    if !m.resolved.is_empty() {
        b.push_str(&w_par("Resolved since the last meeting", "Heading1"));
        let rows: Vec<Vec<String>> = m
            .resolved
            .iter()
            .map(|(w, d)| vec![w.clone(), d.clone()])
            .collect();
        b.push_str(&w_table(&["What", "When"], &rows));
    }
    if !m.decisions.is_empty() {
        b.push_str(&w_par("Decisions of the guided review", "Heading1"));
        let rows: Vec<Vec<String>> = m
            .decisions
            .iter()
            .map(|(w, t, s, n)| vec![w.clone(), t.clone(), s.clone(), n.clone()])
            .collect();
        b.push_str(&w_table(&["When", "Step", "Decision", "Note"], &rows));
    }
    if !m.site.is_empty() {
        b.push_str(W_PAGE_BREAK);
        b.push_str(&w_par("From site", "Heading1"));
        for s in &m.site {
            b.push_str(&w_par(&s.what, "Heading2"));
            if let Some((jpg, w, h)) = &s.photo {
                media.push(jpg.clone());
                b.push_str(&w_image(media.len(), *w, *h));
            }
            for n in &s.notes {
                b.push_str(&w_par(n, "Normal"));
            }
        }
    }
    b.push_str(&w_par("Other business", "Heading1"));
    b.push_str(&w_par("", "Normal"));
    b.push_str(&w_par("Next meeting: ", "Normal"));
    docx_package(&b, &media, accent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(who: &str, rank: u8, what: &str) -> ActionItem {
        ActionItem {
            source: "Issue".into(),
            what: what.into(),
            who: who.into(),
            status: "Open".into(),
            priority: String::new(),
            rank,
        }
    }

    #[test]
    fn actions_are_grouped_by_person_the_most_urgent_first_and_nobody_last() {
        let a = [
            item("", 0, "x"),
            item("MEP", 2, "duct"),
            item("STR", 1, "beam"),
            item("MEP", 0, "pipe"),
            item("STR", 3, "slab"),
        ];
        let g = by_person(&a);
        assert_eq!(
            g.iter()
                .map(|(w, l)| (w.as_str(), l.len()))
                .collect::<Vec<_>>(),
            [("MEP", 2), ("STR", 2), ("", 1)]
        );
        assert_eq!(
            g[0].1[0].what, "pipe",
            "the most urgent first inside a group"
        );
    }

    #[test]
    fn since_compares_the_day() {
        assert!(since("2026-12-17 08:00", "2026-12-17"));
        assert!(since("2026-12-18T10:00:00Z", "2026-12-17"));
        assert!(!since("2026-12-16 23:59", "2026-12-17"));
        assert!(since("anything", ""), "the first meeting takes everything");
        assert!(!since("", "2026-12-17"));
    }

    #[test]
    fn the_minutes_are_a_word_file_with_the_actions_and_the_site_photo() {
        let mut jpg = Vec::new();
        jpeg_encoder::Encoder::new(&mut jpg, 70)
            .encode(&[128u8; 8 * 8 * 3], 8, 8, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        let m = Minutes {
            project: "Block A".into(),
            date: "2026-12-17".into(),
            actions: vec![item("MEP", 0, "Duct & beam <L2>")],
            site: vec![SiteItem {
                what: "Clash 1".into(),
                notes: vec!["moved".into()],
                photo: Some((jpg, 8, 8)),
            }],
            ..Default::default()
        };
        let d = docx(&m, [37, 99, 222]);
        assert_eq!(&d[..2], b"PK");
        let text = String::from_utf8_lossy(&d);
        assert!(
            text.contains("word/media/clash1.jpeg"),
            "the photo is in the file"
        );
        assert!(text.contains("word/document.xml"));
    }
}
