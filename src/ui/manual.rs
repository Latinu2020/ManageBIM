//! The built-in manual (F1): the chapters and the page that matches the active ribbon tab.

use super::*;

/// Manual chapters: (icon, title, text). Rows starting with "- " are lists,
/// those starting with "# " are subtitles, "> " = tip.
pub(super) const MANUAL: [(&str, &str, &str); 14] = [
    ("🏠", "Getting started", "ManageBIM opens IFC, Revit (through the add-in), Navisworks NWD / NWC, DWG / DXF, STEP, glTF, FBX, OBJ, E57 / LAS point clouds and more.
# First steps
- Start page: New project, Open (a model or a .bimr project) or a recent file.
- Append (Home › Append) adds more models to the same project: architecture, structure, MEP, point clouds.
- Save (Ctrl+S) writes a .bimr project: models, viewpoints, sets, clash tests, rules, materials. Publish (.bimd) packs everything into one file to send.
- Help › Demo loads Block A (architecture + structure, MEP and a 4D schedule) to try everything.
# Ten minutes with the demo
- Help › Demo. Orbit with the left drag, pan with the middle drag, double-click an element to zoom to it.
- Click a wall or a duct and read its properties. Hide it with H, bring everything back with Unhide All.
- Status bar › Level: cut the model at a level, then All levels.
- Ctrl+K, type clash: add a test, architecture against MEP, run it, click a result to see the two elements.
- Ctrl+K, type viewpoint: save what you see, with a note; this is what goes into a BCF report.
- Ctrl+K, type timeliner: play the 4D schedule of the demo.
- Save (Ctrl+S) keeps your tests, viewpoints and sets in a .bimr project.
> Ctrl+K opens the command palette: type what you want (\"clash\", \"section\", \"pdf\") or the name of an element and press Enter."),
    ("🔄", "Navigation", "# Mouse
- Left drag: orbit around the point under the cursor.
- Middle drag or Shift + left drag: pan. Wheel: zoom towards the cursor.
- Double-click an element: zoom to it. Home key: home view. F: focus on the selection.
# Walk
- Walk mode (bottom bar): drag up = forward, sideways = turn; W A S D also work. Draw a walk path and play it.
# ViewCube and projection
- Click a face / edge / corner of the cube for standard views. Persp / Ortho switches the projection.
> In large models small objects are hidden while you move (adaptive LOD) and come back when the camera stops."),
    ("👆", "Selection & visibility", "- Click selects, Ctrl+click adds / removes. Window: drag left -> right = inside, right -> left = touching.
- Select › Same Type (Ctrl+Shift+A) selects every visible element of the same type; Same Category takes the whole category.
- Hide (H), Hide Unselected (I), Unhide All. The eye icons in the Selection Tree hide groups.
- Find Items: conditions as chips (Level = 2, Type = Wall...), Find All; save them as a search set (Sets).
- Selection Tree: group by any property (Group by), search the model, double-click to zoom."),
    ("◆", "Visual styles & appearance", "- Visual style (View tab, or Ctrl+K): Realistic (materials, textures, reflections), Shaded (file colours), Concept (white study model with strong edges), Wireframe.
- Render › Edges and Contact shadows set the fine outlines and the soft shadows.
- Appearance Profiler colours the model by any property (level, system, fire rating...).
- Materials: library, PBR packs (.zip from freepbr.com, ambientCG...), saved in your own library for every project.
- Themes: Studio, Dark, Light, Tokyo Night, Nord (chip in the top right). The ribbon has three sizes: Full, Compact, Mini."),
    ("✂", "Sections & levels", "- Status bar › Level: pick a level to cut the model at that level (plan view), All levels to turn it off.
- Sections tab: section box around the selection (Fit Section), Model box with stretch arrows, section planes.
- Cut to DWG: the cut of the current section as 2D lines on an A3 sheet with a title block, at a standard scale (1:50 / 1:100 / 1:200), one layer per element type. DWG (AutoCAD 2018) is written directly, no other program needed; DXF is also available.
- Grids and levels: from IFC, from DWG / DXF, or created in the app; clash locations use them (C-4 / Level 2)."),
    ("📏", "Measure & relocate", "- Measure: point to point, chained, angle, area; snaps to corners, midpoints and edges. Units m / mm in the status bar.
- Relocate (Analyze tab): move, rotate and align models or elements - from a point to a point, along an edge, onto a surface.
- Coordinates: shared coordinates / origin, reset moves."),
    ("⚠", "Clash Detective", "- Add a test: selection A against selection B (models, sets, types), hard clash or clearance with a tolerance.
- Run: results grouped by level, grid location, item or type; status New / Active / Reviewed / Approved / Resolved is kept between runs.
- Clash matrix: open clashes per pair of models, Excel export.
- Reports: HTML, CSV, BCF (Revit, ACC, Solibri, BIMcollab), Navisworks viewpoints XML."),
    ("✔", "Model Checker (rules & IDS)", "- A rule = which elements it applies to (type, property, attribute) + what they must have (property present, exact value, list, /pattern/, range 10..20, optional or prohibited).
- Import buildingSMART IDS 1.0 files; start from the starter rules; save rules as .mbrules (also saved in the project).
- Run check: pass / fail per rule, failing elements with the reason, Select / Isolate, Excel and BCF reports."),
    ("🔗", "Live Link with Revit & Navisworks", "- In ManageBIM: Select › Live Link › Sync Selection.
- In Revit: ManageBIM tab › Sync Selection. In Navisworks: Tool Add-ins › Sync Selection.
- Select in one program and the same elements are selected (and zoomed to) in the others. Elements are matched by UniqueId / IFC GUID, so the ManageBIM model must come from the same Revit model (Send / Export BIMC or its IFC).
- Revit / AutoCAD / Plant 3D reference: Share › Reference (Revit / CAD) brings the ManageBIM model into the authoring tool as light reference geometry (Load / Reload / Unload)."),
    ("☁", "Point clouds & as-built", "- Open or Append E57 / LAS scans; point size and density in Render.
- Analyze › Scan vs Model: every visible element is sampled on its surface and compared with the scan: Built, Partial, Missing or Not scanned, with colours on the model, Select / Isolate and an Excel report.
> Hidden faces (backs, insides) are never scanned, so the 'Built' threshold is intentionally low (30 %)."),
    ("📅", "TimeLiner (4D) & quantities", "- TimeLiner: tasks with dates, attached to sets or selections; import / export CSV; simulation with a date slider and video export.
- Quantification: counts, volumes, areas and lengths grouped by any property, with Excel export and templates.
- Compare: two versions of a model - added, removed, moved and changed elements."),
    ("📷", "Viewpoints, issues & markups", "- Save viewpoints with the camera, section, hidden elements and markups (clouds, arrows, text).
- Issues: status, priority, responsible, comments; shared issues folder for the team (network / SharePoint).
- Reports: HTML, Excel, BCF, and PDF Sheets - one A3 sheet per viewpoint with the image, the description, the comments and a title block."),
    ("🌐", "Export & share", "- IFC4 export of the visible elements or of the selection (geometry, colours, levels, GUIDs, all properties).
- Web viewer: one .html file with the model, tree, search, properties, hide / isolate and X-ray - opens offline in any browser.
- .bimd: the whole project in one file. Navisworks XML (viewpoints, sets, clash tests), BCF, Excel / CSV, images and video."),
    ("⌨", "Keyboard shortcuts", "- Ctrl+K: command palette        Ctrl+F: Find Items
- Ctrl+O: open        Ctrl+S: save        F5: refresh changed models
- Ctrl+A: select all        Ctrl+Shift+A: select same type        Esc: clear / cancel
- H: hide        I: hide unselected        F: focus        Home: home view
- W A S D / arrows: walk        PgUp / PgDn: level above / below        F11: hide all panels"),
];

impl App {
    /// F1 contextual help: map the active ribbon tab to the matching manual page.
    pub(super) fn help_page_for_tab(tab: usize) -> usize {
        match tab {
            0 => 0,   // Home -> Getting started
            1 => 2,   // Select -> Selection & visibility
            2 => 11,  // Viewpoint -> Viewpoints, issues & markups
            3 => 7,   // Review -> Model Checker
            4 => 4,   // Sections -> Sections & levels
            5 => 4,   // Annotation -> Sections & levels (2D drawings)
            6 => 8,   // BIM -> Live Link / classification
            7 => 6,   // Coordination -> Clash Detective
            8 => 5,   // Analyze -> Measure & relocate
            9 => 3,   // Render -> Visual styles & appearance
            10 => 12, // Export -> Export & share
            11 => 12, // Share -> Export & share
            12 => 0,  // Script -> Getting started
            13 => 3,  // View -> Visual styles & appearance
            _ => 0,
        }
    }
}
