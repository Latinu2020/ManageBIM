//! Model Checker: data checking rules (properties, attributes, types) and import
//! buildingSMART IDS 1.0 (Information Delivery Specification).
//!
//! A rule = "applicability" (which elements it checks: IFC type / category, properties) +
//! "requirements" (what they must have: property present, value from a list, pattern, range).

use crate::model::{ElemId, Element, Model};
use serde::{Deserialize, Serialize};

/// The restriction of a value (type name, Pset, property or its value).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Value {
    /// anything (or "must only exist")
    #[default]
    Any,
    /// one of the values (simpleValue / enumeration)
    OneOf(Vec<String>),
    /// XSD regular expression (anchored to the whole text)
    Pattern(String),
    /// numeric range (min / max inclusive)
    Range { min: Option<f64>, max: Option<f64> },
    /// numeric bounds where an end may be exclusive (`true` = the value itself is NOT allowed)
    Bounds { min: Option<(f64, bool)>, max: Option<(f64, bool)> },
    /// length of the text (xs:length / minLength / maxLength)
    Length { min: Option<usize>, max: Option<usize> },
    /// digits of a number (xs:totalDigits / fractionDigits): at most this many
    Digits { total: Option<usize>, fraction: Option<usize> },
    /// several restrictions at once (e.g. a range and fractionDigits): all must be met
    All(Vec<Value>),
    /// a restriction ManageBIM does not understand: nothing satisfies it (better a failure that says so than a silent pass)
    Unsupported(String),
}

impl Value {
    pub fn one(s: &str) -> Value {
        if s.trim().is_empty() { Value::Any } else { Value::OneOf(vec![s.trim().to_string()]) }
    }
    pub fn is_any(&self) -> bool {
        matches!(self, Value::Any)
    }
    /// the text shown in reports
    pub fn describe(&self) -> String {
        match self {
            Value::Any => "any".into(),
            Value::OneOf(v) if v.len() == 1 => format!("'{}'", v[0]),
            Value::OneOf(v) => format!("one of {}", v.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", ")),
            Value::Pattern(p) => format!("matching /{p}/"),
            Value::Range { min, max } => match (min, max) {
                (Some(a), Some(b)) => format!("between {a} and {b}"),
                (Some(a), None) => format!(">= {a}"),
                (None, Some(b)) => format!("<= {b}"),
                (None, None) => "a number".into(),
            },
            Value::Bounds { min, max } => {
                let lo = min.map(|(a, ex)| format!("{} {a}", if ex { ">" } else { ">=" }));
                let hi = max.map(|(b, ex)| format!("{} {b}", if ex { "<" } else { "<=" }));
                [lo, hi].into_iter().flatten().collect::<Vec<_>>().join(" and ")
            }
            Value::Length { min, max } => match (min, max) {
                (Some(a), Some(b)) if a == b => format!("{a} characters"),
                (Some(a), Some(b)) => format!("{a} to {b} characters"),
                (Some(a), None) => format!("at least {a} characters"),
                (None, Some(b)) => format!("at most {b} characters"),
                (None, None) => "any length".into(),
            },
            Value::Digits { total, fraction } => {
                let t = total.map(|n| format!("at most {n} digits"));
                let f = fraction.map(|n| format!("at most {n} decimals"));
                [t, f].into_iter().flatten().collect::<Vec<_>>().join(" and ")
            }
            Value::All(v) => v.iter().map(|x| x.describe()).collect::<Vec<_>>().join(" and "),
            Value::Unsupported(w) => format!("{w} (not supported)"),
        }
    }
    /// the part ManageBIM does not understand, if there is one
    pub fn unsupported(&self) -> Option<&str> {
        match self {
            Value::Unsupported(w) => Some(w),
            Value::All(v) => v.iter().find_map(|x| x.unsupported()),
            _ => None,
        }
    }
    /// does the value `s` satisfy the restriction? Tolerant comparison: no leading/trailing spaces, no
    /// upper / lower case differences, equal numbers (12 = 12.0), the unit written after the number is ignored.
    pub fn matches(&self, s: &str) -> bool {
        let s = s.trim();
        match self {
            Value::Any => true,
            Value::OneOf(v) => v.iter().any(|x| same(x, s)),
            Value::Pattern(p) => Pattern::new(p).map(|re| re.is_match(s)).unwrap_or(false),
            Value::Range { min, max } => match num(s) {
                Some(x) => min.map(|a| x >= a - 1e-9).unwrap_or(true) && max.map(|b| x <= b + 1e-9).unwrap_or(true),
                None => false,
            },
            Value::Bounds { min, max } => match num(s) {
                Some(x) => {
                    min.map(|(a, ex)| if ex { x > a + 1e-9 } else { x >= a - 1e-9 }).unwrap_or(true) && max.map(|(b, ex)| if ex { x < b - 1e-9 } else { x <= b + 1e-9 }).unwrap_or(true)
                }
                None => false,
            },
            Value::Length { min, max } => {
                let n = s.chars().count();
                min.map(|a| n >= a).unwrap_or(true) && max.map(|b| n <= b).unwrap_or(true)
            }
            Value::Digits { total, fraction } => match digits(s) {
                Some((t, f)) => total.is_none_or(|n| t <= n) && fraction.is_none_or(|n| f <= n),
                None => false,
            },
            Value::All(v) => v.iter().all(|x| x.matches(s)),
            Value::Unsupported(_) => false,
        }
    }
}

/// (total digits, decimals) of the number at the start of the text, counted as XSD does: on the value, so the zeros
/// that do not change it are left out ("012.50" has 3 digits, 1 decimal; "0.0123" has 4 of each).
fn digits(s: &str) -> Option<(usize, usize)> {
    let t = format!("{}", num(s).filter(|x| x.is_finite())?.abs());
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    let all = format!("{int}{frac}");
    Some((all.trim_start_matches('0').len().max(frac.len()).max(1), frac.len()))
}

fn same(a: &str, b: &str) -> bool {
    let a = a.trim();
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    let boolean = |s: &str| match s.to_ascii_uppercase().as_str() {
        "TRUE" | ".T." | "YES" | "DA" => Some(true),
        "FALSE" | ".F." | "NO" | "NU" => Some(false),
        _ => None,
    };
    if let (Some(x), Some(y)) = (boolean(a), boolean(b)) {
        return x == y;
    }
    match (num(a), num(b)) {
        (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
        _ => false,
    }
}

/// the first number in the text ("12,5 m²" -> 12.5); None if the text does not start with a number
pub fn num(s: &str) -> Option<f64> {
    let s = s.trim();
    let end = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | 'e' | 'E'))).unwrap_or(s.len());
    let t = s[..end].trim_end_matches(['e', 'E']).replace(',', ".");
    if t.is_empty() {
        return None;
    }
    t.parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Card {
    #[default]
    Required,
    Optional,
    Prohibited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Kind {
    /// the element type (IfcWall, or the Revit category / the type from other formats)
    #[default]
    Entity,
    /// attribute: Name, GlobalId, Description, ObjectType, Tag, PredefinedType...
    Attribute,
    /// a property from a set (Pset / parameter group)
    Property,
    /// classification (Uniclass, OmniClass...): `set` = the system, `value` = the code
    Classification,
    /// material
    Material,
    /// part of a whole (IDS `partOf`): `set` = the relation, `name` = the type of the whole, `part_type` = its
    /// PredefinedType, `value` = its name; without a relation and a type: the element has a level
    PartOf,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Entity, Kind::Attribute, Kind::Property, Kind::Classification, Kind::Material, Kind::PartOf];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Entity => "Type",
            Kind::Attribute => "Attribute",
            Kind::Property => "Property",
            Kind::Classification => "Classification",
            Kind::Material => "Material",
            Kind::PartOf => "Part of",
        }
    }
}

/// A condition (IDS "facet").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Facet {
    pub kind: Kind,
    /// Property: the set (Pset_WallCommon / the group); Classification: the system
    #[serde(default)]
    pub set: Value,
    /// Entity: the type name; Attribute / Property: the name
    #[serde(default)]
    pub name: Value,
    /// the required value (Any = must only exist); Entity: PredefinedType
    #[serde(default)]
    pub value: Value,
    #[serde(default)]
    pub card: Card,
    /// the value must be unique among the checked elements (e.g. Mark, GlobalId, door number)
    #[serde(default)]
    pub unique: bool,
    /// Part of: the PredefinedType of the whole
    #[serde(default, skip_serializing_if = "Value::is_any")]
    pub part_type: Value,
}

/// The property group in which the IFC reader keeps the wholes an element is part of: the name is the relation, the
/// value is `Type.PREDEFINED: name` (`IfcElementAssembly.TRUSS: T1`). The storey is not here, it is the element's level.
pub const PART_OF: &str = "Part of";
pub const REL_CONTAINED: &str = "IfcRelContainedInSpatialStructure";
/// (the relation as kept in the model, as IDS writes it)
pub const RELATIONS: [(&str, &str); 5] = [
    (REL_CONTAINED, "IFCRELCONTAINEDINSPATIALSTRUCTURE"),
    ("IfcRelAggregates", "IFCRELAGGREGATES"),
    ("IfcRelNests", "IFCRELNESTS"),
    ("IfcRelAssignsToGroup", "IFCRELASSIGNSTOGROUP"),
    // window -> opening -> wall: one relation in IDS
    ("IfcRelFillsElement", "IFCRELVOIDSELEMENT IFCRELFILLSELEMENT"),
];

/// `Type.PREDEFINED: name` -> (type, predefined type, name)
fn whole(v: &str) -> (&str, &str, &str) {
    let (t, name) = v.split_once(':').unwrap_or((v, ""));
    let (ty, pt) = t.split_once('.').unwrap_or((t, ""));
    (ty.trim(), pt.trim(), name.trim())
}

impl Facet {
    pub fn entity(types: &[&str]) -> Facet {
        Facet { kind: Kind::Entity, name: Value::OneOf(types.iter().map(|s| s.to_string()).collect()), ..Default::default() }
    }
    pub fn property(set: &str, name: &str, value: Value) -> Facet {
        Facet { kind: Kind::Property, set: Value::one(set), name: Value::one(name), value, card: Card::Required, ..Default::default() }
    }
    pub fn attribute(name: &str, value: Value) -> Facet {
        Facet { kind: Kind::Attribute, name: Value::one(name), value, card: Card::Required, ..Default::default() }
    }
    /// the condition text, for lists and reports
    pub fn describe(&self) -> String {
        let nm = match &self.name {
            Value::OneOf(v) => v.join(" / "),
            Value::Any => "*".into(),
            other => other.describe(),
        };
        let st = match &self.set {
            Value::OneOf(v) => v.join(" / "),
            Value::Any => String::new(),
            other => other.describe(),
        };
        let val = if self.value.is_any() { String::new() } else { format!(" = {}", self.value.describe()) };
        let card = match self.card {
            Card::Required => "",
            Card::Optional => " (optional)",
            Card::Prohibited => " (must NOT exist)",
        };
        let card = if self.unique { format!("{card} (unique)") } else { card.to_string() };
        match self.kind {
            Kind::Entity => format!("type {nm}{}", if self.value.is_any() { String::new() } else { format!(" ({})", self.value.describe()) }),
            Kind::Attribute => format!("attribute {nm}{val}{card}"),
            Kind::Property => format!("{}{nm}{val}{card}", if st.is_empty() { String::new() } else { format!("{st}.") }),
            Kind::Classification => format!("classification{}{val}{card}", if st.is_empty() { String::new() } else { format!(" {st}") }),
            Kind::Material => format!("material{val}{card}"),
            Kind::PartOf if self.any_storey() => format!("part of a storey{val}{card}"),
            Kind::PartOf => {
                let pt = if self.part_type.is_any() { String::new() } else { format!(" ({})", self.part_type.describe()) };
                format!("part of {nm}{pt}{}{val}{card}", if st.is_empty() { String::new() } else { format!(" by {st}") })
            }
        }
    }

    /// "Part of" without a relation and a type: the element is on a level
    fn any_storey(&self) -> bool {
        self.set.is_any() && self.name.is_any() && self.part_type.is_any()
    }

    /// the names of the wholes the element is part of (the type, for one without a name)
    fn wholes<'a>(&self, e: &'a Element) -> Vec<&'a str> {
        let storey = e.storey.trim();
        if self.any_storey() {
            return if storey.is_empty() { Vec::new() } else { vec![storey] };
        }
        let mut out = Vec::new();
        let (mut contained, mut not_level) = (false, false);
        for p in e.props.iter().filter(|p| &*p.group == PART_OF) {
            let (ty, pt, name) = whole(&p.value);
            // without a storey the reader takes the name of the direct parent as the level: that is not a storey
            // a room is on a storey itself; a building or a site is not
            contained |= &*p.name == REL_CONTAINED && !(self.set.is_any() && ty.eq_ignore_ascii_case("IfcSpace"));
            not_level |= matches!(&*p.name, REL_CONTAINED | "IfcRelAggregates" | "IfcRelNests") && name == storey;
            if self.set.matches(&p.name) && entity_matches(&self.name, ty) && self.part_type.matches(pt) {
                out.push(if name.is_empty() { ty } else { name });
            }
        }
        // the level: every format has it, and the IFC reader writes above only the containers that are not storeys
        // ("aggregates" is taken too: many IDS files ask for the storey that way)
        // furniture in a room of the storey: on the level for a rule without a relation, but contained only in the room
        if !not_level && !contained && !storey.is_empty() && (self.set.matches(REL_CONTAINED) || self.set.matches("IfcRelAggregates")) && entity_matches(&self.name, "IfcBuildingStorey") && self.part_type.is_any() {
            out.push(storey);
        }
        out
    }

    /// what the condition asks and ManageBIM does not understand
    fn unsupported(&self) -> Option<&str> {
        [&self.set, &self.name, &self.value, &self.part_type].into_iter().find_map(|v| v.unsupported())
    }

    /// the values found on the element for this condition (without checking the value)
    fn found<'a>(&self, e: &'a Element) -> Vec<&'a str> {
        match self.kind {
            Kind::Entity => vec![e.ifc_type.as_str()],
            Kind::Attribute => {
                let mut out: Vec<&str> = Vec::new();
                for (attr, v) in [("Name", e.name.as_str()), ("GlobalId", e.guid.as_str())] {
                    if self.name.matches(attr) && !v.is_empty() {
                        out.push(v);
                    }
                }
                for p in &e.props {
                    let g = p.group.to_ascii_lowercase();
                    if (g == "element" || g == "attributes" || g == "ifc" || g == "identity data") && self.name.matches(&p.name) && !p.value.trim().is_empty() && !matches!(&*p.name, "Name" | "GlobalId") {
                        out.push(&*p.value);
                    }
                }
                out
            }
            Kind::Property => e.props.iter().filter(|p| (self.set.is_any() || self.set.matches(&p.group)) && self.name.matches(&p.name) && !p.value.trim().is_empty()).map(|p| &*p.value).collect(),
            Kind::Classification => e
                .props
                .iter()
                .filter(|p| {
                    let g = p.group.to_ascii_lowercase();
                    let n = p.name.to_ascii_lowercase();
                    (g.contains("classification") || n.contains("classification") || n.contains("uniclass") || n.contains("omniclass") || n == "assembly code")
                        && (self.set.is_any() || self.set.matches(&p.group) || self.set.matches(&p.name))
                        && !p.value.trim().is_empty()
                })
                .map(|p| &*p.value)
                .collect(),
            Kind::Material => e.props.iter().filter(|p| p.name.to_ascii_lowercase().contains("material") && !p.value.trim().is_empty()).map(|p| &*p.value).collect(),
            Kind::PartOf => self.wholes(e),
        }
    }

    /// the element meets the condition (for applicability: the type / property exists with the required value)
    pub fn holds(&self, e: &Element) -> bool {
        if self.kind == Kind::Entity {
            return entity_matches(&self.name, &e.ifc_type) && (self.value.is_any() || e.props.iter().any(|p| matches!(&*p.name, "PredefinedType" | "ObjectType") && self.value.matches(&p.value)));
        }
        self.found(e).iter().any(|v| self.value.matches(v))
    }

    /// checks a requirement; Some(reason) if the element does NOT satisfy it
    pub fn fails(&self, e: &Element) -> Option<String> {
        // also for "prohibited" and "optional": what cannot be checked does not pass
        if let Some(w) = self.unsupported() {
            return Some(format!("{} cannot be checked: {w} is not supported", self.describe_short()));
        }
        if self.kind == Kind::Entity {
            let ok = self.holds(e);
            return match (self.card, ok) {
                (Card::Prohibited, true) => Some(format!("type {} is not allowed", e.ifc_type)),
                (Card::Prohibited, false) | (_, true) => None,
                (Card::Optional, false) => None,
                (Card::Required, false) => Some(format!("type is {} - expected {}", e.ifc_type, self.describe())),
            };
        }
        let vals = self.found(e);
        let ok = vals.iter().any(|v| self.value.matches(v));
        match self.card {
            Card::Prohibited => {
                if ok {
                    Some(format!("{} must not exist (found '{}')", self.describe_short(), vals.iter().find(|v| self.value.matches(v)).copied().unwrap_or("")))
                } else {
                    None
                }
            }
            Card::Required if vals.is_empty() => Some(format!("{} is missing", self.describe_short())),
            Card::Optional if vals.is_empty() => None,
            _ if ok => None,
            _ => Some(format!("{} is '{}' - expected {}", self.describe_short(), vals[0], self.value.describe())),
        }
    }

    fn describe_short(&self) -> String {
        let f = Facet { value: Value::Any, card: Card::Required, ..self.clone() };
        f.describe()
    }
}

/// IFCWALL = IfcWall; the names in IDS are uppercase, the ones in the model "pretty" or Revit categories
fn entity_matches(v: &Value, ty: &str) -> bool {
    match v {
        Value::Any => true,
        Value::OneOf(list) => list.iter().any(|x| x.trim().eq_ignore_ascii_case(ty.trim())),
        Value::Pattern(_) => v.matches(ty) || v.matches(&ty.to_ascii_uppercase()),
        Value::All(l) => l.iter().all(|x| entity_matches(x, ty)),
        Value::Length { .. } => v.matches(ty),
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// all must be met for the element to be checked (empty = all elements)
    #[serde(default)]
    pub applicability: Vec<Facet>,
    /// all must be satisfied
    #[serde(default)]
    pub requirements: Vec<Facet>,
    /// where it comes from (the IDS file), for display
    #[serde(default)]
    pub source: String,
    /// how many applicable elements the specification expects (IDS `minOccurs` / `maxOccurs` of the applicability):
    /// 0 / unbounded = optional, 1 = required (must cover something), max 0 = prohibited
    #[serde(default)]
    pub min_occurs: u32,
    #[serde(default)]
    pub max_occurs: Option<u32>,
    /// the IFC versions the specification is written for (IDS `ifcVersion`); empty = any
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ifc_versions: Vec<String>,
}

fn yes() -> bool {
    true
}

impl Rule {
    pub fn new(name: &str) -> Rule {
        Rule { name: name.into(), description: String::new(), enabled: true, applicability: Vec::new(), requirements: Vec::new(), source: String::new(), min_occurs: 0, max_occurs: None, ifc_versions: Vec::new() }
    }
    pub fn applies(&self, e: &Element) -> bool {
        self.applicability.iter().all(|f| f.holds(e))
    }
    /// the reasons the element does not satisfy the rule (empty = OK)
    pub fn check(&self, e: &Element) -> Vec<String> {
        self.requirements.iter().filter_map(|f| f.fails(e)).collect()
    }
    pub fn applies_text(&self) -> String {
        if self.applicability.is_empty() { "all elements".into() } else { self.applicability.iter().map(|f| f.describe()).collect::<Vec<_>>().join(" and ") }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RuleResult {
    pub checked: usize,
    pub failed: Vec<(ElemId, String)>,
    /// a failure of the specification itself (it covers too few / too many elements)
    pub note: String,
    /// models in an IFC version the specification is not written for: checked all the same, but said
    pub version_note: String,
}

/// IFC2X3 / IFC4 / IFC4X3 of a schema name (IFC4X3_ADD2, IFC2X3_TC1, ...): the additions do not matter here
fn ifc_version(s: &str) -> String {
    s.trim().to_ascii_uppercase().split('_').next().unwrap_or("").to_string()
}

/// the IFC version of a model read from an IFC file (a .rvt is read through IFC, but is not one)
fn model_version(m: &Model) -> Option<String> {
    if m.path.to_ascii_lowercase().ends_with(".rvt") {
        return None;
    }
    m.info.iter().find(|(k, _)| k == "Schema").map(|(_, v)| ifc_version(v)).filter(|v| v.starts_with("IFC"))
}

impl RuleResult {
    pub fn passed(&self) -> usize {
        self.checked - self.failed.len()
    }
}

/// Runs the active rules on the given models. The result has one entry for each rule
/// (and for the inactive ones: empty).
pub fn run(rules: &[Rule], models: &[(usize, &Model)]) -> Vec<RuleResult> {
    use rayon::prelude::*;
    rules
        .par_iter()
        .map(|r| {
            let mut res = RuleResult::default();
            if !r.enabled {
                return res;
            }
            if !r.ifc_versions.is_empty() {
                let other: Vec<String> = models.iter().filter_map(|(_, m)| model_version(m).filter(|v| !r.ifc_versions.iter().any(|x| ifc_version(x) == *v)).map(|v| format!("{} ({v})", m.name))).collect();
                if !other.is_empty() {
                    res.version_note = format!("Written for {}, not for the IFC version of: {}", r.ifc_versions.join(" / "), other.join(", "));
                }
            }
            // the "unique" requirements: value -> the elements that have it (second pass, after we know them all)
            let uniq: Vec<&Facet> = r.requirements.iter().filter(|f| f.unique && f.kind != Kind::Entity).collect();
            let mut seen: Vec<std::collections::HashMap<String, Vec<ElemId>>> = vec![Default::default(); uniq.len()];
            let mut fails: std::collections::BTreeMap<ElemId, Vec<String>> = Default::default();
            let mut applicable: Vec<ElemId> = Vec::new();
            for (mi, m) in models {
                for (ei, e) in m.elements.iter().enumerate() {
                    // point clouds / elements without data are not checked
                    if e.tri_count == 0 && e.props.is_empty() {
                        continue;
                    }
                    if !r.applies(e) {
                        continue;
                    }
                    let id = ElemId { m: *mi as u32, e: ei as u32 };
                    res.checked += 1;
                    applicable.push(id);
                    let why = r.check(e);
                    if !why.is_empty() {
                        fails.entry(id).or_default().extend(why);
                    }
                    for (k, f) in uniq.iter().enumerate() {
                        if let Some(v) = f.found(e).first() {
                            seen[k].entry(v.trim().to_string()).or_default().push(id);
                        }
                    }
                }
            }
            for (k, f) in uniq.iter().enumerate() {
                for (v, ids) in &seen[k] {
                    if ids.len() > 1 {
                        for id in ids {
                            fails.entry(*id).or_default().push(format!("{} '{v}' is not unique ({} elements have it)", f.describe_short(), ids.len()));
                        }
                    }
                }
            }
            res.failed = fails.into_iter().map(|(id, w)| (id, w.join("; "))).collect();
            // the specification itself: how many elements it covers
            if (res.checked as u64) < r.min_occurs as u64 {
                res.note = format!("The specification expects at least {} applicable element(s), the models have {}", r.min_occurs, res.checked);
            }
            if let Some(mx) = r.max_occurs.filter(|mx| res.checked as u64 > *mx as u64) {
                res.note = format!("The specification allows at most {mx} applicable element(s), the models have {}", res.checked);
                if mx == 0 {
                    // prohibited: every element it applies to is a failure
                    res.failed = applicable.into_iter().map(|id| (id, "elements like this are not allowed".to_string())).collect();
                }
            }
            res
        })
        .collect()
}

/// Ready-made rules, useful on any model.
pub fn starter_rules() -> Vec<Rule> {
    let mut a = Rule::new("Every element has a name");
    a.requirements.push(Facet::attribute("Name", Value::Any));
    let mut b = Rule::new("Walls have a fire rating");
    b.applicability.push(Facet::entity(&["IfcWall", "IfcWallStandardCase", "Walls"]));
    b.requirements.push(Facet { kind: Kind::Property, set: Value::Any, name: Value::OneOf(vec!["FireRating".into(), "Fire Rating".into()]), value: Value::Any, card: Card::Required, ..Default::default() });
    let mut c = Rule::new("Doors have IsExternal");
    c.applicability.push(Facet::entity(&["IfcDoor", "Doors"]));
    c.requirements.push(Facet::property("Pset_DoorCommon", "IsExternal", Value::OneOf(vec!["TRUE".into(), "FALSE".into()])));
    vec![a, b, c]
}

// ===================================================================== IDS 1.0

fn local(n: &str) -> &str {
    n.rsplit(':').next().unwrap_or(n)
}

fn kid<'a>(n: &'a crate::e57::Node, name: &str) -> Option<&'a crate::e57::Node> {
    n.kids.iter().find(|k| local(&k.name) == name)
}

/// <xs:restriction>: every kind of restriction in it counts, and what is not understood is kept as `Unsupported`
fn ids_restriction(r: &crate::e57::Node) -> Value {
    let (mut enums, mut patterns) = (Vec::new(), Vec::new());
    let (mut lo, mut hi) = (None, None);
    let (mut len_min, mut len_max, mut total, mut fraction) = (None, None, None, None);
    let mut unknown = Vec::new();
    for k in &r.kids {
        let name = local(&k.name);
        let v = k.attr("value").unwrap_or("").to_string();
        let number = v.trim().parse::<f64>().ok();
        let count = v.trim().parse::<usize>().ok();
        match name {
            "annotation" => {}
            "enumeration" => enums.push(v),
            "pattern" => patterns.push(v),
            "minInclusive" if number.is_some() => lo = number.map(|a| (a, false)),
            "minExclusive" if number.is_some() => lo = number.map(|a| (a, true)),
            "maxInclusive" if number.is_some() => hi = number.map(|b| (b, false)),
            "maxExclusive" if number.is_some() => hi = number.map(|b| (b, true)),
            "length" if count.is_some() => (len_min, len_max) = (count, count),
            "minLength" if count.is_some() => len_min = count,
            "maxLength" if count.is_some() => len_max = count,
            "totalDigits" if count.is_some() => total = count,
            "fractionDigits" if count.is_some() => fraction = count,
            // the values are compared without the spaces around them: nothing more to ask from the other restrictions
            "whiteSpace" if v.trim() == "collapse" && r.kids.iter().any(|k| !matches!(local(&k.name), "whiteSpace" | "annotation")) => {}
            // whiteSpace alone, a limit that is not a number (a date), ...: it must not pass unnoticed
            _ => unknown.push(Value::Unsupported(format!("<{name}>"))),
        }
    }
    let mut all = Vec::new();
    if !enums.is_empty() {
        all.push(Value::OneOf(enums));
    }
    // several patterns: one of them is enough; ".*" = any value
    if !patterns.is_empty() && !patterns.iter().any(|p| p == ".*") {
        all.push(Value::Pattern(if patterns.len() == 1 { patterns.remove(0) } else { patterns.iter().map(|p| format!("({p})")).collect::<Vec<_>>().join("|") }));
    }
    if lo.is_some() || hi.is_some() {
        let inclusive = |b: Option<(f64, bool)>| b.is_none_or(|(_, ex)| !ex);
        all.push(if inclusive(lo) && inclusive(hi) { Value::Range { min: lo.map(|a| a.0), max: hi.map(|b| b.0) } } else { Value::Bounds { min: lo, max: hi } });
    }
    if len_min.is_some() || len_max.is_some() {
        all.push(Value::Length { min: len_min, max: len_max });
    }
    if total.is_some() || fraction.is_some() {
        all.push(Value::Digits { total, fraction });
    }
    all.extend(unknown);
    match all.len() {
        0 => Value::Any,
        1 => all.remove(0),
        _ => Value::All(all),
    }
}

/// <ids:simpleValue> or <xs:restriction> (enumeration / pattern / min / max)
fn ids_value(n: Option<&crate::e57::Node>) -> Value {
    let Some(n) = n else { return Value::Any };
    if let Some(s) = kid(n, "simpleValue") {
        return Value::OneOf(vec![s.text.trim().to_string()]);
    }
    if let Some(r) = kid(n, "restriction") {
        return ids_restriction(r);
    }
    let t = n.text.trim();
    if t.is_empty() { Value::Any } else { Value::OneOf(vec![t.to_string()]) }
}

fn ids_card(n: &crate::e57::Node) -> Card {
    match n.attr("cardinality").map(|s| s.trim().to_ascii_lowercase()) {
        Some(c) if c == "optional" => Card::Optional,
        Some(c) if c == "prohibited" => Card::Prohibited,
        Some(_) => Card::Required,
        // IDS 0.9: minOccurs / maxOccurs
        None => match (n.attr("minOccurs"), n.attr("maxOccurs")) {
            (_, Some("0")) => Card::Prohibited,
            (Some("0"), _) => Card::Optional,
            _ => Card::Required,
        },
    }
}

fn ids_facet(n: &crate::e57::Node) -> Option<Facet> {
    let card = ids_card(n);
    Some(match local(&n.name) {
        "entity" => Facet { kind: Kind::Entity, name: ids_value(kid(n, "name")), value: ids_value(kid(n, "predefinedType")), set: Value::Any, card, ..Default::default() },
        "attribute" => Facet { kind: Kind::Attribute, name: ids_value(kid(n, "name")), value: ids_value(kid(n, "value")), set: Value::Any, card, ..Default::default() },
        "property" => Facet { kind: Kind::Property, set: ids_value(kid(n, "propertySet")), name: ids_value(kid(n, "baseName").or_else(|| kid(n, "name"))), value: ids_value(kid(n, "value")), card, ..Default::default() },
        "classification" => Facet { kind: Kind::Classification, set: ids_value(kid(n, "system")), name: Value::Any, value: ids_value(kid(n, "value")), card, ..Default::default() },
        "material" => Facet { kind: Kind::Material, set: Value::Any, name: Value::Any, value: ids_value(kid(n, "value")), card, ..Default::default() },
        "partOf" => {
            let entity = kid(n, "entity");
            // any type of whole = any IFC entity (an empty condition means "on a level")
            let name = match ids_value(entity.and_then(|e| kid(e, "name"))) {
                Value::Any => Value::Pattern("IFC.*".into()),
                v => v,
            };
            let relation = n.attr("relation").unwrap_or("").trim().to_ascii_uppercase();
            let set = if relation.is_empty() {
                // the reader does not keep what is above the storeys
                let above = ["IFCBUILDING", "IFCSITE", "IFCPROJECT"].into_iter().find(|t| !matches!(name, Value::Pattern(_)) && name.matches(t));
                above.map_or(Value::Any, |t| Value::Unsupported(format!("partOf {t} without a relation")))
            } else {
                // IDS 0.9 had the two halves of the last relation on their own
                RELATIONS.iter().find(|(_, x)| *x == relation || x.split(' ').any(|h| h == relation)).map_or_else(|| Value::Unsupported(format!("partOf {relation}")), |(m, _)| Value::one(m))
            };
            Facet { kind: Kind::PartOf, name, set, part_type: ids_value(entity.and_then(|e| kid(e, "predefinedType"))), card, ..Default::default() }
        }
        _ => return None,
    })
}

/// Reads an IDS file. Returns the rules and the warnings (unsupported conditions, e.g. partOf).
pub fn parse_ids(xml: &str, source: &str) -> Result<(Vec<Rule>, Vec<String>), String> {
    let root = crate::e57::parse_xml(xml.trim_start_matches('\u{feff}')).map_err(|_| "This is not a valid IDS (XML) file.".to_string())?;
    if local(&root.name) != "ids" {
        return Err(format!("This is not an IDS file (root element <{}>).", root.name));
    }
    let specs = kid(&root, "specifications").ok_or("The IDS file has no <specifications>.")?;
    let mut rules = Vec::new();
    let mut warn = Vec::new();
    for (i, s) in specs.kids.iter().filter(|k| local(&k.name) == "specification").enumerate() {
        let mut r = Rule::new(s.attr("name").filter(|n| !n.trim().is_empty()).unwrap_or(&format!("Specification {}", i + 1)));
        r.description = s.attr("description").or(s.attr("instructions")).unwrap_or("").to_string();
        r.source = source.to_string();
        r.ifc_versions = s.attr("ifcVersion").unwrap_or("").split_whitespace().map(|v| v.to_string()).collect();
        for (part, dst) in [("applicability", 0), ("requirements", 1)] {
            let Some(p) = kid(s, part) else { continue };
            for f in &p.kids {
                match ids_facet(f) {
                    Some(fc) => {
                        if dst == 0 {
                            r.applicability.push(fc);
                        } else {
                            r.requirements.push(fc);
                        }
                    }
                    None => warn.push(format!("{}: <{}> is not checked yet (ignored)", r.name, local(&f.name))),
                }
            }
        }
        for f in r.applicability.iter().chain(&r.requirements) {
            if let Some(w) = f.unsupported() {
                warn.push(format!("{}: {w} is not understood - the requirement cannot be met", r.name));
            }
        }
        if let Some(a) = kid(s, "applicability") {
            r.min_occurs = a.attr("minOccurs").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            r.max_occurs = a.attr("maxOccurs").and_then(|v| v.trim().parse().ok());
        }
        // "any IFC entity" (this is how we write the rules without conditions) = no conditions
        if r.applicability.len() == 1 && r.applicability[0].kind == Kind::Entity && r.applicability[0].name == Value::Pattern("IFC.*".into()) && r.applicability[0].value.is_any() {
            r.applicability.clear();
        }
        rules.push(r);
    }
    if rules.is_empty() {
        return Err("The IDS file contains no specifications.".into());
    }
    Ok((rules, warn))
}

// ===================================================================== XSD regular expressions (subset)

/// Minimal XSD regular expression (no dependencies): letters, `.`, classes `[a-z]` / `[^..]`, `\d \w \s \D \W \S`,
/// groups `( )`, alternatives `|`, quantifiers `* + ? {n} {n,} {n,m}`. Anchored to the whole text (as in XSD).
pub struct Pattern {
    node: Re,
}

#[derive(Debug, Clone)]
enum Re {
    Char(char),
    Any,
    Class(Vec<(char, char)>, bool),
    Seq(Vec<Re>),
    Alt(Vec<Re>),
    Rep(Box<Re>, usize, usize),
}

impl Pattern {
    pub fn new(p: &str) -> Result<Pattern, String> {
        let cs: Vec<char> = p.chars().collect();
        let mut i = 0;
        let node = parse_alt(&cs, &mut i)?;
        if i != cs.len() {
            return Err(format!("bad pattern near position {i}"));
        }
        Ok(Pattern { node })
    }
    pub fn is_match(&self, s: &str) -> bool {
        let cs: Vec<char> = s.chars().collect();
        let steps = std::cell::Cell::new(0usize);
        m(&self.node, &cs, 0, &mut |j| j == cs.len(), &steps)
    }
}

fn parse_alt(c: &[char], i: &mut usize) -> Result<Re, String> {
    let mut alts = vec![parse_seq(c, i)?];
    while *i < c.len() && c[*i] == '|' {
        *i += 1;
        alts.push(parse_seq(c, i)?);
    }
    Ok(if alts.len() == 1 { alts.pop().unwrap() } else { Re::Alt(alts) })
}

fn parse_seq(c: &[char], i: &mut usize) -> Result<Re, String> {
    let mut v = Vec::new();
    while *i < c.len() && c[*i] != '|' && c[*i] != ')' {
        let mut atom = match c[*i] {
            '(' => {
                *i += 1;
                if c.get(*i) == Some(&'?') && c.get(*i + 1) == Some(&':') {
                    *i += 2;
                }
                let a = parse_alt(c, i)?;
                if c.get(*i) != Some(&')') {
                    return Err("missing )".into());
                }
                *i += 1;
                a
            }
            '[' => parse_class(c, i)?,
            '.' => {
                *i += 1;
                Re::Any
            }
            '\\' => {
                *i += 1;
                let e = *c.get(*i).ok_or("pattern ends with \\")?;
                *i += 1;
                escape(e)
            }
            ch => {
                *i += 1;
                Re::Char(ch)
            }
        };
        // quantifiers
        while *i < c.len() {
            let (lo, hi) = match c[*i] {
                '*' => (0, usize::MAX),
                '+' => (1, usize::MAX),
                '?' => (0, 1),
                '{' => {
                    let end = c[*i..].iter().position(|&x| x == '}').ok_or("missing }")? + *i;
                    let body: String = c[*i + 1..end].iter().collect();
                    let mut parts = body.splitn(2, ',');
                    let lo: usize = parts.next().unwrap_or("").trim().parse().map_err(|_| "bad {n,m}")?;
                    let hi = match parts.next() {
                        None => lo,
                        Some(t) if t.trim().is_empty() => usize::MAX,
                        Some(t) => t.trim().parse().map_err(|_| "bad {n,m}")?,
                    };
                    *i = end;
                    (lo, hi)
                }
                _ => break,
            };
            *i += 1;
            atom = Re::Rep(Box::new(atom), lo, hi);
        }
        v.push(atom);
    }
    Ok(if v.len() == 1 { v.pop().unwrap() } else { Re::Seq(v) })
}

fn escape(e: char) -> Re {
    let d = vec![('0', '9')];
    let w = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    let s = vec![(' ', ' '), ('\t', '\t'), ('\n', '\n'), ('\r', '\r')];
    match e {
        'd' => Re::Class(d, false),
        'D' => Re::Class(d, true),
        'w' => Re::Class(w, false),
        'W' => Re::Class(w, true),
        's' => Re::Class(s, false),
        'S' => Re::Class(s, true),
        'n' => Re::Char('\n'),
        't' => Re::Char('\t'),
        other => Re::Char(other),
    }
}

fn parse_class(c: &[char], i: &mut usize) -> Result<Re, String> {
    *i += 1;
    let neg = c.get(*i) == Some(&'^');
    if neg {
        *i += 1;
    }
    let mut ranges = Vec::new();
    let mut first = true;
    while *i < c.len() && (c[*i] != ']' || first) {
        first = false;
        let mut a = c[*i];
        *i += 1;
        if a == '\\' {
            let e = *c.get(*i).ok_or("bad class")?;
            *i += 1;
            match escape(e) {
                Re::Class(r, false) => {
                    ranges.extend(r);
                    continue;
                }
                Re::Char(ch) => a = ch,
                _ => continue,
            }
        }
        if c.get(*i) == Some(&'-') && c.get(*i + 1).map(|&x| x != ']').unwrap_or(false) {
            let b = c[*i + 1];
            *i += 2;
            ranges.push((a, b));
        } else {
            ranges.push((a, a));
        }
    }
    if c.get(*i) != Some(&']') {
        return Err("missing ]".into());
    }
    *i += 1;
    Ok(Re::Class(ranges, neg))
}

/// matching with backtracking in the "continuation" style; `steps` stops the pathological expressions
fn m(re: &Re, s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool, steps: &std::cell::Cell<usize>) -> bool {
    steps.set(steps.get() + 1);
    if steps.get() > 200_000 {
        return false;
    }
    match re {
        Re::Char(c) => i < s.len() && s[i] == *c && k(i + 1),
        Re::Any => i < s.len() && s[i] != '\n' && k(i + 1),
        Re::Class(r, neg) => i < s.len() && (r.iter().any(|(a, b)| s[i] >= *a && s[i] <= *b) != *neg) && k(i + 1),
        Re::Seq(v) => seq(v, s, i, k, steps),
        Re::Alt(v) => v.iter().any(|a| m(a, s, i, k, steps)),
        Re::Rep(a, lo, hi) => rep(a, *lo, *hi, s, i, k, steps),
    }
}

fn seq(v: &[Re], s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool, steps: &std::cell::Cell<usize>) -> bool {
    match v.split_first() {
        None => k(i),
        Some((h, t)) => m(h, s, i, &mut |j| seq(t, s, j, k, steps), steps),
    }
}

fn rep(a: &Re, lo: usize, hi: usize, s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool, steps: &std::cell::Cell<usize>) -> bool {
    // greedy: we try one more repetition (that consumes something), then the continuation
    if hi > 0 {
        let nhi = if hi == usize::MAX { hi } else { hi - 1 };
        if m(a, s, i, &mut |j| j != i && rep(a, lo.saturating_sub(1), nhi, s, j, k, steps), steps) {
            return true;
        }
    }
    lo == 0 && k(i)
}

// ===================================================================== IDS 1.0: export

fn x(s: &str) -> String {
    crate::xml::escape(s)
}

/// <ids:simpleValue> or <xs:restriction> for a restriction; `upper` = IFC entity names (uppercase)
fn ids_value_xml(v: &Value, upper: bool) -> String {
    if let Value::OneOf(l) = v {
        if l.len() == 1 {
            let t = l[0].trim();
            return format!("<ids:simpleValue>{}</ids:simpleValue>", if upper { x(&t.to_ascii_uppercase()) } else { x(t) });
        }
    }
    let (base, inner) = restriction_xml(v, upper);
    format!("<xs:restriction base=\"{base}\">{inner}</xs:restriction>")
}

/// (the base type, the restrictions) of an <xs:restriction>
fn restriction_xml(v: &Value, upper: bool) -> (&'static str, String) {
    let one = |name: &str, value: String| format!("<xs:{name} value=\"{value}\"/>");
    let opt = |name: &str, value: Option<String>| value.map(|v| one(name, v)).unwrap_or_default();
    let ends = |ex: bool| if ex { "Exclusive" } else { "Inclusive" };
    match v {
        Value::Any => ("xs:string", one("pattern", ".*".into())),
        Value::OneOf(l) => ("xs:string", l.iter().map(|s| one("enumeration", if upper { x(&s.trim().to_ascii_uppercase()) } else { x(s.trim()) })).collect()),
        Value::Pattern(p) => ("xs:string", one("pattern", x(p))),
        Value::Range { min, max } => ("xs:double", opt("minInclusive", min.map(|a| a.to_string())) + opt("maxInclusive", max.map(|b| b.to_string())).as_str()),
        Value::Bounds { min, max } => (
            "xs:double",
            min.map(|(a, ex)| one(&format!("min{}", ends(ex)), a.to_string())).unwrap_or_default() + max.map(|(b, ex)| one(&format!("max{}", ends(ex)), b.to_string())).unwrap_or_default().as_str(),
        ),
        Value::Length { min, max } => ("xs:string", opt("minLength", min.map(|a| a.to_string())) + opt("maxLength", max.map(|b| b.to_string())).as_str()),
        // only a decimal has digits to count
        Value::Digits { total, fraction } => ("xs:decimal", opt("totalDigits", total.map(|n| n.to_string())) + opt("fractionDigits", fraction.map(|n| n.to_string())).as_str()),
        Value::All(l) => {
            let parts: Vec<_> = l.iter().map(|v| restriction_xml(v, upper)).collect();
            let base = ["xs:decimal", "xs:double"].into_iter().find(|b| parts.iter().any(|p| p.0 == *b)).unwrap_or("xs:string");
            (base, parts.into_iter().map(|p| p.1).collect())
        }
        Value::Unsupported(w) => ("xs:string", one("pattern", x(&format!("(not supported by ManageBIM: {w})")))),
    }
}

fn ids_facet_xml(f: &Facet, requirement: bool) -> String {
    let card = if requirement && f.kind != Kind::Entity {
        format!(
            " cardinality=\"{}\"",
            match f.card {
                Card::Required => "required",
                Card::Optional => "optional",
                Card::Prohibited => "prohibited",
            }
        )
    } else {
        String::new()
    };
    let val = |tag: &str, v: &Value, upper: bool| if v.is_any() { String::new() } else { format!("<ids:{tag}>{}</ids:{tag}>", ids_value_xml(v, upper)) };
    match f.kind {
        Kind::Entity => format!("<ids:entity><ids:name>{}</ids:name>{}</ids:entity>", ids_value_xml(&f.name, true), val("predefinedType", &f.value, true)),
        Kind::Attribute => format!("<ids:attribute{card}><ids:name>{}</ids:name>{}</ids:attribute>", ids_value_xml(&f.name, false), val("value", &f.value, false)),
        Kind::Property => format!(
            "<ids:property{card}><ids:propertySet>{}</ids:propertySet><ids:baseName>{}</ids:baseName>{}</ids:property>",
            ids_value_xml(&f.set, false),
            ids_value_xml(&f.name, false),
            val("value", &f.value, false)
        ),
        Kind::Classification => format!("<ids:classification{card}>{}{}</ids:classification>", val("value", &f.value, false), val("system", &f.set, false)),
        Kind::Material => format!("<ids:material{card}>{}</ids:material>", val("value", &f.value, false)),
        Kind::PartOf if f.any_storey() => format!("<ids:partOf{card} relation=\"IFCRELCONTAINEDINSPATIALSTRUCTURE\"><ids:entity><ids:name><ids:simpleValue>IFCBUILDINGSTOREY</ids:simpleValue></ids:name></ids:entity></ids:partOf>"),
        Kind::PartOf => {
            // no relation attribute = any relation
            let rel = RELATIONS.iter().find(|(m, _)| !f.set.is_any() && f.set.matches(m)).map(|(_, x)| format!(" relation=\"{x}\"")).unwrap_or_default();
            format!("<ids:partOf{card}{rel}><ids:entity><ids:name>{}</ids:name>{}</ids:entity></ids:partOf>", ids_value_xml(&f.name, true), val("predefinedType", &f.part_type, true))
        }
    }
}

/// The rules as a buildingSMART IDS 1.0 file (opens in Solibri, BIMcollab Zoom, usBIM, ifctester...).
/// The "unique" requirements do not exist in IDS: they are noted in the specification description.
pub fn write_ids(rules: &[Rule], title: &str, date: &str) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ids:ids xmlns:ids=\"http://standards.buildingsmart.org/IDS\" xmlns:xs=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"http://standards.buildingsmart.org/IDS http://standards.buildingsmart.org/IDS/1.0/ids.xsd\">\n");
    s.push_str(&format!("  <ids:info>\n    <ids:title>{}</ids:title>\n    <ids:date>{}</ids:date>\n    <ids:description>Exported from ManageBIM Model Checker</ids:description>\n  </ids:info>\n  <ids:specifications>\n", x(title), x(date.get(..10).unwrap_or(date))));
    for r in rules {
        let mut desc = r.description.clone();
        let uniq: Vec<String> = r.requirements.iter().filter(|f| f.unique).map(|f| f.describe()).collect();
        if !uniq.is_empty() {
            if !desc.is_empty() {
                desc.push_str(" | ");
            }
            desc.push_str(&format!("Unique values (ManageBIM): {}", uniq.join("; ")));
        }
        s.push_str(&format!("    <ids:specification name=\"{}\" ifcVersion=\"{}\"{}>\n", x(&r.name), if r.ifc_versions.is_empty() { "IFC2X3 IFC4 IFC4X3_ADD2".to_string() } else { x(&r.ifc_versions.join(" ")) }, if desc.is_empty() { String::new() } else { format!(" description=\"{}\"", x(&desc)) }));
        s.push_str(&format!("      <ids:applicability minOccurs=\"{}\" maxOccurs=\"{}\">\n", r.min_occurs, r.max_occurs.map(|m| m.to_string()).unwrap_or_else(|| "unbounded".into())));
        if r.applicability.is_empty() {
            // IDS requires at least one condition: "any element" = any entity
            s.push_str("        <ids:entity><ids:name><xs:restriction base=\"xs:string\"><xs:pattern value=\"IFC.*\"/></xs:restriction></ids:name></ids:entity>\n");
        }
        for f in &r.applicability {
            s.push_str(&format!("        {}\n", ids_facet_xml(f, false)));
        }
        s.push_str("      </ids:applicability>\n      <ids:requirements>\n");
        for f in &r.requirements {
            s.push_str(&format!("        {}\n", ids_facet_xml(f, true)));
        }
        s.push_str("      </ids:requirements>\n    </ids:specification>\n");
    }
    s.push_str("  </ids:specifications>\n</ids:ids>\n");
    s
}

// ====================================================================== quick checks (without IDS)

/// A quick check of the model quality, without rules: name, description, result.
pub struct QuickCheck {
    pub name: &'static str,
    pub about: &'static str,
    pub result: RuleResult,
}

/// the spatial / organizational types do not need a level, material, geometry
fn is_spatial(t: &str) -> bool {
    let t = t.to_lowercase();
    ["ifcproject", "ifcsite", "ifcbuilding", "ifcbuildingstorey", "ifcspace", "ifczone", "ifcgroup", "ifcsystem", "ifcopening", "ifcannotation", "ifcgrid", "ifcvirtual"].iter().any(|k| t.starts_with(k))
}

/// Quality checks without IDS, on all models (not applied to point clouds):
/// no level, no name, no classification, no material, no geometry, degenerate geometry,
/// duplicates (same type and same geometry in the same place), duplicated GUID.
pub fn quick_checks(models: &[(usize, &Model)]) -> Vec<QuickCheck> {
    use std::collections::HashMap;
    let mut no_level = RuleResult::default();
    let mut no_name = RuleResult::default();
    let mut no_class = RuleResult::default();
    let mut no_mat = RuleResult::default();
    let mut no_geom = RuleResult::default();
    let mut tiny = RuleResult::default();
    let mut dups = RuleResult::default();
    let mut guid = RuleResult::default();
    for (mi, m) in models {
        if m.cloud.is_some() {
            continue;
        }
        let mut by_guid: HashMap<&str, Vec<u32>> = HashMap::new();
        // the duplicate key: type + triangle count + aabb rounded to mm
        let mut by_shape: HashMap<(String, u32, [i64; 6]), Vec<u32>> = HashMap::new();
        // the lines / texts of a drawing (DWG / DXF) are annotation, not building elements
        let drawing: std::collections::HashSet<u32> = m.lines.as_ref().map(|l| l.groups.iter().map(|g| g.0).chain(l.texts.iter().map(|t| t.elem)).collect()).unwrap_or_default();
        for (ei, e) in m.elements.iter().enumerate() {
            let id = ElemId { m: *mi as u32, e: ei as u32 };
            if !e.guid.is_empty() {
                by_guid.entry(e.guid.as_str()).or_default().push(ei as u32);
            }
            if is_spatial(&e.ifc_type) || (e.tri_count == 0 && drawing.contains(&(ei as u32))) {
                continue;
            }
            let has = |f: &dyn Fn(&crate::model::Prop) -> bool| e.props.iter().any(|p| f(p) && !p.value.trim().is_empty());
            no_level.checked += 1;
            if e.storey.trim().is_empty() && !has(&|p| p.name.eq_ignore_ascii_case("Level") || p.name.eq_ignore_ascii_case("Storey")) {
                no_level.failed.push((id, "No level / storey".into()));
            }
            no_name.checked += 1;
            let n = e.name.trim();
            if n.is_empty() || n.eq_ignore_ascii_case(&e.ifc_type) || n.chars().all(|c| c.is_ascii_digit()) {
                no_name.failed.push((id, if n.is_empty() { "Empty name".into() } else { format!("Generic name \"{n}\"") }));
            }
            no_class.checked += 1;
            if !has(&|p| p.group.to_lowercase().contains("classification") || p.name.to_lowercase().contains("classification") || p.name.eq_ignore_ascii_case("Uniclass") || p.name.eq_ignore_ascii_case("OmniClass") || p.name.eq_ignore_ascii_case("Assembly Code")) {
                no_class.failed.push((id, "No classification".into()));
            }
            no_geom.checked += 1;
            if e.tri_count == 0 {
                no_geom.failed.push((id, "No geometry".into()));
                continue;
            }
            no_mat.checked += 1;
            if !has(&|p| p.group.to_lowercase().contains("material") || p.name.to_lowercase().contains("material")) {
                no_mat.failed.push((id, "No material".into()));
            }
            tiny.checked += 1;
            let s = e.aabb.size();
            if s.max_element() < 0.002 {
                tiny.failed.push((id, format!("Degenerate geometry ({:.1} mm)", s.max_element() * 1000.0)));
            }
            dups.checked += 1;
            let r = |v: f32| (v as f64 * 1000.0).round() as i64;
            let k = (e.ifc_type.clone(), e.tri_count, [r(e.aabb.min.x), r(e.aabb.min.y), r(e.aabb.min.z), r(e.aabb.max.x), r(e.aabb.max.y), r(e.aabb.max.z)]);
            by_shape.entry(k).or_default().push(ei as u32);
        }
        for v in by_shape.values().filter(|v| v.len() > 1) {
            for &e in v {
                dups.failed.push((ElemId { m: *mi as u32, e }, format!("Duplicate: {} identical elements in the same place", v.len())));
            }
        }
        guid.checked += m.elements.len();
        for (g, v) in by_guid.iter().filter(|(_, v)| v.len() > 1) {
            for &e in v {
                guid.failed.push((ElemId { m: *mi as u32, e }, format!("GUID {g} used {} times", v.len())));
            }
        }
    }
    for r in [&mut dups, &mut guid] {
        r.failed.sort_by_key(|f| f.0);
    }
    vec![
        QuickCheck { name: "Without level", about: "Elements not assigned to a level / storey", result: no_level },
        QuickCheck { name: "Without name", about: "Empty, numeric-only or generic names (same as the IFC type)", result: no_name },
        QuickCheck { name: "Without classification", about: "No Uniclass / OmniClass / other classification", result: no_class },
        QuickCheck { name: "Without material", about: "Elements with geometry but no material", result: no_mat },
        QuickCheck { name: "Without geometry", about: "Building elements with no 3D geometry", result: no_geom },
        QuickCheck { name: "Degenerate geometry", about: "Elements smaller than 2 mm", result: tiny },
        QuickCheck { name: "Duplicates", about: "Same type and identical geometry in the same place (copied twice)", result: dups },
        QuickCheck { name: "Duplicate GUID", about: "The same IFC GlobalId on more than one element in a model", result: guid },
    ]
}
