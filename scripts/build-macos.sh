#!/usr/bin/env bash
# Builds the universal Pulso .dmg (Apple silicon and Intel) in target/universal-apple-darwin/release/bundle/dmg/.
# Usage: scripts/build-macos.sh (on a Mac)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

[ "$(uname -s)" = Darwin ] || { echo "The macOS package can only be built on a Mac." >&2; exit 1; }
export PATH="$HOME/.cargo/bin:$PATH"

rustup target add aarch64-apple-darwin x86_64-apple-darwin

# Each half of the universal binary embeds the bridge of its own architecture (include_bytes!).
node scripts/build-bridge.cjs darwin-arm64 darwin-x64

# tauri.conf.json asks for an ad-hoc signature ("-"), which Apple silicon requires to run anything.
cargo tauri build --target universal-apple-darwin --bundles app,dmg

echo
echo "Done:"
ls "$ROOT"/target/universal-apple-darwin/release/bundle/dmg/*.dmg | sed 's/^/  /'
