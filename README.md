<div align="center">

<img src="docs/images/managebim-icon.png" width="104" alt="ManageBIM icon">

# ManageBIM

### Federated BIM review, coordination and presentation

Open IFC, Revit, Navisworks, AutoCAD / Plant 3D, STEP, point clouds and open city formats together; run clash detection and model checks; produce 2D drawings, reports and path-traced renders — and stay in sync with Revit and Navisworks.

[![Download for Windows](https://img.shields.io/badge/Download-Windows%20installer-2563eb?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Latinu2020/ManageBIM/releases/latest)
&nbsp;
[![All releases](https://img.shields.io/badge/Linux%20%C2%B7%20FreeBSD-all%20releases-334155?style=for-the-badge&logo=github)](https://github.com/Latinu2020/ManageBIM/releases)

[![Build](https://github.com/Latinu2020/ManageBIM/actions/workflows/build.yml/badge.svg)](https://github.com/Latinu2020/ManageBIM/actions/workflows/build.yml)
![Version](https://img.shields.io/badge/version-0.30.19-2563eb)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20FreeBSD-0078d4)
![Rust](https://img.shields.io/badge/built%20with-Rust-b7410e)
![License](https://img.shields.io/badge/license-MIT-16a34a)

**[Overview](#overview)** · **[Download](#download-and-install)** · **[What's new](#whats-new-in-03017)** · **[Features](#features)** · **[Formats](#supported-formats)** · **[Gallery](#gallery)** · **[Add-ins](#add-ins-for-autodesk-products)** · **[AI / MCP](#ai-connection-mcp)** · **[Build](#building-from-source)**

<img src="docs/images/main-window.png" alt="ManageBIM main window" width="920">

<sub>Two federated IFC models (architecture + MEP) with levels, the selection tree and the ViewCube.</sub>

</div>

---

## Overview

ManageBIM is a native desktop application for reviewing and coordinating federated building models. It follows the workflow of Navisworks — Selection Tree, Find Items, Clash Detective, TimeLiner, viewpoints — and adds drawing production, open-standard data exchange and physically based rendering, in a single program that installs without administrator rights.

| | |
|---|---|
| **Fast and light** | Native Rust and OpenGL. Large federated models open in seconds; adaptive level of detail keeps navigation fluid. |
| **Connected to your tools** | Add-ins for Revit, Navisworks and AutoCAD / Plant 3D send models, bring issues back, sync the selection live and load ManageBIM models as references. |
| **Coordination, not only viewing** | Clash detection with rules and severity, clearance zones, automatic provisions for void, model checking against buildingSMART IDS. |
| **Drawings and presentation** | 2D views with visible and hidden lines (PDF / DWG), sheets with title blocks, GPU path tracing with scanned PBR materials. |
| **Open standards** | IFC 2x3 / IFC4 (MVD), BCF 2.1 / 3.0, IDS 1.0, bSDD, CityJSON, 3D Tiles, USD, 3MF, E57 / LAS / LAZ, glTF, MaterialX. |
| **Free and open source** | MIT licence. No account and no subscription. |

<table>
<tr>
<td width="50%"><img src="docs/gifs/compare-heatmap.gif" alt="Compare with deviation heatmap"><br><sub><b>Revision comparison</b> — every surface is measured against the previous version and painted with a deviation heatmap.</sub></td>
<td width="50%"><img src="docs/gifs/multiview.gif" alt="Multi-view drawing"><br><sub><b>Multi-view drawing</b> — all faces of the section box on one sheet, with live preview and export to PDF or DWG at 1:1.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/gifs/walk-path-scan.gif" alt="Walk path on a point cloud"><br><sub><b>Walk paths on scans</b> — points snap onto the point cloud; segment lengths, directions and a live preview.</sub></td>
<td width="50%"><img src="docs/gifs/viewcube.gif" alt="ViewCube"><br><sub><b>ViewCube</b> — 26 directions with a compass ring and arrows to the neighbouring faces.</sub></td>
</tr>
</table>

---

## Download and install

| Platform | Package | Notes |
|---|---|---|
| **Windows 10 / 11** (x64) | [ManageBIM-Setup-0.30.19.exe](https://github.com/Latinu2020/ManageBIM/releases/latest) | Setup wizard with Revit, Navisworks and AutoCAD / Plant 3D add-ins, OpenCascade runtime, Intel Open Image Denoise, software OpenGL fallback and scanned PBR material library. Per-user install, no administrator rights. |
| **Windows portable** (x64) | [ManageBIM-0.30.19-windows-x64-portable.zip](https://github.com/Latinu2020/ManageBIM/releases/latest) | The application only, no installation: unzip and run `ManageBIM.exe` (no add-ins). |
| **Linux** (x86-64) | [ManageBIM-0.30.19-x86_64.AppImage](https://github.com/Latinu2020/ManageBIM/releases/latest) | Single file: `chmod +x` and run. |
| **FreeBSD** (x86-64) | [ManageBIM-0.30.19-freebsd-x86_64.tar.gz](https://github.com/Latinu2020/ManageBIM/releases/latest) | Unpack and run `./ManageBIM`; requires `pkg install mesa-libs libxkbcommon`. |

**Windows notes**

- The installer is not yet code-signed. If SmartScreen appears, choose *More info › Run anyway*.
- Silent install: `ManageBIM-Setup-<version>.exe /S` — add `/NoAddins` to install the application only.
- Installing over an older version replaces the application and the add-ins and keeps your settings.

**Do I need Revit, Navisworks or Plant 3D?** No. ManageBIM is a standalone application: IFC, DWG / DXF, STEP / IGES, glTF, OBJ, FBX, point clouds (E57, LAS / LAZ) and `.bimc` open without any Autodesk program, and clash detection, the Clash Map, the Dashboard reports, 2D drawings, renders, 4D and model checks all work on their own. Only the closed Autodesk formats (**NWD / NWC / NWF / RVT**) need an installed Navisworks to be opened — or export IFC from Revit — and the add-ins naturally need their host program. The installer offers each add-in only when that program is found.

**Linux / FreeBSD notes** — the Autodesk add-ins and the native STEP / IGES reader are Windows-only; everything else is identical.

**First steps** — open **Help › Demo** for a sample project (architecture, structure, MEP and a 4D schedule), press **Ctrl+K** for the command palette, or read **Help › Manual**.

---

## What's new in 0.30.19

**Clash Map: markups and issues**
- **Markups are flags on the map, fixed like the clashes** — a viewpoint with markup shows as a flag where its saved camera looks; it never moves when you orbit or pull the section cube, and it follows the same cut rule as the clash dots.
- **Click a flag to see it in 3D** — the view goes to the saved camera and shows the markup with its text, the viewpoint name, status and comment, and its elements, exactly as saved. Nothing in the viewpoint or the Clash Map section is changed.
- **⚑ Issue** — creates an issue from the selected clash (camera, the two elements, position); it appears in Viewpoints and as a flag on the map, counted in the legend.

**Dashboard** — a *Since last run* card: clashes new / still open / resolved against the previous run of each test.

**Files**
- **Large point clouds open** — a 218 MB scan with 33 million points was refused as a "damaged header"; it opens in 14 s now.
- **Open dialog** starts with *ManageBIM models (BIMC, BIMD)* and *ManageBIM project (BIMR)*; the Recent list no longer lists a file twice.
- **Navisworks files** say on the first open that Navisworks is converting and that the next open comes from the cache.

**Robustness** — fuzzing found a real defect in the `.bimc` reader (corrupted coordinates overflowed); damaged files now give a clear error.

### Previous release — 0.30.18

**Clash Map: top-down cut plan**
- **The cube's top face is the cut** — opening the Clash Map shows the top of the section box in green; the plan is the Top view cut there and shows everything seen from that plane looking down (visible edges, the floor slab included), with the clashes. Pull the cube's top arrow down in 3D and the plan follows; the toolbar shows the cut height.
- **The 2D View window is untouched** — the Clash Map has its own drawing cache and never changes the 2D View's cut height, face or edge settings.

**Start page**
- **Back to your model** — from a model, *Start* opens the start page with a **Back to <model>** button (also Esc). Opening another file from the start page opens it in a new window.
- **First-run dialog** — *Got it* closes it; the welcome cards are centred.

**Diagnostics and robustness**
- **Help › Open crash log / Diagnostics** — `crash.log` records the version and system; *Diagnostics* saves a plain-text report (version, system, open models). Local only, nothing is sent.
- **Romanian translations** completed (105 added, with a test that every UI string has a translation).
- Corrupted-file test run with 300 random corruptions: no panics. Viewport culling measured at 13 ms for 12 million triangles.

### Previous release — 0.30.17

- **Navisworks Live Link works with Revit models (NWC)** — Revit models in Navisworks carry no GUID, so a selection made in ManageBIM was not found. ManageBIM and the Navisworks add-in now also match on the Revit element id of the source file: select an element in ManageBIM and Navisworks selects it and zooms to it. Checked automatically on every release, on the Navisworks sample `Architecture.nwc`.
- **Clash Map window** — it no longer grows wider than the screen; it can be resized freely again.

### Previous release — 0.30.16

**Live Link that follows you in every program**
- **Navisworks** — a selection made in ManageBIM or Revit is now found, selected and **framed in the view** for IFC and NWC models (the identifiers are on the element node, not on its geometry). Checked automatically on every release.
- **Revit** — the selection is framed in the active view without Revit's "searching through closed views" dialog; the **Live Link** button shows when the link is on.

**Plant 3D / AutoCAD** — one icon per command (send, export, levels, attach / reload / detach reference), in the same style as the Navisworks tab.

**Clash advice to your specification** — *Clash Map › Project clearances*: the gap between services, sleeve and opening gaps and the free space above cable trays, saved with the project; the recommendations recalculate.

**Reviewed before release** — test hooks can never close a normal session, opening a project with the Clash Map open keeps the new project's section, and Live Link indexes large Navisworks models without freezing.

### Previous release — 0.30.15

<table>
<tr>
<td width="50%"><img src="docs/images/clash-map.png" alt="Clash Map"><br><sub><b>Clash Map</b> — opens with a section box over the storey of the clash; the <b>Top plane</b> slider moves the plan cut. Every clash has its X / Y / Z coordinates and a technical recommendation with sizes.</sub></td>
<td width="50%"><img src="docs/images/dashboard.png" alt="Dashboard"><br><sub><b>Dashboard</b> — project health, resolved %, critical open, the most frequent fixes and the priority clashes (click to zoom), also in the PDF / Word report.</sub></td>
</tr>
</table>

**Clash resolution, the technical way**
- **Reroute** — duct under a beam with the exact drop and the straight run two 45° bends need, or a flattened duct of the same area (≤ 4:1); drainage that can only fall; 300 mm free above cable trays; water never above electrical; columns are never cut.
- **Penetrations** — standard sleeve / opening sizes through walls and slabs, sleeve length = wall / slab thickness, fire stopping matched to the fire rating (damper, collar, pillows), structural approval and the punching-shear distance for load-bearing walls and concrete slabs.
- **Location** — X / Y / Z in project coordinates (copy button), grid and level, in the Clash Map and on every report sheet.

**Navisworks — its own ManageBIM tab**
- Send · Coordinate (Issues, Coordination, Levels, Walk path) · Live Link · ManageBIM, each with its own icon; the commands left *Tool add-ins*.
- **Live Link zooms to the selection** that comes from ManageBIM or Revit (*Zoom to selection* turns it off).

**Also** — Night light slider (0.1–5×) for the 3D view, Ray Trace and renders · release tests for the Dashboard images and a 4K render with materials · a readable Dashboard layout at every window width.

<details>
<summary><b>Previous release — 0.30.14</b></summary>


<img src="docs/images/revit-ribbon-0.30.14.png" alt="ManageBIM tab in Revit 2025" width="720">

**Add-ins — a cleaner, more professional ribbon**
- **Revit**: four controls instead of eight — **Send to ManageBIM ▾** (send / send selection / export BIMC), **Coordinate ▾** (issues / coordination objects / reference model), **Live Link** and **ManageBIM** (all commands). The buttons now show the ManageBIM icon (after an install they had none).
- **AutoCAD / Plant 3D**: one panel with two split buttons — **Send to ManageBIM ▾** (send / export BIMC / import levels) and **Reference ▾** (attach / reload / detach).
- Verified on AutoCAD 2025 + Plant 3D and Navisworks Manage 2025 (`tools\test-addins.ps1`: 8 / 8) and live in Revit 2025.

**Dashboard — more detail**
- New indicators: **Project health** (0–100), **Clashes resolved %** and **Critical open**, coloured green / amber / red.
- **Priority clashes** table (open, Critical first, deepest penetration first — click to zoom) and **Open by responsible / location / models** breakdowns, also in the PDF and Word reports.
- The report images **always show the clash**: close-up, other elements dimmed, a section box so nothing stands in front, whatever the clash display settings.

**Clash Map — a proper drawing sheet**
- Graphic scale bar that follows the zoom, project-north arrow, a hover card on every clash (number, status, severity, depth, both elements, level) and vector icons in the toolbar.

**Renders above 2K**
- The progress preview no longer re-processes the full image every frame (4K: 311 ms → ~10 ms), and GPU renders read back less data while rendering. Measured with materials, 64 samples: 1080p 5 s · 1440p 7 s · 4K 18 s · 4096×2304 23 s.

**Installer** — the current ManageBIM icon in the sidebar, and "What's new" taken from the CHANGELOG of the version being installed.

**Release checks** — `tools\backcheck.ps1` now really fails on a problem (a scope bug made it always pass) and also checks the `Cargo.lock` versions.

</details>

<details>
<summary><b>Previous releases — 0.30.7 – 0.30.13</b></summary>

Clash Map: real TOP plan at the section height, clipped to the section-box cube, height slider, legend with counts and a full-plan fallback so the sheet is never empty · Navisworks: glass / curtain-wall panels stay visible, Live Link selection sync · GPU texture budget (Auto / 512 MB – 4 GB) for several 8K PBR materials · installer with the real icon and no false "installation failed".
</details>

<details>
<summary><b>Previous release — 0.30.6</b></summary>

Maintenance release on top of 0.30.0:
- **Clash Map window** — now resizes only when *you* drag it: no more moving or growing by itself. The window is small enough to fit any display, and the two-column layout adapts to narrow widths.
- **Levels on / off** — a `≡ Levels` button in the horizontal toolbar (and in the Clash Map toolbar) shows / hides the level lines; grids + levels defined in the model are visible by default.
- **Add panel** — the status-bar menu can **Restore all panels** or **Add all panels** as tabs (no panel is lost).
- **PBR textures up to 8K** — Texture size now offers 512 / 1K / 2K / 4K / 8K; 8K images are uploaded natively when the GPU reports `MAX_TEXTURE_SIZE ≥ 8192` and are downgraded gracefully on older hardware. High resolutions limit the number of loaded layers to stay within GPU memory (one 8K textured material).
- **🗺 Clash Map** (from 0.30.0, button in the **Coordination** ribbon tab) — a 2D top view of every clash in the test. Clashes are dots coloured by status (red = New, orange = Reviewed, green = Resolved); numbered labels appear when you zoom in. Scroll = zoom, drag = pan, **Reset view** restores the default. Click a dot (or a result in the Clash panel) to focus the 3D camera on that clash.
- **Move suggestions, purely informative** — for the selected clash the map draws an arrow from the element to the nearest collision-free position (distance + clearance), checked against all nearby elements so it never suggests moving into a third obstacle. The right-hand panel explains **How to fix** in plain language (MEP elements first — pipes, ducts, cable trays are easier to reroute than walls and slabs), lets you change the clash **status** and edit / save **comments**, and has a **🎯 Focus + Section box** button that flies the camera to the clash and wraps the two elements in a section box. Nothing in the model is moved.
- **Path Trace timer fix** — a GPU job that ends with 0 samples no longer leaves the progress label counting up for ever; the window title no longer claims "CPU" (rendering can run on the GPU).
- **MCP connection** — the AI connection window has a one-click **Start / Stop server** button in its header, next to the live status.
- **Verification hardening** — `tools\backcheck.ps1` runs before the build/installer (version consistency, scripts, CHANGELOG, clippy 0 warnings); `verify-release.ps1` also runs the headless `--check` CLI and UI screenshot smoke tests.
</details>

<details>
<summary><b>Previous release — 0.30.0</b></summary>

Stability release: Path Trace timer fix, 2D Clash Map with informative move suggestions, backcheck + verification hardening.
</details>

<details>
<summary><b>Previous release — 0.29.6</b></summary>

UI/UX polish from the roadmap — the application is functionally complete, these make it easier to discover and use:
- **Welcome dialog on first run** with the essential shortcuts and an „Open Settings" button.
- **Search in Settings** — type a keyword to filter the sections (theme, units, shortcuts, files…).
- **Recently closed panels** in the View › Windows menu, plus **Alt+1..4** to focus Left / Right / Bottom / Properties.
- **High Contrast theme** (WCAG AA): black / white, yellow accent, strong outlines — in View › Theme and Settings.
- **Workspace presets** — 4 slots to save / restore the whole panel arrangement.
- **Colour-blind safe clash colours** (blue / orange) and an **annotation scale** for 3D labels independent of the UI font.
- **Contextual F1 help** (opens the manual page for the active ribbon tab), **ribbon tab groups** (Groups menu) and shortcut hints in tooltips.

</details>

<details>
<summary><b>Previous release — 0.29.5</b></summary>

- **Headless model checks for CI** — `ManageBIM --check model.ifc [more] [--ids spec.ids] [--out report.json]` runs quick checks and IDS rules without a window or graphics card. JSON report with every failure; exit codes: 0 (pass), 1 (failures), 2 (load / IDS error).
- **5D cost estimation** — load a price catalog from Excel / CSV (code, description, unit, unit price, optional budget), price the quantities, compare budget with actual, export to Excel or CSV. Catalog and chosen quantity column saved in the project.
- **MCP for automated testing** — new tools `get_performance`, `set_performance`, `run_check`, `get_log`, `load_price_catalog`, `get_cost`, `export_cost`. Measure what was drawn, run checks, read errors and verify 5D numbers programmatically.
- **Performance measurement (C1)** — `get_performance` reports FPS, elements / triangles total vs. drawn, hidden and frustum / section / LOD culled counts, draw calls and point-cloud points.
- **Notifications and exit** — toasts wrap on several lines; closing the window (X, Alt+F4 or File › Exit) asks for confirmation with Save and close / Close without saving / Cancel.
- **Top bar** — removed the redundant **Light** button (use View › Lighting); larger **ManageBIM** title on the left with the version beside it.
- **Code quality / CI** — clippy baseline lowered from 33 to 0 (`as_chunks`, Rust 1.88+); `quality.sh` accepts a zero-warning baseline; FreeBSD memory test no longer assumes `/proc/meminfo` exists.

</details>

<details>
<summary><b>Older releases (0.29.0 – 0.29.2)</b></summary>

**0.29.2** — Interactive Ray Trace fixes (no black rectangle, no flicker, stable accumulation), damaged HDR/LAZ hardening, OpenGL resource cleanup, functional fixes (light placement, OSNAP Surface, viewpoint state, MEP classification, IFC angles, `run_script` double execution), verification tools (`get_render_status`, `capture_view(live: true)`, `test-raytrace.ps1`, `verify-release.ps1`, fuzz targets).

**0.29.1** — Multi-bounce indirect light (up to 4 bounces, CPU and GPU), faster Ray Trace refinement on fast GPUs (up to 64 samples/frame), stability improvements (damaged LAS, OOM handling, missing data in quantities/4D/reports), new `render_settings` MCP tool, clippy warnings 130 → 33.

**0.29.0** — GPU path tracing and interactive Ray Trace view, all length units including ft-in, OSNAP up to 40 px, Level & Storey Manager, Dashboard report with clash/viewpoint sheets, IFC Mapping window, crash-safe add-ins, damaged file handling, no Visual C++ Redistributable required on Windows.
</details>

Full history: [CHANGELOG](CHANGELOG.md) · Planned work: [ROADMAP](ROADMAP.md) · Interface guidelines: [DESIGN](docs/DESIGN.md)

---

## Features

<details open>
<summary><b>Model review</b></summary>

- **Federated models** from IFC, Revit and Navisworks (through the add-ins), AutoCAD / Plant 3D, STEP, glTF, point clouds and open city formats — see [Supported formats](#supported-formats).
- **Selection Tree** grouped by any property, **Property Tree**, **Find Items** with conditions, selection and search **sets**, **Smart sets** with live value counts and plain-language search, **Select Same Type / Category**.
- **Navigation** like Navisworks: orbit, pan, walk with gravity and collision, ViewCube, viewpoints, walk paths and animations; adaptive level of detail on large models.
- **Visual styles**: Realistic, Shaded, Concept, Wireframe and Hidden line; sun shadows by date, time and location.
- **Point clouds**: one item per scan, LAS split by classification with intensity, returns and GPS time; colour by elevation; measurements snap to scan points.
- **Command palette** (Ctrl+K), dockable and floating panels, five themes, interface in **English or Romanian**.
- **Undo / Redo** for the view and for model changes (properties, colours, materials).
</details>

<details open>
<summary><b>Coordination</b></summary>

- **Clash Detective** — hard and clearance tests with severity, discipline templates and smart rules (normal connections ignored, responsible discipline assigned, grouping by system, level, grid location, type or assignee); New / Active / Reviewed / Approved / Resolved workflow with audit trail; **Update All** with a change summary; **SwitchBack** to Revit and Navisworks; clash matrix; import and export of tests as Navisworks XML or CSV; HTML, CSV, Excel, BCF and Navisworks reports.
- **Model Checker** — rule sets or **buildingSMART IDS 1.0** (import and export) covering properties, attributes, classifications and materials, with Excel and BCF reports; quick checks without IDS (missing level, name, classification, material or geometry; duplicate GUIDs).
- **Coordination objects** — clearance zones, **automatic provisions for void** where ducts, pipes and cable trays cross walls and slabs, and placeholder volumes; part of clash detection and of the IFC export.
- **Classification and bSDD** — search the buildingSMART Data Dictionary online or a local Uniclass / OmniClass catalogue and assign codes, exported as `IfcClassificationReference`.
- **Grids and levels** from IFC, DWG / DXF or created in the application; **Level & Storey Manager**; levels sent to Plant 3D / AutoCAD and Navisworks.
- **Live Link** — the selection follows Revit and Navisworks in both directions.
- **As-built check** — the model against the point cloud: built, partial, missing, not scanned.
- **Compare** model revisions by geometry (per-triangle deviation heatmap) and parameter by parameter.
- **TimeLiner 4D** from CSV, MS Project or Primavera P6 XML, with videos showing date and legend; **quantity take-off**; **colour by parameter**.
- **User data** like Navisworks — custom tabs and properties on any element, import from Excel / CSV.
</details>

<details open>
<summary><b>Drawings, rendering and output</b></summary>

- **Sections** — section boxes with stretch handles, planes, sections by level, filled and hatched cuts.
- **2D drawings** — pick a face of the section box for an Inventor-style view: cut outline, visible edges and dashed hidden lines with technical line weights; complete plans with hatching, element tags, grid bubbles and dimension chains; multi-view sheets.
- **DWG / DXF / PDF** — model space or A3 – A0 sheets at standard scales with an editable title block, written directly in AutoCAD 2018 format.
- **Rendering** — GPU path tracing (CPU fallback) with soft sun shadows, sky and HDRI light, lamps, GGX reflections, clearcoat, sheen, glass and multi-bounce indirect light, denoised with Intel Open Image Denoise; interactive Ray Trace view.
- **Materials** — 28 scanned PBR materials (ambientCG, CC0) applied by IFC type; import of PBR packs and **OpenPBR / MaterialX**.
- **Lighting** — point, spot and distant lights with a move / rotate gizmo; sun and sky by date, time and location; night mode.
- **Images and video** — PNG, path-traced images, MP4, AVI, GIF and PNG frames, optionally rendered with materials.
- **Reports** — project **Dashboard** exported to PDF or Word with a sheet and picture for every open clash and every viewpoint.
- **Web viewer** — the model in a single offline `.html` file with tree, search, properties, section and measurement.
</details>

<details open>
<summary><b>Issues and collaboration</b></summary>

- **Viewpoints and issues** with status, priority, assignee, comments, markups and folders.
- **BCF 2.1 / 3.0** import and export (Revit, ACC, Solibri, BIMcollab); Navisworks XML viewpoints, search sets and clash tests.
- **Shared issues** through a common folder (network drive, SharePoint / OneDrive) with automatic synchronisation.
- **Projects** — `.bimr` (references, like NWF) and `.bimd` (single file, like NWD); autosave and crash recovery.
</details>

---

## Supported formats

| Format | Import | Export | Notes |
|---|:---:|:---:|---|
| IFC 2x3 / IFC4 (`.ifc`, `.ifczip`, ifcXML, ifcJSON) | ● | ● | Openings, systems, classifications, georeference; export with MVD selection |
| Revit / Navisworks | ● | | Through the add-ins (`.bimc`); `.nwd` / `.nwc` / `.nwf` through Navisworks |
| DWG / DXF (AutoCAD, Plant 3D) | ● | ● | Plant 3D properties, block attributes, XDATA; 2D drawings and sheets on export |
| STEP / IGES / BREP / FCStd | ● | | OpenCascade runtime (Windows) |
| glTF / GLB | ● | ● | `EXT_structural_metadata` |
| FBX, OBJ, STL, PLY | ● | | |
| CityJSON / CityJSONSeq, 3D Tiles 1.0 / 1.1 | ● | | Attributes, LoD, semantic surfaces, batch tables |
| USD (`.usda`), 3MF | ● | | |
| E57, LAS, LAZ | ● | | Per-scan items, classification, intensity, GPS time |
| BCF 2.1 / 3.0 | ● | ● | Issues, viewpoints, markups |
| buildingSMART IDS 1.0 | ● | ● | Model Checker rules |
| MaterialX / OpenPBR | ● | ● | Material parameters and texture paths |
| Navisworks XML | ● | ● | Clash tests, selection and search sets, viewpoints |
| PDF, Word, Excel, CSV, HTML | | ● | Sheets, reports, schedules, web viewer |
| MP4, AVI, GIF, PNG | | ● | Images, animations, 4D videos |

---

## Gallery

<table>
<tr>
<td width="50%"><img src="docs/images/drawing-2d.png" alt="2D drawing preview"><br><sub><b>2D drawing</b> — the view from a face of the section box, with levels and dimensions on a sheet.</sub></td>
<td width="50%"><img src="docs/images/clash-detective.png" alt="Clash Detective"><br><sub><b>Clash Detective</b> — tests, statuses and the clashing elements with their properties.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/coordination-objects.png" alt="Coordination objects"><br><sub><b>Coordination objects</b> — automatic provisions for void, clearance zones and placeholder volumes.</sub></td>
<td width="50%"><img src="docs/images/materials-pbr.png" alt="Scanned PBR materials"><br><sub><b>PBR materials</b> — 28 scanned materials applied by IFC type.</sub></td>
</tr>
</table>

<details>
<summary><b>More screenshots</b></summary>

<table>
<tr>
<td width="50%"><img src="docs/images/pick-face.png" alt="Pick face"><br><sub><b>Pick face</b> — choose the drawing view directly on the section box.</sub></td>
<td width="50%"><img src="docs/images/lighting.png" alt="Lighting panel"><br><sub><b>Lighting</b> — point, spot and distant lights, sun and sky.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/clash-update-all.png" alt="Update All"><br><sub><b>Update All</b> — new, active and resolved clashes per test.</sub></td>
<td width="50%"><img src="docs/images/clash-matrix.png" alt="Clash matrix"><br><sub><b>Clash matrix</b> — selections against selections, statuses per cell, Excel export.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/bsdd.png" alt="bSDD classification"><br><sub><b>bSDD classification</b> — search the buildingSMART Data Dictionary and assign codes.</sub></td>
<td width="50%"><img src="docs/images/animations-4d.png" alt="Animations"><br><sub><b>Animations and 4D</b> — record, orbit, walk paths and TimeLiner sequences, exported as video.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/plan-2d-sheet.png" alt="2D plan on a sheet"><br><sub><b>2D plans</b> — hatched cuts, tags, grid bubbles and dimension chains on a sheet.</sub></td>
<td width="50%"><img src="docs/images/pdf-sheet.png" alt="PDF sheet"><br><sub><b>PDF sheets</b> from viewpoints, A3 to A0, with title block.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/point-cloud.png" alt="Point cloud"><br><sub><b>Point clouds</b> next to the model, with the as-built check.</sub></td>
<td width="50%"><img src="docs/images/web-viewer.png" alt="Web viewer"><br><sub><b>Web viewer</b> — a single offline HTML file.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/hidden-line.png" alt="Hidden line style"><br><sub><b>Hidden line</b> visual style.</sub></td>
<td width="50%"><img src="docs/images/concept-style.png" alt="Concept style"><br><sub><b>Concept</b> visual style.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/light-theme.png" alt="Light theme"><br><sub><b>Themes</b> — Studio, Dark, Light, Tokyo Night, Nord.</sub></td>
<td width="50%"><img src="docs/images/start-page.png" alt="Start page"><br><sub><b>Start page</b> with recent projects, demo and manual.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/installer.png" alt="Setup wizard"><br><sub><b>Setup wizard</b> — per user, add-ins detected automatically.</sub></td>
<td width="50%"><img src="docs/images/romanian-ui.png" alt="Romanian interface"><br><sub><b>English / Română</b> interface.</sub></td>
</tr>
</table>
</details>

---

## Add-ins for Autodesk products

| Program | Versions | Commands |
|---|---|---|
| **Revit** | 2023 – 2026 | Ribbon tab **ManageBIM**: *Send to ManageBIM ▾* (send — live update, send selection, export BIMC), *Coordinate ▾* (issues, coordination objects, reference model), *Live Link*, *ManageBIM* (all commands) |
| **Navisworks Manage / Simulate** | 2022 – 2026 | Ribbon tab **ManageBIM**: *Send to ManageBIM*, *Export BIMC* · *Issues*, *Coordination*, *Levels*, *Walk path* · *Live Link* (selection sync, *Zoom to selection*) · *ManageBIM* (all commands) |
| **AutoCAD / Plant 3D** | 2021 and later | Ribbon tab **ManageBIM**: *Send to ManageBIM ▾* (`BIMCSEND`, `BIMCEXPORT`, `MBLEVELS`), *Reference ▾* (`MBREFERENCE`, `MBREFRELOAD`, `MBREFUNLOAD`) |

The add-ins are installed per user by the setup wizard. Every command runs inside an error guard: an unexpected error is logged to `%LOCALAPPDATA%\ManageBIM\addin.log` and shown in ManageBIM, and never closes the host program.

---

## AI connection (MCP)

ManageBIM includes a local [Model Context Protocol](https://modelcontextprotocol.io) server (**Share › AI connection**). Assistants such as Claude Code, Claude Desktop, OpenCode, VS Code or local Ollama models can find elements, read properties, select, hide and isolate, set properties, run clash tests and scripts, change the render settings and capture the 3D view.

- Off by default; listens on `127.0.0.1` only and requires a bearer token.
- Ready-to-copy client configurations in the AI connection window; `ManageBIM.exe --mcp-stdio` bridges clients that use stdio.
- A read-only mode blocks every tool that changes the model.
- `get_render_status` reports Ray Trace samples, resolution, denoise state and GPU errors; `capture_view(live: true)` returns the accumulated 3D view instead of a new offscreen render.
- New in 0.30.15: technical clash advice and X / Y / Z coordinates, Clash Map storey section box, Navisworks ribbon tab with Live Link zoom, night light.
- New in 0.30.14: dashboard health score / priority clashes, Clash Map scale bar + north arrow, faster renders above 2K (`MANAGEBIM_TEST_WINDOW=render` / `dashboard-export` test hooks).
- New in 0.30.6: 2D Clash Map with move suggestions, editable status / comments and Focus + Section box; one-click MCP start/stop; pre-build backcheck; headless `--check` + UI screenshot smoke in verify-release.
- New in 0.29.6: welcome dialog, Settings search, recently closed panels, Alt+1..4 focus, High Contrast theme, workspace presets, colour-blind clash colours, contextual F1, annotation scale, ribbon tab groups (all from the UX roadmap).
- New in 0.29.5: `get_performance`, `set_performance`, `run_check`, `get_log`, `load_price_catalog`, `get_cost`, `export_cost` — full test and 5D verification from the assistant.

---

## System requirements

- **Operating system**: Windows 10 / 11 64-bit, Linux x86-64 (X11 or Wayland) or FreeBSD 14 x86-64.
- **Graphics**: OpenGL 3.3. On Windows, systems without it (virtual machines, older Remote Desktop) fall back automatically to the included software OpenGL.
- **Memory**: 8 GB RAM recommended for large federated models and point clouds.
- **Windows dependencies**: none — no Visual C++ Redistributable, no .NET, no administrator rights. The add-ins use the .NET runtime of the host program.

---

## Working from another computer

Everything needed is on GitHub, so you can continue on any machine:

```bash
git clone https://github.com/Latinu2020/ManageBIM.git
cd ManageBIM
git checkout v0.30.19       # or stay on main for the newest code
cargo build --release
```

On a machine that already has the repository: `git pull` (and `git fetch --tags`). Without compiling, install the setup from [Releases](https://github.com/Latinu2020/ManageBIM/releases) instead.

These are **per machine** and are not in git — copy or redo them after moving:

| What | Where | How to carry it over |
|---|---|---|
| Settings (theme, units, texture size, shortcuts) | `%APPDATA%\ManageBIM\settings.json` (`~/.config/ManageBIM` on Linux) | run `powershell -ExecutionPolicy Bypass -File tools\set-recommended-settings.ps1` on the new machine, or copy the file |
| Recommended texture size (2K — fast, all materials load) | in the settings file | the script above sets it; 8K costs about 1 GB of graphics memory per material |
| Projects | `.bimr` keeps **absolute** paths to the models | **File › 📦 Publish .bimd…** packs the project and the models into one file (up to 4 GB) — copy that file. Otherwise copy the models together with the `.bimr`, or reopen the IFC / RVT exports |
| AI connection (MCP) | token and port are stored locally | open **Share › AI connection** and copy the configuration again |

---

## Building from source

Requirements: [Rust](https://rustup.rs) (stable). On Windows also Visual Studio 2022 Build Tools (C++ and .NET) and CMake.

```bash
git clone https://github.com/Latinu2020/ManageBIM.git
cd ManageBIM
cargo build --release        # the application and bimc-convert
cargo test --release         # the test suite
```

The repository is self-contained. OpenCascade (STEP / IGES / BREP) and the Autodesk add-ins are optional; without them the application builds and runs, and those formats report that the runtime is missing. On Windows, `powershell -ExecutionPolicy Bypass -File tools\verify-release.ps1` runs the tests, the clippy/rustfmt gate, the release build with add-ins, the setup wizard, a Ray Trace smoke test through MCP and a SHA256 manifest. `tools\test-raytrace.ps1` can be used on its own; `tools\fuzz.ps1` needs nightly + cargo-fuzz.

<details>
<summary><b>Windows: add-ins, OpenCascade and the installer</b></summary>

```powershell
# OpenCascade runtime (STEP / IGES / BREP / ACIS solids), once
powershell -ExecutionPolicy Bypass -File tools\build-occt.ps1

# add-ins (the Autodesk API reference assemblies are restored by the scripts)
powershell -ExecutionPolicy Bypass -File revit-addin\build.ps1
powershell -ExecutionPolicy Bypass -File acad-addin\build.ps1
powershell -ExecutionPolicy Bypass -File navis-addin\build.ps1

# application and add-in installers
cargo build --release --features addins

# PBR material library, denoiser and software OpenGL, once
cargo run --release --bin fetch_pro_library
powershell -ExecutionPolicy Bypass -File tools\get-oidn.ps1
powershell -ExecutionPolicy Bypass -File tools\get-mesa.ps1

# setup wizard -> ManageBIM-Setup-<version>.exe
powershell -ExecutionPolicy Bypass -File tools\make-setup.ps1

# automated add-in test (AutoCAD / Plant 3D, Navisworks, Revit)
powershell -ExecutionPolicy Bypass -File tools\test-addins.ps1
```
</details>

<details>
<summary><b>Linux and FreeBSD packages</b></summary>

```bash
# Debian / Ubuntu build dependencies
sudo apt install pkg-config libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
cargo build --release --bin ManageBIM
bash packaging/linux/build-appimage.sh      # -> dist/ManageBIM-<version>-x86_64.AppImage

# FreeBSD
pkg install rust pkgconf libxkbcommon wayland mesa-libs
cargo build --release --bin ManageBIM
sh packaging/freebsd/build-tarball.sh       # -> dist/ManageBIM-<version>-freebsd-x86_64.tar.gz
```
</details>

<details>
<summary><b>Cross-compiling the Windows application from Linux</b></summary>

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu --bin ManageBIM --bin bimc-convert
```
</details>

**Continuous integration** — every push is built and tested on Windows, Linux and FreeBSD with [GitHub Actions](.github/workflows/build.yml), together with clippy and licence checks. A `v*` tag publishes the Windows setup, the Linux AppImage and the FreeBSD package to [Releases](https://github.com/Latinu2020/ManageBIM/releases).

| Folder | Content |
|---|---|
| `src/` | Application (egui / OpenGL), file readers, clash detection, model checker, renderer and path tracer, exporters |
| `src/bin/` | `bimc-convert` command-line converter and build tools |
| `revit-addin/`, `acad-addin/`, `navis-addin/` | C# add-ins |
| `installers/`, `packaging/` | Windows setup wizard; Linux AppImage and FreeBSD packaging |
| `tests/` | Integration, robustness and endurance tests |
| `tools/` | Build, packaging and add-in test scripts |

Further documentation: [BIMC file format](BIMC_FORMAT.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Third-party components](THIRD_PARTY.md)

---

## Project status and support

ManageBIM is under active development; releases follow [the changelog](CHANGELOG.md). Bug reports and feature requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues) — please include the ManageBIM version (**Help › About**), the operating system and, for crashes, `crash.log` from `%APPDATA%\ManageBIM` (Windows).

---

## License

ManageBIM is released under the [MIT License](LICENSE). Third-party components keep their own licences — Open CASCADE (LGPL-2.1, dynamically linked), Intel Open Image Denoise (Apache-2.0), Mesa (MIT), ufbx (MIT), Inter (SIL OFL 1.1), Phosphor icons (MIT) and Rust crates under MIT / Apache-2.0; see [THIRD_PARTY.md](THIRD_PARTY.md).

<sub>Autodesk, Revit, Navisworks, AutoCAD and Plant 3D are trademarks of Autodesk, Inc. ManageBIM is an independent project and is not affiliated with or endorsed by Autodesk.</sub>
