//! Technical recommendations for resolving ONE clash: which element gives way, how
//! (reroute around / under / over, offset with 45° fittings, flatten a duct) or where a
//! penetration goes through a wall / slab (opening or sleeve size, fire stopping,
//! structural checks) - with the numbers taken from the two elements' geometry and
//! properties (FireRating, LoadBearing, ConcreteClass, System).
//!
//! The rules are common coordination practice; the clearances are defaults (see
//! [`Clearances`]) to be checked against the project specification. Nothing here
//! changes the model: it is advice shown in the Clash Map and in the Dashboard report.

use crate::model::Aabb;
use glam::Vec3;

/// What an element is, for clash resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Duct,
    /// `gravity` = drainage (sanitary / soil / waste / storm): it can only fall, never rise
    Pipe {
        gravity: bool,
    },
    CableTray,
    Conduit,
    Wall,
    Slab,
    Beam,
    Column,
    Other,
}

impl Kind {
    pub fn is_mep(self) -> bool {
        matches!(
            self,
            Kind::Duct | Kind::Pipe { .. } | Kind::CableTray | Kind::Conduit
        )
    }
    fn label(self) -> &'static str {
        match self {
            Kind::Duct => "duct",
            Kind::Pipe { gravity: true } => "drainage pipe",
            Kind::Pipe { gravity: false } => "pipe",
            Kind::CableTray => "cable tray",
            Kind::Conduit => "conduit",
            Kind::Wall => "wall",
            Kind::Slab => "slab",
            Kind::Beam => "beam",
            Kind::Column => "column",
            Kind::Other => "element",
        }
    }
    /// the name in Romanian: (without the article, with the article)
    fn label_ro(self) -> (&'static str, &'static str) {
        match self {
            Kind::Duct => ("tubulatură", "tubulatura"),
            Kind::Pipe { gravity: true } => ("conductă de scurgere", "conducta de scurgere"),
            Kind::Pipe { gravity: false } => ("conductă", "conducta"),
            Kind::CableTray => ("jgheab de cabluri", "jgheabul de cabluri"),
            Kind::Conduit => ("tub de protecție", "tubul de protecție"),
            Kind::Wall => ("perete", "peretele"),
            Kind::Slab => ("placă", "placa"),
            Kind::Beam => ("grindă", "grinda"),
            Kind::Column => ("stâlp", "stâlpul"),
            Kind::Other => ("element", "elementul"),
        }
    }
    /// after "the" in English, with the article in Romanian
    fn the(self, ro: bool) -> &'static str {
        pick(ro, self.label(), self.label_ro().1)
    }
    /// who gives way between two MEP services (lower moves first): small / flexible
    /// services move, gravity drainage and large ducts keep their route
    fn mep_priority(self, cross: f32) -> u8 {
        match self {
            Kind::Pipe { gravity: true } => 5,
            Kind::Duct if cross >= 0.4 => 4,
            Kind::CableTray => 3,
            Kind::Duct => 2,
            Kind::Pipe { gravity: false } => 1,
            _ => 0,
        }
    }
}

/// Clearances (metres) used by the advice. Saved with the project (Clash Map › Project
/// clearances), so each project follows its own specification; [`DEFAULT`] otherwise.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Clearances {
    /// between services, and below a beam / slab soffit
    pub service: f32,
    /// annular gap around a pipe in a sleeve (each side)
    pub sleeve_gap: f32,
    /// around a duct / tray in a wall or slab opening (each side)
    pub opening_gap: f32,
    /// free space above a cable tray for pulling cables
    pub tray_access: f32,
}

pub const DEFAULT: Clearances = Clearances {
    service: 0.05,
    sleeve_gap: 0.025,
    opening_gap: 0.05,
    tray_access: 0.30,
};

/// The facts about one clashing element that the rules need.
#[derive(Clone, Debug)]
pub struct Facts {
    pub kind: Kind,
    pub name: String,
    pub aabb: Aabb,
    /// FireRating property (e.g. "REI 120"), empty if unknown
    pub fire: String,
    /// LoadBearing property; ConcreteClass present also counts as structural concrete
    pub load_bearing: Option<bool>,
    pub concrete: bool,
    pub steel: bool,
    pub system: String,
}

impl Facts {
    /// From the IFC type, the name, the bounding box and the properties (name, value).
    pub fn new<'a>(
        ifc_type: &str,
        name: &str,
        aabb: Aabb,
        props: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Facts {
        let (mut fire, mut load_bearing, mut concrete, mut steel, mut system, mut material) = (
            String::new(),
            None,
            false,
            false,
            String::new(),
            String::new(),
        );
        for (k, v) in props {
            match k.to_ascii_lowercase().replace([' ', '_'], "").as_str() {
                "firerating" => fire = v.trim().to_string(),
                "loadbearing" => {
                    load_bearing = Some(matches!(
                        v.trim().to_ascii_lowercase().trim_matches('.'),
                        "t" | "true" | "yes" | "1"
                    ))
                }
                "concreteclass" | "concretestrength" => concrete = !v.trim().is_empty(),
                "system" | "systemname" | "systemtype" | "systemclassification" => {
                    system = v.trim().to_string()
                }
                "material" | "structuralmaterial" => material = v.to_ascii_lowercase(),
                _ => {}
            }
        }
        let all = format!("{} {} {} {}", ifc_type, name, system, material).to_ascii_lowercase();
        concrete |= ["concrete", "beton", " rc ", "c30", "c25", "c35", "c40"]
            .iter()
            .any(|k| all.contains(k));
        steel |= [
            "steel", "otel", "ipe", "hea", "heb", "ub ", "uc ", "rhs", "shs",
        ]
        .iter()
        .any(|k| all.contains(k));
        Facts {
            kind: classify(ifc_type, name, &system),
            name: name.to_string(),
            aabb,
            fire,
            load_bearing,
            concrete,
            steel,
            system,
        }
    }

    fn size(&self) -> Vec3 {
        self.aabb.size()
    }
    fn vertical(&self) -> bool {
        let s = self.size();
        s.z > s.x.max(s.y) * 1.5
    }
    /// (width, height) of a linear element's cross-section: for a vertical riser both are
    /// horizontal; for a horizontal run the width is the smaller plan dimension
    fn cross(&self) -> (f32, f32) {
        let s = self.size();
        if self.vertical() {
            (s.x.max(s.y), s.x.min(s.y))
        } else {
            (s.x.min(s.y), s.z)
        }
    }
    /// pipe outside diameter (insulation included when it is modelled)
    fn od(&self) -> f32 {
        let (w, h) = self.cross();
        w.min(h)
    }
    /// 0 = runs along X, 1 = along Y, 2 = vertical
    fn run_axis(&self) -> usize {
        let s = self.size();
        if self.vertical() {
            2
        } else if s.x >= s.y {
            0
        } else {
            1
        }
    }
    fn structural(&self) -> bool {
        self.load_bearing.unwrap_or(false)
            || self.concrete
            || matches!(self.kind, Kind::Beam | Kind::Column)
    }
    fn fire_rated(&self) -> bool {
        let f = self.fire.trim();
        !f.is_empty()
            && f != "-"
            && !f.eq_ignore_ascii_case("none")
            && !f.eq_ignore_ascii_case("n/a")
    }
}

/// Classifies an element from its IFC type, name and system.
pub fn classify(ifc_type: &str, name: &str, system: &str) -> Kind {
    let t = ifc_type.to_ascii_lowercase();
    let n = format!("{} {}", name, system).to_ascii_lowercase();
    let gravity = [
        "sanitary",
        "soil",
        "waste",
        "drain",
        "sewer",
        "storm",
        "rain",
        "condensate",
        "canalizare",
    ]
    .iter()
    .any(|k| n.contains(k));
    if t.contains("cablecarrier")
        || n.contains("cable tray")
        || n.contains("ladder")
        || n.contains("trunking")
    {
        Kind::CableTray
    } else if t.contains("cablesegment") || n.contains("conduit") {
        Kind::Conduit
    } else if t.contains("duct")
        || (t.contains("flow") && (n.contains("duct") || n.contains(" air")))
    {
        Kind::Duct
    } else if t.contains("pipe") || (t.contains("flow") && n.contains("pipe")) {
        Kind::Pipe { gravity }
    } else if t.contains("curtainwall") {
        Kind::Other
    } else if t.contains("wall") {
        Kind::Wall
    } else if t.contains("slab") || t.contains("roof") {
        Kind::Slab
    } else if t.contains("beam") || t.contains("member") {
        Kind::Beam
    } else if t.contains("column") {
        Kind::Column
    } else {
        Kind::Other
    }
}

/// The recommendation for one clash.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advice {
    /// one line, for lists and the report
    pub summary: String,
    /// the concrete options / steps, best first
    pub actions: Vec<String>,
    /// what to verify before issuing the change
    pub checks: Vec<String>,
}

fn pick(ro: bool, en: &'static str, romanian: &'static str) -> &'static str {
    if ro {
        romanian
    } else {
        en
    }
}

/// `format!` with the English and the Romanian template side by side: the compiler checks the values of both.
macro_rules! say {
    ($ro:expr, $en:literal, $romanian:literal $($a:tt)*) => {
        if $ro { format!($romanian $($a)*) } else { format!($en $($a)*) }
    };
}

fn mm(v: f32) -> String {
    format!("{:.0} mm", (v * 1000.0).round())
}

/// rounded up to `step` millimetres
fn up(v: f32, step_mm: f32) -> f32 {
    // the small tolerance keeps f32 noise (0.15000001) from jumping to the next step
    (((v * 1000.0 / step_mm) - 1e-3).ceil() * step_mm) / 1000.0
}

/// the next standard sleeve bore (mm) that fits `need` metres
fn sleeve_size(need: f32) -> f32 {
    const BORES: [f32; 17] = [
        32.0, 40.0, 50.0, 65.0, 80.0, 100.0, 125.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0,
        450.0, 500.0, 600.0, 700.0,
    ];
    let n = need * 1000.0 - 0.01;
    BORES
        .iter()
        .copied()
        .find(|b| *b >= n)
        .unwrap_or_else(|| (n / 50.0).ceil() * 50.0)
        / 1000.0
}

/// overlap of two boxes along an axis (0 = none)
fn overlap(a: &Aabb, b: &Aabb, axis: usize) -> f32 {
    (a.max[axis].min(b.max[axis]) - a.min[axis].max(b.min[axis])).max(0.0)
}

fn size_label(f: &Facts) -> String {
    match f.kind {
        Kind::Pipe { .. } | Kind::Conduit => format!("Ø{:.0}", f.od() * 1000.0),
        _ => {
            let (w, h) = f.cross();
            format!("{:.0}×{:.0}", w * 1000.0, h * 1000.0)
        }
    }
}

/// The recommendation for the clash between `a` and `b` (either order).
impl Default for Clearances {
    fn default() -> Self {
        DEFAULT
    }
}

impl Clearances {
    /// every value finite and within 0 .. 2 m (a damaged project file cannot break the advice)
    pub fn sane(self) -> Clearances {
        let f = |v: f32, d: f32| if v.is_finite() { v.clamp(0.0, 2.0) } else { d };
        Clearances {
            service: f(self.service, DEFAULT.service),
            sleeve_gap: f(self.sleeve_gap, DEFAULT.sleeve_gap),
            opening_gap: f(self.opening_gap, DEFAULT.opening_gap),
            tray_access: f(self.tray_access, DEFAULT.tray_access),
        }
    }
}

/// The recommendation with the default clearances.
pub fn advise(a: &Facts, b: &Facts) -> Advice {
    advise_with(a, b, &DEFAULT)
}

/// The recommendation for the clash between `a` and `b` (either order), with the project's clearances.
/// In English: the reports, the clash comments and the tools read this one.
pub fn advise_with(a: &Facts, b: &Facts, clear: &Clearances) -> Advice {
    advise_in(a, b, clear, false)
}

/// The same recommendation in the language of the interface (`ro` = Romanian).
pub fn advise_in(a: &Facts, b: &Facts, clear: &Clearances, ro: bool) -> Advice {
    let c = &clear.sane();
    match (a.kind.is_mep(), b.kind.is_mep()) {
        (true, true) => mep_vs_mep(a, b, c, ro),
        (true, false) => mep_vs_building(a, b, c, ro),
        (false, true) => mep_vs_building(b, a, c, ro),
        (false, false) => building_vs_building(a, b, ro),
    }
}

fn plastic(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    [
        "pvc", "ppr", "pp-r", "hdpe", "pe-x", "pex", "pe100", "polyprop", "abs ",
    ]
    .iter()
    .any(|k| s.contains(k))
}

fn fire_stop(m: &Facts, host: &Facts, ro: bool) -> String {
    let rating = if host.fire_rated() {
        say!(ro, "{} (same rating as the {})", "{} (aceeași clasă ca {})", host.fire, host.kind.the(ro))
    } else {
        pick(ro, "the host's fire rating", "clasa de rezistență la foc a elementului străbătut").into()
    };
    let how = match m.kind {
        Kind::Duct => {
            pick(ro, "a fire damper in the plane of the wall/slab, with its access panel reachable", "o clapetă antifoc în planul peretelui / plăcii, cu ușa de vizitare accesibilă")
        }
        Kind::Pipe { .. } if plastic(&m.name) || plastic(&m.system) => {
            pick(ro, "an intumescent pipe collar (plastic pipe)", "un colier intumescent (conductă din plastic)")
        }
        Kind::Pipe { .. } => pick(ro, "mineral wool + fire-rated sealant around the pipe (metal pipe)", "vată minerală + mastic rezistent la foc în jurul conductei (conductă metalică)"),
        Kind::CableTray | Kind::Conduit => {
            pick(ro, "fire-stop pillows or mortar around the tray, cables sealed in the opening", "perne sau mortar antifoc în jurul jgheabului, cu cablurile etanșate în gol")
        }
        _ => pick(ro, "a tested fire-stop system", "un sistem de etanșare la foc testat"),
    };
    say!(ro, "Fire stopping: {how}, rated {rating}.", "Etanșare la foc: {how}, clasa: {rating}.")
}

/// a service through a wall or slab, or a service against a beam / column
fn mep_vs_building(m: &Facts, s: &Facts, c: &Clearances, ro: bool) -> Advice {
    let what = format!("{} {}", m.kind.the(ro), size_label(m));
    let (w, h) = m.cross();
    match s.kind {
        // ---- running through a wall: penetration, unless the service runs inside / along the wall
        Kind::Wall if m.run_axis() != 2 && wall_long_axis(s) == m.run_axis() => {
            let perp = 1 - m.run_axis();
            let shift = overlap(&m.aabb, &s.aabb, perp) + c.service;
            Advice {
                summary: say!(ro, "Move the {what} off the wall: it runs inside it - shift {} sideways.", "Scoate {what} din perete, unde merge pe lungimea lui: deplasare laterală de {}.", mm(up(shift, 25.0))),
                actions: vec![
                    say!(ro, "Shift the run {} away from the wall face (clears the {} wall + {} gap).", "Deplasează traseul cu {} față de perete (eliberează peretele de {} + distanța de {}).", mm(up(shift, 25.0)), mm(s.size()[perp]), mm(c.service)),
                    pick(ro, "Keep the hangers on the slab soffit, not on the wall, unless the wall is structural.", "Prinde suporturile de intradosul plăcii, nu de perete, dacă peretele nu este structural.").into(),
                ],
                checks: vec![pick(ro, "Re-run the test: the shifted run must not hit the next wall, columns or other services.", "Rulează din nou testul: traseul mutat nu trebuie să atingă alt perete, stâlpi sau alte instalații.").into()],
            }
        }
        Kind::Wall | Kind::Slab => penetration(m, s, c, &what, (w, h), ro),
        Kind::Beam => {
            let drop = up(
                (m.aabb.max.z - s.aabb.min.z).max(0.0)
                    + if m.kind == Kind::CableTray {
                        c.tray_access
                    } else {
                        c.service
                    },
                25.0,
            );
            let size = w.max(h);
            let run = up(drop + 2.0 * size.max(0.1), 50.0);
            let beam_depth = s.size().z;
            let mut actions = vec![say!(ro, 
                "Drop under the beam: lower the {what} by {} so its top is {} below the soffit - two 45° bends need about {} of straight run.", "Treci pe sub grindă: coboară {what} cu {}, ca partea de sus să fie la {} sub intrados - două coturi de 45° cer cam {} de traseu drept.",
                mm(drop),
                mm(if m.kind == Kind::CableTray { c.tray_access } else { c.service }),
                mm(run)
            )];
            if m.kind == Kind::Duct && h > 0.1 {
                // keep the area, trade height for width (aspect ratio <= 4:1)
                let need = (m.aabb.max.z - s.aabb.min.z).max(0.0) + c.service;
                let h2 = up((h - need).max(0.1), 25.0);
                let w2 = up(w * h / h2, 50.0);
                if h2 < h && w2 / h2 <= 4.0 {
                    actions.push(say!(ro, "Or flatten the duct {:.0}×{:.0} → {:.0}×{:.0} (same area, aspect {:.1}:1 ≤ 4:1) so it passes under the beam without an offset.", "Sau aplatizează tubulatura {:.0}×{:.0} → {:.0}×{:.0} (aceeași secțiune, raport {:.1}:1 ≤ 4:1), ca să treacă pe sub grindă fără ocolire.", w * 1000.0, h * 1000.0, w2 * 1000.0, h2 * 1000.0, w2 / h2));
                }
            }
            if let Kind::Pipe { gravity: true } = m.kind {
                actions.insert(0, say!(ro, "Drainage cannot rise: pass under the beam while keeping the fall (≥ 1:100); lowering by {} moves the downstream invert down by the same amount - check the connection to the stack.", "Scurgerea nu poate urca: treci pe sub grindă și păstrează panta (≥ 1:100); coborârea cu {} coboară la fel și cota din aval - verifică racordul la coloană.", mm(drop)));
            }
            let web = if s.concrete {
                say!(ro, "Through the beam only as a cast-in sleeve ≤ {} (⅓ of the {} depth), in the middle third of the span, approved by the structural engineer - avoid coring a built concrete beam.", "Prin grindă doar cu un manșon înglobat la turnare ≤ {} (⅓ din înălțimea de {}), în treimea mijlocie a deschiderii, cu acordul inginerului structurist - evită carotarea unei grinzi de beton deja turnate.", mm(beam_depth / 3.0), mm(beam_depth))
            } else {
                say!(ro, "Through the beam web (steel beams): an opening ≤ {} (½ of the {} depth), centred on the web, in the middle third of the span, approved by the structural engineer.", "Prin inima grinzii (grinzi metalice): un gol ≤ {} (½ din înălțimea de {}), centrat pe inimă, în treimea mijlocie a deschiderii, cu acordul inginerului structurist.", mm(beam_depth * 0.5), mm(beam_depth))
            };
            if w.max(h) <= beam_depth * 0.5 {
                actions.push(web);
            }
            Advice {
                summary: say!(ro, "Reroute the {what} under the beam: drop {}.", "Trece {what} pe sub grindă: coboară cu {}.", mm(drop)),
                actions,
                checks: vec![
                    pick(ro, "Ceiling void: the lowered service must still fit above the ceiling with the hangers and insulation.", "Spațiul din plafon: instalația coborâtă trebuie să încapă în continuare deasupra tavanului, cu suporturi și izolație.").into(),
                    pick(ro, "Keep the drop away from other services below the beam (re-run the clash test).", "Coborârea nu trebuie să atingă alte instalații de sub grindă (rulează din nou testul).").into(),
                ],
            }
        }
        Kind::Column => {
            let perp = if m.run_axis() == 0 { 1 } else { 0 };
            let shift = up(overlap(&m.aabb, &s.aabb, perp) + c.service, 25.0);
            let side = if m.aabb.center()[perp] >= s.aabb.center()[perp] {
                ["+X", "+Y"][perp]
            } else {
                ["−X", "−Y"][perp]
            };
            Advice {
                summary: say!(ro, "Route the {what} around the column: offset {} towards {side}.", "Ocolește stâlpul cu {what}: deplasare de {} spre {side}.", mm(shift)),
                actions: vec![
                    say!(ro, "Offset the run {} towards {side} with two 45° bends (about {} of straight run before and after the column).", "Deplasează traseul cu {} spre {side}, cu două coturi de 45° (cam {} de traseu drept înainte și după stâlp).", mm(shift), mm(up(shift + 2.0 * w.max(0.1), 50.0))),
                    pick(ro, "Columns are never cut: do not propose an opening through a column.", "Stâlpii nu se taie niciodată: nu propune un gol prin stâlp.").into(),
                ],
                checks: vec![pick(ro, "The offset must not land in the next wall or on another service run.", "Deplasarea nu trebuie să ajungă în alt perete sau pe alt traseu de instalații.").into()],
            }
        }
        _ => Advice {
            summary: say!(ro, 
                "Coordinate the {what} with {}: move the service, the element is fixed.", "Coordonează {what} cu {}: mută instalația, elementul rămâne pe loc.",
                if s.name.is_empty() {
                    pick(ro, "the element", "elementul")
                } else {
                    &s.name
                }
            ),
            actions: vec![say!(ro, 
                "Move the {what} clear of the element by at least {} plus the clash depth.", "Depărtează {what} de element cu cel puțin {} plus adâncimea coliziunii.",
                mm(c.service)
            )],
            checks: vec![pick(ro, "Confirm with the discipline that owns the element.", "Confirmă cu specialitatea care răspunde de element.").into()],
        },
    }
}

fn wall_long_axis(wall: &Facts) -> usize {
    let s = wall.size();
    if s.x >= s.y {
        0
    } else {
        1
    }
}

/// opening or sleeve for a service crossing a wall or a slab
fn penetration(m: &Facts, host: &Facts, c: &Clearances, what: &str, (w, h): (f32, f32), ro: bool) -> Advice {
    let slab = host.kind == Kind::Slab;
    let thick = if slab {
        host.size().z
    } else {
        host.size()[1 - wall_long_axis(host)]
    };
    // a horizontal service lying in a slab (not crossing it) is an elevation problem
    if slab && !m.vertical() {
        let down = up((m.aabb.max.z - host.aabb.min.z).max(0.0) + c.service, 25.0);
        let upw = up((host.aabb.max.z - m.aabb.min.z).max(0.0) + c.service, 25.0);
        let (lower, d) = if down <= upw {
            (true, down)
        } else {
            (false, upw)
        };
        let dir = if lower { pick(ro, "lower", "coboară") } else { pick(ro, "raise", "ridică") };
        return Advice {
            summary: say!(ro, "The {what} runs inside the slab: {dir} it by {}.", "Traseul trece prin grosimea plăcii ({what}): {dir} cu {}.", mm(d)),
            actions: vec![
                say!(ro, "{} the run by {} so it clears the {} slab by {}.", "{} traseul cu {}, ca să iasă din placa de {} cu {} distanță.", if lower { pick(ro, "Lower", "Coboară") } else { pick(ro, "Raise", "Ridică") }, mm(d), mm(thick), mm(c.service)),
                pick(ro, "Services are not embedded in slabs unless the structural engineer designs it (cast-in conduits only).", "Instalațiile nu se înglobează în plăci decât dacă inginerul structurist prevede asta (doar tuburi de protecție înglobate la turnare).").into(),
            ],
            checks: vec![pick(ro, "Check the ceiling void / floor build-up after the change.", "Verifică spațiul din plafon / straturile pardoselii după modificare.").into()],
        };
    }
    let (open, kind_txt) = match m.kind {
        Kind::Pipe { .. } | Kind::Conduit => {
            let bore = sleeve_size(m.od() + 2.0 * c.sleeve_gap);
            (
                say!(ro, 
                    "Ø{:.0} sleeve (pipe Ø{:.0} + {} gap each side)", "manșon Ø{:.0} (conductă Ø{:.0} + {} pe fiecare parte)",
                    bore * 1000.0,
                    m.od() * 1000.0,
                    mm(c.sleeve_gap)
                ),
                pick(ro, "sleeve", "manșonul"),
            )
        }
        _ => {
            let (ow, oh) = (
                up(w + 2.0 * c.opening_gap, 50.0),
                up(h + 2.0 * c.opening_gap, 50.0),
            );
            (
                say!(ro, 
                    "{:.0}×{:.0} opening ({} + {} each side)", "gol {:.0}×{:.0} ({} + {} pe fiecare parte)",
                    ow * 1000.0,
                    oh * 1000.0,
                    size_label(m),
                    mm(c.opening_gap)
                ),
                pick(ro, "opening", "golul"),
            )
        }
    };
    let host_txt = say!(ro, 
        "{} {} thick{}", "{} de {}{}",
        host.kind.the(ro),
        mm(thick),
        if host.fire_rated() {
            format!(", {}", host.fire)
        } else {
            String::new()
        }
    );
    let mut actions = vec![say!(ro, 
        "Provide a {open} through the {host_txt}; sleeve length = {}{}.", "Prevede un {open} prin {host_txt}; lungimea trecerii = {}{}.",
        mm(thick),
        if slab {
            pick(ro, " + 50 mm above the finished floor in wet areas", " + 50 mm peste pardoseala finită în zonele umede")
        } else {
            ""
        }
    )];
    let big = w.max(h) > 0.3;
    if host.structural() {
        if slab {
            actions.push(say!(ro, 
                "Structural slab: keep the {kind_txt} ≥ {} from the face of columns (punching-shear zone, ≈ 2× slab depth) and away from beam supports; openings over 300 mm need trimmer bars - structural approval required.", "Placă structurală: ține {kind_txt} la ≥ {} de fața stâlpilor (zona de străpungere, ≈ 2× grosimea plăcii) și departe de reazemele grinzilor; golurile peste 300 mm cer armătură de bordare - este nevoie de acordul structuristului.",
                mm(2.0 * thick)
            ));
        } else {
            actions.push(say!(ro, 
                "Load-bearing wall: the {kind_txt} needs structural approval{}; core-drill rather than break out.", "Perete portant: {kind_txt} cere acordul structuristului{}; se carotează, nu se sparge.",
                if big { pick(ro, " and a lintel / trimmer reinforcement (wider than 300 mm)", " și un buiandrug / armătură de bordare (peste 300 mm lățime)") } else { "" }
            ));
        }
        actions.push(pick(ro, "Issue it as a builder's-work / provision-for-void (PfV) request so it is formed or cast in, not cut later.", "Trimite-l ca cerere de gol (provision for void), ca să fie prevăzut la cofrare, nu tăiat ulterior.").into());
    } else {
        actions.push(say!(ro, 
            "Non-structural {}: cut on site and frame the {kind_txt}{}.", "Fără rol structural ({}): se taie pe șantier și se bordează {kind_txt}{}.",
            pick(ro, host.kind.label(), host.kind.label_ro().0),
            if big { pick(ro, " with a head trimmer", " cu un buiandrug") } else { "" }
        ));
    }
    if host.fire_rated() || host.kind == Kind::Slab {
        actions.push(fire_stop(m, host, ro));
    }
    if let Kind::Pipe { gravity: true } = m.kind {
        actions.push(pick(ro, "Drainage: keep the fall through the sleeve; no fittings inside the wall/slab thickness.", "Scurgere: păstrează panta prin manșon; fără fitinguri în grosimea peretelui / plăcii.").into());
    }
    Advice {
        summary: say!(ro, "Penetration: {open} through the {host_txt}.", "Străpungere: {open} prin {host_txt}."),
        actions,
        checks: vec![
            pick(ro, "Acoustic seal for walls between rooms; waterproofing collar for wet-area slabs and external walls.", "Etanșare acustică la pereții dintre încăperi; guler de hidroizolație la plăcile din zone umede și la pereții exteriori.").into(),
            pick(ro, "Record the opening (size, centre, level) on the builder's-work drawing.", "Trece golul (dimensiune, centru, cotă) pe planșa de goluri.").into(),
        ],
    }
}

/// two services: the lower-priority one crosses over / under or shifts
fn mep_vs_mep(a: &Facts, b: &Facts, c: &Clearances, ro: bool) -> Advice {
    let (pa, pb) = (
        a.kind.mep_priority(a.cross().0.max(a.cross().1)),
        b.kind.mep_priority(b.cross().0.max(b.cross().1)),
    );
    let (mv, keep) = if pa <= pb { (a, b) } else { (b, a) };
    let what = format!("{} {}", mv.kind.the(ro), size_label(mv));
    let other = format!("{} {}", keep.kind.the(ro), size_label(keep));
    let below = up((mv.aabb.max.z - keep.aabb.min.z).max(0.0) + c.service, 25.0);
    let above = up((keep.aabb.max.z - mv.aabb.min.z).max(0.0) + c.service, 25.0);
    let wet = |k: Kind| matches!(k, Kind::Pipe { .. });
    let elec = |k: Kind| matches!(k, Kind::CableTray | Kind::Conduit);
    // water never above electrical services
    let (dir, d) = if wet(mv.kind) && elec(keep.kind) {
        (pick(ro, "under", "pe sub"), below)
    } else if elec(mv.kind) && wet(keep.kind) {
        (
            pick(ro, "over", "peste"),
            above
                + if mv.kind == Kind::CableTray {
                    c.tray_access - c.service
                } else {
                    0.0
                },
        )
    } else if matches!(mv.kind, Kind::Pipe { gravity: true }) || below <= above {
        (pick(ro, "under", "pe sub"), below)
    } else {
        (pick(ro, "over", "peste"), above)
    };
    let mut actions = vec![say!(ro, 
        "Cross {dir} the {other}: offset the {what} by {} with two 45° fittings (about {} of straight run).", "Treci {dir} {other}: deplasează {what} cu {}, cu două fitinguri de 45° (cam {} de traseu drept).",
        mm(d),
        mm(up(d + 2.0 * mv.cross().0.max(0.1), 50.0))
    )];
    if mv.run_axis() == keep.run_axis() && mv.run_axis() != 2 {
        let perp = 1 - mv.run_axis();
        actions.push(say!(ro, 
            "The runs are parallel: instead, shift the {what} {} sideways on its own hangers.", "Traseele sunt paralele: mai bine deplasează {what} lateral cu {}, pe suporturi proprii.",
            mm(up(overlap(&mv.aabb, &keep.aabb, perp) + c.service, 25.0))
        ));
    }
    let mut checks = vec![say!(ro, "Priority used: gravity drainage > ducts ≥ 400 mm > cable trays > small ducts > pressure pipes - the {} keeps its route.", "Prioritatea folosită: scurgeri gravitaționale > tubulaturi ≥ 400 mm > jgheaburi de cabluri > tubulaturi mici > conducte sub presiune - {} își păstrează traseul.", keep.kind.the(ro))];
    if (wet(mv.kind) && elec(keep.kind)) || (elec(mv.kind) && wet(keep.kind)) {
        checks.push(say!(ro, "Water services are never routed above cable trays; keep ≥ 300 mm between them and {} free above the tray.", "Conductele de apă nu trec niciodată pe deasupra jgheaburilor de cabluri; păstrează ≥ 300 mm între ele și {} liber deasupra jgheabului.", mm(c.tray_access)));
    }
    if matches!(mv.kind, Kind::Pipe { gravity: true }) {
        checks.push(
            pick(ro, "Drainage can only drop: confirm the fall (≥ 1:100) still reaches the stack.", "Scurgerea poate doar coborî: confirmă că panta (≥ 1:100) ajunge în continuare la coloană.").into(),
        );
    }
    Advice {
        summary: say!(ro, "Reroute the {what} {dir} the {other}: offset {}.", "Trece {what} {dir} {other}, deplasare de {}.", mm(d)),
        actions,
        checks,
    }
}

/// architecture / structure: a model coordination issue, not a site reroute
fn building_vs_building(a: &Facts, b: &Facts, ro: bool) -> Advice {
    let pair = |x: Kind, y: Kind| (a.kind == x && b.kind == y) || (a.kind == y && b.kind == x);
    if pair(Kind::Wall, Kind::Slab) || pair(Kind::Wall, Kind::Beam) {
        Advice {
            summary: pick(ro, "Wall runs into the slab / beam: trim the wall to the soffit (modelling overlap).", "Peretele intră în placă / grindă: taie peretele la intrados (suprapunere de modelare).").into(),
            actions: vec![
                pick(ro, "Attach the wall top to the slab / beam soffit in the authoring model.", "Leagă partea de sus a peretelui de intradosul plăcii / grinzii în modelul sursă.").into(),
                pick(ro, "Non-load-bearing walls under a slab need a deflection head (typically 20-25 mm) - check the head detail.", "Pereții neportanți de sub o placă au nevoie de un rost de deformație sus (de obicei 20-25 mm) - verifică detaliul.").into(),
            ],
            checks: vec![pick(ro, "If it is a real conflict, agree with the architect and the structural engineer which element moves.", "Dacă este un conflict real, stabilește cu arhitectul și cu structuristul care element se mută.").into()],
        }
    } else if pair(Kind::Column, Kind::Beam)
        || pair(Kind::Column, Kind::Slab)
        || pair(Kind::Beam, Kind::Slab)
        || pair(Kind::Beam, Kind::Beam)
    {
        Advice {
            summary: pick(ro, "Structural joint overlap: usually acceptable.", "Suprapunere într-un nod structural: de obicei acceptabilă.").into(),
            actions: vec![pick(ro, "Structural members meeting at a joint overlap by design - set the clash rule to ignore these pairs, or join the geometry in the model.", "Elementele structurale care se întâlnesc într-un nod se suprapun prin concepție - setează regula de coliziune să ignore aceste perechi sau unește geometria în model.").into()],
            checks: vec![pick(ro, "Only a real issue if the members do not meet the same grid / level in the two models.", "Este o problemă reală doar dacă elementele nu sunt pe aceeași axă / același nivel în cele două modele.").into()],
        }
    } else {
        Advice {
            summary: say!(ro, "Coordination issue between {} and {}: correct the model, not the site.", "Problemă de coordonare ({} și {}): corectează modelul, nu șantierul.", pick(ro, a.kind.label(), a.kind.label_ro().0), pick(ro, b.kind.label(), b.kind.label_ro().0)),
            actions: vec![pick(ro, "Check which model is correct against the grid and the levels, then update the other discipline's model.", "Verifică față de axe și niveluri care model este corect, apoi actualizează modelul celeilalte specialități.").into()],
            checks: vec![pick(ro, "Record the decision on the clash (status + comment) so it is not reported again.", "Notează decizia pe coliziune (stare + comentariu), ca să nu mai fie raportată.").into()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bx(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb {
            min: Vec3::from(min),
            max: Vec3::from(max),
        }
    }
    fn f(ty: &str, name: &str, b: Aabb, props: &[(&str, &str)]) -> Facts {
        Facts::new(ty, name, b, props.iter().copied())
    }

    #[test]
    fn classifies_services_and_structure() {
        assert_eq!(
            classify("IfcDuctSegment", "SA-01", "Supply Air"),
            Kind::Duct
        );
        assert_eq!(
            classify("IfcPipeSegment", "WC branch", "Sanitary"),
            Kind::Pipe { gravity: true }
        );
        assert_eq!(
            classify("IfcPipeSegment", "LTHW flow", "Heating"),
            Kind::Pipe { gravity: false }
        );
        assert_eq!(
            classify("IfcCableCarrierSegment", "Tray", "Power"),
            Kind::CableTray
        );
        assert_eq!(classify("IfcWallStandardCase", "", ""), Kind::Wall);
        assert_eq!(classify("IfcCurtainWall", "", ""), Kind::Other);
        assert_eq!(classify("IfcSlab", "", ""), Kind::Slab);
    }

    #[test]
    fn duct_under_a_beam_gets_the_drop_and_a_flattened_size() {
        // duct 600 wide x 400 high running along X, top at 3.00; concrete beam soffit at 2.90
        let duct = f(
            "IfcDuctSegment",
            "SA",
            bx([0.0, 0.0, 2.6], [6.0, 0.6, 3.0]),
            &[("System", "Supply Air")],
        );
        let beam = f(
            "IfcBeam",
            "B1",
            bx([2.8, -1.0, 2.9], [3.1, 2.0, 3.4]),
            &[("ConcreteClass", "C30/37")],
        );
        let a = advise(&duct, &beam);
        // overlap 0.10 + 0.05 = 0.15 m drop
        assert!(a.summary.contains("drop 150 mm"), "{}", a.summary);
        // or flatten: height 400 - 150 = 250, width 600 x 400 / 250 = 960 -> 1000 (aspect 4.0)
        assert!(
            a.actions
                .iter()
                .any(|s| s.contains("flatten the duct 600×400 → 1000×250")),
            "{:?}",
            a.actions
        );
        // concrete beam: cast-in sleeve, never "web opening"
        assert!(
            a.actions.iter().all(|s| !s.contains("web")),
            "{:?}",
            a.actions
        );
        // same answer whatever the order of the two items
        assert_eq!(advise(&beam, &duct), a);
    }

    #[test]
    fn pipe_through_a_fire_rated_load_bearing_wall_gets_a_sleeve_and_fire_stopping() {
        // Ø100 heating pipe along X through a 200 mm wall along Y
        let pipe = f(
            "IfcPipeSegment",
            "LTHW",
            bx([0.0, 0.0, 2.5], [4.0, 0.1, 2.6]),
            &[("System", "Heating")],
        );
        let wall = f(
            "IfcWall",
            "W1",
            bx([2.0, -3.0, 0.0], [2.2, 3.0, 3.0]),
            &[("FireRating", "REI 120"), ("LoadBearing", "TRUE")],
        );
        let a = advise(&pipe, &wall);
        // 100 + 2 x 25 = 150 -> standard Ø150 sleeve, 200 mm long
        assert!(a.summary.contains("Ø150 sleeve"), "{}", a.summary);
        assert!(
            a.actions[0].contains("sleeve length = 200 mm"),
            "{:?}",
            a.actions
        );
        assert!(
            a.actions.iter().any(|s| s.contains("structural approval")),
            "{:?}",
            a.actions
        );
        assert!(
            a.actions
                .iter()
                .any(|s| s.starts_with("Fire stopping") && s.contains("REI 120")),
            "{:?}",
            a.actions
        );
    }

    #[test]
    fn tray_meets_water_pipe_and_goes_over_it_with_access_space() {
        let tray = f(
            "IfcCableCarrierSegment",
            "Tray",
            bx([0.0, 0.0, 2.7], [5.0, 0.3, 2.8]),
            &[("System", "Power")],
        );
        let pipe = f(
            "IfcPipeSegment",
            "CWS",
            bx([2.0, -2.0, 2.65], [2.1, 2.0, 2.75]),
            &[("System", "Domestic Cold Water")],
        );
        let a = advise(&tray, &pipe);
        // the pipe (priority 1) moves before the tray (3) and goes UNDER it (water never above electrical)
        assert!(
            a.summary
                .starts_with("Reroute the pipe Ø100 under the cable tray"),
            "{}",
            a.summary
        );
        assert!(
            a.checks
                .iter()
                .any(|s| s.contains("never routed above cable trays")),
            "{:?}",
            a.checks
        );
    }

    #[test]
    fn duct_riser_through_slab_and_wall_against_slab() {
        let riser = f(
            "IfcDuctSegment",
            "EA riser",
            bx([0.0, 0.0, 0.0], [0.4, 0.3, 6.0]),
            &[],
        );
        let slab = f(
            "IfcSlab",
            "Floor",
            bx([-5.0, -5.0, 3.0], [5.0, 5.0, 3.25]),
            &[("ConcreteClass", "C30/37")],
        );
        let a = advise(&riser, &slab);
        // 400x300 + 50 each side -> 500x400 opening, 250 mm slab, punching zone 2 x 250 = 500 mm
        assert!(a.summary.contains("500×400 opening"), "{}", a.summary);
        assert!(
            a.actions
                .iter()
                .any(|s| s.contains("≥ 500 mm from the face of columns")),
            "{:?}",
            a.actions
        );
        let wall = f("IfcWall", "W", bx([0.0, 0.0, 0.0], [5.0, 0.2, 3.1]), &[]);
        assert!(advise(&wall, &slab).summary.contains("trim the wall"));
    }

    #[test]
    fn project_clearances_change_the_numbers() {
        let duct = f(
            "IfcDuctSegment",
            "SA",
            bx([0.0, 0.0, 2.6], [6.0, 0.6, 3.0]),
            &[],
        );
        let beam = f(
            "IfcBeam",
            "B1",
            bx([2.8, -1.0, 2.9], [3.1, 2.0, 3.4]),
            &[("ConcreteClass", "C30/37")],
        );
        // 100 mm overlap + a 100 mm project clearance = 200 mm (50 mm by default -> 150 mm)
        let spec = Clearances {
            service: 0.10,
            ..DEFAULT
        };
        assert!(advise_with(&duct, &beam, &spec)
            .summary
            .contains("drop 200 mm"));
        assert!(advise(&duct, &beam).summary.contains("drop 150 mm"));
        // a damaged value falls back to the default
        let bad = Clearances {
            service: f32::NAN,
            ..DEFAULT
        };
        assert!(advise_with(&duct, &beam, &bad)
            .summary
            .contains("drop 150 mm"));
    }

    #[test]
    fn sleeve_sizes_are_standard() {
        assert_eq!(sleeve_size(0.149), 0.150);
        assert_eq!(sleeve_size(0.151), 0.200);
        assert_eq!(sleeve_size(0.75), 0.75);
    }

    #[test]
    fn the_romanian_advice_has_the_same_numbers() {
        let kinds = [
            ("IfcDuctSegment", "Duct", [6.0, 0.6, 0.4]),
            ("IfcPipeSegment", "PVC waste", [6.0, 0.1, 0.1]),
            ("IfcPipeSegment", "Riser", [0.1, 0.1, 3.0]),
            ("IfcPipeSegment", "Heating", [0.1, 6.0, 0.1]),
            ("IfcCableCarrierSegment", "Tray", [6.0, 0.3, 0.1]),
            ("IfcWall", "Wall", [6.0, 0.2, 3.0]),
            ("IfcSlab", "Slab", [6.0, 6.0, 0.2]),
            ("IfcBeam", "Concrete beam", [0.3, 6.0, 0.5]),
            ("IfcColumn", "Column", [0.4, 0.4, 3.0]),
            ("IfcRailing", "", [1.0, 0.1, 1.0]),
        ];
        // the values and the signs (2×, ≥ 1:100): the same in both languages, in any order
        let digits = |s: &str| {
            let mut v: Vec<String> = s
                .split(|c: char| !c.is_ascii_digit())
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect();
            v.sort();
            v
        };
        let mut seen = 0;
        for (ta, na, sa) in kinds {
            for (tb, nb, sb) in kinds {
                for fire in ["", "REI 120"] {
                    let a = f(ta, na, bx([0.0; 3], sa), &[]);
                    let b = f(tb, nb, bx([0.0; 3], sb), &[("FireRating", fire)]);
                    let (en, ro) = (
                        advise_with(&a, &b, &DEFAULT),
                        advise_in(&a, &b, &DEFAULT, true),
                    );
                    assert_eq!(en.actions.len(), ro.actions.len());
                    assert_eq!(en.checks.len(), ro.checks.len());
                    let all = |x: &Advice| {
                        let mut v = vec![x.summary.clone()];
                        v.extend(x.actions.iter().chain(&x.checks).cloned());
                        v
                    };
                    for (e, r) in all(&en).iter().zip(&all(&ro)) {
                        assert_eq!(digits(e), digits(r), "{e}\n{r}");
                        assert_ne!(e, r);
                        for w in [" the ", " and ", " under ", " wall ", " slab ", " pipe "] {
                            assert!(!r.contains(w), "English left in: {r}");
                        }
                        seen += 1;
                    }
                    if std::env::var("MB_SHOW_ADVICE").is_ok() {
                        println!("{}", all(&ro).join("\n  "));
                    }
                }
            }
        }
        assert!(seen > 300);
    }
}
