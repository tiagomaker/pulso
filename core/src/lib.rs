//! Pulso core: reads Claude Code, Codex and Gemini CLI logs, quotas, live sessions and WSL homes.
//! Everything here is synchronous so the app can run it on a background thread.

pub mod integrations;
pub mod js;
pub mod monitor;
pub mod process;
pub mod readers;
pub mod scan;
pub mod sources;
pub mod storage;

pub use integrations::{IntegrationStatus, Integrations};
pub use monitor::{LocalMonitor, Snapshot};
pub use sources::{Source, SourceControl, SourceList, Sources};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Claude,
    Codex,
    Gemini,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Claude, Provider::Codex, Provider::Gemini];
    /// The agents Pulso can install its bridge into.
    pub const INTEGRATED: [Provider; 2] = [Provider::Claude, Provider::Codex];

    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Gemini => "gemini",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Provider::Claude => "Claude Code",
            Provider::Codex => "Codex",
            Provider::Gemini => "Gemini",
        }
    }

    pub fn parse(value: &str) -> Option<Provider> {
        match value {
            "claude" => Some(Provider::Claude),
            "codex" => Some(Provider::Codex),
            "gemini" => Some(Provider::Gemini),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The platform name Node uses (`process.platform`), which is what the stored data and UI expect.
pub fn platform() -> &'static str {
    if cfg!(windows) {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
