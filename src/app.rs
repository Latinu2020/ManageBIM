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
    pub show_help: bool,
    pub show_about: bool,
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
            show_help: false,
            show_about: false,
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

/// The grids and levels of a model, in local (scene) coordinates.
#[derive(Default, Clone)]
pub struct GridData {
    /// (label, end 1, end 2)
    pub grids: Vec<(String, Vec3, Vec3)>,
    /// (name, local Z elevation), sorted by elevation
    pub levels: Vec<(String, f32)>,
}

impl App {

}

/// The grid location (the two closest non-parallel grids in plan) + the level below the point.
pub fn grid_location_in(g: &GridData, p: Vec3) -> String {
    let dist = |a: Vec3, b: Vec3| {
        let (a2, b2, p2) = (a.truncate(), b.truncate(), p.truncate());
        let d = b2 - a2;
        let l = d.length().max(1e-6);
        ((p2 - a2).perp_dot(d) / l).abs()
    };
    let mut lines: Vec<(f32, &String, glam::Vec2)> = g.grids.iter().map(|(t, a, b)| (dist(*a, *b), t, (*b - *a).truncate().normalize_or_zero())).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut grid = String::new();
    if let Some(first) = lines.first() {
        // the second grid: the closest one that is not (nearly) parallel to the first
        match lines.iter().skip(1).find(|l| l.2.dot(first.2).abs() < 0.87) {
            Some(second) => {
                // letter before the digit, as on the drawings (C-4, not 4-C)
                let (x, y) = if first.1.chars().next().is_some_and(|c| c.is_ascii_digit()) && !second.1.chars().next().is_some_and(|c| c.is_ascii_digit()) { (second.1, first.1) } else { (first.1, second.1) };
                grid = format!("{x}-{y}");
            }
            None => grid = first.1.clone(),
        }
    }
    let level = g.levels.iter().rev().find(|l| l.1 <= p.z + 0.05).or(g.levels.first()).map(|l| l.0.clone()).unwrap_or_default();
    match (grid.is_empty(), level.is_empty()) {
        (false, false) => format!("{grid} / {level}"),
        (false, true) => grid,
        (true, false) => level,
        (true, true) => "-".into(),
    }
}

/// User-defined level: name and elevation (m) relative to the project ±0.00.
/// Clash Detective: the tests, the running job and the display of the results.
pub struct ClashState {
    pub tests: Vec<ClashTest>,
    pub job: Option<ClashJob>,
    pub focus: Option<ClashFocus>,
    pub others: Others,
    pub highlight_all: bool,
    pub auto_zoom: bool,
    pub subtab: u8,
    pub filter: Option<ClashStatus>,
    /// Clash Map: only show clashes on this level (None = all levels)
    pub level_filter: Option<String>,
    /// Filter by Selection: 0 = off, 1 = inclusive, 2 = exclusive (like in Navisworks)
    pub filter_sel: u8,
    /// Clash Detective in Focus mode: maximized window, with all the space for tests and results
    pub focus_mode: bool,
    /// show the suggested move (arrow + ghost) for the selected clash in the 3D view
    pub show_move_hint: bool,
    /// cached suggestion: (selected clash index, safety margin, model signature, hint).
    /// Avoids rescanning the whole model on every UI frame (60x/second).
    pub move_hint_cache: Option<(usize, f32, u64, Option<crate::routing::MoveHint>)>,
    /// Clash Map window size from its last frame. The content is sized from THIS value,
    /// not from `ui.available_*()` (which is the whole screen and made the window grow).
    pub map_window_size: (f32, f32),
    pub queue: Vec<usize>,
}

/// The material thumbnail worker: requests (material name) and results (name, thumbnail).
pub type ThumbJob = (std::sync::mpsc::Sender<String>, std::sync::mpsc::Receiver<(String, Option<crate::materials::Thumb>)>);

/// Render materials: the assignment rules, the library window and its thumbnails.
pub struct MaterialsState {
    pub assign: Vec<MatAssign>,
    pub sel: usize,
    pub cache: Option<HashMap<ElemId, u16>>,
    /// the preview of the color map of the selected material
    pub preview: Option<(String, eframe::egui::TextureHandle)>,
    /// the material list filter and the texture thumbnails (path -> image; None = in progress / failed)
    pub filter: String,
    /// the large Materials window (over the full height of the application window)
    pub window: bool,
    /// the list scrolls to the selected material (after an import)
    pub scroll: bool,
    pub thumbs: HashMap<String, Option<eframe::egui::TextureHandle>>,
    pub thumb_job: Option<ThumbJob>,
}

/// The MCP server for AI assistants: the server, its window and status, a capture waiting for its image.
pub struct McpState {
    /// the MCP server started (AI assistants) and its connection window
    pub server: Option<crate::mcp::Server>,
    pub open: bool,
    pub status: String,
    /// the response to an MCP capture_view request, sent when the image is ready (after the next frame)
    pub capture: Option<std::sync::mpsc::Sender<Result<serde_json::Value, String>>>,
}

/// State of the 4D simulation (Time tab): the day shown, playback and the cached element states.
pub struct Sim4dState {
    pub active: bool,
    pub day: f32,
    pub play: bool,
    pub speed: f32,
    pub cache: HashMap<ElemId, SimState>,
    pub cache_day: i32,
    /// 4D: shows only the elements linked to tasks (the rest of the model is hidden)
    pub only_linked: bool,
}

impl Default for Sim4dState {
    fn default() -> Self {
        Sim4dState {
            active: false,
            day: 0.0,
            play: false,
            speed: 7.0,
            cache: HashMap::new(),
            cache_day: i32::MIN,
            only_linked: true,
        }
    }
}

/// How point clouds are drawn (View › Point Cloud).
pub struct CloudState {
    /// point clouds: displayed density (0..1), point size (px), control window
    pub density: f32,
    /// point clouds: 0 = scan colors, 1 = by elevation, 2 = gray
    pub mode: u8,
    /// round points with relief (otherwise square, as before)
    pub round: bool,
    /// the real point size (mm) - close to the cloud the points grow and fill the gaps; 0 = pixels only
    pub world_mm: f32,
    pub point_size: f32,
    pub show: bool,
}

impl Default for CloudState {
    fn default() -> Self {
        CloudState {
            density: 0.5,
            mode: 0,
            round: true,
            world_mm: 6.0,
            point_size: 2.0,
            show: false,
        }
    }
}

/// The check for a newer ManageBIM on GitHub and its download.
#[derive(Default)]
pub struct UpdateState {
    /// update check (GitHub): in progress, the result, the installer download
    pub rx: Option<std::sync::mpsc::Receiver<crate::update::CheckResult>>,
    pub info: Option<crate::update::UpdateInfo>,
    pub dl_rx: Option<std::sync::mpsc::Receiver<Result<std::path::PathBuf, String>>>,
    pub checked: bool,
    pub manual: bool,
    pub open: bool,
}


/// The buildingSMART Data Dictionary search: query, chosen dictionary, results and the requests in flight.
#[derive(Default)]
pub struct BsddState {
    pub query: String,
    /// URI of the chosen bSDD dictionary (empty = all)
    pub dict: String,
    pub results: Vec<crate::bsdd::BsddClass>,
    pub total: usize,
    pub status: String,
    pub rx: Option<std::sync::mpsc::Receiver<crate::bsdd::SearchResult>>,
    pub dicts: Vec<crate::bsdd::BsddDictionary>,
    pub dicts_rx: Option<std::sync::mpsc::Receiver<Result<Vec<crate::bsdd::BsddDictionary>, String>>>,
}


/// How the Saved Viewpoints panel is browsed: current folder, folder list, filter and a rename waiting to be applied.
#[derive(Default)]
pub struct ViewpointUi {
    /// the viewpoint folders: the current one (where new viewpoints go), the ones created empty, the export filter
    pub folder_cur: String,
    pub folders: Vec<String>,
    pub filter: Option<String>,
    pub rename_pending: Option<(String, String)>,
}


/// Options of the section tools: caps, the visible plane, the plan cut at a level and the 2D preview window.
pub struct SectionUi {
    /// section: the cut faces filled (hatched caps)
    pub caps: bool,
    /// the section plane drawn as a transparent green surface
    pub show_plane: bool,
    /// the current level section (for PgUp / PgDn), the level box margins (m) and the plan cut height
    pub level: Option<usize>,
    pub level_below: f32,
    pub level_above: f32,
    pub plan_cut_h: f32,
    /// the small 2D preview window of the section (before export), closable
    pub preview_open: bool,
}

impl Default for SectionUi {
    fn default() -> Self {
        SectionUi {
            caps: true,
            show_plane: true,
            level: None,
            level_below: 0.0,
            level_above: 0.0,
            plan_cut_h: 1.2,
            preview_open: false,
        }
    }
}

/// The final path-traced render (Render › Path Trace).
pub struct PathTraceState {
    /// the render running or finished (CPU or GPU)
    pub job: Option<std::sync::Arc<crate::pathtrace::PathTraceJob>>,
    /// the Path Trace window is open
    pub open: bool,
    /// the picture shown in the window
    pub tex: Option<eframe::egui::TextureHandle>,
    /// width, height, samples per pixel, time limit (s)
    pub params: (u32, u32, u32, f32),
    /// the "finished" notification was shown
    pub notified: bool,
    /// seconds elapsed when it finished (the timer stops at "Ready")
    pub done_at: Option<f32>,
    /// the samples in the picture shown, and when it was made (the preview is throttled)
    pub preview_count: u32,
    pub preview_at: Option<std::time::Instant>,
}

impl Default for PathTraceState {
    fn default() -> Self {
        PathTraceState { job: None, open: false, tex: None, params: (256, 256, 32, 30.0), notified: false, done_at: None, preview_count: 0, preview_at: None }
    }
}

/// Level state of the project (Level & Storey Manager).
#[derive(Default)]
pub struct LevelState {
    /// the user's own levels (elevations from ±0.00, in metres)
    pub user: Vec<UserLevel>,
    /// real Z of ±0.00 (metres, model coordinates)
    pub zero: f64,
    /// use `user` instead of the levels found in the models
    pub custom: bool,
    /// level lines and labels in the 3D view
    pub show_lines: bool,
    /// the Level & Storey Manager window is open
    pub show_editor: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserLevel {
    pub name: String,
    pub elev: f64,
}

pub fn yes() -> bool {
    true
}
impl App {
}

// ------------------------------------------------------------------ autosave
/// %LOCALAPPDATA%\ManageBIM\Autosave
pub fn autosave_dir() -> Option<std::path::PathBuf> {
    crate::formats::data_root().map(|d| d.join("ManageBIM").join("Autosave"))
}

/// The autosave state: the session lock (kept open while the application runs) and what can be recovered.
#[derive(Default)]
pub struct Autosave {
    pub lock: Option<std::fs::File>,
    pub last: Option<Instant>,
    pub sig: u64,
    /// (the autosaved file, the original project if any, the date)
    pub recover: Option<(String, Option<String>, String)>,
    /// the lock of the session that `recover` belongs to: held, so that another window does not offer the same copy
    pub recover_lock: Option<std::fs::File>,
    /// the copy being recovered: deleted only after this session has made its own
    pub recovered: Option<String>,
}

impl Autosave {
    /// At startup: a lock left by a session that did not close normally = that session stopped abruptly.
    /// A running session holds an exclusive lock on its file (an open file alone can be deleted, even on Windows).
    pub fn start() -> Autosave {
        autosave_dir().map(|d| Self::start_in(&d)).unwrap_or_default()
    }

    pub fn start_in(dir: &std::path::Path) -> Autosave {
        let mut a = Autosave::default();
        let _ = std::fs::create_dir_all(dir);
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let Some(pid) = n.strip_prefix("session-").and_then(|s| s.strip_suffix(".lock")) else { continue };
                let Ok(lock) = std::fs::File::options().write(true).open(e.path()) else { continue };
                if lock.try_lock().is_err() {
                    continue; // still running
                }
                let save = dir.join(format!("autosave-{pid}.bimr"));
                if !save.is_file() {
                    drop(lock);
                    let _ = std::fs::remove_file(e.path());
                } else if a.recover.is_none() {
                    // one copy at a time: the lock file stays until the copy is recovered or discarded, so this one
                    // and the others are offered again at the next start
                    let orig = std::fs::read_to_string(dir.join(format!("autosave-{pid}.txt"))).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                    let when = std::fs::metadata(&save).and_then(|m| m.modified()).map(crate::app::fmt_time).unwrap_or_default();
                    a.recover = Some((save.to_string_lossy().to_string(), orig, when));
                    a.recover_lock = Some(lock);
                }
            }
        }
        a.lock = std::fs::File::create(dir.join(format!("session-{}.lock", std::process::id()))).ok().filter(|f| f.try_lock().is_ok());
        a
    }

    /// Deletes an autosaved copy and the files of its session.
    pub fn forget(&mut self, file: &str) {
        self.recover_lock = None;
        let p = std::path::Path::new(file);
        let _ = std::fs::remove_file(p);
        let _ = std::fs::remove_file(p.with_extension("txt"));
        if let Some(pid) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.strip_prefix("autosave-")) {
            let _ = std::fs::remove_file(p.with_file_name(format!("session-{pid}.lock")));
        }
    }

    /// On a normal exit: the session lock and autosave are deleted.
    pub fn finish(&mut self) {
        self.lock = None;
        if let Some(dir) = autosave_dir() {
            let pid = std::process::id();
            for f in [format!("session-{pid}.lock"), format!("autosave-{pid}.bimr"), format!("autosave-{pid}.txt")] {
                let _ = std::fs::remove_file(dir.join(f));
            }
        }
    }
}

/// Short local date (for messages).
pub fn fmt_time(t: std::time::SystemTime) -> String {
    let secs = t.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=89 => "just now".into(),
        90..=5399 => format!("{} minutes ago", (secs + 30) / 60),
        5400..=172_799 => format!("{} hours ago", (secs + 1800) / 3600),
        _ => format!("{} days ago", secs / 86_400),
    }
}

impl App {

}

/// A grid created in ManageBIM: the label and the ends in real coordinates (meters, XY).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserGrid {
    pub name: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
}

pub fn grid_bubble_default() -> f32 {
    11.0
}
pub fn grid_ext_default() -> f32 {
    2.0
}

/// Labels number `i` (0..) in the style A, B, … Z, AA, AB … or 1, 2, 3 …
pub fn grid_label(first: &str, i: usize) -> String {
    let f = first.trim();
    if let Ok(n) = f.parse::<i64>() {
        return (n + i as i64).to_string();
    }
    let start = f.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase() as usize - 'A' as usize).unwrap_or(0);
    let mut k = start + i;
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (k % 26) as u8) as char);
        if k < 26 {
            break;
        }
        k = k / 26 - 1;
    }
    s
}

/// Grid system: `nx` vertical grids (along Y) at spacing `dx`, labels from `fx`; `ny` horizontal grids
/// (along X) at `dy`, labels from `fy`. Origin = intersection of the first grids; `ext` = how far the lines extend.
#[allow(clippy::too_many_arguments)]
pub fn generate_grid(origin: [f64; 2], nx: usize, dx: f64, fx: &str, ny: usize, dy: f64, fy: &str, ext: f64) -> Vec<UserGrid> {
    let xs: Vec<f64> = (0..nx).map(|i| dx * i as f64).collect();
    let ys: Vec<f64> = (0..ny).map(|j| dy * j as f64).collect();
    generate_grid_axes(origin, &xs, fx, &ys, fy, ext)
}

/// Like `generate_grid`, with the offset of each axis from the origin (from `parse_axes`).
pub fn generate_grid_axes(origin: [f64; 2], xs: &[f64], fx: &str, ys: &[f64], fy: &str, ext: f64) -> Vec<UserGrid> {
    let (lx, ly) = (xs.last().copied().unwrap_or(0.0), ys.last().copied().unwrap_or(0.0));
    let mut out = Vec::new();
    for (i, &x) in xs.iter().enumerate() {
        let x = origin[0] + x;
        out.push(UserGrid { name: grid_label(fx, i), a: [x, origin[1] - ext], b: [x, origin[1] + ly + ext] });
    }
    for (j, &y) in ys.iter().enumerate() {
        let y = origin[1] + y;
        out.push(UserGrid { name: grid_label(fy, j), a: [origin[0] - ext, y], b: [origin[0] + lx + ext, y] });
    }
    out
}

/// The bays written short - `3x6, 7.5` = three of 6 m then one of 7.5 m - as the offsets of the axes from the
/// first one: [0, 6, 12, 18, 25.5]. `x`, `*`, `×` repeat; `,` `;` or spaces separate. Empty = no axes.
pub fn parse_axes(s: &str) -> Result<Vec<f64>, String> {
    // "3 x 6" -> "3x6" before splitting at the spaces
    let mut s = s.replace(['X', '*', '×'], "x");
    while s.contains(" x") || s.contains("x ") {
        s = s.replace(" x", "x").replace("x ", "x");
    }
    let mut out = Vec::new();
    for part in s.split([',', ';', ' ']).filter(|p| !p.trim().is_empty()) {
        let part = part.trim();
        let (n, d) = match part.split_once('x') {
            Some((n, d)) => (n.trim().parse::<usize>().map_err(|_| format!("\"{part}\": the count before x must be a whole number"))?, d),
            None => (1, part),
        };
        let d: f64 = d.trim().parse().map_err(|_| format!("\"{part}\" is not a distance in m (use . for decimals)"))?;
        if d.is_nan() || d <= 0.0 || n == 0 {
            return Err(format!("\"{part}\": the bays must be more than 0"));
        }
        for _ in 0..n {
            out.push(d);
        }
    }
    if out.is_empty() {
        return Ok(out);
    }
    let mut acc = 0.0;
    let mut axes = vec![0.0];
    for d in out {
        acc += d;
        axes.push((acc * 1e6_f64).round() / 1e6);
    }
    Ok(axes)
}

/// Adds `n` levels of `h` m above the highest one (from ±0.00 when there are none), named like the ➕ button.
pub fn add_storeys(levels: &mut Vec<UserLevel>, n: usize, h: f64) {
    let top = levels.iter().map(|l| l.elev).fold(f64::NEG_INFINITY, f64::max);
    for k in 0..n {
        let i = levels.len();
        let elev = if top.is_finite() { top + h * (k + 1) as f64 } else { h * k as f64 };
        let name = if i == 0 { "Ground Floor".to_string() } else { format!("Level {i}") };
        levels.push(UserLevel { name, elev: (elev * 1000.0).round() / 1000.0 });
    }
}

/// For labels at the positions `pos` along a line, each `gap` wide: the row of each one (0 = at the line, 1 = one
/// further out, …) so that no two in the same row are closer than `gap`.
pub fn stagger(pos: &[f64], gap: f64) -> Vec<u32> {
    let mut order: Vec<usize> = (0..pos.len()).collect();
    order.sort_by(|&a, &b| pos[a].total_cmp(&pos[b]));
    let mut last: Vec<f64> = Vec::new();
    let mut rows = vec![0u32; pos.len()];
    for i in order {
        let r = last.iter().position(|&l| pos[i] - l >= gap - 1e-9).unwrap_or(last.len());
        if r == last.len() {
            last.push(pos[i]);
        } else {
            last[r] = pos[i];
        }
        rows[i] = r as u32;
    }
    rows
}

/// Labels `h` high at the heights `ys`: each one moved up only as much as needed so none overlap (order kept,
/// the lowest never moves). Same order as `ys`.
pub fn slide_apart(ys: &[f64], h: f64) -> Vec<f64> {
    let mut order: Vec<usize> = (0..ys.len()).collect();
    order.sort_by(|&a, &b| ys[a].total_cmp(&ys[b]));
    let mut out = ys.to_vec();
    let mut prev = f64::NEG_INFINITY;
    for i in order {
        out[i] = ys[i].max(prev + h);
        prev = out[i];
    }
    out
}

/// The grids as DXF (R12, meters): lines on the GRID layer, the bubbles (circle + text) on the GRID_TAGS layer.
pub fn grid_dxf(grids: &[UserGrid], bubble_r: f64) -> String {
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n2\n");
    for (name, col) in [("GRID", 1), ("GRID_TAGS", 7)] {
        s.push_str(&format!("0\nLAYER\n2\n{name}\n70\n0\n62\n{col}\n6\nCONTINUOUS\n"));
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for g in grids {
        let (a, b) = (glam::DVec2::from(g.a), glam::DVec2::from(g.b));
        let d = (b - a).normalize_or_zero();
        // as on the drawing: the line between the ends, the bubbles in extension (tangent at the ends)
        s.push_str(&format!("0\nLINE\n8\nGRID\n10\n{}\n20\n{}\n30\n0.0\n11\n{}\n21\n{}\n31\n0.0\n", a.x, a.y, b.x, b.y));
        for c in [a - d * bubble_r, b + d * bubble_r] {
            s.push_str(&format!("0\nCIRCLE\n8\nGRID_TAGS\n10\n{}\n20\n{}\n30\n0.0\n40\n{}\n", c.x, c.y, bubble_r));
            // text centered in the bubble (72=1 center, 73=2 middle)
            s.push_str(&format!("0\nTEXT\n8\nGRID_TAGS\n10\n{x}\n20\n{y}\n30\n0.0\n40\n{h}\n1\n{t}\n72\n1\n73\n2\n11\n{x}\n21\n{y}\n31\n0.0\n", x = c.x, y = c.y, h = bubble_r * 0.9, t = g.name));
        }
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

impl App {
    /// RO / EN interface (saved in the settings).
    pub fn toggle_language(&mut self) {
        self.settings.romanian = !self.settings.romanian;
        crate::i18n::set_romanian(self.settings.romanian);
        self.settings.save();
    }

}

/// The grid generator parameters: origin (real, m), rotation, bays written short (`parse_axes`) / first label in
/// each direction.
#[derive(Clone, Debug)]
pub struct GridGen {
    pub origin: [f64; 2],
    pub angle_deg: f64,
    pub sx: String,
    pub fx: String,
    pub sy: String,
    pub fy: String,
}

impl Default for GridGen {
    fn default() -> Self {
        GridGen { origin: [0.0, 0.0], angle_deg: 0.0, sx: "4x6".into(), fx: "1".into(), sy: "3x6".into(), fy: "A".into() }
    }
}

/// Rotates the grids by `deg` around point `c` and moves them by `d` (real, m).
pub fn transform_grids(grids: &mut [UserGrid], c: [f64; 2], deg: f64, d: [f64; 2]) {
    let (s, co) = deg.to_radians().sin_cos();
    let rot = |p: [f64; 2]| {
        let (x, y) = (p[0] - c[0], p[1] - c[1]);
        [c[0] + x * co - y * s + d[0], c[1] + x * s + y * co + d[1]]
    };
    for g in grids {
        g.a = rot(g.a);
        g.b = rot(g.b);
    }
}

impl App {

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

impl App {

}

impl App {
}

/// Action started from the start page when a project is already open (after the "save?" question).
#[derive(Clone, Debug, PartialEq)]
pub enum StartAction {
    New,
    Open(String),
    OpenModelDialog,
    OpenProjectDialog,
    /// only closes the project (the start page stays)
    Close,
}

impl App {

}

// ------------------------------------------------------------------ relocation (like Navisworks: measure -> transform)
/// What gets moved: the model of the picked point or the selected elements.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum XformMode {
    /// point -> point (translation)
    Move,
    /// pivot, start direction, target direction (rotation around the vertical)
    Rotate,
    /// face of the element to move -> target face (in-plane rotation + snapping onto the face)
    Align,
}

impl XformMode {
    pub fn needed(self) -> usize {
        match self {
            XformMode::Move | XformMode::Align => 2,
            XformMode::Rotate => 3,
        }
    }
    pub fn hint(self, k: usize) -> &'static str {
        match (self, k) {
            (XformMode::Move, 0) => "Move: click the point to move FROM (snaps to corners)",
            (XformMode::Move, _) => "Move: click the point to move TO",
            (XformMode::Rotate, 0) => "Rotate: click the pivot point",
            (XformMode::Rotate, 1) => "Rotate: click a point giving the current direction",
            (XformMode::Rotate, _) => "Rotate: click a point giving the new direction",
            (XformMode::Align, 0) => "Align: click a face of the item to move",
            (XformMode::Align, _) => "Align: click the target face (the first face is placed against it)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct XformPick {
    pub mode: XformMode,
    /// true = the selected elements (translation only), false = the model of the first point
    pub selection: bool,
    /// (point, face normal, the element hit)
    pub pts: Vec<(Vec3, Vec3, ElemId)>,
}

/// The rotation around the vertical that brings horizontal direction `a` onto `b` (degrees).
pub fn z_angle(a: Vec3, b: Vec3) -> Option<f32> {
    let (a2, b2) = (a.truncate(), b.truncate());
    if a2.length() < 1e-4 || b2.length() < 1e-4 {
        return None;
    }
    Some(a2.angle_to(b2).to_degrees())
}

impl App {

}

fn pivot_rotate(p: Vec3, pivot: Vec3, rot: &Mat4) -> Vec3 {
    pivot + rot.transform_vector3(p - pivot)
}

fn fmt_vec_len(d: Vec3) -> String {
    format!("{} (ΔX {} ΔY {} ΔZ {})", fmt_len(d.length() as f64), fmt_num(d.x as f64), fmt_num(d.y as f64), fmt_num(d.z as f64))
}

impl App {
}

// ------------------------------------------------------------------ reference for Revit / AutoCAD (.mbref)
/// Simple format, read by the add-ins: "MBREF1", the origin (f64 x3, real meters), the element count, then per element:
/// name, GUID, type, level (u16 length + UTF-8), RGBA color, triangle count, the triangles (f32 x9, meters from the origin).
pub fn write_mbref(items: &[(&Model, &crate::model::Element)], origin: DVec3) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"MBREF1");
    for v in origin.to_array() {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&(items.len() as u32).to_le_bytes());
    let s = |b: &mut Vec<u8>, t: &str| {
        let t: String = t.chars().take(2000).collect();
        b.extend_from_slice(&(t.len() as u16).to_le_bytes());
        b.extend_from_slice(t.as_bytes());
    };
    for (m, e) in items {
        s(&mut b, &e.name);
        s(&mut b, &e.guid);
        s(&mut b, &e.ifc_type);
        s(&mut b, &e.storey);
        let cols = &m.tri_color[e.tri_start as usize..(e.tri_start + e.tri_count) as usize];
        let col = cols.first().copied().unwrap_or([200, 200, 200, 255]);
        b.extend_from_slice(&col);
        let tris = m.tris(e);
        b.extend_from_slice(&((tris.len() / 3) as u32).to_le_bytes());
        for v in tris {
            for c in [v.x, v.y, v.z] {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    b
}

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

/// the DXF layer name for an element type (without characters forbidden in AutoCAD)
pub fn cad_layer(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' { c } else { '_' }).collect();
    let t = t.trim().to_string();
    if t.is_empty() { "Model".into() } else { t }
}

/// DXF R12 with lines on layers (a different AutoCAD color per layer), units: meters
pub fn cut_dxf(segs: &[(String, [f64; 4])]) -> String {
    cut_dxf_layers(segs, &[])
}

/// like `cut_dxf`, with extra layers defined in the table (e.g. for texts added afterwards)
pub fn cut_dxf_layers(segs: &[(String, [f64; 4])], extra: &[&str]) -> String {
    let mut layers: Vec<&str> = segs.iter().map(|s| s.0.as_str()).chain(extra.iter().copied()).collect();
    layers.sort();
    layers.dedup();
    // LTYPE table: solid +Hidden (dashed) for the „BEHIND" layer
    let mut s = String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nTABLES\n");
    s.push_str("0\nTABLE\n2\nLTYPE\n70\n2\n0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n0\nLTYPE\n2\nHIDDEN\n70\n0\n3\nHidden line __ __\n72\n65\n73\n2\n40\n1.0\n49\n0.5\n74\n0\n49\n-0.5\n74\n0\n0\nENDTAB\n");
    s.push_str("0\nTABLE\n2\nLAYER\n");
    s.push_str(&format!("70\n{}\n", layers.len()));
    for l in layers.iter() {
        let behind = l.eq_ignore_ascii_case("BEHIND") || l.eq_ignore_ascii_case("HIDDEN");
        // the level lines: dashed, like on the screen and in the PDF
        let ltype = if behind || l.eq_ignore_ascii_case("LEVELS") { "HIDDEN" } else { "CONTINUOUS" };
        // 27.11: technical drawing palette (Inventor style), not random colors:
        //   7 = white/black (context), 8 = gray, 5 = blue, 1 = red (accents).
        let lower = l.to_ascii_lowercase();
        let color = if behind {
            8
        } else if lower.starts_with("clash_") {
            // Clash Map markers / legend: AutoCAD colour index per status
            match lower.as_str() {
                "clash_new" => 1,      // red
                "clash_active" => 30,  // orange
                "clash_reviewed" => 5, // blue
                "clash_approved" => 3, // green
                "clash_resolved" => 8, // grey
                "clash_selected" => 2, // yellow
                _ => 7,
            }
        } else {
            match lower.as_str() {
                "dims" | "dims_text" => 5, // dimensions: blue
                "sheet" | "sheet_text" => 7, // border / title block: black
                "tags" => 1, // labels: subtle red
                "cloud" => 8,       // point cloud dots: grey
                "levels" | "level_marks" | "levels_text" => 94, // levels: dark green, no other layer has it
                "hatch" | "grids" | "grid_text" => 8, // hatch, grids: gray
                _ => 7, // the cut and the elements: black
            }
        };
        s.push_str(&format!("0\nLAYER\n2\n{l}\n70\n0\n62\n{color}\n6\n{ltype}\n"));
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for (l, p) in segs {
        s.push_str(&format!("0\nLINE\n8\n{l}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n11\n{:.4}\n21\n{:.4}\n31\n0.0\n", p[0], p[1], p[2], p[3]));
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// The cut lines placed on a sheet (A3 / A2 / A1 / A0, millimeters) at the chosen or automatic scale
/// (the largest standard scale at which it fits), with border and the editable title block.
/// `segs` are in meters (real coordinates). Returns the DXF and the scale (1:N).
pub fn cut_sheet_dxf(segs: &[(String, [f64; 4])], tb: &crate::pdf::TitleBlock, project: &str, title: &str, date: &str) -> (String, u32) {
    cut_sheet_dxf_annot(segs, &[], tb, project, title, date)
}

/// The drawing order of a 2D layer (the same in the 2D preview, the Multi-view, the clash map and the PDF):
/// 0 fine lines (point cloud dots, hatch, grids, levels, dimensions), 1 hidden, 2 visible, 3 the cut outline - the
/// thick lines come last and stay on top. A layer not listed here is a cut outline.
pub fn layer_rank(l: &str) -> u8 {
    match l.to_ascii_uppercase().as_str() {
        "CLOUD" | "HATCH" | "GRIDS" | "LEVELS" | "LEVEL_MARKS" | "DIMS" => 0,
        "HIDDEN" | "BEHIND" => 1,
        "VISIBLE" => 2,
        _ => 3,
    }
}

/// Fits the lines AND the texts of a drawing in an area: `size(t)` = a text's width and height in the output units
/// (screen pixels, PDF points), `fit(w, h)` = output units per metre that make a w x h m drawing fit. Returns the
/// extent in metres and the units per metre. A few rounds: as the drawing shrinks, a text covers more metres.
pub fn fit_with_texts(segs: &[(String, [f64; 4])], texts: &[CadText], size: impl Fn(&CadText) -> (f64, f64), fit: impl Fn(f64, f64) -> f64) -> ([f64; 4], f64) {
    let mut g = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (_, p) in segs {
        g = [g[0].min(p[0]).min(p[2]), g[1].min(p[1]).min(p[3]), g[2].max(p[0]).max(p[2]), g[3].max(p[1]).max(p[3])];
    }
    if g[0] > g[2] {
        return ([0.0, 0.0, 1.0, 1.0], fit(1.0, 1.0));
    }
    let mut sc = fit((g[2] - g[0]).max(1e-3), (g[3] - g[1]).max(1e-3));
    let mut b = g;
    for _ in 0..16 {
        b = g;
        for t in texts {
            let (w, h) = size(t);
            let (w, h) = (w / sc, h / sc);
            let (s, c) = t.rot.to_radians().sin_cos();
            // the text box from its bottom-left corner, turned by its angle
            for (dx, dy) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
                let (x, y) = (t.x + dx * c - dy * s, t.y + dx * s + dy * c);
                b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
            }
        }
        let next = fit((b[2] - b[0]).max(1e-3), (b[3] - b[1]).max(1e-3));
        let done = (next - sc).abs() <= sc * 1e-3;
        sc = next;
        if done {
            break;
        }
    }
    (b, sc)
}

/// The sheet scale (1:N) and the extent in metres of the lines AND the texts: the largest standard scale at which
/// everything fits in the drawing area of the sheet (or the scale set in the title block).
pub fn sheet_fit(segs: &[(String, [f64; 4])], texts: &[CadText], tb: &crate::pdf::TitleBlock) -> (u32, [f64; 4]) {
    let (sw, sh) = crate::pdf::paper_mm(&tb.paper);
    let (aw, ah) = (sw - 30.0, sh - 20.0 - 48.0 - 10.0);
    let size = |t: &CadText| (t.s.chars().count() as f64 * t.mm * 0.8, t.mm);
    let scale = if tb.scale > 0 {
        tb.scale
    } else {
        // mm of paper per metre that would just fit, then the standard scale at or under it
        let (_, f) = fit_with_texts(segs, texts, size, |w, h| (aw / w).min(ah / h));
        crate::pdf::SCALES.into_iter().find(|n| 1000.0 / *n as f64 <= f * (1.0 + 1e-9)).unwrap_or(10000)
    };
    let (b, _) = fit_with_texts(segs, texts, size, |_, _| 1000.0 / scale as f64);
    (scale, b)
}

/// like `cut_sheet_dxf`, plus the plan texts (labels, dimensions, grids, levels) moved onto the sheet (height in paper mm).
pub fn cut_sheet_dxf_annot(segs: &[(String, [f64; 4])], texts: &[CadText], tb: &crate::pdf::TitleBlock, project: &str, title: &str, date: &str) -> (String, u32) {
    let (sw, sh) = crate::pdf::paper_mm(&tb.paper);
    const MARGIN: f64 = 10.0;
    const TB_W: f64 = 185.0;
    const TB_H: f64 = 48.0;
    // drawing area: the sheet without margins and without the title block strip
    let (aw, ah) = (sw - 2.0 * MARGIN - 10.0, sh - 2.0 * MARGIN - TB_H - 10.0);
    // the drawing at 1:N on the paper (mm), centred with its texts, so the labels stay inside the frame
    let (scale, [x0, y0, x1, y1]) = sheet_fit(segs, texts, tb);
    let k = 1000.0 / scale as f64;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (ox, oy) = (MARGIN + 5.0 + aw / 2.0, MARGIN + TB_H + 5.0 + ah / 2.0);
    let mut out: CadSegs = segs.iter().map(|(l, p)| (l.clone(), [ox + (p[0] - cx) * k, oy + (p[1] - cy) * k, ox + (p[2] - cx) * k, oy + (p[3] - cy) * k])).collect();
    let mut line = |a: f64, b: f64, c: f64, d: f64| out.push(("SHEET".to_string(), [a, b, c, d]));
    let rect = |l: &mut dyn FnMut(f64, f64, f64, f64), a: f64, b: f64, c: f64, d: f64| {
        l(a, b, c, b);
        l(c, b, c, d);
        l(c, d, a, d);
        l(a, d, a, b);
    };
    rect(&mut line, 0.0, 0.0, sw, sh);
    rect(&mut line, MARGIN, MARGIN, sw - MARGIN, sh - MARGIN);
    // the title block: bottom right, 185 x 48 mm - company / project | title | drawn, checked | date, rev | scale | no
    let (tx, ty) = (sw - MARGIN - TB_W, MARGIN);
    let r = sw - MARGIN;
    rect(&mut line, tx, ty, r, ty + TB_H);
    line(tx, ty + 34.0, r, ty + 34.0);
    line(tx, ty + 22.0, r, ty + 22.0);
    line(tx, ty + 11.0, r, ty + 11.0);
    line(tx + 120.0, ty, tx + 120.0, ty + 22.0);
    line(tx + 150.0, ty, tx + 150.0, ty + 22.0);
    let mut extra: Vec<&str> = vec!["SHEET_TEXT"];
    extra.extend(texts.iter().map(|t| t.layer.as_str()));
    let mut dxf = cut_dxf_layers(&out, &extra);
    let plan_txt: String = texts.iter().map(|t| CadText { x: ox + (t.x - cx) * k, y: oy + (t.y - cy) * k, ..t.clone() }.dxf(1.0)).collect();
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &plan_txt);
    }
    let txt =|x: f64, y: f64, hgt: f64, s: &str| format!("0\nTEXT\n8\nSHEET_TEXT\n10\n{x:.2}\n20\n{y:.2}\n30\n0.0\n40\n{hgt:.2}\n1\n{}\n", s.replace('\n', " "));
    let or = |s: &str, d: &str| if s.trim().is_empty() { d.to_string() } else { s.trim().to_string() };
    let mut t = String::new();
    if !tb.company.trim().is_empty() {
        t.push_str(&txt(tx + 3.0, ty + 43.0, 2.5, &tb.company.to_uppercase()));
    }
    t.push_str(&txt(tx + 3.0, ty + 37.0, 4.5, tb.project_or(project)));
    if !tb.client.trim().is_empty() {
        t.push_str(&txt(tx + 120.0, ty + 43.0, 2.5, &format!("Client: {}", tb.client)));
    }
    t.push_str(&txt(tx + 3.0, ty + 26.0, 4.0, title));
    t.push_str(&txt(tx + 3.0, ty + 15.0, 2.5, &format!("Drawn: {}    Checked: {}", or(&tb.drawn, "-"), or(&tb.checked, "-"))));
    t.push_str(&txt(tx + 3.0, ty + 4.0, 2.5, &format!("Date: {}    {}", date.get(..10).unwrap_or(date), or(&tb.notes, "ManageBIM"))));
    t.push_str(&txt(tx + 122.0, ty + 15.0, 2.2, "SCALE"));
    t.push_str(&txt(tx + 122.0, ty + 4.0, 3.5, &format!("1:{scale}")));
    t.push_str(&txt(tx + 152.0, ty + 15.0, 2.2, &format!("REV {}", or(&tb.revision, "-"))));
    t.push_str(&txt(tx + 152.0, ty + 3.5, 4.5, &format!("{}01", tb.number_prefix)));
    t.push_str(&txt(MARGIN + 3.0, MARGIN + 3.0, 2.2, &format!("{} - 1:{scale}", tb.paper)));
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &t);
    }
    // the sheet is in millimeters
    let dxf = dxf.replacen("$INSUNITS\n70\n6\n", "$INSUNITS\n70\n4\n", 1);
    (dxf, scale)
}

/// A text of the 2D plan (label, dimension, grid, level). `mm` = the height on paper;
/// in Model space it is multiplied by `u` (meters per paper mm). `rot` in degrees.
#[derive(Clone, Debug)]
pub struct CadText {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub mm: f64,
    pub rot: f64,
    pub s: String,
}

impl CadText {
    pub fn new(layer: &str, x: f64, y: f64, mm: f64, rot: f64, s: impl Into<String>) -> Self {
        CadText { layer: layer.into(), x, y, mm, rot, s: s.into() }
    }
    /// the TEXT entity; `k` = drawing units per paper mm
    pub fn dxf(&self, k: f64) -> String {
        let s: String = self.s.chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).collect();
        format!("0\nTEXT\n8\n{}\n10\n{:.4}\n20\n{:.4}\n30\n0.0\n40\n{:.4}\n1\n{}\n50\n{:.2}\n", self.layer, self.x, self.y, self.mm * k, s, self.rot)
    }
}

/// DXF in Model space (meters) with the lines and the plan texts - `u` = meters per paper mm (0.1 = 1:100).
pub fn cut_dxf_annot(segs: &[(String, [f64; 4])], texts: &[CadText], u: f64) -> String {
    let extra: Vec<&str> = texts.iter().map(|t| t.layer.as_str()).collect();
    let mut dxf = cut_dxf_layers(segs, &extra);
    let t: String = texts.iter().map(|t| t.dxf(u)).collect();
    if let Some(p) = dxf.rfind("0\nENDSEC\n0\nEOF") {
        dxf.insert_str(p, &t);
    }
    dxf
}

/// ANSI31 hatch (lines at 45 degrees, step `spacing`) inside the cut outline of an element.
/// The outline comes from cutting the triangles of a closed surface, so the even / odd rule delimits the interior.
pub fn hatch_lines(contour: &[[f64; 4]], spacing: f64) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    if contour.len() < 3 || spacing <= 0.0 {
        return out;
    }
    let r = std::f64::consts::FRAC_1_SQRT_2;
    // u along the hatch, v perpendicular
    let uv = |x: f64, y: f64| ((x + y) * r, (y - x) * r);
    let xy = |u: f64, v: f64| ((u - v) * r, (u + v) * r);
    let e: Vec<((f64, f64), (f64, f64))> = contour.iter().map(|s| (uv(s[0], s[1]), uv(s[2], s[3]))).collect();
    let (vmin, vmax) = e.iter().fold((f64::MAX, f64::MIN), |(a, b), (p, q)| (a.min(p.1).min(q.1), b.max(p.1).max(q.1)));
    if (vmax - vmin) / spacing > 4000.0 {
        return out;
    }
    // the lines on a global grid: the hatches of neighboring elements continue
    let mut v = (vmin / spacing).ceil() * spacing;
    let mut xs: Vec<f64> = Vec::new();
    while v <= vmax {
        xs.clear();
        for (p, q) in &e {
            if (p.1 < v) != (q.1 < v) {
                xs.push(p.0 + (q.0 - p.0) * (v - p.1) / (q.1 - p.1));
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        for w in xs.as_chunks::<2>().0 {
            if w[1] - w[0] > 1e-6 {
                let (a, b) = (xy(w[0], v), xy(w[1], v));
                out.push([a.0, a.1, b.0, b.1]);
            }
        }
        v += spacing;
    }
    out
}

/// The elements hatched in plan / section (structure and walls).
pub fn cut_is_hatched(ifc_type: &str) -> bool {
    let t = ifc_type.to_lowercase();
    ["wall", "column", "slab", "beam", "footing", "pile", "stair", "ramp", "roof"].iter().any(|k| t.contains(k)) && !t.contains("opening")
}

/// The label of a cut element: doors / windows -> the number (Mark / Number / Tag or the last part of the name),
/// walls -> the type. None for the rest.
pub fn cut_tag(e: &crate::model::Element) -> Option<String> {
    let t = e.ifc_type.to_lowercase();
    let prop = |names: &[&str]| e.props.iter().find(|p| names.iter().any(|n| p.name.eq_ignore_ascii_case(n)) && !p.value.trim().is_empty()).map(|p| p.value.trim().to_string());
    let parts: Vec<&str> = e.name.split(':').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if t.contains("door") || t.contains("window") {
        let v = prop(&["Mark", "Number", "Nr", "Tag"]).or_else(|| parts.last().map(|s| s.to_string()))?;
        return Some(v.chars().take(24).collect());
    }
    if t.contains("wall") {
        let v = prop(&["Type Name", "Type", "ObjectType"]).or_else(|| if parts.len() >= 2 { Some(parts[1].to_string()) } else { parts.first().map(|s| s.to_string()) })?;
        return Some(v.chars().take(32).collect());
    }
    None
}

fn circle_segs(layer: &str, c: [f64; 2], r: f64, out: &mut CadSegs) {
    const N: usize = 20;
    for i in 0..N {
        let (a, b) = (i as f64 / N as f64 * std::f64::consts::TAU, (i + 1) as f64 / N as f64 * std::f64::consts::TAU);
        out.push((layer.into(), [c[0] + r * a.cos(), c[1] + r * a.sin(), c[0] + r * b.cos(), c[1] + r * b.sin()]));
    }
}

/// the angle of a text readable from the bottom / from the right: (-90, 90]
pub fn read_angle(dx: f64, dy: f64) -> f64 {
    let mut a = dy.atan2(dx).to_degrees();
    if a > 90.0 + 1e-6 {
        a -= 180.0;
    } else if a <= -90.0 + 1e-6 {
        a += 180.0;
    }
    a
}

/// the approximate width of a text (meters), `u` = meters per paper mm
fn text_w(s: &str, mm: f64, u: f64) -> f64 {
    s.chars().count() as f64 * mm * u * 0.8
}

/// The grids in plan: the grid line, the bubble with the label at one end and dimension chains between the parallel grids
/// (plus the overall dimension) at the other end. Coordinates in meters.
pub fn plan_grid_annotations(grids: &[UserGrid], u: f64, segs: &mut CadSegs, texts: &mut Vec<CadText>) {
    let r_b = 4.5 * u;
    type DimItem<'a> = ([f64; 2], [f64; 2], [f64; 2], &'a str);
    let mut items: Vec<DimItem<'_>> = Vec::new();
    for g in grids {
        let (dx, dy) = (g.b[0] - g.a[0], g.b[1] - g.a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-6 {
            continue;
        }
        items.push((g.a, g.b, [dx / l, dy / l], g.name.as_str()));
    }
    // groups of parallel grids
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for i in 0..items.len() {
        let d = items[i].2;
        match groups.iter_mut().find(|gr| {
            let e = items[gr[0]].2;
            (d[0] * e[0] + d[1] * e[1]).abs() > 0.9998
        }) {
            Some(gr) => gr.push(i),
            None => groups.push(vec![i]),
        }
    }
    for gr in &groups {
        let d = items[gr[0]].2;
        let n = [-d[1], d[0]];
        // each grid: (offset along the normal, min t, max t, label) in the system of the first grid in the group
        let mut rows: Vec<(f64, f64, f64, &str)> = gr
            .iter()
            .map(|&i| {
                let (a, b, _, name) = items[i];
                let (ta, tb) = (a[0] * d[0] + a[1] * d[1], b[0] * d[0] + b[1] * d[1]);
                (a[0] * n[0] + a[1] * n[1], ta.min(tb), ta.max(tb), name)
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let p = |o: f64, t: f64| [n[0] * o + d[0] * t, n[1] * o + d[1] * t];
        // a bubble at both ends; grids closer than a bubble get their bubbles one row further out, on a leader
        let lane = stagger(&rows.iter().map(|r| r.0).collect::<Vec<_>>(), 2.0 * r_b + 0.5 * u);
        let out = |k: usize| 2.0 * r_b * lane[k] as f64;
        for (k, &(o, t0, t1, name)) in rows.iter().enumerate() {
            let (a, b) = (p(o, t0 - out(k)), p(o, t1 + out(k)));
            segs.push(("GRIDS".into(), [a[0], a[1], b[0], b[1]]));
            for c in [p(o, t0 - out(k) - r_b), p(o, t1 + out(k) + r_b)] {
                circle_segs("GRIDS", c, r_b, segs);
                texts.push(CadText::new("GRID_TEXT", c[0] - text_w(name, 2.5, u) / 2.0, c[1] - 1.25 * u, 2.5, 0.0, name));
            }
        }
        if rows.len() < 2 {
            continue;
        }
        // the dimensions: beyond the bubbles at the far end
        let tmax = rows.iter().enumerate().map(|(k, r)| r.2 + out(k) + 2.0 * r_b).fold(f64::MIN, f64::max) - 3.0 * u;
        let rot = read_angle(n[0], n[1]);
        let (rc, rs) = (rot.to_radians().cos(), rot.to_radians().sin());
        let chain = |t: f64, idx: &[usize], segs: &mut CadSegs, texts: &mut Vec<CadText>| {
            let (a, b) = (p(rows[idx[0]].0, t), p(rows[idx[idx.len() - 1]].0, t));
            segs.push(("DIMS".into(), [a[0], a[1], b[0], b[1]]));
            for &k in idx {
                let o = rows[k].0;
                // extension line from the grid end and the 45 degree tick
                let (e0, e1) = (p(o, rows[k].2 + out(k) + 2.0 * r_b + 1.0 * u), p(o, t + 1.5 * u));
                segs.push(("DIMS".into(), [e0[0], e0[1], e1[0], e1[1]]));
                let q = p(o, t);
                let s = [(d[0] + n[0]) * u, (d[1] + n[1]) * u];
                segs.push(("DIMS".into(), [q[0] - s[0], q[1] - s[1], q[0] + s[0], q[1] + s[1]]));
            }
            for w in idx.windows(2) {
                let (oa, ob) = (rows[w[0]].0, rows[w[1]].0);
                let mm = ((ob - oa) * 1000.0).round();
                if mm < 1.0 {
                    continue;
                }
                let label = format!("{mm:.0}");
                let half = text_w(&label, 2.5, u) / 2.0;
                let m = p((oa + ob) / 2.0, t);
                // above the dimension line, in the reading direction of the text
                let m = [m[0] - rs * 0.8 * u, m[1] + rc * 0.8 * u];
                texts.push(CadText::new("DIMS_TEXT", m[0] - half * rc, m[1] - half * rs, 2.5, rot, label));
            }
        };
        let all: Vec<usize> = (0..rows.len()).collect();
        chain(tmax + 12.0 * u, &all, segs, texts);
        if rows.len() > 2 {
            chain(tmax + 20.0 * u, &[0, rows.len() - 1], segs, texts);
        }
    }
}

/// On a vertical section: the level lines with name and elevation (m) and the grids cut by the plane (with the bubble on top).
/// `axis` = 0 (plane at X = value, horizontal = Y) or 1 (plane at Y = value, horizontal = X);
/// `bbox` = [x0, y0, x1, y1] of the cut in the drawing coordinates.
#[allow(clippy::too_many_arguments)]
pub fn section_annotations(levels: &[(String, f64)], grids: &[UserGrid], axis: usize, value: f64, bbox: [f64; 4], u: f64, dims: bool, levels_on: bool, segs: &mut CadSegs, texts: &mut Vec<CadText>) {
    let [x0, y0, x1, y1] = bbox;
    if levels_on {
        let shown: Vec<&(String, f64)> = levels.iter().filter(|(_, z)| *z >= y0 - 5.0 && *z <= y1 + 5.0).collect();
        // levels a few cm apart: the labels slide up so none overlap, with a leader from the marker
        let ty = slide_apart(&shown.iter().map(|(_, z)| *z + 0.5 * u).collect::<Vec<_>>(), 3.5 * u);
        for ((name, z), ty) in shown.into_iter().zip(ty) {
            segs.push(("LEVELS".into(), [x0 - 10.0 * u, *z, x1 + 10.0 * u, *z]));
            // the elevation marker (triangle with its tip on the line)
            let tx = x1 + 10.0 * u;
            segs.push(("LEVEL_MARKS".into(), [tx, *z, tx + 2.0 * u, *z + 2.5 * u]));
            segs.push(("LEVEL_MARKS".into(), [tx + 2.0 * u, *z + 2.5 * u, tx - 2.0 * u, *z + 2.5 * u]));
            segs.push(("LEVEL_MARKS".into(), [tx - 2.0 * u, *z + 2.5 * u, tx, *z]));
            if ty > *z + 0.5 * u + 1e-9 {
                segs.push(("LEVEL_MARKS".into(), [tx + 2.0 * u, *z + 2.5 * u, tx + 3.0 * u, ty + 1.25 * u]));
            }
            texts.push(CadText::new("LEVELS_TEXT", tx + 3.5 * u, ty, 2.5, 0.0, format!("{name}  {}{:.3}", if *z >= 0.0 { "+" } else { "" }, z)));
        }
    }
    let mut grid_x: Vec<f64> = Vec::new();
    let mut cut: Vec<(f64, &str)> = Vec::new();
    if levels_on { for g in grids {
        // the intersection of the grid (2D) with the section plane
        let (a, b) = (g.a[axis] - value, g.b[axis] - value);
        if (a > 1e-9 && b > 1e-9) || (a < -1e-9 && b < -1e-9) || (b - a).abs() < 1e-9 {
            continue;
        }
        let t = -a / (b - a);
        let o = 1 - axis;
        let h = g.a[o] + (g.b[o] - g.a[o]) * t;
        if h < x0 - 2.0 || h > x1 + 2.0 {
            continue;
        }
        grid_x.push(h);
        cut.push((h, g.name.as_str()));
    } }
    // the bubbles on top; grids closer than a bubble get theirs one row higher
    let lane = stagger(&cut.iter().map(|c| c.0).collect::<Vec<_>>(), 9.5 * u);
    for (&(h, name), row) in cut.iter().zip(lane) {
        let up = 9.0 * u * row as f64;
        segs.push(("GRIDS".into(), [h, y0 - 5.0 * u, h, y1 + 10.0 * u + up]));
        circle_segs("GRIDS", [h, y1 + 14.5 * u + up], 4.5 * u, segs);
        texts.push(CadText::new("GRID_TEXT", h - text_w(name, 2.5, u) / 2.0, y1 + 13.25 * u + up, 2.5, 0.0, name));
    }
    // ---- CHAIN DIMENSIONS (technical drawing): dimension line + extension lines + 45° tick + text.
    // Vertical: between consecutive levels; Horizontal: between the grid lines cut by the plane.
    if !dims { return; }
    let tick = |x: f64, y: f64, segs: &mut CadSegs| {
        segs.push(("DIMS".into(), [x - 1.2 * u, y - 1.2 * u, x + 1.2 * u, y + 1.2 * u]));
    };
    // vertical (left of the drawing)
    let mut zs: Vec<f64> = levels.iter().map(|(_, z)| *z).filter(|z| *z > y0 - 5.0 && *z < y1 + 5.0).collect();
    zs.sort_by(|a, b| a.total_cmp(b));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    if zs.len() >= 2 {
        let dx = x0 - 14.0 * u;
        segs.push(("DIMS".into(), [dx, zs[0], dx, zs[zs.len() - 1]]));
        for &z in &zs {
            segs.push(("DIMS".into(), [dx - 2.0 * u, z, x0 - 1.0 * u, z]));
            tick(dx, z, segs);
        }
        for w in zs.windows(2) {
            let d = (w[1] - w[0]).abs();
            if d < 0.01 { continue; }
            let label = format!("{:.2}", d);
            texts.push(CadText::new("DIMS_TEXT", dx - 1.5 * u, (w[0] + w[1]) * 0.5, 2.5, 90.0, label));
        }
    }
    // horizontal (below the drawing)
    grid_x.sort_by(|a, b| a.total_cmp(b));
    grid_x.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    if grid_x.len() >= 2 {
        let dy = y0 - 16.0 * u;
        segs.push(("DIMS".into(), [grid_x[0], dy, grid_x[grid_x.len() - 1], dy]));
        for &x in &grid_x {
            segs.push(("DIMS".into(), [x, dy - 2.0 * u, x, y0 - 2.0 * u]));
            tick(x, dy, segs);
        }
        for w in grid_x.windows(2) {
            let d = (w[1] - w[0]).abs();
            if d < 0.01 { continue; }
            let label = format!("{:.2}", d);
            let half = text_w(&label, 2.5, u) / 2.0;
            texts.push(CadText::new("DIMS_TEXT", (w[0] + w[1]) * 0.5 - half, dy - 4.0 * u, 2.5, 0.0, label));
        }
    }
}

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
    Grids {
        layer: Option<String>,
    },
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

// ====================================================================== parameters added by the user

/// A parameter added in ManageBIM to an element (e.g. elements without data from DWG / OBJ / STEP),
/// saved in the project and applied on every load: model (the file name) + GUID (or #index).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserParam {
    pub model: String,
    pub key: String,
    pub name: String,
    pub value: String,
    /// the user data tab (Navisworks: User Data Tab); old projects: "User"
    #[serde(default = "user_group_default")]
    pub group: String,
}

fn user_group_default() -> String {
    USER_GROUP.to_string()
}

/// the default group of the properties added by the user (old projects)
pub const USER_GROUP: &str = "User";

/// Property import from Excel / CSV: the file read and the choices in the import window.
#[derive(Clone, Debug, Default)]
pub struct PropImport {
    pub path: String,
    pub rows: Vec<Vec<String>>,
    /// the header row
    pub header: usize,
    /// the column with the element key
    pub key_col: usize,
    /// how the key is matched: "GlobalId", "Name" or the name of a property
    pub match_by: String,
    /// the tab the properties are written to
    pub tab: String,
    /// only the selected elements
    pub only_selected: bool,
}

/// the key of an element: the GUID or "#index" when it has no GUID
pub fn user_key(e: &Element, idx: usize) -> String {
    if e.guid.trim().is_empty() { format!("#{idx}") } else { e.guid.clone() }
}

/// What the user wrote over the model: (model, element key, tab, lowercase property).
pub type UserPropKey = (String, String, String, String);

/// The state of the user properties: which values are theirs on each element and the
/// ORIGINAL values they replaced (so they come back if the override is deleted - nothing is lost).
#[derive(Default)]
pub struct UserShadow {
    pub applied: HashSet<UserPropKey>,
    /// the original value (exact name + value) before the first override
    pub orig: HashMap<UserPropKey, (String, String)>,
}

/// Writes the user parameters into the model properties (the user tabs are rebuilt from scratch).
pub fn apply_user_params(m: &mut Model, params: &[UserParam]) {
    let mut sh = UserShadow::default();
    let prev = HashSet::new();
    apply_user_params_shadow(m, params, &prev, &mut sh);
}

/// Applies the user parameters to a model, element by element:
/// 1. removes the values previously set by the user (`prev` = (key, tab, property) of the model) and
///    the "User" tab, putting back the original values they had replaced;
/// 2. writes the current parameters; if the element already had the property (from IFC / Revit), the original value
///    is kept in `sh.orig` and comes back when the override is deleted.
///
/// Only the elements with parameters are touched - the properties of the others stay unchanged.
pub fn apply_user_params_shadow(m: &mut Model, params: &[UserParam], prev: &HashSet<(String, String, String)>, sh: &mut UserShadow) {
    let model = m.name.clone();
    let mine: Vec<&UserParam> = params.iter().filter(|p| p.model == model).collect();
    let had_user_tab = m.elements.iter().any(|e| e.props.iter().any(|p| &*p.group == USER_GROUP));
    if mine.is_empty() && prev.is_empty() && !had_user_tab {
        return;
    }
    let mut by_key: HashMap<&str, Vec<&UserParam>> = HashMap::new();
    for p in &mine {
        by_key.entry(p.key.as_str()).or_default().push(p);
    }
    let prev_keys: HashSet<&str> = prev.iter().map(|k| k.0.as_str()).collect();
    for (i, e) in m.elements.iter_mut().enumerate() {
        let k = user_key(e, i);
        let here = by_key.get(k.as_str());
        if here.is_none() && !prev_keys.contains(k.as_str()) && !e.props.iter().any(|p| &*p.group == USER_GROUP) {
            continue;
        }
        // 1. the old user values out, the originals back
        let mut restored: Vec<crate::model::Prop> = Vec::new();
        e.props.retain(|p| {
            let nl = p.name.to_lowercase();
            let mine_before = prev.contains(&(k.clone(), p.group.to_string(), nl.clone()));
            if &*p.group == USER_GROUP || mine_before {
                if mine_before {
                    if let Some((n, v)) = sh.orig.get(&(model.clone(), k.clone(), p.group.to_string(), nl)) {
                        if !restored.iter().any(|r| r.group == p.group && r.name.eq_ignore_ascii_case(n)) {
                            restored.push(crate::model::Prop { group: p.group.clone(), name: n.clone().into(), value: v.clone().into() });
                        }
                    }
                }
                false
            } else {
                true
            }
        });
        e.props.extend(restored);
        // 2. the current values
        if let Some(v) = here {
            for p in v {
                let nl = p.name.to_lowercase();
                let key = (model.clone(), k.clone(), p.group.clone(), nl.clone());
                if let Some(pos) = e.props.iter().position(|q| *q.group == *p.group && q.name.to_lowercase() == nl) {
                    let q = e.props.remove(pos);
                    sh.orig.entry(key.clone()).or_insert((q.name.to_string(), q.value.to_string()));
                    e.props.retain(|q| !(*q.group == *p.group && q.name.to_lowercase() == nl));
                }
                e.props.push(crate::model::Prop { group: p.group.clone().into(), name: p.name.clone().into(), value: p.value.clone().into() });
                sh.applied.insert(key);
            }
        }
    }
}

/// the displayed name of a property
pub fn prop_display_name(n: &str) -> &str {
    n
}

impl App {

    // ------------------------------------------------------------------ property import / export

}

/// the normalized key for matching (no leading/trailing spaces, lowercase GUIDs)
fn norm_key(s: &str) -> String {
    let t = s.trim();
    if t.len() == 36 && t.matches('-').count() == 4 { t.to_ascii_lowercase() } else { t.to_string() }
}
