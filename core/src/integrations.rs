//! Installs the Pulso bridge as Claude Code's status line and as a Codex approval hook.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::js::{get, truthy};
use crate::sources::{local_label, Source};
use crate::storage::{read_json, stat, temp_name, try_json, write_json, StorageError};
use crate::{platform, Provider};

fn settings_file(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => "settings.json",
        Provider::Codex => "hooks.json",
        Provider::Gemini => "settings.json",
    }
}

fn event(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => "claude-status",
        Provider::Codex => "codex-approval",
        Provider::Gemini => "gemini",
    }
}

pub fn bridge_file(platform: &str) -> &'static str {
    if platform == "win32" {
        "pulso-bridge.exe"
    } else {
        "pulso-bridge"
    }
}

/// The command the agent runs. On Windows a hidden PowerShell starts the bridge without a console window.
pub fn hook_command(file: &str, verb: &str, platform: &str) -> String {
    if platform != "win32" {
        return format!("'{}' {verb}", file.replace('\'', "'\\''"));
    }
    let script = format!(
        "
$info = New-Object System.Diagnostics.ProcessStartInfo
$info.FileName = '{}'
$info.Arguments = '{verb}'
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardInput = $true
$child = [System.Diagnostics.Process]::Start($info)
try {{ [Console]::OpenStandardInput().CopyTo($child.StandardInput.BaseStream) }}
finally {{ $child.StandardInput.Close() }}
$child.WaitForExit()
",
        file.replace('\'', "''")
    );
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    format!(
        "powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand {}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}

/// Windows paths from `canonicalize` carry a `\\?\` prefix that the agents would not recognise.
fn plain_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path
}

fn config_location(file: &Path) -> Result<PathBuf, String> {
    match fs::canonicalize(file) {
        Ok(real) => Ok(plain_path(real)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if fs::symlink_metadata(file).is_ok_and(|info| info.file_type().is_symlink()) {
                Err("O atalho para a configuração aponta para um arquivo ausente.".into())
            } else {
                Ok(file.to_path_buf())
            }
        }
        Err(error) => Err(error.to_string()),
    }
}

fn current_configuration(file: &Path) -> Result<Value, String> {
    match read_json(file) {
        Ok(value) if value.is_object() => Ok(value),
        Err(StorageError::NotFound) => Ok(Value::Object(Map::new())),
        _ => Err(
            "O Pulso não conseguiu ler a configuração. Confira o arquivo JSON do agente.".into(),
        ),
    }
}

fn codex_groups(config: &Value) -> Vec<Value> {
    get(get(config, "hooks"), "PermissionRequest")
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn group_has(group: &Value, command: &str) -> bool {
    get(group, "hooks").as_array().is_some_and(|hooks| {
        hooks
            .iter()
            .any(|hook| get(hook, "command").as_str() == Some(command))
    })
}

fn has_command(config: &Value, provider: Provider, command: &str) -> bool {
    if !truthy(config) {
        return false;
    }
    match provider {
        Provider::Claude => get(get(config, "statusLine"), "command").as_str() == Some(command),
        Provider::Codex => codex_groups(config)
            .iter()
            .any(|group| group_has(group, command)),
        Provider::Gemini => false,
    }
}

#[cfg(unix)]
fn make_private(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn make_private(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

fn create_folder(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(folder)
}

fn install_bridge(source: &Path, target: &Path) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        create_folder(parent)?;
    }
    let temporary = temp_name(target);
    let result = (|| {
        fs::copy(source, &temporary)?;
        make_private(&temporary, 0o700)?;
        fs::rename(&temporary, target)
    })();
    let _ = fs::remove_file(&temporary);
    result
}

pub type Chmod = Box<dyn Fn(&str, &str) -> Result<(), String> + Send + Sync>;
pub type Target = Box<dyn Fn(Provider) -> Source + Send + Sync>;

/// Windows cannot set Unix permissions through `\\wsl.localhost`, so the distro marks the bridge executable itself.
pub fn wsl_chmod(distro: &str, file: &str) -> Result<(), String> {
    match crate::process::run_hidden(
        "wsl.exe",
        &["-d", distro, "--exec", "chmod", "700", file],
        Duration::from_secs(15),
    ) {
        Some(output) if output.status.success() => Ok(()),
        _ => Err(format!(
            "O Pulso não conseguiu preparar o conector no WSL ({distro})."
        )),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Targets {
    pub claude: String,
    pub codex: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct IntegrationStatus {
    pub supported: bool,
    pub targets: Targets,
    pub claude: bool,
    pub codex: bool,
}

struct Locations {
    source: Source,
    folder: PathBuf,
    bridge: PathBuf,
    settings: PathBuf,
    executable: Option<PathBuf>,
    command: String,
    /// The bridge path inside a WSL distro, which the distro must mark executable.
    inside_run: Option<String>,
}

pub struct Integrations {
    target: Target,
    executables: HashMap<String, PathBuf>,
    chmod: Chmod,
}

impl Integrations {
    /// `target` picks the source for each agent; `executables` maps a platform (`win32`, `linux`) to its bridge.
    pub fn new(target: Target, executables: HashMap<String, PathBuf>) -> Integrations {
        Integrations {
            target,
            executables,
            chmod: Box::new(wsl_chmod),
        }
    }

    /// A single set of homes on this computer, with the bridge built for this system.
    pub fn local(
        claude: impl Into<PathBuf>,
        codex: impl Into<PathBuf>,
        executable: impl Into<PathBuf>,
    ) -> Integrations {
        let source = Source {
            id: "local".into(),
            label: local_label().into(),
            platform: platform().into(),
            claude: claude.into(),
            codex: codex.into(),
            ..Source::default()
        };
        let executables = HashMap::from([(platform().to_string(), executable.into())]);
        Integrations::new(Box::new(move |_| source.clone()), executables)
    }

    pub fn with_chmod(mut self, chmod: Chmod) -> Integrations {
        self.chmod = chmod;
        self
    }

    fn locations(&self, provider: Provider) -> Locations {
        let source = (self.target)(provider);
        let home = source.home(provider).to_path_buf();
        let inside = source.inside_for(provider).map(str::to_string);
        let platform = if inside.is_some() {
            "linux"
        } else {
            platform()
        };
        let folder = home.join("pulso");
        let bridge = folder.join(bridge_file(platform));
        let inside_run = inside.map(|inside| format!("{inside}/pulso/{}", bridge_file(platform)));
        let run = inside_run
            .clone()
            .unwrap_or_else(|| bridge.to_string_lossy().into_owned());
        Locations {
            folder,
            settings: home.join(settings_file(provider)),
            executable: self.executables.get(platform).cloned(),
            command: hook_command(&run, event(provider), platform),
            bridge,
            inside_run,
            source,
        }
    }

    pub fn status(&self) -> IntegrationStatus {
        let mut result = IntegrationStatus::default();
        for provider in Provider::INTEGRATED {
            let at = self.locations(provider);
            result.supported |= at
                .executable
                .as_deref()
                .is_some_and(|file| stat(file).is_some());
            let enabled = has_command(&try_json(&at.settings), provider, &at.command)
                && stat(&at.bridge).is_some();
            match provider {
                Provider::Claude => {
                    result.targets.claude = at.source.label;
                    result.claude = enabled;
                }
                Provider::Codex => {
                    result.targets.codex = at.source.label;
                    result.codex = enabled;
                }
                Provider::Gemini => {}
            }
        }
        result
    }

    pub fn configure(&self, provider: &str, enabled: bool) -> Result<IntegrationStatus, String> {
        let provider = Provider::parse(provider)
            .filter(|provider| Provider::INTEGRATED.contains(provider))
            .ok_or("Agente desconhecido.")?;
        let at = self.locations(provider);
        let settings = config_location(&at.settings)?;
        let original = current_configuration(&settings)?;
        let mut current = original.clone();
        let installed = has_command(&original, provider, &at.command);
        if enabled {
            let executable = at
                .executable
                .as_deref()
                .filter(|file| stat(file).is_some())
                .ok_or("O conector precisa ser compilado para este sistema.")?;
            install_bridge(executable, &at.bridge).map_err(|error| error.to_string())?;
            if let Some(run) = &at.inside_run {
                (self.chmod)(at.source.distro.as_deref().unwrap_or_default(), run)?;
            }
        }
        if enabled == installed {
            return Ok(self.status());
        }

        let object = current.as_object_mut().expect("configuration is an object");
        match provider {
            Provider::Claude => {
                let backup = at.folder.join("statusline.json");
                if enabled {
                    let previous = original.get("statusLine").cloned().unwrap_or(Value::Null);
                    if truthy(&previous)
                        && (get(&previous, "type").as_str() != Some("command")
                            || !get(&previous, "command").is_string())
                    {
                        return Err("A linha de status atual usa um formato que o Pulso não consegue preservar.".into());
                    }
                    write_json(&backup, &json!({ "previousStatusLine": previous }), 0o600)
                        .map_err(|error| error.to_string())?;
                    let mut line = previous.as_object().cloned().unwrap_or_default();
                    line.insert("type".into(), "command".into());
                    line.insert("command".into(), at.command.clone().into());
                    object.insert("statusLine".into(), Value::Object(line));
                } else {
                    let saved = try_json(&backup);
                    let Some(previous) = saved
                        .as_object()
                        .and_then(|saved| saved.get("previousStatusLine"))
                    else {
                        return Err(
                            "A configuração anterior da linha de status está ausente.".into()
                        );
                    };
                    if truthy(previous) {
                        let command = get(previous, "command").clone();
                        match object.get_mut("statusLine").and_then(Value::as_object_mut) {
                            Some(line) => {
                                line.insert("command".into(), command);
                            }
                            None => {
                                object.insert("statusLine".into(), previous.clone());
                            }
                        }
                    } else {
                        object.shift_remove("statusLine");
                    }
                }
            }
            Provider::Codex => {
                let hooks = get(&original, "hooks");
                if truthy(hooks) && !hooks.is_object() {
                    return Err("A configuração de hooks do Codex tem um formato inválido.".into());
                }
                let groups = codex_groups(&original);
                if !object.get("hooks").is_some_and(Value::is_object) {
                    object.insert("hooks".into(), Value::Object(Map::new()));
                }
                let hooks = object
                    .get_mut("hooks")
                    .and_then(Value::as_object_mut)
                    .expect("hooks is an object");
                if enabled {
                    if hooks
                        .get("PermissionRequest")
                        .is_some_and(|value| !value.is_null() && !value.is_array())
                    {
                        return Err("O Codex tem uma configuração de aprovações inválida.".into());
                    }
                    let mut list = groups;
                    list.push(json!({ "hooks": [{
                        "type": "command", "command": at.command, "timeout": 3, "statusMessage": "Pulso",
                    }] }));
                    hooks.insert("PermissionRequest".into(), Value::Array(list));
                } else {
                    let keep: Vec<Value> = groups
                        .into_iter()
                        .filter_map(|group| {
                            if !group_has(&group, &at.command) {
                                return Some(group);
                            }
                            let mut group = group;
                            let list = group
                                .get_mut("hooks")
                                .and_then(Value::as_array_mut)
                                .expect("hooks is a list");
                            list.retain(|hook| {
                                get(hook, "command").as_str() != Some(at.command.as_str())
                            });
                            (!list.is_empty()).then_some(group)
                        })
                        .filter(truthy)
                        .collect();
                    if keep.is_empty() {
                        hooks.shift_remove("PermissionRequest");
                    } else {
                        hooks.insert("PermissionRequest".into(), Value::Array(keep));
                    }
                    if hooks.is_empty() {
                        object.shift_remove("hooks");
                    }
                }
            }
            Provider::Gemini => return Err("Este agente não tem integração.".into()),
        }

        let again = current_configuration(&settings)?;
        if serde_json::to_string(&again).ok() != serde_json::to_string(&original).ok() {
            return Err(
                "A configuração mudou durante a alteração. Atualize o painel e tente de novo."
                    .into(),
            );
        }
        let mode = stat(&settings).map_or(0o600, |info| info.mode & 0o777);
        write_json(&settings, &current, mode).map_err(|error| error.to_string())?;
        if provider == Provider::Claude && !enabled {
            let _ = fs::remove_file(at.folder.join("limits.json"));
        }
        Ok(self.status())
    }
}
