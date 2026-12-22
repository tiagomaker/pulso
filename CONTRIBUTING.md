# Contributing

Thanks for your interest in Pulso. This guide explains how to report problems, suggest ideas and send code. It also describes what happens to your contribution after you send it.

## Contents

- [Before you start](#before-you-start)
- [Report a problem](#report-a-problem)
- [Suggest an idea](#suggest-an-idea)
- [Send a pull request](#send-a-pull-request)
- [Project rules](#project-rules)
- [Code style](#code-style)
- [How review works](#how-review-works)
- [Versions](#versions)

## Before you start

- Read the [Code of Conduct](CODE_OF_CONDUCT.md). It applies to issues, pull requests and discussions.
- **Vulnerabilities do not go in a public issue.** Follow [SECURITY.md](SECURITY.md).
- To understand the code, start with [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). To build it, see [docs/BUILD.md](docs/BUILD.md).

## Report a problem

1. Search the [issues](https://github.com/tiagomaker/pulso/issues?q=is%3Aissue) to see whether someone has already reported the same problem. If so, leave a 👍 or add new information.
2. Open an issue with the **Report a problem** template and fill in:
   - the Pulso version (on Windows: right-click `Pulso.exe` → Properties → Details; on Linux: the AppImage name or `apt show pulso`; on macOS: **Pulso → About Pulso**);
   - the system (Windows 10/11, macOS or your Linux distribution) and, if it applies, the WSL distro;
   - which agents you use and where they are installed;
   - the steps to reproduce, what you expected and what happened.

> [!CAUTION]
> **Do not paste excerpts from your logs** (`.jsonl`, `settings.json`, `hooks.json`) without reviewing them first. They may contain code, paths, project names or credentials. If the problem depends on the format of a log, write a minimal example with made-up data.

## Suggest an idea

Use the **Suggest an improvement** template. First say **which problem** you want to solve, and only then the solution. This helps find the best way to solve it.

Large changes, such as a new agent, a new window mode or a new integration, must be **discussed in an issue first**, before they become code. That way nobody wastes time on a pull request that cannot be accepted.

## Send a pull request

1. **Fork** the repository and create a branch from `main`:

   ```bash
   git switch -c fix-codex-quota
   ```

2. **Set up the environment** following [docs/BUILD.md](docs/BUILD.md). The first step is always to build the bridge:

   ```bash
   npm run bridge -- linux-x64 win32-x64   # on a Mac: npm run bridge
   ```

3. **Make the change.** Keep the pull request small and focused on a single subject.
4. **Add or adjust tests.** Every log-reading fix needs a test in `core/tests/` that failed before the fix.
5. **Run the checks** (the same ones CI runs):

   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   (cd bridge && go vet ./...)
   ```

6. **Update the documentation** your change affects:
   - `README.md` for something the user sees;
   - `docs/ARCHITECTURE.md` for something internal;
   - `docs/PRIVACY.md` for any new file read or written;
   - the `[Unreleased]` section of `CHANGELOG.md`.

   If the interface changed, generate the screenshots again (`node scripts/screenshots.cjs`).
7. **Open the pull request** against `main` and fill in the template.

### Commit messages

Write short sentences, in the imperative, in English, explaining **what** changes. The **why** goes in the body, when it is not obvious:

```text
Fix the Codex 7-day window after a reset

Codex now writes resets_in_seconds instead of resets_at.
```

## Project rules

These rules define what Pulso is. A pull request that breaks one of them is not accepted, even if the code is good:

1. **No network.** Pulso makes no network connections: no telemetry, automatic updates, external fonts or scripts. The window's CSP blocks external connections, and it must not be loosened.
2. **Logs are read-only.** Pulso never changes the agents' histories. It only writes outside its own folder when the user turns on an option, and each write must be documented in [docs/PRIVACY.md](docs/PRIVACY.md) and be reversible.
3. **No content in notifications.** They show only the state and the agent's name.
4. **Respect "Hide projects".** Any new text that comes from a log must disappear when this option is on.
5. **Do not get in the user's way.** No window may steal focus, and the taskbar strip keeps disappearing in full screen.
6. **System tools only when needed.** Pulso only runs `wsl.exe`, `reg.exe` and the like when necessary, always with a hidden window and a time limit. A WSL distro is only started when the user clicks.
7. **Portable.** Pulso remains a single file, with no mandatory installer and no runtime dependencies beyond the system.
8. **Tests without touching real data.** Tests use temporary folders, and screenshots use made-up data.

## Code style

| Part | Convention |
| --- | --- |
| Rust | `cargo fmt` and `cargo clippy -D warnings` with no warnings. Identifiers and comments in English. No `unwrap()` on a production path that reads a user's file. Malformed logs must be ignored, never crash the app. |
| Interface (`src/ui/`) | Plain HTML, CSS and JavaScript, with no framework, bundler or dependencies. User-visible text in American English, with its Portuguese translation in `src/ui/i18n.js` (or `src-tauri/src/language.rs` for the tray, notifications and folder picker). Icons as local files (the CSP forbids `data:` in `img-src`). |
| Go (`bridge/`) | Clean `gofmt` and `go vet`. Standard library only. The bridge must finish quickly and may **never** stop the agent from moving on, not even when it fails. |
| Scripts | Node with no required dependencies. Bash with `set -euo pipefail`. |

Comments explain **why**, not what the code already says.

## How review works

- The `main` branch is protected: **nothing gets in without the maintainer's approval**, and history cannot be rewritten or deleted.
- CI must pass. On pull requests from first-time contributors, CI only runs after the maintainer approves the run. This is normal and is there to protect the repository.
- If a new commit is pushed after approval, the approval is dismissed and the pull request must be reviewed again.
- Approved pull requests are merged with *squash merge*: one commit per pull request on `main`.
- Response time varies, because the project is maintained by volunteers. If a week goes by with no answer, comment on the pull request.

By submitting a contribution, you agree that it will be distributed under the project's [MIT license](LICENSE).

## Versions

Pulso follows [Semantic Versioning](https://semver.org/). The version appears in three places, which must be updated together:

- `Cargo.toml`, in `workspace.package.version`;
- `src-tauri/tauri.conf.json`;
- `package.json`.

Published versions are in [Releases](https://github.com/tiagomaker/pulso/releases), with the executables, the SHA-256 checksums and the provenance attestations.

### How a version is published

Only the maintainer does this step:

1. Update the version in the three files above and move the `[Unreleased]` entries to a new section in `CHANGELOG.md`.
2. Merge these changes into `main`.
3. Create and push the tag: `git tag v0.2.1 && git push origin v0.2.1`.
4. The [Release](.github/workflows/release.yml) workflow checks that the tag, the three versions and `CHANGELOG.md` match. Then it builds `Pulso.exe` on Windows, the AppImage and `.deb` on Linux and the `.dmg` on macOS, opens the Windows and macOS apps to see that they start, generates `SHA256SUMS.txt` and the attestations, and creates the release as a **draft**.
5. The maintainer reviews the draft and clicks **Publish release**.
