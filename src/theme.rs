//! Light / Dark / Nord themes and persistent user settings.
use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Theme {
    Dark,
    Light,
    /// the Nord palette (nordtheme.com): arctic blue-grey, soft contrast
    Nord,
    /// Tokyo Night (github.com/folke/tokyonight.nvim): night blue, blue / purple accents
    #[serde(alias = "Tokyo Night")]
    TokyoNight,
    /// Studio: almost black, electric blue accent, panels like cards (the look of a modern BIM application)
    Studio,
    /// High Contrast (WCAG AA): pure black / white with a yellow accent and cyan selection
    HighContrast,
}

impl Theme {
    pub fn is_dark(self) -> bool {
        self != Theme::Light
    }
    pub fn label(self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::Nord => "Nord",
            Theme::TokyoNight => "Tokyo Night",
            Theme::Studio => "Studio",
            Theme::HighContrast => "High Contrast",
        }
    }
    /// the next theme on click on the button in the tab bar
    pub fn next(self) -> Theme {
        match self {
            Theme::Dark => Theme::Nord,
            Theme::Nord => Theme::TokyoNight,
            Theme::TokyoNight => Theme::Studio,
            Theme::Studio => Theme::HighContrast,
            Theme::HighContrast => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }
}

// Design tokens for the corner radius (Mitcad style): pill tabs, rounded cards.
pub const RADIUS_SM: f32 = 6.0;  // badge, chip
pub const RADIUS_MD: f32 = 10.0;  // buttons, ribbon cards
pub const RADIUS_LG: f32 = 14.0; // panels, windows, the cards on the canvas

/// The interface density: Compact (more room for the model) or Comfortable (more air, easier to hit).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Density {
    #[default]
    Compact,
    Comfortable,
}

/// Mapping a user tab name (from custom properties) to an IFC PropertySet name on export.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UserTabMapRule {
    pub user_tab: String,
    pub pset_name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}

/// The same file with / or \ (command line vs dialog) is one Recent entry; Windows paths ignore the case.
pub fn recent_key(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

impl Density {
    pub fn label(self) -> &'static str {
        match self {
            Density::Compact => "Compact",
            Density::Comfortable => "Comfortable",
        }
    }
    pub fn next(self) -> Density {
        match self {
            Density::Compact => Density::Comfortable,
            Density::Comfortable => Density::Compact,
        }
    }
}

/// The current density, read by `apply` (set from `update()`).
static DENSITY_COMFORTABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_density(d: Density) {
    DENSITY_COMFORTABLE.store(d == Density::Comfortable, Ordering::Relaxed);
}

/// Accessibility: reduce or disable animations (set from `update()`).
static REDUCED_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_reduced_motion(v: bool) {
    REDUCED_MOTION.store(v, Ordering::Relaxed);
}

/// Accessibility: show visible focus ring for keyboard navigation (set from `update()`).
static FOCUS_RING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_focus_ring(v: bool) {
    FOCUS_RING.store(v, Ordering::Relaxed);
}

/// Accessibility: enable selectable labels for screen readers (set from `update()`).
static SCREEN_READER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_screen_reader(v: bool) {
    SCREEN_READER.store(v, Ordering::Relaxed);
}

/// Whether the operating system is in dark mode (Windows: the Personalize setting; others: dark).
/// Read once and cached; used by the "Auto" theme.
pub fn os_dark() -> bool {
    static OS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OS.get_or_init(|| {
        #[cfg(windows)]
        {
            if let Ok(o) = std::process::Command::new("reg")
                .args(["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "/v", "AppsUseLightTheme"])
                .output()
            {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some(v) = s.lines().find(|l| l.contains("AppsUseLightTheme")) {
                    return !v.contains("0x1");
                }
            }
            true
        }
        #[cfg(not(windows))]
        {
            true
        }
    })
}

/// The accent colour of the current theme (active buttons, selection, progress) - set by `apply`.
static ACCENT_RGB: AtomicU32 = AtomicU32::new(0x3b82f6);

/// The status colours of the current theme (text and marks for pass / warning / fail) - set by `apply`, so they
/// read well on every theme instead of one fixed green and red.
static STATUS_RGB: [AtomicU32; 3] = [AtomicU32::new(0x6ed67d), AtomicU32::new(0xf0aa3c), AtomicU32::new(0xf57064)];

fn status(i: usize) -> Color32 {
    let v = STATUS_RGB[i].load(Ordering::Relaxed);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// passed, done, connected
pub fn status_ok() -> Color32 {
    status(0)
}

/// needs attention, out of date
pub fn status_warn() -> Color32 {
    status(1)
}

/// failed, error
pub fn status_bad() -> Color32 {
    status(2)
}

pub fn accent() -> Color32 {
    let v = ACCENT_RGB.load(Ordering::Relaxed);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The text on an accent button: white on the dark blue of the Light theme, dark on the brighter accents.
pub fn on_accent() -> Color32 {
    on_color(accent())
}

/// The text on a filled button or chip of the colour `c`: dark or white, whichever reads better.
pub fn on_color(c: Color32) -> Color32 {
    let dark = Color32::from_rgb(20, 24, 32);
    if contrast(dark, c) > contrast(Color32::WHITE, c) { dark } else { Color32::WHITE }
}

/// The contrast ratio of two opaque colours (WCAG 2: 1 = the same, 21 = black on white).
fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let f = |x: u8| {
            let x = x as f32 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The colour `c` as text on the panels and windows: a status or severity colour that is too pale on the light theme (orange,
/// yellow) or too dark on a dark one keeps its hue and moves towards the text colour until it reads well (WCAG AA, 4.5:1).
pub fn ink(v: &egui::Visuals, c: Color32) -> Color32 {
    let to = if v.dark_mode { Color32::WHITE } else { Color32::BLACK };
    (0..=20).map(|i| c.lerp_to_gamma(to, i as f32 * 0.05)).find(|x| contrast(*x, v.panel_fill).min(contrast(*x, v.window_fill)) >= 4.5).unwrap_or(to)
}

/// The outline of the panels and windows of the current theme - set by `apply`.
/// Panels and windows use it to stand out slightly from the background.
static BORDER_RGB: AtomicU32 = AtomicU32::new(0x404754);

/// High Contrast keeps every outline at full strength (WCAG AA) - set by `apply`.
static STRONG_OUTLINES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A colour for an outline that is felt, not seen (ribbon cards and buttons); High Contrast keeps it whole.
pub fn soft(c: Color32) -> Color32 {
    if STRONG_OUTLINES.load(Ordering::Relaxed) { c } else { c.gamma_multiply(0.45) }
}

pub fn border() -> Color32 {
    let v = BORDER_RGB.load(Ordering::Relaxed);
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The text height when the user has not chosen one.
pub const DEFAULT_FONT_PX: f32 = 14.0;
/// The base text height (px); 0 = the default. Set from `update()`.
static FONT_BASE_PX: AtomicU32 = AtomicU32::new(0);

/// Annotation scale (multiplier for dimensions / tags in the 3D viewport), separate from the UI font.
static ANNOT_SCALE: AtomicU32 = AtomicU32::new(0);

pub fn set_annotation_scale(v: f32) {
    ANNOT_SCALE.store(v.to_bits(), Ordering::Relaxed);
}

pub fn annotation_font_size(base: f32) -> f32 {
    let v = f32::from_bits(ANNOT_SCALE.load(Ordering::Relaxed));
    if v.is_finite() && v > 0.0 { base * v } else { base }
}

pub fn set_font_base(px: f32) {
    FONT_BASE_PX.store(px.to_bits(), Ordering::Relaxed);
}

/// The UI preferences that must survive a restart (Clash + 4D).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClashUiPrefs {
    #[serde(default)]
    pub subtab: u8,
    #[serde(default)]
    pub filter: Option<crate::clash::ClashStatus>,
    #[serde(default)]
    pub filter_sel: u8,
    #[serde(default = "others_default")]
    pub others: crate::app::Others,
    #[serde(default = "yes")]
    pub auto_zoom: bool,
    #[serde(default)]
    pub highlight_all: bool,
    #[serde(default = "group_cell_default")]
    pub group_cell: f32,
    #[serde(default = "yes")]
    pub only_linked: bool,
    /// the column the results are sorted by (None = test order, by distance)
    #[serde(default)]
    pub sort_col: Option<u8>,
    #[serde(default = "yes")]
    pub sort_asc: bool,
    /// the camera flies smoothly to the clash (Animate transitions from Navisworks)
    #[serde(default = "yes")]
    pub animate: bool,
    /// the Item 1 / Item 2 panel with the element properties below the table
    #[serde(default = "yes")]
    pub items_panel: bool,
    /// the colour of element A / B of the current clash
    #[serde(default = "clash_col_a")]
    pub col_a: [u8; 3],
    #[serde(default = "clash_col_b")]
    pub col_b: [u8; 3],
    /// the opacity of the other elements with "Dim other" (0 = invisible, 255 = opaque)
    #[serde(default = "dim_alpha_default")]
    pub dim_alpha: u8,
    /// the colour (with its transparency) of the clearance zones, voids, placeholders, headroom and egress zones
    #[serde(default = "zone_colors_default")]
    pub zone_col: [[u8; 4]; 5],
    /// which of them are shown in their colour with the clashes
    #[serde(default = "zone_on_default")]
    pub zone_on: [bool; 5],
    /// safety margin (m) used when suggesting a clash-free position
    #[serde(default = "default_move_margin")]
    pub move_margin: f32,
}

/// the names, in the order of `ClashUiPrefs::zone_col`
pub const ZONE_NAMES: [&str; 5] = ["Clearance zones", "Voids", "Placeholders", "Headroom", "Egress"];

pub fn zone_colors_default() -> [[u8; 4]; 5] {
    let [a, b, c] = crate::coord_objects::CoordKind::ALL.map(|k| k.color());
    [a, b, c, [235, 60, 60, 90], [60, 140, 255, 110]]
}

pub fn zone_on_default() -> [bool; 5] {
    [true; 5]
}

fn default_move_margin() -> f32 {
    0.3
}

pub fn clash_col_a() -> [u8; 3] {
    [230, 45, 40]
}

pub fn clash_col_b() -> [u8; 3] {
    [40, 200, 70]
}

/// Clash colours actually used: the colour-blind safe pair (blue / orange, Okabe–Ito)
/// replaces red / green when the preference is on. Text labels are always shown too.
pub fn effective_clash_colors(s: &Settings) -> ([u8; 3], [u8; 3]) {
    if s.color_blind {
        ([0, 114, 178], [230, 159, 0])
    } else {
        (s.clash_ui.col_a, s.clash_ui.col_b)
    }
}

pub fn dim_alpha_default() -> u8 {
    28
}

fn group_cell_default() -> f32 {
    5.0
}

fn others_default() -> crate::app::Others {
    crate::app::Others::Dim
}

impl Default for ClashUiPrefs {
    fn default() -> Self {
        ClashUiPrefs {
            subtab: 0,
            filter: None,
            filter_sel: 0,
            others: crate::app::Others::Dim,
            auto_zoom: true,
            highlight_all: false,
            group_cell: 5.0,
            only_linked: true,
            sort_col: None,
            sort_asc: true,
            animate: true,
            items_panel: true,
            col_a: clash_col_a(),
            col_b: clash_col_b(),
            dim_alpha: dim_alpha_default(),
            zone_col: zone_colors_default(),
            zone_on: zone_on_default(),
            move_margin: default_move_margin(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub theme: Theme,
    /// follow the operating system light / dark setting (overrides `theme` when on)
    #[serde(default)]
    pub theme_auto: bool,
    /// the interface density (Compact / Comfortable)
    #[serde(default)]
    pub density: Density,
    /// how many times each command was run from the palette (for the RECENT group ordering)
    #[serde(default)]
    pub cmd_freq: std::collections::BTreeMap<String, u32>,
    /// user tab name -> IFC PropertySet name (when exporting custom user tabs to IFC)
    #[serde(default)]
    pub user_tab_map: Vec<UserTabMapRule>,
    /// write a .bimc cache next to every IFC that is opened
    pub auto_cache: bool,
    /// open the .bimc cache instead of the IFC when the cache is up to date
    pub use_cache: bool,
    /// do not write any local trace (recent files list, etc.) when opening files;
    /// .bimc caches next to the source are still kept
    #[serde(default)]
    pub private_mode: bool,
    /// when the application closes, clear the recently opened files list
    #[serde(default)]
    pub clear_recent_on_exit: bool,
    /// recently opened projects / models
    #[serde(default)]
    pub recent: Vec<String>,
    /// files opened / saved whose picture for the start page is still to be taken (not written)
    #[serde(skip)]
    pub thumb_due: Vec<String>,
    /// optional external converter (Navisworks, for NWD / NWC / RVT)
    #[serde(default)]
    pub tools: crate::formats::Tools,
    /// panel arrangement (docked / floating windows)
    #[serde(default)]
    pub layout: crate::layout::UiLayout,
    /// walk speed in metres per second
    #[serde(default = "default_walk")]
    pub walk_speed: f32,
    #[serde(default)]
    pub gravity: bool,
    #[serde(default)]
    pub collision: bool,
    #[serde(default = "default_eye")]
    pub eye_height: f32,
    /// the grouping of the selection tree (e.g. Level > IFC Type, or System > Level > Type Name)
    #[serde(default = "crate::app::default_tree_levels")]
    pub tree_levels: Vec<crate::app::TreeLevel>,
    /// collapsed ribbon: only the tab row (more room for the model)
    #[serde(default)]
    pub ribbon_min: bool,
    /// the ribbon height: Full (icons + labels), Compact (icons only), Mini (tabs only)
    #[serde(default)]
    pub ribbon_mode: RibbonMode,
    /// selection synchronised with Revit / Navisworks (Live Link)
    #[serde(default)]
    pub sync_selection: bool,
    /// zoom to the selection coming from Revit / Navisworks
    #[serde(default = "yes")]
    pub sync_follow: bool,
    /// the model display style
    #[serde(default)]
    pub visual_style: crate::render::VisualStyle,
    /// the floating navigation bar in the 3D view
    #[serde(default = "yes")]
    pub nav_bar: bool,
    /// lengths (measurements, distances, coordinates) shown in millimetres instead of metres
    #[serde(default)]
    pub units_mm: bool,
    /// OSNAP: snap radius in pixels (6..24)
    #[serde(default = "default_snap_radius")]
    pub snap_radius: f32,
    /// OSNAP: active types (bit 1=Vertex, 2=Midpoint, 4=Edge, 8=Surface)
    #[serde(default = "default_snap_types")]
    pub snap_types: u8,
    /// unit system: "m" | "mm" | "in" | "ft" (complements units_mm; the old project stays valid)
    #[serde(default)]
    pub unit_system: String,
    /// number of decimals when displaying distances (0..6)
    #[serde(default = "default_precision")]
    pub unit_precision: u8,
    /// customizable keybindings: "open" -> "Ctrl+O" etc. (only the overrides of the defaults)
    #[serde(default)]
    pub keybinds: std::collections::BTreeMap<String, String>,
    /// interface in Romanian (otherwise English)
    #[serde(default)]
    pub romanian: bool,
    /// the size of the whole interface: 1.0 = 100% (Settings > Interface size / DPI)
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// the interface font: „Inter” (used by default) or „Default” (egui's own)
    #[serde(default = "default_font_family")]
    pub font_family: String,
    /// the base text height in px (0 = 14 px, the default)
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    /// the direction of the section exported to DWG / DXF (Current = the active cut plane)
    #[serde(default)]
    pub cad_view: crate::app::CadView,
    /// the position of the cut plane between 0 (minimum side) and 1 (maximum side) of the model
    #[serde(default = "default_cad_view_pos")]
    pub cad_view_pos: f32,
    /// the BCF version on export: 2 or 3
    #[serde(default = "default_bcf_version")]
    pub bcf_version: u8,
    /// the height of the cut plane measured from the bottom of the section box
    #[serde(default = "default_cut_offset")]
    pub section_cut_offset: f32,
    /// snaps the cut plane to the nearest grid line / level
    #[serde(default = "yes")]
    pub snap_cut_to_grid: bool,
    /// the folder with .rhai scripts (empty = %APPDATA%\ManageBIM\Scripts)
    #[serde(default)]
    pub scripts_dir: String,
    /// the parameter values for the scripts in the graphic catalogue
    #[serde(default)]
    pub script_params: std::collections::BTreeMap<String, String>,
    /// shows in 3D the cut plane chosen for export (OFF by default)
    #[serde(default)]
    pub show_cad_plane: bool,
    /// shows the section box wireframe and the face arrows (without affecting the cut)
    #[serde(default = "yes")]
    pub show_section_box: bool,
    /// the edges behind the plane (up to the opposite wall of the box), dotted
    #[serde(default = "yes")]
    pub show_section_behind: bool,
    /// the label of the virtual „no folder” folder in Viewpoints
    #[serde(default = "default_vp_root")]
    pub vp_root_label: String,
    /// the unit of the XML for Navisworks: "auto" (from the Navisworks model) or m / cm / mm / ft / in
    #[serde(default = "auto")]
    pub navis_units: String,
    /// persistent UI preferences (Clash Detective / 4D)
    #[serde(default)]
    pub clash_ui: ClashUiPrefs,
    /// the highlight colour of the selected elements in 3D
    #[serde(default = "default_sel_rgb")]
    pub sel_rgb: [u8; 3],
    /// how strongly the selection colour covers the element colour (0.2..1.0)
    #[serde(default = "default_sel_mix")]
    pub sel_mix: f32,
    /// the last commands run from the palette (newest first)
    #[serde(default)]
    pub recent_cmds: Vec<String>,
    /// ribbon icons coloured by category (otherwise monochrome)
    #[serde(default = "yes")]
    pub color_icons: bool,
    /// the 3D view background: "theme" (the theme's), "white", "grey", "black", "sky"
    #[serde(default = "default_vp_bg")]
    pub vp_bg: String,
    /// Render (path trace): removes the noise with Intel Open Image Denoise at the end
    #[serde(default = "yes")]
    pub render_denoise: bool,
    /// path tracing on the graphics card (much faster); off = on the processor
    #[serde(default = "yes")]
    pub pt_gpu: bool,
    /// software OpenGL (Mesa llvmpipe) instead of the graphics card - for PCs without OpenGL 3.3; applies at start
    #[serde(default)]
    pub software_gl: bool,
    /// interactive Ray Trace view: samples per pixel before it stops refining (and denoises)
    #[serde(default = "default_rt_samples")]
    pub rt_samples: u32,
    /// how many times the sun and lamp light bounce between surfaces in renders and the Ray Trace view (1 - 4)
    #[serde(default = "default_light_bounces")]
    pub light_bounces: u32,
    /// the resolution of the PBR textures on the GPU: 0 = 512, 1 = 1024, 2 = 2048, 3 = 4096, 4 = 8192
    #[serde(default)]
    pub tex_res: u32,
    /// GPU texture budget in MB: 0 = automatic (the per-resolution defaults), otherwise the
    /// number of texture-array layers is computed from this budget (see materials::max_textures)
    #[serde(default)]
    pub tex_budget_mb: u32,
    /// disables the adaptive LOD in the viewport (draws all elements, also while moving)
    #[serde(default)]
    pub no_lod: bool,
    /// Model View Definition used for the IFC export
    #[serde(default)]
    pub ifc_mvd: crate::ifc_mvd::Mvd,
    /// source category -> IFC class mapping on export
    #[serde(default = "crate::ifc_map::default_rules")]
    pub ifc_map: Vec<crate::ifc_map::MapRule>,
    /// local classification catalogue (bSDD / Uniclass / OmniClass)
    #[serde(default = "crate::classification::builtin")]
    pub classifications: crate::classification::Catalog,
    /// checks at startup whether a new version exists on GitHub (only reads the public page)
    #[serde(default = "crate::app::yes_default")]
    pub check_updates: bool,
    /// the local MCP server (AI assistants: Claude, OpenCode, Ollama through an MCP client); off by default
    #[serde(default)]
    pub mcp: crate::mcp::McpSettings,
    /// true on first run: shows welcome dialog with key shortcuts
    #[serde(default = "yes")]
    pub first_run: bool,
    /// an issue whose elements changed between two versions of the model (Refresh, Send again from Revit / Navisworks)
    /// is set to Resolved, with a comment saying what changed
    #[serde(default = "yes")]
    pub issues_auto_resolve: bool,
    /// the work mode of the rail on the left (which ribbon tabs are shown)
    #[serde(default)]
    pub work_mode: crate::layout::WorkMode,
    /// the panel arrangement of every work mode, kept when the user goes to another one
    #[serde(default)]
    pub mode_layouts: [Option<crate::layout::UiLayout>; 5],
    /// saved workspace presets (panel layouts), up to 4
    #[serde(default = "default_workspaces")]
    pub workspaces: [Option<crate::layout::UiLayout>; 4],
    /// colour-blind safe clash palette (blue / orange instead of red / green)
    #[serde(default)]
    pub color_blind: bool,
    /// annotation text scale in the 3D viewport (dimensions, tags, labels), independent of UI font
    #[serde(default = "default_annotation_scale")]
    pub annotation_scale: f32,
    /// Point clouds in the 2D section: the thickness of the slab around the cut plane (cm), the contour lines and the
    /// dots, how far from a line a point can be (cm), and the points a 1 cm cell needs (noise filter)
    #[serde(default = "default_cloud_slab")]
    pub cloud_slab_cm: f32,
    #[serde(default = "default_true_fn")]
    pub cloud_lines: bool,
    #[serde(default)]
    pub cloud_dots: bool,
    #[serde(default = "default_cloud_tol")]
    pub cloud_tol_cm: f32,
    #[serde(default = "default_cloud_noise")]
    pub cloud_noise: u32,
    /// show a visible focus ring for keyboard navigation (WCAG AA)
    #[serde(default = "yes")]
    pub focus_ring: bool,
    /// reduce or disable animations (reduced motion preference)
    #[serde(default)]
    pub reduced_motion: bool,
    /// enable selectable labels for screen readers
    #[serde(default)]
    pub screen_reader: bool,
    /// the Dashboard report templates (sections, order, title, logo) and the one used for export
    #[serde(default = "default_report_templates")]
    pub report_templates: Vec<crate::report_template::ReportTemplate>,
    #[serde(default)]
    pub report_template: usize,
}

fn default_report_templates() -> Vec<crate::report_template::ReportTemplate> {
    vec![crate::report_template::ReportTemplate::default()]
}

fn default_cloud_slab() -> f32 {
    10.0
}
fn default_true_fn() -> bool {
    true
}
fn default_cloud_tol() -> f32 {
    3.0
}
fn default_cloud_noise() -> u32 {
    2
}

fn default_annotation_scale() -> f32 {
    1.0
}

fn default_workspaces() -> [Option<crate::layout::UiLayout>; 4] {
    [None, None, None, None]
}

fn default_vp_bg() -> String {
    "theme".into()
}

pub fn default_sel_rgb() -> [u8; 3] {
    [60, 140, 255]
}

pub fn default_sel_mix() -> f32 {
    0.7
}

fn auto() -> String {
    "auto".into()
}

fn default_light_bounces() -> u32 {
    crate::pathtrace::DEFAULT_BOUNCES
}

fn default_rt_samples() -> u32 {
    256
}

fn yes() -> bool {
    true
}

fn default_precision() -> u8 {
    3
}

fn default_snap_radius() -> f32 {
    12.0
}

fn default_snap_types() -> u8 {
    0b1111 // Vertex | Midpoint | Edge | Surface
}

fn default_ui_scale() -> f32 {
    1.0
}

fn default_font_family() -> String {
    "Inter".into()
}

fn default_font_size() -> f32 {
    0.0
}

fn default_vp_root() -> String {
    "No folder".into()
}

fn default_cad_view_pos() -> f32 {
    // 0 = the plane EXACTLY on the chosen box face (the box is made of planes)
    0.0
}

fn default_cut_offset() -> f32 {
    1.2
}

fn default_bcf_version() -> u8 {
    2
}

fn default_eye() -> f32 {
    1.7
}

/// a person's walking speed (m/s); the old default of 3.0 was too fast indoors
fn default_walk() -> f32 {
    1.4
}

impl Default for Settings {
    fn default() -> Self {
        Settings { theme: Theme::Dark, theme_auto: false, density: Density::Compact, cmd_freq: std::collections::BTreeMap::new(), user_tab_map: Vec::new(), auto_cache: true, use_cache: true, private_mode: false, clear_recent_on_exit: false, recent: Vec::new(), thumb_due: Vec::new(), tools: Default::default(), layout: Default::default(), walk_speed: default_walk(), gravity: false, collision: false, eye_height: 1.7, tree_levels: crate::app::default_tree_levels(), ribbon_min: false, ribbon_mode: RibbonMode::Full, sync_selection: false, sync_follow: true, visual_style: crate::render::VisualStyle::Realistic, nav_bar: true, units_mm: false, navis_units: auto(), romanian: false, ui_scale: default_ui_scale(), font_family: default_font_family(), font_size: default_font_size(), cad_view: crate::app::CadView::Current, cad_view_pos: default_cad_view_pos(), bcf_version: default_bcf_version(), section_cut_offset: default_cut_offset(), snap_cut_to_grid: true, scripts_dir: String::new(), script_params: std::collections::BTreeMap::new(), show_cad_plane: false, show_section_box: true, show_section_behind: true, snap_radius: default_snap_radius(), snap_types: default_snap_types(), unit_system: "m".into(), unit_precision: default_precision(), keybinds: std::collections::BTreeMap::new(), vp_root_label: default_vp_root(), clash_ui: ClashUiPrefs::default(), sel_rgb: default_sel_rgb(), sel_mix: default_sel_mix(), recent_cmds: Vec::new(), color_icons: true, vp_bg: default_vp_bg(), render_denoise: true, pt_gpu: true, software_gl: false, rt_samples: default_rt_samples(), light_bounces: default_light_bounces(), tex_res: 0, tex_budget_mb: 0, no_lod: false, ifc_mvd: crate::ifc_mvd::Mvd::Reference, ifc_map: crate::ifc_map::default_rules(), classifications: crate::classification::builtin(), check_updates: true, mcp: Default::default(), first_run: true, issues_auto_resolve: true, workspaces: default_workspaces(), work_mode: Default::default(), mode_layouts: Default::default(), color_blind: false, annotation_scale: 1.0, cloud_slab_cm: default_cloud_slab(), cloud_lines: true, cloud_dots: false, cloud_tol_cm: default_cloud_tol(), cloud_noise: default_cloud_noise(), focus_ring: true, reduced_motion: false, screen_reader: false, report_templates: default_report_templates(), report_template: 0 }
    }
}

fn settings_path() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    let new = base.join("ManageBIM").join("settings.json");
    // migration from the old versions (BimRust)
    let old = base.join("BimRust").join("settings.json");
    if !new.exists() && old.exists() {
        let _ = std::fs::create_dir_all(base.join("ManageBIM"));
        let _ = std::fs::copy(&old, &new);
    }
    Some(new)
}

impl Settings {
    /// The panels of the mode left behind are kept, so each mode comes back as the user left it.
    pub fn switch_mode(&mut self, mode: crate::layout::WorkMode) {
        let next = self.mode_layouts[mode as usize].take().unwrap_or_else(|| mode.layout());
        self.mode_layouts[self.work_mode as usize] = Some(std::mem::replace(&mut self.layout, next));
        self.layout.fixup();
        self.work_mode = mode;
    }

    /// Exports the current settings to a .mbprofile file (shareable with colleagues).
    pub fn export_profile(&self, path: &std::path::Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    /// Imports the settings from a .mbprofile. `recent` and `tools` (local paths) are not taken over.
    pub fn import_profile(path: &std::path::Path) -> Result<Settings, String> {
        let s = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut p: Settings = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        p.recent.clear();
        p.tools = Default::default();
        Ok(p)
    }

    pub fn load() -> Settings {
        // the settings; if the file is corrupt (crash during writing), the .bak copy from the previous save
        // a byte-order mark (some editors and PowerShell add one) must not make the settings unreadable
        let read = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Settings>(s.trim_start_matches('\u{feff}')).ok());
        let mut s: Settings = settings_path()
            .and_then(|p| read(p.clone()).or_else(|| read(crate::formats::backup_path(&p))))
            .unwrap_or_default();
        // 27.11: the plane highlight is always OFF at startup;
        // the user turns it on only when they need the drag handle.
        s.show_cad_plane = false;
        // migration units_mm -> unit_system (old projects stay valid)
        if s.unit_system.is_empty() {
            s.unit_system = if s.units_mm { "mm".into() } else { "m".into() };
        }
        crate::app::set_unit(crate::app::Unit::from_code(s.unit_system.as_str()));
        crate::app::set_precision(s.unit_precision);
        // the old default (3 m/s) -> normal walking speed; a value chosen by the user stays
        if s.walk_speed == 3.0 {
            s.walk_speed = default_walk();
        }
        // the interface size: only reasonable values, otherwise we fall back to 100%
        if !s.ui_scale.is_finite() || !(0.75..=2.0).contains(&s.ui_scale) {
            s.ui_scale = default_ui_scale();
        }
        // there is always at least one report template, and the chosen one exists
        if s.report_templates.is_empty() {
            s.report_templates = default_report_templates();
        }
        s.report_template = s.report_template.min(s.report_templates.len() - 1);
        if !s.sel_mix.is_finite() || !(0.2..=1.0).contains(&s.sel_mix) {
            s.sel_mix = default_sel_mix();
        }
        s.recent_cmds.truncate(8);
        // the old defaults of the plane position (0.5 / 0.25 = inside the
        // box) are migrated to 0 = the plane right on the chosen face
        if (s.cad_view_pos - 0.5).abs() < 1e-6 || (s.cad_view_pos - 0.25).abs() < 1e-6 {
            s.cad_view_pos = 0.0;
        }
        if !s.cad_view_pos.is_finite() || !(0.0..=1.0).contains(&s.cad_view_pos) {
            s.cad_view_pos = default_cad_view_pos();
        }
        if !s.font_size.is_finite() || !(0.0..=32.0).contains(&s.font_size) {
            s.font_size = default_font_size();
        }
        if s.font_family.trim().is_empty() {
            s.font_family = default_font_family();
        }
        if s.bcf_version != 2 && s.bcf_version != 3 {
            s.bcf_version = default_bcf_version();
        }
        if s.tex_res >= crate::materials::TEX_TIERS.len() as u32 {
            s.tex_res = 0;
        }
        crate::materials::set_tex_tier(s.tex_res);
        // normalise the texture budget (an old / hand-edited value becomes the closest offered one)
        s.tex_budget_mb = crate::materials::set_texture_budget_mb(s.tex_budget_mb);
        // the "Auto" theme follows the operating system light / dark setting
        if s.theme_auto {
            s.theme = if os_dark() { Theme::Dark } else { Theme::Light };
        }
        set_density(s.density);
        s.remember();
        s
    }
    pub fn add_recent(&mut self, path: &str) {
        if self.private_mode {
            return; // private mode: do not leave a local trace of opened files
        }
        let k = recent_key(path);
        self.recent.retain(|p| recent_key(p) != k);
        self.thumb_due.retain(|p| recent_key(p) != k);
        self.thumb_due.push(path.to_string());
        self.recent.insert(0, path.to_string());
        self.recent.truncate(12);
        self.save();
    }

    pub fn save(&self) {
        if let Some(p) = settings_path() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let Ok(mine) = serde_json::to_value(self) else { return };
            // only what this window changed is written: another window may have saved other settings meanwhile
            let mut out = mine.clone();
            let disk = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')).ok());
            let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
            if let (Some((sp, base)), Some(disk), Some(o)) = (seen.as_ref(), disk, out.as_object_mut()) {
                if *sp == p {
                    for (k, v) in o.iter_mut() {
                        if base.get(k) == Some(v) {
                            if let Some(d) = disk.get(k) {
                                *v = d.clone();
                            }
                        }
                    }
                }
            }
            if let Ok(s) = serde_json::to_string_pretty(&out) {
                if crate::formats::write_atomic(&p, s.as_bytes(), true).is_ok() {
                    *seen = Some((p, mine));
                }
            }
        }
    }

    /// The settings as this window knows them: at the next save, what differs from these was changed here.
    fn remember(&self) {
        if let (Some(p), Ok(v)) = (settings_path(), serde_json::to_value(self)) {
            *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((p, v));
        }
    }
}

static SEEN: std::sync::Mutex<Option<(std::path::PathBuf, serde_json::Value)>> = std::sync::Mutex::new(None);

/// Colours used by custom-painted parts of the UI (viewport, Gantt, overlays).
#[derive(Clone, Copy)]
pub struct Palette {
    pub accent: Color32,
    pub vp_top: Color32,
    pub vp_bottom: Color32,
    pub overlay_text: Color32,
    pub overlay_weak: Color32,
    pub overlay_btn: Color32,
    pub elem_a: Color32,
    pub elem_b: Color32,
    pub gantt_bg: Color32,
    pub gantt_grid: Color32,
    pub gantt_text: Color32,
    pub label_bg: Color32,
    /// the visible outline of panels and windows (makes them stand out slightly)
    pub border: Color32,
}

pub fn palette(t: Theme) -> Palette {
    match t {
        Theme::Dark => Palette {
            accent: Color32::from_rgb(82, 146, 255),
            vp_top: Color32::from_rgb(34, 40, 52),
            vp_bottom: Color32::from_rgb(96, 108, 126),
            overlay_text: Color32::from_rgb(235, 238, 245),
            overlay_weak: Color32::from_white_alpha(140),
            overlay_btn: Color32::from_rgba_unmultiplied(20, 24, 31, 190),
            elem_a: Color32::from_rgb(245, 112, 100),
            elem_b: Color32::from_rgb(110, 214, 125),
            gantt_bg: Color32::from_rgb(24, 27, 33),
            gantt_grid: Color32::from_rgb(50, 55, 64),
            gantt_text: Color32::from_rgb(220, 224, 232),
            label_bg: Color32::from_rgba_unmultiplied(15, 18, 24, 215),
            border: Color32::from_rgb(64, 71, 84),
        },
        Theme::Light => Palette {
            accent: Color32::from_rgb(37, 99, 235),
            vp_top: Color32::from_rgb(170, 189, 212),
            vp_bottom: Color32::from_rgb(240, 243, 247),
            overlay_text: Color32::from_rgb(28, 34, 46),
            overlay_weak: Color32::from_rgba_unmultiplied(28, 34, 46, 150),
            overlay_btn: Color32::from_rgba_unmultiplied(255, 255, 255, 215),
            elem_a: Color32::from_rgb(196, 45, 35),
            elem_b: Color32::from_rgb(25, 135, 55),
            gantt_bg: Color32::from_rgb(250, 251, 253),
            gantt_grid: Color32::from_rgb(221, 226, 234),
            gantt_text: Color32::from_rgb(40, 46, 58),
            label_bg: Color32::from_rgba_unmultiplied(20, 26, 36, 220),
            border: Color32::from_rgb(201, 209, 221),
        },
        // Nord: a slightly darker variant (deepened Polar Night), Snow Storm (text), Frost (accent)
        Theme::Nord => Palette {
            accent: Color32::from_rgb(136, 192, 208),
            vp_top: Color32::from_rgb(36, 41, 52),
            vp_bottom: Color32::from_rgb(80, 90, 108),
            overlay_text: Color32::from_rgb(236, 239, 244),
            overlay_weak: Color32::from_rgba_unmultiplied(216, 222, 233, 150),
            overlay_btn: Color32::from_rgba_unmultiplied(36, 41, 52, 215),
            elem_a: Color32::from_rgb(191, 97, 106),
            elem_b: Color32::from_rgb(163, 190, 140),
            gantt_bg: Color32::from_rgb(36, 41, 52),
            gantt_grid: Color32::from_rgb(57, 65, 82),
            gantt_text: Color32::from_rgb(229, 233, 240),
            label_bg: Color32::from_rgba_unmultiplied(36, 41, 52, 225),
            border: Color32::from_rgb(68, 77, 96),
        },
        // Tokyo Night: bg #1a1b26, fg #c0caf5, blue #7aa2f7, red #f7768e, green #9ece6a
        Theme::TokyoNight => Palette {
            accent: Color32::from_rgb(122, 162, 247),
            vp_top: Color32::from_rgb(26, 27, 38),
            vp_bottom: Color32::from_rgb(65, 72, 104),
            overlay_text: Color32::from_rgb(192, 202, 245),
            overlay_weak: Color32::from_rgba_unmultiplied(169, 177, 214, 150),
            overlay_btn: Color32::from_rgba_unmultiplied(22, 22, 30, 215),
            elem_a: Color32::from_rgb(247, 118, 142),
            elem_b: Color32::from_rgb(158, 206, 106),
            gantt_bg: Color32::from_rgb(26, 27, 38),
            gantt_grid: Color32::from_rgb(41, 46, 66),
            gantt_text: Color32::from_rgb(192, 202, 245),
            label_bg: Color32::from_rgba_unmultiplied(22, 22, 30, 225),
            border: Color32::from_rgb(54, 60, 86),
        },
        // Studio: almost black, electric blue
        Theme::Studio => Palette {
            accent: Color32::from_rgb(59, 130, 246),
            vp_top: Color32::from_rgb(28, 34, 46),
            vp_bottom: Color32::from_rgb(15, 19, 26),
            overlay_text: Color32::from_rgb(226, 230, 239),
            overlay_weak: Color32::from_rgba_unmultiplied(138, 147, 165, 150),
            overlay_btn: Color32::from_rgba_unmultiplied(34, 40, 49, 235),
            elem_a: Color32::from_rgb(255, 99, 99),
            elem_b: Color32::from_rgb(80, 210, 140),
            gantt_bg: Color32::from_rgb(26, 30, 36),
            gantt_grid: Color32::from_rgb(52, 58, 69),
            gantt_text: Color32::from_rgb(226, 230, 239),
            label_bg: Color32::from_rgba_unmultiplied(17, 19, 23, 230),
            border: Color32::from_rgb(48, 54, 65),
        },
        // High Contrast: pure black / white, yellow accent (WCAG AA on black), cyan selection
        Theme::HighContrast => Palette {
            accent: Color32::from_rgb(255, 214, 0),
            vp_top: Color32::from_rgb(0, 0, 0),
            vp_bottom: Color32::from_rgb(20, 20, 20),
            overlay_text: Color32::WHITE,
            overlay_weak: Color32::from_white_alpha(210),
            overlay_btn: Color32::from_rgba_unmultiplied(0, 0, 0, 240),
            elem_a: Color32::from_rgb(255, 85, 85),
            elem_b: Color32::from_rgb(85, 255, 170),
            gantt_bg: Color32::BLACK,
            gantt_grid: Color32::from_rgb(90, 90, 90),
            gantt_text: Color32::WHITE,
            label_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 240),
            border: Color32::from_rgb(180, 180, 180),
        },
    }
}

fn widget(v: &mut egui::style::WidgetVisuals, bg: Color32, stroke: Color32, fg: Color32, r: f32) {
    // the rounding comes from the parameter (previously it was fixed at 3.5)
    v.bg_fill = bg;
    v.weak_bg_fill = bg;
    v.bg_stroke = Stroke::new(1.0_f32, stroke);
    v.fg_stroke = Stroke::new(1.0_f32, fg);
    v.corner_radius = CornerRadius::from(r);
}

pub fn apply(ctx: &egui::Context, t: Theme) {
    let p = palette(t);
    ACCENT_RGB.store(((p.accent.r() as u32) << 16) | ((p.accent.g() as u32) << 8) | p.accent.b() as u32, Ordering::Relaxed);
    BORDER_RGB.store(((p.border.r() as u32) << 16) | ((p.border.g() as u32) << 8) | p.border.b() as u32, Ordering::Relaxed);
    STRONG_OUTLINES.store(t == Theme::HighContrast, Ordering::Relaxed);
    let warn = match t {
        Theme::Light => Color32::from_rgb(176, 104, 0),
        Theme::HighContrast => Color32::from_rgb(255, 214, 0),
        _ => Color32::from_rgb(240, 170, 60),
    };
    let mut style = (*ctx.global_style()).clone();
    let mut v = if t.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    match t {
        Theme::Nord => {
            v.panel_fill = Color32::from_rgb(37, 42, 53);
            v.window_fill = Color32::from_rgb(49, 55, 70);
            v.extreme_bg_color = Color32::from_rgb(31, 35, 44);
            v.faint_bg_color = Color32::from_rgb(43, 49, 62);
            v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(63, 72, 90));
            let text = Color32::from_rgb(216, 222, 233);
            widget(&mut v.widgets.noninteractive, Color32::from_rgb(49, 55, 70), Color32::from_rgb(58, 66, 82), Color32::from_rgb(198, 205, 218), 6.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(58, 66, 82), Color32::from_rgb(58, 66, 82), text, 6.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(66, 75, 94), Color32::from_rgb(129, 161, 193), Color32::from_rgb(236, 239, 244), 6.0);
            widget(&mut v.widgets.active, Color32::from_rgb(84, 116, 155), p.accent, Color32::from_rgb(236, 239, 244), 6.0);
            widget(&mut v.widgets.open, Color32::from_rgb(58, 66, 82), Color32::from_rgb(63, 72, 90), text, 6.0);
            v.selection.bg_fill = Color32::from_rgb(84, 116, 155);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(236, 239, 244));
            v.hyperlink_color = p.accent;
            v.warn_fg_color = Color32::from_rgb(235, 203, 139);
            v.error_fg_color = Color32::from_rgb(191, 97, 106);
            v.window_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(90) };
            v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(80) };
        }
        Theme::HighContrast => {
            v.panel_fill = Color32::BLACK;
            v.window_fill = Color32::BLACK;
            v.extreme_bg_color = Color32::BLACK;
            v.faint_bg_color = Color32::from_rgb(20, 20, 20);
            v.window_stroke = Stroke::new(2.0_f32, Color32::WHITE);
            widget(&mut v.widgets.noninteractive, Color32::BLACK, Color32::WHITE, Color32::WHITE, 2.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(20, 20, 20), Color32::WHITE, Color32::WHITE, 2.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(50, 50, 50), p.accent, Color32::WHITE, 2.0);
            // egui draws every strong text in the colour of the active widget: black here was black on black
            widget(&mut v.widgets.active, Color32::from_rgb(80, 68, 0), p.accent, Color32::WHITE, 2.0);
            widget(&mut v.widgets.open, Color32::from_rgb(30, 30, 30), Color32::WHITE, Color32::WHITE, 2.0);
            v.selection.bg_fill = Color32::from_rgb(0, 150, 255);
            v.selection.stroke = Stroke::new(2.0_f32, Color32::WHITE);
            v.hyperlink_color = Color32::from_rgb(0, 200, 255);
            v.warn_fg_color = Color32::from_rgb(255, 214, 0);
            v.error_fg_color = Color32::from_rgb(255, 85, 85);
            v.window_shadow = Shadow::NONE;
            v.popup_shadow = Shadow::NONE;
        }
        Theme::Studio => {
            v.panel_fill = Color32::from_rgb(17, 19, 24);
            v.window_fill = Color32::from_rgb(22, 25, 31);
            v.extreme_bg_color = Color32::from_rgb(11, 12, 15);
            v.faint_bg_color = Color32::from_rgb(21, 24, 30);
            v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(38, 42, 51));
            let text = Color32::from_rgb(214, 219, 228);
            widget(&mut v.widgets.noninteractive, Color32::from_rgb(22, 25, 31), Color32::from_rgb(34, 38, 46), Color32::from_rgb(170, 177, 190), 6.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(30, 34, 42), Color32::from_rgb(30, 34, 42), text, 6.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(40, 45, 56), Color32::from_rgb(70, 110, 200), Color32::WHITE, 6.0);
            widget(&mut v.widgets.active, Color32::from_rgb(40, 90, 220), p.accent, Color32::WHITE, 6.0);
            widget(&mut v.widgets.open, Color32::from_rgb(30, 34, 42), Color32::from_rgb(50, 56, 68), text, 6.0);
            v.selection.bg_fill = Color32::from_rgb(40, 96, 230);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
            v.hyperlink_color = Color32::from_rgb(110, 160, 255);
            v.warn_fg_color = Color32::from_rgb(240, 180, 80);
            v.error_fg_color = Color32::from_rgb(255, 99, 99);
            v.window_shadow = Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(150) };
            v.popup_shadow = Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(130) };
        }
        Theme::TokyoNight => {
            v.panel_fill = Color32::from_rgb(26, 27, 38);
            v.window_fill = Color32::from_rgb(31, 35, 53);
            v.extreme_bg_color = Color32::from_rgb(22, 22, 30);
            v.faint_bg_color = Color32::from_rgb(30, 32, 46);
            v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(41, 46, 66));
            let text = Color32::from_rgb(192, 202, 245);
            widget(&mut v.widgets.noninteractive, Color32::from_rgb(31, 35, 53), Color32::from_rgb(41, 46, 66), Color32::from_rgb(169, 177, 214), 6.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(41, 46, 66), Color32::from_rgb(41, 46, 66), text, 6.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(52, 59, 88), Color32::from_rgb(122, 162, 247), Color32::from_rgb(220, 226, 255), 6.0);
            widget(&mut v.widgets.active, Color32::from_rgb(61, 89, 161), p.accent, Color32::WHITE, 6.0);
            widget(&mut v.widgets.open, Color32::from_rgb(41, 46, 66), Color32::from_rgb(65, 72, 104), text, 6.0);
            v.selection.bg_fill = Color32::from_rgb(61, 89, 161);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(192, 202, 245));
            v.hyperlink_color = Color32::from_rgb(125, 207, 255);
            v.warn_fg_color = Color32::from_rgb(224, 175, 104);
            v.error_fg_color = Color32::from_rgb(247, 118, 142);
            v.window_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(120) };
            v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(110) };
        }
        Theme::Dark => {
            v.panel_fill = Color32::from_rgb(20, 23, 29);
            v.window_fill = Color32::from_rgb(34, 39, 48);
            v.extreme_bg_color = Color32::from_rgb(20, 23, 29);
            v.faint_bg_color = Color32::from_rgb(35, 39, 47);
            v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(55, 61, 72));
            let text = Color32::from_rgb(214, 219, 228);
            widget(&mut v.widgets.noninteractive, Color32::from_rgb(37, 41, 49), Color32::from_rgb(50, 55, 65), Color32::from_rgb(190, 196, 206), 6.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(47, 52, 62), Color32::from_rgb(47, 52, 62), text, 6.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(60, 67, 80), Color32::from_rgb(90, 110, 145), Color32::WHITE, 6.0);
            widget(&mut v.widgets.active, Color32::from_rgb(70, 80, 98), p.accent, Color32::WHITE, 6.0);
            widget(&mut v.widgets.open, Color32::from_rgb(52, 58, 70), Color32::from_rgb(70, 78, 92), text, 6.0);
            v.selection.bg_fill = Color32::from_rgb(43, 96, 196);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(225, 235, 255));
            v.hyperlink_color = p.accent;
            v.window_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(110) };
            v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(100) };
        }
        Theme::Light => {
            v.panel_fill = Color32::from_rgb(229, 234, 241);
            v.window_fill = Color32::from_rgb(255, 255, 255);
            v.extreme_bg_color = Color32::from_rgb(240, 243, 248);
            v.faint_bg_color = Color32::from_rgb(239, 242, 247);
            v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(214, 220, 229));
            let text = Color32::from_rgb(36, 42, 54);
            widget(&mut v.widgets.noninteractive, Color32::from_rgb(246, 248, 251), Color32::from_rgb(222, 227, 235), Color32::from_rgb(70, 78, 92), 6.0);
            widget(&mut v.widgets.inactive, Color32::from_rgb(232, 236, 242), Color32::from_rgb(214, 220, 229), text, 6.0);
            widget(&mut v.widgets.hovered, Color32::from_rgb(220, 229, 243), Color32::from_rgb(140, 170, 225), Color32::from_rgb(15, 20, 30), 6.0);
            widget(&mut v.widgets.active, Color32::from_rgb(204, 218, 241), p.accent, Color32::from_rgb(10, 15, 25), 6.0);
            widget(&mut v.widgets.open, Color32::from_rgb(226, 232, 241), Color32::from_rgb(200, 208, 220), text, 6.0);
            v.selection.bg_fill = Color32::from_rgb(198, 220, 255);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(20, 70, 170));
            v.hyperlink_color = p.accent;
            v.window_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(35) };
            v.popup_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: Color32::from_black_alpha(30) };
        }
    }
    // the status colours are used as text, so they must read well on this theme's surfaces
    for (s, c) in STATUS_RGB.iter().zip([p.elem_b, warn, p.elem_a]) {
        let c = ink(&v, c);
        s.store(((c.r() as u32) << 16) | ((c.g() as u32) << 8) | c.b() as u32, Ordering::Relaxed);
    }
    // ---- "borderless" look (redesign): depth comes from surfaces, not from outlines.
    // All themes inherit the same rules; each keeps its own colours.
    // High Contrast keeps its strong outlines (WCAG AA), so it skips this softening pass.
    if t != Theme::HighContrast {
        let dark = v.dark_mode;
        // `panel_fill` is the canvas of the window; the panels are cards of `window_fill` on it, so the tones of the
        // widgets start from the card: a few units lighter (darker in the Light theme)
        let tone = |c: Color32, d: i16| {
            let f = |x: u8| (x as i16 + if dark { d } else { -d }).clamp(0, 255) as u8;
            Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
        };
        let pf = v.window_fill;
        // hover without an outline: only the background lights up (a touch stronger - clearer feedback)
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.hovered.weak_bg_fill = tone(pf, 18);
        v.widgets.hovered.bg_fill = tone(pf, 22);
        for w in [&mut v.widgets.inactive, &mut v.widgets.active, &mut v.widgets.open] {
            w.bg_stroke = Stroke::NONE;
        }
        // separators remain only as a barely visible tint
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, tone(pf, 7));
        // selection: an accent tint, no white outline; selected text in a light accent
        let a = p.accent;
        v.selection.bg_fill = a.gamma_multiply(0.22);
        let light = |c: u8| ((c as u16 + 255) / 2) as u8;
        v.selection.stroke = Stroke::new(1.0_f32, if dark { Color32::from_rgb(light(a.r()), light(a.g()), light(a.b())) } else { a });
        // table stripes: felt, not seen
        v.faint_bg_color = tone(pf, 4);
        // windows and panels: a visible outline, so they stand out slightly from the background
        v.window_stroke = Stroke::new(1.0_f32, p.border);
        // design system shared by all themes: rounded corners, compact density, shadows
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::from(8.0);
        }
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
        style.spacing.interact_size.y = 20.0;
        v.window_corner_radius = CornerRadius::from(RADIUS_LG - 2.0);
        v.menu_corner_radius = CornerRadius::from(RADIUS_MD);
    }
    v.window_corner_radius = CornerRadius::from(RADIUS_LG - 2.0);
    v.menu_corner_radius = CornerRadius::from(RADIUS_MD);
    // secondary texts: egui fades them to 60 %, too pale at the small sizes used here
    v.weak_text_alpha = 0.78;
    v.grid.striped = true;
    v.table.striped = true;
    // accessibility: reduced motion, focus ring, screen reader (must be before moving v into style.visuals)
    if REDUCED_MOTION.load(Ordering::Relaxed) {
        style.animation_time = 0.0;
    }
    if FOCUS_RING.load(Ordering::Relaxed) {
        // visible focus ring for keyboard navigation (WCAG AA): egui draws the focused widget as active;
        // under the mouse only the surface changes
        v.widgets.active.bg_stroke = Stroke::new(2.0_f32, p.accent);
    }
    if SCREEN_READER.load(Ordering::Relaxed) {
        style.interaction.selectable_labels = true;
    }
    style.visuals = v;
    if SCREEN_READER.load(Ordering::Relaxed) {
        style.interaction.selectable_labels = true;
    }
    // the secondary texts (counters, dates, card labels): the egui default of 9 px is too small to read
    style.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
    // the text height chosen by the user (0 = the default)
    let base = f32::from_bits(FONT_BASE_PX.load(Ordering::Relaxed));
    let base = if base > 0.0 && base.is_finite() { base } else { DEFAULT_FONT_PX };
    {
        use egui::TextStyle::*;
        style.text_styles.insert(Small, egui::FontId::proportional(base * 0.85));
        style.text_styles.insert(Body, egui::FontId::proportional(base));
        style.text_styles.insert(Button, egui::FontId::proportional(base));
        style.text_styles.insert(Heading, egui::FontId::proportional(base * 1.3));
        style.text_styles.insert(Monospace, egui::FontId::monospace(base * 0.95));
    }
    ctx.set_global_style(style);
}

/// The ribbon steps (as in the redesign): it folds, it never disappears completely.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum RibbonMode {
    /// icons with the label below and the card title
    #[default]
    Full,
    /// icons only (the name in the tooltip) - more room for the model
    Compact,
    /// only the tab row; click on a tab to open it
    Mini,
}

impl RibbonMode {
    pub fn next(self) -> RibbonMode {
        match self {
            RibbonMode::Full => RibbonMode::Compact,
            RibbonMode::Compact => RibbonMode::Mini,
            RibbonMode::Mini => RibbonMode::Full,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            RibbonMode::Full => "Full",
            RibbonMode::Compact => "Compact",
            RibbonMode::Mini => "Mini",
        }
    }
    /// the height of the card area (without the tab row)
    pub fn height(self) -> f32 {
        match self {
            RibbonMode::Full => 70.0,
            RibbonMode::Compact => 54.0,
            RibbonMode::Mini => 0.0,
        }
    }
}

/// the current ribbon mode, read by the ribbon buttons (free functions)
pub static RIBBON_COMPACT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// the width of the ribbon buttons (px): 62 normal, automatically smaller when the tab does not fit in the window
pub static RIBBON_BTN_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x4278_0000); // 62.0f32
pub fn ribbon_btn_w() -> f32 {
    f32::from_bits(RIBBON_BTN_W.load(std::sync::atomic::Ordering::Relaxed))
}
pub fn set_ribbon_btn_w(w: f32) {
    RIBBON_BTN_W.store(w.to_bits(), std::sync::atomic::Ordering::Relaxed);
}
/// ribbon icons coloured by category (Settings › Appearance › Coloured icons)
pub static COLOR_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// The colour of an icon according to what the command does (files yellow, export blue, delete red ...).
/// None = the text colour (neutral commands).
pub fn icon_tint(s: &str, dark: bool) -> Option<Color32> {
    // shades suited to a dark background; on the light theme we darken them a little
    let c = |r: u8, g: u8, b: u8| {
        if dark {
            Color32::from_rgb(r, g, b)
        } else {
            Color32::from_rgb((r as f32 * 0.78) as u8, (g as f32 * 0.78) as u8, (b as f32 * 0.78) as u8)
        }
    };
    let yellow = c(255, 200, 72);
    let blue = c(96, 170, 255);
    let red = c(248, 100, 92);
    let green = c(86, 214, 128);
    let purple = c(186, 138, 255);
    let orange = c(255, 158, 64);
    let teal = c(72, 214, 212);
    Some(match s.trim() {
        // files and quick actions
        "📁" | "📂" | "📄" | "📝" | "💾" | "⚡" | "✨" => yellow,
        // import / export, links, navigation and undo / redo
        "📤" | "📥" | "🌐" | "📱" | "🔗" | "🔌" | "☁" | "🗺" | "⬇" | "🔄" | "⟳" | "⟲" | "↶" | "⏩" | "🖱" | "👆" | "✋" | "↕" => blue,
        // delete, stop, warnings
        "🗑" | "⛔" | "🚫" | "✖" | "⚠" | "⏹" => red,
        // measure, check, add, tag
        "📏" | "📐" | "◎" | "🎯" | "✔" | "▶" | "🛡" | "🟩" | "➕" | "🏷" | "🩺" => green,
        // views, windows, render
        "👁" | "🎨" | "🖼" | "📷" | "🎞" | "🎬" | "💡" | "☀" | "🌙" | "🌃" | "📦" | "🗔" | "⧉" | "◫" | "⛶" | "🏠" | "🔭" => purple,
        // edit and geometry
        "✂" | "⬚" | "▣" | "🔲" | "▦" | "🏗" | "◆" | "▤" | "▨" | "✏" | "✎" | "📌" | "▼" | "▲" | "#" | "🚪" => orange,
        // data, lists, reports, help, settings
        "🔍" | "🔎" | "📋" | "📊" | "🧭" | "📅" | "🌲" | "🛤" | "🚶" | "≡" | "🕸" | "📜" | "🔤" | "❓" | "🤖" | "⌨" | "⚙" => teal,
        _ => return None,
    })
}

// ===================================================================== Inter font + Phosphor icons

/// The Inter font (OFL, github.com/rsms/inter) for text and the Phosphor vector icons (MIT)
/// instead of emoji; the default fonts remain as a fallback for rare characters.
pub fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, "Inter");
}

/// The system fonts (Windows: C:\Windows\Fonts + the per-user ones), read only once.
pub fn system_fonts() -> &'static Vec<(String, String)> {
    static SYS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    SYS.get_or_init(|| {
        let mut out: Vec<(String, String)> = Vec::new();
        let dirs = [
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts"),
            std::env::var_os("LOCALAPPDATA").map(|d| std::path::PathBuf::from(d).join("Microsoft\\Windows\\Fonts")).unwrap_or_default(),
        ];
        for d in dirs {
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.flatten() {
                    let p = e.path();
                    let ext = p.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                    if ext == "ttf" || ext == "otf" {
                        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        if !name.is_empty() {
                            out.push((name, p.to_string_lossy().to_string()));
                        }
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    })
}

/// The proportional font of the interface: „Inter” (default), „IBM Plex Sans”,
/// „Default” (the egui fonts) or any system font (see `system_fonts`).
pub fn install_fonts_with(ctx: &egui::Context, family: &str) {
    let mut f = egui::FontDefinitions::default();
    let name = family.trim();
    // the fonts bundled with the application (embedded in the executable, no external files)
    let bundled: Option<(&'static str, Vec<u8>)> = match name.to_ascii_lowercase().as_str() {
        "inter" => Some(("Inter", include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())),
        "lato" => Some(("Lato", include_bytes!("../assets/fonts/Lato-Regular.ttf").to_vec())),
        _ => None,
    };
    if let Some((key, bytes)) = bundled {
        f.font_data.insert(key.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
        if let Some(p) = f.families.get_mut(&egui::FontFamily::Proportional) {
            p.insert(0, key.into());
        }
    } else if !name.eq_ignore_ascii_case("default") {
        // system font: loaded from its file; if it does not exist, we fall back to Inter
        let hit = system_fonts().iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
        let bytes = hit.and_then(|(_, p)| std::fs::read(p).ok());
        if let Some(bytes) = bytes {
            f.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
            if let Some(p) = f.families.get_mut(&egui::FontFamily::Proportional) {
                p.insert(0, name.into());
            }
        } else {
            f.font_data.insert("Inter".into(), std::sync::Arc::new(egui::FontData::from_owned(include_bytes!("../assets/fonts/Inter-Regular.ttf").to_vec())));
            if let Some(p) = f.families.get_mut(&egui::FontFamily::Proportional) {
                p.insert(0, "Inter".into());
            }
        }
    }
    // the icons have their own family ("icons"): Phosphor also contains empty letters (for ligatures), and Inter
    // has its own glyphs in the private area (U+E000...) - mixed in the same family they would "steal" from each other.
    // The remaining emoji stay visible through the fallback fonts.
    f.font_data.insert("phosphor".into(), std::sync::Arc::new(egui_phosphor::Variant::Regular.font_data()));
    let mut icons = vec!["phosphor".to_string()];
    if let Some(p) = f.families.get(&egui::FontFamily::Proportional) {
        icons.extend(p.iter().filter(|n| n.as_str() != "Inter").cloned());
    }
    // the same icons, filled: for the active buttons
    f.font_data.insert("phosphor-fill".into(), std::sync::Arc::new(egui_phosphor::Variant::Fill.font_data()));
    let mut filled = icons.clone();
    filled.insert(0, "phosphor-fill".into());
    f.families.insert(egui::FontFamily::Name("icons".into()), icons);
    f.families.insert(egui::FontFamily::Name("icons-fill".into()), filled);
    // titles and active tabs: Inter has its SemiBold, another font keeps its own letters
    let mut semi = f.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if semi.first().is_some_and(|n| n == "Inter") {
        f.font_data.insert("Inter-SemiBold".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))));
        semi.insert(0, "Inter-SemiBold".into());
    }
    f.families.insert(egui::FontFamily::Name("semibold".into()), semi);
    ctx.set_fonts(f);
}

/// the vector icon font
pub fn icon_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("icons".into()))
}

/// the icon of a button: filled when the button is active
pub fn icon_font_on(size: f32, on: bool) -> egui::FontId {
    if on { egui::FontId::new(size, egui::FontFamily::Name("icons-fill".into())) } else { icon_font(size) }
}

/// the font of titles and active tabs
pub fn semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

/// text with an icon in front ("🌲 Selection Tree" or a Phosphor icon + text), as a LayoutJob
/// (the icon in the icon font, the text in Inter)
pub fn icon_job(icon: &str, text: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    icon_text_job(icon, text, size, color, egui::FontId::proportional(size))
}

fn icon_text_job(icon: &str, text: &str, size: f32, color: Color32, font: egui::FontId) -> egui::text::LayoutJob {
    let mut j = egui::text::LayoutJob::default();
    let fmt = |font: egui::FontId| egui::TextFormat { font_id: font, color, valign: egui::Align::Center, ..Default::default() };
    if !icon.is_empty() {
        j.append(ph(icon), 0.0, fmt(icon_font(size)));
        j.append(" ", 0.0, fmt(egui::FontId::proportional(size)));
    }
    j.append(text, 0.0, fmt(font));
    j
}

/// the title of a panel ("🌲 Selection Tree") with a vector icon
pub fn title_job(title: &str, size: f32, color: Color32) -> egui::text::LayoutJob {
    match title.split_once(' ') {
        Some((ic, rest)) if !ic.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(true) => icon_text_job(ic, rest, size, color, semibold(size)),
        _ => icon_text_job("", title, size, color, semibold(size)),
    }
}

/// emoji used in the interface -> the equivalent Phosphor icon (unknown = the emoji stays)
pub fn ph(s: &str) -> &str {
    use egui_phosphor::regular as P;
    match s.trim() {
        "📥" => P::DOWNLOAD_SIMPLE,
        "🤖" => P::ROBOT,
        "⌨" => P::KEYBOARD,
        "↕" => P::ARROWS_VERTICAL,
        "🚪" => P::DOOR_OPEN,
        "📤" => P::UPLOAD_SIMPLE,
        "⬚" => P::SELECTION,
        "✏" => P::PENCIL_SIMPLE,
        "📋" => P::CLIPBOARD_TEXT,
        "📊" => P::CHART_BAR,
        "🩺" => P::HEARTBEAT,
        "🔌" => P::PLUG,
        "🕸" => P::GRAPH,
        "🖼" => P::IMAGE,
        "📷" => P::CAMERA,
        "📦" => P::PACKAGE,
        "🏠" => P::HOUSE,
        "🎯" => P::CROSSHAIR,
        "🎨" => P::PALETTE,
        "⛶" => P::CORNERS_OUT,
        "🚶" => P::PERSON_SIMPLE_WALK,
        "🚫" => P::EYE_SLASH,
        "🗑" => P::TRASH,
        "🔗" => P::LINK,
        "🔍" | "🔎" => P::MAGNIFYING_GLASS,
        "🔄" => P::ARROWS_CLOCKWISE,
        "📌" => P::PUSH_PIN,
        "📄" => P::FILE,
        "📁" => P::FOLDER,
        "📂" => P::FOLDER_OPEN,
        "💡" => P::LIGHTBULB,
        "✨" => P::SPARKLE,
        "👆" | "🖱" => P::CURSOR,
        "👁" => P::EYE,
        "🎞" | "🎬" => P::FILM_STRIP,
        "🌐" => P::GLOBE,
        "📱" => P::DEVICE_MOBILE,
        "📝" => P::NOTE_PENCIL,
        "⧉" => P::COPY,
        "🛤" => P::PATH,
        "⟳" => P::ARROW_CLOCKWISE,
        "⟲" => P::ARROW_COUNTER_CLOCKWISE,
        "✋" => P::HAND,
        "⚠" => P::WARNING,
        "⚙" => P::GEAR,
        "◎" => P::TARGET,
        "▣" => P::CUBE_FOCUS,
        "🧭" => P::COMPASS,
        "🗔" => P::APP_WINDOW,
        "🔲" => P::SQUARE,
        "🔭" => P::PERSPECTIVE,
        "📐" => P::ANGLE,
        "📏" => P::RULER,
        "📅" => P::CALENDAR,
        "💾" => P::FLOPPY_DISK,
        "🏗" => P::BUILDINGS,
        "🌲" => P::TREE_STRUCTURE,
        "🌙" => P::MOON,
        "🌃" => P::MOON_STARS,
        "➕" => P::PLUS,
        "❓" => P::QUESTION,
        "❄" => P::SNOWFLAKE,
        "✖" => P::X,
        "✔" => P::CHECK,
        "✂" => P::SCISSORS,
        "⛔" => P::PROHIBIT,
        "⚖" => P::SCALES,
        "☁" => P::CLOUD,
        "☀" => P::SUN,
        "◆" => P::DIAMOND,
        "▦" => P::GRID_FOUR,
        "⏹" => P::STOP,
        "≡" => P::LIST,
        "ℹ" => P::INFO,
        "▶" => P::PLAY,
        "⏸" => P::PAUSE,
        "↔" => P::ARROWS_OUT_CARDINAL,
        // 0.28: all ribbon icons have a vector variant (no empty squares)
        "#" => P::HASH,
        "↶" => P::ARROW_U_UP_LEFT,
        "⏩" => P::FAST_FORWARD,
        "▤" => P::STACK,
        "▨" => P::CHECKERBOARD,
        "▲" => P::CARET_UP,
        "▼" => P::CARET_DOWN,
        "◫" => P::COLUMNS,
        "⚡" => P::LIGHTNING,
        "⬇" => P::ARROW_DOWN,
        "🏷" => P::TAG,
        "📜" => P::SCROLL,
        "🗺" => P::MAP_TRIFOLD,
        "🟩" => P::CUBE_TRANSPARENT,
        "🛡" => P::SHIELD_CHECK,
        _ => s,
    }
}

/// "🌲 Selection Tree" -> Phosphor icon + text
pub fn ph_label(s: &str) -> String {
    match s.split_once(' ') {
        Some((ic, rest)) if !ic.chars().next().map(|c| c.is_alphanumeric()).unwrap_or(true) => format!("{} {rest}", ph(ic)),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod ink_tests {
    use super::*;

    #[test]
    fn status_and_severity_text_reads_well_on_every_theme() {
        let ctx = egui::Context::default();
        for t in [Theme::Dark, Theme::Light, Theme::Nord, Theme::TokyoNight, Theme::Studio, Theme::HighContrast] {
            apply(&ctx, t);
            let v = ctx.global_style().visuals.clone();
            let status = crate::clash::ClashStatus::ALL.iter().map(|s| s.color());
            for c in status.chain(crate::dashboard::SEVERITY_RGB) {
                let x = ink(&v, Color32::from_rgb(c[0], c[1], c[2]));
                assert!(contrast(x, v.panel_fill) >= 4.5, "{t:?}: {c:?} -> {x:?}");
            }
            // the status colours are used as text without `ink`; Model health mixes them for its middle grades
            let (ok, warn, bad) = (status_ok(), status_warn(), status_bad());
            for c in [ok, ok.lerp_to_gamma(warn, 0.5), warn, warn.lerp_to_gamma(bad, 0.5), bad] {
                for bg in [v.panel_fill, v.window_fill] {
                    assert!(contrast(c, bg) >= 4.5, "{t:?}: status {c:?} on {bg:?}: {}", contrast(c, bg));
                }
            }
            let a = palette(t).accent;
            assert!(contrast(on_color(a), a) >= 4.5, "{t:?}: the text on an accent button: {}", contrast(on_color(a), a));
        }
    }

    #[test]
    fn a_readable_colour_is_left_alone() {
        let c = Color32::from_rgb(240, 150, 40);
        assert_eq!(ink(&egui::Visuals::dark(), c), c);
    }
}
