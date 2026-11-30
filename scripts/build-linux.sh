#!/usr/bin/env bash
# Gera o .deb e o AppImage do Pulso (x86_64) em target/release/bundle/.
# Uso: scripts/build-linux.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# Dependências de desenvolvimento locais (WebKitGTK, pkgconf...), quando existirem.
if [ -f .build/linux-deps/env.sh ]; then . .build/linux-deps/env.sh; fi
export PATH="$HOME/.cargo/bin:$ROOT/.build/toolchain/go/bin:$PATH"

# Os dois conectores entram no binário (include_bytes!).
if [ ! -f .build/linux-x64/pulso-bridge ] || [ ! -f .build/win32-x64/pulso-bridge.exe ]; then
  node scripts/build-bridge.cjs linux-x64 win32-x64
fi

# 1. Binário + .deb
cargo tauri build --bundles deb

# 2. AppImage. O plugin GTK do linuxdeploy chama `pkgconf` do PATH (ignora $PKG_CONFIG) e copia
#    os caminhos que ele devolve. Com as dependências num prefixo local, o shim reescreve o
#    prefixo para /usr, onde ficam as bibliotecas GTK do sistema.
LOCAL_USR="$ROOT/.build/linux-deps/root/usr"
SHIM="$ROOT/.build/pkgconf-shim"
if [ -x "$LOCAL_USR/bin/pkgconf" ]; then
  mkdir -p "$SHIM"
  cat > "$SHIM/pkgconf" <<SH
#!/bin/sh
"$LOCAL_USR/bin/pkgconf" "\$@" | sed 's|$LOCAL_USR|/usr|g'
SH
  chmod +x "$SHIM/pkgconf"
  export PATH="$SHIM:$PATH"
fi
# gtk-query-immodules-3.0 fica fora do PATH no Ubuntu 24.04.
for dir in /usr/lib/x86_64-linux-gnu/libgtk-3-0t64 /usr/lib/x86_64-linux-gnu/libgtk-3-0; do
  [ -d "$dir" ] && export PATH="$PATH:$dir"
done
export APPIMAGE_EXTRACT_AND_RUN=1 NO_STRIP=1
cargo tauri bundle --bundles appimage

# 3. A libwebkit2gtk procura os processos auxiliares em <AppDir>/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1,
#    mas o linuxdeploy não os copia. Sem eles a janela não abre.
BUNDLE="$ROOT/target/release/bundle/appimage"
APPDIR="$BUNDLE/Pulso.AppDir"
LIBDIR="$APPDIR/usr/lib/x86_64-linux-gnu"
HELPERS=""
for candidate in "$LOCAL_USR/lib/x86_64-linux-gnu/webkit2gtk-4.1" /usr/lib/x86_64-linux-gnu/webkit2gtk-4.1; do
  if [ -x "$candidate/WebKitWebProcess" ]; then HELPERS="$candidate"; break; fi
done
[ -n "$HELPERS" ] || { echo "WebKitWebProcess não encontrado" >&2; exit 1; }

PATCHELF="$(command -v patchelf || true)"
[ -n "$PATCHELF" ] || PATCHELF="$ROOT/.build/tools/patchelf"
[ -x "$PATCHELF" ] || { echo "patchelf não encontrado" >&2; exit 1; }

mkdir -p "$LIBDIR"
rm -rf "$LIBDIR/webkit2gtk-4.1"
cp -r "$HELPERS" "$LIBDIR/"
rm -f "$LIBDIR/webkit2gtk-4.1/MiniBrowser"
for f in "$LIBDIR"/webkit2gtk-4.1/WebKit*Process; do "$PATCHELF" --set-rpath '$ORIGIN/../..' "$f"; done
for f in "$LIBDIR"/webkit2gtk-4.1/injected-bundle/*.so; do "$PATCHELF" --set-rpath '$ORIGIN/../../..' "$f"; done

# 4. Reempacota o AppDir corrigido.
VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
OUT="Pulso_${VERSION}_amd64.AppImage"
cd "$BUNDLE"
rm -f "$OUT"
ARCH=x86_64 LDAI_OUTPUT="$OUT" ./tools/linuxdeploy-plugin-appimage.AppImage --appdir Pulso.AppDir
chmod +x "$OUT"

echo
echo "Pronto:"
echo "  $BUNDLE/$OUT"
ls "$ROOT"/target/release/bundle/deb/*.deb | sed 's/^/  /'
