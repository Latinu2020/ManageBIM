# egui upgrade: 0.29.1 -> 0.38.1

Prepared 2026-12-21. Nothing of this is applied on `main`; the work goes on its own branch `egui-upgrade`, with no other change in it.

## Versions (crates.io, checked 2026-12-21)

| Crate | Now | Target | Note |
| --- | --- | --- | --- |
| `eframe`, `egui`, `egui_extras` | 0.29.1 | 0.38.1 (2026-12-15) | one jump: the steps in between give nothing, each has its own breaking changes |
| `egui-phosphor` | 0.7.3 | 0.15.0 | 0.15 needs egui 0.38 (0.14: 0.36, 0.13: 0.35, 0.12: 0.34) |
| `installers/setup` | `=0.29.1` (glow, default_fonts) | 0.38.1 | same features; it is its own crate and lock file |

Keep `default-features = false` and the feature `glow` in both `Cargo.toml` files: eframe uses wgpu by default since 0.34, and the Mesa fallback (no graphics card) needs OpenGL. Check on the first build that `wgpu` / `naga` do not appear in `cargo tree` for the Windows app (the lock file got `naga` 30 in the test, to be checked: it may come from `egui-wgpu` only as an optional crate).

## What a first test showed (the `cargo check --lib` after raising the versions, not committed)

The right-hand column is from memory and from the compiler help; confirm each one against the egui 0.38 docs before changing the code.

479 errors, in the first compile phase only (more appear after, mostly borrow and type errors). About 100 warnings. They are mechanical:

| Count | What | Change |
| --- | --- | --- |
| 100 | `Ui::close_menu()` is gone | menus close by themselves on a click: remove the calls, then check each menu that must stay open (checkbox rows) |
| 51 | `Frame::none()` | `Frame::new()` |
| 35 | `.rounding(..)`, `Rounding` | `.corner_radius(..)`, `CornerRadius` (integer radii: `u8`) |
| 32 | `rect_stroke(rect, r, stroke)` | one more argument, `StrokeKind::Inside / Middle / Outside`; choose per call so the picture stays the same |
| 30 | `ctx.style()` | `ctx.global_style()` or `ctx.style_of(..)` (see the compiler help) |
| 18 + 17 + 3 | `popup_below_widget`, `toggle_popup`, `close_popup`, `any_popup_open` | the new `Popup` API |
| 15 | `ctx.screen_rect()` | `ctx.content_rect()` / `viewport_rect()`: not the same when panels are shown, check each use |
| 7 | `allocate_new_ui` | `Ui::new_child` / `UiBuilder` |
| 4 + 3 | `wants_keyboard_input`, `is_using_pointer` | renamed |
| 3 | `egui::Event::Screenshot` (self test and the dialogs) | `ViewportEvent` / `UserData` screenshot API |
| 1 | `eframe::App::update(ctx, frame)` | `ui` (+ `logic`): the whole `update()` of `src/ui.rs`, 515 lines |
| 1 | `egui::TopBottomPanel`, `SidePanel` | `Panel` |

Files with most of it: `src/ui.rs`, `src/ui/menus.rs`, `src/ui/ribbon.rs`, `src/ui/coordination.rs`, `src/theme.rs`, `src/ui/viewport.rs`. They were split out of `ui.rs` on 2026-12-21 so that each change is small and reviewable.

## Silent changes (compile, but look or act differently) - check by eye

From the egui changelog, 0.30 - 0.38: popups and menus rewritten (focus, closing, position), text rendering and kerning (widths of labels change: ribbon buttons, tree rows, tables), colour emojis (the emoji in labels and in `theme::icon_tint`), accessibility on by default (a cost per frame: measure), kinetic scrolling, `Frame` / `Margin` integer types, other defaults in some widgets (not checked). Read the sections of 0.31, 0.32 (popups, atoms), 0.34 (wgpu default) and 0.38 in `CHANGELOG.md` of egui while working.

## Order of work (one commit per step; `cargo check` between steps)

1. Branch `egui-upgrade` from `main` at the last released version; raise the versions of the three crates in `Cargo.toml` and of `eframe` in `installers/setup/Cargo.toml`; update the three lock files (`fuzz/Cargo.lock` too).
2. Renames that need no thought: `Frame::none`, `rounding`, `Rounding`, `screen_rect`, `style()`.
3. `rect_stroke` / `StrokeKind` (look at the picture: Inside keeps the old edge).
4. Menus and popups (`close_menu`, `popup_below_widget`...): the biggest part to check on screen.
5. Panels and `App::update` -> `ui` + `logic`.
6. The self test screenshot (`MANAGEBIM_SCREENSHOT`) and the dialogs that read it.
7. `cargo test --no-fail-fast`, `bash packaging/ci/quality.sh origin/main`, the web viewer test (it does not use egui, but the CI runs it).
8. Screens of every panel: `docs/egui-upgrade/before-main.jpg` is the first one (main window, sample building, 1656 x 1016, Windows, dark). Take the same screens with the new build and compare window by window: ribbon (every tab), tree, properties, the Clash window, Levels, Grids, Site updates, Settings, command palette, manual (F1), 2D drawing window, TimeLiner, Dashboard, start page, installer wizard.
9. A local installer (`tools\build\make-setup.ps1 -RequireComplete`) and a test on a clean user and over 0.33.3.

## Safety

- `main` and the tag `v0.33.3` stay as they are: going back is `git switch main`. No push of `egui-upgrade` to `main`, no tag, until the tests, the screens and the installer are checked and the owner says go.
- The branch can be pushed as a backup (`origin/egui-upgrade`) with a go-ahead; the CI runs there too.
- Compile with `CARGO_BUILD_JOBS=8`; the first build after the change is from scratch (`target` is deleted on purpose after releases).
- Linux and FreeBSD: eframe 0.38 may need other system packages (`libxkbcommon`, `wayland`, `libx11`): the CI jobs `linux` and `freebsd` show it; fix `.github/workflows/ci.yml` and `packaging/` in the same branch.
- A new version number for the application (0.35.0 in the roadmap) only when everything above is done.
