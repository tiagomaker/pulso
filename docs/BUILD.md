# Compilar o Pulso

Este guia vai do clone do repositório até o `Pulso.exe`, o AppImage e o `.deb`. Ele também mostra como rodar os testes e as mesmas verificações da CI.

## Sumário

- [Visão geral](#visão-geral)
- [Requisitos](#requisitos)
- [1. A ponte (Go)](#1-a-ponte-go)
- [2. Rodar em modo de desenvolvimento](#2-rodar-em-modo-de-desenvolvimento)
- [3. Testes e verificações](#3-testes-e-verificações)
- [4. Gerar o Pulso.exe (Windows)](#4-gerar-o-pulsoexe-windows)
- [5. Gerar o AppImage e o .deb (Linux)](#5-gerar-o-appimage-e-o-deb-linux)
- [6. Capturas de tela da documentação](#6-capturas-de-tela-da-documentação)
- [Executáveis oficiais](#executáveis-oficiais)
- [Problemas comuns](#problemas-comuns)

## Visão geral

| Parte | Linguagem | Onde | O que vira |
| --- | --- | --- | --- |
| Núcleo | Rust | `core/` (crate `pulso-core`) | Biblioteca: leitura dos logs, estado das sessões, integrações e assistente |
| App | Rust + Tauri 2 | `src-tauri/` (crate `pulso`) | O executável, com janela, bandeja, notificações e modos |
| Interface | HTML, CSS e JS puros | `src/ui/` | Embutida no executável. Não tem bundler nem `npm install` |
| Ponte | Go | `bridge/` | `pulso-bridge`, embutida no executável com `include_bytes!` |
| Scripts | Node e Bash | `scripts/` | Build da ponte, empacotamento e capturas de tela |

> [!IMPORTANT]
> O executável embute a ponte do Linux e, no Windows, também a do Windows. Assim ele consegue instalar integrações tanto no Windows quanto dentro do WSL. Por isso **compile a ponte antes de qualquer `cargo build`, `cargo test` ou `cargo clippy`**. Sem ela, a compilação de `src-tauri` falha com `couldn't read .../pulso-bridge`.

## Requisitos

| Ferramenta | Versão | Para quê |
| --- | --- | --- |
| [Rust](https://rustup.rs) | stable (testado com 1.99) | Núcleo e app |
| [Tauri CLI](https://v2.tauri.app/reference/cli/) | 2.x (`cargo install tauri-cli --version "^2" --locked`) | `cargo tauri dev`/`build` |
| [Go](https://go.dev/dl/) | 1.22 ou mais novo | A ponte |
| [Node.js](https://nodejs.org) | 18 ou mais novo | Scripts de build. Não há dependências npm |

### Linux (Debian/Ubuntu)

```bash
sudo apt install build-essential curl file pkg-config patchelf \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev
```

Para outras distribuições, veja os [pré-requisitos do Tauri](https://v2.tauri.app/start/prerequisites/#linux).

### Windows

- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) com a carga "Desenvolvimento para desktop com C++".
- WebView2: já vem com o Windows 10 (atualizado) e o Windows 11.

### Para gerar o .exe a partir do Linux/WSL (opcional)

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
```

Você também precisa do `llvm-rc` no `PATH`, que compila os recursos do Windows (ícone e manifesto). Ele vem no pacote `llvm` da sua distribuição ou no [llvm-mingw](https://github.com/mstorsjo/llvm-mingw/releases). O `scripts/build-windows.sh` procura sozinho em `~/toolchains/llvm-mingw*/`.

## 1. A ponte (Go)

```bash
npm run bridge -- linux-x64 win32-x64
# o mesmo que: node scripts/build-bridge.cjs linux-x64 win32-x64
```

Os executáveis vão para estes caminhos:

| Alvo | Saída |
| --- | --- |
| `linux-x64` | `.build/linux-x64/pulso-bridge` |
| `win32-x64` | `.build/win32-x64/pulso-bridge.exe` |

A compilação usa `CGO_ENABLED=0`, `-trimpath` e `-ldflags="-s -w"`. O resultado é um binário estático, sem caminhos da sua máquina e sem símbolos de depuração. A ponte só usa a biblioteca padrão do Go.

Sem argumentos, o script compila só para a plataforma atual.

## 2. Rodar em modo de desenvolvimento

```bash
npm start
# o mesmo que: cargo tauri dev
```

Edite os arquivos em `src/ui/` e recarregue a janela. Mudanças em Rust recompilam sozinhas.

O app de desenvolvimento usa **as mesmas preferências** do app instalado: o identificador `io.pulsodesktop.app` é o mesmo. Se você não quer mexer nas suas preferências reais, faça uma cópia antes:

- Windows: `%APPDATA%\io.pulsodesktop.app\settings.json`
- Linux: `~/.config/io.pulsodesktop.app/settings.json`

## 3. Testes e verificações

Estas são as mesmas verificações que a [CI](../.github/workflows/ci.yml) roda em cada pull request:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd bridge && go vet ./...)
```

Os testes ficam em dois lugares:

- **`core/tests/`:** testes de integração do núcleo.
  - `scan.rs`: o assistente.
  - `sources.rs`: pastas, WSL e várias fontes.
  - `monitor.rs`: leitura incremental e estados.
  - `integrations.rs`: instalar e desinstalar as integrações sem estragar a configuração existente.
- **Módulos (`#[cfg(test)]`):** leitores de log (`readers.rs`), utilitários de valores JSON (`js.rs`) e autostart.

Todos rodam em pastas temporárias e **não tocam** nos seus arquivos reais de `~/.claude`, `~/.codex` ou `~/.gemini`.

## 4. Gerar o Pulso.exe (Windows)

### No Windows

```powershell
node scripts\build-bridge.cjs linux-x64 win32-x64
cargo build --release --target x86_64-pc-windows-msvc -p pulso --features custom-protocol
# resultado: target\x86_64-pc-windows-msvc\release\pulso.exe
```

### No Linux ou WSL (cross-compilação)

```bash
npm run dist:win
# resultado: dist/Pulso.exe
```

O script `scripts/build-windows.sh` faz três coisas:

1. compila as pontes, se ainda não existirem;
2. roda `cargo xwin build --release --target x86_64-pc-windows-msvc -p pulso --features custom-protocol`, acrescentando o `ucrt.lib` que o `lld-link` exige;
3. copia o resultado para `dist/Pulso.exe`.

O `.cargo/config.toml` liga o `+crt-static`. Com isso, o runtime do Visual C++ fica **dentro** do executável e o `.exe` roda em qualquer Windows 10 ou 11 sem instalar nada. O aviso `LNK4099` (PDB não encontrado) pode ser ignorado.

No Windows, o `--target` é importante: sem ele, a CRT estática também vale para os build scripts das dependências.

> [!NOTE]
> `--features custom-protocol` é o que faz o executável usar a interface embutida em vez de um servidor de desenvolvimento. O `cargo tauri build` liga essa opção sozinho; com `cargo build`, ligue à mão.

## 5. Gerar o AppImage e o .deb (Linux)

```bash
npm run dist:linux
```

Os arquivos ficam em:

- `target/release/bundle/deb/Pulso_<versão>_amd64.deb`
- `target/release/bundle/appimage/Pulso_<versão>_amd64.AppImage`

O script `scripts/build-linux.sh` corrige uma falha conhecida do empacotamento do Tauri. Os passos são estes:

1. `cargo tauri build --bundles deb` gera o binário e o `.deb`.
2. `cargo tauri bundle --bundles appimage` gera o AppDir com o `linuxdeploy`.
3. O `linuxdeploy` **não copia** os processos auxiliares do WebKitGTK (`WebKitWebProcess`, `WebKitNetworkProcess` e os injected bundles). Sem eles a janela não abre. O script copia esses arquivos para `usr/lib/x86_64-linux-gnu/webkit2gtk-4.1/` e ajusta o `rpath` com `patchelf`.
4. O AppDir corrigido é reempacotado com o `linuxdeploy-plugin-appimage`.

Se as bibliotecas de desenvolvimento não estão instaladas no sistema, mas num prefixo local, o script aceita um `.build/linux-deps/env.sh` com `PKG_CONFIG`, `PKG_CONFIG_PATH` e `LD_LIBRARY_PATH`. Nesse caso ele também cria um *shim* do `pkgconf`, para que o `linuxdeploy` encontre as bibliotecas GTK em `/usr`. Quem instalou os pacotes com `apt` não precisa de nada disso.

## 6. Capturas de tela da documentação

As imagens em `docs/screenshots/` são geradas com **dados fictícios**. A interface roda num Chromium headless com uma API simulada, então nenhum log real é lido.

```bash
npm install --no-save playwright-core
npx playwright-core install chromium
node scripts/screenshots.cjs
```

O script aceita duas variáveis de ambiente para usar instalações que você já tem:

- `PLAYWRIGHT_CORE`: caminho para o `playwright-core`;
- `CHROMIUM`: caminho para o executável do Chrome ou Chromium.

Se você mudar a interface, gere as capturas de novo no mesmo pull request.

## Executáveis oficiais

Os arquivos da [página de versões](https://github.com/tiagomaker/pulso/releases) **não** são gerados na máquina de ninguém. Quem gera é o workflow [`release.yml`](../.github/workflows/release.yml), no GitHub Actions:

| Arquivo | Runner | Comando |
| --- | --- | --- |
| `Pulso.exe` | `windows-2022` | `cargo build --release --locked --target x86_64-pc-windows-msvc -p pulso --features custom-protocol` (compilação nativa, sem `cargo-xwin`) |
| AppImage e `.deb` | `ubuntu-22.04` | `scripts/build-linux.sh` |

O Linux usa o Ubuntu 22.04 de propósito. Um binário só roda em distros com a glibc igual ou mais nova que a do lugar onde foi compilado, e a do 22.04 (2.35) é mais antiga que a das versões atuais.

Uma compilação local serve para desenvolver e testar. Ela embute caminhos da sua máquina, como o da pasta `~/.cargo/registry`, nas mensagens de erro do executável. Por isso ela não deve ser distribuída.

Para testar o empacotamento sem criar um release, rode o workflow à mão em **Actions → Release → Run workflow**. Os arquivos ficam como artefatos da execução.

## Problemas comuns

| Sintoma | Causa | Solução |
| --- | --- | --- |
| `couldn't read .../.build/linux-x64/pulso-bridge` | A ponte não foi compilada | `npm run bridge -- linux-x64 win32-x64` |
| `go: command not found` | Go fora do `PATH` | Instale o Go 1.22+ ou ajuste o `PATH` |
| `Package webkit2gtk-4.1 was not found` | Faltam bibliotecas de desenvolvimento | Instale os pacotes da seção [Linux](#linux-debianubuntu) |
| `llvm-rc not found` ao gerar o `.exe` no Linux | Falta o compilador de recursos | Instale o `llvm` ou o llvm-mingw |
| AppImage abre e fecha sem janela | Faltam os processos auxiliares do WebKit | Use `npm run dist:linux` em vez de só `cargo tauri build` |
| Janela em branco no Windows | WebView2 ausente ou desatualizado | Instale o [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) |
