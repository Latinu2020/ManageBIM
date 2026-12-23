# Contributing to ManageBIM

Bug reports, ideas and pull requests are welcome, in English or Romanian. Security problems go through [SECURITY.md](SECURITY.md), not through public issues.

## Set up

1. Install [Rust](https://rustup.rs). The version is set in `rust-toolchain.toml` and `rustup` installs it on its own. The other requirements are in the [developer guide](docs/BUILDING.md).
2. Clone the repository and run the setup script once. It enables the pre-push hook, which checks the formatting of new `.rs` files:

```powershell
powershell -ExecutionPolicy Bypass -File tools\setup-dev.ps1     # Windows
```

```bash
sh tools/setup-dev.sh                                            # Linux, FreeBSD
```

## Before a pull request

- Open an issue first for a large change, so the direction is agreed before the work.
- Work on a branch from `main` and keep one subject per pull request.
- Run `cargo test --no-fail-fast` (without `--release`, which is much slower).
- Run `bash packaging/ci/quality.sh origin/main`: no clippy warnings, and new files formatted.
- If the web viewer changed, run `python packaging/ci/web_viewer_test.py` (needs Chrome or Edge).

CI repeats these checks on Windows, Linux and FreeBSD.

## Rules of the project

- Every text in the interface has a Romanian translation in `src/i18n.rs`; a test checks it.
- The application leaves no extra files beside the user's own.
- Tests do not touch the real settings: point `APPDATA` and `LOCALAPPDATA` to a temporary folder.
- Do not commit downloaded or built binaries (`tools/third_party/`, `target/`, `dist/`), or real project models. Test files are small and free to share.
- A new dependency needs a licence allowed by `deny.toml`; components shipped with the application are listed in `THIRD_PARTY.md`.

Contributions are published under the [MIT License](LICENSE) of the project.
