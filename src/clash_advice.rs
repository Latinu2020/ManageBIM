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
pub fn advise_with(a: &Facts, b: &Facts, clear: &Clearances) -> Advice {
    let c = &clear.sane();
    match (a.kind.is_mep(), b.kind.is_mep()) {
        (true, true) => mep_vs_mep(a, b, c),
        (true, false) => mep_vs_building(a, b, c),
        (false, true) => mep_vs_building(b, a, c),
        (false, false) => building_vs_building(a, b),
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

fn fire_stop(m: &Facts, host: &Facts) -> String {
    let rating = if host.fire_rated() {
        format!("{} (same rating as the {})", host.fire, host.kind.label())
    } else {
        "the host's fire rating".into()
    };
    let how = match m.kind {
        Kind::Duct => {
            "a fire damper in the plane of the wall/slab, with its access panel reachable"
        }
        Kind::Pipe { .. } if plastic(&m.name) || plastic(&m.system) => {
            "an intumescent pipe collar (plastic pipe)"
        }
        Kind::Pipe { .. } => "mineral wool + fire-rated sealant around the pipe (metal pipe)",
        Kind::CableTray | Kind::Conduit => {
            "fire-stop pillows or mortar around the tray, cables sealed in the opening"
        }
        _ => "a tested fire-stop system",
    };
    format!("Fire stopping: {how}, rated {rating}.")
}

/// a service through a wall or slab, or a service against a beam / column
fn mep_vs_building(m: &Facts, s: &Facts, c: &Clearances) -> Advice {
    let what = format!("{} {}", m.kind.label(), size_label(m));
    let (w, h) = m.cross();
    match s.kind {
        // ---- running through a wall: penetration, unless the service runs inside / along the wall
        Kind::Wall if m.run_axis() != 2 && wall_long_axis(s) == m.run_axis() => {
            let perp = 1 - m.run_axis();
            let shift = overlap(&m.aabb, &s.aabb, perp) + c.service;
            Advice {
                summary: format!("Move the {what} off the wall: it runs inside it - shift {} sideways.", mm(up(shift, 25.0))),
                actions: vec![
                    format!("Shift the run {} away from the wall face (clears the {} wall + {} gap).", mm(up(shift, 25.0)), mm(s.size()[perp]), mm(c.service)),
                    "Keep the hangers on the slab soffit, not on the wall, unless the wall is structural.".into(),
                ],
                checks: vec!["Re-run the test: the shifted run must not hit the next wall, columns or other services.".into()],
            }
        }
        Kind::Wall | Kind::Slab => penetration(m, s, c, &what, w, h),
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
            let mut actions = vec![format!(
                "Drop under the beam: lower the {what} by {} so its top is {} below the soffit - two 45° bends need about {} of straight run.",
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
                    actions.push(format!("Or flatten the duct {:.0}×{:.0} → {:.0}×{:.0} (same area, aspect {:.1}:1 ≤ 4:1) so it passes under the beam without an offset.", w * 1000.0, h * 1000.0, w2 * 1000.0, h2 * 1000.0, w2 / h2));
                }
            }
            if let Kind::Pipe { gravity: true } = m.kind {
                actions.insert(0, format!("Drainage cannot rise: pass under the beam while keeping the fall (≥ 1:100); lowering by {} moves the downstream invert down by the same amount - check the connection to the stack.", mm(drop)));
            }
            let web = if s.concrete {
                format!("Through the beam only as a cast-in sleeve ≤ {} (⅓ of the {} depth), in the middle third of the span, approved by the structural engineer - avoid coring a built concrete beam.", mm(beam_depth / 3.0), mm(beam_depth))
            } else {
                format!("Through the beam web (steel beams): an opening ≤ {} (½ of the {} depth), centred on the web, in the middle third of the span, approved by the structural engineer.", mm(beam_depth * 0.5), mm(beam_depth))
            };
            if w.max(h) <= beam_depth * 0.5 {
                actions.push(web);
            }
            Advice {
                summary: format!("Reroute the {what} under the beam: drop {}.", mm(drop)),
                actions,
                checks: vec![
                    "Ceiling void: the lowered service must still fit above the ceiling with the hangers and insulation.".into(),
                    "Keep the drop away from other services below the beam (re-run the clash test).".into(),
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
                summary: format!("Route the {what} around the column: offset {} towards {side}.", mm(shift)),
                actions: vec![
                    format!("Offset the run {} towards {side} with two 45° bends (about {} of straight run before and after the column).", mm(shift), mm(up(shift + 2.0 * w.max(0.1), 50.0))),
                    "Columns are never cut: do not propose an opening through a column.".into(),
                ],
                checks: vec!["The offset must not land in the next wall or on another service run.".into()],
            }
        }
        _ => Advice {
            summary: format!(
                "Coordinate the {what} with {}: move the service, the element is fixed.",
                if s.name.is_empty() {
                    "the element"
                } else {
                    &s.name
                }
            ),
            actions: vec![format!(
                "Move the {what} clear of the element by at least {} plus the clash depth.",
                mm(c.service)
            )],
            checks: vec!["Confirm with the discipline that owns the element.".into()],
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
fn penetration(m: &Facts, host: &Facts, c: &Clearances, what: &str, w: f32, h: f32) -> Advice {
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
        let (dir, d) = if down <= upw {
            ("lower", down)
        } else {
            ("raise", upw)
        };
        return Advice {
            summary: format!("The {what} runs inside the slab: {dir} it by {}.", mm(d)),
            actions: vec![
                format!("{} the run by {} so it clears the {} slab by {}.", if dir == "lower" { "Lower" } else { "Raise" }, mm(d), mm(thick), mm(c.service)),
                "Services are not embedded in slabs unless the structural engineer designs it (cast-in conduits only).".into(),
            ],
            checks: vec!["Check the ceiling void / floor build-up after the change.".into()],
        };
    }
    let (open, kind_txt) = match m.kind {
        Kind::Pipe { .. } | Kind::Conduit => {
            let bore = sleeve_size(m.od() + 2.0 * c.sleeve_gap);
            (
                format!(
                    "Ø{:.0} sleeve (pipe Ø{:.0} + {} gap each side)",
                    bore * 1000.0,
                    m.od() * 1000.0,
                    mm(c.sleeve_gap)
                ),
                "sleeve",
            )
        }
        _ => {
            let (ow, oh) = (
                up(w + 2.0 * c.opening_gap, 50.0),
                up(h + 2.0 * c.opening_gap, 50.0),
            );
            (
                format!(
                    "{:.0}×{:.0} opening ({} + {} each side)",
                    ow * 1000.0,
                    oh * 1000.0,
                    size_label(m),
                    mm(c.opening_gap)
                ),
                "opening",
            )
        }
    };
    let host_txt = format!(
        "{} {} thick{}",
        host.kind.label(),
        mm(thick),
        if host.fire_rated() {
            format!(", {}", host.fire)
        } else {
            String::new()
        }
    );
    let mut actions = vec![format!(
        "Provide a {open} through the {host_txt}; sleeve length = {}{}.",
        mm(thick),
        if slab {
            " + 50 mm above the finished floor in wet areas"
        } else {
            ""
        }
    )];
    let big = w.max(h) > 0.3;
    if host.structural() {
        if slab {
            actions.push(format!(
                "Structural slab: keep the {kind_txt} ≥ {} from the face of columns (punching-shear zone, ≈ 2× slab depth) and away from beam supports; openings over 300 mm need trimmer bars - structural approval required.",
                mm(2.0 * thick)
            ));
        } else {
            actions.push(format!(
                "Load-bearing wall: the {kind_txt} needs structural approval{}; core-drill rather than break out.",
                if big { " and a lintel / trimmer reinforcement (wider than 300 mm)" } else { "" }
            ));
        }
        actions.push("Issue it as a builder's-work / provision-for-void (PfV) request so it is formed or cast in, not cut later.".into());
    } else {
        actions.push(format!(
            "Non-structural {}: cut on site and frame the {kind_txt}{}.",
            host.kind.label(),
            if big { " with a head trimmer" } else { "" }
        ));
    }
    if host.fire_rated() || host.kind == Kind::Slab {
        actions.push(fire_stop(m, host));
    }
    if let Kind::Pipe { gravity: true } = m.kind {
        actions.push("Drainage: keep the fall through the sleeve; no fittings inside the wall/slab thickness.".into());
    }
    Advice {
        summary: format!("Penetration: {open} through the {host_txt}."),
        actions,
        checks: vec![
            "Acoustic seal for walls between rooms; waterproofing collar for wet-area slabs and external walls.".into(),
            "Record the opening (size, centre, level) on the builder's-work drawing.".into(),
        ],
    }
}

/// two services: the lower-priority one crosses over / under or shifts
fn mep_vs_mep(a: &Facts, b: &Facts, c: &Clearances) -> Advice {
    let (pa, pb) = (
        a.kind.mep_priority(a.cross().0.max(a.cross().1)),
        b.kind.mep_priority(b.cross().0.max(b.cross().1)),
    );
    let (mv, keep) = if pa <= pb { (a, b) } else { (b, a) };
    let what = format!("{} {}", mv.kind.label(), size_label(mv));
    let other = format!("{} {}", keep.kind.label(), size_label(keep));
    let below = up((mv.aabb.max.z - keep.aabb.min.z).max(0.0) + c.service, 25.0);
    let above = up((keep.aabb.max.z - mv.aabb.min.z).max(0.0) + c.service, 25.0);
    let wet = |k: Kind| matches!(k, Kind::Pipe { .. });
    let elec = |k: Kind| matches!(k, Kind::CableTray | Kind::Conduit);
    // water never above electrical services
    let (dir, d) = if wet(mv.kind) && elec(keep.kind) {
        ("under", below)
    } else if elec(mv.kind) && wet(keep.kind) {
        (
            "over",
            above
                + if mv.kind == Kind::CableTray {
                    c.tray_access - c.service
                } else {
                    0.0
                },
        )
    } else if matches!(mv.kind, Kind::Pipe { gravity: true }) || below <= above {
        ("under", below)
    } else {
        ("over", above)
    };
    let mut actions = vec![format!(
        "Cross {dir} the {other}: offset the {what} by {} with two 45° fittings (about {} of straight run).",
        mm(d),
        mm(up(d + 2.0 * mv.cross().0.max(0.1), 50.0))
    )];
    if mv.run_axis() == keep.run_axis() && mv.run_axis() != 2 {
        let perp = 1 - mv.run_axis();
        actions.push(format!(
            "The runs are parallel: instead, shift the {what} {} sideways on its own hangers.",
            mm(up(overlap(&mv.aabb, &keep.aabb, perp) + c.service, 25.0))
        ));
    }
    let mut checks = vec![format!("Priority used: gravity drainage > ducts ≥ 400 mm > cable trays > small ducts > pressure pipes - the {} keeps its route.", keep.kind.label())];
    if (wet(mv.kind) && elec(keep.kind)) || (elec(mv.kind) && wet(keep.kind)) {
        checks.push(format!("Water services are never routed above cable trays; keep ≥ 300 mm between them and {} free above the tray.", mm(c.tray_access)));
    }
    if matches!(mv.kind, Kind::Pipe { gravity: true }) {
        checks.push(
            "Drainage can only drop: confirm the fall (≥ 1:100) still reaches the stack.".into(),
        );
    }
    Advice {
        summary: format!("Reroute the {what} {dir} the {other}: offset {}.", mm(d)),
        actions,
        checks,
    }
}

/// architecture / structure: a model coordination issue, not a site reroute
fn building_vs_building(a: &Facts, b: &Facts) -> Advice {
    let pair = |x: Kind, y: Kind| (a.kind == x && b.kind == y) || (a.kind == y && b.kind == x);
    if pair(Kind::Wall, Kind::Slab) || pair(Kind::Wall, Kind::Beam) {
        Advice {
            summary: "Wall runs into the slab / beam: trim the wall to the soffit (modelling overlap).".into(),
            actions: vec![
                "Attach the wall top to the slab / beam soffit in the authoring model.".into(),
                "Non-load-bearing walls under a slab need a deflection head (typically 20-25 mm) - check the head detail.".into(),
            ],
            checks: vec!["If it is a real conflict, agree with the architect and the structural engineer which element moves.".into()],
        }
    } else if pair(Kind::Column, Kind::Beam)
        || pair(Kind::Column, Kind::Slab)
        || pair(Kind::Beam, Kind::Slab)
        || pair(Kind::Beam, Kind::Beam)
    {
        Advice {
            summary: "Structural joint overlap: usually acceptable.".into(),
            actions: vec!["Structural members meeting at a joint overlap by design - set the clash rule to ignore these pairs, or join the geometry in the model.".into()],
            checks: vec!["Only a real issue if the members do not meet the same grid / level in the two models.".into()],
        }
    } else {
        Advice {
            summary: format!("Coordination issue between {} and {}: correct the model, not the site.", a.kind.label(), b.kind.label()),
            actions: vec!["Check which model is correct against the grid and the levels, then update the other discipline's model.".into()],
            checks: vec!["Record the decision on the clash (status + comment) so it is not reported again.".into()],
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
}
