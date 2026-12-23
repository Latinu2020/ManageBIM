#!/bin/sh
# Prepares a clone for development; run it once (Linux, FreeBSD, Git Bash):   sh tools/setup-dev.sh
# Enables the pre-push hook in .githooks. Changes only this clone's git configuration.
set -e
cd "$(dirname "$0")/.."
current="$(git config --get core.hooksPath || true)"
if [ -n "$current" ] && [ "$current" != ".githooks" ]; then
    echo "core.hooksPath is already set to '$current'; nothing was changed." >&2
    echo "To use the hooks of this repository: git config core.hooksPath .githooks" >&2
    exit 1
fi
git config core.hooksPath .githooks
echo "pre-push hook enabled (undo: git config --unset core.hooksPath)"
PATH="$HOME/.cargo/bin:$PATH"
command -v rustfmt >/dev/null 2>&1 || echo "rustfmt not found: the hook skips its check until Rust is installed (https://rustup.rs)"
