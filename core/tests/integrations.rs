mod common;

use std::fs;

use common::*;
use pulso_core::integrations::hook_command;
use pulso_core::storage::write_json;
use pulso_core::Integrations;
use serde_json::json;

fn fixture() -> (Folder, Integrations, std::path::PathBuf, std::path::PathBuf) {
    let folder = Folder::new("pulso-integrations-");
    let source = folder.join("bridge");
    fs::write(&source, "bridge fixture").unwrap();
    let (claude, codex) = (folder.join("claude"), folder.join("codex"));
    let integrations = Integrations::local(&claude, &codex, source);
    (folder, integrations, claude, codex)
}

#[test]
fn claude_activation_preserves_status_configuration_and_restores_command() {
    let (_folder, integrations, claude, _) = fixture();
    let file = claude.join("settings.json");
    let original = json!({ "theme": "dark", "statusLine": { "type": "command", "command": "custom-line", "padding": 4 }, "hooks": { "Stop": [] } });
    write_json(&file, &original, 0o600).unwrap();
    assert!(integrations.configure("claude", true).unwrap().claude);
    let mut configured = read(&file);
    assert_eq!(configured["hooks"]["Stop"].as_array().unwrap().len(), 0);
    assert_eq!(configured["statusLine"]["padding"], 4);
    assert_ne!(configured["statusLine"]["command"], "custom-line");
    integrations.configure("claude", true).unwrap();
    configured["theme"] = json!("light");
    write_json(&file, &configured, 0o600).unwrap();
    assert!(!integrations.configure("claude", false).unwrap().claude);
    let mut expected = original.clone();
    expected["theme"] = json!("light");
    assert_eq!(read(&file), expected);
}

#[test]
fn codex_integration_leaves_existing_hooks_intact() {
    let (_folder, integrations, _, codex) = fixture();
    let file = codex.join("hooks.json");
    let original = json!({ "hooks": { "PermissionRequest": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "log" }] }], "Stop": [] } });
    write_json(&file, &original, 0o600).unwrap();
    assert!(integrations.configure("codex", true).unwrap().codex);
    assert_eq!(
        read(&file)["hooks"]["PermissionRequest"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    integrations.configure("codex", true).unwrap();
    assert_eq!(
        read(&file)["hooks"]["PermissionRequest"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert!(!integrations.configure("codex", false).unwrap().codex);
    assert_eq!(read(&file), original);
}

#[test]
fn hook_commands_match_the_javascript_version() {
    assert_eq!(
        hook_command(
            "/home/o'neil/.claude/pulso/pulso-bridge",
            "claude-status",
            "linux"
        ),
        r"'/home/o'\''neil/.claude/pulso/pulso-bridge' claude-status"
    );
    let windows = hook_command(
        r"C:\Users\o'neil\.codex\pulso\pulso-bridge.exe",
        "codex-approval",
        "win32",
    );
    let expected = concat!(
        "powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand ",
        "CgAkAGkAbgBmAG8AIAA9ACAATgBlAHcALQBPAGIAagBlAGMAdAAgAFMAeQBzAHQAZQBtAC4ARABpAGEAZwBuAG8AcwB0AGkAYwBzAC4AUAByAG8AYwBlAHMAcwBTAHQAYQByAHQASQBuAGYAbwAKACQAaQBuAGYAbwAuAEYAaQBsAGUATgBhAG0AZQAgAD0AIAAnAEMAOgBcAFUAcwBlAHIAcwBcAG8AJwAnAG4AZQBpAGwAXAAuAGMAbwBkAGUAeABcAHAAdQBsAHMAbwBcAHAAdQBsAHMAbwAtAGIAcgBpAGQAZwBlAC4AZQB4AGUAJwAKACQAaQBuAGYAbwAuAEEAcgBnAHUAbQBlAG4AdABzACAAPQAgACcAYwBvAGQAZQB4AC0AYQBwAHAAcgBvAHYAYQBsACcACgAkAGkAbgBmAG8ALgBVAHMAZQBTAGgAZQBsAGwARQB4AGUAYwB1AHQAZQAgAD0AIAAkAGYAYQBsAHMAZQAKACQAaQBuAGYAbwAuAEMAcgBlAGEAdABlAE4AbwBXAGkAbgBkAG8AdwAgAD0AIAAkAHQAcgB1AGUACgAkAGkAbgBmAG8ALgBSAGUAZABpAHIAZQBjAHQAUwB0AGEAbgBkAGEAcgBkAEkAbgBwAHUAdAAgAD0AIAAkAHQAcgB1AGUACgAkAGMAaABpAGwAZAAgAD0AIABbAFMAeQBzAHQAZQBtAC4ARABpAGEAZwBuAG8AcwB0AGkAYwBzAC4AUAByAG8AYwBlAHMAcwBdADoAOgBTAHQAYQByAHQAKAAkAGkAbgBmAG8AKQAKAHQAcgB5ACAAewAgAFsAQwBvAG4AcwBvAGwAZQBdADoAOgBPAHAAZQBuAFMAdABhAG4AZABhAHIAZABJAG4AcAB1AHQAKAApAC4AQwBvAHAAeQBUAG8AKAAkAGMAaABpAGwAZAAuAFMAdABhAG4AZABhAHIAZABJAG4AcAB1AHQALgBCAGEAcwBlAFMAdAByAGUAYQBtACkAIAB9AAoAZgBpAG4AYQBsAGwAeQAgAHsAIAAkAGMAaABpAGwAZAAuAFMAdABhAG4AZABhAHIAZABJAG4AcAB1AHQALgBDAGwAbwBzAGUAKAApACAAfQAKACQAYwBoAGkAbABkAC4AVwBhAGkAdABGAG8AcgBFAHgAaQB0ACgAKQAKAA=="
    );
    assert_eq!(windows, expected);
}
