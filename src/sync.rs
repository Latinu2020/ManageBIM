//! Synchronised selection ManageBIM <-> Revit / Navisworks, through small files in
//! %LOCALAPPDATA%\ManageBIM\Sync (no network, no admin rights):
//! - `managebim.sel` - written by ManageBIM when the selection changes
//! - `revit.sel`, `navis.sel` - written by the add-ins
//!
//! Format: first line `MBSEL1`, then one line per element with its identifiers separated by `|`
//! (Revit UniqueId, IfcGUID / compressed GlobalId, standard GUID). The reader matches any of them.

use crate::model::Element;
use std::path::PathBuf;

pub const OURS: &str = "managebim.sel";
pub const PEERS: [(&str, &str); 2] = [("revit.sel", "Revit"), ("navis.sel", "Navisworks")];

pub fn sync_dir() -> Option<PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Sync"))
}

/// The add-ins whose Live Link is running: `revit.on` / `navis.on`, refreshed every few seconds by the add-in while
/// the link is on, holding the time it was started (unix seconds). A file older than 20 s is a link that is not
/// running any more (Revit closed or crashed). Returns (who, started).
pub fn peers_on(dir: &std::path::Path, now: std::time::SystemTime) -> Vec<(&'static str, u64)> {
    let mut v = Vec::new();
    for (file, who) in [("revit.on", "Revit"), ("navis.on", "Navisworks")] {
        let p = dir.join(file);
        let Ok(t) = std::fs::metadata(&p).and_then(|m| m.modified()) else { continue };
        if now.duration_since(t).map(|d| d.as_secs() > 20).unwrap_or(false) {
            continue;
        }
        let started = std::fs::read_to_string(&p).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
        v.push((who, started));
    }
    v
}

const B64: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// IFC GlobalId (22 characters) -> standard GUID "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" (lowercase)
pub fn ifc_to_guid(s: &str) -> Option<String> {
    let s = s.trim().as_bytes();
    if s.len() != 22 {
        return None;
    }
    let mut v: u128 = 0;
    for (i, c) in s.iter().enumerate() {
        let d = B64.iter().position(|b| b == c)? as u128;
        if i == 0 && d > 3 {
            return None;
        }
        v = (v << 6) | d;
    }
    let h = format!("{v:032x}");
    Some(format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32]))
}

/// standard GUID -> compressed IFC GlobalId (22 characters)
pub fn guid_to_ifc(g: &str) -> Option<String> {
    let hex: String = g.trim().trim_matches(['{', '}']).chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    let mut v = u128::from_str_radix(&hex, 16).ok()?;
    let mut out = [0u8; 22];
    for i in (0..22).rev() {
        out[i] = B64[(v & 63) as usize];
        v >>= 6;
    }
    Some(String::from_utf8_lossy(&out).to_string())
}

/// All the identifiers of an element, in the form used for matching (the standard GUIDs in lowercase).
pub fn ids_of(e: &Element) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut push = |s: &str| {
        let s = s.trim();
        if s.is_empty() {
            return;
        }
        let norm = if s.len() == 36 && s.matches('-').count() == 4 { s.to_ascii_lowercase() } else { s.to_string() };
        if !v.contains(&norm) {
            v.push(norm.clone());
        }
        // IFC GlobalId <-> standard GUID (Navisworks and Revit ExportUtils use the standard form)
        if let Some(g) = ifc_to_guid(&norm) {
            if !v.contains(&g) {
                v.push(g);
            }
        } else if let Some(c) = guid_to_ifc(&norm) {
            if !v.contains(&c) {
                v.push(c);
            }
        }
    };
    push(&e.guid);
    // the GUID after ':' (models with a "model|guid" prefix or Revit "UniqueId:...")
    if let Some(tail) = e.guid.rsplit(':').next() {
        if tail != e.guid {
            push(tail);
        }
    }
    for p in &e.props {
        if matches!(p.name.as_str(), "UniqueId" | "Unique Id" | "IfcGUID" | "IfcGuid" | "Ifc GUID" | "IFC GUID" | "GlobalId" | "IfcGlobalId" | "Instance GUID" | "Instance Guid" | "GUID") {
            push(&p.value);
        }
    }
    // Revit models in Navisworks (NWC): no GUID at all, only the Revit element id of its source
    // file ("Element ID / Value" + "Item / Source File") - the key both add-ins also build
    let prop = |g: &str, n: &str| e.props.iter().find(|p| p.group == g && p.name == n).map(|p| p.value.trim().to_string()).filter(|v| !v.is_empty());
    if let Some(id) = prop("Element ID", "Value") {
        let k = element_key(&prop("Item", "Source File").unwrap_or_default(), &id);
        if !v.contains(&k) {
            v.push(k);
        }
    }
    v
}

/// The Live Link key of a Revit element seen through Navisworks: "eid:<source file>#<element id>"
/// (file name in lower case; the same format in navis-addin\SyncPlugin.cs).
pub fn element_key(source_file: &str, element_id: &str) -> String {
    let file = source_file.trim().rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    format!("eid:{file}#{}", element_id.trim())
}

/// Writes the selection (atomically: .tmp + rename), one line per element.
pub fn write_selection(name: &str, elems: &[Vec<String>]) -> Result<(), String> {
    let dir = sync_dir().ok_or("LOCALAPPDATA not set")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut s = String::from("MBSEL1\n");
    for ids in elems {
        s.push_str(&ids.join("|"));
        s.push('\n');
    }
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dir.join(name)).map_err(|e| e.to_string())
}

/// The identifiers in an add-in's file (all of them, from all lines).
pub fn parse_selection(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "MBSEL1" {
        return None;
    }
    let mut out = Vec::new();
    for l in lines {
        for t in l.split('|') {
            let t = t.trim();
            if !t.is_empty() {
                out.push(if t.len() == 36 && t.matches('-').count() == 4 { t.to_ascii_lowercase() } else { t.to_string() });
            }
        }
    }
    Some(out)
}

/// The link state in the application.
pub struct SyncState {
    pub enabled_at: std::time::SystemTime,
    pub last_poll: std::time::Instant,
    /// the hash of the last selection sent / received
    pub sent: u64,
    /// the date of the Revit / Navisworks files read last time
    pub seen: [Option<std::time::SystemTime>; 2],
    /// when each add-in last wrote (for the status in the bar)
    pub peer_seen: [Option<std::time::Instant>; 2],
    pub index: std::collections::HashMap<String, crate::model::ElemId>,
    pub index_key: usize,
    pub last_msg: String,
    /// when the link was turned off here (unix seconds; 0 = not in this session): an add-in link started before it
    /// does not turn it back on
    pub off_at: u64,
    pub peer_check: std::time::Instant,
}

impl Default for SyncState {
    fn default() -> Self {
        SyncState { enabled_at: std::time::SystemTime::now(), last_poll: std::time::Instant::now(), sent: u64::MAX, seen: [None; 2], peer_seen: [None; 2], index: Default::default(), index_key: 0, last_msg: String::new(), off_at: 0, peer_check: std::time::Instant::now() }
    }
}

#[cfg(test)]
mod link_on_tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    #[test]
    fn a_running_add_in_link_is_seen_and_a_stale_one_is_not() {
        let dir = std::env::temp_dir().join(format!("mb-linkon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let now = SystemTime::now();
        // Revit: started at 1000, refreshed just now
        std::fs::write(dir.join("revit.on"), "1000").unwrap();
        // Navisworks: left by a crash a minute ago
        std::fs::write(dir.join("navis.on"), "900").unwrap();
        std::fs::File::options().write(true).open(dir.join("navis.on")).unwrap().set_modified(now - Duration::from_secs(60)).unwrap();
        assert_eq!(peers_on(&dir, now), vec![("Revit", 1000)]);
        // nothing running: nothing seen
        std::fs::remove_file(dir.join("revit.on")).unwrap();
        assert!(peers_on(&dir, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod element_key_tests {
    use super::*;
    use crate::model::Prop;

    #[test]
    fn revit_nwc_elements_without_guid_get_a_file_and_element_id_key() {
        // an element of a Revit NWC exported from Navisworks: no GUID, only Element ID + Source File
        let mut e = crate::model::Element { name: "Generic - 12\"".into(), ifc_type: "Roofs".into(), guid: String::new(), storey: String::new(), props: Vec::new(), tri_start: 0, tri_count: 0, aabb: crate::model::Aabb::EMPTY, default_hidden: false, bvh: Default::default() };
        e.props.push(Prop { group: "Element ID".into(), name: "Value".into(), value: "324960".into() });
        e.props.push(Prop { group: "Item".into(), name: "Source File".into(), value: "C:\\Models\\Architecture.nwc".into() });
        assert_eq!(ids_of(&e), vec!["eid:architecture.nwc#324960".to_string()]);
        assert_eq!(element_key("Architecture.NWC", " 7 "), "eid:architecture.nwc#7");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ifc_guid_round_trip() {
        let g = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
        let c = guid_to_ifc(g).unwrap();
        assert_eq!(c.len(), 22);
        assert_eq!(ifc_to_guid(&c).unwrap(), g);
        assert!(ifc_to_guid("too short").is_none());
    }

    #[test]
    fn parse_reads_all_ids() {
        let v = parse_selection("MBSEL1\nabc|0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0\n\nxyz\n").unwrap();
        assert_eq!(v, vec!["abc", "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0", "xyz"]);
        assert!(parse_selection("garbage").is_none());
    }
}
