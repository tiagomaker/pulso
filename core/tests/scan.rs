mod common;

use std::fs;
use std::sync::Arc;

use common::*;
use pulso_core::scan::{custom_source, has_extension, on_path, same_logs, scan, Status};
use pulso_core::sources::{SourceOptions, Sources};
use pulso_core::{Provider, Source, SourceList};

fn home_source(folder: &Folder) -> Source {
    Source {
        id: "local".into(),
        label: "Este computador".into(),
        platform: "linux".into(),
        claude: folder.join(".claude"),
        codex: folder.join(".codex"),
        gemini: folder.join(".gemini"),
        ..Source::default()
    }
}

#[test]
fn scan_reports_found_installed_and_missing() {
    let folder = Folder::new("pulso-scan-");
    fs::create_dir_all(folder.join(".claude/projects")).unwrap();
    fs::create_dir_all(folder.join(".codex")).unwrap();
    let source = home_source(&folder);

    let installed = |provider: Provider| provider == Provider::Codex;
    let result = scan(&[source], &installed, vec!["Debian".into()], true);

    let status: Vec<(&str, Status)> = result
        .agents
        .iter()
        .map(|agent| (agent.id, agent.status.clone()))
        .collect();
    assert_eq!(
        status,
        vec![
            ("claude", Status::Found),
            ("codex", Status::Installed),
            ("gemini", Status::Missing)
        ]
    );
    assert_eq!(result.agents[0].places, vec!["Este computador".to_string()]);
    assert_eq!(result.stopped, vec!["Debian".to_string()]);
    assert!(result.wsl);
}

#[test]
fn scan_lists_every_place_once() {
    let first = Folder::new("pulso-scan-a-");
    let second = Folder::new("pulso-scan-b-");
    fs::create_dir_all(first.join(".gemini/tmp")).unwrap();
    fs::create_dir_all(second.join(".gemini/tmp")).unwrap();
    let mut other = home_source(&second);
    other.id = "wsl:Ubuntu:/home/u".into();
    other.label = "Ubuntu".into();

    let result = scan(
        &[home_source(&first), other.clone(), other],
        &|_| false,
        Vec::new(),
        false,
    );
    assert_eq!(
        result.agents[2].places,
        vec!["Este computador".to_string(), "Ubuntu".to_string()]
    );
}

#[test]
fn picked_user_folder_reads_the_homes_inside() {
    let folder = Folder::new("pulso-pick-");
    let user = folder.join("ana");
    fs::create_dir_all(user.join(".codex/sessions")).unwrap();

    let source = custom_source(&user).unwrap();
    assert_eq!(source.codex, user.join(".codex"));
    assert_eq!(source.claude, user.join(".claude"));
    assert_eq!(source.label, "ana");
    assert!(source.id.starts_with("custom:"));
}

#[test]
fn picked_agent_home_is_used_directly_and_named_after_its_parent() {
    let folder = Folder::new("pulso-pick-");
    let home = folder.join("backup/.claude");
    fs::create_dir_all(home.join("projects")).unwrap();

    let source = custom_source(&home).unwrap();
    assert_eq!(source.claude, home);
    assert_eq!(source.label, "backup");
}

#[test]
fn picked_copy_with_another_name_needs_a_marker_file() {
    let folder = Folder::new("pulso-pick-");
    let copy = folder.join("copia-antiga");
    fs::create_dir_all(copy.join("sessions")).unwrap();
    assert!(
        custom_source(&copy).is_err(),
        "a random folder with `sessions` is not a Codex home"
    );

    fs::write(copy.join("config.toml"), "").unwrap();
    let source = custom_source(&copy).unwrap();
    assert_eq!(source.codex, copy);
    assert_eq!(
        source.label,
        folder.0.file_name().unwrap().to_string_lossy()
    );
}

#[test]
fn picked_folder_without_logs_is_refused() {
    let folder = Folder::new("pulso-pick-");
    fs::create_dir_all(folder.join("Documentos")).unwrap();
    let error = custom_source(&folder.join("Documentos")).unwrap_err();
    assert!(error.contains(".claude"));
    assert!(custom_source(&folder.join("nao-existe")).is_err());
}

#[test]
fn same_logs_spots_a_folder_already_followed() {
    let folder = Folder::new("pulso-same-");
    fs::create_dir_all(folder.join(".claude/projects")).unwrap();
    let local = home_source(&folder);
    let picked = custom_source(&folder.join(".claude")).unwrap();
    assert!(same_logs(&local, &picked));

    let other = Folder::new("pulso-other-");
    fs::create_dir_all(other.join(".claude/projects")).unwrap();
    assert!(!same_logs(&home_source(&other), &picked));
}

#[test]
fn finds_programs_and_editor_extensions() {
    let folder = Folder::new("pulso-bin-");
    let name = if cfg!(windows) { "codex.cmd" } else { "codex" };
    fs::write(folder.join(name), "").unwrap();
    assert!(on_path("codex", std::slice::from_ref(&folder.0)));
    assert!(!on_path("gemini", std::slice::from_ref(&folder.0)));

    fs::create_dir_all(folder.join(".vscode/extensions/anthropic.claude-code-2.1.0")).unwrap();
    assert!(has_extension(Provider::Claude, &folder.0));
    assert!(!has_extension(Provider::Codex, &folder.0));
}

#[test]
fn picked_folders_are_listed_after_the_local_source() {
    let folder = Folder::new("pulso-extra-");
    fs::create_dir_all(folder.join(".claude/projects")).unwrap();
    let mut sources = Sources::new(SourceOptions {
        platform: "linux".into(),
        local: home_source(&folder),
        wsl: false,
        distros: Arc::new(Vec::new),
        roots: Arc::new(|_: &str| Vec::new()),
    });
    let control = sources.control();
    assert!(!control.wsl());

    let picked = Folder::new("pulso-extra-picked-");
    fs::create_dir_all(picked.join(".codex/sessions")).unwrap();
    control.set_extra(vec![custom_source(&picked.0).unwrap()]);

    let ids: Vec<String> = sources
        .list(now())
        .into_iter()
        .map(|source| source.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], "local");
    assert!(ids[1].starts_with("custom:"));
    assert_eq!(control.current().len(), 2);

    control.set_extra(Vec::new());
    assert_eq!(sources.list(now()).len(), 1);
}

#[test]
fn rescan_finds_a_distro_that_just_woke_up() {
    let folder = Folder::new("pulso-wake-");
    fs::create_dir_all(folder.join("Ubuntu/home/u/.claude/projects")).unwrap();
    let awake = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = awake.clone();
    let root = folder.0.clone();
    let mut sources = Sources::new(SourceOptions {
        platform: "win32".into(),
        local: home_source(&folder),
        wsl: true,
        distros: Arc::new(move || {
            if flag.load(std::sync::atomic::Ordering::SeqCst) {
                vec!["Ubuntu".to_string()]
            } else {
                Vec::new()
            }
        }),
        roots: Arc::new(move |distro: &str| vec![root.join(distro)]),
    });
    let control = sources.control();
    assert_eq!(sources.list(now()).len(), 1);

    awake.store(true, std::sync::atomic::Ordering::SeqCst);
    control.rescan(now());
    let labels: Vec<String> = sources
        .list(now())
        .into_iter()
        .map(|source| source.label)
        .collect();
    assert_eq!(
        labels,
        vec!["Este computador".to_string(), "Ubuntu".to_string()]
    );
}
