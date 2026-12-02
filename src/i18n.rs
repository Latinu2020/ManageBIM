//! Interface in Romanian / English. The texts in the code are in English; `tr` returns the Romanian translation
//! when the chosen language is RO (ribbon: tabs, groups, buttons, tooltips; panels; the File menu; the status bar).
//! A text without a translation stays in English.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static RO: AtomicBool = AtomicBool::new(false);

pub fn set_romanian(on: bool) {
    RO.store(on, Ordering::Relaxed);
}

pub fn is_romanian() -> bool {
    RO.load(Ordering::Relaxed)
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| PAIRS.iter().copied().collect())
}

/// The text in the chosen language (English = the text received).
pub fn tr(s: &str) -> &str {
    if !is_romanian() {
        return s;
    }
    table().get(s).copied().unwrap_or(s)
}

/// like `tr`, for compound texts: also translates each line separately (multi-line tooltips).
pub fn tr_lines(s: &str) -> String {
    if !is_romanian() {
        return s.to_string();
    }
    if let Some(t) = table().get(s) {
        return t.to_string();
    }
    s.lines().map(tr).collect::<Vec<_>>().join("\n")
}

/// How many texts have a translation (for tests / manual).
pub fn count() -> usize {
    PAIRS.len()
}

/// (English, Romanian)
pub const PAIRS: &[(&str, &str)] = &[
    // Visual script builder (0.28: texts in English, Romanian only here)
    ("1. Pick a ready-made scenario or add steps   2. Choose the values from the lists   3. ▶ Run", "1. Alege un scenariu gata făcut sau adaugă pași   2. Alege valorile din liste   3. ▶ Run"),
    ("ℹ Load a model to see the property lists and the preview.", "ℹ Încarcă un model ca să apară listele de proprietăți și previzualizarea."),
    ("⚠ Nothing will be selected: no match in the model", "⚠ Nu se selectează nimic: nicio potrivire în model"),
    ("👁 Unknown count (property with very many values)", "👁 Număr necunoscut (proprietate cu foarte multe valori)"),
    ("✔ Every element has this property filled in", "✔ Toate elementele au proprietatea completată"),
    ("👁 Written on the elements selected by the steps above", "👁 Se scrie pe elementele selectate de pașii de mai sus"),
    ("No steps yet. Press ➕ Add step or 📋 Templates.", "Niciun pas încă. Apasă ➕ Add step sau 📋 Templates."),
    // ---- tabs
    ("Home", "Acasă"),
    ("Select", "Selecție"),
    ("Viewpoint", "Vederi"),
    ("Review", "Revizie"),
    ("Sections", "Secțiuni"),
    ("Coordination", "Coordonare"),
    ("Analyze", "Analiză"),
    ("Render", "Randare"),
    ("Export", "Export"),
    ("Share", "Partajare"),
    ("View", "Afișare"),
    ("File ", "Fișier "),
    // ---- groups and buttons
    ("About", "Despre"),
    ("Append", "Adaugă"),
    ("Auto-hide", "Ascundere auto"),
    ("Camera", "Cameră"),
    ("Checker", "Verificare"),
    ("Clash", "Coliziuni"),
    ("Clash Reports", "Rapoarte coliziuni"),
    ("Clash Tests", "Teste coliziuni"),
    ("Clear", "Golește"),
    ("Commands", "Comenzi"),
    ("Compare", "Comparare"),
    ("Controls", "Comenzi"),
    ("Coordinates", "Coordonate"),
    ("Cut on Sheet", "Tăietură pe planșă"),
    ("Cut to DWG", "Tăietură în DWG"),
    ("DWG Overlay", "Suprapunere DWG"),
    ("Dark", "Întunecat"),
    ("Data", "Date"),
    ("Display", "Afișare"),
    ("Draw", "Desenează"),
    ("Edit Grids", "Editare axe"),
    ("Edit Levels", "Editare niveluri"),
    ("Enable", "Activează"),
    ("Erase", "Șterge"),
    ("Export .bimc", "Export .bimc"),
    ("Export IFC", "Export IFC"),
    ("Export Lib", "Export bibliotecă"),
    ("Find Items", "Căutare elemente"),
    ("Fit", "Încadrare"),
    ("Fit Section", "Încadrare secțiune"),
    ("Focus", "Focalizare"),
    ("Follow", "Urmărește"),
    ("Grids", "Axe"),
    ("Grids & Levels", "Axe și niveluri"),
    ("Help", "Ajutor"),
    ("Hide", "Ascunde"),
    ("Hide Unsel.", "Ascunde neselect."),
    ("Hide panels", "Ascunde panourile"),
    ("Image", "Imagine"),
    ("Images", "Imagini"),
    ("Import BCF", "Import BCF"),
    ("Import Lib", "Import bibliotecă"),
    ("Import VP", "Import vederi"),
    ("Isolate", "Izolează"),
    ("Issues", "Probleme"),
    ("Level", "Nivel"),
    ("Levels", "Niveluri"),
    ("Light", "Luminos"),
    ("Lighting", "Iluminare"),
    ("List", "Listă"),
    ("Live Link", "Legătură live"),
    ("Manual", "Manual"),
    ("Markup", "Adnotări"),
    ("Materials", "Materiale"),
    ("Measure", "Măsurare"),
    ("Model box", "Cutia modelului"),
    ("Models", "Modele"),
    ("Navigate", "Navigare"),
    ("Navigation Mode", "Mod navigare"),
    ("Open", "Deschide"),
    ("Options", "Opțiuni"),
    ("Options ⏷", "Opțiuni ⏷"),
    ("Orbit", "Orbită"),
    ("Orthographic", "Ortografic"),
    ("Output", "Ieșire"),
    ("PDF Sheets", "Planșe PDF"),
    ("Pan", "Deplasare"),
    ("Path", "Traseu"),
    ("Perspective", "Perspectivă"),
    ("Planes", "Planuri"),
    ("Point Cloud", "Nor de puncte"),
    ("Presentation", "Prezentare"),
    ("Profiler", "Profilare"),
    ("Project", "Proiect"),
    ("Projection", "Proiecție"),
    ("Prop Tree", "Arbore propr."),
    ("Properties", "Proprietăți"),
    ("Publish", "Publicare"),
    ("Quantities", "Cantități"),
    ("Redo", "Refă"),
    ("Reference", "Referință"),
    ("Relocate", "Relocare"),
    ("Reset", "Resetare"),
    ("Same Category", "Aceeași categorie"),
    ("Same Type", "Același tip"),
    ("Save", "Salvează"),
    ("Save View", "Salvează vederea"),
    ("Saved Viewpoints", "Vederi salvate"),
    ("Scan", "Scanare"),
    ("Scan vs Model", "Scanare vs model"),
    ("Scene", "Scenă"),
    ("Schedule", "Planificare"),
    ("Section", "Secțiune"),
    ("Sectioning", "Secționare"),
    ("Select All", "Selectează tot"),
    ("Select Similar", "Selectează similare"),
    ("Select & Search", "Selecție și căutare"),
    ("Selection", "Selecție"),
    ("Set Home", "Setează Acasă"),
    ("Sets", "Seturi"),
    ("Shared Issues", "Probleme partajate"),
    ("Show Mat.", "Arată mat."),
    ("Standard Views", "Vederi standard"),
    ("Start", "Start"),
    ("Refresh", "Reîncarcă"),
    ("Stop", "Oprește"),
    ("Sync", "Sincronizare"),
    ("Sync Selection", "Sincronizare selecție"),
    ("Textures", "Texturi"),
    ("Theme", "Temă"),
    ("Title Block", "Cartuș"),
    ("To Animation", "În animație"),
    ("Tree", "Arbore"),
    ("Undo", "Anulează"),
    ("Unhide", "Reafișează"),
    ("Unhide All", "Reafișează tot"),
    ("Viewpoints", "Vederi"),
    ("Viewpoints & Issues", "Vederi și probleme"),
    ("Visibility", "Vizibilitate"),
    ("Visual Style", "Stil vizual"),
    ("Walk", "Mers"),
    ("Walk Path", "Traseu de mers"),
    ("Web viewer", "Vizualizator web"),
    ("AI connection", "Conexiune AI"),
    ("Allow changes", "Permite modificări"),
    ("Port", "Port"),
    ("Token", "Token"),
    ("Copy", "Copiază"),
    ("Restart", "Repornește"),
    ("Window", "Fereastră"),
    ("Windows", "Ferestre"),
    ("Zoom All", "Zoom tot"),
    ("Zoom to It", "Zoom pe el"),
    ("Language", "Limbă"),
    // ---- panels (title with icon and short name)
    ("🌲 Selection Tree", "🌲 Arbore selecție"),
    ("🔎 Property Tree", "🔎 Arbore proprietăți"),
    ("📋 Sets", "📋 Seturi"),
    ("ℹ Properties", "ℹ Proprietăți"),
    ("🔍 Find Items", "🔍 Căutare elemente"),
    ("⚠ Clash Detective", "⚠ Detectare coliziuni"),
    ("📅 TimeLiner", "📅 TimeLiner (4D)"),
    ("📷 Viewpoints", "📷 Vederi"),
    ("✂ Sectioning", "✂ Secționare"),
    ("📏 Measure", "📏 Măsurare"),
    ("📐 Coordinates", "📐 Coordonate"),
    ("🎬 Render", "🎬 Randare"),
    ("📁 Project", "📁 Proiect"),
    ("🎨 Appearance Profiler", "🎨 Profilare aspect"),
    ("⚖ Compare", "⚖ Comparare"),
    ("📊 Quantification", "📊 Cantități"),
    ("✔ Model Checker", "✔ Verificare model"),
    ("Find", "Căutare"),
    // ---- the File menu and the status bar
    ("New project", "Proiect nou"),
    ("Open…", "Deschide…"),
    ("Save project", "Salvează proiectul"),
    ("Save project as…", "Salvează proiectul ca…"),
    ("Recent", "Recente"),
    ("Application", "Aplicație"),
    ("Settings", "Setări"),
    ("Start page", "Pagina de start"),
    ("Exit", "Ieșire"),
    ("Ready", "Gata"),
    ("Elements", "Elemente"),
    // ---- frequent tooltips
    ("Open a model (replaces the scene)  Ctrl+O", "Deschide un model (înlocuiește scena)  Ctrl+O"),
    ("Append a model to the federated scene", "Adaugă un model în scena federată"),
    ("Go to the Home view (Home key)", "Mergi la vederea Acasă (tasta Home)"),
    ("Light theme", "Temă luminoasă"),
    ("Dark theme", "Temă întunecată"),
    ("Lay a 2D drawing (DWG / DXF) over the model at a level: compare the plan with the model", "Așază un desen 2D (DWG / DXF) peste model la un nivel: compari planul cu modelul"),
    ("(not available now)", "(indisponibil acum)"),
    ("📂 Open Model…  (Ctrl+O)", "📂 Deschide model…  (Ctrl+O)"),
    ("➕ Append Model…", "➕ Adaugă model…"),
    ("⟳ Refresh Changed Models  (F5)", "⟳ Reîncarcă modelele modificate  (F5)"),
    ("⟳ Reload All Models  (Ctrl+F5)", "⟳ Reîncarcă toate modelele  (Ctrl+F5)"),
    ("📁 Open Project (.bimr)…", "📁 Deschide proiect (.bimr)…"),
    ("💾 Save Project  (Ctrl+S)", "💾 Salvează proiectul  (Ctrl+S)"),
    ("Save Project As…", "Salvează proiectul ca…"),
    ("Clear list", "Golește lista"),
    ("📦 Export Model Cache (.bimc)", "📦 Export cache model (.bimc)"),
    ("New Project (close all)", "Proiect nou (închide tot)"),
    ("📦 Publish .bimd…  (project + models in one file)", "📦 Publică .bimd…  (proiect + modele într-un fișier)"),
    ("🏠 Start Page", "🏠 Pagina de start"),
    ("🌐 Română / English", "🌐 English / Română"),
    ("Interface language: English / Română", "Limba interfeței: English / Română"),
    // ---- path trace (progress / ETA / completion)
    ("Path trace FINISHED", "Path trace GATA"),
    ("Export PNG is ready", "Export PNG este disponibil"),
    ("samples", "mostre"),
    ("Preparing scene / first sample", "Pregătire scenă / prima mostră"),
    ("No image - the render ended before the first sample. Try CPU or a lower resolution.", "Nicio imagine - randarea s-a încheiat înainte de prima mostră. Încearcă CPU sau o rezoluție mai mică."),
    ("Finished", "Terminat"),
    ("left", "rămase"),
    ("Ready - press Export PNG to save the image.", "Gata — apasă Export PNG pentru a salva imaginea."),
    ("Cut View", "Vedere tăietură"),
    // ---- sections / other new functions
    ("Current section", "Secțiunea curentă"),
    ("Front", "Față"),
    ("Back", "Spate"),
    ("Left", "Stânga"),
    ("Right", "Dreapta"),
    ("Top", "Sus"),
    ("Bottom", "Jos"),
    // ---- close confirmation and notifications
    ("Close ManageBIM?", "Închizi ManageBIM?"),
    ("Do you want to close the application?", "Vrei să închizi aplicația?"),
    ("The project is saved only if you choose Save and close (autosave keeps a recovery copy).", "Proiectul se salvează doar dacă alegi Salvează și închide (autosalvarea păstrează o copie de recuperare)."),
    ("💾 Save and close", "💾 Salvează și închide"),
    ("Close without saving", "Închide fără salvare"),
    ("Cancel", "Anulează"),
    // ---- welcome dialog
    ("Welcome to ManageBIM!", "Bine ați venit în ManageBIM!"),
    ("A native BIM viewer for IFC, DWG, NWD, Revit and Navisworks models.", "Un vizualizator BIM nativ pentru modele IFC, DWG, NWD, Revit și Navisworks."),
    ("Essential shortcuts", "Scurtături esențiale"),
    ("Command Palette — search any command", "Paleta de comenzi — caută orice comandă"),
    ("Open Model", "Deschide Model"),
    ("Save Project", "Salvează Proiectul"),
    ("Undo / Redo view (selection, camera, section)", "Anulează / Refacă vizualizarea (seleție, cameră, secțiune)"),
    ("All keyboard shortcuts", "Toate scurtăturile de la tastatură"),
    ("Refresh / Reload all models", "Reîmprospătează / Reîncarcă toate modelele"),
    ("Open Settings", "Deschide Setările"),
    // ---- recently closed panels
    ("Recently closed", "Închise recent"),
    // ---- shortcuts (the four texts above are shared with the welcome dialog)
    ("Search settings…", "Caută setările…"),
    ("Type to filter sections and options", "Scrie pentru a filtra secțiunile și opțiunile"),
    // ---- workspace presets
    ("Save and restore the whole panel arrangement (Coordination, Modeling, Presentation, 4D…).", "Salvează și restaurează întreaga aranjare a panourilor (Coordonare, Modelare, Prezentare, 4D…)."),
    ("Restore", "Restaurează"),
    ("saved", "salvat"),
    ("empty", "gol"),
    // ---- colour-blind palette
    ("Colour-blind safe clash colours", "Culori clash sigure pentru daltonism"),
    // ---- 0.30.18: Dashboard, Clash Map, MCP, Find Items, Settings, notifications (were in English in RO mode)
    ("Activity", "Activitate"),
    ("Blocked: Allow changes is off", "Blocat: „Permite modificări” este oprit"),
    ("Change the configurable ones in Settings › Keyboard.", "Pe cele configurabile le schimbi în Setări › Tastatură."),
    ("Copy all", "Copiază tot"),
    ("Dashboard", "Dashboard"),
    ("Denoising…", "Curățare zgomot…"),
    ("Describe it: ducts level 2 · walls, EI60 · valves cs150", "Descrie: tubulatură nivel 2 · pereți, EI60 · vane cs150"),
    ("Enable server", "Pornește serverul"),
    ("Endpoint", "Adresă (endpoint)"),
    ("Error", "Eroare"),
    ("Export the dashboard as a PDF report (A4)", "Exportă dashboard-ul ca raport PDF (A4)"),
    ("Export the dashboard as a Word report (.docx)", "Exportă dashboard-ul ca raport Word (.docx)"),
    ("Filter…", "Filtru…"),
    ("Focus Left / Right / Bottom / Properties panel", "Focus pe panoul Stânga / Dreapta / Jos / Proprietăți"),
    ("Got it", "Am înțeles"),
    ("Home view / Fit all in view", "Vedere inițială / Încadrează tot"),
    ("How to fix (suggestions):", "Cum poți rezolva (sugestii):"),
    ("Ignore in", "Ignoră în"),
    ("Keyboard shortcuts", "Scurtături de tastatură"),
    ("Let AI assistants read and drive the open model.", "Permite asistenților AI să citească și să controleze modelul deschis."),
    ("Model Context Protocol server", "Server Model Context Protocol"),
    ("Name", "Nume"),
    ("New token - clients using the old token must be updated", "Token nou - clienții care folosesc tokenul vechi trebuie actualizați"),
    ("No clash tests yet.", "Încă nu există teste de clash."),
    ("No conditions yet.", "Încă nu există condiții."),
    ("No levels.", "Fără niveluri."),
    ("No messages yet.", "Încă nu există mesaje."),
    ("No open clashes.", "Niciun clash deschis."),
    ("Not for a clash test", "Nu pentru un test de clash"),
    ("Not found in the model:", "Nu a fost găsit în model:"),
    ("Not run in this session - Analyze › Checker.", "Nerulat în această sesiune - Analiză › Verificare."),
    ("Notifications", "Notificări"),
    ("Of the current clash test", "Din testul de clash curent"),
    ("Off", "Oprit"),
    ("Only this computer (127.0.0.1) can connect", "Se poate conecta doar acest calculator (127.0.0.1)"),
    ("Open Clash Detective", "Deschide Clash Detective"),
    ("Open Viewpoints", "Deschide punctele de vedere"),
    ("Open clashes, Critical first, then the deepest penetration. Click a row to zoom to it.", "Clash-uri deschise: întâi cele critice, apoi cele mai adânci. Clic pe un rând pentru zoom."),
    ("PDF", "PDF"),
    ("Path Trace", "Path Trace"),
    ("Pick a property on the left, then tick its values. Values of one property = OR; different properties = AND.", "Alege o proprietate în stânga, apoi bifează valorile ei. Valorile aceleiași proprietăți = SAU; proprietăți diferite = ȘI."),
    ("Property", "Proprietate"),
    ("Running", "Rulează"),
    ("Save & exclude", "Salvează și exclude"),
    ("Save & exclude from clash test ⏷", "Salvează și exclude din testul de clash ⏷"),
    ("Save as Selection A", "Salvează ca Selecția A"),
    ("Save as Selection B", "Salvează ca Selecția B"),
    ("Save search set", "Salvează setul de căutare"),
    ("Save this material as a MaterialX file (.mtlx) with its texture maps copied next to it - for another computer, a colleague or Blender / Maya / Houdini / Omniverse", "Salvează materialul ca fișier MaterialX (.mtlx), cu texturile copiate lângă el - pentru alt calculator, un coleg sau Blender / Maya / Houdini / Omniverse"),
    ("Saved with the project; updates itself when the models change", "Salvat cu proiectul; se actualizează singur când se schimbă modelele"),
    ("Server is off", "Serverul este oprit"),
    ("Show / hide", "Arată / ascunde"),
    ("Smart set", "Set inteligent"),
    ("Stop loading this file", "Oprește încărcarea acestui fișier"),
    ("The selected items share", "Elementele selectate au în comun"),
    ("Turn on the server above before connecting.", "Pornește serverul de mai sus înainte de conectare."),
    ("Welcome to ManageBIM", "Bun venit în ManageBIM"),
    ("Word", "Word"),
    ("You can change these in Settings › Keyboard shortcuts.", "Le poți schimba în Setări › Scurtături de tastatură."),
    ("items", "elemente"),
    ("last client", "ultimul client"),
    ("no client connected yet", "încă nu s-a conectat niciun client"),
    ("open", "deschise"),
    ("requests", "cereri"),
    ("tick what the items share below (type, system, level…), then", "bifează mai jos ce au elementele în comun (tip, sistem, nivel…), apoi"),
    ("viewpoints", "puncte de vedere"),
    ("⚙ Settings…", "⚙ Setări…"),
    ("💾 Save as file…", "💾 Salvează ca fișier…"),
    ("Project health", "Starea proiectului"),
    ("Clashes resolved", "Clash-uri rezolvate"),
    ("Critical open", "Critice deschise"),
    ("Open clashes", "Clash-uri deschise"),
    ("Open issues", "Probleme deschise"),
    ("Check errors", "Erori de verificare"),
    ("4D tasks", "Activități 4D"),
    ("Clash Detective", "Clash Detective"),
    ("Viewpoints & issues", "Puncte de vedere și probleme"),
    ("Model Checker", "Verificare model"),
    ("Categories", "Categorii"),
    ("Priority clashes", "Clash-uri prioritare"),
    ("Open by responsible", "Deschise pe responsabil"),
    ("Open by location", "Deschise pe locație"),
    ("Open by models", "Deschise pe modele"),
    ("Test", "Test"),
    ("Type", "Tip"),
    ("Results", "Rezultate"),
    ("By status", "Pe stare"),
    ("Severity", "Severitate"),
    ("Depth", "Adâncime"),
    ("Item A", "Elementul A"),
    ("Item B", "Elementul B"),
    ("Location", "Locație"),
    ("Assigned", "Atribuit"),
    ("Status", "Stare"),
    ("Priority", "Prioritate"),
    ("Assigned to", "Atribuit lui"),
    ("Model", "Model"),
    ("Format", "Format"),
    ("Triangles", "Triunghiuri"),
    ("Points", "Puncte"),
    ("New", "Nou"),
    ("Active", "Activ"),
    ("Reviewed", "Revizuit"),
    ("Approved", "Aprobat"),
    ("Resolved", "Rezolvat"),
];

#[cfg(test)]
mod coverage_tests {
    /// Every literal text the interface passes to `tr` / `tr_lines` must have a Romanian entry,
    /// otherwise it silently stays in English in RO mode. (Texts passed through variables - the
    /// Dashboard titles and columns - are in the table too; add new ones there.)
    #[test]
    fn every_interface_text_has_a_romanian_translation() {
        let keys: std::collections::HashSet<&str> = super::PAIRS.iter().map(|p| p.0).collect();
        let re_call = ["tr(\"", "tr_lines(\""];
        let mut missing = Vec::new();
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                    continue;
                }
                if p.extension().is_none_or(|x| x != "rs") || p.ends_with("i18n.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap();
                for call in re_call {
                    let mut rest = text.as_str();
                    while let Some(i) = rest.find(call) {
                        // a call of tr itself, not e.g. "attr(" or "str("
                        let before = rest[..i].chars().last();
                        rest = &rest[i + call.len()..];
                        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                            continue;
                        }
                        let Some(end) = rest.find('"') else { break };
                        let lit = &rest[..end];
                        if !lit.contains('\\') && !keys.contains(lit) {
                            missing.push(format!(
                                "{}: {lit}",
                                p.file_name().unwrap().to_string_lossy()
                            ));
                        }
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "texts without a Romanian translation in src/i18n.rs:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn no_duplicate_keys() {
        let mut seen = std::collections::HashSet::new();
        let dups: Vec<&str> = super::PAIRS
            .iter()
            .map(|p| p.0)
            .filter(|k| !seen.insert(*k))
            .collect();
        assert!(dups.is_empty(), "duplicate keys: {dups:?}");
    }
}
