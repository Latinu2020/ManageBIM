//! Section of `impl App`: the headroom and egress zones of the clash results, in 3D (a mesh of their own on the GPU,
//! not a model: they are not picked, not clashed and not in the tree) and for the web export.
use super::*;
use crate::egress::{Check, Zone};

/// the GPU slot of the zones, out of the way of the models
const ZONE_SLOT: u32 = u32::MAX;
/// the "file" of the zones in the web export
pub const ZONE_PATH: &str = "<space checks>";

impl App {
    /// The colour chosen for a kind of coordination object.
    pub fn coord_color(&self, k: crate::coord_objects::CoordKind) -> [u8; 4] {
        self.settings.clash_ui.zone_col[k as usize]
    }

    /// The open results with a zone: of every headroom / egress test, or only of one.
    pub fn open_zones(&self, only: Option<usize>) -> Vec<(usize, usize)> {
        let mut v = Vec::new();
        for (ti, t) in self.clash.tests.iter().enumerate() {
            if t.special.is_none() || only.is_some_and(|o| o != ti) {
                continue;
            }
            v.extend(
                t.results
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.status != ClashStatus::Resolved && r.zone.is_some())
                    .map(|(ri, _)| (ti, ri)),
            );
        }
        v
    }

    /// The zones of the current clash view: all of the headroom / egress test shown, or the ones of the results chosen
    /// in it; beside an ordinary clash, the ones it stands in.
    fn zones_shown(&self) -> Vec<(usize, usize)> {
        if !self.clash_view() {
            return Vec::new();
        }
        let special = self
            .clash
            .tests
            .get(self.cur_test)
            .is_some_and(|t| t.special.is_some());
        let mut v = self.open_zones(special.then_some(self.cur_test));
        if let Some(f) = self
            .clash
            .focus
            .as_ref()
            .filter(|f| !self.clash.highlight_all && !f.points.is_empty())
        {
            v.retain(|(ti, ri)| {
                let r = &self.clash.tests[*ti].results[*ri];
                if special {
                    return f.points.contains(&Vec3::from(r.point));
                }
                let Some((a, b)) = r.zone.as_ref().map(|z| z.bounds()) else {
                    return false;
                };
                f.points
                    .iter()
                    .any(|p| p.cmpge(a - 2.0).all() && p.cmple(b + 2.0).all())
            });
        }
        v.retain(|(ti, _)| self.zone_look(*ti).is_some_and(|l| l.0));
        v
    }

    /// (shown, colour, name) of the zones of a test
    fn zone_look(&self, ti: usize) -> Option<(bool, [u8; 4], &'static str)> {
        let (k, name) = match self.clash.tests.get(ti)?.special?.0 {
            Check::Headroom => (3, "Headroom zone"),
            Check::Egress => (4, "Egress zone"),
        };
        Some((
            self.settings.clash_ui.zone_on[k],
            self.settings.clash_ui.zone_col[k],
            name,
        ))
    }

    /// The zones as a model: one element per result.
    pub fn zone_model(&self, list: &[(usize, usize)]) -> Model {
        let origin = self.origin_f64();
        let mut elements = Vec::new();
        for (ti, ri) in list {
            let (Some((_, col, ty)), Some(t)) = (self.zone_look(*ti), self.clash.tests.get(*ti))
            else {
                continue;
            };
            let Some((r, z)) = t.results.get(*ri).and_then(|r| Some((r, r.zone.as_ref()?))) else {
                continue;
            };
            let (skin, way) = z.tris();
            let mut colors = vec![col; skin.len()];
            colors.resize(skin.len() + way.len(), [col[0], col[1], col[2], 255]);
            let p = |n: &str, v: String| crate::model::Prop {
                group: "Space check".into(),
                name: n.into(),
                value: v.into(),
            };
            let name = |id: ElemId| {
                self.elem(id)
                    .map(|(_, e)| e.name.clone())
                    .unwrap_or_default()
            };
            elements.push(crate::model::RawElement {
                name: format!("{} - {}", r.name, name(r.a)),
                ifc_type: ty.into(),
                guid: crate::ifc_export::guid_from(&format!("zone|{}|{}", t.name, r.name)),
                storey: self.clash_level_name(r),
                props: vec![
                    p("Test", t.name.clone()),
                    p("Status", r.status.label().into()),
                    p("Item A", name(r.a)),
                    p("Item B", name(r.b)),
                    p("Short by", fmt_len(r.dist.abs() as f64)),
                ],
                colors,
                tris: skin
                    .into_iter()
                    .chain(way)
                    .map(|t| t.map(|v| v.as_dvec3() + origin))
                    .collect(),
                default_hidden: false,
            });
        }
        let raw = crate::model::RawModel {
            lines: None,
            elements,
            info: Vec::new(),
            warnings: Vec::new(),
        };
        Model::from_raw(raw, "Space checks".into(), ZONE_PATH.into(), origin)
    }

    /// Every frame: the zones on the GPU follow the results, the choice and the colours.
    pub fn sync_zones(&mut self) {
        use std::hash::{Hash, Hasher};
        let list = self.zones_shown();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for (ti, ri) in &list {
            let r = &self.clash.tests[*ti].results[*ri];
            (
                ti,
                ri,
                r.point.map(f32::to_bits),
                r.dist.to_bits(),
                r.zone.as_ref().map(|z: &Zone| z.rects.len()),
            )
                .hash(&mut h);
        }
        self.settings.clash_ui.zone_col.hash(&mut h);
        let key = if list.is_empty() {
            0
        } else {
            h.finish().max(1)
        };
        if key == self.zones_key {
            return;
        }
        self.zones_key = key;
        let up = if list.is_empty() {
            Upload::Remove { slot: ZONE_SLOT }
        } else {
            let m = self.zone_model(&list);
            let (pos, nrm) = render::mesh_data(&m);
            Upload::Mesh {
                slot: ZONE_SLOT,
                pos,
                nrm,
                col: m.tri_color.iter().flat_map(|c| [*c; 3]).flatten().collect(),
            }
        };
        self.renderer
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pending
            .push(up);
    }
}
