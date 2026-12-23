//! The command palette (Ctrl+K): the list of commands and the fuzzy match of what is typed.

use super::*;

/// A palette command: name, category, icon, keywords (also in Romanian), the action.
pub(super) struct Cmd {
    pub(super) name: &'static str,
    pub(super) cat: &'static str,
    pub(super) icon: &'static str,
    pub(super) keys: &'static str,
    pub(super) run: fn(&mut App),
}

pub(super) fn commands() -> Vec<Cmd> {
    macro_rules! c {
        ($name:expr, $cat:expr, $icon:expr, $keys:expr, $run:expr) => {
            Cmd {
                name: $name,
                cat: $cat,
                icon: $icon,
                keys: $keys,
                run: $run,
            }
        };
    }
    vec![
        // ---- file / project
        c!(
            "Open model…",
            "File",
            "📂",
            "deschide open ifc rvt nwd dwg e57",
            |a| a.request_path(Purpose::OpenModel { append: false })
        ),
        c!(
            "Append model…",
            "File",
            "➕",
            "adauga append federate",
            |a| a.request_path(Purpose::OpenModel { append: true })
        ),
        c!("Open project…", "File", "📁", "proiect bimr", |a| a
            .request_path(Purpose::OpenProject)),
        c!(
            "Save project",
            "File",
            "💾",
            "salveaza save ctrl+s",
            |a| {
                a.save_now();
            }
        ),
        c!(
            "Save project as…",
            "File",
            "💾",
            "salveaza ca save as",
            |a| a.request_path(Purpose::SaveProject)
        ),
        c!("New project", "File", "📄", "nou new", |a| a
            .new_project()),
        c!(
            "Settings…",
            "View",
            "⚙",
            "setari settings font dpi dimensiune fonturi optiuni",
            |a| a.settings_open = true
        ),
        c!(
            "Cut section to PDF…",
            "Export",
            "📄",
            "sectiune pdf plansa",
            |a| a.request_path(Purpose::ExportSectionPdf)
        ),
        c!(
            "Script console",
            "Script",
            "📜",
            "script rhai consola",
            |a| a.script_open = true
        ),
        c!(
            "Publish project (.bimd)…",
            "File",
            "📦",
            "publica nwd bimd",
            |a| a.request_path(Purpose::PublishBimd)
        ),
        c!(
            "Refresh changed models",
            "File",
            "⟳",
            "reincarca refresh f5",
            |a| a.refresh_models(false)
        ),
        c!(
            "Start page",
            "File",
            "🏠",
            "pagina start recente recent",
            |a| a.show_start = true
        ),
        // ---- selection
        c!(
            "Select all",
            "Select",
            "⬚",
            "selecteaza tot ctrl+a",
            |a| {
                let all = a.all_ids();
                a.apply(Action::Select(all, false));
            }
        ),
        c!("Clear selection", "Select", "🔲", "deselecteaza", |a| a
            .clear_selection()),
        c!(
            "Undo",
            "Select",
            "⟲",
            "inapoi anuleaza ctrl+z selectie ascunse camera proprietati culori materiale",
            |a| a.undo_view()
        ),
        c!("Redo view", "Select", "⟳", "refa inainte ctrl+y", |a| a
            .redo_view()),
        c!(
            "Select same type",
            "Select",
            "⧉",
            "similar acelasi tip ctrl+shift+a",
            |a| a.select_similar(true)
        ),
        c!(
            "Select same category",
            "Select",
            "▦",
            "similar aceeasi categorie",
            |a| a.select_similar(false)
        ),
        c!(
            "Window selection",
            "Select",
            "⬚",
            "fereastra dreptunghi",
            |a| a.tool = Tool::Window
        ),
        c!(
            "Hide selected",
            "Visibility",
            "🚫",
            "ascunde hide h",
            |a| {
                let s: Vec<ElemId> = a.selected.iter().copied().collect();
                a.apply(Action::Hide(s));
            }
        ),
        c!(
            "Isolate selected (hide unselected)",
            "Visibility",
            "◎",
            "izoleaza isolate i",
            |a| {
                let s: Vec<ElemId> = a.selected.iter().copied().collect();
                a.apply(Action::Isolate(s));
            }
        ),
        c!(
            "Unhide all",
            "Visibility",
            "👁",
            "arata tot show all",
            |a| a.apply(Action::ShowAll)
        ),
        c!(
            "Focus on selection",
            "View",
            "🎯",
            "zoom selectie f",
            |a| {
                let s: Vec<ElemId> = a.selected.iter().copied().collect();
                a.apply(Action::Focus(s));
            }
        ),
        // ---- view
        c!("Fit all", "View", "⛶", "zoom extents tot modelul", |a| {
            let bb = a.scene_aabb();
            let mut t = a.cam;
            t.fit(&bb);
            a.fly_to(t);
        }),
        c!("Home view", "View", "🏠", "acasa home", |a| a.go_home()),
        c!(
            "Perspective / orthographic",
            "View",
            "🔭",
            "ortho perspectiva",
            |a| a.cam.ortho = !a.cam.ortho
        ),
        c!(
            "Path trace image",
            "Render",
            "◎",
            "path trace renderare progresiva cancel export png",
            |a| {
                a.pt.open = true;
            }
        ),
        c!(
            "Visual style: Shaded",
            "View",
            "◆",
            "stil umbrit shaded",
            |a| a.set_visual_style(crate::render::VisualStyle::Shaded)
        ),
        c!(
            "Visual style: Realistic",
            "View",
            "☀",
            "stil realist materiale texturi realistic",
            |a| a.set_visual_style(crate::render::VisualStyle::Realistic)
        ),
        c!(
            "Visual style: Concept",
            "View",
            "✏",
            "stil conceptual alb margini concept hidden line",
            |a| a.set_visual_style(crate::render::VisualStyle::Concept)
        ),
        c!(
            "Visual style: Wireframe",
            "View",
            "▦",
            "stil fir de sarma wireframe",
            |a| a.set_visual_style(crate::render::VisualStyle::Wireframe)
        ),
        c!(
            "Visual style: Hidden line",
            "View",
            "◫",
            "hidden line: suprafete neutre, muchiile ascunse nu se vad",
            |a| a.set_visual_style(crate::render::VisualStyle::Hidden)
        ),
        c!("Theme: Studio", "View", "◆", "tema", |a| a
            .set_theme(Theme::Studio)),
        c!(
            "Theme: Auto (OS)",
            "View",
            "🖥",
            "tema auto operating system light dark",
            |a| a.set_theme_auto()
        ),
        c!("Theme: Dark", "View", "🌙", "tema intunecata", |a| a
            .set_theme(Theme::Dark)),
        c!("Theme: Light", "View", "☀", "tema luminoasa", |a| a
            .set_theme(Theme::Light)),
        c!("Theme: Tokyo Night", "View", "🌃", "tema", |a| a
            .set_theme(Theme::TokyoNight)),
        c!("Theme: Nord", "View", "❄", "tema", |a| a
            .set_theme(Theme::Nord)),
        c!(
            "Theme: High Contrast",
            "View",
            "◐",
            "tema contrast ridicat accessibility",
            |a| a.set_theme(Theme::HighContrast)
        ),
        c!(
            "Ribbon: Full / Compact / Mini",
            "View",
            "≡",
            "ribbon panglica marime",
            |a| {
                a.settings.ribbon_mode = a.settings.ribbon_mode.next();
                a.settings.save();
            }
        ),
        c!(
            "Hide / show all panels (F11)",
            "View",
            "🗔",
            "panouri ecran complet",
            |a| a.settings.layout.hide_all = !a.settings.layout.hide_all
        ),
        // ---- navigation / tools
        c!("Orbit", "Navigate", "🔄", "roteste", |a| {
            a.nav = NavMode::Orbit;
            a.tool = Tool::Select;
        }),
        c!("Pan", "Navigate", "✋", "deplaseaza", |a| a.nav =
            NavMode::Pan),
        c!("Walk", "Navigate", "🚶", "mers plimbare", |a| a.nav =
            NavMode::Walk),
        c!(
            "Measure point to point",
            "Review",
            "📏",
            "masoara distanta",
            |a| a.tool = Tool::Measure(MeasureKind::PointToPoint)
        ),
        c!(
            "Markup (cloud)",
            "Review",
            "✏",
            "redline nor adnotare",
            |a| a.tool = Tool::Redline(crate::markup::RedKind::Cloud)
        ),
        // ---- sections
        c!(
            "Section box around selection",
            "Sections",
            "⬚",
            "sectiune selectie box",
            |a| a.section_to_selection()
        ),
        c!("Section off", "Sections", "✂", "opreste sectiunea", |a| {
            a.section.enabled = false
        }),
        c!(
            "Section cut to DWG / DXF (2D in model)…",
            "Sections",
            "📐",
            "taietura plan autocad dwg dxf export model space",
            |a| {
                a.cad_sheet = false;
                a.request_path(Purpose::ExportSectionCad);
            }
        ),
        c!(
            "Section cut on sheet (DWG)…",
            "Sections",
            "📄",
            "plansa cartus a3 a2 a1 scara dwg",
            |a| {
                a.cad_sheet = true;
                a.request_path(Purpose::ExportSectionCad);
            }
        ),
        c!(
            "Language: Română / English",
            "View",
            "🌐",
            "limba romana engleza interfata language",
            |a| a.toggle_language()
        ),
        c!(
            "Title block & sheet format",
            "Annotation",
            "✏",
            "cartus format a3 a2 a1 a0 scara editare",
            |a| a.title_block_open = true
        ),
        c!(
            "Classification / bSDD",
            "BIM",
            "🏷",
            "clasificare bsdd uniclass omniclass cod etim buildingsmart",
            |a| a.class_open = true
        ),
        c!(
            "Check for updates",
            "Help",
            "⬇",
            "update actualizare versiune noua github",
            |a| a.check_updates(true)
        ),
        c!(
            "DWG overlay (2D drawing over the model)",
            "Annotation",
            "🗺",
            "suprapunere plan dwg dxf 2d",
            |a| a.overlay_open = true
        ),
        c!(
            "Save view template",
            "View",
            "➕",
            "save view template vizibilitate sectiune stil",
            |a| a.save_view_template()
        ),
        c!(
            "Apply view template",
            "View",
            "◫",
            "apply view template manage vizibilitate sectiune stil",
            |a| a.view_templates_open = !a.view_templates_open
        ),
        c!(
            "2D Section Preview (map window)",
            "Annotation",
            "🗺",
            "preview 2d sectiune fereastra mica inainte de export",
            |a| a.sec.preview_open = !a.sec.preview_open
        ),
        c!(
            "Section cut to PDF…",
            "Annotation",
            "📄",
            "sectiune export pdf plansa",
            |a| a.request_path(Purpose::ExportSectionPdf)
        ),
        // ---- panels
        c!("Selection Tree", "Panels", "🌲", "arbore", |a| a
            .open_panel(Panel::Tree)),
        c!("Properties", "Panels", "ℹ", "proprietati", |a| a
            .open_panel(Panel::Properties)),
        c!(
            "Find Items",
            "Panels",
            "🔍",
            "cauta gaseste ctrl+f",
            |a| a.open_panel(Panel::Find)
        ),
        c!("Sets", "Panels", "📋", "seturi", |a| a
            .open_panel(Panel::Sets)),
        c!(
            "Clash Detective",
            "Coordination",
            "⚠",
            "clash coliziuni",
            |a| a.open_panel(Panel::Clash)
        ),
        c!(
            "Model Checker (rules / IDS)",
            "Coordination",
            "✔",
            "verificare reguli ids",
            |a| a.open_panel(Panel::Check)
        ),
        c!("TimeLiner", "Coordination", "📅", "4d planificare", |a| a
            .open_panel(Panel::TimeLiner)),
        c!(
            "Viewpoints & issues",
            "Review",
            "📷",
            "vederi issue",
            |a| a.open_panel(Panel::Viewpoints)
        ),
        c!("Quantification", "Analyze", "📊", "cantitati qto", |a| a
            .open_panel(Panel::Quantities)),
        c!(
            "Compare versions",
            "Analyze",
            "⚖",
            "compara diferente",
            |a| a.open_panel(Panel::Compare)
        ),
        c!(
            "Appearance Profiler",
            "Analyze",
            "🎨",
            "culori dupa proprietate",
            |a| a.open_panel(Panel::Profiler)
        ),
        c!(
            "Scan vs Model (as-built)",
            "Analyze",
            "☁",
            "nor de puncte as built scanare",
            |a| a.asbuilt_open = true
        ),
        c!(
            "Coordinates / move model",
            "Analyze",
            "📐",
            "muta roteste relocare",
            |a| a.open_panel(Panel::Coords)
        ),
        c!(
            "Render & materials",
            "Render",
            "🎬",
            "randare materiale lumina",
            |a| a.open_panel(Panel::Render)
        ),
        c!(
            "Animations (play, export video)",
            "Render",
            "🎞",
            "animatie video orbit record 4d",
            |a| a.open_panel(Panel::Animation)
        ),
        // ---- export / share
        c!("Export IFC4…", "Export", "🏗", "ifc export", |a| {
            a.ifc_selection = false;
            a.request_path(Purpose::ExportIfc);
        }),
        c!(
            "Export glTF / GLB (Blender, Rhino, Twinmotion)…",
            "Export",
            "📦",
            "gltf glb blender rhino twinmotion unreal enscape export",
            |a| {
                a.ifc_selection = !a.selected.is_empty();
                a.request_path(Purpose::ExportGlb);
            }
        ),
        c!(
            "Web viewer (HTML)…",
            "Share",
            "🌐",
            "web html browser",
            |a| {
                a.web_selection = !a.selected.is_empty();
                a.request_path(Purpose::ExportWeb);
            }
        ),
        c!(
            "PDF sheets from viewpoints…",
            "Export",
            "📄",
            "planse pdf",
            |a| a.request_path(Purpose::ExportVpPdf)
        ),
        c!(
            "Viewpoints report (HTML)…",
            "Export",
            "📄",
            "raport",
            |a| a.request_path(Purpose::ExportVpHtml)
        ),
        c!(
            "Viewpoints report (Excel)…",
            "Export",
            "📊",
            "raport excel",
            |a| a.request_path(Purpose::ExportVpXlsx)
        ),
        c!(
            "Workflow",
            "Analyze",
            "🕸",
            "flux noduri workflow grasshopper scripturi",
            |a| a.wf_open = true
        ),
        c!(
            "Assistant review",
            "Analyze",
            "🧭",
            "review asistent propuneri aprobare",
            |a| a.review_open = true
        ),
        c!(
            "Import site notes…",
            "Export",
            "📥",
            "note teren web viewer import",
            |a| a.request_path(Purpose::ImportSiteNotes)
        ),
        c!(
            "Meeting minutes…",
            "Share",
            "📝",
            "minuta sedinta coordonare actiuni word",
            |a| a.request_path(Purpose::ExportMinutes)
        ),
        c!(
            "Handover check",
            "Analyze",
            "✅",
            "predare verificare finala handover",
            |a| a.review_offline("handover", "")
        ),
        c!(
            "Site updates",
            "Share",
            "📥",
            "santier note poze foto site actualizari",
            |a| a.site_open = true
        ),
        c!(
            "Model health (Excel)…",
            "Export",
            "🩺",
            "sanatate model raport excel",
            |a| a.request_path(Purpose::ExportHealthXlsx)
        ),
        c!("Issues to BCF…", "Export", "📤", "bcf issue", |a| a
            .request_path(Purpose::ExportBcf)),
        c!("Import BCF…", "Export", "📥", "bcf import", |a| a
            .request_path(Purpose::ImportBcf)),
        c!(
            "Reference for Revit / AutoCAD…",
            "Share",
            "🔗",
            "mbref referinta",
            |a| a.request_path(Purpose::ExportReference)
        ),
        c!("Render image…", "Render", "🖼", "imagine png", |a| a
            .request_path(Purpose::RenderImage)),
        // ---- coordination
        c!(
            "Live Link: sync selection on / off",
            "Coordination",
            "🔗",
            "revit navisworks sincronizare selectie",
            |a| {
                let on = !a.settings.sync_selection;
                a.set_sync(on);
            }
        ),
        c!(
            "Run model check",
            "Coordination",
            "✔",
            "verifica reguli",
            |a| a.run_check()
        ),
        c!(
            "Import IDS…",
            "Coordination",
            "📥",
            "ids buildingsmart",
            |a| a.request_path(Purpose::ImportCheckRules)
        ),
        c!(
            "Export IDS…",
            "Coordination",
            "📤",
            "ids buildingsmart export cerinte",
            |a| a.request_path(Purpose::ExportIds)
        ),
        c!(
            "Clash matrix (Excel)…",
            "Coordination",
            "▦",
            "matrice clash",
            |a| a.request_path(Purpose::ExportClashMatrix)
        ),
        c!(
            "Import clash rules (Excel)…",
            "Coordination",
            "▦",
            "matrice clash reguli tolerante import excel",
            |a| a.request_path(Purpose::ImportClashRules)
        ),
        // ---- help
        c!(
            "User manual",
            "Help",
            "❓",
            "manual ajutor help documentatie",
            |a| a.manual_open = true
        ),
        c!(
            "Open demo project",
            "Help",
            "🏗",
            "demo exemplu proiect",
            |a| a.open_demo()
        ),
        c!(
            "Autodesk add-ins",
            "Help",
            "🔌",
            "addin add-in revit autocad navisworks plant instalare",
            |a| a.toggle_addins()
        ),
        c!(
            "Open crash log",
            "Help",
            "🐞",
            "crash log eroare diagnostic raport",
            |a| a.open_crash_log()
        ),
        c!(
            "Diagnostics (save and open)",
            "Help",
            "🩺",
            "diagnostic raport sistem versiune suport",
            |a| a.save_diagnostics()
        ),
    ]
}

/// "fuzzy" match: all letters of the query, in order; higher score for whole words / word starts
pub(super) fn fuzzy(q: &str, text: &str) -> Option<i32> {
    if q.is_empty() {
        return Some(0);
    }
    let t = text.to_lowercase();
    let mut score = 0;
    for w in q.split_whitespace() {
        if let Some(p) = t.find(w) {
            score += 100 - (p as i32).min(60)
                + if p == 0 || t.as_bytes().get(p - 1) == Some(&b' ') {
                    40
                } else {
                    0
                };
            continue;
        }
        // subsequence
        let mut it = t.chars();
        let mut gaps = 0;
        for c in w.chars() {
            let mut found = false;
            for x in it.by_ref() {
                if x == c {
                    found = true;
                    break;
                }
                gaps += 1;
            }
            if !found {
                return None;
            }
        }
        score += 30 - gaps.min(29);
    }
    Some(score)
}
