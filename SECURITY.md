# Security policy

## Supported versions

Only the latest version receives security fixes.

| Version | Supported |
| --- | --- |
| 0.4.x | ✅ |
| < 0.4 | ❌ |

## How to report a vulnerability

> [!IMPORTANT]
> **Do not open a public issue** to report a security flaw. A public issue exposes the problem before a fix exists.

Use GitHub's private reporting:

1. Open the repository's [**Security**](https://github.com/tiagomaker/pulso/security) tab.
2. Click [**Report a vulnerability**](https://github.com/tiagomaker/pulso/security/advisories/new).
3. Describe the problem. Include:
   - the Pulso version and the system (Windows, macOS, Linux or WSL);
   - the steps to reproduce;
   - the impact: what someone could do by exploiting the flaw;
   - a suggested fix, if you have one.

Only you and the maintainer can see the report.

## What to expect

| Stage | Time frame |
| --- | --- |
| Acknowledgment of receipt | within 7 days |
| Initial assessment (whether it is a vulnerability and how severe) | within 14 days |
| Fix and new version | depends on severity; severe ones take priority over everything else |

The project is maintained by volunteers, so these time frames are a goal, not a guarantee. You will get progress updates in the report itself.

When the fix ships, the problem is published as a *security advisory* on GitHub and in [CHANGELOG.md](CHANGELOG.md). The reporter gets credit, if they want it.

We ask that you not disclose the flaw publicly before the fix is published.

## Scope

Sensitive areas we are especially interested in:

- **The bridge (`pulso-bridge`).** Claude Code and Codex run it with the data they send. Flaws in reading that input, or in writing `limits.json` and the approval files, are in scope.
- **The integrations.** Pulso changes `~/.claude/settings.json` and `~/.codex/hooks.json`. Any case where it writes something other than what is documented, loses the user's configuration or leaves a bridge with overly broad permissions is in scope.
- **The window.** Any way to make the interface load external content, run a script injected from a log or get around the CSP.
- **Data leaks.** Conversation content or project names showing up in notifications or with **Hide projects** on. Or any network connection made by Pulso.
- **System commands.** Running `wsl.exe`, `reg.exe` or another program with arguments controlled by third parties.

Out of scope:

- Flaws in Claude Code, Codex, Gemini CLI, WebView2 or WebKitGTK. Report them directly to those responsible.
- Attacks that already require full access to the user's account. Anyone who can change `~/.claude` or `~/.codex` already controls their own agents.
- SmartScreen or antivirus warnings because the executable is not digitally signed.

## How Pulso reduces risk

[docs/PRIVACY.md](docs/PRIVACY.md) lists everything the app reads, writes and runs. In short:

- Pulso makes no network connections, and the window's CSP is `default-src 'none'`, allowing only the local resources it needs.
- The agents' histories are opened read-only.
- Configuration files are read again right before each write, and the original permission is kept.
- System programs run with fixed arguments, without going through a shell.
- Published executables are built by [GitHub Actions](.github/workflows/release.yml) from the code in this repository, never on someone's machine.

## How to verify an executable

Each release includes a `SHA256SUMS.txt` and a **provenance attestation** signed by GitHub. The attestation ties each file to the commit and to the workflow run that produced it.

**SHA-256 checksum**, to know whether the file arrived intact:

```bash
# Linux, in the folder with the downloaded files
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows: compare the result with the Pulso.exe line in SHA256SUMS.txt
Get-FileHash .\Pulso.exe -Algorithm SHA256
```

**Provenance**, to know whether the file really came from this repository (needs the [GitHub CLI](https://cli.github.com)):

```bash
gh attestation verify Pulso.exe -R tiagomaker/pulso
```

If verification fails, do not open the file. Report the case through the private channel described above.
