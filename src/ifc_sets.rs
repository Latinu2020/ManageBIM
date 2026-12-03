//! Sets → IFC: a group of elements (a search set or a selection set) that gets, on IFC export, its own IFC class,
//! its own names and its own properties - to hand the model over as other entities (a "Furniture" set that becomes
//! IfcFurniture, the pipes of a system that get the system's name, a fire-rated set that carries Pset_*Common data).
//!
//! The first enabled rule whose set contains the element wins (the order of the list is the priority). The model
//! itself is never changed: the rule only shapes the IFC file.
use crate::model::{ElemId, Element, Model};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetRule {
    /// the name of the set (Sets panel)
    pub set: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// the IFC class (IfcWall, IfcFurniture...); empty = keep what the element has; "Not Exported" = leave it out
    #[serde(default)]
    pub class: String,
    /// ObjectType / type text (optional)
    #[serde(default)]
    pub ifc_type: String,
    /// the new name, with `{Name}`, `{Type}`, `{Level}`, `{Model}`, `{GlobalId}`, `{n}` / `{n3}` (counter in the set,
    /// 3 digits) and `{Property}` / `{Pset.Property}`; empty = keep the name
    #[serde(default)]
    pub name: String,
    /// properties to write, one per line: `Pset_DoorCommon.FireRating = EI60` (the value can use the same `{...}`)
    #[serde(default)]
    pub props: String,
}

fn yes() -> bool {
    true
}

impl Default for SetRule {
    fn default() -> Self {
        SetRule {
            set: String::new(),
            enabled: true,
            class: String::new(),
            ifc_type: String::new(),
            name: String::new(),
            props: String::new(),
        }
    }
}

/// what one element gets on export (resolved: names and values are final text)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElemOverride {
    pub class: String,
    pub ifc_type: String,
    pub name: String,
    /// (group, name, value)
    pub props: Vec<(String, String, String)>,
}

/// `{...}` in a text, for one element; `n` = its position in the set (1, 2, 3...)
pub fn template(t: &str, m: &Model, e: &Element, n: usize) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    let mut rest = t;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('}') else {
            // no closing brace: it is just text
            out.push_str(&rest[i..]);
            return out;
        };
        let key = rest[i + 1..i + j].trim();
        out.push_str(&token(key, m, e, n));
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

fn token(key: &str, m: &Model, e: &Element, n: usize) -> String {
    let low = key.to_ascii_lowercase();
    match low.as_str() {
        "name" => return e.name.clone(),
        "type" | "ifctype" => return e.ifc_type.clone(),
        "level" | "storey" => return e.storey.clone(),
        "model" => return m.name.clone(),
        "guid" | "globalid" => return e.guid.clone(),
        "n" => return n.to_string(),
        _ => {}
    }
    // {n3} = the counter padded to 3 digits
    if let Some(w) = low
        .strip_prefix('n')
        .and_then(|d| d.parse::<usize>().ok())
        .filter(|w| (1..=9).contains(w))
    {
        return format!("{n:0w$}");
    }
    // {Pset.Property} or {Property}
    if let Some((g, p)) = key.split_once('.') {
        if let Some(x) = e.props.iter().find(|x| {
            x.group.trim().eq_ignore_ascii_case(g.trim())
                && x.name.trim().eq_ignore_ascii_case(p.trim())
        }) {
            return x.value.trim().to_string();
        }
    }
    e.props
        .iter()
        .find(|x| x.name.trim().eq_ignore_ascii_case(key))
        .map(|x| x.value.trim().to_string())
        .unwrap_or_default()
}

/// the property lines of a rule: `Group.Name = value` (no group = "Properties"); empty lines and `#` lines are skipped
pub fn parse_props(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((left, value)) = line.split_once('=') else {
            continue;
        };
        let left = left.trim();
        let (g, n) = match left.split_once('.') {
            Some((g, n)) if !g.trim().is_empty() && !n.trim().is_empty() => (g.trim(), n.trim()),
            _ => ("Properties", left),
        };
        if n.is_empty() {
            continue;
        }
        out.push((g.to_string(), n.to_string(), value.trim().to_string()));
    }
    out
}

/// What each item of the export gets: one entry per item (`None` = no rule applies). `ids[i]` is the id of
/// `items[i]`; `members` returns the elements of a set by its name.
pub fn build(
    rules: &[SetRule],
    items: &[(&Model, &Element)],
    ids: &[ElemId],
    members: &dyn Fn(&str) -> HashSet<ElemId>,
) -> Vec<Option<ElemOverride>> {
    let sets: Vec<Option<HashSet<ElemId>>> = rules
        .iter()
        .map(|r| (r.enabled && !r.set.trim().is_empty()).then(|| members(&r.set)))
        .collect();
    let props: Vec<Vec<(String, String, String)>> =
        rules.iter().map(|r| parse_props(&r.props)).collect();
    let mut counters = vec![0usize; rules.len()];
    items
        .iter()
        .zip(ids)
        .map(|((m, e), id)| {
            let ri = sets
                .iter()
                .position(|s| s.as_ref().is_some_and(|s| s.contains(id)))?;
            let r = &rules[ri];
            counters[ri] += 1;
            let n = counters[ri];
            Some(ElemOverride {
                class: r.class.trim().to_string(),
                ifc_type: template(r.ifc_type.trim(), m, e, n),
                name: if r.name.trim().is_empty() {
                    String::new()
                } else {
                    template(r.name.trim(), m, e, n).trim().to_string()
                },
                props: props[ri]
                    .iter()
                    .map(|(g, p, v)| {
                        (
                            template(g, m, e, n),
                            template(p, m, e, n),
                            template(v, m, e, n),
                        )
                    })
                    .filter(|(_, p, _)| !p.trim().is_empty())
                    .collect(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_lines() {
        let p = parse_props("# a comment\nPset_DoorCommon.FireRating = EI60\n\nMark=A1\n  Pset_X . Y = a = b \nno equals sign");
        assert_eq!(
            p,
            vec![
                (
                    "Pset_DoorCommon".to_string(),
                    "FireRating".to_string(),
                    "EI60".to_string()
                ),
                (
                    "Properties".to_string(),
                    "Mark".to_string(),
                    "A1".to_string()
                ),
                ("Pset_X".to_string(), "Y".to_string(), "a = b".to_string()),
            ]
        );
    }
}
