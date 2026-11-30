mod common;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::*;
use pulso_core::integrations::Integrations;
use pulso_core::sources::{distro_sources, parse_distros, Inside, SourceOptions};
use pulso_core::{LocalMonitor, Provider, Source, SourceList, Sources};
use serde_json::json;

fn codex_session(home: &Path, id: &str, count: i64, at: i64) {
    let records = [
        json!({ "timestamp": iso(at - 1000), "type": "session_meta", "payload": { "id": id, "cwd": "/home/u/projeto" } }),
        total(at, count),
    ];
    write_at(
        &home.join(format!("sessions/2026/11/30/rollout-{id}.jsonl")),
        lines(&records),
        at,
    );
}

fn stat_line(pid: u32, started: &str) -> String {
    let fields: Vec<String> = (1..=18).map(|n| n.to_string()).collect();
    format!("{pid} (claude) S {} {started} 0 0\n", fields.join(" "))
}

fn source(id: &str, label: &str) -> Source {
    Source {
        id: id.into(),
        label: label.into(),
        ..Source::default()
    }
}

#[test]
fn wsl_output_is_decoded_and_docker_distros_skipped() {
    let utf16: Vec<u8> = "\u{feff}Ubuntu\r\ndocker-desktop\r\nDebian\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(parse_distros(&utf16), vec!["Ubuntu", "Debian"]);
    assert_eq!(
        parse_distros(b"Ubuntu-24.04\nUbuntu-24.04\n\n"),
        vec!["Ubuntu-24.04"]
    );
    assert!(parse_distros(&[]).is_empty());
}

#[test]
fn distro_discovery_finds_every_home_with_logs() {
    let folder = Folder::new("pulso-sources-");
    let root = folder.0.clone();
    fs::create_dir_all(root.join("home/ana/.claude/projects")).unwrap();
    fs::create_dir_all(root.join("home/bia/.codex/sessions")).unwrap();
    fs::create_dir_all(root.join("home/caio/Documentos")).unwrap();
    let roots = {
        let root = root.clone();
        move |_: &str| vec![root.join("missing"), root.clone()]
    };
    let found = distro_sources("Ubuntu", &roots);
    let summary: Vec<_> = found
        .iter()
        .map(|s| {
            (
                s.id.as_str(),
                s.label.as_str(),
                s.inside.as_ref().unwrap().codex.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("wsl:Ubuntu:/home/ana", "Ubuntu · ana", "/home/ana/.codex"),
            ("wsl:Ubuntu:/home/bia", "Ubuntu · bia", "/home/bia/.codex")
        ]
    );
    assert_eq!(found[0].proc.as_deref(), Some(root.join("proc").as_path()));

    let root2 = root.clone();
    let mut sources = Sources::new(SourceOptions {
        platform: "win32".into(),
        local: source("local", "Windows"),
        wsl: true,
        distros: Arc::new(|| vec!["Ubuntu".to_string()]),
        roots: Arc::new(move |_| vec![root2.clone()]),
    });
    let ids: Vec<_> = sources.list(now()).into_iter().map(|s| s.id).collect();
    assert_eq!(
        ids,
        vec!["local", "wsl:Ubuntu:/home/ana", "wsl:Ubuntu:/home/bia"]
    );

    let mut linux = Sources::new(SourceOptions {
        platform: "linux".into(),
        local: source("local", "Este computador"),
        wsl: true,
        distros: Arc::new(|| panic!("not called")),
        roots: Arc::new(|_| Vec::new()),
    });
    assert_eq!(linux.list(now()), vec![source("local", "Este computador")]);
}

struct Fake {
    running: Arc<AtomicBool>,
    local: Source,
    wsl: Source,
}

impl SourceList for Fake {
    fn list(&mut self, _now: i64) -> Vec<Source> {
        if self.running.load(Ordering::SeqCst) {
            vec![self.local.clone(), self.wsl.clone()]
        } else {
            vec![self.local.clone()]
        }
    }
}

fn wsl_source(directory: &Path) -> Source {
    Source {
        id: "wsl:Ubuntu:/home/u".into(),
        label: "Ubuntu".into(),
        platform: "linux".into(),
        distro: Some("Ubuntu".into()),
        proc: Some(directory.join("wsl/proc")),
        claude: directory.join("wsl/home/u/.claude"),
        codex: directory.join("wsl/home/u/.codex"),
        inside: Some(Inside {
            claude: "/home/u/.claude".into(),
            codex: "/home/u/.codex".into(),
            ..Inside::default()
        }),
        ..Source::default()
    }
}

#[test]
fn monitor_merges_windows_and_wsl_and_keeps_stopped_distro() {
    let folder = Folder::new("pulso-sources-");
    let directory = folder.0.clone();
    let now = now();
    let local = Source {
        id: "local".into(),
        label: "Windows".into(),
        platform: "win32".into(),
        claude: directory.join("win/.claude"),
        codex: directory.join("win/.codex"),
        ..Source::default()
    };
    let wsl = wsl_source(&directory);
    codex_session(&local.codex, "windows-id", 40, now - 60_000);
    codex_session(&wsl.codex, "wsl-id", 300, now - 5_000);

    let single = |s: &Source| {
        LocalMonitor::new(&s.claude, &s.codex)
            .collect(now, false)
            .provider(Provider::Codex)
            .tokens
    };
    let expected = single(&local) + single(&wsl);
    assert!(expected > 0.0);

    let proc = wsl.proc.clone().unwrap();
    write_at(&proc.join("4242/stat"), stat_line(4242, "777"), now);
    write_at(&proc.join("5151/stat"), stat_line(5151, "999"), now);
    write_at(&wsl.claude.join("sessions/4242.json"),
        json!({ "pid": 4242, "procStart": "777", "sessionId": "alive", "status": "busy", "statusUpdatedAt": now - 1000 }).to_string(), now);
    write_at(&wsl.claude.join("sessions/5151.json"),
        json!({ "pid": 5151, "procStart": "123", "sessionId": "reused", "status": "waiting", "statusUpdatedAt": now - 1000 }).to_string(), now);
    write_at(&wsl.claude.join("pulso/limits.json"),
        json!({ "at": now, "rateLimits": { "five_hour": { "used_percentage": 61, "resets_at": (now + 3_600_000) as f64 / 1000.0 } } }).to_string(), now);

    let running = Arc::new(AtomicBool::new(true));
    let mut monitor = LocalMonitor::with_sources(Box::new(Fake {
        running: running.clone(),
        local: local.clone(),
        wsl: wsl.clone(),
    }));
    let snapshot = monitor.collect(now, false);
    assert_eq!(snapshot.provider(Provider::Codex).tokens, expected);
    assert_eq!(
        snapshot.provider(Provider::Claude).windows[0].quota.percent,
        61.0
    );
    let claude_rows: Vec<_> = snapshot
        .rows
        .iter()
        .filter(|r| r.provider == "claude")
        .map(|r| {
            let session = if r.session_id.is_empty() {
                r.id.split(':').nth(1).unwrap_or("").to_string()
            } else {
                r.session_id.clone()
            };
            (r.kind, session)
        })
        .collect();
    assert_eq!(claude_rows, vec![("working", "alive".to_string())]);
    let labels: Vec<_> = snapshot.sources.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, vec!["Windows", "Ubuntu"]);
    assert_eq!(monitor.target(Provider::Codex).unwrap().id, wsl.id);
    assert_eq!(
        monitor.target(Provider::Claude).unwrap().id,
        "local",
        "without transcripts anywhere the connector stays local"
    );

    running.store(false, Ordering::SeqCst);
    fs::remove_dir_all(proc.join("4242")).unwrap();
    codex_session(&wsl.codex, "wsl-id", 900, now - 5_000);
    let snapshot = monitor.collect(now + 10_000, true);
    assert_eq!(
        snapshot.provider(Provider::Codex).tokens,
        expected,
        "a stopped distro keeps its last numbers and is not read"
    );
    assert_eq!(
        snapshot
            .rows
            .iter()
            .filter(|r| r.provider == "claude")
            .count(),
        0
    );
    let labels: Vec<_> = snapshot.sources.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, vec!["Windows"]);
    assert_eq!(monitor.target(Provider::Codex).unwrap().id, "local");
}

#[test]
fn wsl_integrations_install_linux_bridge_and_call_it_by_linux_path() {
    let folder = Folder::new("pulso-sources-");
    let directory = folder.0.clone();
    let bridges: HashMap<String, PathBuf> = HashMap::from([
        ("win32".into(), directory.join("bridge.exe")),
        ("linux".into(), directory.join("bridge-linux")),
    ]);
    write_at(&bridges["win32"], "windows bridge", now());
    write_at(&bridges["linux"], "linux bridge", now());
    let wsl = Source {
        claude: directory.join("home/u/.claude"),
        codex: directory.join("home/u/.codex"),
        proc: None,
        ..wsl_source(&directory)
    };
    let marked: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let spy = marked.clone();
    let target = wsl.clone();
    let integrations = Integrations::new(Box::new(move |_| target.clone()), bridges).with_chmod(
        Box::new(move |distro, file| {
            spy.lock()
                .unwrap()
                .push((distro.to_string(), file.to_string()));
            Ok(())
        }),
    );

    let status = integrations.configure("codex", true).unwrap();
    assert!(status.codex);
    assert!(status.supported);
    assert_eq!(
        (
            status.targets.claude.as_str(),
            status.targets.codex.as_str()
        ),
        ("Ubuntu", "Ubuntu")
    );
    assert_eq!(
        fs::read_to_string(wsl.codex.join("pulso/pulso-bridge")).unwrap(),
        "linux bridge"
    );
    assert_eq!(
        *marked.lock().unwrap(),
        vec![(
            "Ubuntu".to_string(),
            "/home/u/.codex/pulso/pulso-bridge".to_string()
        )]
    );
    let hooks = read(&wsl.codex.join("hooks.json"));
    assert_eq!(
        hooks["hooks"]["PermissionRequest"][0]["hooks"][0]["command"],
        "'/home/u/.codex/pulso/pulso-bridge' codex-approval"
    );
    assert!(!integrations.configure("codex", false).unwrap().codex);
}
