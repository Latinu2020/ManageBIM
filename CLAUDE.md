# ManageBIM - working rules

Rust / egui BIM viewer, with C# add-ins for Revit, AutoCAD and Navisworks. Build steps: `docs/BUILDING.md`. The owner writes Romanian: answer in Romanian.

## Git and releases
- Commit locally when asked. **Push, tag and release only after a fresh go-ahead**, each time.
- A release: bump `Cargo.toml`, `installers/setup/Cargo.toml`, the three `Cargo.lock` files (also `fuzz/`), `installers/user/install.ps1`; add a section to `CHANGELOG.md` and the news table in `README.md`; then push `main`, wait for the CI to be green, tag `vX.Y.Z`, wait for the tag CI (it builds the five release files and publishes). Never re-tag an existing tag.
- Never commit `clippy.log`. Do not touch `las2mesh.exe` / `las2mesh`.

## Build and tests
- Limit the compile cores: `CARGO_BUILD_JOBS=8` and `RUST_TEST_THREADS=8`. Do not change the repo config for this.
- Tests: plain `cargo test --no-fail-fast`, **never `--release`** (about 6 minutes against 90). While working run only the affected file (`--test <name>`), the whole suite once before a commit.
- Before a push: `bash packaging/ci/quality.sh origin/main` (clippy baseline is 0 warnings). The web viewer has its own test: `python packaging/ci/web_viewer_test.py` (needs Chrome / Edge, or `CHROME=<path>`).
- Build the installer only when asked (`tools/build/make-setup.ps1`).
- Tests must not touch the real settings: redirect `APPDATA` / `LOCALAPPDATA` to a temporary folder.

## Product rules
- A `.bimc` cache holds every entity of the model, like a Navisworks NWC; nothing is dropped or kept somewhere else.
- The application leaves **no files beside the user's own**: one cache per source, no `.meta` / `.lines` / `.log` / `.bak`. Extra data goes inside the `.bimc` (the `MBXT` trailer) or in the application's own folder. Ask where a new file goes before writing one.
- Every text in the interface needs a Romanian translation (a test checks it).
- Do not break what works in the 3D extraction and the add-ins; test a change before saying it is done. No multi-view window.

## Roadmap
`ROADMAP.md` lists what is done and what is next; update it when a point is done.
