//! View templates, snapshots of a view and the imported 2D drawings (CAD overlays).

use super::*;

/// A view template saved in the project (Mitcad / Revit View Graphics style).
#[derive(Clone, Serialize, Deserialize)]
pub struct ViewTemplate {
    pub name: String,
    pub hidden: Vec<ElemId>,
    pub section: Section,
    /// the 3D position (camera) before saving - so you return to exactly the same view
    pub cam: Camera,
    pub visual_style: crate::render::VisualStyle,
    pub show_grids: bool,
    pub show_levels: bool,
    pub section_caps: bool,
    /// the colors/transparencies assigned to the elements
    #[serde(default)]
    pub overrides: Vec<(ElemId, [u8; 4])>,
    /// the elements selected at that moment
    #[serde(default)]
    pub selected: Vec<ElemId>,
    /// the measurements in the viewport
    #[serde(default)]
    pub measures: Vec<Measure>,
    /// the active viewpoint filter
    #[serde(default)]
    pub vp_filter: Option<String>,
    /// the template applied automatically when the project opens
    #[serde(default)]
    pub is_default: bool,
    /// short note (what you see in this template)
    #[serde(default)]
    pub note: String,
    /// what the template applies (like „Include" in Revit View Templates): camera, visibility + selection,
    /// section, visual style (+ grids / levels / caps), colors; everything by default
    #[serde(default = "vt_include_all")]
    pub include: [bool; 5],
}

fn vt_include_all() -> [bool; 5] {
    [true; 5]
}

/// the labels of the `ViewTemplate::include` flags
pub const VT_INCLUDE: [&str; 5] = ["Camera", "Visibility", "Section", "Style", "Colours"];

/// A view state in the Undo / Redo history.
#[derive(Clone)]
pub struct ViewSnap {
    pub selected: BTreeSet<ElemId>,
    pub hidden: Arc<HashSet<ElemId>>,
    pub section: Section,
    pub cam: Camera,
    /// the model data changed by the user (properties, colors, materials) - Undo restores them too;
    /// shared (Arc) with the previous snapshot when they did not change
    pub model: Arc<ModelSnap>,
    /// the coordination data (clashes, viewpoints, sets, measures, grids, levels, moves); shared the same way
    pub coord: Arc<CoordSnap>,
}

/// The coordination data in the Undo / Redo history: what the project saves besides the model changes.
#[derive(Clone, Default, PartialEq)]
pub struct CoordSnap {
    pub measures: Vec<Measure>,
    pub sets: Vec<SelSet>,
    pub user_grids: Vec<UserGrid>,
    pub use_user_grids: bool,
    pub user_levels: Vec<UserLevel>,
    pub level_zero: f64,
    pub use_user_levels: bool,
    pub model_xf: Vec<ModelXf>,
    pub elem_offsets: HashMap<ElemId, [f32; 3]>,
    pub elem_scale: HashMap<ElemId, [f32; 3]>,
    pub viewpoints: Vec<Viewpoint>,
    /// last: the largest, compared only when everything else is equal
    pub clash_tests: Vec<ClashTest>,
}

/// The user changes to the model, in the Undo / Redo history.
#[derive(Clone, Default)]
pub struct ModelSnap {
    pub sig: u64,
    pub user_params: Vec<UserParam>,
    pub overrides: HashMap<ElemId, [u8; 4]>,
    pub materials: Vec<crate::materials::Material>,
    pub mat_assign: Vec<MatAssign>,
}

/// The most overlay lines the 3D view draws in one frame (only the ones inside the view are counted).
pub const OVERLAY_DRAW_LIMIT: usize = 300_000;

/// What the background thread is currently reading from a DWG / DXF.
pub enum CadImportKind {
    /// a 2D overlay (`import_overlay`): the drawing's lines + its cut plane
    Overlay,
    /// grid lines (`import_grids_cad`): tagged axes on a layer
    Grids { layer: Option<String> },
}

/// A DWG / DXF read on a background thread, so the UI stays responsive on large drawings.
pub struct CadImportJob {
    pub path: String,
    pub kind: CadImportKind,
    pub rx: std::sync::mpsc::Receiver<CadImportResult>,
    pub started: std::time::Instant,
}

pub enum CadImportResult {
    Overlay(Result<(crate::model::CadSegs, Option<crate::formats::CutPlane>), String>),
    Grids(Result<crate::formats::CadGrids, String>),
}

/// A 2D drawing (DWG / DXF) placed over the model at an elevation, with offset and rotation.
#[derive(Clone, Serialize, Deserialize)]
pub struct CadOverlay {
    pub name: String,
    pub path: String,
    /// elevation (m, local scene coordinates)
    pub z: f32,
    /// offset (m) and rotation (degrees, around the scene origin)
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
    #[serde(default)]
    pub rot_deg: f32,
    /// None = horizontal plane at Z; Some(0) = vertical YZ plane at Y=z (Front/Back);
    /// Some(1) = vertical XZ plane at X=z (Left/Right)
    #[serde(default)]
    pub vert: Option<u8>,
    /// the drawing was exported mirrored (Back / Right); on the way back it is mirrored again
    #[serde(default)]
    pub mirror: bool,
    #[serde(default = "yes_bool")]
    pub visible: bool,
    #[serde(default = "overlay_color")]
    pub color: [u8; 3],
    #[serde(default = "overlay_opacity")]
    pub opacity: f32,
    /// the lines (x1, y1, x2, y2) in scene coordinates; reread from the file when the project opens
    #[serde(skip)]
    pub segs: Arc<Vec<[f32; 4]>>,
}

/// default value `true` for the settings fields added later (serde)
pub fn yes_default() -> bool {
    true
}

fn yes_bool() -> bool {
    true
}

fn overlay_color() -> [u8; 3] {
    [255, 120, 60]
}

fn overlay_opacity() -> f32 {
    0.85
}
