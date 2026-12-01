# Changelog

All notable changes to Pulso are recorded here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.3.0] - 2026-12-01

### Changed

- Pulso is now in English: interface, notifications, documentation, screenshots and project files. Dates and times follow the `en-US` format (12-hour clock, month/day).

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

[Unreleased]: https://github.com/tiagomaker/pulso/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/tiagomaker/pulso/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/tiagomaker/pulso/releases/tag/v0.2.0
