# ManageBIM roadmap

What is planned next. What is already done is in the [changelog](CHANGELOG.md); the features are described in the [README](README.md).
Priorities change with user feedback: bug reports and requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues).

## First: before the stable 0.31.0

Nothing else comes before this list. 0.31.0 stays a release candidate until every box is ticked.

**Bugs found in the reviews of 0.31.0-rc4 and rc5.**

- [x] **1. Saving while models load empties the `.bimd`.** Ctrl+S or *Save and close* before every model has loaded writes the file without the missing models, the viewpoints and the clash tests. Fix: refuse to save while loading, disable *Save and close*, keep the previous file as `.bimd.bak` (also covers a model that failed to load). `.bimr` has the same weakness (it does keep a `.bak`).
- [x] **2. *Save and close* during a running publish loses the last changes.** The second save is ignored and the window closes after the older one. Fix: wait for the running publish, then save again; the same for "save first" before opening another project.
- [x] **3. A slow `.bimd` open replaces a project opened in the meantime.** Fix: ignore an open job that is no longer current.
- [x] **4. Ctrl+S and other Save commands went around the guard of bug 1**; *Save and close* closed the window after a failed save; the kept `.bimd` could be overwritten or lost; a model that did not load was dropped from the project on save.
- [x] **5. The Linux test run fails, so rc4 has no AppImage.** Fixed in the test; to be confirmed by the next run on GitHub.
- [x] **6. IFC elements are missing.** One triangle without area drops the whole element, without a warning (about 1500 elements in `FOJAB_Landsarkivet.ifc`, 247 in `NBU_MedicalClinic_Arch.ifc`). Fix: skip only that triangle.
- [x] **7. An IFC with many openings takes all the memory** (`FOJAB_Landsarkivet.ifc` froze). Fixed and tested; goes into the next installer.

**Look** (agreed on the mockup, 2026-12-10; the buttons keep their place and what they do)

- [x] Cleaner ribbon: larger icons that keep their colours, without badges behind them; the cards stay, all of the same height and without shadow.
- [x] New view cube: dark faces, bevelled corners, the top face in the accent colour, a plain disc under it.
- [x] Screenshots on the light and dark themes approved before the installer is built.

**Checks on the installed application** (on the release candidate that contains the fixes)

- [ ] Install on a clean user and over 0.30.26; settings and recent files are kept; uninstall works.
- [ ] `.bimd`: publish, open, change, Save, close, reopen; Save and close; opened on a second computer without the source files.
- [ ] `.bimr`: save, reopen, autosave recovery after the process is ended.
- [ ] Real models, small to very large: IFC, RVT, DWG / DXF, NWD, E57, STEP, FCStd - load time and memory compared with 0.30.26.
- [ ] Drawings: the new AutoCAD colours in 3D and rotated texts in the 2D window.
- [ ] Clash detection, Dashboard, PDF / Word / Excel / BCF exports open in their programs.
- [ ] Add-ins in Revit, Navisworks and AutoCAD / Plant 3D: send, issues back, Live Link.
- [ ] In-app update from the previous release candidate (checksum verified).
- [x] The release run on GitHub is green on Windows, Linux and FreeBSD (v0.31.0-rc5, 2026-12-10). Still to do by hand: start every package.
- [x] Decided 2026-12-10: 0.31.0 is published unsigned (Windows SmartScreen will warn). Signing as a private person is looked at after the release; see *Code signing* below.

**Security** (before the stable tag)

- [ ] `cargo deny check` (advisories, licences, sources) passes on the release commit; no known-vulnerable dependency is left.
- [ ] Files from outside (damaged IFC / E57 / LAZ / DWG / `.bimd`) are rejected without a crash or a huge allocation: the fuzz and budget tests pass.
- [x] The updater accepts only a package with a matching `.sha256` (`src/update.rs`); the MCP server listens on 127.0.0.1 only and the add-ins open no port (checked in the sources, 2026-12-10).
- [ ] No secret or personal path in the release assets or the repository. (Sources and history checked on 2026-12-10: none. Still to check on the installer files themselves.)

**Maintenance** (before the stable tag)

- [ ] CI is green on every job (done, rc5) - still to check: `tools\release.ps1` runs from a clean checkout.
- [ ] `CHANGELOG.md`, `README.md`, `docs\BUILDING.md` and `ROADMAP.md` match the released version; no dead links.
- [x] Clippy baseline 0 and rustfmt clean; every ignored test has its reason written next to it (checked 2026-12-10).
- [x] The way back is written: how to go back to 0.30.26 and where the old installers are.

## Current release - 0.32.2

Design & polish: OS-following theme, density, frequency-sorted palette, shortcut sheet, task layouts, accessibility, user tabs → IFC PropertySets and a DWG/DXF layer filter; the complete single-file installer carries OpenCascade, the PBR library, OIDN, Mesa and all three add-in installers (unsigned build - code signing needs a certificate). Before it: 0.30.25 / 0.30.26 (application bar, direct `.rvt` reading, editable levels and grids, 19 workflow nodes, LandXML, background loading) and 0.30.24:

Models far from the origin (a stray-element warning, *File coordinates*, and 64-bit readers and writers), comments and the status of every issue at once from Revit, and the project's own rules in the model health score with a history chart and a comparison between two projects. Before it: OpenCascade in its own process (a damaged STEP / DWG solid cannot close the application) and in every build, the material, mass and attributes of STEP parts and the XDATA of DWG objects, Sets → IFC, and an IFC export and IDS checker verified against the standards. Before it: workflows (a node editor with lists from the model and a Selection node) and a path trace Cancel that stops at once. Before it: assistant-guided review (with an AI assistant, or offline with the rules of the application), model health, the issue round trip with Revit
and Navisworks, a dynamic Dashboard, Revit Levels and Walk path, point clouds as a contour in the 2D section, and a web viewer with the issues and
viewpoints for the site. Before it: very large models, Navisworks Send selection, streamed point clouds.

## Next

In this order (decided with the users, 2026-12-02; OpenCascade put first on 2026-12-03; the check of several drawings put first on 2026-12-03):

0. **Several 2D / 3D drawings and models at different positions** - verified in 0.31.0: opening several DWG/DXF drawings and models at different positions (also far apart, in other coordinate systems), selecting elements of each kind (lines, texts, blocks, solids) in the tree and with the mouse, focus / zoom to selection / properties work for all of them; MCP test script run against `Snowdon Towers Sample Structural.rvt` + `AutoCAD2DSamples2/3/5.dwg`, all focus/zoom/property checks passed. **Bring into 3D** from the 2D preview now imports all layers directly (layer dialog only when opening a drawing normally, not when bringing into 3D); the 2D preview window resizes vertically.
0a. **Fast Navisworks conversion for very large models** (asked 2026-12-10; after 0.31.0). The export through Navisworks is bound by the triangles that pass through COM one by one (~550 000 / s: `BCP-FM.nwd`, 660 M triangles, about 20 minutes), while ManageBIM then loads only ~29 M of them. To measure first, then choose: (a) simplify large elements and skip details far below the model size while exporting; (b) two or three Navisworks instances, each exporting part of the tree; (c) keep *Send selection* as the quick way in. Not measured yet: on the development PC Navisworks 2025 started through Automation closes after about 8 seconds (exit code 4, with and without the add-ins; DCOM 10010) while it opens normally by hand - to be solved first (probably the Autodesk licence / sign-in). Also needed: an `.nwc` sample to test the NWC converter.
0a2. **The wait at 99 % and the memory of very large models** (asked 2026-12-11). **The wait: done in 0.32.1** - the 99 % step of `BCP-FM.nwd` took 50-63 s, nearly all of it in the removal of near-duplicate properties; it takes 3.7 s now. **Left: the memory** - the read itself peaks at about 11.7 GB (measured with `examples/nwd_info.rs`). Before: opening `BCP-FM.nwd` (1.3 GB, 728,601 elements) waits at 99 % at the end, and the application reaches about 20 GB of memory, more than the 16 GB of the test PC, so Windows also uses the disk. Most likely it is the preparation of the model for display after it is read; not measured yet. First: time and memory of each step after the read, then lower the peak and show what is being done instead of 99 %.
0b. **Maintenance from the audit** (`docs/audit/AUDIT-0.30.23.md`, 2026-12-03), in this order. Done already: ODA File Converter removed, the old DXF text reader removed (DWG / DXF are read only with the built-in reader), the DWG opener, the drawing-units table and the MTEXT clean-up merged into one each.
   1. Safety: a `.bimd` file must not be able to write outside its folder (absolute paths in the model list); the OpenCascade workers must close with the application (Windows Job Object, and the worker stops when its parent is gone - an orphaned worker was seen); `nwd2bimc` stopped by Cancel; the updater checks the signature / hash of the installer it downloads; a depth limit in the STEP / IFC parser (a damaged file must not overflow the stack). Done in 0.30.24: the `.bimd` paths (absolute, `..`, drive / UNC rejected), the Job Object, `nwd2bimc` killed on Cancel, the parser depth limit. Done in 0.31.0-rc3: the updater installs nothing without the SHA-256 published with the release (it was skipped when the checksum was missing, the `sha256sum` format was rejected and the release pipeline published none - now CI and `make-setup.ps1` write `ManageBIM-Setup-<v>.exe.sha256`); `nwd2bimc` already had a time limit (1 hour, the process is ended). Still to do: an Authenticode signature check, once the installer is signed.
   2. The grids and DWG overlays read through DXF text on the UI thread: replace them with the 2D reader (`cad2d`), in the background - removes the rest of the DXF text code and the second reading of every DWG (cut-plane marker). Done in 0.31.0-rc3: `cad_lines`, `grids_from_cad` and the overlay reader now work on the `acadrust` document directly; the cut-plane marker found by the 2D/3D reader is stored in the model's info and is never read again; the DXF-text helpers (`dxf_text_of`, `dxf_doc`, `dxf_pairs`, `dxf_entities`, `Ent`) are removed. Overlays also cover the same entities as the 2D view (splines, closed polylines, blocks with arrays), not only a handful, and skip layers that are off and paper space - on `AutoCAD2DSamples5.dwg` the line count goes from 55 k to 618 k and the bounds fit the whole plan instead of just the title block. Overlay and grid import now run on a background thread (`start_cad_import` + `cad_import_step`): the UI stays responsive while the drawing opens, like the main DWG loader (0.30.26).
   3. The `.bimc` cache trusted on the date alone: add the source size and the reader version. **Done in 0.30.24.**
   4. Duplicates still left: XML escape (5 copies), STEP string escaping (2, different output), the curl wrappers (3), the ZIP reader / writer in unrelated files, the CAD text drawing (2D window and 3D view), the approximate colour palette (one palette for 2D and 3D - changes some colours). Done in 0.31.0-rc3 (only the CSV item): all four CSV parsers (`ifc_map` read byte by byte and broke on diacritics, `timeline` split by `split(';')` without quoted names, `classification` had its own, `tables::csv_rows` was correct but separate) replaced by a shared RFC 4180 reader in `crate::csv`. **Done in 0.31.0-rc4:** the rest of the list.
   5. Large files in memory: `.bimd` publish / open on the UI thread (up to 4 GB), E57 read whole; FCStd starts one OpenCascade process per object. **Done in 0.31.0-rc4** (the `.bimd` work was already on a thread, with a Save bug fixed here). Left: E57 still keeps the point streams of one scan in memory while it decodes them.
   6. Tidy-up: the dev tools built with the application (`export_icon`, `make_gif`, `gen_pbr_library`) moved to `tools/`; the examples without references reviewed; THIRD_PARTY.md completed (acadrust source link, BSL-1.0 / IJG / UFL crates) and the cargo-deny list; the DWG tests that pass silently when their sample files are missing; the full test suite on Windows for every push. **Done in 0.31.0-rc4**, except the examples without references (`bimc_budget`, `clash_map_bench`, `clash_map_preview`, `index_bench`, `make_demo_project`): to keep or delete.
   7. Benchmarks before optimizing: DWG open with per-step timings, the 3D view with many drawing lines / texts. **Done in 0.31.0-rc4.**
   8. Safety-net tests still missing (from the audit §6): a parent-death test for the OpenCascade worker (kill the parent, assert no `--occt-worker` survives), a cancel test for `nwd2bimc` with a fake executable, a `.bimc` staleness test (source with an older date / a new reader version), a deep-nesting STEP test, and a cut-plane-marker test that runs without the second reading of the drawing. **Done in 0.31.0-rc4** (the last two missing: parent death, Cancel).
1. **OpenCascade in every build** - done in 0.30.23: the official and the local installers carry the OpenCascade runtime (STEP, IGES, BREP, FCStd and the 3D solids of DWG files), it runs in a separate process, and STEP parts keep their material, mass and attributes. What is left is to open a real Civil 3D / Plant 3D drawing on a computer without Autodesk products and to read the data Civil 3D keeps in its own object types (AEC property sets, extension dictionaries), which needs sample drawings.
2. **Coordinates far from the origin** - models placed millions of metres from 0,0,0 (georeferenced models, scans in national grids). Done: a model in another coordinate system is placed at the project origin (precision kept to 0.1 mm) and tests at 1e6 m (loading, clash points); a "stray elements" warning for models with a few elements far from the building (BCP-FM: a 2 km box because of 31 stray elements); a *File coordinates* command that puts a model back where its file says; the readers apply transforms in 64-bit (glTF scene hierarchy, FBX) and glTF / FBX write 32-bit only in the local coordinates every model is stored in (0.30.24).
3. **Issue round trip with Revit and Navisworks** - done in 0.30.21: an issue is resolved in ManageBIM when its elements change between two versions of the model, and the status and the comments set in Navisworks (Return issues) or Revit (Issues) come back. Done in 0.30.24: comments typed in Revit, the status of every issue at once from Revit (*Return all issues*), and a list of the issues that changed in the last update. Cloud services (ACC and others) are not part of this step.
4. **Model health as a product** - done in 0.30.21: a score 0-100 and a grade per discipline (missing name, level, classification, material or geometry, duplicates, duplicate GUIDs), the trend between versions kept in the project, an Excel report and the Dashboard / PDF / Word. Done in 0.30.24: a rule-based part (the project's own required properties, weight 5 each), a health history chart, and a comparison between two projects.
5. **Assistant-guided review** - done in 0.30.21: ready-made flows on top of the AI connection (review a level, fix the critical clashes, improve the model health) where the assistant proposes and you approve every step, and the same window offline with the rules of the application. Still to do: more flows (coordination meeting minutes, handover check), proposals that group similar clashes, and a log of the approved steps kept in the project.
6. **Web viewer for the site** - done in 0.30.21: the single-file viewer carries the issues and viewpoints, works on a phone, and the notes and statuses written on site come back into ManageBIM. Still to do: photos on the notes, sending the notes without a file (a shared folder), and a lighter model for slow phones.
7. **Reference models for every release** - three to five real models (small, medium, very large) measured automatically at every release: loading time, peak memory and frame rate, so a slowdown or a memory growth is caught before it ships. **Started:** `tests/reference_models.rs` measures seven models (elements, triangles, loading time, peak memory) against `tests/reference/baseline.json`, run by hand (`tests/reference/README.md`). Still to do: the frame rate, point clouds and NWD, and running it at every release.
8. **A professional README** (asked 2026-12-11). **Structure done 2026-12-14:** the features come before the news, a typical review in four steps, the NWD / NWC wording corrected, the news shortened to 0.32 with 0.31 folded. **Left:** check every screenshot and GIF against the current interface, and the description and topics of the repository (a setting on GitHub). The page on GitHub opens with what the application does, not with what is new: the features first, by task (open, coordinate, draw, present, collaborate), each with a current screenshot; *What's new* shrinks to a few lines and a link to the changelog. Corrections to make with it: NWD / NWC open without Navisworks since 0.32.0, but *Supported formats* and *Model review* still say "through Navisworks / the add-ins"; *What's new* mixes the changes of 0.31 into 0.32.0; check every screenshot and GIF against the current interface. Also the description and the topics of the repository, which are empty.
9. **An online page for the application** (asked 2026-12-11). **First version done 2026-12-14:** `site/index.html` (one static page, no scripts or fonts from outside, light and dark, phone and desktop) published by `.github/workflows/pages.yml`; it needs the setting Settings > Pages > Source: GitHub Actions. **Left:** a model that can be turned in the browser (the HTML model ManageBIM exports, from the demo project), short clips, a Romanian version, a domain of its own. The first plan was: one static page in `site/`, published free with GitHub Pages at `latinu2020.github.io/ManageBIM` - what it does, screenshots and short clips, supported formats, a download button that always leads to the latest release - and a sample model that can be turned in the browser (the HTML model ManageBIM already exports). Not from `docs/`, which also holds the audits and the internal plans. A domain of its own can be added later.

Also planned, smaller:
- **Very large models** - properties kept on disk and loaded on demand (most of the memory of a huge model), progressive loading, level of detail by zone, a better simplification of the biggest elements and a limit setting.
- **Point clouds** - streaming decimation for scans of 100 million points and more; the thickness of the 2D slab as a setting.
- **Releases** - code signing of the installer (needs a certificate) and a faster release pipeline.
- **Developer experience** - a `test` profile without LTO (done: `lto = false`, `codegen-units = 256` in `Cargo.toml`, so `cargo test` no longer spends minutes linking every test binary); `sccache` and `cargo nextest` for faster local runs; build the OpenCascade runtime in the Windows CI job so the STEP / IGES / BREP / FCStd readers are covered by the tests, not only by the local installers.
- **Theme auto by OS** - follow the operating system light / dark setting, switch without restart (Settings › Appearance › Follow the operating system). **Done in 0.31.0.**
- **Density toggle** - Compact / Comfortable interface density (Settings › Appearance › Density). **Done in 0.31.0.**
- **Command palette frequency** - the RECENT group sorts by how often you run a command, then by recency. **Done in 0.31.0.**
- **Keyboard cheat-sheet** - hold Shift+/ (?) to open the shortcut list (same as F1's Help group). **Done in 0.31.0.**
- **Task layout presets** - one-click layouts for Coordination / Drawing / Review (Settings › Workspaces › Task layouts). **Done in 0.31.0.**
- **Accessibility** - focus ring (WCAG AA), reduced motion (disables animations), screen reader support (selectable labels); toggle in Settings › Appearance. **Done in 0.31.0.**
- **IFC export: user tabs → PropertySets** - map custom user data tabs to specific IFC PropertySet names on export (BIM › Map classes › User tabs → IFC PropertySets). **Done in 0.31.0.**
- **DWG/DXF layer filter** - choose which layers to import when opening a drawing (dialog before load; works in 2D CAD preview). **Done in 0.31.0.**
- **Private mode** - "Private mode: do not remember recently opened files" (Settings › Interface) - does not write the recent-files list when opening files, and hides Recent on the start page; **.bimc caches next to the source are still kept**. **Done in 0.31.0.**
- **Audit 0b.3** (`.bimc` trust): the cache stamp carries the source size, modification date and reader version. **Done in 0.30.24** and kept in the single-file trailer.
- **Clear recent on exit** - "Clear recent files list on exit" (Settings › Interface) - wipes the recent-files list when the window closes. **Done in 0.31.0.**
- **2D CAD preview window** - full-window drawing area that resizes correctly (vertical and horizontal) after loading a drawing; window stays user-sized, no runaway growth to full screen; pan / zoom preserved. **Done in 0.31.0.**
- **Bring into 3D from 2D preview** - imports the drawing directly with all layers (no layer dialog when bringing into the 3D view); layer dialog remains for the normal Open DWG/DXF path. **Done in 0.31.0.**
- **Ribbon** - clean text-only tabs with aligned, professional look (small unaligned icons removed). **Done in 0.31.0.**
- **Single-file cache** - the reader stamp and the drawing lines/texts are stored in an `MBXT` trailer inside the `.bimc` itself, so opening a file leaves **one** cache file instead of three (no more `.bimc.meta` / `.bimc.lines` sidecars). Old sidecars are still read and `remove_cache` still cleans them. **Done in 0.31.0.**

## After 0.31.0: pipes from a point cloud (separate program)

An idea to try out, kept apart from ManageBIM (it continues `las2mesh`). For pipes the useful result is not a 2D outline but the **3D centre lines with their diameter**, for Plant 3D, which makes the plans, sections and isometrics from its own model.

- [ ] **1. Try what AutoCAD / Plant 3D already does** on 5-10 pipes of a real scan: `POINTCLOUDATTACH`, `PCEXTRACTCENTERLINE`, then *Line to Pipe* (commands to be checked in the installed version). If it is good enough, stop here.
- [ ] **2. Trial on the same scan, without an interface:** from a picked point, follow the pipe through its elbows and find its diameter. Compared with the pipes of step 1; go on only if it is better or faster.
- [ ] **3. The program:** open a cloud, click a pipe, the nearest DN is proposed and the user confirms it (a cloud measures the insulation, not the pipe); a DWG with the 3D centre lines, one layer per DN. Valves and flanges stay in Plant 3D.

Later, in the same program: the 2D outline (PDF / DWG) of buildings and terrain, with corrections by mouse.

## 0.31 - Design & polish (in progress)
- **Visual depth pass** - **Done in 0.31.0-rc1**. Soft shadows under the ribbon and the group cards (egui `Frame::shadow`), a subtle vertical gradient on the ribbon, a hover shadow on ribbon buttons, and coloured rounded badges behind every icon (Phosphor glyph on top, uniform for all commands) for a professional, app-like look. Every ribbon icon now has a category colour (a test fails if a new command is added without one); the glyph stays white on the dark themes and keeps its colour on the light one. Ribbon labels are anchored to a fixed bottom band so 1-line and 2-line labels share a baseline, two-line labels never touch the icon badge, and the active button no longer draws a line across its label (both covered by tests). The interface zoom slider was replaced by `− 100% +` steppers (in the ribbon's *View* tab and in Settings) so changing the scale no longer makes the UI jitter. Layout unchanged: the ribbon stays horizontal, windows/status stay panels. Verified by window screenshots. The 3D-view radial background was deliberately left out (touchier: rendering / ray trace).
- **Editable report templates** - **Done in 0.31.0-rc2**. Dashboard › *Template*: the sections of the PDF / Word report and their order (drag and drop or ▲ ▼), title, subtitle, company header, *prepared by*, footer, accent colour and a logo on every page; several templates saved in the user settings; *Preview PDF*. Next step, not started: a free page layout (place blocks anywhere on the page) and per-section options (e.g. how many priority clashes).
- **Smooth interface size** - **Done in 0.31.0-rc2**. The size glides to the new value in 0.2 s (buttons, Settings, Ctrl+- / Ctrl+= / Ctrl+0); egui's own keyboard zoom, which made the interface twitch for one frame, is off. *Reduced motion* keeps the change instant.
- **Releases** - code signing of the installer (needs a certificate) and a faster release pipeline.
- **Developer experience** - `sccache` and `cargo nextest` for faster local runs; build the OpenCascade runtime in the Windows CI job so the STEP / IGES / BREP / FCStd readers are covered by the tests, not only by the local installers.

## Installer completeness (for official releases)
The single-file installer (`ManageBIM-Setup.exe`) must include all optional components. Build the add-in DLLs into `installers\payload`, then run `tools\build\make-setup.ps1 -RequireComplete`; it refuses to package if a component is missing.

- [x] **OpenCascade runtime** (`tools\build\build-occt.ps1`) — STEP / IGES / FCStd / DWG solids
- [x] **PBR Library** (`cargo run --release --bin fetch_pro_library`) — ambientCG scanned materials
- [x] **Intel OIDN** (`tools\deps\get-oidn.ps1`) — render denoising
- [x] **Mesa llvmpipe** (`tools\deps\get-mesa.ps1`) — software GL for PCs without OpenGL 3.3
- [x] **Add-in Revit** — Live Link from Revit (`revit-addin\build.ps1`)
- [x] **Add-in AutoCAD / Plant 3D** — Live Link from AutoCAD (`acad-addin\build.ps1`)
- [x] **Add-in Navisworks** — Live Link from Navisworks (`navis-addin\build.ps1`)
- [ ] **Code signing** — certificate for `ManageBIM-Setup.exe` (Windows SmartScreen); `tools\build\build-release.ps1 -RequireSign` for public releases

The 0.31.0 local build was verified with `make-setup.ps1 -RequireComplete`: all 13 components are in the package (application, OpenCascade, OIDN, PBR, VC++ runtime, Mesa, all three add-in DLL payloads and add-in installers, nwd2bimc), and the silent install works. The MCP / UI / Ray Trace / Dashboard / 4K render smoke tests pass. The focus/zoom/property check on multiple far-apart DWG/DXF and Revit files passed via the MCP test script (4 models open together, RVT + 3 DWG, all checks OK). The 2D CAD preview window resize and Bring-into-3D flows were fixed after visual review. It is **unsigned**; signing is the only item left before publication.

## Not planned

Features that need a service to run (cloud accounts, subscriptions) and anything that would send model data away from the computer without an explicit action.
