# Changelog

All notable changes to Pulso are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.1] - 2026-12-22

### Fixed

- **Claude Code compaction:** when the conversation was compacted in the middle of a turn, the session's time went back to "now" and its last message disappeared. The turn now keeps both. Compacting a finished session, or running a shell command with `!`, no longer leaves it marked as working with no answer on the way.

### Security

- Updated `serde_json` to 1.0.157. Before it, a crafted line in a session file could overflow the stack and close Pulso ([RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html)).

## [0.5.0] - 2026-12-21

### Added

- **Pulso for macOS**: a universal `.dmg` for Apple silicon and Intel, on macOS 11 or later. It has the menu bar icon, start at login, the integrations with Claude Code and Codex, and a floating strip above the Dock in place of taskbar mode. The app is not notarized by Apple yet, so the first launch has to be allowed in **System Settings → Privacy & Security**.

### Fixed

- **Discreet mode:** the card now changes every 6 seconds even while an agent is working. Each update of the numbers used to restart the count, so the carousel stayed on the same card until the agents went quiet.
- The footer no longer says **Monitoring Windows + …** on Linux when a folder was added by hand. It now names the places the sessions were actually read from, such as **Monitoring This computer + backup**. On Windows with sessions only inside WSL, that makes it **Monitoring Ubuntu** where it used to say **Monitoring Windows + Ubuntu**.
- A limit that renews every 24 hours is now labelled **1 day** instead of **1 days**.
- **Setup assistant:** the lists are no longer redrawn every few seconds, which took the keyboard focus away from the **Remove** and **Start and search** buttons.

## [0.4.1] - 2026-12-03

### Added

- The **model** each agent is using now shows under its name on the cards, in the full window and in discreet mode. In taskbar mode it was already in the details panel, and now it is also in the tooltip. With **Hide projects** on, the cards say **Hidden**.

## [0.4.0] - 2026-12-03

This is the first published release since 0.2.0, so it also brings everything in [0.3.0](#030---2026-12-01): Pulso in English with a **Português (Brasil)** option under **Preferences → Language**, and the details panel in taskbar mode.

### Added

- **Amazon Ergo:** when a Codex session runs on Amazon Ergo through Amazon Bedrock, an **Ergo** card shows that day's tokens and the model. Those tokens are no longer added to the Codex card, and Codex keeps naming the OpenAI model it last used. In taskbar mode, the Codex details panel shows **Ergo today**. No AWS credentials or network access are needed: Pulso reads the model from the Codex logs.

## [0.3.0] - 2026-12-01

### Added

- **Language** setting in **Preferences**: **English** or **Português (Brasil)**. It applies right away to the window, the tray, notifications, the folder picker and the date and number formats. Session messages and project names are never translated.
- **Taskbar mode:** clicking an agent opens a panel with the model in use, how long until each limit renews and today's tokens. With **Hide projects** on, the model is hidden.

### Changed

- Pulso is now in English: interface, notifications, documentation, screenshots and project files. English is the default language, so if you used 0.2.0 in Portuguese, choose **Português (Brasil)** in **Preferences → Language**. In English, dates and times follow the `en-US` format (12-hour clock, month/day).

## [0.2.0] - 2026-11-30

First public release.

### Added

- **Monitor** for Claude Code, Codex and Gemini CLI tokens, quotas and sessions, read straight from the logs the agents write to disk.
- **Quotas** for the 5-hour and 7-day windows of Claude Code and Codex, with the reset time.
- Session **activity**: working, waiting for approval or a reply, completed and with errors.
- **System notifications** when a session needs attention, finishes or hits an error. They show only the state and the agent's name.
- **WSL on Windows:** adds up the sessions of running distros, without ever starting a distro on its own.
- **Discreet mode:** a compact window with a carousel of the usage cards. You choose which ones appear.
- **Taskbar mode:** a thin strip over the taskbar that does not steal focus and disappears when an app is in full screen.
- **Setup assistant:** looks for the installed AI tools (CLI, editor extensions, desktop app and WSL) and explains the result in plain language.
- **Optional integrations:**
  - Claude Code limits through the status line, keeping the status line you already had;
  - Codex approvals through a hook.
- **Start at login** on Windows and Linux.
- **Hide projects**, which hides folder names and message excerpts.
- **Portable** packages: `Pulso.exe` (Windows 10/11), AppImage and `.deb` (Linux x64).

[Unreleased]: https://github.com/tiagomaker/pulso/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/tiagomaker/pulso/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/tiagomaker/pulso/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/tiagomaker/pulso/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/tiagomaker/pulso/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/tiagomaker/pulso/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/tiagomaker/pulso/releases/tag/v0.2.0
