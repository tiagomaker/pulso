//! Pulso: a tray popover with Claude Code, Codex and Gemini tokens, quotas and sessions.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod language;

use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pulso_core::integrations::bridge_file;
use pulso_core::readers::Activity;
use pulso_core::scan::{custom_source, same_logs};
use pulso_core::storage::{try_json, write_json};
use pulso_core::{
    now_ms, sources, IntegrationStatus, Integrations, LocalMonitor, Provider, Snapshot, Source,
    SourceControl, Sources,
};
use serde_json::{json, Map, Value};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::PageLoadEvent;
use tauri::window::Color;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition,
    PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;

const PREFERENCES: [(&str, bool); 5] = [
    ("pinned", true),
    ("notifications", true),
    ("private", false),
    ("discreet", false),
    ("taskbar", false),
];
/// Where the taskbar strip sits: logical pixels from the left edge of its screen.
const BAR_X: &str = "barX";
/// The provider cards the discreet carousel rotates through.
const CARDS: &str = "discreetCards";
/// Whether the setup assistant already ran; it opens by itself until then.
const SETUP: &str = "setupDone";
/// Folders the person added in the assistant, as paths.
const FOLDERS: &str = "folders";
/// Launched by the system at login: start in the tray instead of opening the window.
const AUTOSTART_ARG: &str = "--autostart";
/// Width and height of the discreet carousel.
const COMPACT: (f64, f64) = (300.0, 308.0);
/// The taskbar strip: fixed parts plus one item per agent, in logical pixels.
const BAR_EDGE: f64 = 62.0;
const BAR_ITEM: f64 = 136.0;
/// Height of the strip when the taskbar hides itself or sits on a side.
const BAR_FLOAT: f64 = 40.0;
const INTERVAL: Duration = Duration::from_millis(2_500);
const ICON: &[u8] = include_bytes!("../../src/ui/assets/pulso.png");
const TRAY: &[u8] = include_bytes!("../../src/ui/assets/tray.png");
const TRAY_WAIT: &[u8] = include_bytes!("../../src/ui/assets/tray-wait.png");

// The hooks run the bridge from the agent's own folder, so the app carries the builds it can install.
#[cfg(not(target_os = "macos"))]
const LINUX_BRIDGE: &[u8] = include_bytes!("../../.build/linux-x64/pulso-bridge");
#[cfg(windows)]
const WINDOWS_BRIDGE: &[u8] = include_bytes!("../../.build/win32-x64/pulso-bridge.exe");
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const MACOS_BRIDGE: &[u8] = include_bytes!("../../.build/darwin-arm64/pulso-bridge");
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const MACOS_BRIDGE: &[u8] = include_bytes!("../../.build/darwin-x64/pulso-bridge");

struct Shared {
    snapshot: Option<Snapshot>,
    preferences: Map<String, Value>,
    integration_status: IntegrationStatus,
    problem: bool,
    notified: HashSet<String>,
    tray_waiting: Option<usize>,
}

struct Pulso {
    monitor: Mutex<LocalMonitor>,
    /// Adds picked folders to the monitor and looks for WSL homes on request.
    sources: SourceControl,
    targets: Arc<Mutex<[Option<Source>; 3]>>,
    integrations: Integrations,
    shared: Mutex<Shared>,
    /// Held while the logs are read, so only one reading runs at a time.
    reading: Mutex<()>,
    /// Serializes changes to settings and agent files.
    config: Mutex<()>,
    settings: PathBuf,
    /// Tray entries that mirror a preference, by key.
    check_items: Mutex<HashMap<&'static str, CheckMenuItem<Wry>>>,
    /// The "open" and "quit" tray entries, relabeled when the language changes.
    tray_actions: Mutex<Option<[MenuItem<Wry>; 2]>>,
    has_tray: Mutex<bool>,
    /// Bumped by every show, so a pending hide after minimizing can tell it is stale.
    shown: AtomicU64,
    /// Set while the taskbar strip is hidden because a fullscreen app runs.
    bar_suppressed: AtomicBool,
    /// Height of the details panel open next to the taskbar strip, in logical pixels; 0 when closed.
    popup: AtomicU32,
}

/// A poisoned lock only means a reading panicked; the data it guards is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn preference(shared: &Shared, key: &str) -> bool {
    shared
        .preferences
        .get(key)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Empties `keys` in every entry of a list, so text taken from the logs never reaches the window.
fn blank(snapshot: &mut Value, list: &str, keys: &[&str]) {
    let Some(entries) = snapshot.get_mut(list).and_then(Value::as_array_mut) else {
        return;
    };
    for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
        for key in keys {
            entry.insert((*key).into(), Value::String(String::new()));
        }
    }
}

fn state_value(shared: &Shared) -> Value {
    let mut snapshot = serde_json::to_value(&shared.snapshot).unwrap_or(Value::Null);
    if preference(shared, "private") {
        blank(&mut snapshot, "rows", &["message", "name", "project"]);
        blank(&mut snapshot, "providers", &["model"]);
    }
    json!({
        "snapshot": snapshot,
        "preferences": shared.preferences,
        "integrationStatus": shared.integration_status,
        "problem": shared.problem,
    })
}

fn current_state(app: &AppHandle) -> Value {
    state_value(&lock(&app.state::<Pulso>().shared))
}

fn publish(app: &AppHandle) {
    let _ = app.emit("pulso:state", current_state(app));
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn show_window(app: &AppHandle) {
    app.state::<Pulso>().shown.fetch_add(1, Ordering::SeqCst);
    let Some(window) = main_window(app) else {
        return;
    };
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.show();
    // The taskbar strip never takes the focus from the app in use.
    if !preference(&lock(&app.state::<Pulso>().shared), "taskbar") {
        let _ = window.set_focus();
    }
}

fn minimize_window(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    if cfg!(target_os = "macos") {
        // A borderless window does not go to the Dock; the menu bar and the Dock icon bring it back.
        let _ = window.hide();
        return;
    }
    let _ = window.minimize();
    if cfg!(target_os = "linux") {
        // Some compositors ignore minimize for undecorated windows; hide it then.
        let shown = app.state::<Pulso>().shown.load(Ordering::SeqCst);
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(350));
            let pulso = app.state::<Pulso>();
            if pulso.shown.load(Ordering::SeqCst) == shown && !window.is_minimized().unwrap_or(true)
            {
                let _ = window.hide();
            }
        });
    }
}

/// Notices for waiting, finished or failed sessions that appeared in the last 45 seconds.
fn pending_notices(
    shared: &mut Shared,
    data: &Snapshot,
    first: bool,
) -> Vec<(&'static str, String)> {
    let entries: Vec<&Activity> = data
        .rows
        .iter()
        .filter(|row| matches!(row.kind, "waiting" | "done" | "error"))
        .collect();
    let pending: Vec<&Activity> = entries
        .iter()
        .copied()
        .filter(|row| {
            !shared.notified.contains(&row.id) && row.at <= data.at && data.at - row.at < 45_000
        })
        .collect();
    shared
        .notified
        .extend(entries.iter().map(|row| row.id.clone()));
    if shared.notified.len() > 2_000 {
        shared.notified = entries.iter().map(|row| row.id.clone()).collect();
    }
    if first || !preference(shared, "notifications") {
        return Vec::new();
    }
    let words = language::words(&shared.preferences);
    pending
        .into_iter()
        .take(3)
        .map(|entry| {
            let title = match entry.kind {
                "waiting" => words.waiting,
                "done" => words.done,
                _ => words.error,
            };
            let provider = data
                .providers
                .iter()
                .find(|provider| provider.id == entry.provider);
            (
                title,
                provider
                    .map_or("Pulso", |provider| provider.name)
                    .to_string(),
            )
        })
        .collect()
}

fn update_tray(app: &AppHandle, waiting: usize) {
    let Some(tray) = app.tray_by_id("main") else {
        return;
    };
    if let Ok(icon) = Image::from_bytes(if waiting > 0 { TRAY_WAIT } else { TRAY }) {
        let _ = tray.set_icon(Some(icon));
    }
    let words = language::words(&lock(&app.state::<Pulso>().shared).preferences);
    let _ = tray.set_tooltip(Some(language::tray_tooltip(words, waiting)));
}

/// Puts the tray menu and tooltip in the chosen language.
fn relabel_tray(app: &AppHandle) {
    let pulso = app.state::<Pulso>();
    let (words, waiting) = {
        let shared = lock(&pulso.shared);
        (
            language::words(&shared.preferences),
            shared.tray_waiting.unwrap_or(0),
        )
    };
    if let Some([open, quit]) = lock(&pulso.tray_actions).as_ref() {
        let _ = open.set_text(words.open);
        let _ = quit.set_text(words.quit);
    }
    for (key, item) in lock(&pulso.check_items).iter() {
        let _ = item.set_text(if *key == "pinned" {
            words.pinned
        } else {
            words.taskbar
        });
    }
    update_tray(app, waiting);
}

/// Reads the logs and the integrations, then tells the window. A timer tick skips while a reading runs;
/// a forced one waits for it and reads again.
fn refresh(app: &AppHandle, force: bool) {
    let pulso = app.state::<Pulso>();
    let _reading = if force {
        lock(&pulso.reading)
    } else {
        match pulso.reading.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::Poisoned(poison)) => poison.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return,
        }
    };
    // Integrations follow the home with the latest activity, so they are checked after the logs.
    let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let mut monitor = lock(&pulso.monitor);
        let data = monitor.collect(now_ms(), force);
        let targets = Provider::ALL.map(|provider| monitor.target(provider));
        drop(monitor);
        *lock(&pulso.targets) = targets;
        (data, pulso.integrations.status())
    }));
    let (notices, waiting) = {
        let mut shared = lock(&pulso.shared);
        match result {
            Ok((data, status)) => {
                let first = shared.snapshot.is_none();
                let notices = pending_notices(&mut shared, &data, first);
                let waiting = data.rows.iter().filter(|row| row.kind == "waiting").count();
                shared.snapshot = Some(data);
                shared.integration_status = status;
                shared.problem = false;
                let changed = shared.tray_waiting != Some(waiting);
                shared.tray_waiting = Some(waiting);
                (notices, changed.then_some(waiting))
            }
            Err(_) => {
                shared.problem = true;
                (Vec::new(), None)
            }
        }
    };
    if let Some(waiting) = waiting {
        update_tray(app, waiting);
    }
    for (title, body) in notices {
        // A desktop can show the window without a notification service.
        let _ = app.notification().builder().title(title).body(body).show();
    }
    publish(app);
}

/// Checks a preference value and returns the one to store, or `None` for an unknown key or a wrong type.
fn valid_preference(key: &str, value: &Value) -> Option<Value> {
    if key == CARDS {
        let mut cards: Vec<Value> = Vec::new();
        for id in value
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(Provider::parse)
        {
            let id = Value::String(id.id().into());
            if !cards.contains(&id) {
                cards.push(id);
            }
        }
        return Some(if cards.is_empty() {
            all_cards()
        } else {
            Value::Array(cards)
        });
    }
    if key == language::KEY {
        return language::valid(value);
    }
    let known =
        key == "autostart" || key == SETUP || PREFERENCES.iter().any(|(name, _)| *name == key);
    known.then(|| value.as_bool().map(Value::Bool)).flatten()
}

fn all_cards() -> Value {
    Value::Array(
        Provider::ALL
            .iter()
            .map(|provider| Value::String(provider.id().into()))
            .collect(),
    )
}

fn change_preference(app: &AppHandle, key: &str, value: Value) -> Result<(), String> {
    let Some(value) = valid_preference(key, &value) else {
        return Ok(());
    };
    let pulso = app.state::<Pulso>();
    let config = lock(&pulso.config);
    let on = value.as_bool().unwrap_or(false);
    if key == "autostart" {
        autostart::set(on).map_err(|error| format!("Could not change start at login: {error}"))?;
    }
    let mut next = lock(&pulso.shared).preferences.clone();
    next.insert(key.into(), value);
    save_preferences(&pulso, &next)?;
    let bar = next
        .get("taskbar")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    lock(&pulso.shared).preferences = next;
    // Window calls from this thread wait for the main one, which may be saving the strip position.
    drop(config);
    if let Some(item) = lock(&pulso.check_items).get(key) {
        let _ = item.set_checked(on);
    }
    match key {
        "pinned" => {
            if let Some(window) = main_window(app) {
                let _ = window.set_always_on_top(on || bar);
            }
        }
        "discreet" => apply_layout(app),
        "taskbar" => {
            apply_layout(app);
            // The strip appears even from the tray; leaving it opens the full window.
            if on {
                if let Some(window) = main_window(app) {
                    let _ = window.show();
                }
            } else {
                show_window(app);
            }
        }
        CARDS if bar => place_bar(app),
        language::KEY => relabel_tray(app),
        _ => {}
    }
    publish(app);
    Ok(())
}

/// The system keeps the autostart entry; the settings file only mirrors it.
fn save_preferences(pulso: &Pulso, preferences: &Map<String, Value>) -> Result<(), String> {
    write_json(&pulso.settings, &Value::Object(preferences.clone()), 0o600)
        .map_err(|_| "Pulso could not save the preferences.".to_string())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "Pulso ran into an internal error.".to_string())
}

#[tauri::command]
fn state(app: AppHandle) -> Value {
    current_state(&app)
}

#[tauri::command(rename = "refresh")]
async fn refresh_command(app: AppHandle) -> Result<Value, String> {
    blocking(move || {
        refresh(&app, true);
        current_state(&app)
    })
    .await
}

#[tauri::command(rename = "preference")]
async fn preference_command(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    blocking(move || change_preference(&app, &key, value)).await?
}

#[tauri::command]
async fn integrate(app: AppHandle, provider: String, enabled: Value) -> Result<Value, String> {
    blocking(move || {
        let pulso = app.state::<Pulso>();
        let config = lock(&pulso.config);
        let Some(enabled) = enabled.as_bool() else {
            return json!({ "error": "Invalid setting." });
        };
        match pulso.integrations.configure(&provider, enabled) {
            Ok(status) => {
                lock(&pulso.shared).integration_status = status;
                drop(config);
                refresh(&app, true);
                current_state(&app)
            }
            Err(error) => json!({ "error": error }),
        }
    })
    .await
}

/// Folders the person added in the assistant, as stored in the preferences.
fn stored_folders(preferences: &Map<String, Value>) -> Vec<String> {
    preferences
        .get(FOLDERS)
        .and_then(Value::as_array)
        .map(|folders| {
            folders
                .iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// Turns the stored folders into sources, leaving out the ones that are gone or empty now.
fn folder_sources(folders: &[String]) -> Vec<Source> {
    folders
        .iter()
        .filter_map(|folder| custom_source(Path::new(folder)).ok())
        .collect()
}

/// Searches for the agents as the assistant shows them, with the folders the person added.
fn scan_value(app: &AppHandle) -> Value {
    let pulso = app.state::<Pulso>();
    let control = &pulso.sources;
    let wsl = control.wsl();
    if wsl {
        control.rescan(now_ms());
    }
    let list = control.current();
    let local = sources::local_source();
    let installed =
        |provider: Provider| pulso_core::scan::installed(provider, local.home(provider));
    let stopped = if wsl {
        let running = sources::running_distros();
        sources::all_distros()
            .into_iter()
            .filter(|distro| !running.contains(distro))
            .collect()
    } else {
        Vec::new()
    };
    let result = pulso_core::scan::scan(&list, &installed, stopped, wsl);
    let folders: Vec<Value> = stored_folders(&lock(&pulso.shared).preferences)
        .into_iter()
        .map(|path| {
            let source = custom_source(Path::new(&path));
            let label = source
                .as_ref()
                .map(|source| source.label.clone())
                .unwrap_or_else(|_| path.clone());
            json!({ "path": path, "label": label, "ok": source.is_ok() })
        })
        .collect();
    json!({ "scan": result, "folders": folders })
}

/// Saves the picked folders and hands them to the monitor.
fn save_folders(app: &AppHandle, folders: Vec<String>) -> Result<(), String> {
    let pulso = app.state::<Pulso>();
    let config = lock(&pulso.config);
    let mut next = lock(&pulso.shared).preferences.clone();
    next.insert(FOLDERS.into(), json!(folders));
    save_preferences(&pulso, &next)?;
    lock(&pulso.shared).preferences = next;
    drop(config);
    pulso.sources.set_extra(folder_sources(&folders));
    Ok(())
}

#[tauri::command]
async fn scan(app: AppHandle) -> Result<Value, String> {
    blocking(move || scan_value(&app)).await
}

/// Starts a stopped WSL distro once, so its logs can be read while it runs.
#[tauri::command]
async fn wake_distro(app: AppHandle, distro: String) -> Result<Value, String> {
    blocking(move || {
        let known = sources::all_distros().contains(&distro);
        if !known || !sources::wake_distro(&distro) {
            return json!({ "error": format!("Could not start {distro}.") });
        }
        let result = scan_value(&app);
        refresh(&app, true);
        result
    })
    .await
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Result<Value, String> {
    blocking(move || {
        // Read in its own statement: the lock must not stay held while the dialog is open.
        let title = language::words(&lock(&app.state::<Pulso>().shared).preferences).pick_folder;
        let picked = app.dialog().file().set_title(title).blocking_pick_folder();
        let Some(path) = picked.and_then(|picked| picked.into_path().ok()) else {
            return json!({ "cancelled": true });
        };
        let source = match custom_source(&path) {
            Ok(source) => source,
            Err(error) => return json!({ "error": error }),
        };
        let pulso = app.state::<Pulso>();
        if pulso
            .sources
            .current()
            .iter()
            .any(|current| same_logs(current, &source))
        {
            return json!({ "error": "That folder is already being tracked." });
        }
        let mut folders = stored_folders(&lock(&pulso.shared).preferences);
        folders.push(path.to_string_lossy().into_owned());
        if let Err(error) = save_folders(&app, folders) {
            return json!({ "error": error });
        }
        refresh(&app, true);
        scan_value(&app)
    })
    .await
}

#[tauri::command]
async fn remove_folder(app: AppHandle, path: String) -> Result<Value, String> {
    blocking(move || {
        let pulso = app.state::<Pulso>();
        let folders: Vec<String> = stored_folders(&lock(&pulso.shared).preferences)
            .into_iter()
            .filter(|folder| *folder != path)
            .collect();
        if let Err(error) = save_folders(&app, folders) {
            return json!({ "error": error });
        }
        refresh(&app, true);
        scan_value(&app)
    })
    .await
}

#[tauri::command]
fn minimize(app: AppHandle) {
    minimize_window(&app);
}

/// Slides the taskbar strip sideways by `dx` logical pixels; `save` stores where it ended.
#[tauri::command]
fn move_bar(app: AppHandle, dx: f64, save: bool) -> Result<(), String> {
    let pulso = app.state::<Pulso>();
    let (bar, cards, current) = {
        let shared = lock(&pulso.shared);
        (
            preference(&shared, "taskbar"),
            bar_cards(&shared),
            shared.preferences.get(BAR_X).and_then(Value::as_f64),
        )
    };
    let Some(window) = main_window(&app).filter(|_| bar && dx.is_finite()) else {
        return Ok(());
    };
    // Window calls stay outside the lock: off the main thread they wait for it.
    let kept = |offset| bar_geometry(&window, cards, offset, 0.0).map(|strip| strip.offset);
    let Some(base) = current.or_else(|| kept(None)) else {
        return Ok(());
    };
    let Some(offset) = kept(Some(base + dx)) else {
        return Ok(());
    };
    lock(&pulso.shared)
        .preferences
        .insert(BAR_X.into(), json!(offset));
    place_bar(&app);
    if save {
        let _config = lock(&pulso.config);
        let mut next = lock(&pulso.shared).preferences.clone();
        next.insert(BAR_X.into(), json!(offset));
        save_preferences(&pulso, &next)?;
    }
    Ok(())
}

/// Opens the details panel of the taskbar strip, `height` logical pixels tall, or closes it with 0.
/// Returns the height of the strip and the side the panel is on, so the page can lay both out.
#[tauri::command]
fn bar_popup(app: AppHandle, height: f64) -> Value {
    let pulso = app.state::<Pulso>();
    let (bar, cards, offset) = {
        let shared = lock(&pulso.shared);
        (
            preference(&shared, "taskbar"),
            bar_cards(&shared),
            shared.preferences.get(BAR_X).and_then(Value::as_f64),
        )
    };
    let Some(window) = main_window(&app).filter(|_| bar) else {
        return Value::Null;
    };
    // The cast saturates, so a negative or invalid height closes the panel.
    pulso.popup.store(height.ceil() as u32, Ordering::SeqCst);
    place_bar(&app);
    match bar_geometry(&window, cards, offset, 0.0) {
        Some(strip) => json!({ "barHeight": strip.height, "below": strip.below }),
        None => Value::Null,
    }
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// Writes a file only when its content changed, so a running hook never sees a half-written bridge.
fn install(file: &Path, bytes: &[u8]) -> bool {
    if std::fs::read(file).is_ok_and(|current| current == bytes) {
        return true;
    }
    let temp = file.with_extension("new");
    let written = std::fs::write(&temp, bytes).is_ok() && {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755));
        }
        std::fs::rename(&temp, file).is_ok()
    };
    if !written {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

fn bridges(folder: &Path) -> HashMap<String, PathBuf> {
    let _ = std::fs::create_dir_all(folder);
    let embedded: Vec<(&str, &[u8])> = vec![
        #[cfg(not(target_os = "macos"))]
        ("linux", LINUX_BRIDGE),
        #[cfg(windows)]
        ("win32", WINDOWS_BRIDGE),
        #[cfg(target_os = "macos")]
        ("darwin", MACOS_BRIDGE),
    ];
    embedded
        .into_iter()
        .filter_map(|(platform, bytes)| {
            let file = folder.join(bridge_file(platform));
            install(&file, bytes).then(|| (platform.to_string(), file))
        })
        .collect()
}

/// Toasts from an app that was not installed need its identity in the registry.
#[cfg(windows)]
fn register_notifications(app: &AppHandle, folder: &Path) {
    let icon = folder.join("pulso.png");
    install(&icon, ICON);
    let key = format!(
        r"HKCU\Software\Classes\AppUserModelId\{}",
        app.config().identifier
    );
    for (name, value) in [
        ("DisplayName", "Pulso".to_string()),
        ("IconUri", icon.to_string_lossy().into_owned()),
    ] {
        let _ = pulso_core::process::run_hidden(
            "reg.exe",
            &["add", &key, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"],
            Duration::from_secs(5),
        );
    }
}

fn load_preferences(settings: &Path) -> Map<String, Value> {
    let stored = try_json(settings);
    let mut preferences: Map<String, Value> = PREFERENCES
        .iter()
        .map(|(key, default)| {
            let value = stored
                .get(*key)
                .and_then(Value::as_bool)
                .unwrap_or(*default);
            (key.to_string(), Value::Bool(value))
        })
        .collect();
    let cards = stored
        .get(CARDS)
        .and_then(|value| valid_preference(CARDS, value))
        .unwrap_or_else(all_cards);
    preferences.insert(CARDS.into(), cards);
    let chosen = stored
        .get(language::KEY)
        .and_then(language::valid)
        .unwrap_or_else(language::default);
    preferences.insert(language::KEY.into(), chosen);
    if let Some(x) = stored
        .get(BAR_X)
        .and_then(Value::as_f64)
        .filter(|x| x.is_finite())
    {
        preferences.insert(BAR_X.into(), json!(x));
    }
    let autostart = autostart::enabled();
    if autostart {
        // Points the entry at this copy, in case the portable app was moved.
        let _ = autostart::set(true);
    }
    preferences.insert("autostart".into(), Value::Bool(autostart));
    // Someone who already used Pulso has a settings file, so only a new install opens the assistant.
    let done = stored
        .get(SETUP)
        .and_then(Value::as_bool)
        .unwrap_or_else(|| settings.is_file());
    preferences.insert(SETUP.into(), Value::Bool(done));
    let folders: Vec<Value> = stored
        .get(FOLDERS)
        .and_then(Value::as_array)
        .map(|folders| {
            folders
                .iter()
                .filter(|folder| folder.is_string())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    preferences.insert(FOLDERS.into(), Value::Array(folders));
    preferences
}

/// The popover sits at the bottom right of the work area on the screen under the cursor.
/// The discreet mode is a small card in the same corner.
fn placement(app: &AppHandle, discreet: bool) -> (f64, f64, f64, f64) {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|point| app.monitor_from_point(point.x, point.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let (full_width, full_height) = if discreet {
        (COMPACT.0, COMPACT.1)
    } else {
        (420.0, 710.0)
    };
    let Some(monitor) = monitor else {
        return (80.0, 80.0, full_width, full_height);
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let (x, y) = (
        f64::from(area.position.x) / scale,
        f64::from(area.position.y) / scale,
    );
    let (width, height) = (
        f64::from(area.size.width) / scale,
        f64::from(area.size.height) / scale,
    );
    let w = width.min(full_width);
    let h = (height - 24.0).max(200.0).min(full_height);
    (x + width - w - 16.0, y + height - h - 16.0, w, h)
}

fn place_window(app: &AppHandle, discreet: bool) {
    let Some(window) = main_window(app) else {
        return;
    };
    let (x, y, width, height) = placement(app, discreet);
    let _ = window.set_size(LogicalSize::new(width, height));
    let _ = window.set_position(LogicalPosition::new(x, y));
}

/// How many agents the taskbar strip shows: the carousel selection, or all of them.
fn bar_cards(shared: &Shared) -> usize {
    match shared
        .preferences
        .get(CARDS)
        .and_then(Value::as_array)
        .map(Vec::len)
    {
        Some(count) if count > 0 => count,
        _ => Provider::ALL.len(),
    }
}

/// Where the window of the taskbar strip goes.
struct Strip {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    /// Logical pixels from the left edge of the screen, kept inside it.
    offset: f64,
    /// Height of the strip without the details panel, in logical pixels.
    height: f64,
    /// The taskbar is at the top, so the details panel opens under the strip.
    below: bool,
}

/// The taskbar strip covers the taskbar of the window's screen, `offset` logical pixels from its left edge.
/// A details panel `popup` logical pixels tall grows the window away from the taskbar.
fn bar_geometry(
    window: &WebviewWindow,
    cards: usize,
    offset: Option<f64>,
    popup: f64,
) -> Option<Strip> {
    let monitor: Monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let (mx, my) = (monitor.position().x, monitor.position().y);
    let (mw, mh) = (monitor.size().width as i32, monitor.size().height as i32);
    let area = monitor.work_area();
    let bottom = (my + mh) - (area.position.y + area.size.height as i32);
    let top = area.position.y - my;
    let limit = (120.0 * scale) as i32;
    // A taskbar that hides itself or sits on a side leaves a floating strip at the bottom.
    let (y, height, below) = if cfg!(target_os = "macos") {
        // The Dock and the menu bar stay usable: the strip floats just above the Dock.
        let height = (BAR_FLOAT * scale).round() as i32;
        (my + mh - bottom - height, height, false)
    } else if bottom > 0 && bottom <= limit {
        (my + mh - bottom, bottom, false)
    } else if top > 0 && top <= limit {
        (my, top, true)
    } else {
        let height = (BAR_FLOAT * scale).round() as i32;
        (my + mh - height, height, false)
    };
    let width = (((BAR_EDGE + cards as f64 * BAR_ITEM) * scale).round() as i32).min(mw);
    let max = f64::from(mw - width) / scale;
    // By default it sits left of the clock and the tray icons.
    let offset = offset.unwrap_or(max - 320.0).clamp(0.0, max.max(0.0));
    let x = mx + (offset * scale).round() as i32;
    let extra = ((popup * scale).round() as i32)
        .min(if below { mh - height } else { y - my })
        .max(0);
    let top_edge = if below { y } else { y - extra };
    Some(Strip {
        position: PhysicalPosition::new(x, top_edge),
        size: PhysicalSize::new(width as u32, (height + extra) as u32),
        offset,
        height: f64::from(height) / scale,
        below,
    })
}

fn place_bar(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    let pulso = app.state::<Pulso>();
    let (cards, offset) = {
        let shared = lock(&pulso.shared);
        (
            bar_cards(&shared),
            shared.preferences.get(BAR_X).and_then(Value::as_f64),
        )
    };
    let popup = f64::from(pulso.popup.load(Ordering::SeqCst));
    let Some(strip) = bar_geometry(&window, cards, offset, popup) else {
        return;
    };
    if window.inner_size().ok() != Some(strip.size)
        || window.outer_position().ok() != Some(strip.position)
    {
        desktop::place(&window, strip.position, strip.size);
    }
}

/// Switches the window between the popover, the discreet card and the taskbar strip.
fn apply_layout(app: &AppHandle) {
    let pulso = app.state::<Pulso>();
    let (bar, pinned, discreet) = {
        let shared = lock(&pulso.shared);
        (
            preference(&shared, "taskbar"),
            preference(&shared, "pinned"),
            preference(&shared, "discreet"),
        )
    };
    let Some(window) = main_window(app) else {
        return;
    };
    // A new layout starts with the details panel closed.
    pulso.popup.store(0, Ordering::SeqCst);
    // The strip never takes the focus, stays off the taskbar and above it.
    let _ = window.set_focusable(!bar);
    let _ = window.set_skip_taskbar(bar);
    let _ = window.set_shadow(!bar);
    let _ = window.set_always_on_top(bar || pinned);
    if bar {
        place_bar(app);
    } else {
        pulso.bar_suppressed.store(false, Ordering::SeqCst);
        place_window(app, discreet);
    }
}

#[cfg(windows)]
mod desktop {
    use std::ffi::c_void;

    use tauri::{PhysicalPosition, PhysicalSize};

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(
            window: *mut c_void,
            after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> i32;
    }

    #[repr(C)]
    #[derive(Default, PartialEq, Eq, Clone, Copy)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct MonitorInfo {
        size: u32,
        monitor: Rect,
        work: Rect,
        flags: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowRect(window: *mut c_void, rect: *mut Rect) -> i32;
        fn GetClassNameW(window: *mut c_void, name: *mut u16, size: i32) -> i32;
        fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
        fn MonitorFromWindow(window: *mut c_void, flags: u32) -> *mut c_void;
        fn GetMonitorInfoW(monitor: *mut c_void, info: *mut MonitorInfo) -> i32;
    }

    /// Puts the window back above the taskbar, which rises over it whenever it is clicked.
    pub fn raise(window: &tauri::WebviewWindow) {
        const TOPMOST: isize = -1;
        // SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS
        const FLAGS: u32 = 0x1 | 0x2 | 0x10 | 0x4000;
        if let Ok(hwnd) = window.hwnd() {
            unsafe {
                SetWindowPos(
                    hwnd.0 as *mut c_void,
                    TOPMOST as *mut c_void,
                    0,
                    0,
                    0,
                    0,
                    FLAGS,
                )
            };
        }
    }

    /// Moves and resizes in one step, so the strip does not jump when the details panel opens.
    /// The strip has no frame or shadow, so the window and the page have the same size.
    pub fn place(
        window: &tauri::WebviewWindow,
        position: PhysicalPosition<i32>,
        size: PhysicalSize<u32>,
    ) {
        // SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS
        const FLAGS: u32 = 0x4 | 0x10 | 0x4000;
        if let Ok(hwnd) = window.hwnd() {
            unsafe {
                SetWindowPos(
                    hwnd.0,
                    std::ptr::null_mut(),
                    position.x,
                    position.y,
                    size.width as i32,
                    size.height as i32,
                    FLAGS,
                )
            };
        }
    }

    /// A game, video or presentation fills the monitor the strip sits on.
    pub fn fullscreen(window: &tauri::WebviewWindow) -> bool {
        const MONITOR_DEFAULTTONEAREST: u32 = 2;
        let Ok(bar) = window.hwnd() else { return false };
        let bar = bar.0 as *mut c_void;
        unsafe {
            let front = GetForegroundWindow();
            if front.is_null() || front == bar {
                return false;
            }
            let mut process = 0;
            GetWindowThreadProcessId(front, &mut process);
            if process == std::process::id() {
                return false;
            }
            let mut name = [0u16; 64];
            let length = GetClassNameW(front, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
            let class = String::from_utf16_lossy(&name[..length]);
            // The desktop and the taskbar cover the screen without hiding anything.
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return false;
            }
            let monitor = MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST);
            let mut info = MonitorInfo {
                size: std::mem::size_of::<MonitorInfo>() as u32,
                ..Default::default()
            };
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                return false;
            }
            let mut rect = Rect::default();
            if GetWindowRect(front, &mut rect) == 0 {
                return false;
            }
            let screen = info.monitor;
            rect.left <= screen.left
                && rect.top <= screen.top
                && rect.right >= screen.right
                && rect.bottom >= screen.bottom
        }
    }
}

#[cfg(not(windows))]
mod desktop {
    use tauri::{PhysicalPosition, PhysicalSize};

    pub fn raise(_window: &tauri::WebviewWindow) {}

    pub fn place(
        window: &tauri::WebviewWindow,
        position: PhysicalPosition<i32>,
        size: PhysicalSize<u32>,
    ) {
        let _ = window.set_size(size);
        let _ = window.set_position(position);
    }

    pub fn fullscreen(_window: &tauri::WebviewWindow) -> bool {
        false
    }
}

/// Keeps the taskbar strip above the taskbar and out of the way of fullscreen apps.
fn watch_bar(app: &AppHandle) {
    let pulso = app.state::<Pulso>();
    if !preference(&lock(&pulso.shared), "taskbar") {
        return;
    }
    let Some(window) = main_window(app) else {
        return;
    };
    if desktop::fullscreen(&window) {
        if window.is_visible().unwrap_or(false) {
            pulso.bar_suppressed.store(true, Ordering::SeqCst);
            let _ = window.hide();
        }
        return;
    }
    if pulso.bar_suppressed.swap(false, Ordering::SeqCst) {
        let _ = window.show();
    }
    if window.is_visible().unwrap_or(false) {
        desktop::raise(&window);
        place_bar(app);
    }
}

fn create_window(
    app: &AppHandle,
    pinned: bool,
    discreet: bool,
    bar: bool,
    hidden: bool,
) -> tauri::Result<()> {
    let (x, y, width, height) = placement(app, discreet);
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Pulso")
        .inner_size(width, height)
        .position(x, y)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .always_on_top(pinned || bar)
        .focusable(!bar)
        .skip_taskbar(bar)
        .shadow(!bar)
        .background_color(Color(0x10, 0x11, 0x1a, 0xff))
        .visible(false)
        .icon(Image::from_bytes(ICON)?)?
        .on_navigation(|url| {
            url.scheme() == "tauri" || url.host_str().is_some_and(|host| host == "tauri.localhost")
        })
        .on_page_load(move |window, payload| {
            if payload.event() == PageLoadEvent::Finished && !hidden {
                let _ = window.show();
                if !preference(&lock(&window.state::<Pulso>().shared), "taskbar") {
                    let _ = window.set_focus();
                }
            }
        })
        .build()?;
    if bar {
        place_bar(app);
    }
    let app = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let has_tray = *lock(&app.state::<Pulso>().has_tray);
            match main_window(&app) {
                Some(window) if cfg!(windows) && has_tray => {
                    let _ = window.hide();
                }
                _ => minimize_window(&app),
            }
        }
    });
    Ok(())
}

fn create_tray(app: &AppHandle, pinned: bool, bar: bool) -> tauri::Result<()> {
    let words = language::words(&lock(&app.state::<Pulso>().shared).preferences);
    let open = MenuItem::with_id(app, "open", words.open, true, None::<&str>)?;
    let pin = CheckMenuItem::with_id(app, "pinned", words.pinned, true, pinned, None::<&str>)?;
    let strip = CheckMenuItem::with_id(app, "taskbar", words.taskbar, true, bar, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let leave = MenuItem::with_id(app, "quit", words.quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pin, &strip, &separator, &leave])?;
    TrayIconBuilder::with_id("main")
        .icon(Image::from_bytes(TRAY)?)
        .tooltip("Pulso")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "quit" => app.exit(0),
            key @ ("pinned" | "taskbar") => {
                let key: &'static str = if key == "pinned" { "pinned" } else { "taskbar" };
                let app = app.clone();
                std::thread::spawn(move || {
                    let on = !preference(&lock(&app.state::<Pulso>().shared), key);
                    if change_preference(&app, key, Value::Bool(on)).is_err() {
                        let current = preference(&lock(&app.state::<Pulso>().shared), key);
                        if let Some(item) = lock(&app.state::<Pulso>().check_items).get(key) {
                            let _ = item.set_checked(current);
                        }
                    }
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    *lock(&app.state::<Pulso>().check_items) = HashMap::from([("pinned", pin), ("taskbar", strip)]);
    *lock(&app.state::<Pulso>().tray_actions) = Some([open, leave]);
    Ok(())
}

fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let settings = app.path().app_config_dir()?.join("settings.json");
    let data = app.path().app_local_data_dir()?;
    let executables = bridges(&data.join("bridges"));
    #[cfg(windows)]
    register_notifications(app, &data);

    let targets: Arc<Mutex<[Option<Source>; 3]>> = Arc::default();
    let cached = targets.clone();
    let integrations = Integrations::new(
        Box::new(move |provider: Provider| {
            lock(&cached)[provider.index()]
                .clone()
                .unwrap_or_else(sources::local_source)
        }),
        executables,
    );
    let preferences = load_preferences(&settings);
    let pinned = preferences
        .get("pinned")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let discreet = preferences
        .get("discreet")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let bar = preferences
        .get("taskbar")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let integration_status = integrations.status();
    let list = Sources::default();
    let control = list.control();
    control.set_extra(folder_sources(&stored_folders(&preferences)));
    app.manage(Pulso {
        monitor: Mutex::new(LocalMonitor::with_sources(Box::new(list))),
        sources: control,
        targets,
        integrations,
        shared: Mutex::new(Shared {
            snapshot: None,
            preferences,
            integration_status,
            problem: false,
            notified: HashSet::new(),
            tray_waiting: None,
        }),
        reading: Mutex::new(()),
        config: Mutex::new(()),
        settings,
        check_items: Mutex::new(HashMap::new()),
        tray_actions: Mutex::new(None),
        has_tray: Mutex::new(false),
        shown: AtomicU64::new(0),
        bar_suppressed: AtomicBool::new(false),
        popup: AtomicU32::new(0),
    });

    // The taskbar can restore the window on desktops without a tray, so it only starts hidden with one.
    let has_tray = create_tray(app, pinned, bar).is_ok();
    *lock(&app.state::<Pulso>().has_tray) = has_tray;
    // At login the taskbar strip still appears: it is meant to stay in view.
    let quiet = has_tray && !bar && std::env::args().any(|arg| arg == AUTOSTART_ARG);
    create_window(app, pinned, discreet, bar, quiet)?;

    let watcher = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        watch_bar(&watcher);
    });

    let app = app.clone();
    std::thread::spawn(move || {
        refresh(&app, true);
        loop {
            std::thread::sleep(INTERVAL);
            refresh(&app, false);
        }
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_window(app)
        }))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            state,
            refresh_command,
            preference_command,
            integrate,
            scan,
            wake_distro,
            pick_folder,
            remove_folder,
            minimize,
            move_bar,
            bar_popup,
            quit
        ])
        .setup(|app| setup(app.handle()))
        .build(tauri::generate_context!())
        .unwrap_or_else(|error| {
            eprintln!("Pulso failed to start: {error}");
            std::process::exit(1);
        })
        .run(|_app, _event| {
            // Clicking the Dock icon brings the hidden window back.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                show_window(_app);
            }
        });
}
