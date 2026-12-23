# Building ManageBIM from source

Developer guide for the repository. For the overview, the downloads and the features see the [README](../README.md).


Requirements: [Rust](https://rustup.rs); `rust-toolchain.toml` sets the version and `rustup` installs it at the first `cargo` command. On Windows also Visual Studio 2022 Build Tools (C++ and .NET) and CMake.

```bash
git clone https://github.com/Latinu2020/ManageBIM.git
cd ManageBIM
cargo build --release        # the application and bimc-convert
cargo test                   # the test suite (test profile: no LTO)
```

The repository is self-contained. OpenCascade (STEP / IGES / BREP) and the Autodesk add-ins are optional; without them the application builds and runs, and those formats report that the runtime is missing. On Windows, `powershell -ExecutionPolicy Bypass -File tools\verify-release.ps1` runs the tests, the clippy/rustfmt gate, the release build with add-ins, the setup wizard, a Ray Trace smoke test through MCP and a SHA256 manifest. `tools\test\test-raytrace.ps1` can be used on its own; `tools\test\fuzz.ps1` needs nightly + cargo-fuzz.

<details>
<summary><b>Windows: add-ins, OpenCascade and the installer</b></summary>

```powershell
# OpenCascade runtime (STEP / IGES / BREP / ACIS solids), once
powershell -ExecutionPolicy Bypass -File tools\build\build-occt.ps1

# add-ins (the Autodesk API reference assemblies are restored by the scripts)
powershell -ExecutionPolicy Bypass -File revit-addin\build.ps1
powershell -ExecutionPolicy Bypass -File acad-addin\build.ps1
powershell -ExecutionPolicy Bypass -File navis-addin\build.ps1

# application and add-in installers
cargo build --release --features addins

# PBR material library, denoiser and software OpenGL, once
cargo run --release --bin fetch_pro_library
powershell -ExecutionPolicy Bypass -File tools\deps\get-oidn.ps1
powershell -ExecutionPolicy Bypass -File tools\deps\get-mesa.ps1

# setup wizard -> ManageBIM-Setup-<version>.exe
powershell -ExecutionPolicy Bypass -File tools\build\make-setup.ps1

# automated add-in test (AutoCAD / Plant 3D, Navisworks, Revit)
powershell -ExecutionPolicy Bypass -File tools\test\test-addins.ps1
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

**Continuous integration** — every push to `main` and every pull request is built and tested on Windows, Linux and FreeBSD with [GitHub Actions](../.github/workflows/ci.yml), together with clippy, formatting and licence checks.

To catch an unformatted new file before GitHub does, run the setup script once per clone; it enables the repository's pre-push hook:

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup-dev.ps1     # Windows
```

```bash
sh tools/setup-dev.sh                                            # Linux, FreeBSD
```

On Windows, `-Runtimes` also downloads Open Image Denoise and Mesa, which `make-setup.ps1` puts in the installer; they are not kept in the repository. The hook can be skipped once with `git push --no-verify`.

## Publishing a release

1. Set the version in `Cargo.toml`, `installers/setup/Cargo.toml`, the three `Cargo.lock` files (the root, `installers/setup` and `fuzz`) and `installers/user/install.ps1`; add a `## <version>` section to `CHANGELOG.md` (it becomes the release notes) and a table under *What's new* in `README.md`.
2. Merge the work into `main`, push it and wait for a green CI run.
3. Check, without changing anything (needs `cargo install cargo-deny cargo-audit --locked`):

```powershell
powershell -ExecutionPolicy Bypass -File tools\release.ps1
```

4. Publish (creates the tag `v<version>` and pushes it):

```powershell
powershell -ExecutionPolicy Bypass -File tools\release.ps1 -Publish
```

GitHub then builds the Windows setup, the portable zip, the Linux AppImage and the FreeBSD package, writes the checksum and publishes them on [Releases](https://github.com/Latinu2020/ManageBIM/releases) (about an hour). Versions with `-rc` or `-beta` are published as *Pre-release*; the *Latest* release stays the last stable one. If the Windows, setup, `quality` or `occt` (OpenCascade) job fails, the release stays a draft: re-run the failed jobs, and it is published once they pass.

## Repository layout

| Folder | Content |
|---|---|
| `src/` | Application (egui / OpenGL), file readers, clash detection, model checker, renderer and path tracer, exporters |
| `src/bin/` | `bimc-convert` command-line converter and build tools |
| `revit-addin/`, `acad-addin/`, `navis-addin/` | C# add-ins |
| `installers/`, `packaging/` | Windows setup wizard; Linux AppImage and FreeBSD packaging |
| `tests/` | Integration, robustness and endurance tests |
| `tools/` | Build, packaging and add-in test scripts |

Further documentation: [BIMC file format](../BIMC_FORMAT.md) · [Changelog](../CHANGELOG.md) · [Roadmap](../ROADMAP.md) · [Third-party components](../THIRD_PARTY.md) · [Going back to 0.33.3](ROLLBACK.md)

---
