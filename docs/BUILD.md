# Building Pulso

This guide goes from cloning the repository to `Pulso.exe`, the AppImage and the `.deb`. It also shows how to run the tests and the same checks as CI.

## Contents

- [Overview](#overview)
- [Requirements](#requirements)
- [1. The bridge (Go)](#1-the-bridge-go)
- [2. Run in development mode](#2-run-in-development-mode)
- [3. Tests and checks](#3-tests-and-checks)
- [4. Build Pulso.exe (Windows)](#4-build-pulsoexe-windows)
- [5. Build the AppImage and .deb (Linux)](#5-build-the-appimage-and-deb-linux)
- [Build the .dmg (macOS)](#build-the-dmg-macos)
- [6. Documentation screenshots](#6-documentation-screenshots)
- [Official executables](#official-executables)
- [Common problems](#common-problems)

## Overview

| Part | Language | Where | What it becomes |
| --- | --- | --- | --- |
| Core | Rust | `core/` (`pulso-core` crate) | Library: log reading, session state, integrations and setup assistant |
| App | Rust + Tauri 2 | `src-tauri/` (`pulso` crate) | The executable, with window, tray, notifications and modes |
| Interface | Plain HTML, CSS and JS | `src/ui/` | Embedded in the executable. No bundler and no `npm install` |
| Bridge | Go | `bridge/` | `pulso-bridge`, embedded in the executable with `include_bytes!` |
| Scripts | Node and Bash | `scripts/` | Bridge build, packaging and screenshots |

> [!IMPORTANT]
> The executable embeds the Linux bridge and, on Windows, the Windows one too. That way it can install integrations both on Windows and inside WSL. On macOS it embeds only the macOS one. So **compile the bridge before any `cargo build`, `cargo test` or `cargo clippy`**. Without it, the `src-tauri` build fails with `couldn't read .../pulso-bridge`.

## Requirements

| Tool | Version | What for |
| --- | --- | --- |
| [Rust](https://rustup.rs) | stable (tested with 1.99) | Core and app |
| [Tauri CLI](https://v2.tauri.app/reference/cli/) | 2.x (`cargo install tauri-cli --version "^2" --locked`) | `cargo tauri dev`/`build` |
| [Go](https://go.dev/dl/) | 1.22 or newer | The bridge |
| [Node.js](https://nodejs.org) | 18 or newer | Build scripts. There are no npm dependencies |

### Linux (Debian/Ubuntu)

```bash
sudo apt install build-essential curl file pkg-config patchelf \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev
```

For other distributions, see the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/#linux).

### Windows

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the "Desktop development with C++" workload.
- WebView2: already included with Windows 10 (updated) and Windows 11.

### macOS

- Xcode command line tools: `xcode-select --install`.

### To build the .exe from Linux/WSL (optional)

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
```

You also need `llvm-rc` on the `PATH`, which compiles the Windows resources (icon and manifest). It comes in your distribution's `llvm` package or in [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases). `scripts/build-windows.sh` looks in `~/toolchains/llvm-mingw*/` on its own.

## 1. The bridge (Go)

```bash
npm run bridge -- linux-x64 win32-x64
# same as: node scripts/build-bridge.cjs linux-x64 win32-x64
```

The executables go to these paths:

| Target | Output |
| --- | --- |
| `linux-x64` | `.build/linux-x64/pulso-bridge` |
| `darwin-arm64` | `.build/darwin-arm64/pulso-bridge` |
| `darwin-x64` | `.build/darwin-x64/pulso-bridge` |
| `win32-x64` | `.build/win32-x64/pulso-bridge.exe` |

The build uses `CGO_ENABLED=0`, `-trimpath` and `-ldflags="-s -w"`. The result is a static binary, with no paths from your machine and no debug symbols. The bridge uses only the Go standard library.

With no arguments, the script compiles only for the current platform.

## 2. Run in development mode

```bash
npm start
# same as: cargo tauri dev
```

Edit the files in `src/ui/` and reload the window. Rust changes recompile on their own.

The development app uses **the same preferences** as the installed app: the `io.pulsodesktop.app` identifier is the same. If you don't want to touch your real preferences, make a copy first:

- Windows: `%APPDATA%\io.pulsodesktop.app\settings.json`
- Linux: `~/.config/io.pulsodesktop.app/settings.json`
- macOS: `~/Library/Application Support/io.pulsodesktop.app/settings.json`

## 3. Tests and checks

These are the same checks that [CI](../.github/workflows/ci.yml) runs on every pull request:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd bridge && go vet ./...)
```

The tests live in two places:

- **`core/tests/`:** integration tests for the core.
  - `scan.rs`: the setup assistant.
  - `sources.rs`: folders, WSL and multiple sources.
  - `monitor.rs`: incremental reading and states.
  - `integrations.rs`: installing and uninstalling the integrations without damaging the existing configuration.
- **Modules (`#[cfg(test)]`):** log readers (`readers.rs`), JSON value utilities (`js.rs`) and autostart.

All of them run in temporary folders and **do not touch** your real files in `~/.claude`, `~/.codex` or `~/.gemini`.

## 4. Build Pulso.exe (Windows)

### On Windows

```powershell
node scripts\build-bridge.cjs linux-x64 win32-x64
cargo build --release --target x86_64-pc-windows-msvc -p pulso --features custom-protocol
# result: target\x86_64-pc-windows-msvc\release\pulso.exe
```

### On Linux or WSL (cross-compilation)

```bash
npm run dist:win
# result: dist/Pulso.exe
```

The `scripts/build-windows.sh` script does three things:

1. compiles both bridges again, so the executable never embeds one left over from an older build;
2. runs `cargo xwin build --release --target x86_64-pc-windows-msvc -p pulso --features custom-protocol`, adding the `ucrt.lib` that `lld-link` requires;
3. copies the result to `dist/Pulso.exe`.

`.cargo/config.toml` turns on `+crt-static`. With it, the Visual C++ runtime goes **inside** the executable and the `.exe` runs on any Windows 10 or 11 without installing anything. The `LNK4099` warning (PDB not found) can be ignored.

On Windows, `--target` is important: without it, the static CRT also applies to the build scripts of the dependencies.

> [!NOTE]
> `--features custom-protocol` is what makes the executable use the embedded interface instead of a development server. `cargo tauri build` turns this option on by itself; with `cargo build`, turn it on by hand.

## 5. Build the AppImage and .deb (Linux)

```bash
npm run dist:linux
```

The files are in:

- `target/release/bundle/deb/Pulso_<version>_amd64.deb`
- `target/release/bundle/appimage/Pulso_<version>_amd64.AppImage`

The `scripts/build-linux.sh` script fixes a known flaw in Tauri's packaging. These are the steps:

1. `cargo tauri build --bundles deb` produces the binary and the `.deb`.
2. `cargo tauri bundle --bundles appimage` produces the AppDir with `linuxdeploy`.
3. `linuxdeploy` **does not copy** the WebKitGTK helper processes (`WebKitWebProcess`, `WebKitNetworkProcess` and the injected bundles). Without them the window does not open. The script copies these files to `usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/` and adjusts the `rpath` with `patchelf`.
4. The fixed AppDir is repackaged with `linuxdeploy-plugin-appimage`.

If the development libraries are not installed on the system but in a local prefix instead, the script accepts a `.build/linux-deps/env.sh` with `PKG_CONFIG`, `PKG_CONFIG_PATH` and `LD_LIBRARY_PATH`. In that case it also creates a `pkgconf` *shim*, so that `linuxdeploy` finds the GTK libraries in `/usr`. If you installed the packages with `apt`, you need none of this.

## Build the .dmg (macOS)

On a Mac:

```bash
npm run dist:mac
# result: target/universal-apple-darwin/release/bundle/dmg/Pulso_<version>_universal.dmg
```

The `scripts/build-macos.sh` script adds the two Rust targets, compiles both macOS bridges and runs `cargo tauri build --target universal-apple-darwin`. Each half of the universal binary embeds the bridge of its own architecture.

The app gets an *ad-hoc* signature, which is enough for it to run but not for Gatekeeper to trust a downloaded copy. Notarization needs a paid Apple Developer account.

For development on a Mac, build only the bridge of your machine: `npm run bridge`.

## 6. Documentation screenshots

The images in `docs/screenshots/` are generated with **fictitious data**. The interface runs in a headless Chromium with a simulated API, so no real log is read.

```bash
npm install --no-save playwright-core
npx playwright-core install chromium
node scripts/screenshots.cjs
```

The script accepts two environment variables for using installations you already have:

- `PLAYWRIGHT_CORE`: path to `playwright-core`;
- `CHROMIUM`: path to the Chrome or Chromium executable.

If you change the interface, regenerate the screenshots in the same pull request.

## Official executables

The files on the [releases page](https://github.com/tiagomaker/pulso/releases) are **not** built on anyone's machine. They are built by the [`release.yml`](../.github/workflows/release.yml) workflow, on GitHub Actions:

| File | Runner | Command |
| --- | --- | --- |
| `Pulso.exe` | `windows-2022` | `cargo build --release --locked --target x86_64-pc-windows-msvc -p pulso --features custom-protocol` (native build, without `cargo-xwin`) |
| AppImage and `.deb` | `ubuntu-22.04` | `scripts/build-linux.sh` |
| `.dmg` | `macos-15` | `scripts/build-macos.sh`, then opened on an Apple silicon and on an Intel runner |

Linux uses Ubuntu 22.04 on purpose. A binary only runs on distros with a glibc equal to or newer than the one where it was compiled, and the one in 22.04 (2.35) is older than the one in current releases.

A local build is fine for developing and testing. It embeds paths from your machine, such as that of the `~/.cargo/registry` folder, in the executable's error messages. That is why it should not be distributed.

To test packaging without creating a release, run the workflow by hand under **Actions → Release → Run workflow**. The files are kept as artifacts of the run.

## Common problems

| Symptom | Cause | Solution |
| --- | --- | --- |
| `couldn't read .../.build/linux-x64/pulso-bridge` | The bridge was not compiled | `npm run bridge -- linux-x64 win32-x64` (on a Mac, `npm run bridge`) |
| `go: command not found` | Go is not on the `PATH` | Install Go 1.22+ or adjust the `PATH` |
| `Package webkit2gtk-4.1 was not found` | Development libraries are missing | Install the packages in the [Linux](#linux-debianubuntu) section |
| `llvm-rc not found` when building the `.exe` on Linux | The resource compiler is missing | Install `llvm` or llvm-mingw |
| AppImage opens and closes with no window | The WebKit helper processes are missing | Use `npm run dist:linux` instead of just `cargo tauri build` |
| Blank window on Windows | WebView2 is missing or outdated | Install the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
