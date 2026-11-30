#!/usr/bin/env bash
# Gera o Pulso.exe portátil (x86_64, sem instalador) a partir do Linux/WSL com cargo-xwin.
# Requisitos: rustup target x86_64-pc-windows-msvc, cargo-xwin e llvm-rc (llvm-mingw ou LLVM no PATH).
# No Windows nativo: cargo build --release -p pulso --features custom-protocol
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
cargo xwin build --release --target "$TARGET" -p pulso --features custom-protocol

mkdir -p dist
cp "target/$TARGET/release/pulso.exe" dist/Pulso.exe
echo
echo "Pronto: $ROOT/dist/Pulso.exe"
