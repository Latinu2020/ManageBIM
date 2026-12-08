<div align="center">

<img src="docs/images/managebim-icon.png" width="104" alt="ManageBIM icon">

# ManageBIM

### Federated BIM review, coordination and presentation

Open IFC, Revit, Navisworks, AutoCAD / Plant 3D, STEP, point clouds and open city formats together; run clash detection and model checks; produce 2D drawings, reports and path-traced renders — and stay in sync with Revit and Navisworks.

[![Download for Windows](https://img.shields.io/badge/Download-Windows%20installer-2563eb?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Latinu2020/ManageBIM/releases/latest)
&nbsp;
[![All releases](https://img.shields.io/badge/Linux%20%C2%B7%20FreeBSD-all%20releases-334155?style=for-the-badge&logo=github)](https://github.com/Latinu2020/ManageBIM/releases)

[![Build](https://github.com/Latinu2020/ManageBIM/actions/workflows/build.yml/badge.svg)](https://github.com/Latinu2020/ManageBIM/actions/workflows/build.yml)
![Version](https://img.shields.io/badge/version-0.31.0--rc3-2563eb)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20FreeBSD-0078d4)
![Rust](https://img.shields.io/badge/built%20with-Rust-b7410e)
![License](https://img.shields.io/badge/license-MIT-16a34a)

**[Overview](#overview)** · **[Download](#download-and-install)** · **[What's new](#whats-new)** · **[Features](#features)** · **[Formats](#supported-formats)** · **[Gallery](#gallery)** · **[Add-ins](#add-ins-for-autodesk-products)** · **[AI / MCP](#ai-connection-mcp)** · **[Build](#building-from-source)**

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

| Platform | Download | Notes |
|---|---|---|
| **Windows 10 / 11** (x64) | [Windows installer 0.31.0-rc3](https://github.com/Latinu2020/ManageBIM/releases/download/v0.31.0-rc3/ManageBIM-Setup-0.31.0-rc3.exe) | Setup wizard with the Revit, Navisworks and AutoCAD / Plant 3D add-ins, the OpenCascade runtime, Intel Open Image Denoise, a software OpenGL fallback and the scanned PBR material library. Per-user install, no administrator rights. |
| **Windows portable** (x64) | [Portable package 0.30.26](https://github.com/Latinu2020/ManageBIM/releases/download/v0.30.26/ManageBIM-0.30.26-windows-x64-portable.zip) | The application only, no installation: unzip and run (no add-ins). |
| **Linux** (x86-64) | [AppImage 0.30.26](https://github.com/Latinu2020/ManageBIM/releases/download/v0.30.26/ManageBIM-0.30.26-x86_64.AppImage) | A single file: make it executable and run. |
| **FreeBSD** (x86-64) | [FreeBSD package 0.30.26](https://github.com/Latinu2020/ManageBIM/releases/download/v0.30.26/ManageBIM-0.30.26-freebsd-x86_64.tar.gz) | Unpack and run; requires the `mesa-libs` and `libxkbcommon` packages. |

All versions, with their release notes, are on the [Releases page](https://github.com/Latinu2020/ManageBIM/releases). The Windows link above points to the **0.31.0-rc3 pre-release**; the other platforms stay at the last stable release (0.30.26). 0.31.0-rc3 is a release candidate: the full test suite passes and the complete installer was verified, but it is **unsigned** (code signing will be added in the final 0.31.0).

**Windows notes**

- The installer is not yet code-signed. If SmartScreen appears, choose *More info › Run anyway*.
- For a silent installation run the installer with `/S`; add `/NoAddins` to install the application only.
- Installing over an older version replaces the application and the add-ins and keeps your settings.

**Do I need Revit, Navisworks or Plant 3D?** No. ManageBIM is a standalone application: IFC, DWG / DXF, STEP / IGES, glTF, OBJ, FBX, point clouds (E57, LAS / LAZ) and `.bimc` open without any Autodesk program, and clash detection, the Clash Map, the Dashboard reports, 2D drawings, renders, 4D and model checks all work on their own. Only the closed Autodesk formats (**NWD / NWC / NWF / RVT**) need an installed Navisworks to be opened — or export IFC from Revit — and the add-ins naturally need their host program. The installer offers each add-in only when that program is found.

**Linux / FreeBSD notes** — the Autodesk add-ins and the native STEP / IGES reader are Windows-only; everything else is identical.

**First steps** — open **Help › Demo** for a sample project (architecture, structure, MEP and a 4D schedule), press **Ctrl+K** for the command palette, or read **Help › Manual**.

---

## What's new

### 0.31.0-rc3

- **Report templates** (Dashboard › *Template*): choose the sections of the PDF / Word report and their order, add your company, logo, footer and accent colour.
- **Smooth interface size** (also Ctrl+- / Ctrl+= / Ctrl+0), **coloured ribbon icons** that stay readable on the light theme.
- **Revit files** opened with the built-in reader show the real level elevations.
- **DWG / DXF overlays and grids** are read in the background; the in-app updater installs only an installer whose SHA-256 matches.

### 0.31.0-rc1

**Design & polish**
- **Theme follows the OS** (light / dark, no restart), **Compact / Comfortable density**, a **command palette sorted by frequency** and a `Shift+/` shortcut cheat-sheet.
- **Task layout presets** for Coordination / Drawing / Review and accessibility options: focus ring, reduced motion, screen-reader labels.
- A clean, text-only ribbon with aligned tabs for a professional look.

**Drawings and coordination**
- **DWG/DXF import**: choose the layers before loading; **Bring into 3D** from the 2D preview imports all layers directly.
- The **2D CAD preview** fills the window and resizes correctly; pan and zoom are preserved.
- Multiple far-apart DWG/DXF drawings and Revit models: focus, zoom-to-selection and properties verified for every open file.
- **IFC export**: custom user property tabs can be mapped to IFC PropertySets.

**Privacy and cache**
- **Private mode**: do not remember recently opened files; **Clear recent on exit**.
- **Single-file cache**: the reader stamp and drawing lines/texts now live inside the `.bimc` file — no more `.bimc.meta` / `.bimc.lines` sidecars next to your models.

**Installer**
- OpenCascade, the scanned PBR library, Intel OIDN, Mesa software OpenGL and the Revit / AutoCAD / Navisworks add-in installers in one `ManageBIM-Setup.exe`. This pre-release is **unsigned** (SmartScreen: *More info › Run anyway*); signing will be added in the final 0.31.0.

### 0.30.26

**Background loading**
- **DWG/DXF**: `load_dxf`, `convert_dwg`, `convert_dwg_native` are now loaded in a background thread via `std::thread::spawn` + `mpsc::channel` (same pattern as `nwd2bimc` / cad2d 2D window); UI never blocks on drawing load.
- **.bimd publish/open**: `publish_bimd_bg()` / `open_bimd_bg()` run in a separate thread with progress reporting; `poll_bimd_jobs()` polls results from the main loop.
- **E57 streaming read**: TODO noted — currently reads whole file into memory; incremental/page-by-page streaming planned.

### 0.30.25

**Interface**
- A new application bar with the ManageBIM mark, the open project as a chip and the actions grouped on the right.
- The ribbon marks the active tab with a rounded accent underline and a hairline under the tab strip; the status bar is drawn as its own surface.
- The setup wizard has a title strip, a rounded banner and clearer component cards.

**Revit models, directly**
- `.rvt` files open with a built-in reader (the pure-Rust `rvt` library), no Revit installation needed: element types, names, levels and properties come from the project's IFC export, with a glTF fallback and Navisworks as the last resort.

**Levels and grids you can edit**
- The levels and grids received with a model (including Revit / IFC) can be renamed, moved, added and deleted: *Edit the model's levels / grids* takes a copy, *Remove all* hides them. The model itself is never changed, and an empty list no longer falls back to the model's own levels.

**Workflow**
- 19 nodes (count, limit, sort, expand type, zoom, colour, clear colour, section, viewpoint, CSV export, show all, and the original ones), a topological run order and a *Rhai* button that exports the graph as a `.rhai` script.

**Visual styles**
- Realistic, Shaded, Concept, Hidden and Wireframe are clearly different also with materials assigned: saturated flat materials for Shaded, warm clay for Concept and near-white ink lines for Hidden.

**LandXML**
- Parcels, alignment profiles, plan features / feature lines, pipe networks and pipe structures open next to TIN surfaces and COGO points.

**Start**
- The Start button moved from the ribbon into the application bar, above the ribbon.

### 0.30.24

**Coordinates far from the origin**
- **Stray elements warning** - a model with a few elements far from the rest (a survey point, a 2 km box) is flagged when it opens, with how many and how far.
- **File coordinates** - a model placed at the project origin can go back to the position it has in its file, and the 32-bit precision at that distance is shown.
- **64-bit readers** - glTF and FBX apply their node transforms in 64-bit, and glTF / FBX write 32-bit only in the local coordinates every model is stored in.

**Coordination**
- **Revit: comments and Return all issues** - the status and a comment typed in Revit come back to ManageBIM, and one status and comment can be sent for every issue at once (the coordination meeting).
- **Changed in the last update** - the Viewpoints / Issues panel lists every issue the add-ins updated since the last read.

**Model health**
- **The project's own rules count** - every enabled Model Checker / IDS rule is a health check (weight 5), and the Excel report lists the rule checks.
- **History chart and project comparison** - the score over time is drawn as a chart, and *Compare with project...* reads the last snapshot of another `.bimr`.

**Reliability**
- **Safety fixes from the audit** - a crafted `.bimd` can no longer write outside its folder, the OpenCascade workers end with the application (also after a crash), a cancelled Navisworks conversion no longer leaves Navisworks running, and a STEP / IFC file with deeply nested values is stopped instead of overflowing the stack.

### 0.30.23

**Files and standards**
- **STEP / IGES / DWG keep their data** - material and density, volume, area and mass, the user attributes of the file and the product data of STEP parts, and the XDATA of DWG objects become properties that the Model Checker, IDS and the IFC export use.
- **Sets → IFC** - a set can be exported as other entities: its own IFC class, a new name from a template (`Door {n3} - {Level}`) and extra properties, saved with the project.
- **IFC export and IDS checked against the standards** - the exported IFC4 file is validated entity by entity against the IFC4 schema and IDS 1.0 (exclusive bounds, lengths, required / prohibited specifications, partOf) is covered by conformance tests; the errors they found are fixed.

**Reliability**
- **OpenCascade in its own process** - a damaged STEP / IGES file or DWG solid that crashes the reader can no longer close ManageBIM.

### 0.30.22

**Workflows**
- **Workflow** - a canvas of nodes for the routines of a coordinator: find elements by type, level or a property rule, filter them, then set a property, select, hide or isolate, create an issue, or report. The types, levels, properties and values are chosen from lists scanned from the model, and a **Selection** node starts from the elements you select with the mouse. **Preview** shows what would happen without changing the model; **Run** does it. Workflows are saved in the project, in a library next to the scripts, or in any file, and the Script tab has a Workflow group.

**Rendering**
- **Path trace: Cancel stops at once** - a cancelled render keeps its image and no longer runs the denoiser, and the processor render stops within a fraction of a second instead of finishing the sample in progress.

### 0.30.21

**Coordination**
- **Assistant-guided review.** An AI assistant (or the rules of the application, offline, with no AI) proposes the changes of a review - the critical clashes with the recommendation, an issue for the author of every failing check, one level at a time - and you approve or reject every step. Nothing changes until you approve it.
- **Model health.** A score from 0 to 100 and a grade for every discipline, the trend between versions kept in the project, an Excel report, and the figures in the Dashboard, the PDF and the Word report.
- **Issues round trip with Revit and Navisworks.** A fix in a new version resolves the issue by itself, and the status set in Navisworks or Revit comes back. Live Link started in Revit or Navisworks starts in ManageBIM too.
- **A dynamic Dashboard** with filters, and PDF / Word reports that follow the filter, with the right picture on every clash.

**Add-ins**
- **Revit: Levels and Walk path** - the levels and the walk path drawn in ManageBIM become Revit levels with floor plans, and perspective views along the path.
- **Navisworks: Send selection** sends the whole element, with all its properties, when you select a part of it.

**Drawings and site**
- **Point clouds in the 2D section as a contour** - straight lines with closed corners and polylines for curves, with the dots kept under them; thickness, tolerance and noise are settings.
- **Web viewer for the site** - the exported HTML has the issues with their markups and text, and the clashes, each with a click that shows it; notes and status written on site are downloaded and imported into ManageBIM.
- Models placed millions of metres from the origin keep their precision.

### Recent releases

| Version | Highlights |
|---|---|
| **0.30.21** | **Assistant-guided review** (AI or offline), **model health**, the issue round trip with Revit and Navisworks, point clouds as a contour in the 2D section, a web viewer for the site |
| **0.30.20** | **Very large models** open (simplified while read), Navisworks **Send selection**, streamed point clouds with contour points in the 2D View |
| **0.30.19** | **Markups and issues on the Clash Map**, a Dashboard comparison with the previous run, large point clouds and the Open dialog |
| **0.30.18** | **Clash Map top-down plan** — cut at the green top of the section box, with the 2D View left untouched · start page with a way back to the model, and new files opening in a new window · crash diagnostics (local only) · complete Romanian translation |
| **0.30.17** | **Navisworks Live Link with Revit models** — selection follows in both directions, also for Revit models in NWC · a Clash Map window that fits the screen |

<table>
<tr>
<td width="50%"><img src="docs/images/clash-map.png" alt="Clash Map"><br><sub><b>Clash Map</b> — a plan of the storey with every clash, its coordinates and a technical recommendation.</sub></td>
<td width="50%"><img src="docs/images/dashboard.png" alt="Dashboard"><br><sub><b>Dashboard</b> — project health, resolved %, critical open and the priority clashes, also in the PDF and Word reports.</sub></td>
</tr>
</table>

<details>
<summary><b>Earlier releases</b></summary>

- **0.30.16** — Live Link in every program (the selection framed in Navisworks and Revit), icons for AutoCAD / Plant 3D, clash advice to your own clearances.
- **0.30.15** — technical clash resolution (reroute and penetrations with real sizes), the Navisworks ManageBIM tab, night light.
- **0.30.14** — a cleaner ribbon in every add-in, a more detailed Dashboard (health score, priority clashes), renders above 2K up to 30× faster in the preview.
- **0.30.7 – 0.30.13** — the Clash Map as a real plan clipped to the section box, glass and curtain walls visible from Navisworks, GPU texture budget, Navisworks Live Link and a local bridge for assistants.
- **0.30.0 – 0.30.6** — the 2D Clash Map with move suggestions, panel management, PBR textures up to 8K, one-click start of the AI connection.
- **0.29.6** — first-run welcome, search in Settings, High Contrast theme, workspace presets, colour-blind safe clash colours, contextual help.
- **0.29.5** — headless model checks for continuous integration, 5D cost estimation, performance measurement from assistants.
- **0.29.0 – 0.29.2** — GPU path tracing and the interactive Ray Trace view, multi-bounce light, all length units, Level and Storey Manager, the Dashboard report.

</details>

Complete history: [Changelog](CHANGELOG.md) · Planned work: [Roadmap](ROADMAP.md) · Interface guidelines: [Design](docs/DESIGN.md)

---

## Features

<details open>
<summary><b>Model review</b></summary>

- **Federated models** from IFC, Revit and Navisworks (through the add-ins), AutoCAD / Plant 3D, STEP, glTF, point clouds and open city formats — see [Supported formats](#supported-formats).
- **Selection Tree** grouped by any property, **Property Tree**, **Find Items** with conditions, selection and search **sets**, **Smart sets** with live value counts and plain-language search, **Select Same Type / Category**.
- **Navigation** like Navisworks: orbit, pan, walk with gravity and collision, ViewCube, viewpoints, walk paths and animations; adaptive level of detail on large models.
- **Visual styles**: Realistic, Shaded, Concept, Wireframe and Hidden line; sun shadows by date, time and location.
- **Point clouds**: one item per scan, LAS split by classification with intensity, returns and GPS time; colour by elevation; measurements snap to scan points; large scans stream in with a controlled memory use; the cut through a scan is drawn in 2D as contour points.
- **Very large models**: a model that does not fit in memory opens simplified while it is read - every element, name and property is kept; a Navisworks selection can be sent on its own.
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
- **Reports** — an interactive project **Dashboard**: filter by test, location, responsible, model, status, severity or text, click an indicator or a bar to drill down, and export exactly that view to PDF or Word, with a sheet and picture for every open clash and every viewpoint that passes the filter.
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
| Revit (`.rvt`) | ● | | Built-in reader (IFC export, no Revit needed); the add-in sends `.bimc` |
| Navisworks (`.nwd`, `.nwc`, `.nwf`) | ● | | Through Navisworks; the add-in sends `.bimc` |
| DWG / DXF (AutoCAD, Plant 3D) | ● | ● | Plant 3D properties, block attributes, XDATA; 2D drawings and sheets on export |
| LandXML (`.landxml`, `.xml`) | ● | | Civil 3D / OpenRoads: TIN surfaces, alignments with profiles, parcels, plan features / feature lines, pipe networks (pipes and structures), COGO points |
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
| **Navisworks Manage / Simulate** | 2022 – 2026 | Ribbon tab **ManageBIM**: *Send to ManageBIM*, *Send selection*, *Export BIMC* · *Issues*, *Coordination*, *Levels*, *Walk path* · *Live Link* (selection sync, *Zoom to selection*) · *ManageBIM* (all commands) |
| **AutoCAD / Plant 3D** | 2021 and later | Ribbon tab **ManageBIM**: *Send to ManageBIM ▾* (`BIMCSEND`, `BIMCEXPORT`, `MBLEVELS`), *Reference ▾* (`MBREFERENCE`, `MBREFRELOAD`, `MBREFUNLOAD`) |

The add-ins are installed per user by the setup wizard. Every command runs inside an error guard: an unexpected error is logged locally and shown in ManageBIM, and never closes the host program.

---

## AI connection (MCP)

ManageBIM includes a local [Model Context Protocol](https://modelcontextprotocol.io) server (**Share › AI connection**). Assistants such as Claude Code, Claude Desktop, OpenCode, VS Code or local Ollama models can find elements, read properties, select, hide and isolate, set properties, run clash tests and scripts, change the render settings and capture the 3D view.

- Off by default; listens on `127.0.0.1` only and requires a bearer token.
- Ready-to-copy client configurations in the AI connection window; a stdio bridge is included for clients that need it.
- A read-only mode blocks every tool that changes the model.
- Assistants can run the model checks, read performance figures and the render status, price quantities against a catalogue (5D) and capture the live 3D view, so a whole review can be automated and verified.

---

## System requirements

- **Operating system**: Windows 10 / 11 64-bit, Linux x86-64 (X11 or Wayland) or FreeBSD 14 x86-64.
- **Graphics**: OpenGL 3.3. On Windows, systems without it (virtual machines, older Remote Desktop) fall back automatically to the included software OpenGL.
- **Memory**: 8 GB RAM recommended for large federated models and point clouds.
- **Windows dependencies**: none — no Visual C++ Redistributable, no .NET, no administrator rights. The add-ins use the .NET runtime of the host program.

---

## Building from source

ManageBIM is written in Rust and builds with a single command:

```bash
git clone https://github.com/Latinu2020/ManageBIM.git
cd ManageBIM
cargo build --release
cargo test --release
```

The repository is self-contained. The OpenCascade runtime (STEP / IGES / BREP) and the Autodesk add-ins are optional: without them the application builds and runs, and those formats report that the runtime is missing. The Windows installer, the add-ins, the Linux AppImage and the FreeBSD package, cross-compilation and the release checks are described in the **[developer guide](docs/BUILDING.md)**. Every push is built and tested on Windows, Linux and FreeBSD with [GitHub Actions](.github/workflows/build.yml), together with static analysis and licence checks; a version tag publishes the installer and the packages to [Releases](https://github.com/Latinu2020/ManageBIM/releases).

Further documentation: [BIMC file format](BIMC_FORMAT.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Third-party components](THIRD_PARTY.md)

---

## Project status and support

ManageBIM is under active development; releases follow [the changelog](CHANGELOG.md). Bug reports and feature requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues) — please include the ManageBIM version (**Help › About**), the operating system and, for crashes, the report from **Help › Diagnostics** or **Help › Open crash log** (both stay on your computer).

---

## License

ManageBIM is released under the [MIT License](LICENSE). Third-party components keep their own licences — Open CASCADE (LGPL-2.1, dynamically linked), Intel Open Image Denoise (Apache-2.0), Mesa (MIT), ufbx (MIT), Inter (SIL OFL 1.1), Phosphor icons (MIT) and Rust crates under MIT / Apache-2.0; see [THIRD_PARTY.md](THIRD_PARTY.md).

<sub>Autodesk, Revit, Navisworks, AutoCAD and Plant 3D are trademarks of Autodesk, Inc. ManageBIM is an independent project and is not affiliated with or endorsed by Autodesk.</sub>
