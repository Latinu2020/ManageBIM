# ManageBIM roadmap

What is planned next. What is already done is in the [changelog](CHANGELOG.md); the features are described in the [README](README.md).
Priorities change with user feedback: bug reports and requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues).

## Current release - 0.30.23

OpenCascade in its own process (a damaged STEP / DWG solid cannot close the application) and in every local build, the material, mass and attributes of STEP parts and the XDATA of DWG objects, Sets → IFC, and an IFC export and IDS checker verified against the standards. Before it: workflows (a node editor with lists from the model and a Selection node) and a path trace Cancel that stops at once. Before it: assistant-guided review (with an AI assistant, or offline with the rules of the application), model health, the issue round trip with Revit
and Navisworks, a dynamic Dashboard, Revit Levels and Walk path, point clouds as a contour in the 2D section, a web viewer with the issues and
viewpoints for the site, and models far from the origin. Before it: very large models, Navisworks Send selection, streamed point clouds.

## Next

In this order (decided with the users, 2026-12-02; OpenCascade put first on 2026-12-03; the check of several drawings put first on 2026-12-03):

0. **Several 2D / 3D drawings and models at different positions** - to start with when work resumes. With several DWG / DXF drawings (2D and 3D) and models open together, placed far from each other, selecting an element in the tree does not focus the view on it, so it is hard to find. Check: open several drawings and models at different positions (also far apart, in other coordinate systems), select elements of each kind (lines, texts, blocks, solids) in the tree and with the mouse, and make the focus, the zoom to selection and the properties work for all of them; tests with drawings far apart.
0b. **Maintenance from the audit** (`docs/audit/AUDIT-0.30.23.md`, 2026-12-03), in this order. Done already: ODA File Converter removed, the old DXF text reader removed (DWG / DXF are read only with the built-in reader), the DWG opener, the drawing-units table and the MTEXT clean-up merged into one each.
   1. Safety: a `.bimd` file must not be able to write outside its folder (absolute paths in the model list); the OpenCascade workers must close with the application (Windows Job Object, and the worker stops when its parent is gone - an orphaned worker was seen); `nwd2bimc` stopped by Cancel and given a time limit (Navisworks stays); the updater checks the signature / hash of the installer it downloads; a depth limit in the STEP / IFC parser (a damaged file must not overflow the stack).
   2. The grids and DWG overlays read through DXF text on the UI thread: replace them with the 2D reader (`cad2d`), in the background - removes the rest of the DXF text code and the second reading of every DWG (cut-plane marker).
   3. The `.bimc` cache trusted on the date alone: add the source size and the reader version.
   4. Duplicates still left: XML escape (5 copies), CSV parsers (4, one breaks on diacritics), STEP string escaping (2, different output), the curl wrappers (3), the ZIP reader / writer in unrelated files, the CAD text drawing (2D window and 3D view), the approximate colour palette (one palette for 2D and 3D - changes some colours).
   5. Large files in memory: `.bimd` publish / open on the UI thread (up to 4 GB), E57 read whole; FCStd starts one OpenCascade process per object.
   6. Tidy-up: the dev tools built with the application (`export_icon`, `make_gif`, `gen_pbr_library`) moved to `tools/`; the examples without references reviewed; THIRD_PARTY.md completed (acadrust source link, BSL-1.0 / IJG / UFL crates) and the cargo-deny list; the DWG tests that pass silently when their sample files are missing; the full test suite on Windows for every push.
   7. Benchmarks before optimizing: DWG open with per-step timings, the 3D view with many drawing lines / texts.
1. **OpenCascade in every build** - done in 0.30.23: the official and the local installers carry the OpenCascade runtime (STEP, IGES, BREP, FCStd and the 3D solids of DWG files), it runs in a separate process, and STEP parts keep their material, mass and attributes. What is left is to open a real Civil 3D / Plant 3D drawing on a computer without Autodesk products and to read the data Civil 3D keeps in its own object types (AEC property sets, extension dictionaries), which needs sample drawings.
2. **Coordinates far from the origin** - models placed millions of metres from 0,0,0 (georeferenced models, scans in national grids). Done: a model in another coordinate system is placed at the project origin (precision kept to 0.1 mm) and tests at 1e6 m (loading, clash points). Still to do: a "stray elements" warning for models with a few elements far from the building (BCP-FM: a 2 km box because of 31 stray elements), a command to place a model back at its file coordinates, and a check of every reader that writes 32-bit values (glTF, FBX).
3. **Issue round trip with Revit and Navisworks** - done in 0.30.21: an issue is resolved in ManageBIM when its elements change between two versions of the model, and the status and the comments set in Navisworks (Return issues) or Revit (Issues) come back. Still to do: comments typed in Revit, the status of every issue at once from Revit, and a list of the issues that changed in the last update. Cloud services (ACC and others) are not part of this step.
4. **Model health as a product** - done in 0.30.21: a score 0-100 and a grade per discipline (missing name, level, classification, material or geometry, duplicates, duplicate GUIDs), the trend between versions kept in the project, an Excel report and the Dashboard / PDF / Word. Still to do: a rule-based part (the project's own required properties), a health history chart, and a comparison between two projects.
5. **Assistant-guided review** - done in 0.30.21: ready-made flows on top of the AI connection (review a level, fix the critical clashes, improve the model health) where the assistant proposes and you approve every step, and the same window offline with the rules of the application. Still to do: more flows (coordination meeting minutes, handover check), proposals that group similar clashes, and a log of the approved steps kept in the project.
6. **Web viewer for the site** - done in 0.30.21: the single-file viewer carries the issues and viewpoints, works on a phone, and the notes and statuses written on site come back into ManageBIM. Still to do: photos on the notes, sending the notes without a file (a shared folder), and a lighter model for slow phones.
7. **Reference models for every release** - three to five real models (small, medium, very large) measured automatically at every release: loading time, peak memory and frame rate, so a slowdown or a memory growth is caught before it ships.

Also planned, smaller:
- **Very large models** - properties kept on disk and loaded on demand (most of the memory of a huge model), progressive loading, level of detail by zone, a better simplification of the biggest elements and a limit setting.
- **Point clouds** - streaming decimation for scans of 100 million points and more; the thickness of the 2D slab as a setting.
- **Releases** - code signing of the installer (needs a certificate) and a faster release pipeline.

## Not planned

Features that need a service to run (cloud accounts, subscriptions) and anything that would send model data away from the computer without an explicit action.
