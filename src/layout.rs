//! Arrangeable panels: every tool window can be docked left / right / bottom or floated.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Panel {
    Tree,
    PropTree,
    Sets,
    Properties,
    Find,
    Clash,
    TimeLiner,
    Viewpoints,
    Section,
    Measure,
    Coords,
    Render,
    Animation,
    Project,
    Profiler,
    Compare,
    Quantities,
    Check,
}

pub const ALL_PANELS: [Panel; 18] = [
    Panel::Tree,
    Panel::PropTree,
    Panel::Sets,
    Panel::Properties,
    Panel::Find,
    Panel::Clash,
    Panel::TimeLiner,
    Panel::Viewpoints,
    Panel::Section,
    Panel::Measure,
    Panel::Coords,
    Panel::Render,
    Panel::Animation,
    Panel::Project,
    Panel::Profiler,
    Panel::Compare,
    Panel::Quantities,
    Panel::Check,
];

impl Panel {
    pub fn title(self) -> &'static str {
        crate::i18n::tr(self.title_en())
    }
    /// the title in English (the translation key)
    pub fn title_en(self) -> &'static str {
        match self {
            Panel::Tree => "🌲 Selection Tree",
            Panel::PropTree => "🔎 Property Tree",
            Panel::Sets => "📋 Sets",
            Panel::Properties => "ℹ Properties",
            Panel::Find => "🔍 Find Items",
            Panel::Clash => "⚠ Clash Detective",
            Panel::TimeLiner => "📅 TimeLiner",
            Panel::Viewpoints => "📷 Viewpoints",
            Panel::Section => "✂ Sectioning",
            Panel::Measure => "📏 Measure",
            Panel::Coords => "📐 Coordinates",
            Panel::Render => "🎬 Render",
            Panel::Animation => "🎬 Animations",
            Panel::Project => "📁 Project",
            Panel::Profiler => "🎨 Appearance Profiler",
            Panel::Compare => "⚖ Compare",
            Panel::Quantities => "📊 Quantification",
            Panel::Check => "✔ Model Checker",
        }
    }
    /// short name for the tabs in the side panels (the segmented control)
    pub fn short(self) -> &'static str {
        crate::i18n::tr(self.short_en())
    }
    pub fn short_en(self) -> &'static str {
        match self {
            Panel::Tree => "Tree",
            Panel::PropTree => "Prop Tree",
            Panel::Sets => "Sets",
            Panel::Properties => "Properties",
            Panel::Find => "Find",
            Panel::Clash => "Clash",
            Panel::TimeLiner => "TimeLiner",
            Panel::Viewpoints => "Viewpoints",
            Panel::Section => "Section",
            Panel::Measure => "Measure",
            Panel::Coords => "Coordinates",
            Panel::Render => "Render",
            Panel::Animation => "Animations",
            Panel::Project => "Project",
            Panel::Profiler => "Profiler",
            Panel::Compare => "Compare",
            Panel::Quantities => "Quantities",
            Panel::Check => "Checker",
        }
    }
    pub fn default_dock(self) -> Dock {
        match self {
            Panel::Tree | Panel::PropTree | Panel::Sets => Dock::Left,
            Panel::Properties => Dock::Right,
            _ => Dock::Bottom,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Dock {
    Left,
    Right,
    Bottom,
    Float,
}

impl Dock {
    pub fn idx(self) -> usize {
        match self {
            Dock::Left => 0,
            Dock::Right => 1,
            Dock::Bottom => 2,
            Dock::Float => 3,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Dock::Left => "Dock left",
            Dock::Right => "Dock right",
            Dock::Bottom => "Dock bottom",
            Dock::Float => "Floating window",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct PanelState {
    pub panel: Panel,
    pub dock: Dock,
    pub open: bool,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct UiLayout {
    /// order = tab order inside each dock area
    pub panels: Vec<PanelState>,
    /// active tab of the left, right and bottom areas
    pub active: [Option<Panel>; 3],
    /// auto-hide (as in Navisworks): the zone is a thin strip with the tabs; the panel appears over the model on hover / click
    #[serde(default)]
    pub autohide: [bool; 3],
    /// all panels hidden (F11): the whole screen for the model
    #[serde(default)]
    pub hide_all: bool,
    /// the bottom zone raised (its tabs sit in the status bar; click on the active tab lowers it)
    #[serde(default = "crate::layout::yes")]
    pub bottom_open: bool,
    /// the bottom panel maximized (large height for many clashes / tests)
    #[serde(default)]
    pub bottom_tall: bool,
    /// the layout version (one-time migrations; 1 = the bottom zone starts lowered)
    #[serde(default)]
    pub version: u32,
    /// recently closed panels (last 5)
    #[serde(default)]
    pub panel_history: Vec<Panel>,
}

impl Default for UiLayout {
    fn default() -> Self {
        UiLayout {
            // new panels start closed (they open from the ribbon), so they do not crowd the bottom zone
            panels: ALL_PANELS.iter().map(|&p| PanelState { panel: p, dock: p.default_dock(), open: !matches!(p, Panel::Profiler | Panel::Compare | Panel::Quantities | Panel::Check | Panel::Animation) }).collect(),
            active: [Some(Panel::Tree), Some(Panel::Properties), Some(Panel::Find)],
            autohide: [false; 3],
            hide_all: false,
            // the bottom zone starts lowered (the tabs in the status bar): the 3D view has all the space
            bottom_open: false,
            bottom_tall: false,
            version: 1,
            panel_history: Vec::new(),
        }
    }
}

impl UiLayout {
    /// repairs layouts saved by older versions (missing / duplicate panels)
    pub fn fixup(&mut self) {
        // 0.28.5: Find Items no longer takes a quarter of the screen at startup; the user's choice is kept afterwards
        if self.version < 1 {
            self.version = 1;
            self.bottom_open = false;
        }
        let mut seen = Vec::new();
        self.panels.retain(|s| {
            if seen.contains(&s.panel) {
                false
            } else {
                seen.push(s.panel);
                true
            }
        });
        for p in ALL_PANELS {
            if !seen.contains(&p) {
                self.panels.push(PanelState { panel: p, dock: p.default_dock(), open: false });
            }
        }
        for a in 0..3 {
            let ok = self.active[a].map(|p| self.get(p).map(|s| s.open && s.dock.idx() == a).unwrap_or(false)).unwrap_or(false);
            if !ok {
                self.active[a] = self.panels.iter().find(|s| s.open && s.dock.idx() == a).map(|s| s.panel);
            }
        }
    }
    pub fn get(&self, p: Panel) -> Option<&PanelState> {
        self.panels.iter().find(|s| s.panel == p)
    }
    fn get_mut(&mut self, p: Panel) -> &mut PanelState {
        let i = match self.panels.iter().position(|s| s.panel == p) {
            Some(i) => i,
            None => {
                self.panels.push(PanelState { panel: p, dock: p.default_dock(), open: false });
                self.panels.len() - 1
            }
        };
        &mut self.panels[i]
    }
    /// open and bring to front
    pub fn open(&mut self, p: Panel) {
        let s = self.get_mut(p);
        s.open = true;
        let d = s.dock;
        if d != Dock::Float {
            self.active[d.idx()] = Some(p);
            if d == Dock::Bottom {
                self.bottom_open = true;
            }
        }
    }
    pub fn close(&mut self, p: Panel) {
        self.get_mut(p).open = false;
        // track recently closed panels (last 5)
        self.panel_history.retain(|&x| x != p);
        self.panel_history.insert(0, p);
        if self.panel_history.len() > 5 {
            self.panel_history.truncate(5);
        }
        self.fixup();
    }
    pub fn toggle(&mut self, p: Panel) {
        // bottom panel lowered: the button raises it (it does not close it)
        let lowered = !self.bottom_open && self.get(p).map(|s| s.dock == Dock::Bottom && s.open).unwrap_or(false);
        if lowered {
            self.open(p);
        } else if self.shown(p) {
            self.close(p);
        } else {
            self.open(p);
        }
    }
    pub fn move_to(&mut self, p: Panel, d: Dock) {
        let s = self.get_mut(p);
        s.dock = d;
        s.open = true;
        if d != Dock::Float {
            self.active[d.idx()] = Some(p);
        }
        self.fixup();
    }
    /// Bring every panel back: nothing hidden, every panel open on its docked area.
    pub fn restore_all_panels(&mut self) {
        self.hide_all = false;
        self.autohide = [false; 3];
        for p in ALL_PANELS {
            let s = self.get_mut(p);
            s.open = true;
            // keep user's chosen dock; a Float panel is brought back to its default dock
            if s.dock == Dock::Float { s.dock = p.default_dock(); }
        }
        self.bottom_open = true;
        self.fixup();
    }
    /// Put every panel as a tab in the bottom (status) bar and raise it.
    pub fn add_all_to_bottom(&mut self) {
        self.hide_all = false;
        for p in ALL_PANELS { self.move_to(p, Dock::Bottom); }
        self.bottom_open = true;
        self.fixup();
    }
    /// visible on screen right now (active tab of its area, or a floating window)
    /// the panel is actually visible on screen: shown, not hidden (F11), and the bottom zone raised (when it is at the bottom)
    pub fn visible(&self, p: Panel) -> bool {
        if !self.shown(p) || self.hide_all {
            return false;
        }
        match self.get(p) {
            Some(s) if s.dock == Dock::Bottom => self.bottom_open && !self.autohide[2],
            _ => true,
        }
    }

    pub fn shown(&self, p: Panel) -> bool {
        match self.get(p) {
            Some(s) if s.open => s.dock == Dock::Float || self.active[s.dock.idx()] == Some(p),
            _ => false,
        }
    }
    pub fn is_open(&self, p: Panel) -> bool {
        self.get(p).map(|s| s.open).unwrap_or(false)
    }
    pub fn in_area(&self, d: Dock) -> Vec<Panel> {
        self.panels.iter().filter(|s| s.open && s.dock == d).map(|s| s.panel).collect()
    }
}
pub fn yes() -> bool {
    true
}

/// A ready-made panel arrangement for a task (Coordination / Drawing / Review).
/// Unlike the saved workspace slots, these are built from scratch and do not depend on the current layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TaskLayout {
    Coordination,
    Drawing,
    Review,
}

impl TaskLayout {
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            TaskLayout::Coordination => "Coordination",
            TaskLayout::Drawing => "Drawing",
            TaskLayout::Review => "Review",
        })
    }
    pub fn tip(self) -> &'static str {
        crate::i18n::tr(match self {
            TaskLayout::Coordination => "Tree, Properties, Clash Detective (tall) and Find - for clash coordination",
            TaskLayout::Drawing => "Tree, Properties, Sectioning, Measure and Viewpoints - for 2D drawings",
            TaskLayout::Review => "Tree, Property Tree, Properties, Find, Model Checker and Compare - for model review",
        })
    }
    /// Builds the layout: the panels of the task open on their dock, the others closed.
    pub fn build(self) -> UiLayout {
        use Panel::*;
        let open: &[Panel] = match self {
            TaskLayout::Coordination => &[Tree, Properties, Clash, Find, Viewpoints, Section],
            TaskLayout::Drawing => &[Tree, Properties, Section, Measure, Viewpoints, Render],
            TaskLayout::Review => &[Tree, PropTree, Properties, Find, Check, Compare, Viewpoints],
        };
        let mut l = UiLayout::default();
        for p in ALL_PANELS {
            let s = l.get_mut(p);
            s.open = open.contains(&p);
        }
        // the left area: the tree (and the property tree for Review)
        l.active[0] = Some(if self == TaskLayout::Review { PropTree } else { Tree });
        l.active[1] = Some(Properties);
        // the bottom area: the main tool of the task, raised and tall for the long lists
        let bottom_main = match self {
            TaskLayout::Coordination => Clash,
            TaskLayout::Drawing => Section,
            TaskLayout::Review => Find,
        };
        l.active[2] = Some(bottom_main);
        l.bottom_open = true;
        l.bottom_tall = self == TaskLayout::Coordination;
        l.hide_all = false;
        l.autohide = [false; 3];
        l.fixup();
        l
    }
}

/// What the user works on: the rail on the left of the window. A mode shows only the ribbon tabs of its task and
/// keeps its own panel arrangement; `All` is the full interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum WorkMode {
    Explore,
    Coordination,
    Drawings,
    Review,
    #[default]
    All,
}

impl WorkMode {
    pub const ALL: [WorkMode; 5] = [WorkMode::Explore, WorkMode::Coordination, WorkMode::Drawings, WorkMode::Review, WorkMode::All];

    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            WorkMode::Explore => "Explore",
            WorkMode::Coordination => "Coordination",
            WorkMode::Drawings => "Drawings",
            WorkMode::Review => "Review",
            WorkMode::All => "All",
        })
    }
    pub fn tip(self) -> &'static str {
        crate::i18n::tr(match self {
            WorkMode::Explore => "Look around the model: tree, properties, views",
            WorkMode::Coordination => "Find and solve the clashes: Clash Detective under the model",
            WorkMode::Drawings => "Sections, levels, grids, annotations and the export of the drawings",
            WorkMode::Review => "The state of the project: Dashboard, checks, quantities, sharing",
            WorkMode::All => "The full interface: every ribbon tab, with your own panels",
        })
    }
    /// The ribbon tabs of the mode (indices in the tab row of the ribbon).
    pub fn tabs(self) -> &'static [usize] {
        match self {
            WorkMode::Explore => &[0, 1, 2, 13],
            WorkMode::Coordination => &[0, 7, 3, 11],
            WorkMode::Drawings => &[0, 4, 5, 10],
            WorkMode::Review => &[0, 8, 3, 11],
            WorkMode::All => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
        }
    }
    /// the tab that opens with the mode
    pub fn first_tab(self) -> usize {
        match self {
            WorkMode::Explore | WorkMode::All => 0,
            m => m.tabs()[1],
        }
    }
    /// The panels of the mode the first time it is used; later the user's own arrangement comes back.
    pub fn layout(self) -> UiLayout {
        let mut l = match self {
            WorkMode::All => return UiLayout::default(),
            WorkMode::Explore | WorkMode::Drawings => TaskLayout::Drawing.build(),
            WorkMode::Coordination => TaskLayout::Coordination.build(),
            WorkMode::Review => TaskLayout::Review.build(),
        };
        l.bottom_tall = false;
        l.bottom_open = matches!(self, WorkMode::Coordination | WorkMode::Drawings);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_modes_show_real_tabs_and_open_their_panels() {
        for m in WorkMode::ALL {
            assert!(m.tabs().iter().all(|&t| t < 14), "{m:?}");
            assert!(m.tabs().contains(&m.first_tab()), "{m:?}");
            assert!(m.layout().is_open(Panel::Tree) && m.layout().is_open(Panel::Properties), "{m:?}");
        }
        // every tab is one click away in the full interface
        assert_eq!(WorkMode::All.tabs().len(), 14);
        assert_eq!(WorkMode::Coordination.layout().active[Dock::Bottom.idx()], Some(Panel::Clash));
        // the user's own panels come back after a visit to another mode
        let mut st = crate::theme::Settings::default();
        st.layout.close(Panel::Properties);
        st.switch_mode(WorkMode::Coordination);
        assert!(st.layout.is_open(Panel::Properties));
        st.layout.close(Panel::Find);
        st.switch_mode(WorkMode::All);
        assert!(!st.layout.is_open(Panel::Properties));
        st.switch_mode(WorkMode::Coordination);
        assert!(!st.layout.is_open(Panel::Find) && st.layout.is_open(Panel::Clash));
        // the layout saved by an older version has no mode: the full interface
        assert_eq!(WorkMode::default(), WorkMode::All);
    }

    #[test]
    fn restore_all_panels_brings_everything_back() {
        let mut l = UiLayout { hide_all: true, autohide: [true; 3], ..Default::default() };
        for p in ALL_PANELS { l.close(p); }
        l.restore_all_panels();
        assert!(!l.hide_all);
        assert_eq!(l.autohide, [false; 3]);
        for p in ALL_PANELS {
            assert!(l.is_open(p), "{p:?} should be open");
            assert_ne!(l.get(p).unwrap().dock, Dock::Float);
        }
        // still intact after repair
        l.fixup();
        assert!(ALL_PANELS.iter().all(|&p| l.is_open(p)));
    }

    #[test]
    fn add_all_to_bottom_puts_every_panel_in_the_status_bar() {
        let mut l = UiLayout { hide_all: true, ..Default::default() };
        l.add_all_to_bottom();
        assert!(!l.hide_all);
        assert!(l.bottom_open);
        for p in ALL_PANELS {
            let s = l.get(p).unwrap();
            assert_eq!(s.dock, Dock::Bottom, "{p:?} should be at the bottom");
            assert!(s.open);
        }
        assert_eq!(l.in_area(Dock::Bottom).len(), ALL_PANELS.len());
    }
}
