//! The state structs of the windows and tools (clash, materials, MCP, 4D, cloud, update, bsdd, sections, path tracer, levels).

use super::*;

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
pub type ThumbJob = (
    std::sync::mpsc::Sender<String>,
    std::sync::mpsc::Receiver<(String, Option<crate::materials::Thumb>)>,
);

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
    pub dicts_rx:
        Option<std::sync::mpsc::Receiver<Result<Vec<crate::bsdd::BsddDictionary>, String>>>,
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
        PathTraceState {
            job: None,
            open: false,
            tex: None,
            params: (256, 256, 32, 30.0),
            notified: false,
            done_at: None,
            preview_count: 0,
            preview_at: None,
        }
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
