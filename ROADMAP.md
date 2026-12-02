# ManageBIM roadmap

What remains. Done items are in [CHANGELOG.md](CHANGELOG.md); a full feature index is in
[FEATURE_BACKLOG.md](FEATURE_BACKLOG.md).

## 0.30.19 — done 2026-12-02 (what is left from this list is marked [ ])

Done locally, NOT committed yet (waiting for the user's "da"):
- [x] **LAZ / LAS over 1 GiB decompressed** opened as "damaged header" (`src/e57.rs`, ceiling 1 → 3 GiB). Real file `G_Sw_Anny.laz` (218 MB, 33 M points): opens in 14 s, 240 FPS at 50 % display.
- [x] **Recent list duplicates** (same file with `/` and `\`) merged (`src/theme.rs` `add_recent`).
- [x] **Open Model dialog**: first filters are "ManageBIM models (BIMC, BIMD)" (default) and "ManageBIM project (BIMR)" (`src/app/transforms.rs`).
- [x] **README** updated to 0.30.18 (badge, download table, What's new).
- [x] `examples/draw_bench.rs` (C1 culling: 13 ms for 12 M triangles), `examples/las_bench.rs` (point cloud open time).
- [x] `tools/fuzz.ps1`: puts the Visual Studio ASAN runtime on PATH (0xc0000135 = DLL not found), passes `-max_total_time` correctly. Nightly + cargo-fuzz installed on this PC.
- [x] NWD through the converter verified: `ice stadium.nwd` 16,535 elements / 1.44 M triangles in 55 s, 97 FPS.

To do, in this order:
1. [ ] Read the result of the full `cargo test --release` run and of the fuzz run (`hdri`, `bimc`, `las`, 90 s each); fix anything they find.
2. [ ] CHANGELOG section for the next version with the items above.
3. [ ] Build the local installer (same version until the user asks for a new one), user tests, "da" → commit + push.
4. [ ] Optional checks: the other Navisworks samples (bathcity, snowmobile, enviro-dome); open the new Open-dialog filters in the real dialog.
5. [ ] Still open from below: code signing (needs the certificate), C1 instancing / occlusion culling (only if a real model is slow on the GPU).

New items (agreed 2026-12-02), after the steps above:
6. [x] **Clash Map legend check** (checked 2026-12-02 on Block A: CLASHES 57 = status rows = the 57/165 in the footer; dots, legend and bounds use one visibility rule. A clash panned out of view is not drawn but still counted - by design): verify that the legend at the bottom of the Clash Map shows every clash correctly (count per status / colour matches the dots on the plan and the clash list; nothing missing or doubled).
7. [ ] **Streaming point clouds**: read LAS / LAZ in chunks at the displayed density instead of decompressing the whole file in memory (today 1.1 GB for a 33 M point scan, 3 GiB ceiling) - opens 100 M+ point scans with less memory.
8. [x] **NWD first-open message**: while Navisworks converts in the background, show "Navisworks is converting (~1 min); next time it opens instantly" with the progress, so the first open does not look frozen.
9. [x] **Tests for Open / Recent**: recent list with `/` and `\` paths (one entry), a LAZ header above 1 GiB decompressed (accepted), a damaged header (rejected without a huge allocation).
10. [x] **Clash Map → issue**: *Issue* button + flag markers on the Clash Map (done). Still open: sending to ACC (no ACC account available - excluded for now; BCF export of viewpoints already exists).
11. [x] **Clash comparison between runs**: resolved / new / still open between two clash runs, shown in the Dashboard (for coordination meetings).

## Current build — 0.30.19 (2026-12-02)

0.30.14 – 0.30.19 done:
- [x] Add-in ribbons: Revit 4 controls (Send ▾, Coordinate ▾, Live Link, ManageBIM) with working icons; AutoCAD / Plant 3D one panel with two split buttons; **Navisworks its own ManageBIM tab** with per-command icons (verified in Manage 2025).
- [x] Navisworks Live Link zooms to the selection received from ManageBIM / Revit.
- [x] Dashboard: health score, resolved %, critical open, priority clashes, open by responsible / location / models; report images always show the clash.
- [x] Clash Map: automatic storey section box + Top plane slider, scale bar, north arrow, hover cards, X / Y / Z coordinates, **technical reroute / penetration recommendations** (`src/clash_advice.rs`).
- [x] Renders above 2K: preview 311 ms → ~10 ms per refresh at 4K, linear scaling (4K 64 spp 18 s); night light slider.
- [x] Release checks: `backcheck.ps1` really fails now; `test-dashboard.ps1` and `test-render.ps1` in `verify-release.ps1`; installer "What's new" from the CHANGELOG.

### Open — recommended next
0. [x] **Done in 0.30.18 — Clash Map: top-down cut plan.** The plan is cut at the Top plane and must show everything seen from that plane **looking down** to the storey floor, like a real floor plan: what the plane cuts (walls, columns, beams, ducts - thick cut lines + hatch) **and** everything below it in projection (slab edges, beams, openings, services - thin visible lines, hidden ones dashed). Today a low Top plane (e.g. 0.30 m) cuts only the columns and the slab / beams below do not appear (screenshot from the user, 2026-12-01). Moving the slider must keep the plan and the 3D section box in step; the PDF / DWG export uses the same drawing.
   - **The Top plane slider follows the top-down cut**: it starts at the top of the storey and moves the cut plane **down** towards the floor (top of the slider = top of the storey, bottom = the floor), showing the height of the plane above the level; while it moves, the plan (cut + everything below in projection), the clashes shown and the 3D section box top update together, live.
   - **Opening the Clash Map shows the Top face in green** on the section box, so the 3D view shows the plane the plan is cut from.
   - **Do NOT touch the 2D View window** (2D Drawing Preview): the green face it uses is `Settings > 2D view` (`cad_view`) and must stay exactly as the user picked it - the Clash Map draws its own Top highlight and never reads or changes that setting (user requirement, 2026-12-01).
1. [x] **Manual pass in AutoCAD / Plant 3D** (done 0.30.18 in Plant 3D 2025: both menus, every icon) on the new split-button ribbon (the headless `accoreconsole` test has no ribbon).
2. [x] **Revit Live Link zoom** (done in 0.30.16, verified in Revit 2025 through MCP): check that a selection coming from ManageBIM / Navisworks also frames the view in Revit (Navisworks and ManageBIM do).
3. [x] **Clash advice — project clearances**: let the project override the default clearances (50 mm services, 25 mm sleeve gap, 300 mm tray access) in Settings › Clash.
4. [x] **Crash diagnostics** (0.30.18): `crash.log` with version / OS, Help › Open crash log and Diagnostics; local only.
5. [ ] **Code signing**: CI is ready; needs the `MANAGEBIM_PFX` certificate secret.
6. [ ] **C1 instancing / occlusion culling** for very large models (large refactor; CPU culling measured in 0.30.18: 13 ms for 12 M triangles; GPU time still to measure).
7. [ ] **Fuzzing** (`tools\fuzz.ps1`): needs nightly + `cargo-fuzz` on the build machine.
8. [x] **i18n**: consolidate the RO / EN keys (0.30.18: 105 added, 14 unused removed, coverage test).
9. [x] **Plant 3D / AutoCAD ribbon like Navisworks and Revit**: one icon per command (`cargo run --example command_icons`), same tile style.
10. [x] **Navisworks Live Link select + zoom** fixed after 0.30.15 (the index skipped the IFC element nodes that carry the GUID); covered by `test-addins.ps1` (Live Link PASS). Ships in the next release.

## Current build — 0.30.9 (stability + Navisworks Live MCP bridge + Clash Map verification)

- [x] **Navisworks glass**: Revit glazing is reported as 100% transparent; the exporter now keeps 15% opacity, so curtain-wall panels and windows stay visible (verified headless on `Architecture.nwc`: 2,711 panels + 27 windows at alpha 38).
- [x] **Clash Map plan**: always a TOP plan cut at `section_cut_offset` above the section-box floor, without touching `Settings › 2D view`; every line, label, clash dot and zoom bound is clipped to the section-box cube; the PDF / DWG export uses the same drawing. Verified numerically (0 endpoints outside) + rendered.
- [x] **GPU texture budget**: Auto / 512 MB / 1 GB / 2 GB / 4 GB in Settings › Appearance; raises the layer count on a large GPU (resolves the 8K layer decision).
- [x] **C2 — progressive IFC import**: already present (background thread, progress bar with stage, Cancel button, no stuck "in progress" state). Confirmed and moved out of the backlog.
- [x] **Navisworks Live MCP bridge**: local HTTP bridge inside the add-in on 127.0.0.1:8765 + `tools/navis_mcp_server.py` MCP server (`navis_*` tools); auto-starts; Live Link sync toggle. The Navisworks equivalent of pyRevit agent in Revit. Verified live on `Architecture.nwc`.
- [x] **Navisworks headless** (`nwd2bimc`) verified: exit 0, 5,454 elements / 1,046,384 triangles / 102,363 properties / 0 warnings; the earlier `CO_E_SERVER_EXEC_FAILURE` did not reproduce.
- [x] `bimc_info` filter / category summary for host-export diagnostics.
- [x] `ManageBIM-Setup-0.30.9.exe` built in `Downloads`. Publishing is pending user confirmation.

## Current build — 0.30.7 (Clash Map rebuild + provenance + Plant 3D properties)

- [x] Clash Map shows the real 2D TOP drawing (same source as the DWG / PDF export and the 2D Drawing Preview): Inventor style, cut outline, visible / hidden edges, hatch, dimensions.
- [x] Clash markers (spheres) at the real clash position, coloured by status, with the suggestion arrow and the alternative route on the same sheet.
- [x] The sheet fills the window (no empty area); vertical and horizontal resize work; details column with suggestion, status, comments and the 2D close-up preview.

- [x] Clash Map window can be resized vertically (chrome margin 76 px, minimum height 180 px).
- [x] 8K texture limit error is logged once per rejected material (signature) and the hint says to lower the texture resolution for more layers.
- [x] Texture upload no longer builds a ~1 GB staging buffer in RAM (layers are sent one by one); 8K carries a warning in Settings.
- [x] Optional: load the secondary PBR maps (normal / roughness / metallic / AO) at half the albedo resolution — at 8K they are 4 of the 5 maps decoded per material and the detail difference is invisible.

- [x] Clash Map 2D section drawing: footprints of the elements inside the section box cube, clash dots filtered by the box (X/Y/Z), preview drawn as a real 2D top view (visible / hidden edges) with every clash in the cube projected on it.
- [x] README redesign in the UI-brief style, in English, with screenshots and the exported application icon.

- [x] Clash Map window resizes only by user drag; no self-moving / self-growing; layout adapts to narrow windows.
- [x] Levels on / off button in the horizontal toolbar and in the Clash Map toolbar; model grids + levels visible by default.
- [x] Add panel: Restore all panels / Add all panels to the status bar.
- [x] PBR textures up to 8K (512 / 1K / 2K / 4K / 8K), with GPU limit detection and a sane layer budget; texture size setting now applies.
- [x] Path Trace timer no longer runs after a GPU job ends with 0 samples; window title no longer says "CPU".
- [x] Clash suggestion simplified: one "Suggest fix" button toggles the overlay; **no model changes**, purely informative.
- [x] Suggestion validated against all nearby elements; configurable safety margin (default 0.3 m).
- [x] Pre-build `tools\backcheck.ps1` (version consistency, scripts wired, CHANGELOG, clippy 0 warnings).
- [x] `verify-release.ps1` now runs headless `--check` + `test-ui.ps1` screenshot smoke.
- [x] 0.30.6 was superseded by 0.30.7 (both shipped in commit `6f61828` / tag `v0.30.7`).

### Next — recommended (in this order)

Housekeeping — **done 2026-11-30**:
- [x] Built and verified `ManageBIM-Setup-0.30.7.exe` locally (silent install with add-ins while host apps open → exit 0).
- [x] Pushed `main` (`6f61828`) and tag `v0.30.7`; GitHub creates the release from the tag.
- [x] Deleted the stale remote tag `v0.30.4` (it pointed at the same commit as `v0.30.5`).

Updated 2026-11-30: housekeeping, robustness and the already-shipped PBR / safety-margin items below are checked off; the remaining open items are the fuzz targets, optional code signing, the manual UI pass, the "Apply move" hardening, the 8 K layer-budget decision and the C1/C2 refactors.

High value, low risk:
- [x] **Export the Clash Map to PDF / DWG** (📄 / 📐 buttons like the 2D Drawing Preview): the sheet *is* the real 2D drawing, published with the clash markers and a legend for coordination meetings.
- [x] Clash Map: level filter and "next unresolved clash" navigation (button / key **N**), the everyday workflow.
- [x] Load the secondary PBR maps (normal / roughness / metallic / AO) at half the albedo resolution — 64 MB instead of 256 MB per map at 8 K, no visible difference.
- [x] Clash Map legend + clash count on the sheet (bottom-right), so an exported sheet stands on its own.
- [x] Clash provenance annotations: test, rule, source models, element names, GUIDs, levels, grid and coordinates in the Clash Map details, results hover, Item 1/2 panel and the 3D clash label.
- [x] Plant 3D: opt-in full SQLite/DCF property import (`MB_PLANT_ALL_PROPS=1`) — every column of every class table with original names, full precision, BLOB / hidden / `?` values; discovery of all `.dcf` files.

Robustness (what trust in the application depends on):
- [ ] Run the fuzz targets (`tools\fuzz.ps1`, needs nightly + cargo-fuzz) for HDR / BIMC / LAS — **blocked on this machine**: `cargo fuzz` is not installed and no nightly toolchain is present.
- [x] Repeat the damaged-file robustness run (6,559 variants, `MB_FUZZ_N=400`) and the 40-reload endurance test — both pass, 0 panics / 0 memory growth.
- [x] Full `cargo test --release` on CI — already present in `.github/workflows/build.yml` (Windows step "Test") and `packaging/ci/run-tests.sh` for Linux / FreeBSD; `verify-release.ps1` runs it locally too.
- [~] Navisworks COM (`CO_E_SERVER_EXEC_FAILURE`) — the headless `nwd2bimc` path is still untested, but the **ribbon** path was verified with a real model: Tools › Addons 1 › "Send to ManageBIM" on `Architecture.nwc` produced 5,454 elements / 1,046,384 triangles / 102,363 properties / 0 warnings.
- [ ] Clash "Apply move" hardening (only if moves ever become applicable): clean undo, audit log, confirmation dialog, atomic `Outbox\moves.txt`.

Optional:
- [ ] Sign the Windows installer so SmartScreen stops warning new users.

### Next — texture layer budget at 8K
- [~] At 8192 px each GPU layer is 256 MB. The current limit is 3 layers = 1 PBR material; rejected materials are now logged once and the hint says to *lower* the resolution. Secondary maps are loaded at half resolution, so the remaining decision is whether to raise the layer budget / add a GPU-memory setting, or document 8 K for one hero material and 4 K / 2 K for large sets.
- [x] Mark a rejected PBR material as failed once (per signature) and fix the hint text (*lower* texture size = more layers). Done in 0.30.2 / 0.30.6.

### Done in 0.30.2 — Clash Map: resize, clean toolbar, section-aware points
- [x] The Clash Map window can be resized vertically too (content sized from the saved window size, so the window does not grow by itself).
- [x] The two **Levels** buttons were removed from the Clash Map top toolbar; the level toggle stays in the main horizontal toolbar / ribbon.
- [x] Clash dots are drawn on the **TOP section footprint**: when a section box is active, the map uses the TOP view of the section as its background with the element footprints inside the box.
- [x] After adjusting the section box, only the clashes inside the box are shown (filter by the section AABB), so the map matches the 3D section view.

### 0.29.7 (pushed, CI pending)
- [x] Clash move suggestion overlay (opt-in) — superseded by 0.30.6 simplification.

### 0.29.6 (published)

- [x] UX/UI polish from the table below: welcome dialog, Settings search, recently closed panels, Alt+1..4 panel focus, High Contrast theme, workspace presets, colour-blind clash colours, contextual F1 help, annotation scale, ribbon tab groups and shortcut hints.
- [x] Verify the build through MCP on a fresh instance and with screenshots of the new UI.
- [x] Generate the 0.29.6 installer, run the CI and publish — superseded by the 0.30.7 release.
- [x] Full `cargo test --release` on CI — present in `build.yml` / `run-tests.sh` and run by `verify-release.ps1`.

### 0.29.5 (published)
- [x] Headless `ManageBIM --check` (quick checks + IDS, JSON report, CI exit codes), tested on the demo IFC with 2 IDS rules.
- [x] 5D cost: Excel / CSV price catalog, priced take-off, budget vs. variance, Excel / CSV export, saved in the project.
- [x] MCP test tools: `get_performance`, `set_performance`, `run_check`, `get_log`, `load_price_catalog`, `get_cost`, `export_cost`.
- [x] Performance counters: drawn vs. total triangles / elements, cull reasons, draw calls, FPS (the renderer already did frustum culling + adaptive LOD).
- [x] Notifications on several lines and a close confirmation dialog.
- [x] Clippy baseline 0 (`as_chunks`, Rust 1.88), `quality.sh` guard fixed, FreeBSD memory test fixed.
- [x] `cargo clippy --all-targets`: 0 warnings / 0 errors; `cargo test --release --lib`: 123 passed, 0 failed, 2 ignored.

## Focus now — stability of the existing application

### Deferred to 0.30.6 — clash "Apply move" hardening
- [ ] Undo clean for `apply_move_hint` (verify Ctrl+Z restores `elem_offsets`).
- [ ] Audit log for every move (GUID + delta + timestamp), not only the Outbox file.
- [ ] Confirmation dialog before applying a move (avoid accidental edits).
- [ ] Atomic write + validation for `Outbox\moves.txt` (temp + rename, checksum line).
- [ ] Geometry-based validation of the suggested position (tri-tri test, not just AABB).
- [x] Configurable safety margin (default 0.3 m in Settings › Clash UI). Done in 0.30.0.
- [ ] Integration test: clash → suggestion → apply → Outbox → undo.
- [ ] MCP tools `get_move_suggestion` / `apply_move`.

- [ ] Run the fuzz targets (`tools\fuzz.ps1`, needs nightly + cargo-fuzz) for HDR / BIMC / LAS — blocked on this machine (no nightly / cargo-fuzz).
- [x] Repeat the damaged-file robustness run (6,559 variants, `MB_FUZZ_N=400`) and the 40-reload endurance test — pass.
- [x] Add-in matrix on every installed Autodesk version. Result here: AutoCAD / Plant 3D 2025 4/4 PASS
      (real sample `2-P-001.dwg`: 1,785 elements / 360,716 triangles / 173,311 properties, including Plant 3D
      Class / PnPID / GUID), Revit 2025 PASS (add-in assembly loaded, verified via MCP), Navisworks 2025 ribbon
      PASS (real `Architecture.nwc` export, see above); only the headless COM path remains blocked by
      `CO_E_SERVER_EXEC_FAILURE` — environment issue, not a code regression.
- [ ] Manual pass on the installed build: Ray Trace with the Light bounces slider, sections, measure,
      4D, a LAS point cloud, 5D cost and the close confirmation.

## Features still open (after stability)

- **C1** instancing / occlusion culling beyond the current frustum culling + adaptive LOD (large refactor:
      geometry is flattened and drawn with `draw_arrays`). The drawn / culled counters are in place to
      measure any change.
- **C2** progressive IFC import with progress bar and cancel.
- Scheduled headless checks through an external scheduler (the `--check` CLI is ready); property
  write-back to host applications.

## Not planned

Tauri rewrite, Eevee, MaterialX C++ FFI, BCF live sync, code signing (excluded for this round).

## UX / UI Improvements (polish — not functional gaps)

| # | Improvement | Effort | Impact | Segment | Status |
|---|-------------|--------|--------|---------|--------|
| 1 | Shortcut hints in ribbon button tooltips (central map in `rbtn`) | 1 h | High | All | ☑ 0.29.6 |
| 2 | Welcome dialog on first run (essential shortcuts + Open Settings) | 2 h | High | New users | ☑ 0.29.6 |
| 3 | Search box in Settings window (filters sections by keyword) | 3–4 h | High | All | ☑ 0.29.6 |
| 4 | "Recently closed panels" menu (View › Windows › last 5 closed) | 3 h | Medium | Power users | ☑ 0.29.6 |
| 5 | High Contrast theme (WCAG AA) | 4 h | Medium | Accessibility | ☑ 0.29.6 |
| 6 | Ribbon tab groups: Modeling / Coordination / Output / Advanced (Groups menu) | 1–2 d | Medium | Small screens | ☑ 0.29.6 |
| 7 | Centralised keyboard shortcut manager (already in Settings UI) | 1 w | High | Power users | ☑ 0.29.0 |
| 8 | Panel auto-hide strips: name + icon on hover (bottom strip) | 2 h | Medium | All | ☑ 0.29.6 |
| 9 | Contextual F1 help (opens the manual page for the active ribbon tab) | 1 w | Medium | All | ☑ 0.29.6 |
| 10 | Workspace presets: 4 save/restore layout slots | 3 d | Medium | Power users | ☑ 0.29.6 |
| 11 | Color-blind safe clash palette (Okabe–Ito blue / orange + text labels) | 2 d | Medium | Accessibility | ☑ 0.29.6 |
| 12 | Annotation scale separate from UI font size (3D labels / tags) | 2 d | Medium | Drawings | ☑ 0.29.6 |

> These are **polish items** — the application is functionally complete. They improve discoverability, accessibility and power-user efficiency.

## 0.30.12 (in progress)

- [x] **Clash Map never empty**: dacă planul de top ratează cubul (clip gol), revine la planul complet (necropat), astfel încât liniile (Inventor style) rămân vizibile împreună cu sferele de clash.
- [x] **Clash Map slider** pentru înălțimea planului de top (0.01..înălțimea cubului) — regenerează desenul și păstrează clash-urile din interiorul cubului.
- [x] **Removed Navisworks Live MCP bridge** (AgentPlugin, AgentEventWatcher, tools/navis_mcp_server.py) + intrarea din meniul ManageBIM; Live Link (SyncPlugin) neschimbat.
- [x] **CI code signing opțional**: pas în `build.yml` (job `windows`), rulează doar dacă secretul `MANAGEBIM_PFX` este setat (`continue-on-error: true`).
- [x] **Clash outbox writers** folosesc deja scriere atomică (.tmp + rename) — issues.txt, levels.txt, coordination.txt, walkpath.txt.

## Recommended next — 0.30.10 review

From the 0.30.10 review (priority high → low):

2. [x] **Clash Map — slider pentru înălțimea planului de top** (în loc de `section_cut_offset` în Settings), ca utilizatorul să ajusteze vizual și să vadă clash-urile din interiorul cubului.
3. [x] **Verificare cap-la-cap Navisworks COM headless** (`nwd2bimc`) pe `Architecture.nwc` — închide ultima cale nevalidată.
4. [~] **Clash „Apply move” hardening** — **not applicable / deferred**: moves are purely informational (no `apply_move` exists); the existing outbox writers (issues.txt, levels.txt, coordination.txt, walkpath.txt) already use atomic write (.tmp + rename). Undo/audit/dialog/tri-tri/tests/MCP tools deferred until moves become applicable.
5. [ ] **Fuzzing** (`cargo fuzz`) pentru HDR / BIMC / LAS — necesită nightly + `cargo-fuzz` (blocat pe mașina curentă).
6. [x] **Decizie buget texturi 8K**: setting „GPU memory” (Auto/512MB/1GB/2GB/4GB) implementat în 0.30.9.
7. [x] **Code signing CI**: pas opțional în `build.yml` (job `windows`), rulează doar dacă secretul `MANAGEBIM_PFX` este setat (`continue-on-error: true`).
8. [x] **Rulare `cargo test --release` local** periodic, înainte de fiecare tag.
9. [x] **`tools\backcheck.ps1`** înainte de fiecare release (consistență versiuni, scripturi, CHANGELOG, clippy 0).
10. [x] **`verify-release.ps1`** (headless `--check` + screenshot smoke `test-ui.ps1`).
11. [x] **README secțiunea „What's new”** per release.
12. [ ] **Telemetrie / crash reporting opt-in** (crash.log din `%APPDATA%\ManageBIM`).
13. [x] **Localizare**: consolidare chei i18n (RO/EN) - 0.30.18.
