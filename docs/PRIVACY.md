# Privacy and files

This document lists **everything** Pulso reads and writes on your computer. It also explains how to undo each change. If you find something Pulso does that is not here, that is a bug: open an [issue](https://github.com/tiagomaker/pulso/issues).

## Contents

- [In short](#in-short)
- [What Pulso reads](#what-pulso-reads)
- [What Pulso never reads](#what-pulso-never-reads)
- [What Pulso writes](#what-pulso-writes)
- [Programs Pulso runs](#programs-pulso-runs)
- [What appears on screen and in notifications](#what-appears-on-screen-and-in-notifications)
- [How to remove everything](#how-to-remove-everything)

## In short

- **No internet.** Pulso makes no network connections: it has no telemetry, usage analytics, automatic updates or error reporting. The window runs with a security policy (CSP) that blocks any external address.
- **Histories are read-only.** The agents' conversations are read, never changed.
- **Nothing outside the app folder without your click.** Outside Pulso's own folder, there are writes in only three cases: when you turn on an integration, when you turn on "Start at login" and, on Windows, in the notification registry entry.
- **Everything is reversible.** Each change has a way to turn it off in the interface and a manual step described below.

## What Pulso reads

The folders below are looked for in three places: in your home folder, in the WSL distros that are already running and in the folders you add under Preferences → Your AI tools. The `CLAUDE_CONFIG_DIR`, `CODEX_HOME` and `GEMINI_CLI_HOME` variables change where each folder is.

| Path | What for | How often |
| --- | --- | --- |
| `~/.claude/projects/**/*.jsonl` | Tokens, model name, state and an excerpt of Claude Code sessions | The file list every 8 s; only new content every 2.5 s |
| `~/.claude/sessions/*.json` | To know which Claude sessions are open (`sessionId`, `pid`, `status`) | Every 2.5 s |
| `~/.codex/sessions/**/*.jsonl` | Tokens, model name, limits and state of Codex sessions | Same as Claude |
| `~/.gemini/tmp/*/chats/session-*.json` | Tokens, model name and state of Gemini CLI sessions | Same as Claude |
| `~/.claude/pulso/limits.json` | Claude limits (only with the integration on) | Every 2.5 s |
| `~/.codex/pulso/approvals/*.json` | Codex approval requests (only with the integration on) | Every 2.5 s |
| `/proc/<pid>/stat` (local or `\\wsl.localhost\<distro>\proc\...`) | To confirm that a session's process still exists | Every 2.5 s, only for open sessions |
| `~/.claude/settings.json`, `~/.codex/hooks.json` | To know whether an integration is on | When you open Preferences and when you turn it on or off |

Only files modified in the **last 7 days** are counted, at most 180 per agent.

When you run the **setup assistant** ("Search again"), Pulso also checks **whether** the following items **exist** (without opening them):

- the `claude`, `codex` and `gemini` programs on the `PATH` and in the common install folders;
- the `anthropic.claude-code-*` and `openai.chatgpt-*` extensions in the VS Code, Cursor and Windsurf folders;
- the Claude desktop app;
- files that only each agent creates, such as `history.jsonl`, `config.toml` and `settings.json`.

The full list is in [ARCHITECTURE.md](ARCHITECTURE.md#the-setup-assistant-scan).

## What Pulso never reads

- **Credentials.** For `.credentials.json`, `auth.json` and `oauth_creds.json`, the setup assistant only checks that they **exist**. Their content is never opened.
- **Old histories.** Files older than 7 days are ignored.
- **WSL distros that are not running.** Pulso never starts a distro on its own. The setup assistant's "Start and search" button only appears when there is a stopped distro, and only runs when you click it.
- **Anything on the internet.**

## What Pulso writes

### Always

| Where | What |
| --- | --- |
| **Windows:** `%APPDATA%\io.pulsodesktop.app\settings.json`<br>**Linux:** `~/.config/io.pulsodesktop.app/settings.json`<br>**macOS:** `~/Library/Application Support/io.pulsodesktop.app/settings.json` | Your preferences (permission `0600`). The keys are listed in [ARCHITECTURE.md](ARCHITECTURE.md#preferences-and-pulsos-own-files). The folders you added are stored here. |
| **Windows:** `%LOCALAPPDATA%\io.pulsodesktop.app\bridges\`<br>**Linux:** `~/.local/share/io.pulsodesktop.app/bridges/`<br>**macOS:** `~/Library/Application Support/io.pulsodesktop.app/bridges/` | The copies of the bridge, extracted from the executable so the integrations can install them. |
| **Windows:** `%LOCALAPPDATA%\io.pulsodesktop.app\EBWebView\` | WebView2 cache, created by Windows itself to draw the window. |
| **Windows:** `HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app` | Name and icon Windows uses in notifications. Does not need administrator rights. |

### Only if you turn on "Start at login"

| System | Where |
| --- | --- |
| Windows | `Pulso` value in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, with `"<path to Pulso.exe>" --autostart` |
| Linux | `~/.config/autostart/pulso.desktop` (or `$XDG_CONFIG_HOME/autostart/`) |
| macOS | `~/Library/LaunchAgents/io.pulsodesktop.app.plist` |

Turning the option off deletes the value or the file.

### Only if you enable "Claude Code limits"

The integration is installed in the Claude folder you use the most, for example the Windows one or the Ubuntu one. The interface shows which one it was.

| Where | What |
| --- | --- |
| `~/.claude/pulso/pulso-bridge` (or `.exe`) | The bridge, with permission `0700` |
| `~/.claude/pulso/statusline.json` | A copy of the status line you had before |
| `~/.claude/settings.json` → `statusLine` | Now points to the bridge |
| `~/.claude/pulso/limits.json` | Written by the bridge on each status line update: only the percentages and reset times of `five_hour`, `seven_day` and `spend_limit` |

The bridge receives from Claude Code the same JSON any status line receives. It **keeps only the limits** and passes the input, unchanged, to the status line you already had.

When you **disable** it, the original status line is restored and `limits.json` is deleted.

### Only if you enable "Codex approvals"

| Where | What |
| --- | --- |
| `~/.codex/pulso/pulso-bridge` (or `.exe`) | The bridge, with permission `0700` |
| `~/.codex/hooks.json` → `hooks.PermissionRequest` | One entry with `statusMessage: "Pulso"` |
| `~/.codex/pulso/approvals/<hash>.json` | One file per session waiting for approval |

Each approval file stores:

- the session id and the turn id;
- the time;
- **only the last name** of the project folder (for example, `online-store`, not `/home/ana/work/online-store`);
- up to 700 characters of the request description.

The file name is the SHA-256 of the session id.

When you **disable** it, only the Pulso entry is removed from `hooks.json`. Your other hooks stay there.

### Safeguards when changing configuration files

- The file is read again **right before** it is written. If it changed in the meantime, the write is canceled and you see a message.
- The file's original permission is kept.
- If your Claude status line is not a command, the integration refuses to replace it.

## Programs Pulso runs

All of them run without opening a window and with a time limit. None of them accesses the network.

| Program | When | What for |
| --- | --- | --- |
| `wsl.exe --list --running --quiet` | Windows, every 60 s | To know which distros are running, without starting any |
| `wsl.exe --list --quiet` | Windows, when the setup assistant runs | To know which distros exist |
| `wsl.exe -d <distro> --exec true` | **Only when you click** "Start and search" | To start the chosen distro |
| `wsl.exe -d <distro> --exec chmod 700 <bridge>` | When you enable an integration inside WSL | To make the bridge executable |
| `reg.exe` | Windows, when you turn "Start at login" on or off and when notifications are registered | To write the keys listed above |
| `pulso-bridge` | Called by **Claude Code** or **Codex**, not by Pulso | To save the limits or the approval request |

## What appears on screen and in notifications

- **Window:** the project name (the folder) and an excerpt of the last message of each session, and the name of the model each agent last used. With **Hide projects** on, these texts are erased before they reach the window.
- **System notifications:** only the state ("Session waiting", "Response complete" or "The session hit an error") and the agent's name. **Never** the conversation content or the project name.
- **Tray tooltip:** only the number of sessions waiting.

## How to remove everything

### 1. From the interface (recommended)

1. Open **Preferences**.
2. Under **Integrations**, click **Disable** on each integration that is on. This restores the Claude status line, removes the Codex hook and deletes `limits.json`.
3. Turn off **Start at login**.
4. Click **Quit Pulso**.
5. Delete `Pulso.exe` or the AppImage. If you installed the `.deb`, run `sudo apt remove pulso`.

### 2. Leftover files

After step 1, the bridge folders and the preferences are still there. To delete them:

**Windows (PowerShell):**

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\io.pulsodesktop.app", "$env:LOCALAPPDATA\io.pulsodesktop.app" -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force "$HOME\.claude\pulso", "$HOME\.codex\pulso" -ErrorAction SilentlyContinue
reg delete "HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app" /f
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Pulso /f
```

**Linux (and each WSL distro where you enabled an integration):**

```bash
rm -rf ~/.config/io.pulsodesktop.app ~/.local/share/io.pulsodesktop.app
rm -rf ~/.claude/pulso ~/.codex/pulso
rm -f ~/.config/autostart/pulso.desktop
```

**macOS:**

```bash
rm -rf ~/Library/"Application Support"/io.pulsodesktop.app
rm -rf ~/Library/{Caches,WebKit}/io.pulsodesktop.app
rm -rf ~/.claude/pulso ~/.codex/pulso
rm -f ~/Library/LaunchAgents/io.pulsodesktop.app.plist
```

> [!WARNING]
> **Delete the `pulso` folders only after disabling the integrations.** If you delete `~/.claude/pulso` while the integration is still on, Claude Code will try to run a bridge that does not exist and the status line stays empty. To fix it by hand:
>
> - **Claude Code:** in `~/.claude/settings.json`, remove the `statusLine` key or put your old status line back.
> - **Codex:** in `~/.codex/hooks.json`, remove from `hooks.PermissionRequest` the entry with `"statusMessage": "Pulso"`.

If you used `CLAUDE_CONFIG_DIR` or `CODEX_HOME`, replace `~/.claude` and `~/.codex` with the paths in those variables.
