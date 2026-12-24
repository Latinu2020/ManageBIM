<div align="center">

<img src="docs/images/managebim-icon.png" width="104" alt="ManageBIM icon">

# ManageBIM

### Federated BIM review, coordination and presentation

Open IFC, Revit, Navisworks (NWD / NWC, without Navisworks), AutoCAD / Plant 3D, STEP, point clouds and open city formats together; run clash detection and model checks; produce 2D drawings, reports and path-traced renders — and stay in sync with Revit and Navisworks.

[![Download](https://img.shields.io/badge/Download-latest%20stable-2563eb?style=for-the-badge&logo=github&logoColor=white)](https://github.com/Latinu2020/ManageBIM/releases/latest)
&nbsp;
[![All releases](https://img.shields.io/badge/All%20releases-and%20previews-334155?style=for-the-badge&logo=github)](https://github.com/Latinu2020/ManageBIM/releases)

[![Build](https://github.com/Latinu2020/ManageBIM/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Latinu2020/ManageBIM/actions/workflows/ci.yml)
[![Stable](https://img.shields.io/github/v/release/Latinu2020/ManageBIM?label=stable&color=16a34a)](https://github.com/Latinu2020/ManageBIM/releases/latest)
[![Preview](https://img.shields.io/github/v/release/Latinu2020/ManageBIM?include_prereleases&label=preview&color=d97706)](https://github.com/Latinu2020/ManageBIM/releases)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux%20%7C%20FreeBSD-0078d4)
![Rust](https://img.shields.io/badge/built%20with-Rust-b7410e)
[![License](https://img.shields.io/badge/license-MIT-16a34a)](LICENSE)

**[Overview](#overview)** · **[Download](#download-and-install)** · **[Features](#features)** · **[Formats](#supported-formats)** · **[Gallery](#gallery)** · **[Add-ins](#add-ins-for-autodesk-products)** · **[AI / MCP](#ai-connection-mcp)** · **[What's new](#whats-new)** · **[Build](#building-from-source)**

<img src="docs/images/main-window.png" alt="ManageBIM main window" width="920">

<sub>Two federated IFC models (architecture + MEP) with levels, the selection tree and the ViewCube, on the dark theme.</sub>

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
| **Open standards** | IFC 2x3 / IFC4 (MVD), BCF 2.1 / 3.0, IDS 1.0, bSDD, CityJSON, 3D Tiles, USD, 3MF, E57 / LAS / LAZ / RCS / RCP, glTF, MaterialX. |
| **Free and open source** | MIT licence. No account and no subscription. |

**A typical review**

1. **Open** the models of every discipline together (IFC, Revit and Navisworks files, DWG, point clouds).
2. **Check** them: model checks (IDS), clash detection, provisions for void, headroom and egress.
3. **Draw and present**: sections, 2D sheets in PDF / DWG, renders and videos.
4. **Share**: BCF issues, reports (PDF, Word, Excel), a single-file web viewer, and answers back to Revit and Navisworks.

<table>
<tr>
<td width="50%"><img src="docs/gifs/compare-heatmap.gif" alt="Compare with deviation heatmap"><br><sub><b>Revision comparison</b> — every surface is measured against the previous version and painted with a deviation heatmap.</sub></td>
<td width="50%"><img src="docs/gifs/multiview.gif" alt="Multi-view drawing"><br><sub><b>Multi-view drawing</b> — all faces of the section box on one sheet, with live preview and export to PDF or DWG at 1:1.</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/gifs/walk-path-scan.gif" alt="Walk path on a point cloud"><br><sub><b>Walk paths on scans</b> — points snap onto the point cloud; segment lengths, directions and a live preview.</sub></td>
<td width="50%"><img src="docs/images/viewcube.png" alt="ViewCube on the dark and the light theme"><br><sub><b>ViewCube</b> — bevelled faces, 26 directions, the north on a plain disc and arrows to the neighbouring faces; dark and light theme.</sub></td>
</tr>
</table>

---

## Download and install

Open the **[latest stable release](https://github.com/Latinu2020/ManageBIM/releases/latest)** and take the file for your system from *Assets*:

| Platform | File | Notes |
|---|---|---|
| **Windows 10 / 11** (x64), recommended | `ManageBIM-Setup-<version>.exe` | Setup wizard with the Revit, Navisworks and AutoCAD / Plant 3D add-ins, the OpenCascade runtime, Intel Open Image Denoise, a software OpenGL fallback and the scanned PBR material library. Per-user install, no administrator rights. |
| **Windows portable** (x64) | `ManageBIM-<version>-windows-x64-portable.zip` | The application only: unzip and run (no add-ins; STEP, IGES and FreeCAD files need the setup version). |
| **Linux** (x86-64) | `ManageBIM-<version>-x86_64.AppImage` | A single file: make it executable and run. |
| **FreeBSD** (x86-64) | `ManageBIM-<version>-freebsd-x86_64.tar.gz` | Unpack and run; requires the `mesa-libs` and `libxkbcommon` packages. |

**Preview versions** (release candidates, marked *Pre-release*) are on the [Releases page](https://github.com/Latinu2020/ManageBIM/releases). They carry the newest features for testing; for project work use the stable release.

**Windows notes**

- The installer is not yet code-signed. If SmartScreen appears, choose *More info › Run anyway*.
- For a silent installation run the installer with `/S`; add `/NoAddins` to install the application only.
- Installing over an older version replaces the application and the add-ins and keeps your settings.

**Do I need Revit, Navisworks or Plant 3D?** No. ManageBIM is a standalone application: IFC, DWG / DXF, STEP / IGES, glTF, OBJ, FBX, Navisworks NWD / NWC (recent versions), point clouds (E57, LAS / LAZ) and `.bimc` open without any Autodesk program, and clash detection, the Clash Map, the Dashboard reports, 2D drawings, renders, 4D and model checks all work on their own. Only NWF and older NWD / NWC files need an installed Navisworks to be opened — or export IFC from Revit — and the add-ins naturally need their host program. The installer offers each add-in only when that program is found.

**Linux / FreeBSD notes** — the Autodesk add-ins and the native STEP / IGES reader are Windows-only; everything else is identical.

**First steps** — open **Help › Demo** for a sample project (architecture, structure, MEP and a 4D schedule), press **Ctrl+K** for the command palette, or read **Help › Manual**.

---

## Features

<details open>
<summary><b>Model review</b></summary>

- **Federated models** from IFC, Revit, Navisworks (NWD / NWC open directly) and AutoCAD / Plant 3D (through the add-ins or directly), STEP, glTF, point clouds and open city formats — see [Supported formats](#supported-formats).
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
| Revit (`.rvt`) | ● | | Built-in reader, no Revit needed: best for Revit 2023 - 2025, experimental for older and newer versions; the add-in sends `.bimc` with the exact geometry |
| Navisworks (`.nwd`, `.nwc`) | ● | | Built-in reader: tree, properties, colours and geometry, no Navisworks needed. Files saved by an old Navisworks and `.nwf` open through the installed Navisworks; the add-in sends `.bimc` |
| DWG / DXF (AutoCAD, Plant 3D) | ● | ● | Plant 3D properties, block attributes, XDATA; 2D drawings and sheets on export |
| LandXML (`.landxml`, `.xml`) | ● | | Civil 3D / OpenRoads: TIN surfaces, alignments with profiles, parcels, plan features / feature lines, pipe networks (pipes and structures), COGO points |
| STEP / IGES / BREP / FCStd | ● | | OpenCascade runtime (Windows) |
| glTF / GLB | ● | ● | `EXT_structural_metadata` |
| FBX, OBJ, STL, PLY | ● | | |
| CityJSON / CityJSONSeq, 3D Tiles 1.0 / 1.1 | ● | | Attributes, LoD, semantic surfaces, batch tables |
| USD (`.usda`), 3MF | ● | | |
| E57, LAS, LAZ, RCS, RCP | ● | | Per-scan items, classification, intensity, GPS time (RCS: one scan per file, colour or intensity; RCP: opens its scans) |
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
<td width="50%"><img src="docs/images/clash-map.png" alt="Clash Map"><br><sub><b>Clash Map</b> — a plan of the storey with every clash, its coordinates and a technical recommendation.</sub></td>
<td width="50%"><img src="docs/images/dashboard.png" alt="Dashboard"><br><sub><b>Dashboard</b> — project health, resolved %, critical open and the priority clashes, also in the PDF and Word reports.</sub></td>
</tr>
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

## What's new

**0.35.0-rc11** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Many files** | Files appended together wait in a queue, so they no longer fill the memory; *Open* stops the ones still being read |
| **Draft preview** | The DWG / DXF window keeps its size with a short list of layers |
| **Revit** | A `.rvt` the built-in reader cannot open shows why and asks before Navisworks converts it |

**0.35.0-rc10** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **2D drawings** | Large Revit projects with many close grids keep their scale and the window no longer freezes; no false lines across walls; shorter wall labels |
| **Web viewer** | Notes are typed without pressing the shortcuts of the page, two fingers zoom on a phone, statuses from site stay in step |

**0.35.0-rc9** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Revit** | `.rvt` files open with their real geometry (doors, windows, furniture, equipment), without conversion |
| **DWG / DXF** | They open from the start page too, and only the ticked layers are imported |
| **Coordination** | A compact Clash Detective, even dashboard cards, better text contrast; limits and *open only* for each section of a report |
| **BCF / IDS** | Section planes, colours, hidden elements and several views per issue; `partOf` with every relation |
| **Romanian** | The messages, the manual and the clash advice; a first project in ten minutes in the manual |

**0.35.0-rc8** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Site** | One .html file with the model, issues, clashes, notes and photos; *Site updates* previews a file before importing it and can write the page again |
| **Coordination** | The objects are see-through in 3D, with a button to switch them off |
| **Add-ins** | The setup carries the add-in for AutoCAD / Plant 3D 2025 again |

**0.35.0-rc7** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Site updates** | Notes and photos can be added, edited and deleted; the web viewer carries only the last note of each clash and issue |
| **Web viewer** | *Save HTML* keeps the notes and photos inside the page, and the page can be imported back |
| **2D drawings** | Element labels stand outside the elements, with short aligned arrows |
| **Interface** | New title font and filled icons, a button for the grids, a clash panel that keeps its height, coordination objects outlined over the model |

**0.35.0-rc6** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **BCF** | The 3.0 export follows the buildingSMART schema; elements without an IFC GUID (Revit, Navisworks, DWG) are found when a BCF is imported |

**0.35.0-rc5** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Start** | A friendlier start page: large buttons, the recent files with a picture of the model, a shorter welcome |
| **Romanian** | The whole interface follows the language setting: ribbon, bars, Settings, panels, dialogs, command palette, workflow |
| **Panels** | They fit in a narrow place at the sides; Properties shortens long texts; search in Settings works while typing |

**0.35.0-rc4** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Point clouds** | A LAZ file with a damaged chunk table can no longer close the application |

**0.35.0-rc3** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Point clouds** | A damaged LAZ file is reported as an error instead of stopping the application |

**0.35.0-rc2** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Very large models** | A simplified model is cached too: BCP-FM (34 million triangles) opens in about 25 s instead of 163 s; the NWD read is a third faster; the 3D view of it runs at about 15 ms a frame |
| **Interface** | The ribbon cards all end on the same line and the docked panels sit flush under the ribbon; the Settings window opens on the start page |

**0.35.0-rc1** (December 2026, release candidate)

| Area | Changes |
|---|---|
| **Interface** | New interface library (egui 0.38.1); the look stays the same, please report any difference |
| **Site notes** | A photo removed on site, or a deleted note, no longer stays in the history in ManageBIM; the notes page of the web viewer redesigned |

**0.33.3** (December 2026)

| Area | Changes |
|---|---|
| **Windows** | *Grids* and *Levels* redone: tools in one bar, a plan preview of the axes, labels that do not overlap |
| **Quality** | The web viewer is tested in a headless browser on every push |

**0.33.2** (December 2026)

| Area | Changes |
|---|---|
| **Coordination** | Meeting minutes as a Word file and a handover check |
| **Site** | *Send notes* on a PC too; a redone *Site updates* window |
| **3D view** | Small, discreet level marks |
| **Point clouds** | E57 scans open with much less memory |
| **Installer** | A new look; your files in the chosen folder are kept |

**0.33.1** (December 2026)

| Area | Changes |
|---|---|
| **Site updates** | One window with the clashes and issues from site, their photos and notes; *Share › Site updates* |
| **Shared folder** | Shown in the status bar - green when connected |
| **Web viewer** | *Download notes* / *Send notes* at the top of the page |

**0.33.0** (December 2026)

| Area | Changes |
|---|---|
| **Site notes** | A photo on every note in the web viewer; notes sent from the phone to the shared folder are applied by themselves |
| **Web viewer for phones** | *Share › For phones*: a large model simplified to 1.5 M triangles, smooth on a phone |
| **Undo** | Also clash statuses, viewpoints, sets, measures, grids, levels and moved models |
| **Section box** | The 2D View and the Clash Map follow the box without freezing (about 6 ms a step) |
| **Very large models** | Another 1 GB less memory on a 1.3 GB model |
| **Look** | Status colours that follow the theme |

<details>
<summary><b>0.32.3</b></summary>

| Area | Changes |
|---|---|
| **Point clouds** | Autodesk ReCap scans (`.rcs`) and projects (`.rcp`) open directly |
| **Very large models** | About 40 % less memory on a 1.3 GB model, a shorter wait before it is shown and a quick close |
| **Guided review** | A step that groups the clashes of one element; the decisions are kept in the project |
| **Grids and levels** | Bays written short (`3x6, 7.5`); N storeys added at once |
| **2D sheets** | Grid bubbles at both ends, level labels that do not cover each other, levels dashed in green, nothing outside the sheet frame |
| **Navisworks** | NWD and NWC files open without Navisworks: tree, properties, colours and geometry. A 1.3 GB model with 728 000 elements is read in about four minutes, and the last step before it is shown takes seconds instead of a minute |
| **Clashes** | Excel report with images; coordination objects, headroom and egress shown with the clashes; clearer Clash Detective panel |
| **Large models** | Keep their shapes when they are simplified to fit in memory |

</details>

<details>
<summary><b>0.31.x - design, reliability, IFC</b></summary>

| Area | Changes |
|---|---|
| **Look** | Cleaner ribbon with larger icons in the colour of their group, a new dark ViewCube with bevelled edges, theme that follows the operating system, compact / comfortable density, accessibility options |
| **Reliability** | A project can no longer be saved while its models are still loading, the previous `.bimd` is kept in the application data folder, a model that does not load stays in the project; updates are installed only with a matching SHA-256 |
| **IFC** | Walls with many openings no longer exhaust the memory (a 177 MB sample that asked for 16 GB loads in seconds); elements with a single faulty triangle are no longer dropped |
| **Reports and drawings** | Editable PDF / Word report templates, layer choice before DWG / DXF import, **Bring into 3D** from the Draft preview |
| **Privacy** | Private mode without recent files; one `.bimc` cache file, no sidecar files next to your models |
</details>

The installer is not code-signed yet. To go back to 0.33.3 see [Going back](docs/ROLLBACK.md): projects, caches and settings stay.

Complete history: [Changelog](CHANGELOG.md) · Planned work: [Roadmap](ROADMAP.md) · Interface guidelines: [Design](docs/DESIGN.md)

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
cargo test            # the fast way: no --release, a few minutes
```

The repository is self-contained. The OpenCascade runtime (STEP / IGES / BREP) and the Autodesk add-ins are optional: without them the application builds and runs, and those formats report that the runtime is missing. The Windows installer, the add-ins, the Linux AppImage and the FreeBSD package, cross-compilation and the release checks are described in the **[developer guide](docs/BUILDING.md)**. Every push is built and tested on Windows, Linux and FreeBSD with [GitHub Actions](.github/workflows/ci.yml), together with static analysis and licence checks; [publishing a release](docs/BUILDING.md#publishing-a-release) is one command.

Further documentation: [BIMC file format](BIMC_FORMAT.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Third-party components](THIRD_PARTY.md) · [Going back to 0.33.3](docs/ROLLBACK.md)

---

## Project status and support

ManageBIM is under active development; releases follow [the changelog](CHANGELOG.md). Bug reports and feature requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues) — please include the ManageBIM version (**Help › About**), the operating system and, for crashes, the report from **Help › Diagnostics** or **Help › Open crash log** (both stay on your computer). Security problems are reported privately, see [SECURITY.md](SECURITY.md); to work on the code, start with [CONTRIBUTING.md](CONTRIBUTING.md).

---

## License

ManageBIM is released under the [MIT License](LICENSE). Third-party components keep their own licences — Open CASCADE (LGPL-2.1, dynamically linked), Intel Open Image Denoise (Apache-2.0), Mesa (MIT), ufbx (MIT), Inter (SIL OFL 1.1), Phosphor icons (MIT) and Rust crates under MIT / Apache-2.0; see [THIRD_PARTY.md](THIRD_PARTY.md).

<sub>Autodesk, Revit, Navisworks, AutoCAD and Plant 3D are trademarks of Autodesk, Inc. ManageBIM is an independent project and is not affiliated with or endorsed by Autodesk.</sub>
