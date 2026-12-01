//! The setup assistant's search: which agents have logs Pulso can read, which are installed but
//! not used yet, and which WSL distros are stopped. Nothing here boots WSL or changes a file.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::sources::{has_logs, home_dir, is_dir, logs_folder, Source};
use crate::{platform, Provider};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Logs exist: Pulso can already show this agent.
    Found,
    /// The agent is on this computer but has not written a session yet.
    Installed,
    Missing,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentScan {
    pub id: &'static str,
    pub name: &'static str,
    pub status: Status,
    /// Where logs were found ("Windows", "Ubuntu", a picked folder's name).
    pub places: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Scan {
    pub agents: Vec<AgentScan>,
    /// WSL distros that exist but are not running.
    pub stopped: Vec<String>,
    /// Whether WSL is searched on this computer.
    pub wsl: bool,
}

/// Builds the result from the sources Pulso reads and an `installed` probe for agents without logs.
pub fn scan(
    sources: &[Source],
    installed: &dyn Fn(Provider) -> bool,
    stopped: Vec<String>,
    wsl: bool,
) -> Scan {
    let agents = Provider::ALL
        .iter()
        .map(|provider| {
            let mut places: Vec<String> = Vec::new();
            for source in sources.iter().filter(|source| has_logs(source, *provider)) {
                if !places.contains(&source.label) {
                    places.push(source.label.clone());
                }
            }
            let status = if !places.is_empty() {
                Status::Found
            } else if installed(*provider) {
                Status::Installed
            } else {
                Status::Missing
            };
            AgentScan {
                id: provider.id(),
                name: provider.name(),
                status,
                places,
            }
        })
        .collect();
    Scan {
        agents,
        stopped,
        wsl,
    }
}

/// Folders where command line tools usually land, even when a desktop app starts without them in `PATH`.
fn program_folders() -> Vec<PathBuf> {
    let home = home_dir();
    let mut folders: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect())
        .unwrap_or_default();
    folders.push(home.join(".local").join("bin"));
    folders.push(home.join(".claude").join("local"));
    folders.push(home.join(".bun").join("bin"));
    folders.push(home.join(".npm-global").join("bin"));
    if cfg!(windows) {
        if let Some(roaming) = std::env::var_os("APPDATA") {
            folders.push(PathBuf::from(roaming).join("npm"));
        }
    } else {
        folders.push(PathBuf::from("/usr/local/bin"));
        folders.push(PathBuf::from("/opt/homebrew/bin"));
    }
    folders
}

/// Whether a program called `name` is in one of `folders`.
pub fn on_path(name: &str, folders: &[PathBuf]) -> bool {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "ps1", "bat"]
            .iter()
            .map(|extension| format!("{name}.{extension}"))
            .collect()
    } else {
        vec![name.to_string()]
    };
    folders
        .iter()
        .any(|folder| names.iter().any(|file| folder.join(file).is_file()))
}

/// Editor extensions that run the agent and write the same logs as the command line.
fn extension_prefix(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::Claude => Some("anthropic.claude-code-"),
        Provider::Codex => Some("openai.chatgpt-"),
        Provider::Gemini => None,
    }
}

/// Whether any of the editors' extension folders under `home` holds the agent's extension.
pub fn has_extension(provider: Provider, home: &Path) -> bool {
    let Some(prefix) = extension_prefix(provider) else {
        return false;
    };
    [
        ".vscode",
        ".vscode-insiders",
        ".cursor",
        ".windsurf",
        ".vscode-server",
    ]
    .iter()
    .any(|editor| {
        std::fs::read_dir(home.join(editor).join("extensions"))
            .map(|entries| {
                entries.flatten().any(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .to_lowercase()
                        .starts_with(prefix)
                })
            })
            .unwrap_or(false)
    })
}

/// The Claude desktop app, which runs Claude Code in its Code tab.
fn claude_app() -> bool {
    let mut folders: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            folders.push(PathBuf::from(local).join("AnthropicClaude"));
        }
        if let Some(roaming) = std::env::var_os("APPDATA") {
            folders.push(PathBuf::from(roaming).join("Claude"));
        }
    } else if cfg!(target_os = "macos") {
        folders.push(PathBuf::from("/Applications/Claude.app"));
        folders.push(
            home_dir()
                .join("Library")
                .join("Application Support")
                .join("Claude"),
        );
    } else {
        folders.push(home_dir().join(".config").join("Claude"));
    }
    folders.iter().any(|folder| folder.is_dir())
}

/// Whether the agent seems to be on this computer: its program, its home folder, an editor extension
/// or, for Claude, the desktop app.
pub fn installed(provider: Provider, home: &Path) -> bool {
    on_path(provider.id(), &program_folders())
        || home.is_dir()
        || has_extension(provider, &home_dir())
        || (provider == Provider::Claude && claude_app())
}

/// Files that only an agent's own home has, to tell it apart from any folder that happens to hold `projects`.
fn markers(provider: Provider) -> &'static [&'static str] {
    match provider {
        Provider::Claude => &[
            "history.jsonl",
            "settings.json",
            ".credentials.json",
            "statsig",
        ],
        Provider::Codex => &["config.toml", "auth.json", "history.jsonl", "version.json"],
        Provider::Gemini => &[
            "settings.json",
            "oauth_creds.json",
            "google_accounts.json",
            "installation_id",
        ],
    }
}

fn hidden_name(provider: Provider) -> String {
    format!(".{}", provider.id())
}

/// Whether `folder` is itself the home of `provider` (`~/.claude`, a copy of it, `CODEX_HOME`).
fn is_provider_home(folder: &Path, provider: Provider) -> bool {
    if !is_dir(&folder.join(logs_folder(provider))) {
        return false;
    }
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.contains(provider.id())
        || markers(provider)
            .iter()
            .any(|marker| folder.join(marker).exists())
}

/// A source for a folder the person picked: an agent's home (`.claude`, `.codex`, `.gemini`) or a user
/// folder that holds them. The error is a sentence for the person.
pub fn custom_source(folder: &Path) -> Result<Source, String> {
    if !folder.is_dir() {
        return Err("That folder does not exist or cannot be opened.".into());
    }
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let homes = Provider::ALL.map(|provider| {
        if is_provider_home(&folder, provider) {
            folder.clone()
        } else {
            folder.join(hidden_name(provider))
        }
    });
    let mut source = Source {
        id: format!("custom:{}", folder.display()),
        label: String::new(),
        platform: platform().into(),
        claude: homes[0].clone(),
        codex: homes[1].clone(),
        gemini: homes[2].clone(),
        ..Source::default()
    };
    if !Provider::ALL
        .iter()
        .any(|provider| has_logs(&source, *provider))
    {
        return Err("No Claude Code, Codex or Gemini sessions were found in that folder. Choose the .claude, .codex or .gemini folder, or the user folder that contains one of them.".into());
    }
    let own = Provider::ALL
        .iter()
        .any(|provider| homes[provider.index()] == folder);
    let named = if own {
        folder.parent().unwrap_or(&folder)
    } else {
        &folder
    };
    source.label = named
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| folder.display().to_string());
    let text = folder.to_string_lossy();
    if text.starts_with(r"\\wsl") {
        source.platform = "linux".into();
    }
    Ok(source)
}

/// Whether two sources read the same logs, so a picked folder is not counted twice.
pub fn same_logs(first: &Source, second: &Source) -> bool {
    let canonical =
        |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Provider::ALL.iter().any(|provider| {
        has_logs(first, *provider)
            && has_logs(second, *provider)
            && canonical(first.home(*provider)) == canonical(second.home(*provider))
    })
}
