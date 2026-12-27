//! Application state and logic (without the panel drawing, which lives in ui.rs).
use crate::camera::Camera;
use crate::clash::{self, ClashStatus, ClashType};
use crate::model::{Aabb, CadSegs, ElemId, Element, Model};
use crate::render::{self, FrameParams, Renderer, Upload};
use crate::timeline::{self, SimState, Task};
use glam::{DVec3, Mat4, Vec3, Vec4};
use crate::anim::{Animation, Background, RenderSettings};
use crate::video::{Frame, VideoFormat};
use crate::materials::{MatAssign, MatTarget, Material};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Instant;

mod selection;
mod search;
mod project;
mod transforms;
mod routing;
mod analysis;
mod issues;
pub(crate) mod clash_logic;
mod anim;
mod materials;
mod history;
mod export;
mod walk_actions;
mod grids;
mod autosave;
mod sync;
mod userprops;
mod coord;
mod zones;
pub use zones::ZONE_PATH;
mod mcp_tools;
mod review_actions;
mod minutes;
mod workflow_actions;
mod measure_types;
mod search_types;
mod clash_types;
mod project_types;
mod raytrace;
pub mod recent_thumbs;
mod cad_export;
mod states;
mod view_types;
pub use view_types::*;
pub use issues::{SiteFile, SiteItem};
pub use transforms::{z_angle, write_mbref, StartAction, XformMode, XformPick};
pub use userprops::{apply_user_params, apply_user_params_shadow, prop_display_name, user_key, PropImport, UserParam, UserPropKey, UserShadow, USER_GROUP};
pub use grids::{add_storeys, generate_grid, generate_grid_axes, grid_bubble_default, grid_dxf, grid_ext_default, grid_label, grid_location_in, parse_axes, slide_apart, stagger, transform_grids, GridData, GridGen, UserGrid};
pub use states::*;
pub use autosave::{autosave_dir, fmt_time, Autosave};
pub use cad_export::*;
pub use raytrace::RtState;
pub use clash_types::*;
pub use measure_types::*;
pub use project_types::*;
pub use project::{available_memory, estimated_memory};
pub use issues::{parse_issue_updates, IssueUpdate};
pub use search_types::*;

#[path = "walk.rs"]
pub mod walk;

/// How an element looks on screen. We keep the last look sent to the GPU so that we update
/// only the elements that changed (a selection click no longer resends the whole model).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Look {
    /// forced color (override / clash / 4D / material); None = the color from the file
    pub col: Option<[u8; 4]>,
    /// material parameters for the shader
    pub gpu: [u8; 4],
    pub sel: bool,
    pub hidden: bool,
}

/// The colors + materials (4 bytes / vertex, 3 vertices / triangle) for the triangles of one element.
/// `tint` = the selection color and how much it covers the element color (Settings › Selection).
fn fill_look(l: &Look, tri_color: &[[u8; 4]], col: &mut [u8], mat: &mut [u8], tint: ([u8; 3], f32)) {
    let ([sr, sg, sb], k) = tint;
    let keep = 1.0 - k;
    for (t, tc) in tri_color.iter().enumerate() {
        let mut c = l.col.unwrap_or(*tc);
        if l.sel {
            c = [(c[0] as f32 * keep + sr as f32 * k) as u8, (c[1] as f32 * keep + sg as f32 * k) as u8, (c[2] as f32 * keep + sb as f32 * k) as u8, c[3].max(200)];
        }
        if l.hidden {
            c[3] = 0;
        }
        for v in 0..3 {
            let o = (t * 3 + v) * 4;
            col[o..o + 4].copy_from_slice(&c);
            mat[o..o + 4].copy_from_slice(&l.gpu);
        }
    }
}

/// The whole color buffer of a model, filled in parallel (each element has its own range).
fn full_colors(slot: u32, m: &Model, looks: &[Look], tint: ([u8; 3], f32)) -> Upload {
    use rayon::prelude::*;
    let n = m.tri_color.len() * 12;
    let (mut col, mut mat) = (vec![0u8; n], vec![0u8; n]);
    {
        let mut jobs = Vec::with_capacity(m.elements.len());
        let (mut rc, mut rm) = (&mut col[..], &mut mat[..]);
        for (ei, e) in m.elements.iter().enumerate() {
            let len = e.tri_count as usize * 12;
            let (c, rest_c) = std::mem::take(&mut rc).split_at_mut(len);
            let (k, rest_m) = std::mem::take(&mut rm).split_at_mut(len);
            rc = rest_c;
            rm = rest_m;
            jobs.push((ei, c, k));
        }
        jobs.into_par_iter().with_min_len(64).for_each(|(ei, c, k)| {
            let e = &m.elements[ei];
            fill_look(&looks[ei], &m.tri_color[e.tri_start as usize..(e.tri_start + e.tri_count) as usize], c, k, tint);
        });
    }
    Upload::Colors { slot, col, mat }
}

/// Adds the extension if missing ("raport" -> "raport.csv").
fn with_ext(path: &str, ext: &str) -> String {
    if path.to_lowercase().ends_with(&format!(".{ext}")) {
        path.to_string()
    } else {
        format!("{path}.{ext}")
    }
}

/// The property values (category, name) of an element. Category "Item" = the standard fields.
pub fn elem_values<'a>(m: &'a Model, e: &'a Element, cat: &str, prop: &str) -> Vec<&'a str> {
    if cat == ITEM_CAT {
        let v = match prop {
            "Name" => e.name.as_str(),
            "IFC Type" => e.ifc_type.as_str(),
            "Level" => e.storey.as_str(),
            "Model" => m.name.as_str(),
            "GlobalId" => e.guid.as_str(),
            _ => return Vec::new(),
        };
        return vec![v];
    }
    e.props.iter().filter(|p| p.group.eq_ignore_ascii_case(cat) && p.name.eq_ignore_ascii_case(prop)).map(|p| &*p.value).collect()
}

/// The last modification date of a file (None if it does not exist / cannot be read).
fn file_mtime(path: &str) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// %LOCALAPPDATA%\ManageBIM\Inbox - the add-ins write here when they send the model directly to ManageBIM.
pub fn inbox_dir() -> Option<std::path::PathBuf> {
    let d = crate::formats::data_root()?.join("ManageBIM").join("Inbox");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

// ====================================================================== types

pub struct ReportJob {
    /// 0 html, 1 xlsx, 2 bcf
    pub kind: u8,
    pub path: String,
    pub idx: usize,
    pub phase: u8,
    pub wait: u32,
    pub items: Vec<crate::markup::ReportItem>,
    pub saved_cam: Camera,
    pub saved_section: Section,
    pub saved_hidden: HashSet<ElemId>,
    pub saved_vp: Option<usize>,
    /// the exported viewpoints (all of them or only those in one folder)
    pub list: Vec<usize>,
    /// frames waited after the requested screenshot (stop if it does not come)
    pub shot_wait: u32,
}

pub fn png_rgb(png_data: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(png_data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0u8; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let rgb: Vec<u8> = match info.color_type {
        png::ColorType::Rgb => px.to_vec(),
        png::ColorType::Rgba => px.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2]]).collect(),
        _ => return None,
    };
    Some((rgb, info.width, info.height))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NavMode {
    Orbit,
    Walk,
    /// left click + drag = lateral movement (like Pan in Navisworks)
    Pan,
}

/// Which clashes of the test go in the Excel report.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClashRows {
    /// New, Active and Reviewed
    Open,
    /// the rows selected in the results
    Selected,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    OpenModel { append: bool },
    OpenProject,
    SaveProject,
    ExportClashHtml,
    ExportClashPdf,
    /// the clashes of the current test in Excel, each with its picture
    ExportClashExcel(ClashRows),
    ExportClashCsv,
    ExportClashBcf,
    ExportIfc,
    ExportGlb,
    SharedFolder,
    SelectScriptsDir,
    PublishBimd,
    ImportGridsCad,
    ExportReference,
    ExportClashMatrix,
    ImportClashTests,
    ImportUserProps,
    ExportUserProps,
    ExportClashTestsCsv,
    ExportWeb,
    ImportSiteNotes,
    /// a photo for the clash or issue chosen in Site updates (`site_target`)
    SitePhoto,
    SaveWorkflow,
    OpenWorkflow,
    /// the workflow as a .rhai script (runs from Script › Run, does the same as Run here)
    ExportWorkflowRhai,
    ExportAsBuilt,
    ExportSectionCad,
    ExportSectionPdf,
    /// the Clash Map sheet with markers, numbers and a legend (DWG / DXF)
    ExportClashMapCad,
    /// the Clash Map sheet on a PDF sheet with a title block
    ExportClashMapPdf,
    /// the sheet with several views of the section box (elevations + top view)
    ExportMultiView,
    ExportCobie,
    ImportOverlay,
    ImportCheckRules,
    ExportCheckRules,
    ExportIds,
    ExportCheckXlsx,
    ExportCheckBcf,
    ExportGrids,
    ExportClashNavis,
    ImportBcf,
    ImportTasksCsv,
    ExportTasksCsv,
    ExportCache(usize),
    ExportSets,
    ImportSets,
    ExportVideo,
    RenderImage,
    ExportPathTrace,
    ImportTextures,
    ImportPbr,
    ImportPbrFolder,
    ExportVpHtml,
    ExportVpXlsx,
    ExportHealthXlsx,
    HealthCompareProject,
    ExportVpPdf,
    /// Batch export: destination folder, 3 reports (PDF / HTML / Excel) + STATUS
    ExportBatch,
    /// Shareable settings profile (.mbprofile)
    ExportSettingsProfile,
    ImportSettingsProfile,
    ExportBcf,
    ExportNavisXml,
    ImportNavisXml,
    ExportNavisSets,
    ExportNavisClash,
    ExportMaterials,
    ImportMaterials,
    MaterialTexture,
    MaterialNormal,
    MaterialRoughness,
    MaterialMetallic,
    MaterialAo,
    MaterialHeight,
    ExportMaterialX,
    ExportMaterialOne,
    ExportDashboardPdf,
    ExportDashboardDocx,
    ExportMinutes,
    ImportMaterialX,
    LoadHdri,
    ExportIfcMap,
    ImportIfcMap,
    ImportClassifications,
    ExportClassifications,
    ExportProfile,
    ImportProfile,
    ExportCompare,
    ImportCompare,
    ExportCompareCsv,
    ExportCompareParamsCsv,
    ExportQuickChecksCsv,
    ExportTree,
    ImportTree,
    ExportQtoXlsx,
    ExportQtoCsv,
    ExportQtoTemplate,
    ImportQtoTemplate,
    ImportPriceCatalog,
    ExportCostXlsx,
    ExportCostCsv,
}

pub struct PathPrompt {
    pub purpose: Purpose,
    pub text: String,
}

enum LoadMsg {
    Progress(f32, String),
    Done(Result<(Arc<Model>, Option<String>), String>),
}

pub struct LoadJob {
    pub slot: usize,
    pub path: String,
    pub progress: f32,
    pub stage: String,
    rx: Receiver<LoadMsg>,
    /// the Cancel button on the progress bar
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
    /// the memory the file needs, roughly (`estimated_memory`)
    need: u64,
    /// through the installed Navisworks (a .rvt the user chose to convert)
    navis: bool,
    /// still in the queue: what the loading thread needs when its turn comes (`App::start_waiting`)
    waiting: Option<LoadSpec>,
}

impl LoadJob {
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }
}

struct LoadSpec {
    tx: Sender<LoadMsg>,
    force_cache: bool,
    layer_filter: Option<Vec<String>>,
}

/// A .rvt the built-in reader could not open: the user decides whether Navisworks converts it.
pub struct RvtFailed {
    pub slot: usize,
    pub path: String,
    pub reason: String,
}

/// Background .bimd operations (publish / open)
enum BimdMsg {
    Progress(f32, String),
    Done(Result<String, String>), // success message or error
}

pub struct BimdJob {
    pub kind: BimdKind,
    /// opening: the date of the file when its reading began
    pub stamp: Option<std::time::SystemTime>,
    pub path: String,
    pub progress: f32,
    pub stage: String,
    /// false once the project it was started from is closed: its end must not change what Save writes to
    pub current: bool,
    rx: Receiver<BimdMsg>,
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum BimdKind {
    Publish,
    Open,
}

pub struct ClashJob {
    pub test: usize,
    pub prog: Arc<clash::Progress>,
    rx: Receiver<Vec<clash::Found>>,
    pub started: Instant,
}

pub struct RenderJob {
    pub anim: usize,
    pub frame: u32,
    pub frames: u32,
    pub fps: u32,
    pub ss: u32,
    pub w: u32,
    pub h: u32,
    pub tx: Option<std::sync::mpsc::SyncSender<Frame>>,
    pub done: Receiver<Result<(), String>>,
    pub path: std::path::PathBuf,
    pub waiting: bool,
    pub started: Instant,
    pub saved_sel: BTreeSet<ElemId>,
    /// Render with materials: the previous view style and materials (restored at the end)
    pub saved_style: Option<(crate::render::VisualStyle, bool)>,
}

pub enum Action {
    Select(Vec<ElemId>, bool),
    Hide(Vec<ElemId>),
    Show(Vec<ElemId>),
    Isolate(Vec<ElemId>),
    ShowAll,
    Focus(Vec<ElemId>),
    FocusClash(usize, usize),
    FocusClashes(usize, Vec<usize>),
    /// removes the models (the slots) from the project; the files on disk stay untouched
    RemoveModels(Vec<usize>),
    /// a click on a file in the Selection Tree: (slot, Ctrl, Shift)
    PickModel(usize, bool, bool),
}

/// A grid import waiting for confirmation: (file, (layer, count) rows, chosen layer).
pub type GridImport = (String, Vec<(String, usize)>, String);

/// A 2D drawing: its lines, its texts, the axis and the position of the cut plane.
pub type LiveDrawing = (CadSegs, Vec<CadText>, usize, f32);

/// The edges beyond a cut, by the key of the view and the models; shared with the thread that computes them.
pub type HlrCache = Arc<std::sync::Mutex<Option<(String, Arc<crate::hlr::HlrResult>)>>>;

pub struct App {
    pub models: Vec<Option<Arc<Model>>>,
    pub trees: Vec<Option<ModelTree>>,
    pub origin: Arc<Mutex<Option<DVec3>>>,
    pub renderer: Arc<Mutex<Renderer>>,
    pub cam: Camera,
    /// point lights placed in the model (lamps)
    pub lights: Vec<crate::lights::SceneLight>,
    /// the light selected in the Lighting panel / viewport
    pub light_sel: Option<usize>,
    /// UCS axis (0=X, 1=Y, 2=Z) grabbed for moving the light
    pub light_axis: Option<usize>,
    /// rotating the light direction through the gizmo circle: (rotation axis 0=X 1=Y 2=Z, the angle from the
    /// previous frame, true = angle measured on screen - the circle plane is seen edge-on)
    pub light_rot: Option<(usize, f32, bool)>,
    /// the light gizmo mode: false = Move (the arrows), true = Rotate (the circles)
    pub light_rotate_mode: bool,
    /// the search filter in the classification catalog
    pub class_search: String,
    /// the coordination objects (clearance / provision for void / placeholder) and their virtual model
    pub coord_objects: Vec<crate::coord_objects::CoordObject>,
    pub coord_slot: Option<usize>,
    /// all the coordination objects switched off in the 3D view (the button in the bar under it)
    pub coord_off: bool,
    /// what the headroom / egress zones on the GPU were made from (0 = none)
    pub zones_key: u64,
    pub coord_sel: Option<usize>,
    pub coord_open: bool,
    /// the type chosen from the ribbon, waits for the user confirmation in the window (not created automatically)
    pub coord_pending: Option<crate::coord_objects::CoordKind>,
    /// the face of the coordination object dragged with the mouse (0..5 = -X +X -Y +Y -Z +Z, 6 = move in plane)
    pub coord_drag: Option<usize>,
    /// the coordination objects gizmo: 0 = Resize (faces), 1 = Move (X/Y/Z), 2 = Rotate (vertical)
    pub coord_mode: u8,
    /// the cursor angle at the previous step of the rotation
    pub coord_rot_last: Option<f32>,
    /// the margin of the maintenance zones around the selection and of the automatic voids (m)
    pub coord_margin: f32,
    pub void_margin: f32,
    /// the Classification window (local catalog + online bSDD)
    pub class_open: bool,
    /// 0 = local catalog, 1 = online bSDD
    pub class_tab: usize,
    pub selected: BTreeSet<ElemId>,
    pub primary: Option<ElemId>,
    pub hidden: HashSet<ElemId>,
    pub overrides: HashMap<ElemId, [u8; 4]>,
    pub colors_dirty: bool,
    pub ribbon_tab: usize,
    /// the health shown in Properties without a selection: (the open models, their health)
    pub overview_health: Option<(Vec<usize>, Option<crate::health::Overview>)>,
    pub layout_saved: crate::layout::UiLayout,
    pub tool: Tool,
    pub measures: Vec<Measure>,
    pub cur_measure: Vec<Vec3>,
    pub section: Section,
    pub viewpoints: Vec<Viewpoint>,
    pub sets: Vec<SelSet>,
    /// Sets → IFC: class / name / properties a set gets on IFC export (part of the project)
    pub set_ifc: Vec<crate::ifc_sets::SetRule>,
    pub find_rules: Vec<SearchRule>,
    pub find_count: Option<usize>,
    /// Clash Detective: the tests, the running job and the display of the results.
    pub clash: ClashState,
    /// Render materials: the assignment rules, the library window and its thumbnails.
    pub mats: MaterialsState,
    /// The MCP server for AI assistants: the server, its window and status, a capture waiting for its image.
    pub mcp: McpState,
    pub cur_test: usize,
    pub cur_result: Option<usize>,
    pub sel_results: BTreeSet<usize>,
    pub open_groups: HashSet<String>,
    pub find_in_selection: bool,
    pub group_cell: f32,
    /// Model focus: ribbon and panels hidden, the properties stay floating (maximum space for the model)
    pub immersive_mode: bool,
    /// the layout saved before Model focus, so it can be restored exactly
    pub saved_layout: Option<crate::layout::UiLayout>,
    /// the maximized floating windows (the ⤢ button in the header)
    pub float_max: std::collections::HashSet<crate::layout::Panel>,
    pub tasks: Vec<Task>,
    pub cur_task: Option<usize>,
    pub loads: Vec<LoadJob>,
    pub bimd_jobs: Vec<BimdJob>,
    pub toasts: Vec<(String, Instant, bool)>,
    pub log: Vec<String>,
    pub project_path: Option<String>,
    pub prompt: Option<PathPrompt>,
    pub pending_project: Option<ProjectFile>,
    pub pivot: Option<Vec3>,
    pub last_frame: Instant,
    pub fps: f32,
    /// what the last frame drew after culling (Performance panel / MCP `get_performance`)
    pub perf: crate::render::DrawStats,
    /// milliseconds the last `draw_lists` took on the processor (the benchmark reports it)
    pub draw_ms: f32,
    /// milliseconds per part of `ui()` in the last frame: ribbon, status bar, panels, viewport, navigation + ticks, windows, the start (benchmark)
    pub prof: [f32; 7],
    pub show_help: bool,
    pub show_about: bool,
    /// the Add-ins window: the Autodesk programs found when it was opened (None = closed)
    pub addins_found: Option<Vec<crate::addin_install::Found>>,
    /// what the last add-in installer answered, when it failed
    pub addins_error: String,
    /// the close confirmation (window X / Alt+F4 / File › Exit) and the "already confirmed" flag
    pub exit_ask: bool,
    pub exit_ok: bool,
    /// the Lighting window (View › Scene)
    pub show_light: bool,
    /// physical pixels per logical point (for the point size)
    pub ppp: f32,
    /// grids and levels on the model (computed once per model)
    pub grid_cache: std::cell::RefCell<HashMap<usize, (usize, Arc<GridData>)>>,
    /// levels: the user's own levels, the project zero and the display switches
    pub level: LevelState,
    pub show_grids: bool,
    /// autosave + recovery after an unexpected close
    pub autosave: Autosave,
    /// the shared folder for issues (network / SharePoint); None = not shared
    pub shared_dir: Option<String>,
    /// the notes files of the web viewer already applied from the shared folder (by file name: each is applied once)
    pub site_notes_done: Vec<String>,
    /// the Site updates window (notes and photos from the web viewer)
    pub site_open: bool,
    /// the day of the last coordination meeting minutes (YYYY-MM-DD), kept with the project
    pub last_meeting: String,
    pub shared: crate::shared::SharedState,
    /// new, empty project (New): no start page, with Save available
    pub blank_project: bool,
    /// grids created in ManageBIM (real coordinates, meters)
    pub user_grids: Vec<UserGrid>,
    pub use_user_grids: bool,
    /// the size of the grid bubbles (px) and the extension of the lines beyond the ends (m)
    pub grid_bubble: f32,
    pub grid_ext: f32,
    pub show_grids_editor: bool,
    /// the panel opened from an auto-hide area and the last time the mouse was over it
    pub flyout: Option<(crate::layout::Dock, crate::layout::Panel)>,
    pub flyout_seen: Instant,
    /// relocation in progress (move / rotate / align to face)
    pub xform: Option<XformPick>,
    pub relocate_selection: bool,
    /// selection window in progress (the start point, on screen)
    pub box_start: Option<[f32; 2]>,
    /// the IFC export: only the selection (true) or everything visible
    pub ifc_selection: bool,
    /// the web export: only the selection
    pub web_selection: bool,
    /// the next web export is the light version for phones (`web::PHONE_TRIANGLES`)
    pub web_light: bool,
    /// Live Link (selection synchronized with Revit / Navisworks)
    pub sync: crate::sync::SyncState,
    /// as-built: the result, the parameters, the window, the elements colored by us
    pub asbuilt: Option<Vec<crate::asbuilt::ElemResult>>,
    pub asbuilt_params: crate::asbuilt::Params,
    pub asbuilt_open: bool,
    pub asbuilt_show: bool,
    pub asbuilt_painted: Vec<ElemId>,
    pub asbuilt_filter: Option<crate::asbuilt::Status>,
    /// the command palette (Ctrl+K)
    pub palette_open: bool,
    pub palette_q: String,
    pub palette_sel: usize,
    /// the settings search query (filters the settings sections)
    pub settings_palette_query: String,
    /// the built-in manual
    pub manual_open: bool,
    pub manual_page: usize,
    pub manual_q: String,
    /// Cut to DWG: on an A3 sheet with title block (otherwise 2D in Model space)
    pub cad_sheet: bool,
    /// the 2D drawings in model space: metres per millimetre of label on paper
    pub cad_u: f64,
    pub site_target: Option<SiteItem>,
    pub site_files: Vec<SiteFile>,
    pub site_picked: Vec<String>,
    pub site_kept: Vec<String>,
    /// Cut to DWG: full plan (hatch, labels, grids with dimensions, levels on sections)
    pub cad_annotate: bool,
    /// Cut to DWG: include the chain dimensions in the exported drawing
    pub cad_dims: bool,
    /// Cut to DWG: include the level lines + their labels in the exported drawing
    pub cad_levels: bool,
    /// Cut to DWG: hatch on the cut elements (off = clean drawing, outline only)
    pub cad_hatch: bool,
    /// the 2D drawing: the visible edges of the shape behind the cut plane (like the views in Inventor)
    pub cad_visible_edges: bool,
    /// the 2D drawing: the hidden edges, with a dashed line
    pub cad_hidden_edges: bool,
    /// the cache of the visible / hidden lines (key = the view + the models), the computation is expensive
    pub hlr_cache: HlrCache,
    /// the key of the 2D View edges being computed on a thread (None = none)
    pub hlr_busy: Arc<std::sync::Mutex<Option<String>>>,
    /// the same for the Clash Map plan: its own slot, so the Clash Map and the 2D View windows never
    /// overwrite each other's projection (each would recompute it, ~0.3 s, on every frame)
    pub hlr_cache_map: HlrCache,
    pub hlr_busy_map: Arc<std::sync::Mutex<Option<String>>>,
    /// the point cloud drawing of the 2D section (the contour lines cost more than a frame): by the cut and the settings
    pub cloud_cache: std::sync::Mutex<Option<(String, CadSegs)>>,
    /// the drawing of the 2D View window, by everything it depends on: the window asks for it on every frame
    pub live_cache: std::sync::Mutex<Option<(String, Option<Arc<LiveDrawing>>)>>,
    /// picking a face of the section box with the mouse, for the 2D drawing
    pub face_pick: bool,
    /// the view history (Undo / Redo): the states, the current position, the signature of the last state
    pub hist: Vec<ViewSnap>,
    /// view templates saved in the project, applied with one click
    pub view_templates: Vec<ViewTemplate>,
    /// the manage window for the view templates
    pub view_templates_open: bool,
    /// the index of the current template (for ◀ ▶ navigation next to the cube)
    pub vt_current: usize,
    /// a View Template was applied explicitly (otherwise the new viewpoints are not linked to any)
    pub vt_applied: bool,

    pub hist_pos: usize,
    pub hist_sig: u64,
    /// 2D drawings overlaid on the model and their window
    pub overlays: Vec<CadOverlay>,
    pub overlay_open: bool,
    /// a DWG / DXF overlay or grid import running on a background thread (the UI stays responsive); the step polls it
    pub cad_import: Option<CadImportJob>,
    /// the Multi view window: the ticked views (Front, Right, Back, Left, Top, Bottom), distance (m, 0 = auto), titles
    pub mv_open: bool,
    pub mv_views: [bool; 6],
    pub mv_gap: f32,
    pub mv_titles: bool,
    pub mv_cache: Option<(String, Arc<MultiViewSheet>)>,
    /// the 2D preview: zoom (1 = fits the window) and pan (pixels)
    pub prev_zoom: f32,
    pub prev_pan: [f32; 2],
    /// the title block of the sheets (PDF / DWG) and its editing window
    pub title_block: crate::pdf::TitleBlock,
    pub title_block_open: bool,
    /// the section box face being dragged now (0..5: -X +X -Y +Y -Z +Z)
    pub box_drag: Option<usize>,
    pub show_clash_matrix: bool,
    /// separate Clash Map window with suggestions (opened from the Clash panel)
    pub show_clash_map: bool,
    /// zoom/pan of the 2D clash map: (zoom, pan x, pan y)
    pub clash_map_view: (f32, f32, f32),
    /// Clash Map level band (floor, ceiling) in local z while the window is open: the window
    /// makes its own section box (floor .. top plane) and restores the user's on close
    pub clash_map_band: Option<(f32, f32)>,
    pub clash_map_saved_section: Option<Section>,
    /// the clearances of the clash advice, saved with the project
    pub clash_clearances: crate::clash_advice::Clearances,
    /// the last grid import from DWG / DXF: the file, the layers with lines, the layer used
    pub grid_import: Option<GridImport>,
    /// the grid generator (the origin and direction can be picked with a click in the model)
    pub grid_gen: GridGen,
    /// picking in 3D: 0 nothing, 1 the origin, 2 the direction of the first grid
    pub grid_pick: u8,
    /// OSNAP active (F3 toggles); when off, snapping to geometry is disabled
    pub osnap_on: bool,
    /// Split-view: the second viewport (comparison). its own camera/section.
    pub split_view: bool,
    /// the splitter position (0.05..0.95) - dragged with the mouse
    pub split_ratio: f32,
    /// cameras synchronized between the two halves
    pub split_link: bool,
    /// batch export queue (kind, path) - runs sequentially
    pub batch_queue: Vec<(u8, String)>,
    /// the camera and section of the right half
    pub cam_b: crate::camera::Camera,
    pub section_b: crate::app::Section,
    /// the project opened from a .bimd: Save publishes it there again
    pub bimd_path: Option<String>,
    /// the project file and its date when it was opened or saved here (see `save_now`)
    pub disk_stamp: Option<(String, std::time::SystemTime)>,
    /// the "changed on disk" question before Save replaces it
    pub confirm_overwrite: bool,
    /// the "save?" question before returning to the start page
    pub confirm_start: bool,
    /// the start page shown over the open project (like Navisworks: back arrow to the project)
    pub show_start: bool,
    /// what to do after the "save?" question (open / new project from the start page)
    pub start_pending: Option<StartAction>,
    /// the next file chosen in the Open dialog opens in a NEW window (set by the start page while a
    /// project is open; cleared by every other file dialog, so a cancelled dialog cannot leak into the next)
    pub open_in_new_window: bool,
    /// test hook: open the File menu on the next frame (screenshot checks)
    pub test_file_menu: bool,
    /// start page: sorting (0 last opened, 1 name, 2 modification date, 3 type), search, list / grid
    pub start_sort: u8,
    pub start_search: String,
    pub start_list: bool,
    pub override_color: [u8; 4],
    pub min_dist_result: Option<(f32, Vec3)>,
    pub cache_types: Vec<String>,
    pub cache_props: Vec<String>,
    pub prop_index: PropIndex,
    pub find_models_off: HashSet<usize>,
    pub prop_checked: BTreeSet<(String, String, String)>,
    pub prop_filter: String,
    pub editing_set: Option<usize>,
    /// geometry as loaded (for Reset) + applied transforms
    pub base_models: Vec<Option<Arc<Model>>>,
    pub model_xf: Vec<ModelXf>,
    pub elem_offsets: HashMap<ElemId, [f32; 3]>,
    /// scale per element (SketchUp style) - non-destructive
    pub elem_scale: HashMap<ElemId, [f32; 3]>,
    pub xf_draft: HashMap<usize, ModelXf>,
    pub move_delta: [f64; 3],
    pub move_target: Option<[f64; 3]>,
    pub animations: Vec<Animation>,
    pub cur_anim: usize,
    pub render: RenderSettings,
    pub anim_play: Option<f32>,
    pub anim_time: f32,
    pub anim_loop: bool,
    /// ping-pong (P.P. in Navisworks): at the end, the animation goes backwards
    pub anim_pp: bool,
    /// Import 4D: after importing the schedule the 4D animation is created
    pub anim_4d_pending: bool,
    /// a model was loaded: the TimeLiner tasks without elements are linked again
    pub relink_tasks: bool,
    /// the playback direction: 1 forward, -1 backward
    pub anim_dir: f32,
    /// the state of the animated objects at the current time: element -> (rgba color, visible)
    pub anim_obj: HashMap<ElemId, ([u8; 4], bool)>,
    /// Record: recording the navigation in real time (start, keyframes)
    pub anim_rec: Option<(Instant, Vec<crate::anim::Keyframe>)>,
    pub anim_sim_active: bool,
    pub render_job: Option<RenderJob>,
    /// the final render (Render › Path Trace): job, window, picture, settings
    pub pt: PathTraceState,
    /// the last font applied (so we reinstall the fonts only on change)
    pub font_family_cur: String,
    /// the cut plane is dragged with the mouse in 3D (the part from the cube)
    pub cut_drag: bool,
    /// the script console window (the Rhai engine is enabled in 0.28)
    pub script_open: bool,
    pub script_help_open: bool,
    /// the current scenario of the visual script editor (steps that generate Rhai code)
    pub scenario: crate::script_builder::Scenario,
    /// the model properties for the visual editor (key = the signature of the loaded models)
    pub scenario_index: Option<(u64, std::sync::Arc<crate::script_builder::PropIndex>)>,
    /// the application settings window (View › Settings / the ⚙ button)
    pub settings_open: bool,
    /// test-only window selector for UI screenshot smoke tests
    pub test_window: String,
    /// interactive Ray Trace view (GPU path tracing in the viewport, like Navisworks)
    pub rt: RtState,
    /// the IFC Mapping window (BIM › Map classes)
    pub ifc_map_open: bool,
    /// the 2D CAD window (DWG / DXF drawings)
    pub cad2d: crate::cad2d::State,
    /// Display > Lines / Text: the lines and texts of drawings in the 3D view (as in Navisworks)
    pub show_lines: bool,
    pub show_text: bool,
    pub still_path: Option<String>,
    /// (width, height, capture the live Ray Trace view instead of rendering again)
    pub pending_capture: Option<(u32, u32, bool)>,
    /// the recent files whose picture is being taken, and the pictures read so far (start page)
    pub thumb_wait: Vec<String>,
    pub recent_thumbs: HashMap<String, Option<eframe::egui::TextureHandle>>,
    /// the image (Render Image): the previous view (style, materials, selection), restored after the capture
    pub still_restore: Option<(crate::render::VisualStyle, bool, BTreeSet<ElemId>)>,
    /// frames to wait before the capture (the new colors / materials reach the GPU)
    pub still_wait: u8,
    pub ffmpeg: Option<bool>,
    pub orbit_secs: f32,
    pub key_step: f32,
    pub proj_sel: Option<usize>,
    pub materials: Vec<Material>,
    pub materials_on: bool,
    /// the material names from the user library (cache; None = to be reread)
    pub user_lib_cache: Option<std::collections::HashSet<String>>,
    pub render_subtab: u8,
    pub show_tools: bool,
    pub sets_sig: u64,
    pub tex_layers: Vec<(String, Vec<u8>)>,
    /// PBR material key (all maps + intensities + resolution) -> the first layer of the albedo/normal pair
    pub pbr_layers: HashMap<String, u8>,
    /// the resolution with which tex_layers were loaded (on change everything is reloaded)
    pub tex_loaded_res: u32,
    /// recently imported PBR materials, waiting for an assignment choice
    pub pending_mat_assign: Vec<String>,
    /// selected layers for the next DWG/DXF import (chosen in the layer dialog)
    pub pending_drawing_layers: Option<Vec<String>>,
    /// the path of the drawing waiting for layer selection
    pub pending_drawing_path: Option<String>,
    /// available layers for the layer selection dialog
    pub pending_drawing_available_layers: Vec<String>,
    /// the layers ticked in the layer dialog (all of them when it opens)
    pub pending_drawing_selected: std::collections::HashSet<String>,
    /// the drawing waiting for the layer dialog is added to the open models (false = it replaces them)
    pub pending_drawing_append: bool,
    /// the .rvt files the built-in reader could not open, waiting for an answer (convert with Navisworks or not)
    pub rvt_failed: Vec<RvtFailed>,
    /// models were loaded and the search lists are not rebuilt yet (once, after the last file of the queue)
    pub(crate) caches_stale: bool,
    /// how long the last look at the files on disk took (slow on a network drive with many models)
    pub(crate) file_check_cost: std::time::Duration,
    /// show the layer selection dialog for DWG/DXF
    pub show_drawing_layer_dialog: bool,
    /// import a drawing into 3D with all layers (skip the layer dialog) - set when
    /// "Bring into 3D" is clicked in the 2D preview window
    pub pending_drawing_import_all: bool,
    /// the download of the ambientCG professional library (CC0) in progress
    pub pro_lib_job: Option<std::sync::Arc<std::sync::Mutex<crate::pro_materials::Progress>>>,
    /// the notification history (the bell in the status bar): (when, error, message) and how many were seen
    pub notes: Vec<(Instant, bool, String)>,
    pub notes_seen: usize,
    /// the window with the keyboard shortcuts (F1)
    pub keys_open: bool,
    /// the "Smart set" window (search sets from values, suggestions, word search)
    pub smart: crate::smart_sets::Builder,
    /// the Dashboard window and the displayed summary (rebuilt on open / Refresh / export)
    pub dash_open: bool,
    pub dash: Option<crate::dashboard::Summary>,
    /// the confirmed content of each search set (GUIDs): after a model update the Sets panel shows +/-
    pub set_snap: HashMap<String, std::collections::HashSet<String>>,
    /// the Dashboard export with the clash images (one capture per frame)
    pub dash_job: Option<crate::dashboard::CaptureJob>,
    /// the filters of the Dashboard, the view they give (cached per filter) and the values the lists offer
    pub dash_filter: crate::dashboard::Filter,
    /// Model health: the window, the model chosen in it, the snapshots kept in the project, a snapshot waiting for the
    /// models to finish loading (a new version arrived) and the figures (cached per set of loaded models)
    pub health_open: bool,
    /// Assistant-guided review: the steps proposed by the AI assistant, waiting for approval; the window, the note typed
    pub review: crate::review::Review,
    pub review_open: bool,
    pub review_note: String,
    /// the decisions taken in reviews, saved with the project
    pub review_log: Vec<crate::review::LogEntry>,
    pub review_level: String,
    /// Workflows (prototype): the graph (saved in the project), the window, the result of the last run per node and the
    /// interaction of the canvas (the node being dragged, the wire being drawn)
    pub workflow: crate::workflow::Graph,
    pub wf_open: bool,
    pub wf_results: HashMap<u32, crate::workflow::NodeResult>,
    pub wf_link: Option<u32>,
    /// the lists of the model for the pickers (built once, when a picker is first opened)
    pub wf_scan: Option<crate::workflow::Scan>,
    /// the picker that is open: (node, parameter), and the text that filters its list
    pub wf_picker: Option<(u32, usize)>,
    pub wf_filter: String,
    /// the pan (pixels) and the zoom of the canvas, and its size on screen
    pub wf_view: ([f32; 2], f32),
    pub wf_canvas: [f32; 2],
    /// a request from the nodes: take the selection of the model into a Selection node / show its elements
    pub wf_take: Option<u32>,
    pub wf_show: Option<u32>,
    pub wf_fit: bool,
    pub wf_undo: crate::workflow::History,
    pub health_sel: usize,
    pub health_label: String,
    pub health_history: Vec<crate::health::HealthSnapshot>,
    pub health_pending: Option<String>,
    pub health_cache: Option<(u64, Vec<crate::health::HealthRow>)>,
    /// another project's last health snapshot, for the comparison in the health window
    pub health_compare: Option<(String, Vec<crate::health::SnapRow>)>,
    /// the issue updates applied at the last read from an add-in (the Viewpoints panel lists them)
    pub recent_issue_updates: Vec<IssueUpdate>,
    pub dash_view: Option<(crate::dashboard::Filter, crate::dashboard::Summary)>,
    pub dash_opts: Option<crate::dashboard::FilterOptions>,
    pub tex_failed: HashSet<String>,
    pub pending_csv: Vec<String>,
    pub settings: crate::theme::Settings,
    pub theme_dirty: bool,
    pub last_mode: (bool, bool),
    /// Update All: the previous states (for the summary) and the summary at the end
    pub update_all_before: Option<Vec<(String, [usize; 5])>>,
    pub update_summary: Option<crate::clash_io::UpdateSummary>,
    pub update_all_cur: Option<usize>,
    /// camera before the first clash was focused - restored when leaving Clash Detective
    pub cam_before_clash: Option<Camera>,
    pub home: Option<Camera>,
    pub active_vp: Option<usize>,
    pub vp_sel: usize,
    pub red_color: [u8; 3],
    pub red_width: f32,
    pub red_draft: Option<crate::markup::Redline>,
    pub red_text: Option<([f32; 2], String)>,
    pub report_job: Option<ReportJob>,
    pub vp_rect: [f32; 4],
    pub cam_anim: Option<(Camera, Camera, f32)>,
    pub fall_speed: f32,
    pub nav: NavMode,
    pub walk_drag: Option<[f32; 2]>,
    pub walk_saved: f32,
    /// target velocity in this frame (local: x right, y forward, z up), in multiples of the walking speed
    pub walk_target: Vec3,
    /// target rotation in this frame (rad/s)
    pub walk_turn_target: f32,
    /// current velocity / rotation, smoothed (smooth acceleration and braking)
    pub walk_vel: Vec3,
    pub walk_turn: f32,
    /// the drawn walk path (points on the floor)
    pub walk_path: Vec<Vec3>,
    /// the path point dragged with the mouse (the Draw tool)
    pub wp_drag: Option<usize>,
    /// automatic walking along the path, when running
    pub path_run: Option<walk::PathRun>,
    /// the Inbox files already opened in this session (Send to ManageBIM)
    pub inbox_seen: HashSet<String>,
    /// the section box follows the selection (the Follow button)
    pub section_follow: bool,
    pub section_sel_sig: u64,
    /// the signature of the last write of Outbox\issues.txt (the Revit / Navisworks add-ins)
    pub outbox_sig: u64,
    /// simplified drawing: the camera from the last frame, the time of the last movement, the elements with transparency
    pub lod_cam: Camera,
    pub lod_moved: Instant,
    /// the LOD threshold while moving (pixels), adapted by FPS
    pub lod_px: f32,
    pub alpha_cache: HashMap<usize, (usize, Vec<bool>)>,
    /// Refresh: the modification date of the source file at load time (per slot)
    pub file_stamps: HashMap<usize, std::time::SystemTime>,
    /// Refresh: the old model, kept until the reload finishes (for remapping the selection by GUID)
    pub reloading: HashMap<usize, Arc<Model>>,
    /// Refresh: the slots whose files changed on disk since loading
    pub changed_files: BTreeSet<usize>,
    /// the models of the open project that are not loaded (file not found, unreadable, cancelled): their paths
    /// (full, relative to the project) are kept, so that a save does not drop them from the project
    pub missing: HashMap<usize, (String, String)>,
    /// the files (slots) picked in the Selection Tree and the last one clicked (for Shift)
    pub picked_models: BTreeSet<usize>,
    pub pick_anchor: Option<usize>,
    pub last_file_check: Instant,
    /// the look last sent to the GPU, per slot (incremental color update)
    pub looks: HashMap<usize, Vec<Look>>,
    /// Appearance Profiler: rules + element -> rule map (computed when needed)
    pub profile: crate::profiler::Profile,
    pub profile_map: Option<HashMap<ElemId, u16>>,
    /// Compare: result + 3D display + the chosen models (A = old, B = new) + tolerance (mm)
    pub compare: Option<crate::compare::CompareResult>,
    /// the changed properties (compare by parameters) and the list filter
    pub compare_params: Vec<crate::compare::ParamChange>,
    /// the quick checks (without IDS)
    pub quick_checks: Vec<crate::check::QuickCheck>,
    /// the legend of the coloring by parameter in the 3D view
    pub profile_legend: bool,
    /// the parameters added by the user (saved in the project) and the fields in the Properties panel
    pub user_params: Vec<UserParam>,
    pub up_name: String,
    pub prop_import: Option<PropImport>,
    /// the user properties: what is theirs on each element + the original values replaced
    pub user_shadow: Mutex<UserShadow>,
    /// the Property editor window (free properties or IFC standard sets on the selection)
    pub pe: crate::ui::PropEditor,
    /// the user data tab displayed / edited in Properties
    pub user_tab: String,
    /// empty tabs created with Add User Data Tab (still without properties)
    pub user_tabs_new: Vec<String>,
    /// renaming the current tab (the text in the edit field)
    pub user_tab_rename: Option<String>,
    pub up_value: String,
    pub compare_param_pick: Option<String>,
    pub compare_on: bool,
    /// the map of geometric deviations on the changed elements; scale in mm (0 = automatic)
    pub compare_heat: bool,
    pub compare_heat_max_mm: f32,
    pub compare_pick: (Option<usize>, Option<usize>),
    pub compare_tol: f32,
    /// Model Checker: the rules, the last result, the chosen rule and the IDS import warnings
    pub check_rules: Vec<crate::check::Rule>,
    pub check_results: Option<Vec<crate::check::RuleResult>>,
    pub check_sel: Option<usize>,
    pub check_warn: Vec<String>,
    /// the grouping editor of the selection tree is open
    pub tree_edit: bool,
    /// Quantification: the configuration (saved in the project / .bimqto template) and the last result
    pub qto: crate::qto::QtoSetup,
    pub qto_result: Option<crate::qto::QtoResult>,
    /// the signature of the state for which the result was computed (setup + selection / hidden)
    pub qto_sig: u64,
    /// 5D cost: the price catalog and the quantity column used for the priced take-off
    pub cost: crate::cost::CostSetup,
    /// 4D simulation: the day shown, playback and the element states of that day
    pub sim: Sim4dState,
    /// point cloud display: density, point size and shape
    pub cloud: CloudState,
    /// the update check and download (Help › Check for updates)
    pub upd: UpdateState,
    /// the bSDD search (Classification window)
    pub bsdd: BsddState,
    /// the viewpoint folders shown, filter and pending rename
    pub vp: ViewpointUi,
    /// section options: caps, plane display, level cuts and the 2D preview
    pub sec: SectionUi,
}

impl App {
    pub fn new(files: Vec<String>) -> App {
        let mut app = App {
            sec: SectionUi::default(),
            vp: ViewpointUi::default(),
            bsdd: BsddState::default(),
            upd: UpdateState::default(),
            cloud: CloudState::default(),
            sim: Sim4dState::default(),
            models: Vec::new(),
            trees: Vec::new(),
            origin: Arc::new(Mutex::new(None)),
            renderer: Arc::new(Mutex::new(Renderer::new())),
            cam: Camera::default(),
            lights: Vec::new(),
            light_sel: None,
            light_axis: None,
            light_rot: None,
            light_rotate_mode: false,
            class_search: String::new(),
            coord_objects: Vec::new(),
            coord_slot: None,
            coord_off: false,
            zones_key: 0,
            coord_sel: None,
            coord_open: false,
            coord_pending: None,
            coord_drag: None,
            coord_mode: 0,
            coord_rot_last: None,
            coord_margin: 0.6,
            void_margin: 0.05,
            class_open: false,
            class_tab: 0,
            selected: BTreeSet::new(),
            primary: None,
            hidden: HashSet::new(),
            overrides: HashMap::new(),
            colors_dirty: true,
            ribbon_tab: 0,
            overview_health: None,
            layout_saved: Default::default(),
            tool: Tool::Select,
            measures: Vec::new(),
            cur_measure: Vec::new(),
            section: Section::default(),
            viewpoints: Vec::new(),
            sets: Vec::new(),
            set_ifc: Vec::new(),
            find_rules: vec![SearchRule::new(ITEM_CAT, "IFC Type", SearchOp::Equals, "", false)],
            find_count: None,
            clash: ClashState { tests: vec![ClashTest::new("Test 1".into())], job: None, focus: None, others: Others::Dim, highlight_all: false, auto_zoom: true, subtab: 0, filter: None, level_filter: None, filter_sel: 0, focus_mode: false, show_move_hint: false, move_hint_cache: None, queue: Vec::new(), map_window_size: (880.0, 600.0) },
            mats: MaterialsState { assign: Vec::new(), sel: 0, cache: None, preview: None, filter: String::new(), window: false, scroll: false, thumbs: HashMap::new(), thumb_job: None },
            mcp: McpState { server: None, open: false, status: String::new(), capture: None },
            cur_test: 0,
            cur_result: None,
            sel_results: BTreeSet::new(),
            open_groups: HashSet::new(),
            find_in_selection: false,
            group_cell: 5.0,
            immersive_mode: false,
            saved_layout: None,
            float_max: std::collections::HashSet::new(),
            tasks: Vec::new(),
            cur_task: None,
            loads: Vec::new(),
            bimd_jobs: Vec::new(),
            toasts: Vec::new(),
            log: Vec::new(),
            project_path: None,
            prompt: None,
            pending_project: None,
            pivot: None,
            last_frame: Instant::now(),
            fps: 0.0,
            perf: Default::default(),
            draw_ms: 0.0,
            prof: [0.0; 7],
            show_help: false,
            show_about: false,
            addins_found: None,
            addins_error: String::new(),
            exit_ask: false,
            exit_ok: false,
            show_light: false,
            ppp: 1.0,
            grid_cache: Default::default(),
            level: LevelState { show_lines: true, ..Default::default() },
            show_grids: true,
            autosave: Autosave::default(),
            shared_dir: None,
            site_notes_done: Vec::new(),
            site_open: false,
            last_meeting: String::new(),
            shared: Default::default(),
            blank_project: false,
            user_grids: Vec::new(),
            use_user_grids: false,
            grid_bubble: 11.0,
            grid_ext: 2.0,
            show_grids_editor: false,
            flyout: None,
            flyout_seen: Instant::now(),
            xform: None,
            relocate_selection: false,
            box_start: None,
            ifc_selection: false,
            web_selection: false,
            web_light: false,
            sync: Default::default(),
            asbuilt: None,
            asbuilt_params: Default::default(),
            asbuilt_open: false,
            asbuilt_show: false,
            asbuilt_painted: Vec::new(),
            asbuilt_filter: None,
            palette_open: false,
            palette_q: String::new(),
            palette_sel: 0,
            settings_palette_query: std::env::var("MANAGEBIM_TEST_SETTINGS_SEARCH").unwrap_or_default(),
            manual_open: false,
            manual_page: 0,
            manual_q: String::new(),
            cad_sheet: false,
            cad_u: MODEL_U,
            site_target: None,
            site_files: Vec::new(),
            site_picked: Vec::new(),
            site_kept: Vec::new(),
            cad_annotate: true,
            cad_dims: true,
            cad_levels: true,
            cad_hatch: true,
            cad_visible_edges: true,
            cad_hidden_edges: false,
            hlr_cache: Default::default(),
            hlr_busy: Default::default(),
            hlr_cache_map: Default::default(),
            hlr_busy_map: Default::default(),
            cloud_cache: std::sync::Mutex::new(None),
            live_cache: std::sync::Mutex::new(None),
            face_pick: false,
            hist: Vec::new(),
            view_templates: Vec::new(),
            view_templates_open: false,
            vt_current: 0,
            vt_applied: false,
            hist_pos: 0,
            hist_sig: 0,
            overlays: Vec::new(),
            overlay_open: false,
            cad_import: None,
            mv_open: false,
            mv_views: [true, true, true, true, true, false],
            mv_gap: 0.0,
            mv_titles: true,
            mv_cache: None,
            prev_zoom: 1.0,
            prev_pan: [0.0, 0.0],
            title_block: Default::default(),
            title_block_open: false,
            box_drag: None,
            show_clash_matrix: false,
            show_clash_map: false,
            clash_map_view: (1.0, 0.0, 0.0),
            clash_map_band: None,
            clash_map_saved_section: None,
            clash_clearances: crate::clash_advice::DEFAULT,
            grid_import: None,
            grid_gen: GridGen::default(),
            grid_pick: 0,
            osnap_on: true,
            split_view: false,
            split_ratio: 0.5,
            split_link: true,
            batch_queue: Vec::new(),
            cam_b: crate::camera::Camera::default(),
            section_b: crate::app::Section::default(),
            bimd_path: None,
            disk_stamp: None,
            confirm_overwrite: false,
            confirm_start: false,
            show_start: false,
            start_pending: None,
            open_in_new_window: false,
            test_file_menu: false,
            start_sort: 0,
            start_search: String::new(),
            start_list: false,
            override_color: [230, 120, 40, 255],
            min_dist_result: None,
            cache_types: Vec::new(),
            cache_props: Vec::new(),
            prop_index: PropIndex::default(),
            find_models_off: HashSet::new(),
            prop_checked: BTreeSet::new(),
            prop_filter: String::new(),
            editing_set: None,
            base_models: Vec::new(),
            model_xf: Vec::new(),
            elem_offsets: HashMap::new(),
            elem_scale: HashMap::new(),
            xf_draft: HashMap::new(),
            move_delta: [0.0; 3],
            move_target: None,
            animations: Vec::new(),
            cur_anim: 0,
            render: RenderSettings::default(),
            anim_play: None,
            anim_pp: false,
            anim_4d_pending: false,
            relink_tasks: false,
            anim_dir: 1.0,
            anim_obj: HashMap::new(),
            anim_rec: None,
            anim_time: 0.0,
            anim_loop: false,
            anim_sim_active: false,
            render_job: None,
            pt: PathTraceState::default(),
            font_family_cur: "Inter".into(),
            cut_drag: false,
            script_open: false,
            scenario: crate::script_builder::Scenario { name: "My script".into(), steps: Vec::new() },
            scenario_index: None,
            script_help_open: false,
            settings_open: std::env::var_os("MANAGEBIM_TEST_OPEN_SETTINGS").is_some(),
            // test-only: open a window for the UI screenshot smoke test
            test_window: std::env::var("MANAGEBIM_TEST_WINDOW").unwrap_or_default(),
            rt: RtState::default(),
            ifc_map_open: false,
            cad2d: Default::default(),
            show_lines: true,
            show_text: true,
            still_path: None,
            pending_capture: None,
            thumb_wait: Vec::new(),
            recent_thumbs: HashMap::new(),
            still_restore: None,
            still_wait: 0,
            ffmpeg: None,
            orbit_secs: 20.0,
            key_step: 3.0,
            proj_sel: None,
            materials: crate::materials::full_library(),
            materials_on: true,
            user_lib_cache: None,
            render_subtab: 0,
            show_tools: false,
            sets_sig: 0,
            tex_layers: Vec::new(),
            pbr_layers: HashMap::new(),
            tex_loaded_res: crate::materials::tex_size(),
            pending_mat_assign: Vec::new(),
            pending_drawing_layers: None,
            pending_drawing_path: None,
            pending_drawing_available_layers: Vec::new(),
            pending_drawing_selected: Default::default(),
            pending_drawing_append: true,
            rvt_failed: Vec::new(),
            caches_stale: false,
            file_check_cost: Default::default(),
            show_drawing_layer_dialog: false,
            pending_drawing_import_all: false,
            pro_lib_job: None,
            notes: Vec::new(),
            notes_seen: 0,
            keys_open: false,
            smart: Default::default(),
            dash_open: false,
            dash: None,
            set_snap: HashMap::new(),
            dash_job: None,
            dash_filter: Default::default(),
            health_open: false,
            review: Default::default(),
            review_open: false,
            review_note: String::new(),
            review_log: Vec::new(),
            review_level: String::new(),
            workflow: Default::default(),
            wf_open: false,
            wf_results: HashMap::new(),
            wf_link: None,
            wf_scan: None,
            wf_picker: None,
            wf_filter: String::new(),
            wf_view: ([0.0, 0.0], 1.0),
            wf_canvas: [900.0, 500.0],
            wf_take: None,
            wf_show: None,
            wf_fit: true,
            wf_undo: Default::default(),
            health_sel: 0,
            health_label: String::new(),
            health_history: Vec::new(),
            health_pending: None,
            health_cache: None,
            health_compare: None,
            recent_issue_updates: Vec::new(),
            dash_view: None,
            dash_opts: None,
            tex_failed: HashSet::new(),
            pending_csv: Vec::new(),
            settings: crate::theme::Settings::load(),
            theme_dirty: true,
            last_mode: (false, false),
            update_all_before: None,
            update_summary: None,
            update_all_cur: None,
            cam_before_clash: None,
            home: None,
            active_vp: None,
            vp_sel: 0,
            red_color: [230, 40, 40],
            red_width: 3.0,
            red_draft: None,
            red_text: None,
            report_job: None,
            vp_rect: [0.0; 4],
            cam_anim: None,
            fall_speed: 0.0,
            nav: NavMode::Orbit,
            walk_drag: None,
            walk_saved: 3.0,
            walk_target: Vec3::ZERO,
            walk_turn_target: 0.0,
            walk_vel: Vec3::ZERO,
            walk_turn: 0.0,
            walk_path: Vec::new(),
            wp_drag: None,
            path_run: None,
            inbox_seen: HashSet::new(),
            section_follow: false,
            section_sel_sig: 0,
            outbox_sig: 0,
            lod_cam: Camera::default(),
            lod_moved: Instant::now(),
            lod_px: 2.0,
            alpha_cache: HashMap::new(),
            file_stamps: HashMap::new(),
            reloading: HashMap::new(),
            changed_files: BTreeSet::new(),
            missing: HashMap::new(),
            picked_models: BTreeSet::new(),
            pick_anchor: None,
            last_file_check: Instant::now(),
            looks: HashMap::new(),
            profile: Default::default(),
            profile_map: None,
            compare: None,
            compare_params: Vec::new(),
            quick_checks: Vec::new(),
            profile_legend: true,
            user_params: Vec::new(),
            up_name: String::new(),
            prop_import: None,
            user_shadow: Mutex::new(UserShadow::default()),
            pe: Default::default(),
            user_tab: String::new(),
            user_tabs_new: Vec::new(),
            user_tab_rename: None,
            up_value: String::new(),
            compare_param_pick: None,
            compare_on: false,
            compare_heat: true,
            compare_heat_max_mm: 0.0,
            compare_pick: (None, None),
            compare_tol: 1.0,
            check_rules: Vec::new(),
            check_results: None,
            check_sel: None,
            check_warn: Vec::new(),
            tree_edit: false,
            qto: Default::default(),
            qto_result: None,
            qto_sig: 0,
            cost: Default::default(),
        };
        {
            let p = &app.settings.clash_ui;
            app.clash.subtab = p.subtab;
            app.clash.filter = p.filter;
            app.clash.filter_sel = p.filter_sel;
            app.clash.others = p.others;
            app.clash.auto_zoom = p.auto_zoom;
            app.clash.highlight_all = p.highlight_all;
            app.group_cell = p.group_cell;
            app.sim.only_linked = p.only_linked;
        }
        // external converters: detected at the first start (or when they are missing)
        let t = &app.settings.tools;
        if t.navisworks.is_empty() || !std::path::Path::new(&t.navisworks).exists() {
            app.settings.tools.navisworks = crate::formats::detect_tools().navisworks;
            app.settings.save();
        }
        crate::formats::set_tools(app.settings.tools.clone());
        for f in files {
            app.open_path(&f, true);
        }
        crate::i18n::set_romanian(app.settings.romanian);
        // tests: open a panel at startup for the screenshots (MANAGEBIM_TEST_OPEN=levels|grids|workflow|models)
        // tests: MANAGEBIM_TEST_TAB=<index> opens that ribbon tab (7 = Coordination)
        if let Some(t) = std::env::var("MANAGEBIM_TEST_TAB").ok().and_then(|v| v.parse().ok()) {
            app.ribbon_tab = t;
        }
        // tests: MANAGEBIM_TEST_MODE=<index> goes to that work mode of the rail (0 = Explore ... 4 = All)
        if let Some(m) = std::env::var("MANAGEBIM_TEST_MODE").ok().and_then(|v| crate::layout::WorkMode::ALL.get(v.parse::<usize>().ok()?).copied()) {
            app.settings.switch_mode(m);
            app.ribbon_tab = m.first_tab();
        }
        match std::env::var("MANAGEBIM_TEST_OPEN").as_deref() {
            Ok("levels") => app.level.show_editor = true,
            Ok("grids") => app.show_grids_editor = true,
            Ok("workflow") => app.wf_open = true,
            Ok("site") => app.site_open = true,
            Ok("review") => app.review_open = true,
            Ok("dashboard") => app.dash_open = true,
            Ok("clashmap") => app.show_clash_map = true,
            Ok("models") => app.open_panel(crate::layout::Panel::Project),
            // any panel by its English title, without the icon (Clash Detective, Viewpoints ...)
            Ok(p) => {
                if let Some(x) = crate::layout::ALL_PANELS.iter().find(|x| x.title_en().to_lowercase().ends_with(&p.to_lowercase())) {
                    app.open_panel(*x);
                }
            }
            Err(_) => {}
        }
        app
    }

    // ------------------------------------------------------------------ messages
    /// Saves the UI preferences (Clash / 4D) when they change, without writing the file on every frame.
    pub fn sync_ui_prefs(&mut self) {
        let p = crate::theme::ClashUiPrefs {
            subtab: self.clash.subtab,
            filter: self.clash.filter,
            filter_sel: self.clash.filter_sel,
            others: self.clash.others,
            auto_zoom: self.clash.auto_zoom,
            highlight_all: self.clash.highlight_all,
            group_cell: self.group_cell,
            only_linked: self.sim.only_linked,
            // the rest (sorting, colors, panels) is edited directly in settings.clash_ui
            ..self.settings.clash_ui.clone()
        };
        if p != self.settings.clash_ui {
            self.settings.clash_ui = p;
            self.settings.save();
        }
    }

    /// Model focus: maximum space for the model, the properties stay floating.
    pub fn toggle_immersive(&mut self) {
        if self.immersive_mode {
            if let Some(l) = self.saved_layout.take() {
                self.settings.layout = l;
            }
            self.immersive_mode = false;
        } else {
            self.saved_layout = Some(self.settings.layout.clone());
            self.settings.layout.hide_all = true;
            self.settings.layout.bottom_open = false;
            self.settings.layout.move_to(crate::layout::Panel::Properties, crate::layout::Dock::Float);
            self.immersive_mode = true;
        }
        self.settings.save();
    }

    /// the notification history (the last 200)
    fn note(&mut self, err: bool, m: &str) {
        self.notes.push((Instant::now(), err, m.to_string()));
        if self.notes.len() > 200 {
            let extra = self.notes.len() - 200;
            self.notes.drain(..extra);
            self.notes_seen = self.notes_seen.saturating_sub(extra);
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        self.log.push(m.clone());
        self.note(false, &m);
        self.toasts.push((m, Instant::now(), false));
    }
    pub fn error(&mut self, msg: impl Into<String>) {
        let m = msg.into();
        self.log.push(format!("ERROR: {m}"));
        self.note(true, &m);
        self.toasts.push((m, Instant::now(), true));
    }

    const NW_HEAD: &'static str = "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n<exchange xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:noNamespaceSchemaLocation=\"http://download.autodesk.com/us/navisworks/schemas/nw-exchange-12.0.xsd\" units=\"m\" filename=\"\" filepath=\"\">\n";

}

pub fn now_string() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (y, m, d) = timeline::civil_from_days((secs / 86400) as i32);
    let s = secs % 86400;
    format!("{y}-{m:02}-{d:02} {:02}:{:02} UTC", s / 3600, (s % 3600) / 60)
}

/// The text of an internal error (panic) caught with catch_unwind.
pub fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "unknown error".into())
}

/// Natural ordering: "Level 2" < "Level 10", numbers compared by value.
///
/// Must be a TOTAL order (Rust's sort panics otherwise - the old version compared some pairs as
/// numbers and others as text, e.g. "10" < "2 m" < "ab" < "10", and crashed on Plant 3D values).
/// Order: values starting with a number first (by value, then naturally), then the others
/// naturally (text chunks case-insensitive, digit runs by value), then exact text as tie-break.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (leading_number(a), leading_number(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y).then_with(|| natural_chunks_cmp(a, b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => natural_chunks_cmp(a, b),
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Chunk {
    /// digit run: (length without leading zeros, the digits) = numeric order of any length
    Num(usize, String),
    Text(String),
}

fn chunks(s: &str) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut digits = false;
    let push = |out: &mut Vec<Chunk>, cur: &mut String, digits: bool| {
        if cur.is_empty() {
            return;
        }
        let c = std::mem::take(cur);
        out.push(if digits {
            let t = c.trim_start_matches('0').to_string();
            Chunk::Num(t.len(), t)
        } else {
            Chunk::Text(c.to_lowercase())
        });
    };
    for ch in s.chars() {
        let d = ch.is_ascii_digit();
        if d != digits {
            push(&mut out, &mut cur, digits);
            digits = d;
        }
        cur.push(ch);
    }
    push(&mut out, &mut cur, digits);
    out
}

fn natural_chunks_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    chunks(a).cmp(&chunks(b)).then_with(|| a.cmp(b))
}

/// Tests only: true when ManageBIM was started for the test `name` (MANAGEBIM_TEST_WINDOW=name,
/// see ui.rs). The hooks that save a file and EXIT check this, so an output variable left set in
/// the environment can never close a normal session.
pub fn test_hook(name: &str) -> bool {
    std::env::var("MANAGEBIM_TEST_WINDOW").is_ok_and(|w| w == name)
}

pub fn yes() -> bool {
    true
}
impl App {
    /// RO / EN interface (saved in the settings).
    pub fn toggle_language(&mut self) {
        self.settings.romanian = !self.settings.romanian;
        crate::i18n::set_romanian(self.settings.romanian);
        self.settings.save();
    }

}

// ------------------------------------------------------------------ .bimd (a single file, like .nwd)
/// The folder where the opened .bimd files are unpacked.
pub fn published_dir() -> Option<std::path::PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Published"))
}

/// Where the .bimd it replaces is kept when a project is saved: the application's folder, so that nothing is left
/// beside the user's own files. The name carries a hash of the full path: files with the same name in two folders
/// have a copy each.
pub fn bimd_backup(path: &str) -> Option<std::path::PathBuf> {
    use std::hash::{Hash, Hasher};
    let full = std::path::absolute(path).unwrap_or_else(|_| path.into()).to_string_lossy().to_string();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if cfg!(windows) { full.to_lowercase() } else { full }.hash(&mut h);
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Backups").join(format!("{}.{:016x}.bak", crate::file_name(path), h.finish())))
}

/// Deletes the copies older than 30 days, so that they do not fill the disk.
pub fn prune_backups(dir: &std::path::Path) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bak")) {
        let age = std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_some_and(|a| a.as_secs() > 30 * 86_400) {
            let _ = std::fs::remove_file(&f);
        }
    }
}

/// Puts `new` in the place of `path`, keeping the file that was there as `backup`. Nothing is replaced when the copy
/// cannot be made, and the old file is put back when the new one cannot take its place.
pub fn replace_keeping_backup(new: &std::path::Path, path: &std::path::Path, backup: &std::path::Path) -> Result<(), String> {
    if path.is_file() {
        // a move; a copy when the backup is on another disk
        backup
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::rename(path, backup).or_else(|_| std::fs::copy(path, backup).map(|_| ())))
            .map_err(|e| format!("Not saved: the previous version of {} could not be kept in {}: {e}", path.display(), backup.display()))?;
        if let Err(e) = std::fs::rename(new, path) {
            let back = path.is_file() || std::fs::rename(backup, path).is_ok();
            let kept = if back { String::new() } else { format!(" (the previous file is {})", backup.display()) };
            return Err(format!("Cannot write {}: {e}{kept}", path.display()));
        }
        // a move keeps the date of the file: the age of a copy counts from now (`prune_backups`)
        let _ = std::fs::File::options().write(true).open(backup).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        return Ok(());
    }
    std::fs::rename(new, path).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

// ------------------------------------------------------------------ relocation (like Navisworks: measure -> transform)
// ------------------------------------------------------------------ reference for Revit / AutoCAD (.mbref)
impl App {

    // ------------------------------------------------------------ DWG / DXF 2D overlay over the model

    // ------------------------------------------------------------ View Undo / Redo

    // ------------------------------------------------------------ display style, demo project

    /// The demo project (Block A: architecture + structure, MEP, 4D schedule): the files are in the
    /// application, are written to %LOCALAPPDATA%\ManageBIM\Demo and are opened like a regular project.
    pub fn open_demo(&mut self) {
        const FILES: [(&str, &[u8]); 3] = [
            ("Block_A_Architecture_Structure.ifc", include_bytes!("../samples/Block_A_Architecture_Structure.ifc")),
            ("Block_A_MEP.ifc", include_bytes!("../samples/Block_A_MEP.ifc")),
            ("Block_A_schedule_4D.csv", include_bytes!("../samples/Block_A_schedule_4D.csv")),
        ];
        let Some(dir) = crate::formats::data_root().map(|d| d.join("ManageBIM").join("Demo")) else {
            return self.error("No local data folder (LOCALAPPDATA / HOME is not set).");
        };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            return self.error(format!("Cannot create {}: {e}", dir.display()));
        }
        for (n, b) in FILES {
            let p = dir.join(n);
            // we do not rewrite the demo files (the user may be working on them)
            if !p.exists() {
                if let Err(e) = std::fs::write(&p, b) {
                    return self.error(format!("Cannot write {}: {e}", p.display()));
                }
            }
        }
        self.show_start = false;
        self.open_path(&dir.join(FILES[0].0).to_string_lossy(), false);
        self.open_path(&dir.join(FILES[1].0).to_string_lossy(), true);
        self.handle_path(Purpose::ImportTasksCsv, dir.join(FILES[2].0).to_string_lossy().to_string());
        self.manual_open = true;
        self.manual_page = 0;
        self.toast("Demo project: Block A (architecture + structure, MEP, 4D schedule). Try Clash Detective, TimeLiner, Model Checker and the command palette (Ctrl+K).");
    }
    // ------------------------------------------------------------ As-built: model against the point cloud

    // ------------------------------------------------------------ Live Link: synchronized selection

}

/// %LOCALAPPDATA%\ManageBIM\Outbox (references, issues for the add-ins)
pub fn outbox_dir() -> Option<std::path::PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Outbox"))
}

// ------------------------------------------------------------------ the clash matrix (disciplines / models)
/// The clashes of all tests, counted per model pair: (models, the pair (i <= j) -> [open, reviewed / approved, resolved]).
pub struct ClashMatrix {
    pub models: Vec<String>,
    pub cells: HashMap<(usize, usize), [usize; 3]>,
}

impl ClashMatrix {
    pub fn get(&self, i: usize, j: usize) -> [usize; 3] {
        self.cells.get(&(i.min(j), i.max(j))).copied().unwrap_or([0; 3])
    }
}

impl App {

    // ------------------------------------------------------------ Model Checker (rules + IDS)

}

/// The model name without extension (for the matrix / reports).
pub fn model_label(name: &str) -> String {
    std::path::Path::new(name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| name.to_string())
}

/// 12345 -> "12 345"
pub fn thousands_app(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

// ====================================================================== parameters added by the user

impl App {

    // ------------------------------------------------------------------ property import / export

}

/// the normalized key for matching (no leading/trailing spaces, lowercase GUIDs)
fn norm_key(s: &str) -> String {
    let t = s.trim();
    if t.len() == 36 && t.matches('-').count() == 4 { t.to_ascii_lowercase() } else { t.to_string() }
}
