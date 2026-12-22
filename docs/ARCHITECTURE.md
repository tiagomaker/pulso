# Pulso architecture

This document explains how Pulso works on the inside: where the data comes from, how it turns into the cards and the activity list, and why each piece exists. It was written for anyone who wants to contribute, audit the code or just understand what the program does on their computer.

> One-sentence summary: from time to time, Pulso **reads** the history files that Claude Code, Codex and Gemini CLI already write to your disk, calculates the totals and shows them in a small window. It does not talk to any server.

## Contents

- [Overview](#overview)
- [Repository layout](#repository-layout)
- [The refresh cycle](#the-refresh-cycle)
- [Sources: where histories are looked for](#sources-where-histories-are-looked-for)
- [The monitor: from files to rows](#the-monitor-from-files-to-rows)
- [Per-agent readers](#per-agent-readers)
- [How the numbers are calculated](#how-the-numbers-are-calculated)
- [Live sessions and approval requests](#live-sessions-and-approval-requests)
- [Optional integrations and the bridge](#optional-integrations-and-the-bridge)
- [The setup assistant (scan)](#the-setup-assistant-scan)
- [The Tauri application](#the-tauri-application)
- [The interface](#the-interface)
- [Preferences and Pulso's own files](#preferences-and-pulsos-own-files)
- [Design decisions](#design-decisions)
- [Known limitations](#known-limitations)

## Overview

```mermaid
flowchart LR
  subgraph Disk["Your disk (read-only)"]
    C["~/.claude/projects/**/*.jsonl"]
    X["~/.codex/sessions/**/*.jsonl"]
    G["~/.gemini/tmp/*/chats/session-*.json"]
    W["\\\\wsl.localhost\\&lt;distro&gt;\\home\\..."]
  end
  subgraph Core["pulso-core (Rust, no UI)"]
    S["sources.rs<br/>finds the folders"]
    M["monitor.rs<br/>indexes and aggregates"]
    R["readers.rs<br/>understands each format"]
  end
  subgraph App["pulso (Tauri 2)"]
    L["2.5 s loop"]
    T["tray and notifications"]
    E["pulso:state event"]
  end
  UI["src/ui<br/>plain HTML + CSS + JS"]

  C & X & G & W --> S --> M --> R --> M
  L --> M
  M --> L --> T
  L --> E --> UI
  UI -- "invoke(...)" --> App
```

The project has three parts that compile separately:

| Part | Language | What it does |
| --- | --- | --- |
| `core/` (`pulso-core`) | Rust | All the logic: finding the folders, reading the histories, counting tokens, building the activity list, installing and removing integrations, looking for installed agents. It does not depend on Tauri and is covered by the tests. |
| `src-tauri/` (`pulso`) | Rust + Tauri 2 | The application: window, tray, notifications, preferences, start at login, taskbar mode. It calls `core` and hands the result to the interface. |
| `src/ui/` | HTML, CSS and JavaScript with no framework | What appears on screen. It receives the finished state and only draws it. |
| `bridge/` | Go | A small executable used **only** by the optional integrations. It is called by Claude Code or Codex and writes a JSON file that Pulso reads later. |

## Repository layout

```text
pulso/
├── Cargo.toml              # workspace: core + src-tauri, lean release profile
├── .cargo/config.toml      # Windows: static CRT, so the .exe runs without installing anything
├── core/
│   ├── src/
│   │   ├── lib.rs          # Provider (Claude, Codex, Gemini), platform(), now_ms()
│   │   ├── sources.rs      # local folders, WSL distros, folders chosen by the user
│   │   ├── monitor.rs      # LocalMonitor: index, incremental reading, aggregation
│   │   ├── readers.rs      # parses each line/file from each agent
│   │   ├── integrations.rs # turns the Claude and Codex integrations on/off
│   │   ├── scan.rs         # setup assistant: what is installed and where
│   │   ├── storage.rs      # JSON reading and folder listing
│   │   ├── process.rs      # windowless processes with a timeout; live PID check
│   │   └── js.rs           # JavaScript-style conversion rules (see "Design decisions")
│   └── tests/              # integration tests with temporary folders
├── src-tauri/
│   ├── src/main.rs         # commands, refresh loop, tray, bar, notifications
│   ├── src/autostart.rs    # Run registry key (Windows), LaunchAgent (macOS) and .desktop file (Linux)
│   ├── src/language.rs     # texts the system draws, in each language
│   ├── tauri.conf.json     # window, CSP, packaging
│   ├── capabilities/       # minimal window permissions
│   └── icons/
├── src/ui/
│   ├── index.html
│   ├── ui.js               # the whole interface
│   ├── i18n.js             # interface translations
│   ├── pulso-api.js        # thin layer over window.__TAURI__
│   ├── styles.css
│   └── assets/             # Inter font (OFL), tray icons
├── bridge/                 # pulso-bridge in Go
├── scripts/                # builds and screenshots
└── docs/
```

## The refresh cycle

When the application opens (`setup` in `src-tauri/src/main.rs`), two threads are created:

1. **Refresh** – does a full read immediately (`refresh(&app, true)`) and then repeats every **2.5 seconds** (`INTERVAL`).
2. **Bar watcher** – every **500 ms**, checks whether taskbar mode needs to be repositioned or hidden (for example, when a game goes full screen on Windows).

Each `refresh` follows these steps:

1. It tries to take the `reading` lock with `try_lock`. If another read is still in progress and this one is not forced, it is simply skipped. That way, a slow disk never piles up reads.
2. It calls `monitor.collect(now, force)` and finds out, for each agent, where the integrations should be installed (`monitor.target`). Both calls run inside `catch_unwind`: if something unexpected happens, the app stays open and shows a warning in the footer instead of closing.
3. It works out which notifications are new (`pending_notices`) and how many sessions are waiting for you.
4. It updates the tray icon **only when** that number changes: the normal icon, or the highlighted icon with the tooltip "Pulso · N sessions waiting".
5. It shows the system notifications and emits the `pulso:state` event with the full state to the interface.

The interface's refresh button calls the `refresh` command, which forces a new scan of the folders.

## Sources: where histories are looked for

A **source** (`Source`) is a place with the three agent folders: the Claude one, the Codex one and the Gemini one. `core/src/sources.rs` builds the list of sources:

| Source | How it is found |
| --- | --- |
| **This computer** (`local`) | The home folder (`home_dir`) with `.claude`, `.codex` and `.gemini`. The `CLAUDE_CONFIG_DIR`, `CODEX_HOME` and `GEMINI_CLI_HOME` variables are honored when set. |
| **WSL distros** (Windows only) | `wsl.exe --list --running --quiet` lists the distros that are **already running**. For each one, Pulso looks for home folders in `\\wsl.localhost\<distro>\home\*` (and `\\wsl$\...` as a fallback) and in `/root`. The list is rebuilt every **60 s** (`DISCOVERY_INTERVAL`) or when you ask. Set `PULSO_WSL=0` to turn this search off. |
| **Chosen folders** | In Preferences → Your AI tools you can add a folder (a backup, another user, an external drive). `scan::custom_source` accepts a home folder that contains `.claude`, `.codex` or `.gemini`, or an agent's own folder, as long as it has the files that only that agent creates (see "markers" below). |

**Pulso never starts a WSL distro on its own.** Listing stopped distros (`all_distros`) does not start them. The only function that starts a distro is `wake_distro`, and it only runs when you click the corresponding button in the setup assistant. The name it receives is validated before being passed to `wsl.exe`.

Duplicate sources (for example, a chosen folder that points to the same local folder) are detected by `same_logs` and ignored.

## The monitor: from files to rows

`LocalMonitor` (`core/src/monitor.rs`) keeps the following from one refresh to the next:

- `readers`: one incremental reader per history file and per agent.
- `index`: the list of recent files for each agent.
- `known`: what is already known about each source (live sessions, approvals, limits).

### 1. Indexing

A new folder scan happens when the refresh is forced, when there is no index yet, or every **8 seconds** (`SCAN_INTERVAL`). For each source and agent, `index_sessions` lists the files:

| Agent | Files |
| --- | --- |
| Claude Code | `<claude>/projects/**/*.jsonl` (subagents, "sidechains", are flagged so they don't become rows of their own) |
| Codex | `<codex>/sessions/YYYY/MM/DD/*.jsonl` |
| Gemini CLI | `<gemini>/tmp/<project>/chats/session-*.json` |

Only files modified in the **last 7 days** (`RECENT`) are included, sorted from newest to oldest and capped at **180 per agent** (`MAX_FILES`). If the cap cuts off files from today, the total is marked as **partial** and the interface shows it.

### 2. Incremental reading

`update_logs` keeps a reader only for the files in the index. Each reader remembers how far it has read and, on each cycle, reads **only what was appended**, in **512 KiB** chunks (`CHUNK_SIZE`). The first time, large files are read from the end, and the beginning (the first **96 KiB**, `HEAD_SIZE`) is read to get the session's name and project.

Safeguards:

- If the file became **smaller** than the saved position, or if the **inode changed** (the file was recreated), the reader starts over from zero.
- A line longer than **3 MiB** (`MAX_LINE`) is discarded instead of tying up memory.
- A read error discards the reader; it is recreated on the next cycle.
- Readers for files that left the index are released.

### 3. Aggregation

For each active source, the monitor also reads Claude's live sessions, Codex's approval requests and `limits.json` (see the next sections). Then:

1. Live sessions and approvals from several sources are merged by the most recent record (`at`). For limits, the newest report wins.
2. Each session becomes one or more activity **rows** (`Activity`) of kind `working` (in progress), `waiting` (waiting for you), `done` (completed) or `error`.
3. Subagents do not become rows, and repeated sessions are merged.
4. Open rows (in progress or waiting) appear first, and the history is capped at **70 rows**.
5. A session with nothing new for more than **90 minutes** (`ACTIVE_TIMEOUT`) is no longer considered "in progress".
6. The `sources` list tells the interface which places the data came from, such as "Windows" or "Ubuntu".

The result is a `Snapshot` with `providers` (cards), `rows` (activity) and `sources`.

## Per-agent readers

`core/src/readers.rs` turns each record into changes to the session (`Session`):

| Event in the history | Effect |
| --- | --- |
| A message from you or a tool use | Session **in progress** |
| The assistant's final response | **Completed** row, with the response text |
| API or turn error | **Error** row |
| Claude: unanswered `AskUserQuestion` | **Waiting for you** (reason `input`) |
| Claude: unanswered `ExitPlanMode` | **Waiting for approval** of the plan (reason `approval`) |
| Codex: unanswered `request_user_input` | **Waiting for you** (reason `input`) |
| Codex: `event_msg` → `token_count` | Token sum and limits (`rate_limits.primary` = short window, `secondary` = weekly) |
| Codex: `turn_context` with an Ergo `model` | The turn's tokens also go to `ergo_days`, which feeds the Ergo card (`readers::is_ergo`) |
| Gemini: `session-*.json` file | Messages and `tokens.total` of each response |

Text is cleaned before it reaches the screen: internal markup is removed, whitespace is normalized and the length is limited. Each session keeps at most the last **16** history entries.

## How the numbers are calculated

| Agent | Today's tokens | Limits |
| --- | --- | --- |
| **Claude Code** | Sum of `input_tokens + output_tokens + cache_creation_input_tokens + cache_read_input_tokens` of each response. Each `message.id` is counted **once**, because Claude writes the same response on several lines. | The history files do not carry the limits. They only appear with the optional "Claude Code limits" integration, which reads what Claude Code itself passes to the status line. |
| **Codex** | The difference between one `total_token_usage.total_tokens` and the previous one. After a truncated read, the next total becomes the new baseline, so that everything is not counted again. | `rate_limits` from the history itself: `primary` (5 h window) and `secondary` (weekly), with the percentage used and the reset time. |
| **Gemini CLI** | `tokens.total` of each response. | Not reported by Gemini CLI. |

"Today" is the day in your computer's time zone (`js::local_day`). A limit is considered **stale** when the reset time has already passed or, if there is no time, when the last report is more than 7 days old. The interface shows that state instead of an old number.

Each provider also carries `model`: the model named by the latest answer or turn of its most recent main session (subagent sessions are ignored), or empty when no log names one.

## Live sessions and approval requests

### Claude Code

Claude Code writes one file per open session in `<claude>/sessions/*.json`, with `sessionId`, `pid` and `status`. Pulso considers the session alive when:

- **On the same system:** the `pid` process exists. On Linux, sessions from another PID *namespace* (another container) are ignored.
- **On WSL, seen from Windows:** Windows cannot query Linux processes, so Pulso reads `\\wsl.localhost\<distro>\proc\<pid>\stat` and checks that the start time matches the recorded `procStart`. That way, a PID reused by another program is not mistaken for the session.

A live session with `status: "waiting"` more recent than the last progress becomes **waiting for you** (reason `attention`).

### Codex

Codex does not write an approval request to the history while it waits. With the "Codex approvals" integration turned on, the `PermissionRequest` hook calls the bridge, which writes `<codex>/pulso/approvals/<sha256(session)>.json`. Pulso reads these files and shows the session as **waiting for approval** (reason `approval`). When the session moves on again, the row disappears.

## Optional integrations and the bridge

The integrations stay **off** until you click "Enable" in Preferences. They exist because two pieces of data do not appear in the histories: Claude's limits and Codex's approval requests.

### The bridge (`bridge/`)

A Go executable with no dependencies, compiled with `CGO_ENABLED=0 go build -trimpath -ldflags="-s -w"`. The Linux and Windows copies are embedded in Pulso; the macOS app carries only its own. When you enable an integration, the right copy is written to `<agent folder>/pulso/pulso-bridge` (or `.exe`) with `0700` permissions. On WSL, the permission is applied with `wsl.exe -d <distro> --exec chmod 700`.

| Verb | Who calls it | What it does |
| --- | --- | --- |
| `claude-status` | Claude Code, as the status line command | Reads the JSON from standard input and writes `pulso/limits.json` with `five_hour`, `seven_day` and `spend_limit`. Then it **passes the same input on to the status line you already had**, so it keeps showing up the same way. |
| `codex-approval` | Codex, through the `PermissionRequest` hook | Writes `pulso/approvals/<sha256(session)>.json` with the time, the project folder name (**only the final name**, not the path) and at most 700 characters of the message. |

The bridge reads at most **8 MB** of input, creates folders with `0700` permissions and never accesses the network.

### How the configuration is changed (`core/src/integrations.rs`)

**Claude Code:** `settings.json` → `statusLine`.

- **When enabling:** the current status line is copied to `pulso/statusline.json` and replaced with the bridge command.
- **A status line that is not a command:** if your status line is not of the command type, the integration **refuses** to replace it.
- **When disabling:** the original status line is restored from the backup and `limits.json` is deleted.

**Codex:** `hooks.json` → `hooks.PermissionRequest`.

- **When enabling:** **one** entry `{type: "command", command, timeout: 3, statusMessage: "Pulso"}` is added.
- **When disabling:** only that entry is removed. Your other hooks stay as they were.

Guarantees for both cases:

- The file is read again immediately before writing. If it changed in the meantime (for example, because you edited it), the write is canceled.
- The file's original permissions are kept.
- On Windows, the command goes through `powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand`, so that paths with spaces or accented characters work without quoting problems.
- The integration is installed in the source you use most: the one with the most recently modified history (`monitor.target`). The interface shows where it was installed, for example "Ubuntu".

## The setup assistant (scan)

`core/src/scan.rs` answers "which AI tools do you use and where", without changing anything:

| State | Meaning |
| --- | --- |
| `found` | There is conversation history: Pulso already shows the data. |
| `installed` | The program is installed, but there are no conversations yet. |
| `missing` | It was not found. |

An agent counts as **installed** when any one of these shows up:

- **The program** (`claude`, `codex` or `gemini`): on the `PATH`, in `~/.local/bin`, `~/.claude/local`, `~/.bun/bin`, `~/.npm-global/bin`, `%APPDATA%\npm`, `/usr/local/bin` or `/opt/homebrew/bin`.
- **The editor extension:** `anthropic.claude-code-*` or `openai.chatgpt-*` in `.vscode`, `.vscode-insiders`, `.cursor`, `.windsurf` or `.vscode-server`.
- **The Claude desktop app:** `%LOCALAPPDATA%\AnthropicClaude`, `%APPDATA%\Claude` or `~/.config/Claude`.
- **Files that only the agent creates:**

| Agent | Markers |
| --- | --- |
| Claude Code | `history.jsonl`, `settings.json`, `.credentials.json`, `statsig` |
| Codex | `config.toml`, `auth.json`, `history.jsonl`, `version.json` |
| Gemini CLI | `settings.json`, `oauth_creds.json`, `google_accounts.json`, `installation_id` |

Pulso only checks whether these files **exist**. Their contents (including credentials) are never read.

The scan also reports which WSL distros are not running, so that the setup assistant can offer "Start and search".

## The Tauri application

### Commands exposed to the interface

| Command | What it does |
| --- | --- |
| `state` | Returns the last computed state. |
| `refresh` | Forces a new full read. |
| `preference` | Changes a preference. Only known keys and types are accepted (`valid_preference`). |
| `integrate` | Turns an integration on or off. |
| `scan` | Runs the setup assistant. |
| `wake_distro` | Starts a WSL distro (only on click). |
| `pick_folder` / `remove_folder` | Adds or removes a chosen folder. |
| `minimize`, `move_bar`, `quit` | Window and bar control. |
| `bar_popup` | In taskbar mode, makes the strip window taller by the height of the details panel (`0` closes it) and says whether the panel goes above or below the strip. |

### Window security

- **Strict CSP:** `default-src 'none'`. Scripts, styles, images and fonts can only come from the app itself, and connections are only allowed to the Tauri IPC bridge. There are no remote resources at all, not even fonts.
- **Minimal capabilities:** `core:default` and `core:window:allow-start-dragging`. The interface has no access to the file system, to processes or to the shell, and can only call the commands in the table above.
- **Plugins:** `single-instance` (opening it again just focuses the existing window), `notification` and `dialog` (for choosing folders).

### Tray, notifications and window modes

- **Tray:** "Open Pulso", "Always on top", "Taskbar mode" and "Quit Pulso". A left click opens the window.
- **Notifications:** shown for `waiting`, `done` or `error` rows from the last **45 seconds**, at most **3 per cycle**. They use the titles "Session waiting", "Response complete" and "The session hit an error". On Windows, the app registers itself under `HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app` so that notifications show Pulso's name and icon.
- **Discreet mode:** the window becomes a carousel with only the usage cards you selected.
- **Taskbar mode:** a strip the height of the system taskbar, which can be dragged horizontally (`move_bar`). The position is saved in `barX`. On Windows, the strip hides when another program is full screen (`desktop::fullscreen`). Clicking an agent opens a details panel in the same window (`bar_popup`).
- **Private mode:** the "Hide projects" option erases the rows' message, name and project, and each provider's model, **before** sending them to the interface (`state_value`). That way, this text never even reaches the window.

### Start at login (`autostart.rs`)

- **Windows:** a `Pulso` value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` with `"<exe path>" --autostart`. It does not require administrator rights.
- **Linux:** `$XDG_CONFIG_HOME/autostart/pulso.desktop` (or `~/.config/autostart/`). When Pulso runs as an AppImage, the path written is that of the AppImage (`$APPIMAGE`), not that of the temporary mount folder. The path is escaped according to the *desktop entries* specification.
- **macOS:** `~/Library/LaunchAgents/io.pulsodesktop.app.plist`, with `RunAtLoad`. It is refused while Pulso runs from the disk image or from the temporary copy macOS makes of downloaded apps, because that path does not exist at the next login.
- **When starting with `--autostart`:** Pulso opens straight to the tray, without showing the window, when the tray is available and taskbar mode is off.

## The interface

`src/ui` is plain HTML, CSS and JavaScript, with no framework, no bundler and no npm dependencies. `pulso-api.js` is a thin layer over `window.__TAURI__` (`invoke` and `listen`). `ui.js` receives the state and redraws:

- **Usage:** one card per agent with today's tokens, the limit bars and "Resets …". Recent activity sits just below.
- **Activity:** the full list, with the All, Waiting, In progress and Completed filters.
- **Preferences** and the **setup assistant** are native `<dialog>` elements.

The Inter font ships with the app (`assets/inter.woff2`, OFL license in `assets/Inter-OFL.txt`), because the CSP does not allow downloading fonts.

The screenshots in `docs/screenshots` are generated by `scripts/screenshots.cjs`: the interface runs in a headless Chromium with a fake `__TAURI__` and made-up data. No real data appears in them.

### Languages

Pulso offers English, the default, and Brazilian Portuguese (`pt-BR`). The choice is the `language` preference, and changing it redraws the window right away.

- **Window:** `i18n.js` uses the English text as the key and holds only a `pt-BR` table. A missing translation falls back to English. Static texts in `index.html` are marked with `data-i18n`, `data-i18n-title` or `data-i18n-label`.
- **Error messages:** `core` and `src-tauri` write them in English, and the window translates them (`translateError`).
- **Texts the system draws:** the tray menu and tooltip, notification titles and the folder picker title come from `language.rs`.
- **Formats:** dates, times and numbers follow `en-US` or `pt-BR`.
- **Never translated:** session messages, project names and paths.

## Preferences and Pulso's own files

| File | Contents |
| --- | --- |
| `<app config>/settings.json` | Preferences, written with `0600` permissions. On Windows it is in `%APPDATA%\io.pulsodesktop.app\`, on Linux in `~/.config/io.pulsodesktop.app/` and on macOS in `~/Library/Application Support/io.pulsodesktop.app/`. |
| `<app local data>/bridges/` | The copies of the bridge extracted from the executable, used when enabling an integration. |

Keys in `settings.json`:

| Key | Default | Meaning |
| --- | --- | --- |
| `pinned` | `true` | Always on top |
| `notifications` | `true` | System notifications |
| `private` | `false` | Hide projects |
| `discreet` | `false` | Discreet mode |
| `taskbar` | `false` | Taskbar mode |
| `autostart` | `false` | Start at login |
| `language` | `"en"` | Interface language: `en` or `pt-BR` |
| `barX` | – | Horizontal position of the bar |
| `discreetCards` | all | Cards that appear in the carousel |
| `setupDone` | `false` | Whether the setup assistant has been completed |
| `folders` | `[]` | Folders chosen by you |

The full list of what is read and written, and how to delete everything, is in [PRIVACY.md](PRIVACY.md).

## Design decisions

- **Histories are read-only.** Pulso never changes a conversation file. The only writes outside the app's own folder are those of the integrations, which you turn on explicitly and which are undone when you turn them off.
- **No network.** There is no telemetry, update check or API call. The limits come from what the agents themselves already write or pass along locally.
- **Incremental reading.** Histories can be hundreds of MB. Reading only what was appended keeps CPU and disk usage close to zero even with the 2.5 s cycle.
- **`core` separate from the app.** All the logic is testable without a window, without Tauri and without a WebView.
- **`js.rs`.** The first version of Pulso was written in JavaScript. The value conversion rules (what counts as "truthy", how dates are read, length in UTF-16) were ported exactly, so that the numbers would not change in the migration to Rust. The tests in `js.rs` document these rules.
- **Single executable on Windows.** The static CRT and the release profile (`lto`, `opt-level = "s"`, `strip`, `codegen-units = 1`) produce a `Pulso.exe` that runs without installation. WebView2 is already part of Windows 10 and 11.
- **Windowless processes with a timeout.** Every call to `wsl.exe`, `reg.exe` or `powershell.exe` goes through `process::run_hidden`, which hides the console window, drains the outputs on separate threads and kills the process after the timeout.

## Known limitations

- **macOS:** the `.dmg` is not notarized, so the first launch has to be allowed in System Settings. The taskbar strip floats above the Dock, and the full-screen check that hides it exists only on Windows.
- **Gemini limits:** Gemini CLI does not report usage limits, so its card shows only tokens.
- **Claude limits:** they depend on the optional integration. Without it, the card shows only tokens.
- **History formats:** the formats are internal to each agent and can change without notice. When a format changes, open an issue with an **anonymized** excerpt of the file.
