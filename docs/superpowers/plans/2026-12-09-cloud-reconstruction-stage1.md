# Reconstruction mode (stage 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A "Reconstruction" mode in the main 3D view that shows only the point cloud, with the existing section box to cut it.

**Architecture:** A small state struct `ReconState` on `App` holds the mode flag and the view saved on entry. `draw_lists` (src/app/materials.rs) drops meshes and drawing lines while the mode is on, so the clouds are the only thing drawn. A ribbon button toggles it and a side window offers the section box, fit-to-cloud and the existing cloud settings. The 2D drawing code (`cloud_contour`, `section_drawing`) and the project file are not touched.

**Tech Stack:** Rust, egui/eframe, glam. Tests in `tests/app_logic.rs` (they build an `App` with a synthetic cloud, see `point_cloud_contour_dots_in_the_2d_view`).

**Spec:** `docs/superpowers/specs/2026-12-09-cloud-reconstruction-design.md`

## Global Constraints

- **Separate module (user's choice):** all reconstruction logic that does not need the UI lives in `src/recon/` (new folder module, `pub mod recon;` in `src/lib.rs`). It must not import `crate::app` or `crate::ui`; it takes plain data (`&[[f32; 3]]`, `Aabb`). `src/app/recon.rs` is only the thin glue (state, enter/exit, button). A real second crate is not made now: the package has no workspace, and a workspace changes CI and the release script. The boundary above lets it be cut out later.

- The 2D drawings of today (`section_drawing`, `cloud_contour`, Multi-view) are not changed.
- Nothing new goes into the project file (`.bimr` / `.bimd`) and nothing is written beside the user's files.
- Controls live in the ribbon *Scene* group next to *Point Cloud*; the button is enabled only when a cloud is loaded.
- On entry the section box starts around the whole cloud; on exit the camera and the section box return to what they were.
- The cloud uses the existing `CloudState` settings (density, point size); no new cloud settings.
- Quality gate: clippy baseline 0 warnings, rustfmt on new files (`packaging/ci/quality.sh`).

## Review Focus

- Entering the mode when no cloud is loaded: nothing happens (no empty screen, no panic).
- Closing the model that holds the cloud while the mode is on: the mode switches itself off and restores the view.
- Entering the mode twice or leaving it without entering: the saved view is not overwritten or lost.
- A section box the user had set before: restored exactly on exit.
- Hiding a scan in the tree while the mode is on: it stays hidden.

---

### Task 1: State and the draw-list switch

**Files:**
- Modify: `src/app.rs` (new `ReconState`, field `recon` on `App` next to `cloud` at line ~906 and ~924)
- Modify: `src/app/materials.rs` (`draw_lists`, end of the per-slot block, just before `out.insert(...)` at line ~808)
- Test: `tests/app_logic.rs`

**Interfaces:**
- Produces: `pub struct ReconState { pub on: bool, pub saved: Option<(Camera, Section)> }` with `Default`; `App.recon: ReconState`; `App::recon_enter(&mut self) -> bool`, `App::recon_exit(&mut self)` (Task 2 implements them; this task only adds the struct, the field and the draw-list rule).
- Consumes: `crate::camera::Camera` (is `Copy`), `Section` (is `Clone`).

- [ ] **Step 1: Write the failing test** `recon_mode_draws_only_the_cloud` in `tests/app_logic.rs`. Build the app with the same helper code as `point_cloud_contour_dots_in_the_2d_view` (one cloud model plus, to have a mesh, a second model from the existing `app()` fixture if one exists in that file, otherwise a model with one triangle element). Fit the camera (`app.cam.fit(&app.scene_aabb())`), take `let p = app.frame_params(1.6)`. Assert with `recon.on = false`: `lists[&0].points` is non-empty and some slot has non-empty `all`. Set `app.recon.on = true`, rebuild, assert: every list has `all.is_empty() && transp.is_empty() && lines.is_empty()` and the cloud slot's `points` is unchanged.
- [ ] **Step 2: Run** `cargo test --release --test app_logic recon_mode_draws_only_the_cloud` - Expected: compile error (`recon` field missing).
- [ ] **Step 3: Implement** `ReconState` (derive `Default`) and the field in `src/app.rs`; in `draw_lists`, right before `out.insert(slot as u32, ...)`, add `if self.recon.on { all.clear(); transp.clear(); lines.clear(); }`. One line of comment on why.
- [ ] **Step 4: Run** the same test - Expected: PASS.
- [ ] **Step 5: Commit** `git add src/app.rs src/app/materials.rs tests/app_logic.rs` and `git commit -m "feat(recon): reconstruction mode flag and draw-list switch"`.

### Task 2: Enter and exit, with the saved view

**Files:**
- Create: `src/recon/mod.rs` (UI-free logic), `src/app/recon.rs` (glue; add `mod recon;` to `src/app.rs` next to `mod grids;`)
- Test: `tests/app_logic.rs`

**Interfaces:**
- Consumes: `ReconState` (Task 1), `App::scene_aabb() -> Aabb`, `App::loaded_models()`, `Camera::fit(&mut self, &Aabb)`.
- Produces: `impl App { pub fn recon_enter(&mut self) -> bool; pub fn recon_exit(&mut self); pub fn recon_fit_box(&mut self) }`.

- [ ] **Step 1: Write the failing tests** in `tests/app_logic.rs`:
  - `recon_enter_exit_restores_the_view`: app with a cloud; set `section.enabled = true`, `bmin = [-5.0; 3]`, `bmax = [5.0; 3]` and remember `cam`. `assert!(app.recon_enter())`; assert `recon.on`, `section.enabled`, `section.mode == SectionMode::Box` and that `bmin/bmax` surround every cloud point. `app.recon_exit()`; assert `!recon.on`, `cam` fields (`eye`, `yaw`, `pitch`, `focus`) equal the remembered ones and `section.bmin == [-5.0; 3]`, `bmax == [5.0; 3]`, `enabled == true`.
  - `recon_enter_without_a_cloud_does_nothing`: `App::new(vec![])`; `assert!(!app.recon_enter())`; `!recon.on`.
  - `recon_enter_twice_keeps_the_first_saved_view` (Review Focus): enter, change `cam.yaw`, enter again (returns true, no overwrite), exit; the camera is the one from before the first entry.
  - `recon_does_not_change_the_2d_drawing`: with the Task 1 style cloud and section box as in `point_cloud_contour_dots_in_the_2d_view`, compute `section_drawing()` segment count with the mode off and on; equal.
  - `recon_does_not_touch_the_project`: `format!("{:?}", app.project_file())`-style comparison is not available; use the existing project serialisation used by other tests in the file (grep `project_file` / `save_project` in `tests/app_logic.rs`) and assert the bytes are equal before entering and after exiting.
- [ ] **Step 2: Run** `cargo test --release --test app_logic recon_` - Expected: compile errors for the missing methods.
- [ ] **Step 3a: Create `src/recon/mod.rs`** with `pub fn cloud_bounds(clouds: &[&[[f32; 3]]]) -> Option<([f32; 3], [f32; 3])>` (min and max over all points, `None` when empty) and a unit test in the same file (two slices, one empty slice, no slices). Add `pub mod recon;` to `src/lib.rs`.
- [ ] **Step 3: Implement** in `src/app/recon.rs`, using `crate::recon::cloud_bounds` for the box: `recon_enter` returns false when no loaded model has `cloud.is_some()`; if `recon.on` already, returns true without touching `saved`; otherwise stores `Some((self.cam, self.section.clone()))`, sets `on`, calls `recon_fit_box`. `recon_fit_box` sets `section.enabled = true`, `mode = SectionMode::Box`, `bmin/bmax` = the AABB of all loaded clouds (use the model's `cloud.pos`; a 1 m margin like `ui.rs:265`), then `cam.fit(&bb)`. `recon_exit` restores both from `saved.take()` and sets `on = false`; no-op when not on.
- [ ] **Step 4: Run** the tests - Expected: PASS.
- [ ] **Step 5: Commit** `git add src/app/recon.rs src/app.rs tests/app_logic.rs` and `git commit -m "feat(recon): enter / exit with the saved camera and section box"`.

### Task 3: The model closes while the mode is on

**Files:**
- Modify: `src/app/recon.rs` (add `pub fn recon_tick(&mut self)`); call it once per frame where `draw_lists` is called from the UI (grep `draw_lists(` in `src/ui/viewport.rs`).
- Test: `tests/app_logic.rs`

**Interfaces:**
- Consumes: `recon_exit` (Task 2).
- Produces: `pub fn recon_tick(&mut self)`: if `recon.on` and no loaded model has a cloud, calls `recon_exit`.

- [ ] **Step 1: Write the failing test** `recon_switches_off_when_the_cloud_is_gone`: enter, then `app.models[0] = None`, call `app.recon_tick()`; assert `!recon.on` and the camera equals the saved one.
- [ ] **Step 2: Run** it - Expected: compile error (`recon_tick`).
- [ ] **Step 3: Implement** `recon_tick` and call it before `draw_lists` in the viewport code.
- [ ] **Step 4: Run** it - Expected: PASS.
- [ ] **Step 5: Commit** `git commit -am "feat(recon): leave the mode when the cloud is closed"`.

### Task 4: Ribbon button and side window

**Files:**
- Modify: `src/ui/ribbon.rs` (Scene group, after the Point Cloud button at line ~1196)
- Modify: `src/ui.rs` (a window next to the `if self.cloud.show` block at line ~1919)
- Modify: `src/app.rs` (`ReconState` gets `pub show_panel: bool`)

**Interfaces:**
- Consumes: `recon_enter`, `recon_exit`, `recon_fit_box`, `CloudState` fields.

- [ ] **Step 1: Add the button** `rbtn(ui, "◫", "Reconstruction", "Point cloud only, cut with the section box (reconstruction preview)", self.recon.on, has_cloud)`; on click: `if self.recon.on { self.recon_exit() } else { self.recon_enter(); }`.
- [ ] **Step 2: Add the window** `egui::Window::new("◫ Reconstruction")`, shown while `recon.on`: a checkbox bound to `section.enabled`, a button *Fit to cloud* calling `recon_fit_box`, the point size slider and the density slider copied from the Point Cloud window (same fields `self.cloud.point_size`, `self.cloud.density`), and a weak line "Preview of the point cloud; planes and 2D extraction come in the next stages." Closing the window with the X calls `recon_exit`.
- [ ] **Step 3: Verify** `cargo build --release` succeeds, then `cargo clippy --release` shows 0 warnings and `bash packaging/ci/quality.sh` passes.
- [ ] **Step 4: Manual check** (not automatable): run the app, open `Palac_Moszna.laz` from `C:\Users\florin\Documents\Sample`, click *Reconstruction*: only points are drawn, the section box wraps the cloud and its handles cut it; click again: the model and the previous view return.
- [ ] **Step 5: Commit** `git add src/ui.rs src/ui/ribbon.rs src/app.rs` and `git commit -m "feat(recon): ribbon button and side window"`.

### Task 5: Roadmap and changelog

**Files:**
- Modify: `ROADMAP.md` (a "Reconstruction" entry: stage 1 done, stages 2-4 with the spec link), `CHANGELOG.md` (one bullet in the open section).

- [ ] **Step 1: Edit both files**, then `git commit -am "docs: reconstruction stage 1 in the roadmap and changelog"`.

---

**Self-review notes:** every spec requirement of stage 1 maps to a task (button: 4; mode that hides the model: 1; section box fitted to the cloud: 2; panel: 4; restore on exit: 2; state not in the project: 2 test). The spec's "controls: density and point size" are in Task 4. Types are consistent (`ReconState`, `recon_enter/exit/fit_box/tick`).
