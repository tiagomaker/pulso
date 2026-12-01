#!/usr/bin/env bash
# Builds the portable Pulso.exe (x86_64, no installer) from Linux/WSL with cargo-xwin.
# Requirements: rustup target x86_64-pc-windows-msvc, cargo-xwin and llvm-rc (llvm-mingw or LLVM on PATH).
# On native Windows: cargo build --release --target x86_64-pc-windows-msvc -p pulso --features custom-protocol
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
export PATH="$HOME/.cargo/bin:$ROOT/.build/toolchain/go/bin:$PATH"
if ! command -v llvm-rc >/dev/null; then
  for dir in "$HOME"/toolchains/llvm-mingw*/llvm-mingw-*/bin; do
    [ -x "$dir/llvm-rc" ] && export PATH="$PATH:$dir" && break
  done
fi

if [ ! -f .build/linux-x64/pulso-bridge ] || [ ! -f .build/win32-x64/pulso-bridge.exe ]; then
  node scripts/build-bridge.cjs linux-x64 win32-x64
fi

TARGET=x86_64-pc-windows-msvc
# RUSTFLAGS overrides the rustflags in .cargo/config.toml. cargo-xwin's lld-link needs ucrt.lib
# to be explicit; MSVC's link.exe does not (there it duplicates wcslen).
export RUSTFLAGS="-C target-feature=+crt-static -C link-arg=ucrt.lib"
cargo xwin build --release --target "$TARGET" -p pulso --features custom-protocol

mkdir -p dist
cp "target/$TARGET/release/pulso.exe" dist/Pulso.exe
echo
echo "Done: $ROOT/dist/Pulso.exe"
