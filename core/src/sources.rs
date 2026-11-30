//! Where logs live: this computer's homes plus, on Windows, the homes inside running WSL distros.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::storage::{entries, stat};
use crate::{platform, Provider};

const DISCOVERY_INTERVAL: i64 = 60_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Inside {
    pub claude: String,
    pub codex: String,
    #[serde(default)]
    pub gemini: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub label: String,
    pub platform: String,
    pub claude: PathBuf,
    pub codex: PathBuf,
    #[serde(default)]
    pub gemini: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proc: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<Inside>,
}

impl Source {
    pub fn home(&self, provider: Provider) -> &Path {
        match provider {
            Provider::Claude => &self.claude,
            Provider::Codex => &self.codex,
            Provider::Gemini => &self.gemini,
        }
    }

    /// The home as seen from inside the distro (`/home/u/.codex`), for WSL sources.
    pub fn inside_for(&self, provider: Provider) -> Option<&str> {
        self.inside.as_ref().map(|inside| match provider {
            Provider::Claude => inside.claude.as_str(),
            Provider::Codex => inside.codex.as_str(),
            Provider::Gemini => inside.gemini.as_str(),
        })
    }
}

fn env_home(variable: &str, folder: &str) -> PathBuf {
    let path = match std::env::var_os(variable).filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => home_dir().join(folder),
    };
    std::path::absolute(&path).unwrap_or(path)
}

pub fn home_dir() -> PathBuf {
    let variable = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `CLAUDE_CONFIG_DIR || ~/.claude`, `CODEX_HOME || ~/.codex` and `GEMINI_CLI_HOME/.gemini || ~/.gemini`.
pub fn provider_homes() -> (PathBuf, PathBuf, PathBuf) {
    let gemini = match std::env::var_os("GEMINI_CLI_HOME").filter(|value| !value.is_empty()) {
        Some(value) => PathBuf::from(value).join(".gemini"),
        None => home_dir().join(".gemini"),
    };
    let gemini = std::path::absolute(&gemini).unwrap_or(gemini);
    (
        env_home("CLAUDE_CONFIG_DIR", ".claude"),
        env_home("CODEX_HOME", ".codex"),
        gemini,
    )
}

pub fn local_label() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else {
        "Este computador"
    }
}

pub fn local_source() -> Source {
    let (claude, codex, gemini) = provider_homes();
    Source {
        id: "local".into(),
        label: local_label().into(),
        platform: platform().into(),
        claude,
        codex,
        gemini,
        ..Source::default()
    }
}

/// `wsl.exe` writes UTF-16LE when its output is redirected, but older builds and some locales print UTF-8.
pub fn parse_distros(output: &[u8]) -> Vec<String> {
    let text = if output.contains(&0) {
        let units: Vec<u16> = output
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], *pair.get(1).unwrap_or(&0)]))
            .collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(output).into_owned()
    };
    let text = text.replace(['\u{feff}', '\0'], "");
    let mut names: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let name = crate::js::js_trim(line).to_string();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
        .into_iter()
        .filter(|name| {
            !name.is_empty()
                && !name.contains(['\\', '/'])
                && !name.to_lowercase().starts_with("docker-desktop")
        })
        .collect()
}

/// Only running distros are listed, so opening Pulso never boots a stopped WSL machine.
pub fn running_distros() -> Vec<String> {
    match crate::process::run_hidden(
        "wsl.exe",
        &["--list", "--running", "--quiet"],
        Duration::from_secs(5),
    ) {
        Some(output) if output.status.success() => parse_distros(&output.stdout),
        _ => Vec::new(),
    }
}

pub fn wsl_roots(distro: &str) -> Vec<PathBuf> {
    vec![
        PathBuf::from(format!(r"\\wsl.localhost\{distro}")),
        PathBuf::from(format!(r"\\wsl$\{distro}")),
    ]
}

/// Every distro, running or not. Listing does not boot any of them.
pub fn all_distros() -> Vec<String> {
    match crate::process::run_hidden("wsl.exe", &["--list", "--quiet"], Duration::from_secs(5)) {
        Some(output) if output.status.success() => parse_distros(&output.stdout),
        _ => Vec::new(),
    }
}

/// Boots a stopped distro by running `true` inside it. Only called when the person asks for it.
pub fn wake_distro(distro: &str) -> bool {
    if distro.is_empty() || distro.starts_with('-') || distro.contains(['\\', '/']) {
        return false;
    }
    crate::process::run_hidden(
        "wsl.exe",
        &["-d", distro, "--exec", "true"],
        Duration::from_secs(90),
    )
    .is_some_and(|output| output.status.success())
}

/// The folder inside a provider home that holds its session logs.
pub fn logs_folder(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => "projects",
        Provider::Codex => "sessions",
        Provider::Gemini => "tmp",
    }
}

/// Whether this source has session logs for `provider`.
pub fn has_logs(source: &Source, provider: Provider) -> bool {
    is_dir(&source.home(provider).join(logs_folder(provider)))
}

pub(crate) fn is_dir(path: &Path) -> bool {
    stat(path).is_some_and(|info| info.is_dir)
}

/// Every home inside a distro that has Claude, Codex or Gemini logs.
pub fn distro_sources(distro: &str, roots: &dyn Fn(&str) -> Vec<PathBuf>) -> Vec<Source> {
    let Some(root) = roots(distro)
        .into_iter()
        .find(|candidate| stat(&candidate.join("home")).is_some())
    else {
        return Vec::new();
    };
    let mut homes: Vec<(PathBuf, String, String)> = entries(&root.join("home"))
        .into_iter()
        .filter(|entry| entry.is_dir)
        .map(|entry| {
            (
                root.join("home").join(&entry.name),
                format!("/home/{}", entry.name),
                entry.name,
            )
        })
        .collect();
    homes.push((root.join("root"), "/root".into(), "root".into()));

    let mut found: Vec<Source> = Vec::new();
    for (folder, inside, user) in homes {
        let claude = folder.join(".claude");
        let codex = folder.join(".codex");
        let gemini = folder.join(".gemini");
        let source = Source {
            id: format!("wsl:{distro}:{inside}"),
            label: distro.into(),
            platform: "linux".into(),
            claude,
            codex,
            gemini,
            user: Some(user),
            distro: Some(distro.into()),
            proc: Some(root.join("proc")),
            inside: Some(Inside {
                claude: format!("{inside}/.claude"),
                codex: format!("{inside}/.codex"),
                gemini: format!("{inside}/.gemini"),
            }),
        };
        if Provider::ALL
            .iter()
            .any(|provider| has_logs(&source, *provider))
        {
            found.push(source);
        }
    }
    if found.len() > 1 {
        for source in &mut found {
            source.label = format!("{distro} · {}", source.user.as_deref().unwrap_or_default());
        }
    }
    found
}

pub trait SourceList: Send {
    fn list(&mut self, now: i64) -> Vec<Source>;
}

/// A fixed list, for a single set of homes.
pub struct Fixed(pub Vec<Source>);

impl SourceList for Fixed {
    fn list(&mut self, _now: i64) -> Vec<Source> {
        self.0.clone()
    }
}

pub type DistroList = Arc<dyn Fn() -> Vec<String> + Send + Sync>;
pub type RootList = Arc<dyn Fn(&str) -> Vec<PathBuf> + Send + Sync>;

pub struct SourceOptions {
    pub platform: String,
    pub local: Source,
    pub wsl: bool,
    pub distros: DistroList,
    pub roots: RootList,
}

impl Default for SourceOptions {
    fn default() -> Self {
        SourceOptions {
            platform: platform().into(),
            local: local_source(),
            wsl: std::env::var("PULSO_WSL").map_or(true, |value| value != "0"),
            distros: Arc::new(running_distros),
            roots: Arc::new(|distro: &str| wsl_roots(distro)),
        }
    }
}

#[derive(Default)]
struct Discovery {
    found: Vec<Source>,
    at: Option<i64>,
    pending: bool,
}

/// The local source plus WSL homes, rediscovered at most once a minute in the background.
pub struct Sources {
    local: Source,
    wsl: bool,
    distros: DistroList,
    roots: RootList,
    state: Arc<Mutex<Discovery>>,
    extra: Arc<Mutex<Vec<Source>>>,
}

/// A handle the app keeps to add folders the person picked and to look for WSL homes again on request.
#[derive(Clone)]
pub struct SourceControl {
    local: Source,
    wsl: bool,
    distros: DistroList,
    roots: RootList,
    state: Arc<Mutex<Discovery>>,
    extra: Arc<Mutex<Vec<Source>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl SourceControl {
    /// Whether WSL distros are searched at all (Windows with `PULSO_WSL` not set to `0`).
    pub fn wsl(&self) -> bool {
        self.wsl
    }

    /// Replaces the folders the person added by hand.
    pub fn set_extra(&self, sources: Vec<Source>) {
        *locked(&self.extra) = sources;
    }

    /// Looks for WSL homes right now, instead of waiting for the next minute.
    pub fn rescan(&self, now: i64) {
        if !self.wsl {
            return;
        }
        loop {
            let mut state = locked(&self.state);
            if !state.pending {
                state.pending = true;
                break;
            }
            drop(state);
            std::thread::sleep(Duration::from_millis(20));
        }
        let found = Sources::discover(&self.distros, &self.roots);
        let mut state = locked(&self.state);
        state.found = found;
        state.at = Some(now);
        state.pending = false;
    }

    /// Every source known right now, without starting a discovery.
    pub fn current(&self) -> Vec<Source> {
        let mut list = vec![self.local.clone()];
        if self.wsl {
            list.extend(locked(&self.state).found.iter().cloned());
        }
        list.extend(locked(&self.extra).iter().cloned());
        list
    }
}

impl Sources {
    pub fn control(&self) -> SourceControl {
        SourceControl {
            local: self.local.clone(),
            wsl: self.wsl,
            distros: self.distros.clone(),
            roots: self.roots.clone(),
            state: self.state.clone(),
            extra: self.extra.clone(),
        }
    }

    pub fn new(options: SourceOptions) -> Sources {
        Sources {
            local: options.local,
            wsl: options.platform == "win32" && options.wsl,
            distros: options.distros,
            roots: options.roots,
            state: Arc::new(Mutex::new(Discovery::default())),
            extra: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn discover(distros: &DistroList, roots: &RootList) -> Vec<Source> {
        let names = distros();
        let roots = roots.clone();
        let threads: Vec<_> = names
            .into_iter()
            .map(|name| {
                let roots = roots.clone();
                std::thread::spawn(move || distro_sources(&name, &*roots))
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().unwrap_or_default())
            .collect()
    }
}

impl Default for Sources {
    fn default() -> Self {
        Sources::new(SourceOptions::default())
    }
}

impl SourceList for Sources {
    /// Every source that can be read right now. The local source is always first.
    fn list(&mut self, now: i64) -> Vec<Source> {
        if !self.wsl {
            let mut list = vec![self.local.clone()];
            list.extend(locked(&self.extra).iter().cloned());
            return list;
        }
        let (first, start) = {
            let mut state = locked(&self.state);
            let due = state.at.is_none_or(|at| now - at >= DISCOVERY_INTERVAL);
            let start = due && !state.pending;
            if start {
                state.pending = true;
            }
            (state.at.is_none(), start)
        };
        if start {
            let (distros, roots, state) =
                (self.distros.clone(), self.roots.clone(), self.state.clone());
            let work = move || {
                let found = Sources::discover(&distros, &roots);
                let mut state = locked(&state);
                state.found = found;
                state.at = Some(now);
                state.pending = false;
            };
            if first {
                work();
            } else {
                std::thread::spawn(work);
            }
        } else if first {
            // Another caller started the first discovery: wait for it.
            while locked(&self.state).pending {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let mut list = vec![self.local.clone()];
        list.extend(locked(&self.state).found.iter().cloned());
        list.extend(locked(&self.extra).iter().cloned());
        list
    }
}
