# ManageBIM 0.30.23 - stabilization audit

Date: 2026-12-03. Scope: `main` @ a30363f plus the uncommitted working tree (`src/cad2d.rs`, `src/cad3d.rs`,
`src/ui/cad2d.rs`, model line support). Method: read-only source review (grep, reading files, `git diff --stat`,
licence fields of the crates in the local cargo registry). **No cargo build / test / clippy was run.** Line numbers
refer to the working tree at the time of the audit. Anything not checked in the code is marked UNVERIFIED.

---

## 1. Executive summary

Overall health is **good for a codebase of this size (~82 k lines)**. There are very few `unwrap`/`expect` in non-test
code (about 60, half of them in dev tools, the rest on padded or length-checked buffers). Readers run under `catch_unwind`. The project,
settings, autosave and `.bimc` writes are atomic, and OpenCascade already runs in a worker with timeouts and kill-on-drop.
The main debt is **legacy pipelines that the new acadrust readers made redundant**: a second DXF text reader, and the
DWG -> DXF-text -> parse path. They duplicate code, and they cost time on every DWG open.

Top 5 risks:
1. **P0 security**: a crafted `.bimd` can write files anywhere on disk (absolute paths are not rejected) - `src/app/project.rs:1152-1159`.
2. **P1 orphaned processes**: OCCT workers and Navisworks `nwd2bimc` are not bound to the parent (no Job Object, no parent watchdog). Cancel / exit leaves them running - `src/occt_worker.rs:384-397`, `src/formats.rs:1385-1411`.
3. **P1 severe slowness**: every DWG/DXF open reads the drawing a second time and serializes it to DXF text just to look for the `MB_CUT_PLANE` marker - `src/lib.rs:87`, `src/formats.rs:881,1701-1712`.
4. **P1 stale data**: the `.bimc` cache is trusted on mtime alone. It stores no source size or hash and no reader version, so a cache can hide newer or fixed data - `src/bimc.rs:995-1004`.
5. **P1 UI freezes / OOM**: `.bimd` publish and open, DWG overlays and grids run on the UI thread. E57 is read whole into memory - `src/app/project.rs:1046,1143`, `src/app/grids.rs:1342,1397`, `src/e57.rs:350`.

---

## 2. Architecture conformance

| Rule | Status | Evidence |
|---|---|---|
| Heavy native kernel (OCCT) in a worker process | PARTIAL | Worker: `src/occt_worker.rs:400-421`; but if spawn fails it **silently runs in-process** `:440-444`, `:496-501` |
| Worker has a timeout | IMPLEMENTED | 900 s without a frame `:454,467`; 10 s per ACIS solid `:481,512-517` |
| Worker killed on drop | IMPLEMENTED | `impl Drop for Worker` `:391-397` (kill + wait) |
| Worker killed when the **parent process dies** | MISSING | No Job Object (`CreateJobObject` / `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` absent repo-wide); worker loop only ends on stdin EOF `:286-354`; progress writes ignore errors (`let _ = write_frame` `:318`), so a busy worker never notices the parent is gone |
| Other native parsers of untrusted files isolated | PARTIAL | ufbx (C) runs in-process `src/fbx.rs:38`, `build.rs:47`; SQLite (bundled) in-process `src/plant3d_db.rs` - both mature, low risk |
| External converters minimized | PARTIAL | ODA File Converter still a fallback `src/formats.rs:1518-1522,1610-1629,1634-1691`; ffmpeg optional `src/video.rs:321`; system `curl` x3; Navisworks = N/A (must stay) |
| External converter processes bounded (timeout, kill on cancel) | MISSING | `nwd2bimc`: `Child` not killed when Cancel unwinds out of `progress()` `src/formats.rs:1385-1411`; no timeout; ODA `c.output()` with no timeout `:1462-1464`, `:1678` |
| One DXF/DWG reader (acadrust) | PARTIAL | 3D: `cad3d::to_model`; 2D: `cad2d`; but the DXF text reader is still there `src/formats.rs:536-1205` (fallback `:900`), and grids, overlays and the cut-plane marker still use DWG -> DXF text `:1701-2126` |
| `.bimc` cache: formats cached | IMPLEMENTED | Everything except `.bimc`, E57/LAS/LAZ, DWG/DXF (`src/app/project.rs:76-81`): IFC, ifcZIP/XML/JSON, glTF, FBX, OBJ/STL/PLY, 3MF, STEP/IGES/BREP, FCStd, USD, 3D Tiles, NWD/NWC (written by nwd2bimc `src/formats.rs:1423-1424`) |
| `.bimc` cache invalidation | PARTIAL | `mtime(cache) >= mtime(src)` only `src/bimc.rs:995-1004`; no source size/hash and no reader version in the header (`:16-24`) |
| `.bimc` writes atomic | PARTIAL | `bimc::write` tmp+rename `src/bimc.rs:953-958`; Navisworks cache uses plain `fs::copy`, error ignored `src/formats.rs:1424` |
| Atomic save of the project / settings / autosave | IMPLEMENTED | `.bimr` `src/app/project.rs:798` (write_atomic + .bak); settings `src/theme.rs:593`; autosave `src/app/autosave.rs:28`; `.bimd` `.part`+rename `project.rs:1132-1134` |
| Reader panics contained | IMPLEMENTED | `catch_unwind` around loading `src/app/project.rs:66,99`; worker `src/occt_worker.rs:305`. Not covered: stack overflow (F07), mmap I/O fault (F23) |
| No blocking file I/O on the UI thread | PARTIAL | Model loads are on a thread; `.bimd`, DWG grids/overlays and settings saves are on the UI thread (F05, F08, F15) |
| Network access opt-in | PARTIAL | Update check is **on by default** `src/theme.rs:490` (`check_updates: true`); bSDD and the PBR download only run on demand; MCP off by default `src/mcp.rs:42`, Bearer token + Origin check `:203-219` |
| Navisworks integration kept | IMPLEMENTED | `convert_navisworks` `src/formats.rs:1297`, `find_nwd2bimc` `:1276` - not touched by any proposal below |

**Orphaned `ManageBIM.exe --occt-worker` - root cause.** The only cleanup is `Drop for Worker`. It never runs when:
(a) the window closes while a load thread is still reading: `main` returns, and the process exits without unwinding
the other threads; (b) the parent crashes or is killed from Task Manager. A worker blocked inside OpenCascade does
not read stdin, so it never sees the EOF. Its progress writes fail silently (`let _ =`), so it keeps going until OCCT
returns, or forever if OCCT hangs (the case the 900 s timeout exists for). Idle pool workers do exit, because they
are blocked on stdin and get EOF. The fix is to assign each worker to a Job Object with
`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, created once per parent. Also have the worker exit when a progress write
fails, or add a watchdog thread that waits on the parent's process handle. Do the same for `nwd2bimc` and ODA.

---

## 3. Findings

| ID | Sev | Area | File:line | Problem | Impact | Proposed fix | Effort |
|---|---|---|---|---|---|---|---|
| F01 | P0 | Security | src/app/project.rs:1152-1159 | `.bimd` open: a model path from `project.bimr` is only checked for `..`; `dir.join("C:/...")` with an absolute path replaces the base | A crafted `.bimd` writes arbitrary files (e.g. the Startup folder) = code execution | Accept only `models/<name>` (as `extract` does for overlays/textures `:1166`), reject absolute / drive / UNC / rooted paths, verify `out.starts_with(dir)` | S |
| F02 | P1 | Process | src/occt_worker.rs:384-421, 286-354, 318 | Workers not tied to the parent (see §2) | Orphaned workers holding CPU/RAM/file locks (observed) | Job Object KILL_ON_JOB_CLOSE at spawn; worker exits on write error; parent-handle watchdog | S |
| F03 | P1 | Process | src/formats.rs:1385-1411, 1462-1464, 1678 | `nwd2bimc`: Cancel unwinds from `progress()` without killing the child; temp dir leaks; no timeout. ODA: `output()`/`status()` with no timeout | Hidden Navisworks instances keep running (licence seat, RAM); a hung converter hangs the load forever | Wrap the `Child` in a kill-on-drop guard plus the same Job Object; an optional inactivity timeout | S |
| F04 | P1 | Perf | src/lib.rs:85-90; src/formats.rs:862-883, 1701-1712 | `read_cut_plane_meta` runs on every DWG/DXF load: reads the DWG again with acadrust (twice in failsafe mode), writes the whole document to DXF text, scans every line | Roughly doubles DWG open time and peak memory on large Plant 3D drawings | Read the `MB_CUT_PLANE` text from the already-parsed `CadDocument` (`cad3d::to_model` / `cad2d` texts), keep the `.mbplane` sidecar | S |
| F05 | P1 | Perf/UX | src/app/grids.rs:1342-1343, 1397-1400; src/formats.rs:1752, 1962-2126 | Grids import and overlay loading run on the UI thread through DWG -> DXF text -> text parse | UI freezes for seconds or minutes on large DWGs; also run for each overlay when a project opens (UNVERIFIED call count) | Use `cad2d::load` (already produces segments in drawing units) on a background thread; drop `dxf_doc`/`cad_lines` | M |
| F06 | P1 | Data | src/bimc.rs:995-1004; src/app/project.rs:85-97 | Cache freshness by mtime only; no source length/hash, no reader version | An older source copied over the file (unzip / robocopy / git keep old mtimes), or a reader bug fix after upgrade, is hidden by the cache: wrong or missing elements and properties | Store `src_len`, `src_mtime` and a `READER_VERSION` in the `.bimc` info and compare them on open | S |
| F07 | P1 | Stability | src/step.rs:324-340, 381 | `Parser::value` recurses on every `(` with no depth limit | A damaged or crafted IFC/STEP line with deep nesting causes a stack overflow: the process aborts (not catchable), unsaved work lost (autosave mitigates) | Depth counter (e.g. 256): return `V::Null` and a warning past it | S |
| F08 | P1 | Perf/UX | src/app/project.rs:1046-1135, 1143 | `.bimd` publish and open run on the UI thread with the whole archive in RAM (up to about 4 GB, twice during zip assembly) | Long freeze, possible OOM | Move to a job thread with progress; stream the zip to the `.part` file | M |
| F09 | P1 | Security | src/update.rs:100-111; src/theme.rs:490 | The updater downloads and **executes** the installer with no hash or Authenticode check (signing is optional in CI `build.yml:47-59`); the update check is on by default | A compromised release asset or account runs on every user machine | Verify an Authenticode signature (WinVerifyTrust) or a SHA-256 published with the release before `spawn`; consider asking on first run | M |
| F10 | P1 | Perf | src/e57.rs:349-351 | E57 is read whole into memory before parsing (LAS/LAZ are streamed, `:607-641`) | Multi-GB scans: OOM or a long stall | Read the header/XML first, then stream the binary sections with `File` + seek | M |
| F11 | P1 | Perf | src/fcstd.rs:233-238 -> src/occt_worker.rs:438-447 | FCStd: each BREP object is a separate `occt::load`, which **spawns a new worker process** (and reloads the OCCT DLLs) every time | FCStd files with hundreds of objects take minutes | Reuse one worker for the whole document (a `REQ_LOAD` loop on one `Worker`) or send all shapes in one request | S |
| F12 | P2 | Isolation | src/occt_worker.rs:440-444, 496-501 | Worker spawn failure falls back to in-process OCCT silently | A crash in OCCT then closes ManageBIM, which is exactly what the worker prevents | Return an error (or fall back only with an explicit setting), and log it | S |
| F13 | P2 | CAD | src/formats.rs:564-600 vs src/cad2d.rs:144-149 | 3D uses an approximated ACI palette (`formats::aci`, used by `cad3d.rs:44,536`); 2D uses acadrust `Color::rgb()` | The same entity has different colours in the 2D window and the 3D model (indices 10-249) | Use acadrust's palette everywhere, delete `aci` | S |
| F14 | P2 | Data | src/ifc_map.rs:96-121 | CSV parser pushes `b as char` per byte (mojibake on ă/ș/ț), no `""` escape | IFC mapping CSV with diacritics is corrupted on import | Use `tables::csv_rows` | S |
| F15 | P2 | Perf | src/theme.rs:587-596; src/ui/pathtrace_window.rs:95-97; src/ui/ribbon.rs:421 | `Settings::save` (serialize + fsync + .bak rename) is called synchronously from 112 sites, some on every slider-drag frame; its result is ignored (`let _`) | Stutter while dragging, worse on network profiles; a failed save is silent | Debounce (dirty flag, save after 1 s idle or on exit), report errors once | S |
| F16 | P2 | Data | src/formats.rs:1927-1949 | `write_atomic` with backup *renames* the live file to `.bak` before renaming tmp -> path | A crash between the two renames leaves no file at the path (only `.bak`); the file looks lost to the user | Copy to `.bak`, then rename tmp over the path (MoveFileEx REPLACE_EXISTING / ReplaceFileW) | S |
| F17 | P2 | Cache | src/formats.rs:1423-1424; src/app/project.rs:80 | Navisworks result copied to `<src>.bimc` with a non-atomic `fs::copy`, error ignored; for **DWG** it writes `x.dwg.bimc`, which is never read (DWG is excluded from the cache) | Truncated cache (detected, but then a 35-min re-conversion); junk files next to drawings | `rename`/atomic copy; skip writing for dwg/dxf | S |
| F18 | P2 | Data | src/app/issues.rs:80-83 | `issues.txt` write and rename errors are ignored | Add-ins see stale issues with no warning | Use `write_atomic`, report the error | S |
| F19 | P2 | Data | src/app/project.rs:1157-1159, 1173-1177 | `.bimd` extraction writes in place and is skipped next time if the file exists | A crash during extraction leaves a truncated model that is reused forever | Write to tmp then rename, or check the size against the zip entry | S |
| F20 | P2 | Perf | src/ui/viewport.rs:1293-1325; src/ui/cad2d.rs:213-245 | CAD texts: every frame scans **all** texts (3 projections + visibility lookup each) and lays out a galley whose font size changes with zoom (egui galley-cache miss) | FPS drop on text-heavy drawings while navigating | Grid or spatial index for texts (like `cad2d::Grid`), quantize the font size, skip text while the camera moves | M |
| F21 | P2 | Perf | src/app/materials.rs:652-760; src/ui/viewport.rs:122 | `draw_lists` is linear over all elements and rebuilt every frame, even with a static camera and no state change | CPU frame cost grows with the model (already measured by `examples/draw_bench.rs`) | Cache the result per (camera, visibility signature, section); BVH over element AABBs for culling | M |
| F22 | P2 | Perf | src/ui/cad2d.rs:190-210 | 2D window: up to 600 000 `Shape::line_segment` per frame, re-tessellated by egui on the CPU | Low FPS on large drawings | GPU line buffer (glow callback, as for the 3D lines) or cache the shapes per view | M |
| F23 | P2 | Stability | src/formats.rs:1534,1541,1704,1708; src/cad2d.rs:948,954 | `DwgReader::from_mmap` maps the file (memmap2, verified in acadrust 0.6.8 `dwg_reader.rs:972`); an I/O error on a network share during reading = EXCEPTION_IN_PAGE_ERROR | Process crash, not catchable (UNVERIFIED in practice) | `DwgReader::from_reader` on a `Vec` for non-local paths, or always | S |
| F24 | P2 | Hygiene | src/formats.rs:1612-1627 | ODA path: `?` returns before `remove_dir_all(&dir)` | Temp folders accumulate | Guard struct / remove on all paths (or remove ODA, D9) | S |
| F25 | P2 | CI | .github/workflows/build.yml:30-36, 103-127 | Windows pushes run only `cargo test --lib`; integration tests run on Windows only at tags; clippy/deny jobs are non-gating; OCCT is not built in the Windows test job | Regressions in readers/worker reach main | Run `cargo test --release` on Windows for main; make `quality` required | S |
| F26 | P2 | Data | src/bimc.rs:1027; src/app/transforms.rs:904 | `bimc::from_model` sets `lines: None`; "Export cache" of a DWG model silently drops lines and texts (UNVERIFIED that the UI offers it for drawings) | Silent data loss in the exported cache | Refuse/warn for models with lines, or extend the format | S |
| F27 | P2 | Perf | src/occt_worker.rs:489-506; src/acis.rs:~90-105 | ACIS meshing calls `brep_from_desc` from rayon threads, which block on the pool `Condvar` | The global rayon pool is starved during DWG loads (other parallel work stalls) | Use a dedicated thread pool of size `MAX_POOL` for ACIS | S |
| F28 | P2 | Licensing | THIRD_PARTY.md:56; deny.toml:7-20 | acadrust (MPL-2.0) listed without a source location; BSL-1.0 (clipboard-win, error-code), IJG (jpeg-encoder), UFL-1.0 (epaint_default_fonts) are not in THIRD_PARTY.md or the cargo-deny allow list | Incomplete notices; `cargo-deny` would fail if it were made gating | Add the entries and source URLs; extend `allow` | S |
| F29 | P2 | Perf | src/lib.rs:149-156 | ifcZIP: decompresses **every** `.ifc` entry just to pick the largest, then writes a temp copy and re-reads it | 3x memory and extra I/O on large archives | Use the uncompressed size from the central directory; parse from memory (`ifc::load_ifc_bytes`) | S |
| F30 | P3 | Security | src/mcp.rs:47-58 | MCP token from `RandomState` + time, not a CSPRNG | Weaker token (local-only server, so low risk) | `BCryptGenRandom` / `getrandom` | S |
| F31 | P3 | Memory | src/app.rs:1294,1300 | `App::log` grows without bound (notes are capped at 200, the log is not) | Slow growth in long sessions | Cap (e.g. 5 000) | S |
| F32 | P3 | Tests | tests/plant3d_dwg.rs:275-283; tests/bimc_v3.rs:74; tests/formats.rs:260 | Tests use `%USERPROFILE%\Documents\SampleProject\...` / `Downloads\...e57` and silently pass when missing | False green in CI and on other PCs | Mark `#[ignore]` with a reason, or generate fixtures | S |
| F33 | P3 | Tests | fuzz/fuzz_targets/{bimc,hdri,las}.rs | No fuzz targets for IFC/STEP, DXF/DWG, E57, glTF, OBJ/PLY/STL, 3MF/ZIP | F07-type bugs go unnoticed | Add `step`, `e57`, `zip`, `obj` targets | M |
| F34 | P3 | UX | src/cad2d.rs:1012-1019 | 2D loader thread cannot be cancelled; opening another drawing leaves the previous thread running | Wasted CPU/RAM on big drawings | Cancel flag checked in `read` | S |
| F35 | P3 | Code | src/ui/cad2d.rs:103 | Uses `rfd::FileDialog` directly, bypassing `request_path` / `native_dialogs()` (`src/app/transforms.rs:678-683`) | Inconsistent fallback when native dialogs are off | Add a `Purpose::OpenCad2d` | S |
| F36 | P3 | CI | .github/workflows/build.yml:58 | `signtool /p $env:PFX_PASS` puts the password on the command line | Visible in the runner's process list | `/csp` + key container, or Azure Trusted Signing | S |
| F37 | P3 | Licensing | src/occt/NOTICE.txt:7-8 | OCCT source "in the ManageBIM backup ... on request" - not a clear LGPL-2.1 §6 written offer (no contact, no 3-year term) | Compliance gap | Ship the source tarball URL (GitHub tag V8.0.1) or a proper written offer | S |

**Counts:** P0 = 1, P1 = 10, P2 = 18, P3 = 8 (37 findings).

Stability numbers (non-test code, before `#[cfg(test)]`): `.unwrap()` 40 and `.expect(` 19 (about half in
`src/bin/*` dev tools), `unreachable!` 1 (`src/app/grids.rs:174`), `panic!`/`todo!` 0. None of them is reachable
from file input: `gltf_meta.rs:64-69` pads to 8 bytes first, and `open_formats.rs:396,620`, `usda.rs:429` and
`step.rs:383` are length-checked. `unsafe`: 127 occurrences, all FFI / GL / Win32; only 4 `SAFETY` comments
(`src/gpu_pt.rs`, `src/softgl.rs`, `src/app/project.rs`). The worst gaps are `src/occt.rs` (59) and `src/fbx.rs:64-65`,
where `from_raw_parts(xp, nt*9)` trusts the C side's count: add `// SAFETY:` notes there. Undo history is bounded
(`src/app/history.rs:339-342`).

---

## 4. Duplicates and removable code

| # | What | Where | Replace with / action |
|---|---|---|---|
| D1 | **DXF text reader** (`Ent`, `DxfCtx`, `DxfCtx::tris`, `xdata_props`, `dxf_entities`, `dxf_pairs`, `load_dxf_with`, `load_dxf_bytes`), about 600 lines | src/formats.rs:536-560, 613-861, 907-1205; only caller: the fallback `load_dxf` `:900` | `cad3d::to_model` (src/cad3d.rs:65 `Ctx::tris`, :301 `xdata_props`, :518). Remove the fallback: a DXF acadrust cannot read becomes an error. Keep `elem/prop/valid/unit_guess/finish/ocs_matrix`, which cad3d imports (`src/cad3d.rs:6`); move them to cad3d or a `cad_common` module |
| D2 | **DWG -> DXF text pipeline** (`dxf_text_of`, `DxfDoc`, `dxf_doc` with a second pair parser, `cad_lines` with its own arc flattening, `grids_from_cad`, `mtext_plain`) | src/formats.rs:1701-1723, 1725-1750, 1752-1888, 1959-2018, 2021-2126; callers `src/app/grids.rs:1343,1400`, `src/lib.rs:87` via `read_cut_plane_meta` :881 | `cad2d::load` / `cad2d::from_document` (segments, texts, layers, MTEXT clean-up, blocks, failsafe). Fixes F04 and F05 too |
| D3 | MTEXT clean-up, twice | src/formats.rs:1725 `mtext_plain`; src/cad2d.rs:632 `clean_mtext` | `cad2d::clean_mtext` |
| D4 | "open DWG, retry in failsafe mode", 3 copies | src/formats.rs:1534-1545, 1703-1711; src/cad2d.rs:940-963 | One `cad_io::open_dwg(path) -> (CadDocument, Option<recovery note>)`, which also handles F23 |
| D5 | Arc flattening, twice | src/formats.rs:2024 (`cad_lines::arc`); src/cad2d.rs:193 (`Ctx::arc`) | `cad2d` (goes away with D2) |
| D6 | INSUNITS -> metres table, 5 copies | src/cad3d.rs:541-548; src/formats.rs:1009, 1830, 2110; src/plant3d.rs:434 | One `fn insunits_to_m(i32) -> Option<f64>` (3 copies go away with D1/D2) |
| D7 | ACI palette (approximate) | src/formats.rs:564-600 (`aci`), used at src/cad3d.rs:44,536-537 and formats.rs:631,970 | acadrust `Color::rgb()` as in src/cad2d.rs:148 (fixes F13) |
| D8 | File-name helpers | src/formats.rs:17 `stem`, :1471 `file_name_of`; src/lib.rs:171 `file_name`; src/cad2d.rs:926-931 inline | `crate::file_name` + `Path::file_stem` |
| D9 | **ODA File Converter** (external converter) | `convert_dwg_oda` src/formats.rs:1610-1629 (call :1518-1522); `dxf_to_dwg_oda` :1656-1691 (call :1637); `Tools.oda` :1211, detection :1267-1269; settings UI src/ui/tools.rs:608, :657-658; src/app.rs:1226-1229; src/theme.rs:199 comment | Remove. The DWG reader is acadrust (+ Navisworks, which stays); DWG writing is `dxf_to_dwg_native` :1642 (already the default). Old `settings.tools.oda` values just get ignored by serde (UNVERIFIED: check `#[serde(default)]` on `Tools`) |
| D10 | `curl` wrappers, 3 copies | src/update.rs:70-83; src/bsdd.rs:105-120; src/pro_materials.rs:59-73 | One `net::curl(args, timeout) -> Result<Vec<u8>>` |
| D11 | STEP string escaping, twice with different output | src/ifc_export.rs:11 `step_str` (groups \X2\ runs); src/ifc_convert.rs:241 `string()` (one \X2\ per char) | `ifc_export::step_str` |
| D12 | XML escape 5x / unescape 3x | escape: src/markup.rs:143, src/materialx.rs:8, src/web.rs:219, src/check.rs:777, src/app/clash_logic.rs:523 (**does not escape quotes**); unescape: src/markup.rs:851, src/e57.rs:66, src/fcstd.rs:109 | One `xml::esc` / `xml::unesc` |
| D13 | CSV parsers, 4 | src/tables.rs:10 `csv_rows` (correct RFC 4180 + separator sniffing); src/classification.rs:101; src/ifc_map.rs:96 (buggy, F14); src/timeline.rs:154 (plain `split`, breaks on quoted `;`) | `tables::csv_rows` everywhere |
| D14 | CAD text drawing, twice | src/ui/viewport.rs:1293-1325; src/ui/cad2d.rs:213-245 | One helper (position, angle, size culling) - also the place for the F20 fix |
| D15 | ZIP reader and writer in unrelated modules | reader `src/fcstd.rs:9` (used by ifcZIP, 3MF, `.bimd`, xlsx import); writer + CRC `src/markup.rs:148-200` | Move both into `src/zip.rs` (no behaviour change) |
| D16 | Examples with overlapping purpose / no reference found outside CHANGELOG | `examples/load_probe.rs` is about the same as `examples/bench.rs` (both `load_any` + timing); `examples/dwg_bench.rs` measures the DWG -> DXF-text path that D2 removes; no reference found for `bimc_budget`, `clash_map_bench`, `clash_map_preview`, `index_bench`, `make_demo_project`, `cad2d_png`, `cad2d_probe` | Merge load_probe into bench; drop dwg_bench after D2; keep the others only if still used (question Q5) |
| D17 | Implicit dev binaries built by a plain `cargo build --release` | src/bin/export_icon.rs, src/bin/make_gif.rs, src/bin/gen_pbr_library.rs | Move to `examples/` or `tools/` (CI already builds with explicit `--bin`) |

Dependencies: all 23 crates in `Cargo.toml` are used (grep of `crate::`/`use` in src). The candidates for fewer
third-party pieces are external **programs**, not crates: ODA (D9, removable), ffmpeg (optional MP4 export
`src/video.rs:321`; GIF/PNG are native), and system `curl` (keep it, Windows ships it, but unify it, D10).

---

## 5. Performance hot spots (ranked)

1. **DWG opened twice per load** (F04): `src/lib.rs:87` -> `src/formats.rs:881` -> `:1701-1712`. Cheapest large win.
2. **DWG grids/overlays on the UI thread via DXF text** (F05): `src/app/grids.rs:1343,1400`.
3. **Per-frame `draw_lists`** (F21): `src/app/materials.rs:652`, called at `src/ui/viewport.rs:122`, plus again for captures at `:113`.
4. **CAD text overlays** (F20): `src/ui/viewport.rs:1293`, `src/ui/cad2d.rs:213`.
5. **2D window egui line shapes** (F22): `src/ui/cad2d.rs:190-210`.
6. **E57 whole-file read** (F10) and **ifcZIP triple decompression** (F29).
7. **FCStd one process per object** (F11).
8. Settings fsync per slider frame (F15).

**First benchmark to add:** extend `examples/load_probe.rs` (or `bench.rs`) into a **DWG/DXF open benchmark with
phase timings**: acadrust read, `acis::mesh_document`, `cad3d::to_model`, `read_cut_plane_meta`, `attach_plant_db`.
Run it on a generated large DWG (as `tests/cad2d.rs:321` `a_big_drawing_loads_fast` already does) and record the
baseline before fixing F04/D2. Second: extend `examples/draw_bench.rs` with `RawLines` texts to time
`draw_lists` + text culling per frame (F20/F21).

---

## 6. Test and CI gaps

- Exists: 40 integration test files (about 227 `#[test]`) + about 209 unit tests; 14 `#[ignore]` (tests/model_check.rs x3, smoke.rs x2, corrupt_files, egress, formats, gen_icon, large_model, mbref_fixture, navis_xml, src/dashboard.rs, src/pro_materials.rs); corrupted-input sweep `tests/corrupt_files.rs`; worker crash/hang/garbage/cancel tests `tests/occt_worker.rs:147-212`; fuzz targets for bimc/hdri/las.
- Missing: a **parent-death test** for the OCCT worker (spawn a child ManageBIM that starts a hanging worker, kill it, assert that no `--occt-worker` survives); a cancel test for `nwd2bimc` (a fake exe that sleeps); a `.bimd` path-traversal test (F01); a `.bimc` staleness test (source with an older mtime / reader version, F06); a deep-nesting STEP test (F07); a cut-plane-marker test that runs without the second read (F04).
- Local-path tests that silently pass: tests/plant3d_dwg.rs:275, tests/bimc_v3.rs:74, tests/formats.rs:260 (F32). `tests/corrupt_files.rs:177-178` lists `samples/*.ifc.bimc`, which are not tracked: generated by other tests, so the result depends on test order (`filter_map` skips them when absent).
- CI (F25): Windows on push = `cargo test --lib` only; the full suite runs only on Linux/FreeBSD (no OCCT there) and on Windows at tags; `quality` (clippy baseline, rustfmt, cargo-deny) is non-gating; cargo-deny would currently flag BSL-1.0/IJG/UFL (F28, UNVERIFIED since it is `continue-on-error`).

---

## 7. Stabilization plan (small PRs, in order)

1. **PR1 (P0)** - `.bimd` path validation + traversal test (F01).
2. **PR2** - safety-net tests first: worker parent-death, nwd2bimc cancel with a fake exe, `.bimc` staleness, deep-nesting STEP, cut-plane marker on a generated DWG. Some are expected to fail at first (mark them `#[ignore]` until PR3-PR5).
3. **PR3** - Job Object (KILL_ON_JOB_CLOSE) for OCCT workers, `nwd2bimc` and ODA; worker exits on write failure; kill-on-drop guard for `nwd2bimc` (F02, F03, F12).
4. **PR4** - STEP depth limit (F07); `write_atomic` copy-backup (F16); issues/bimd extraction atomic (F18, F19); Navisworks cache atomic, not for DWG (F17).
5. **PR5** - `.bimc` source stamp + reader version (F06).
6. **PR6** - benchmark: DWG open phase timings (§5), baseline recorded.
7. **PR7** - cut-plane marker from the parsed document (F04); grids/overlays through `cad2d` on a thread (F05) = removes D2, D3, D5.
8. **PR8** - remove the DXF text reader (D1) and ODA (D9, F24); unify DWG open (D4), INSUNITS (D6), ACI (D7/F13).
9. **PR9** - small utilities: CSV (D13/F14), XML escape (D12), STEP string (D11), curl (D10), zip module (D15), file names (D8).
10. **PR10** - UI-thread work: `.bimd` jobs (F08), settings debounce (F15).
11. **PR11** - `draw_bench` with texts, then `draw_lists` caching / BVH (F21), text culling (F20), 2D GPU lines (F22).
12. **PR12** - streaming E57 (F10), ifcZIP (F29), FCStd single worker (F11), dedicated ACIS pool (F27).
13. **PR13** - updater signature check (F09); THIRD_PARTY/deny (F28, F37); CI gating (F25); fuzz targets (F33); P3 leftovers.

---

## 8. Open questions for the maintainer

1. Can DXF files that acadrust 0.6.8 cannot read simply be refused (with a clear message), so the text reader (D1) can go? Do you know of real files that still need it (very old R12 DXF)?
2. Can the ODA File Converter fallback (D9) be removed entirely, reading and writing DWG with acadrust only, plus Navisworks for object enablers?
3. Should the update check stay on by default, or become opt-in on first run? Is a signed installer guaranteed for every release (so the updater can require a valid signature)?
4. Should the `.bimc` cache be invalidated when ManageBIM's version changes (simplest), or only when a per-reader version changes?
5. Which `examples/` are still part of your workflow (`make_demo_project`, `clash_map_*`, `index_bench`, `bimc_budget`, `cad2d_png`, `cad2d_probe`)?
6. Should DWG/DXF models get a cache that keeps lines and texts (bimc v4), given that DWGs with ACIS solids re-mesh through OCCT on every open?
7. Should FBX (ufbx, C) also move into the worker process for consistency, or is in-process acceptable?
