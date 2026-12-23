//! The built-in manual (F1): the chapters and the page that matches the active ribbon tab.

use super::*;

/// Manual chapters: (icon, title, text). Rows starting with "- " are lists,
/// those starting with "# " are subtitles, "> " = tip.
const MANUAL: [(&str, &str, &str); 14] = [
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
- Clash matrix: every pair of sets, disciplines or models with its clashes; right-click runs only that pair; set its type and tolerance, import the rules from Excel.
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

/// The same chapters in Romanian: the same order and the same kinds of rows (a test checks it).
const MANUAL_RO: [(&str, &str); 14] = [
    ("Primii pași", "ManageBIM deschide IFC, Revit (prin add-in), Navisworks NWD / NWC, DWG / DXF, STEP, glTF, FBX, OBJ, nori de puncte E57 / LAS și altele.
# Începutul
- Pagina de start: Proiect nou, Deschide (un model sau un proiect .bimr) sau un fișier recent.
- Adaugă (Acasă › Adaugă) pune mai multe modele în același proiect: arhitectură, structură, instalații, nori de puncte.
- Salvează (Ctrl+S) scrie un proiect .bimr: modele, vederi, seturi, teste de coliziune, reguli, materiale. Publicare (.bimd) pune totul într-un singur fișier de trimis.
- Ajutor › Demo încarcă Block A (arhitectură + structură, instalații și un grafic 4D), ca să încerci totul.
# Zece minute cu proiectul demo
- Ajutor › Demo. Rotești trăgând cu butonul stâng, deplasezi trăgând cu butonul din mijloc, dublu clic pe un element ca să te apropii de el.
- Dă clic pe un perete sau pe o tubulatură și citește-i proprietățile. Ascunde-l cu H, adu totul înapoi cu Reafișează tot.
- Bara de stare › Nivel: taie modelul la un nivel, apoi Toate nivelurile.
- Ctrl+K, scrie clash: adaugă un test, arhitectură față de instalații, rulează-l, dă clic pe un rezultat ca să vezi cele două elemente.
- Ctrl+K, scrie viewpoint: salvează ce vezi, cu o notă; asta ajunge într-un raport BCF.
- Ctrl+K, scrie timeliner: redă graficul 4D al proiectului demo.
- Salvează (Ctrl+S) păstrează testele, vederile și seturile într-un proiect .bimr.
> Ctrl+K deschide paleta de comenzi: scrie ce vrei (\"clash\", \"section\", \"pdf\") sau numele unui element și apasă Enter."),
    ("Navigare", "# Mouse
- Tragi cu butonul stâng: rotire în jurul punctului de sub cursor.
- Tragi cu butonul din mijloc sau Shift + butonul stâng: deplasare. Rotița: apropiere spre cursor.
- Dublu clic pe un element: apropiere de el. Tasta Home: vederea inițială. F: încadrează selecția.
# Mers
- Modul Mers (bara de jos): tragi în sus = înainte, lateral = întoarcere; merg și W A S D. Desenează un traseu de mers și redă-l.
# ViewCube și proiecție
- Clic pe o față / muchie / colț al cubului pentru vederile standard. Persp / Orto schimbă proiecția.
> În modelele mari obiectele mici sunt ascunse cât timp te miști (LOD adaptiv) și revin când camera se oprește."),
    ("Selecție și vizibilitate", "- Clic selectează, Ctrl+clic adaugă / scoate. Fereastră: tragi de la stânga la dreapta = în interior, de la dreapta la stânga = atinge.
- Selecție › Același tip (Ctrl+Shift+A) selectează toate elementele vizibile de același tip; Aceeași categorie ia toată categoria.
- Ascunde (H), Ascunde neselectate (I), Reafișează tot. Pictogramele cu ochi din Arborele de selecție ascund grupuri.
- Căutare elemente: condiții puse una lângă alta (Level = 2, Type = Wall...), Găsește tot; le salvezi ca set de căutare (Seturi).
- Arbore de selecție: grupezi după orice proprietate (Grupare după), cauți în model, dublu clic ca să te apropii."),
    ("Stiluri vizuale și aspect", "- Stilul vizual (fila Afișare sau Ctrl+K): Realist (materiale, texturi, reflexii), Umbrit (culorile din fișier), Concept (machetă albă cu muchii puternice), Muchii (doar conturul).
- Randare › Muchii și Umbre de contact reglează contururile fine și umbrele moi.
- Profilare aspect colorează modelul după orice proprietate (nivel, sistem, rezistență la foc...).
- Materiale: bibliotecă, pachete PBR (.zip de pe freepbr.com, ambientCG...), salvate în biblioteca ta pentru toate proiectele.
- Teme: Studio, Întunecat, Luminos, Tokyo Night, Nord (butonul din dreapta sus). Banda are trei mărimi: Completă, Compactă, Mini."),
    ("Secțiuni și niveluri", "- Bara de stare › Nivel: alege un nivel ca să tai modelul la acel nivel (vedere în plan), Toate nivelurile ca să oprești tăietura.
- Fila Secțiuni: casetă de secțiune în jurul selecției (Încadrare secțiune), Cutia modelului cu săgeți de întindere, plane de secțiune.
- Tăietură în DWG: tăietura secțiunii curente ca linii 2D pe o planșă A3 cu cartuș, la o scară standard (1:50 / 1:100 / 1:200), câte un strat pentru fiecare tip de element. DWG (AutoCAD 2018) este scris direct, fără alt program; există și DXF.
- Axe și niveluri: din IFC, din DWG / DXF sau create în aplicație; pozițiile coliziunilor le folosesc (C-4 / Level 2)."),
    ("Măsurare și relocare", "- Măsurare: de la punct la punct, în lanț, unghi, arie; se prinde de colțuri, mijlocuri și muchii. Unitățile m / mm sunt în bara de stare.
- Relocare (fila Analiză): muți, rotești și aliniezi modele sau elemente - dintr-un punct în altul, de-a lungul unei muchii, pe o suprafață.
- Coordonate: coordonate comune / origine, anularea mutărilor."),
    ("Clash Detective", "- Adaugă un test: selecția A față de selecția B (modele, seturi, tipuri), coliziune fizică sau distanță minimă, cu o toleranță.
- Rulare: rezultate grupate după nivel, poziția pe axe, element sau tip; starea Nou / Activ / Revizuit / Aprobat / Rezolvat se păstrează între rulări.
- Matricea coliziunilor: fiecare pereche de seturi, discipline sau modele, cu coliziunile ei; clic dreapta rulează doar perechea; îi stabilești tipul și toleranța, imporți regulile din Excel.
- Rapoarte: HTML, CSV, BCF (Revit, ACC, Solibri, BIMcollab), XML cu vederi pentru Navisworks."),
    ("Verificare model (reguli și IDS)", "- O regulă = la ce elemente se aplică (tip, proprietate, atribut) + ce trebuie să aibă (proprietate prezentă, valoare exactă, listă, /șablon/, interval 10..20, opțional sau interzis).
- Importă fișiere buildingSMART IDS 1.0; pornește de la regulile de început; salvează regulile ca .mbrules (se salvează și în proiect).
- Verifică: trecut / picat pentru fiecare regulă, elementele picate cu motivul, Selectează / Izolează, rapoarte Excel și BCF."),
    ("Live Link cu Revit și Navisworks", "- În ManageBIM: Selecție › Legătură live › Sincronizare selecție.
- În Revit: fila ManageBIM › Sync Selection. În Navisworks: Tool Add-ins › Sync Selection.
- Selectezi într-un program și aceleași elemente sunt selectate (și încadrate) în celelalte. Elementele se potrivesc după UniqueId / IFC GUID, deci modelul din ManageBIM trebuie să vină din același model Revit (Send / Export BIMC sau IFC-ul lui).
- Referință în Revit / AutoCAD / Plant 3D: Partajare › Referință (Revit / CAD) aduce modelul din ManageBIM în programul de proiectare ca geometrie de referință ușoară (Load / Reload / Unload)."),
    ("Nori de puncte și situația construită", "- Deschide sau adaugă scanări E57 / LAS; mărimea punctelor și densitatea sunt în Randare.
- Analiză › Scanare vs model: fiecare element vizibil este eșantionat pe suprafață și comparat cu scanarea: Construit, Parțial, Lipsă sau Nescanat, cu culori pe model, Selectează / Izolează și un raport Excel.
> Fețele ascunse (spatele, interiorul) nu sunt scanate niciodată, de aceea pragul pentru 'Construit' este mic intenționat (30 %)."),
    ("TimeLiner (4D) și cantități", "- TimeLiner: activități cu date, legate de seturi sau selecții; import / export CSV; simulare cu cursor de dată și export video.
- Cantități: număr, volume, arii și lungimi grupate după orice proprietate, cu export în Excel și șabloane.
- Comparare: două versiuni ale unui model - elemente adăugate, șterse, mutate și modificate."),
    ("Vederi, probleme și adnotări", "- Salvezi vederi cu camera, secțiunea, elementele ascunse și adnotările (nori de revizie, săgeți, text).
- Probleme: stare, prioritate, responsabil, comentarii; dosar comun de probleme pentru echipă (rețea / SharePoint).
- Rapoarte: HTML, Excel, BCF și Planșe PDF - o planșă A3 pentru fiecare vedere, cu imaginea, descrierea, comentariile și un cartuș."),
    ("Export și partajare", "- Export IFC4 al elementelor vizibile sau al selecției (geometrie, culori, niveluri, GUID-uri, toate proprietățile).
- Vizualizator web: un singur fișier .html cu modelul, arborele, căutarea, proprietățile, ascundere / izolare și X-ray - se deschide fără internet în orice browser.
- .bimd: tot proiectul într-un singur fișier. XML Navisworks (vederi, seturi, teste de coliziune), BCF, Excel / CSV, imagini și video."),
    ("Scurtături de tastatură", "- Ctrl+K: paleta de comenzi        Ctrl+F: Căutare elemente
- Ctrl+O: deschide        Ctrl+S: salvează        F5: reîncarcă modelele modificate
- Ctrl+A: selectează tot        Ctrl+Shift+A: selectează același tip        Esc: golește / anulează
- H: ascunde        I: ascunde neselectate        F: încadrează        Home: vederea inițială
- W A S D / săgeți: mers        PgUp / PgDn: nivelul de deasupra / de dedesubt        F11: ascunde toate panourile"),
];

/// The chapters in the language of the interface: (icon, title, text).
pub(super) fn manual() -> [(&'static str, &'static str, &'static str); 14] {
    if !crate::i18n::is_romanian() {
        return MANUAL;
    }
    std::array::from_fn(|i| (MANUAL[i].0, MANUAL_RO[i].0, MANUAL_RO[i].1))
}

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

#[cfg(test)]
mod tests {
    use super::{MANUAL, MANUAL_RO};

    #[test]
    fn the_romanian_manual_has_the_same_rows() {
        for ((_, title, en), (title_ro, ro)) in MANUAL.iter().zip(&MANUAL_RO) {
            let kinds = |s: &str| s.lines().map(|l| l.chars().next().filter(|c| "-#>".contains(*c))).collect::<Vec<_>>();
            assert_eq!(kinds(en), kinds(ro), "{title} / {title_ro}");
            assert_ne!(en, ro);
        }
    }
}
