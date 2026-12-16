//! IFC4 (STEP) export of the elements in the project: geometry (IfcTriangulatedFaceSet), color,
//! level (IfcBuildingStorey), the original GlobalId and ALL properties (one IfcPropertySet per group).
//! Elements keep their IFC type when it is a known IFC4 class, otherwise IfcBuildingElementProxy
//! (with the original type in ObjectType). Coordinates: real (IfcSite placed at the scene origin).
use crate::model::{Element, Model};
use glam::DVec3;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

/// STEP text: doubled apostrophe, doubled backslash, everything outside printable ASCII (diacritics, line breaks)
/// as \X2\hhhh\X0\.
pub fn step_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('\'');
    let mut wide = String::new();
    let flush = |o: &mut String, wide: &mut String| {
        if !wide.is_empty() {
            o.push_str("\\X2\\");
            o.push_str(wide);
            o.push_str("\\X0\\");
            wide.clear();
        }
    };
    for c in s.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut o, &mut wide);
            match c {
                '\'' => o.push_str("''"),
                '\\' => o.push_str("\\\\"),
                _ => o.push(c),
            }
        } else {
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                let _ = write!(wide, "{:04X}", u);
            }
        }
    }
    flush(&mut o, &mut wide);
    o.push('\'');
    o
}

const B64: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// IFC GlobalId (22 characters) from arbitrary text (deterministic: same text -> same GUID).
pub fn guid_from(seed: &str) -> String {
    // two 64-bit FNV-1a hashes -> 128 bits
    let h = |salt: u64| {
        let mut x = 0xcbf2_9ce4_8422_2325u64 ^ salt;
        for b in seed.bytes() {
            x ^= b as u64;
            x = x.wrapping_mul(0x0000_0100_0000_01b3);
        }
        x
    };
    let n = ((h(0) as u128) << 64) | h(0x9e37_79b9_7f4a_7c15) as u128;
    let mut s = String::with_capacity(22);
    // first character: 2 bits, the rest 6 bits each
    s.push(B64[((n >> 126) & 0x3) as usize] as char);
    for k in (0..21).rev() {
        s.push(B64[((n >> (k * 6)) & 0x3f) as usize] as char);
    }
    s
}

/// A valid IFC GlobalId: 22 characters of the IFC base-64 alphabet whose first one stands for only 2 bits (0 - 3): a
/// compressed 128-bit GUID. A longer first character (a generator that does not respect it) is not a GUID: strict readers
/// reject it, so the export derives a valid one from it (always the same).
fn is_ifc_guid(g: &str) -> bool {
    g.len() == 22 && g.bytes().all(|b| B64.contains(&b)) && matches!(g.as_bytes()[0], b'0'..=b'3')
}

/// IFC4 classes accepted directly + how many attributes they have after `Representation` (we write them as `$`).
fn ifc_class(t: &str) -> Option<(&'static str, usize)> {
    const NINE: &[&str] = &[
        "IfcWall", "IfcWallStandardCase", "IfcSlab", "IfcBeam", "IfcColumn", "IfcMember", "IfcPlate", "IfcRoof", "IfcStair", "IfcRamp", "IfcRampFlight", "IfcRailing", "IfcCovering",
        "IfcFooting", "IfcCurtainWall", "IfcChimney", "IfcShadingDevice", "IfcBuildingElementProxy", "IfcOpeningElement", "IfcFurniture", "IfcPipeSegment", "IfcPipeFitting", "IfcDuctSegment",
        "IfcDuctFitting", "IfcCableCarrierSegment", "IfcCableCarrierFitting", "IfcCableSegment", "IfcValve", "IfcPump", "IfcFan", "IfcAirTerminal", "IfcLightFixture", "IfcSanitaryTerminal",
        "IfcFlowMeter", "IfcTank", "IfcElectricAppliance", "IfcOutlet", "IfcDamper", "IfcBoiler",
    ];
    const EIGHT: &[&str] = &["IfcFlowSegment", "IfcFlowFitting", "IfcFlowTerminal", "IfcFlowController", "IfcFlowMovingDevice", "IfcFlowStorageDevice", "IfcFurnishingElement", "IfcDistributionElement"];
    let low = t.trim().to_lowercase();
    if let Some(c) = NINE.iter().find(|c| c.to_lowercase() == low) {
        return Some((c, 2));
    }
    if let Some(c) = EIGHT.iter().find(|c| c.to_lowercase() == low) {
        return Some((c, 1));
    }
    match low.as_str() {
        "ifcdoor" => Some(("IfcDoor", 6)),
        "ifcwindow" => Some(("IfcWindow", 6)),
        "ifcspace" => Some(("IfcSpace", 4)),
        _ => None,
    }
}

struct W {
    s: String,
    n: u64,
}

impl W {
    fn add(&mut self, body: &str) -> u64 {
        self.n += 1;
        let _ = writeln!(self.s, "#{}={};", self.n, body);
        self.n
    }
}

fn f(v: f64) -> String {
    // STEP reals: always with a decimal point
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') { format!("{s}0") } else { s.to_string() }
}

pub struct ExportStats {
    pub elements: usize,
    pub triangles: usize,
    pub properties: usize,
    /// closed surfaces (watertight solids) and elements written as instances of an already written geometry
    pub closed: usize,
    pub instances: usize,
}

/// Writes the IFC file. `items`: (model, element) to export; `origin`: the real coordinates of the scene origin.
pub fn write_ifc(items: &[(&Model, &Element)], origin: DVec3, project: &str, now: &str) -> (String, ExportStats) {
    write_ifc_mvd(items, origin, project, now, crate::ifc_mvd::Mvd::Reference)
}

/// Writes the IFC file according to a Model View Definition.
pub fn write_ifc_mvd(items: &[(&Model, &Element)], origin: DVec3, project: &str, now: &str, mvd: crate::ifc_mvd::Mvd) -> (String, ExportStats) {
    write_ifc_full(items, origin, project, now, mvd, &[], &[])
}

/// Export with a category -> IFC class mapping.
pub fn write_ifc_full(items: &[(&Model, &Element)], origin: DVec3, project: &str, now: &str, mvd: crate::ifc_mvd::Mvd, map: &[crate::ifc_map::MapRule], user_tab_map: &[crate::theme::UserTabMapRule]) -> (String, ExportStats) {
    write_ifc_sets(items, origin, project, now, mvd, map, &[], user_tab_map)
}

/// Export with a category -> IFC class mapping and, per item, what its set gives it (class, name, properties; see `ifc_sets`).
/// `over[i]` belongs to `items[i]`; a shorter list (or none) means "no set rules".
/// `user_tab_map` remaps user tab names to IFC PropertySet names (Settings › user_tab_map).
#[allow(clippy::too_many_arguments)]
pub fn write_ifc_sets(items: &[(&Model, &Element)], origin: DVec3, project: &str, now: &str, mvd: crate::ifc_mvd::Mvd, map: &[crate::ifc_map::MapRule], over: &[Option<crate::ifc_sets::ElemOverride>], user_tab_map: &[crate::theme::UserTabMapRule]) -> (String, ExportStats) {
    let mut w = W { s: String::new(), n: 0 };
    let mut st = ExportStats { elements: 0, triangles: 0, properties: 0, closed: 0, instances: 0 };
    let person = w.add("IFCPERSON($,$,'',$,$,$,$,$)");
    let org = w.add("IFCORGANIZATION($,'ManageBIM',$,$,$)");
    let po = w.add(&format!("IFCPERSONANDORGANIZATION(#{person},#{org},$)"));
    let app = w.add(&format!("IFCAPPLICATION(#{org},{},'ManageBIM','ManageBIM')", step_str(env!("CARGO_PKG_VERSION"))));
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let oh = w.add(&format!("IFCOWNERHISTORY(#{po},#{app},$,.ADDED.,{ts},#{po},#{app},{ts})"));
    let o3 = w.add("IFCCARTESIANPOINT((0.,0.,0.))");
    let zdir = w.add("IFCDIRECTION((0.,0.,1.))");
    let xdir = w.add("IFCDIRECTION((1.,0.,0.))");
    let ax = w.add(&format!("IFCAXIS2PLACEMENT3D(#{o3},#{zdir},#{xdir})"));
    let ctx = w.add(&format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{ax},$)"));
    let body_ctx = w.add(&format!("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body','Model',*,*,*,*,#{ctx},$,.MODEL_VIEW.,$)"));
    let u1 = w.add("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)");
    let u2 = w.add("IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)");
    let u3 = w.add("IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)");
    let u4 = w.add("IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)");
    let units = w.add(&format!("IFCUNITASSIGNMENT((#{u1},#{u2},#{u3},#{u4}))"));
    let proj = w.add(&format!("IFCPROJECT({},#{oh},{},$,$,$,$,(#{ctx}),#{units})", step_str(&guid_from(&format!("project|{project}|{now}"))), step_str(project)));

    // IfcSite at the scene origin (the large real coordinates stay in the site placement, the geometry is local)
    let so = w.add(&format!("IFCCARTESIANPOINT(({},{},{}))", f(origin.x), f(origin.y), f(origin.z)));
    let sax = w.add(&format!("IFCAXIS2PLACEMENT3D(#{so},#{zdir},#{xdir})"));
    let site_pl = w.add(&format!("IFCLOCALPLACEMENT($,#{sax})"));
    let site = w.add(&format!("IFCSITE({},#{oh},'Site',$,$,#{site_pl},$,$,.ELEMENT.,$,$,$,$,$)", step_str(&guid_from(&format!("site|{project}|{now}")))));
    let bpl = w.add(&format!("IFCLOCALPLACEMENT(#{site_pl},#{ax})"));
    let bld = w.add(&format!("IFCBUILDING({},#{oh},{},$,$,#{bpl},$,$,.ELEMENT.,$,$,$)", step_str(&guid_from(&format!("building|{project}|{now}"))), step_str(project)));
    w.add(&format!("IFCRELAGGREGATES({},#{oh},$,$,#{proj},(#{site}))", step_str(&guid_from(&format!("agg1|{now}")))));
    w.add(&format!("IFCRELAGGREGATES({},#{oh},$,$,#{site},(#{bld}))", step_str(&guid_from(&format!("agg2|{now}")))));

    // levels: by level name, elevation = the minimum Z of its elements
    let mut levels: BTreeMap<String, f64> = BTreeMap::new();
    for (m, e) in items {
        let _ = m;
        let z = if e.aabb.is_valid() { e.aabb.min.z as f64 } else { 0.0 };
        let k = if e.storey.trim().is_empty() { "(no level)".to_string() } else { e.storey.clone() };
        let v = levels.entry(k).or_insert(f64::INFINITY);
        *v = v.min(z);
    }
    let mut storeys: HashMap<String, (u64, u64)> = HashMap::new();
    let mut st_ids = Vec::new();
    for (name, z) in &levels {
        let z = if z.is_finite() { *z } else { 0.0 };
        let p = w.add(&format!("IFCLOCALPLACEMENT(#{bpl},#{ax})"));
        let s = w.add(&format!("IFCBUILDINGSTOREY({},#{oh},{},$,$,#{p},$,$,.ELEMENT.,{})", step_str(&guid_from(&format!("storey|{name}|{now}"))), step_str(name), f(z + origin.z)));
        storeys.insert(name.clone(), (s, p));
        st_ids.push(s);
    }
    if !st_ids.is_empty() {
        let list = st_ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
        w.add(&format!("IFCRELAGGREGATES({},#{oh},$,$,#{bld},({list}))", step_str(&guid_from(&format!("agg3|{now}")))));
    }

    let mut contained: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut styles: HashMap<[u8; 4], u64> = HashMap::new();
    let mut rep_maps: HashMap<u64, u64> = HashMap::new();
    let mut used_guids: std::collections::HashSet<String> = std::collections::HashSet::new();
    // classifications -> IfcClassificationReference: (system, code, name, URI) -> the elements
    let mut class_refs: BTreeMap<(String, String, String, String), Vec<u64>> = BTreeMap::new();
    for (k, (m, e)) in items.iter().enumerate() {
        let tris = m.tris(e);
        if tris.len() < 3 {
            continue;
        }
        // the mapping first: an element that is not exported leaves nothing behind (no shape, no placement, no style)
        let rule = crate::ifc_map::resolve(map, &e.ifc_type).or_else(|| crate::ifc_map::resolve(map, &e.name));
        let ov = over.get(k).and_then(|o| o.as_ref());
        if ov.is_some_and(|o| o.class.eq_ignore_ascii_case("Not Exported")) || (ov.is_none_or(|o| o.class.trim().is_empty()) && rule.is_some_and(|r| r.class.eq_ignore_ascii_case("Not Exported") || r.class.trim().is_empty())) {
            continue;
        }
        // the geometry relative to the element's corner (small coordinates = good precision), by color: one surface per color
        let base = tris.iter().fold(glam::Vec3::splat(f32::INFINITY), |a, v| a.min(*v));
        let cols = &m.tri_color[e.tri_start as usize..(e.tri_start + e.tri_count) as usize];
        let mut by_col: BTreeMap<[u8; 4], Vec<usize>> = BTreeMap::new();
        for (ti, c) in cols.iter().enumerate().take(tris.len() / 3) {
            by_col.entry(*c).or_default().push(ti);
        }
        // each color group: welded vertices (tolerance 0.1 mm), degenerate triangles removed, closed / open
        type MeshParts = Vec<([u8; 4], Vec<[f32; 3]>, Vec<[usize; 3]>, bool)>;
        let mut parts: MeshParts = Vec::new();
        for (c, list) in &by_col {
            let mut map: HashMap<[i64; 3], usize> = HashMap::new();
            let mut pts: Vec<[f32; 3]> = Vec::new();
            let mut idx: Vec<[usize; 3]> = Vec::with_capacity(list.len());
            for &ti in list {
                let mut tri = [0usize; 3];
                for j in 0..3 {
                    let v = tris[ti * 3 + j] - base;
                    let key = [(v.x as f64 * 1e4).round() as i64, (v.y as f64 * 1e4).round() as i64, (v.z as f64 * 1e4).round() as i64];
                    tri[j] = *map.entry(key).or_insert_with(|| {
                        pts.push([key[0] as f32 * 1e-4, key[1] as f32 * 1e-4, key[2] as f32 * 1e-4]);
                        pts.len()
                    });
                }
                if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                    idx.push(tri);
                }
            }
            if idx.is_empty() {
                continue;
            }
            // closed = each edge used by exactly two triangles (watertight solid)
            let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
            for t in &idx {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            let closed = edges.values().all(|n| *n == 2);
            parts.push((*c, pts, idx, closed));
        }
        if parts.is_empty() {
            continue;
        }
        // identical geometry already written (fittings, flanges...): an instance of the same representation (IfcMappedItem)
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for (c, pts, idx, _) in &parts {
                c.hash(&mut h);
                for p in pts {
                    for v in p {
                        v.to_bits().hash(&mut h);
                    }
                }
                idx.hash(&mut h);
            }
            h.finish()
        };
        let rep = match rep_maps.get(&key) {
            Some(map) => {
                let op = w.add(&format!("IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#{o3},1.,$)"));
                let mi = w.add(&format!("IFCMAPPEDITEM(#{map},#{op})"));
                st.instances += 1;
                w.add(&format!("IFCSHAPEREPRESENTATION(#{body_ctx},'Body','MappedRepresentation',(#{mi}))"))
            }
            None => {
                let mut items_ids = Vec::new();
                for (col, pts, idx, closed) in &parts {
                    let mut pl = String::with_capacity(pts.len() * 30);
                    for (i, p) in pts.iter().enumerate() {
                        if i > 0 {
                            pl.push(',');
                        }
                        let _ = write!(pl, "({},{},{})", f(p[0] as f64), f(p[1] as f64), f(p[2] as f64));
                    }
                    let plist = // IFC4 has one attribute (CoordList); TagList exists only from IFC4.3
                    w.add(&format!("IFCCARTESIANPOINTLIST3D(({pl}))"));
                    let mut il = String::with_capacity(idx.len() * 16);
                    for (i, t) in idx.iter().enumerate() {
                        if i > 0 {
                            il.push(',');
                        }
                        let _ = write!(il, "({},{},{})", t[0], t[1], t[2]);
                    }
                    let fs = w.add(&format!("IFCTRIANGULATEDFACESET(#{plist},$,{},({il}),$)", if *closed { ".T." } else { ".F." }));
                    st.triangles += idx.len();
                    if *closed {
                        st.closed += 1;
                    }
                    let style = match styles.get(col) {
                        Some(s) => *s,
                        None => {
                            let rgb = w.add(&format!("IFCCOLOURRGB($,{},{},{})", f(col[0] as f64 / 255.0), f(col[1] as f64 / 255.0), f(col[2] as f64 / 255.0)));
                            let sh = w.add(&format!("IFCSURFACESTYLESHADING(#{rgb},{})", f(1.0 - col[3] as f64 / 255.0)));
                            let s = w.add(&format!("IFCSURFACESTYLE($,.BOTH.,(#{sh}))"));
                            styles.insert(*col, s);
                            s
                        }
                    };
                    w.add(&format!("IFCSTYLEDITEM(#{fs},(#{style}),$)"));
                    items_ids.push(fs);
                }
                let list = items_ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
                let shape = w.add(&format!("IFCSHAPEREPRESENTATION(#{body_ctx},'Body','Tessellation',({list}))"));
                // first occurrence: the representation also becomes the map for the next identical elements
                let map = w.add(&format!("IFCREPRESENTATIONMAP(#{ax},#{shape})"));
                rep_maps.insert(key, map);
                let op = w.add(&format!("IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#{o3},1.,$)"));
                let mi = w.add(&format!("IFCMAPPEDITEM(#{map},#{op})"));
                w.add(&format!("IFCSHAPEREPRESENTATION(#{body_ctx},'Body','MappedRepresentation',(#{mi}))"))
            }
        };
        let pds = w.add(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let lvl = if e.storey.trim().is_empty() { "(no level)".to_string() } else { e.storey.clone() };
        let (sid, spl) = storeys[&lvl];
        let bp = w.add(&format!("IFCCARTESIANPOINT(({},{},{}))", f(base.x as f64), f(base.y as f64), f(base.z as f64)));
        let bax = w.add(&format!("IFCAXIS2PLACEMENT3D(#{bp},#{zdir},#{xdir})"));
        let epl = w.add(&format!("IFCLOCALPLACEMENT(#{spl},#{bax})"));
        // the set beats the category mapping, which beats the element's own class
        let mapped: Option<(&str, &str)> = match ov.filter(|o| !o.class.trim().is_empty()) {
            Some(o) => Some((o.class.as_str(), o.ifc_type.as_str())),
            None => rule.map(|r| (r.class.as_str(), r.ifc_type.as_str())),
        };
        let (class, extra, otype) = if let Some((c, ty)) = mapped {
            // a class the writer cannot spell (wrong attribute count) becomes a proxy: never an invalid entity
            let (cl, ex) = ifc_class(c).unwrap_or(("IfcBuildingElementProxy", 2));
            let ty = if ty.trim().is_empty() { ov.map_or("", |o| o.ifc_type.as_str()) } else { ty };
            (cl, ex, if ty.trim().is_empty() { "$".into() } else { step_str(ty) })
        } else {
            match ifc_class(&e.ifc_type) {
                Some((c, x)) => (c, x, "$".to_string()),
                None => ("IfcBuildingElementProxy", 2, if e.ifc_type.trim().is_empty() { "$".into() } else { step_str(&e.ifc_type) }),
            }
        };
        let mut gid = if is_ifc_guid(&e.guid) { e.guid.clone() } else { guid_from(&format!("{}|{}|{}", m.path, e.guid, k)) };
        if !used_guids.insert(gid.clone()) {
            gid = guid_from(&format!("dup|{gid}|{k}"));
            used_guids.insert(gid.clone());
        }
        let tail = vec!["$"; extra].join(",");
        let new_name = ov.map(|o| o.name.trim()).filter(|n| !n.is_empty());
        let el = w.add(&format!(
            "{}({},#{oh},{},$,{},#{epl},#{pds},{tail})",
            class.to_uppercase(),
            step_str(&gid),
            step_str(new_name.unwrap_or(&e.name)),
            otype
        ));
        contained.entry(sid).or_default().push(el);
        st.elements += 1;
        // the properties of the set rule count first (a classification written there is a classification in the file)
        let set_props: Vec<crate::model::Prop> = ov.map(|o| o.props.iter().map(|(g, n, v)| crate::model::Prop { group: g.clone().into(), name: n.clone().into(), value: v.clone().into() }).collect()).unwrap_or_default();
        let all_props: Vec<crate::model::Prop> = if set_props.is_empty() { Vec::new() } else { set_props.iter().chain(e.props.iter()).cloned().collect() };
        for key in element_classes(if set_props.is_empty() { &e.props } else { &all_props }) {
            class_refs.entry(key).or_default().push(el);
        }

        // properties: one IfcPropertySet per group (without those computed by ManageBIM for the tree)
        let mut groups: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
        for p in &e.props {
            if p.name.trim().is_empty() {
                continue;
            }
            let mut g = if p.group.trim().is_empty() { "Properties" } else { &*p.group };
            // remap user tab name -> IFC PropertySet name (Settings.user_tab_map)
            if let Some(rule) = user_tab_map.iter().find(|r| r.enabled && r.user_tab == g) {
                g = &rule.pset_name;
            }
            if !mvd.keep_prop(g, &p.name) {
                continue;
            }
            groups.entry(g.to_string()).or_default().push((&*p.name, &*p.value));
        }
        // set properties: written before the element's own, so they win when a name is in both
        if let Some(o) = ov {
            let mut front: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
            for (g, n, v) in &o.props {
                let g = if g.trim().is_empty() { "Properties" } else { g.as_str() };
                front.entry(g).or_default().push((n.as_str(), v.as_str()));
            }
            for (g, list) in front {
                groups.entry(g.to_string()).or_default().splice(0..0, list);
            }
        }
        if new_name.is_some() && mvd != crate::ifc_mvd::Mvd::Site {
            groups.entry("ManageBIM".to_string()).or_default().push(("Source name", e.name.as_str()));
        }
        if (mvd != crate::ifc_mvd::Mvd::Site) && (!e.ifc_type.is_empty() || !e.guid.is_empty()) {
            let g = "ManageBIM";
            let extra = [
                ("Source IFC type", e.ifc_type.as_str()),
                ("Source GUID", e.guid.as_str()),
                ("Source model", m.name.as_str()),
            ];
            let kept: Vec<_> = extra.into_iter().filter(|(n, _)| mvd.keep_prop(g, n)).collect();
            if !kept.is_empty() {
                groups.entry(g.to_string()).or_default().extend(kept);
            }
        }
        for (g, props) in groups {
            let mut seen = std::collections::HashSet::new();
            let mut ids = Vec::new();
            for (n, v) in props {
                if !seen.insert(n) {
                    continue;
                }
                // the standard sets (Pset_WallCommon...) with the correct type; the rest as text
                let val = crate::ifc_psets::step_value(&g, n, v, &step_str).unwrap_or_else(|| if v.chars().count() <= 255 { format!("IFCLABEL({})", step_str(v)) } else { format!("IFCTEXT({})", step_str(v)) });
                ids.push(w.add(&format!("IFCPROPERTYSINGLEVALUE({},$,{val},$)", step_str(n))));
                st.properties += 1;
            }
            if ids.is_empty() {
                continue;
            }
            let list = ids.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
            let ps = w.add(&format!("IFCPROPERTYSET({},#{oh},{},$,({list}))", step_str(&guid_from(&format!("pset|{gid}|{g}"))), step_str(&g)));
            w.add(&format!("IFCRELDEFINESBYPROPERTIES({},#{oh},$,$,(#{el}),#{ps})", step_str(&guid_from(&format!("rdp|{gid}|{g}")))));
        }
    }
    // IfcClassification (a system) + IfcClassificationReference (a code) + the link to the elements
    let mut systems: BTreeMap<String, u64> = BTreeMap::new();
    for ((system, code, name, uri), els) in &class_refs {
        let sys = *systems.entry(system.clone()).or_insert_with(|| {
            let loc = if system.eq_ignore_ascii_case("IFC") { "'https://identifier.buildingsmart.org/uri/buildingsmart/ifc/4.3'".to_string() } else { "$".to_string() };
            w.add(&format!("IFCCLASSIFICATION($,$,$,{},$,{loc},$)", step_str(system)))
        });
        let loc = if uri.is_empty() { "$".to_string() } else { step_str(uri) };
        let nm = if name.is_empty() { "$".to_string() } else { step_str(name) };
        let r = w.add(&format!("IFCCLASSIFICATIONREFERENCE({loc},{},{nm},#{sys},$,$)", step_str(code)));
        for chunk in els.chunks(5000) {
            let list = chunk.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
            w.add(&format!("IFCRELASSOCIATESCLASSIFICATION({},#{oh},$,$,({list}),#{r})", step_str(&guid_from(&format!("rac|{system}|{code}|{}|{now}", chunk[0])))));
        }
    }
    for (sid, els) in contained {
        for chunk in els.chunks(5000) {
            let list = chunk.iter().map(|i| format!("#{i}")).collect::<Vec<_>>().join(",");
            w.add(&format!("IFCRELCONTAINEDINSPATIALSTRUCTURE({},#{oh},$,$,({list}),#{sid})", step_str(&guid_from(&format!("rcss|{sid}|{}|{now}", chunk[0])))));
        }
    }
    let header = format!(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [{}]'),'2;1');\nFILE_NAME({},{},(''),('ManageBIM'),{},'ManageBIM','');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n",
        mvd.view_name().replace([' ', '.'], ""),
        step_str(&format!("{project}.ifc")),
        step_str(now),
        step_str(&format!("ManageBIM {}", env!("CARGO_PKG_VERSION")))
    );
    (format!("{header}{}ENDSEC;\nEND-ISO-10303-21;\n", w.s), st)
}

/// The classifications of an element, from the two forms of properties:
/// - assigned in ManageBIM (bSDD / catalog): group = the system, "Classification" = "cod — nume",
///   optional "Classification URI";
/// - read from IFC: group "Classification", name = the system, value = the code, "<system> name" = the title.
fn element_classes(props: &[crate::model::Prop]) -> Vec<(String, String, String, String)> {
    let find = |g: &str, n: &str| props.iter().find(|p| *p.group == *g && p.name.eq_ignore_ascii_case(n)).map(|p| p.value.trim().to_string()).unwrap_or_default();
    let mut out = Vec::new();
    for p in props {
        let v = p.value.trim();
        if v.is_empty() {
            continue;
        }
        if p.name.eq_ignore_ascii_case("Classification") && !p.group.eq_ignore_ascii_case("Classification") {
            let (code, name) = match v.split_once(" — ").or_else(|| v.split_once(" - ")) {
                Some((c, n)) => (c.trim().to_string(), n.trim().to_string()),
                None => (v.to_string(), String::new()),
            };
            out.push((p.group.trim().to_string(), code, name, find(&p.group, "Classification URI")));
        } else if p.group.eq_ignore_ascii_case("Classification") && !p.name.ends_with(" name") && !p.name.eq_ignore_ascii_case("Classification URI") {
            out.push((p.name.trim().to_string(), v.to_string(), find(&p.group, &format!("{} name", p.name)), String::new()));
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classification_props_become_references() {
        let p = |g: &str, n: &str, v: &str| crate::model::Prop { group: g.into(), name: n.into(), value: v.into() };
        let props = vec![
            p("IFC", "Classification", "IfcWall — Wall"),
            p("IFC", "Classification URI", "https://identifier.buildingsmart.org/uri/buildingsmart/ifc/4.3/class/IfcWall"),
            p("Classification", "Uniclass 2015", "EF_20_10_20"),
            p("Classification", "Uniclass 2015 name", "Walls"),
        ];
        let c = element_classes(&props);
        assert_eq!(c.len(), 2);
        assert!(c.contains(&("IFC".into(), "IfcWall".into(), "Wall".into(), "https://identifier.buildingsmart.org/uri/buildingsmart/ifc/4.3/class/IfcWall".into())));
        assert!(c.contains(&("Uniclass 2015".into(), "EF_20_10_20".into(), "Walls".into(), String::new())));
    }

    #[test]
    fn step_strings_and_guids() {
        assert_eq!(step_str("it's"), "'it''s'");
        assert_eq!(step_str("ă"), "'\\X2\\0103\\X0\\'");
        // a line break in a description is kept, and neighbours share one run
        assert_eq!(step_str("a\nă\\b"), "'a\\X2\\000A0103\\X0\\\\\\b'");
        let g = guid_from("abc");
        assert_eq!(g.len(), 22);
        assert!(is_ifc_guid(&g));
        assert!(matches!(g.as_bytes()[0], b'0'..=b'3'));
        assert_eq!(g, guid_from("abc"));
        assert_ne!(g, guid_from("abd"));
    }
}
