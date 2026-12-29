mod achievements;
mod keystore;
mod local;
mod model;
mod notify;
mod panel;
mod platform;
mod sharing;
mod stats;
mod sync;
mod team;
mod tray_anim;
mod tray_frames;
mod update;
mod vault;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::model::{
    build_sync_conflicts, find_hotkey_conflict, inspect_raw_library_json, is_file_safe_id,
    normalize_hotkey, now_millis, validate_macro, Action, ImportPreview, Library, LoadIssue,
    MacroDef, SyncConflict, CURRENT_SCHEMA_VERSION, MAX_IMPORT_BYTES,
};
use crate::platform::{
    native_driver, parse_key_chord, LoginItemStatus, PermissionsStatus, PlatformDriver,
    PlatformError, WindowActionKind,
};

#[derive(Clone, Serialize)]
struct Provider {
    id: String,
    label: String,
    path: Option<String>,
    exists: bool,
    running: bool,
    writable: bool,
}

#[derive(Serialize)]
struct Snapshot {
    libraries: Vec<Library>,
    /// This computer's own shortcuts and switches, by macro id.
    local: local::Overrides,
    providers: Vec<Provider>,
    selected_provider: Option<String>,
    sync_path: Option<String>,
    sync_path_available: bool,
    sync_error: Option<String>,
    last_sync_ms: Option<u64>,
    conflicts: Vec<SyncConflict>,
    load_issues: Vec<LoadIssue>,
    permissions: PermissionsStatus,
    status: String,
    launch_at_login: LoginItemStatus,
    theme: String,
    /// Shortcuts that could not be registered.
    unbound_shortcuts: usize,
    shortcuts_paused: bool,
    notifications_enabled: bool,
    notification_permission: &'static str,
    achievement_notifications: bool,
    check_updates: bool,
    install_updates: bool,
    tray_icon: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    theme: String,
    notifications_enabled: bool,
    achievement_notifications: bool,
    shortcuts_paused: bool,
    check_updates: bool,
    install_updates: bool,
    tray_icon: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: THEMES[0].into(),
            notifications_enabled: true,
            achievement_notifications: true,
            shortcuts_paused: false,
            check_updates: true,
            install_updates: true,
            tray_icon: tray_anim::STILL.into(),
        }
    }
}

/// Theme ids known to the UI; the first is the default.
const THEMES: [&str; 5] = ["keycap", "glass", "midnight", "graphite", "daylight"];

const TRAY_ID: &str = "main";

struct TrayItems {
    launch_at_login: CheckMenuItem<Wry>,
    pause_shortcuts: CheckMenuItem<Wry>,
}

#[derive(Clone, Serialize)]
struct MacroRunEvent {
    macro_id: String,
    name: String,
    ok: bool,
    message: String,
}

#[derive(Default, Serialize, Deserialize)]
struct SyncConfig {
    sync_path: Option<PathBuf>,
    last_sync_ms: Option<u64>,
}

struct AppState {
    libraries: Mutex<Vec<Library>>,
    load_issues: Mutex<Vec<LoadIssue>>,
    root: PathBuf,
    sync_path: Mutex<Option<PathBuf>>,
    last_sync_ms: Mutex<Option<u64>>,
    driver: Arc<Box<dyn PlatformDriver>>,
    app: AppHandle,
    preferences: Mutex<Preferences>,
    stats: Mutex<stats::DeviceStats>,
    shortcut_issues: Mutex<Vec<LoadIssue>>,
    overrides: Mutex<local::Overrides>,
    overrides_issue: Option<LoadIssue>,
    sharing: sharing::Sharing,
    achievements: Mutex<achievements::Record>,
}

/// The libraries as they behave on this computer.
fn effective(state: &AppState, libraries: &[Library]) -> Vec<Library> {
    state
        .overrides
        .lock()
        .map_or_else(|_| libraries.to_vec(), |o| local::effective(libraries, &o))
}

/// Changes this computer's choices and saves them.
fn update_overrides(
    state: &AppState,
    change: impl FnOnce(&mut local::Overrides),
) -> Result<(), String> {
    let mut slot = state.overrides.lock().map_err(|e| e.to_string())?;
    let mut next = slot.clone();
    change(&mut next);
    if next != *slot {
        local::save(&state.root, &next)?;
        *slot = next;
    }
    Ok(())
}

fn preferences_path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("preferences.json")
}

fn preferences(state: &AppState) -> Preferences {
    state
        .preferences
        .lock()
        .map(|p| p.clone())
        .unwrap_or_default()
}

fn update_preferences(
    state: &AppState,
    change: impl FnOnce(&mut Preferences),
) -> Result<(), String> {
    let mut slot = state.preferences.lock().map_err(|e| e.to_string())?;
    let mut next = slot.clone();
    change(&mut next);
    let path = preferences_path(&state.root);
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
    fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())?;
    *slot = next;
    Ok(())
}

fn checks_updates(app: &AppHandle) -> bool {
    preferences(&app.state::<AppState>()).check_updates
}

fn installs_updates(app: &AppHandle) -> bool {
    preferences(&app.state::<AppState>()).install_updates
}

static MACRO_RUNNING: AtomicBool = AtomicBool::new(false);

fn macro_running() -> bool {
    MACRO_RUNNING.load(Ordering::SeqCst)
}

fn send_notification(app: &AppHandle, title: &str, body: &str) {
    if preferences(&app.state::<AppState>()).notifications_enabled {
        notify::send(app, title, body);
    }
}

fn slug(prefix: &str) -> String {
    format!("{prefix}-{}", now_millis())
}

/// Shortcuts and switches follow a macro's id, so a copy needs ids of its own.
fn give_own_ids(library: &mut Library, others: &[Library]) {
    let stamp = now_millis();
    for (index, m) in library.macros.iter_mut().enumerate() {
        let used = others
            .iter()
            .any(|l| l.macros.iter().any(|other| other.id == m.id));
        if used {
            m.id = format!("macro-{stamp}-{index}");
        }
    }
}

fn effective_macro(state: &AppState, m: &MacroDef) -> MacroDef {
    state
        .overrides
        .lock()
        .map_or_else(|_| m.clone(), |o| local::applied(m, &o))
}

fn detect_providers(driver: &dyn PlatformDriver) -> Vec<Provider> {
    let running_clients = driver.running_sync_clients();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_default();
    #[cfg(target_os = "windows")]
    let candidates = vec![
        (
            "onedrive",
            "OneDrive",
            std::env::var_os("OneDrive")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("OneDrive")),
        ),
        ("dropbox", "Dropbox", home.join("Dropbox")),
        ("google_drive", "Google Drive", home.join("Google Drive")),
        ("mega", "MEGA", home.join("MEGA")),
    ];
    #[cfg(target_os = "macos")]
    let candidates = vec![
        (
            "onedrive",
            "OneDrive",
            cloud_storage_path(&home, "onedrive").unwrap_or_else(|| home.join("OneDrive")),
        ),
        (
            "dropbox",
            "Dropbox",
            cloud_storage_path(&home, "dropbox")
                .unwrap_or_else(|| home.join("Library/CloudStorage/Dropbox")),
        ),
        (
            "google_drive",
            "Google Drive",
            cloud_storage_path(&home, "googledrive")
                .unwrap_or_else(|| home.join("Library/CloudStorage/GoogleDrive")),
        ),
        (
            "mega",
            "MEGA",
            cloud_storage_path(&home, "mega").unwrap_or_else(|| home.join("MEGA")),
        ),
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let candidates = vec![
        ("onedrive", "OneDrive", home.join("OneDrive")),
        ("dropbox", "Dropbox", home.join("Dropbox")),
        ("google_drive", "Google Drive", home.join("Google Drive")),
        ("mega", "MEGA", home.join("MEGA")),
    ];
    candidates
        .into_iter()
        .map(|(id, label, path)| {
            let exists = path.is_dir();
            let writable = exists
                && fs::metadata(&path)
                    .map(|m| !m.permissions().readonly())
                    .unwrap_or(false);
            let running = running_clients.iter().any(|c| c == id);
            Provider {
                id: id.into(),
                label: label.into(),
                exists,
                running,
                writable,
                path: exists.then(|| path.to_string_lossy().into_owned()),
            }
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn cloud_storage_path(home: &Path, provider: &str) -> Option<PathBuf> {
    fs::read_dir(home.join("Library/CloudStorage"))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.to_lowercase().contains(provider))
                && path.is_dir()
        })
}

fn load_libraries_checked(root: &Path, location_label: &str) -> (Vec<Library>, Vec<LoadIssue>) {
    let mut libraries = Vec::new();
    let mut issues = Vec::new();
    if let Err(err) = fs::create_dir_all(root) {
        issues.push(LoadIssue {
            file_name: root.display().to_string(),
            location: location_label.into(),
            error: format!("Could not access folder: {err}"),
        });
        return (libraries, issues);
    }

    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) => {
            issues.push(LoadIssue {
                file_name: root.display().to_string(),
                location: location_label.into(),
                error: format!("Could not read folder: {err}"),
            });
            return (libraries, issues);
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("library.json")
            .to_string();
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(err) => {
                issues.push(LoadIssue {
                    file_name,
                    location: location_label.into(),
                    error: format!("Could not read file: {err}"),
                });
                continue;
            }
        };
        match serde_json::from_slice::<Library>(&bytes) {
            Ok(mut lib) => {
                for m in &mut lib.macros {
                    m.hotkey = normalize_hotkey(&m.hotkey);
                }
                libraries.push(lib);
            }
            Err(err) => {
                issues.push(LoadIssue {
                    file_name,
                    location: location_label.into(),
                    error: format!("This file is damaged and was left untouched: {err}"),
                });
            }
        }
    }

    libraries.sort_by_key(|a| a.name.to_lowercase());
    (libraries, issues)
}

fn starter_library() -> Library {
    Library {
        schema_version: CURRENT_SCHEMA_VERSION,
        id: "starter".into(),
        name: "Getting started".into(),
        author: Some("MacrosInSync".into()),
        version: Some("1.0.0".into()),
        updated_at_ms: Some(now_millis()),
        source: "local".into(),
        macros: vec![
            MacroDef {
                created_by: None,
                updated_by: None,
                disabled: false,
                id: "signoff".into(),
                name: "Email sign-off".into(),
                description: "Types a closing line for an email.".into(),
                hotkey: "Ctrl+Alt+S".into(),
                tags: vec!["email".into()],
                actions: vec![Action::TypeText {
                    text: "Best regards,".into(),
                }],
            },
            MacroDef {
                created_by: None,
                updated_by: None,
                disabled: false,
                id: "window-max".into(),
                name: "Maximize active window".into(),
                description: "Expand the active window to fill its current display.".into(),
                hotkey: "Ctrl+Alt+M".into(),
                tags: vec!["window".into()],
                actions: vec![Action::WindowAction {
                    action: "maximize".into(),
                }],
            },
            MacroDef {
                created_by: None,
                updated_by: None,
                disabled: false,
                id: "window-next".into(),
                name: "Move to next display".into(),
                description: "Move the active window onto the next connected monitor.".into(),
                hotkey: "Ctrl+Alt+Right".into(),
                tags: vec!["window".into(), "display".into()],
                actions: vec![Action::WindowAction {
                    action: "move_next_monitor".into(),
                }],
            },
        ],
    }
}

fn library_file_path(root: &Path, library_id: &str) -> PathBuf {
    root.join(format!("{library_id}.json"))
}

fn write_library(root: &Path, library: &Library) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = library_file_path(root, &library.id);
    let temp = path.with_extension("json.tmp");
    fs::write(
        &temp,
        serde_json::to_vec_pretty(library).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(temp, path).map_err(|e| e.to_string())
}

fn backup_library(root: &Path, library: &Library) -> Result<(), String> {
    let backup_dir = root.parent().unwrap_or(root).join("backups");
    fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;
    let path = backup_dir.join(format!("{}-{}.json", library.id, now_millis()));
    fs::write(
        path,
        serde_json::to_vec_pretty(library).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn write_state_library(state: &AppState, library: &Library) -> Result<(), String> {
    write_library(&state.root, library)
}

fn remove_state_library(state: &AppState, library_id: &str) -> Result<(), String> {
    let local_file = library_file_path(&state.root, library_id);
    if local_file.exists() {
        fs::remove_file(local_file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Reconciles with the sync folder, if one is configured and reachable. Must not
/// be called while holding the libraries lock.
fn sync_folder(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let Some(folder) = state.sync_path.lock().map_err(|e| e.to_string())?.clone() else {
        return Ok(());
    };
    if !folder.is_dir() || folder == state.root {
        return Ok(());
    }
    let _ = app.emit("sync-started", ());
    let (outcome, new_conflicts) = {
        let mut libraries = state.libraries.lock().map_err(|e| e.to_string())?;
        let before = build_sync_conflicts(&libraries).len();
        let outcome = sync::reconcile(&mut libraries, &state.root, &folder)?;
        (outcome, build_sync_conflicts(&libraries).len() > before)
    };
    *state.load_issues.lock().map_err(|e| e.to_string())? = outcome.issues;
    let now = now_millis();
    *state.last_sync_ms.lock().map_err(|e| e.to_string())? = Some(now);
    save_sync_config(
        &state.root,
        &SyncConfig {
            sync_path: Some(folder),
            last_sync_ms: Some(now),
        },
    )?;
    if let Ok(stats) = state.stats.lock() {
        sharing::publish(&state, &stats);
    }
    if outcome.local_changed {
        refresh_hotkeys(app);
    }
    if new_conflicts {
        send_notification(
            app,
            "Sync conflict",
            "A library changed on two computers. Open Libraries to choose which to keep.",
        );
    }
    Ok(())
}

/// Pushes a local change to the sync folder and tells the UI.
fn after_change(app: &AppHandle) {
    if let Err(error) = sync_folder(app) {
        let state = app.state::<AppState>();
        if let Ok(mut issues) = state.load_issues.lock() {
            issues.push(LoadIssue {
                file_name: "sync folder".into(),
                location: "sync".into(),
                error,
            });
        };
    }
    let _ = app.emit("macros-updated", ());
}

fn sync_config_path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("sync-folder.json")
}

fn load_sync_config(root: &Path) -> SyncConfig {
    let Ok(bytes) = fs::read(sync_config_path(root)) else {
        return SyncConfig::default();
    };
    if let Ok(cfg) = serde_json::from_slice::<SyncConfig>(&bytes) {
        return cfg;
    }
    // Backward compatibility with early PathBuf-only sync-folder.json files.
    if let Ok(path) = serde_json::from_slice::<PathBuf>(&bytes) {
        return SyncConfig {
            sync_path: Some(path),
            last_sync_ms: None,
        };
    }
    SyncConfig::default()
}

fn save_sync_config(root: &Path, config: &SyncConfig) -> Result<(), String> {
    let config_path = sync_config_path(root);
    let temporary = config_path.with_extension("json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(config).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    fs::rename(temporary, config_path).map_err(|error| error.to_string())
}

fn selected_provider_id(providers: &[Provider], sync_path: &Option<PathBuf>) -> Option<String> {
    let sync = sync_path.as_ref()?;
    providers
        .iter()
        .find(|p| {
            p.path
                .as_ref()
                .is_some_and(|pp| sync.starts_with(Path::new(pp)))
        })
        .map(|p| p.id.clone())
}

fn register_hotkey_safe(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let clean = normalize_hotkey(hotkey);
    let paused = app
        .try_state::<AppState>()
        .is_some_and(|state| preferences(&state).shortcuts_paused);
    if clean.is_empty() || paused {
        return Ok(());
    }
    app.global_shortcut()
        .register(clean.as_str())
        .map_err(|e| format!("Could not register shortcut '{clean}': {e}"))
}

/// Registers every macro shortcut from scratch: after a change or a sync, after
/// sleep or unlock, and when shortcuts are paused or resumed.
fn refresh_hotkeys(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(found) = state.libraries.lock().and_then(|libraries| {
        Ok(state
            .overrides
            .lock()
            .map(|overrides| local::bindings(&libraries, &overrides))
            .unwrap_or_else(|poisoned| local::bindings(&libraries, &poisoned.into_inner())))
    }) else {
        return;
    };

    if let Err(error) = app.global_shortcut().unregister_all() {
        eprintln!("MacrosInSync: could not release shortcuts: {error}");
    }
    let issue = |library_id: String, error: String| LoadIssue {
        file_name: format!("{library_id}.json"),
        location: "shortcut".into(),
        error,
    };
    let mut issues: Vec<LoadIssue> = found
        .clashes
        .into_iter()
        .map(|(library_id, error)| issue(library_id, error))
        .collect();
    issues.extend(found.bound.into_iter().filter_map(|(library_id, m)| {
        register_hotkey_safe(app, &m.hotkey)
            .err()
            .map(|error| issue(library_id, error))
    }));
    if let Ok(mut slot) = state.shortcut_issues.lock() {
        *slot = issues;
    };
}

fn snapshot(state: &AppState) -> Snapshot {
    let sync_path = state.sync_path.lock().ok().and_then(|p| p.clone());
    let last_sync_ms = state.last_sync_ms.lock().ok().and_then(|t| *t);
    let libraries = state
        .libraries
        .lock()
        .map(|x| x.clone())
        .unwrap_or_default();
    let mut load_issues = state
        .load_issues
        .lock()
        .map(|x| x.clone())
        .unwrap_or_default();
    if let Ok(issues) = state.shortcut_issues.lock() {
        load_issues.extend(issues.iter().cloned());
    }
    load_issues.extend(state.overrides_issue.iter().cloned());
    let preferences = preferences(state);
    let providers = detect_providers(state.driver.as_ref().as_ref());
    let selected_provider = selected_provider_id(&providers, &sync_path);
    let sync_path_available = sync_path.as_ref().is_some_and(|p| p.is_dir());
    let sync_error = sync_path.as_ref().and_then(|p| {
        (!p.is_dir()).then(|| {
            format!(
                "Configured sync folder '{}' is offline or unavailable. Local libraries remain preserved.",
                p.display()
            )
        })
    });
    let conflicts = build_sync_conflicts(&libraries);
    let permissions = state.driver.permissions_status();

    let status = if !permissions.accessibility {
        "Accessibility permission needed".into()
    } else if preferences.shortcuts_paused {
        "Shortcuts paused".into()
    } else if sync_error.is_some() {
        "Sync folder offline".into()
    } else if !conflicts.is_empty() {
        format!(
            "{} sync conflict{} need review",
            conflicts.len(),
            if conflicts.len() == 1 { "" } else { "s" }
        )
    } else if !load_issues.is_empty() {
        format!(
            "{} issue{} to check",
            load_issues.len(),
            if load_issues.len() == 1 { "" } else { "s" }
        )
    } else if sync_path.is_some() {
        "In Sync".into()
    } else {
        "Ready".into()
    };

    Snapshot {
        libraries,
        local: state
            .overrides
            .lock()
            .map(|o| o.clone())
            .unwrap_or_default(),
        providers,
        selected_provider,
        sync_path: sync_path.map(|p| p.to_string_lossy().into_owned()),
        sync_path_available,
        sync_error,
        last_sync_ms,
        conflicts,
        load_issues,
        permissions,
        status,
        launch_at_login: state.driver.login_item_status(),
        theme: preferences.theme.clone(),
        unbound_shortcuts: state
            .shortcut_issues
            .lock()
            .map_or(0, |issues| issues.len()),
        shortcuts_paused: preferences.shortcuts_paused,
        notifications_enabled: preferences.notifications_enabled,
        notification_permission: notify::permission(&state.app),
        achievement_notifications: preferences.achievement_notifications,
        check_updates: preferences.check_updates,
        install_updates: preferences.install_updates,
        tray_icon: tray_anim::known_style(&preferences.tray_icon).into(),
    }
}

fn execute_macro_def(driver: &dyn PlatformDriver, m: &MacroDef) -> Result<(), String> {
    validate_macro(m)?;
    if MACRO_RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Another macro is still running.".into());
    }
    let animation = tray_anim::running();
    let result = run_actions(driver, m);
    drop(animation);
    MACRO_RUNNING.store(false, Ordering::SeqCst);
    result
}

fn run_actions(driver: &dyn PlatformDriver, m: &MacroDef) -> Result<(), String> {
    let sends_keys = m
        .actions
        .iter()
        .any(|a| matches!(a, Action::TypeText { .. } | Action::KeyPress { .. }));
    if sends_keys {
        driver
            .wait_for_modifier_release()
            .map_err(|e| e.to_string())?;
    }
    for (idx, action) in m.actions.iter().enumerate() {
        let step_num = idx + 1;
        let step_res: Result<(), PlatformError> = match action {
            Action::TypeText { text } => driver.inject_text(text),
            Action::KeyPress { key } => parse_key_chord(key)
                .map_err(PlatformError::Failed)
                .and_then(|chord| driver.inject_key_chord(chord)),
            Action::Delay { milliseconds } => {
                thread::sleep(Duration::from_millis((*milliseconds).min(30_000)));
                Ok(())
            }
            Action::WindowAction { action } => WindowActionKind::parse(action)
                .ok_or_else(|| {
                    PlatformError::Failed(format!("Unsupported window action '{action}'"))
                })
                .and_then(|kind| driver.perform_window_action(kind)),
        };
        if let Err(err) = step_res {
            return Err(format!("Stopped at step {step_num:02} — {err}"));
        }
    }
    Ok(())
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    snapshot(&state)
}

#[tauri::command]
fn refresh_permissions(state: State<'_, AppState>) -> Snapshot {
    snapshot(&state)
}

/// Asks macOS for Accessibility, which lists the app and opens System Settings,
/// then shows the steps beside it and follows the window until access is on.
#[tauri::command]
fn open_permission_guide(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state
        .driver
        .request_permission("accessibility")
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    follow_permission_guide(app)?;
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

#[cfg(target_os = "macos")]
fn follow_permission_guide(app: AppHandle) -> Result<(), String> {
    use crate::platform::permission_panel;
    static FOLLOWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    app.run_on_main_thread(permission_panel::show)
        .map_err(|e| e.to_string())?;
    if FOLLOWING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return Ok(());
    }
    thread::spawn(move || {
        // Give the panel time to appear, then follow it for at most ten minutes.
        for _ in 0..1200 {
            thread::sleep(Duration::from_millis(500));
            if !permission_panel::is_open() {
                break;
            }
            let context = app.state::<AppState>().driver.permission_guide_context();
            let granted = context.accessibility;
            let _ = app.run_on_main_thread(move || permission_panel::update(&context));
            if granted {
                let _ = app.emit("macros-updated", ());
                thread::sleep(Duration::from_secs(3));
                break;
            }
        }
        let _ = app.run_on_main_thread(permission_panel::close);
        FOLLOWING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
fn open_permission_settings(
    kind: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if cfg!(target_os = "macos") && kind != "input_monitoring" {
        return open_permission_guide(app, state);
    }
    state
        .driver
        .open_permission_settings(&kind)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn request_permission(kind: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    state
        .driver
        .request_permission(&kind)
        .map_err(|e| e.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn create_library(
    name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Library name cannot be empty.".into());
    }
    let lib = Library {
        schema_version: CURRENT_SCHEMA_VERSION,
        id: slug("lib"),
        name: trimmed.to_string(),
        author: None,
        version: Some("1.0.0".into()),
        updated_at_ms: Some(now_millis()),
        macros: vec![],
        source: "local".into(),
    };
    write_state_library(&state, &lib)?;
    state.libraries.lock().map_err(|e| e.to_string())?.push(lib);
    after_change(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
fn rename_library(
    library_id: String,
    name: String,
    file_name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Library name cannot be empty.".into());
    }
    let new_id = file_name.trim().trim_end_matches(".json").to_string();
    // A sync copy goes away once its conflict is resolved, and it needs the
    // original's file name until then.
    let incoming = format!("{library_id}-incoming");
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    if library_id.ends_with("-incoming") || libs.iter().any(|l| l.id == incoming) {
        return Err("Resolve the conflict before renaming this library.".into());
    }
    let position = libs
        .iter()
        .position(|l| l.id == library_id)
        .ok_or("Library not found.")?;
    if new_id != library_id {
        if !is_file_safe_id(&new_id) {
            return Err("A file name can use letters, numbers, - and _ (up to 64).".into());
        }
        // macOS and Windows treat "Work" and "work" as the same file.
        let in_folder = state
            .sync_path
            .lock()
            .map_err(|e| e.to_string())?
            .as_ref()
            .is_some_and(|folder| library_file_path(folder, &new_id).exists());
        if in_folder || libs.iter().any(|l| l.id.eq_ignore_ascii_case(&new_id)) {
            return Err(format!(
                "'{new_id}.json' is already used (a change of capitals only is not possible)."
            ));
        }
    }
    let mut library = libs[position].clone();
    library.id = new_id.clone();
    library.name = name.to_string();
    library.updated_at_ms = Some(now_millis());
    write_state_library(&state, &library)?;
    if new_id != library_id {
        // Sync sees the old file gone and the new one added.
        remove_state_library(&state, &library_id)?;
    }
    libs[position] = library;
    drop(libs);
    after_change(&app);
    refresh_hotkeys(&app);
    Ok(snapshot(&state))
}

/// Keeps a copy of a library that is about to be deleted.
fn back_up_library(root: &Path, library: &Library) -> Result<(), String> {
    let folder = root.parent().unwrap_or(root).join("backups");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let file = folder.join(format!("deleted-{}-{}.json", library.id, now_millis()));
    let bytes = serde_json::to_vec_pretty(library).map_err(|e| e.to_string())?;
    fs::write(file, bytes).map_err(|e| format!("Could not back up the library: {e}"))
}

#[tauri::command]
fn delete_library(
    library_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let Some(pos) = libs.iter().position(|l| l.id == library_id) else {
        return Err("Library not found.".into());
    };
    back_up_library(&state.root, &libs[pos])?;
    let removed = libs.remove(pos);
    // Never leave none: an emptied sync folder is refilled by the other
    // computers, which would bring the deleted library back.
    if !libs.iter().any(|l| !l.id.ends_with("-incoming")) {
        let empty = Library {
            schema_version: CURRENT_SCHEMA_VERSION,
            id: slug("lib"),
            name: "My Macros".into(),
            author: None,
            version: Some("1.0.0".into()),
            updated_at_ms: Some(now_millis()),
            macros: vec![],
            source: "local".into(),
        };
        write_state_library(&state, &empty)?;
        libs.push(empty);
    }
    update_overrides(&state, |o| {
        for m in &removed.macros {
            // A sync copy shares its ids with the library that stays.
            if !libs
                .iter()
                .any(|l| l.macros.iter().any(|kept| kept.id == m.id))
            {
                o.remove(&m.id);
            }
        }
    })?;
    drop(libs);
    // Deleting a sync copy means keeping the local library.
    if let Some(local_id) = removed.id.strip_suffix("-incoming") {
        if let Some(folder) = state.sync_path.lock().map_err(|e| e.to_string())?.as_ref() {
            sync::record_resolution(&state.root, folder, local_id, &removed)?;
        }
    }
    remove_state_library(&state, &removed.id)?;
    after_change(&app);
    refresh_hotkeys(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn save_macro(
    library_id: String,
    macro_id: Option<String>,
    name: String,
    description: String,
    hotkey: String,
    local_hotkey: Option<String>,
    tags: Vec<String>,
    actions: Vec<Action>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let normalized_hotkey = normalize_hotkey(&hotkey);
    let clean_tags: Vec<String> = tags
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();

    let new_id = macro_id
        .as_ref()
        .filter(|id| !id.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| slug("macro"));

    let candidate = MacroDef {
        id: new_id.clone(),
        name: name.trim().to_string(),
        description: description.trim().to_string(),
        hotkey: normalized_hotkey.clone(),
        tags: clean_tags,
        actions,
        disabled: false,
        created_by: None,
        updated_by: None,
    };
    let mut candidate = candidate;
    validate_macro(&candidate)?;

    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let found = macro_id.as_deref().and_then(|id| {
        libs.iter()
            .flat_map(|l| l.macros.iter().map(move |m| (l.id.clone(), m)))
            .find(|(_, m)| m.id == id)
            .map(|(library, m)| (library, m.clone()))
    });
    let previous_hotkey = found.as_ref().map_or("", |(_, m)| m.hotkey.as_str());
    let previous_here = found
        .as_ref()
        .map(|(_, m)| effective_macro(&state, m))
        .unwrap_or_default();
    let own_hotkey = local_hotkey.map(|h| normalize_hotkey(&h));
    let here = own_hotkey.clone().unwrap_or(normalized_hotkey.clone());
    let taken = |libraries: &[Library], hotkey: &str| {
        find_hotkey_conflict(libraries, hotkey, macro_id.as_deref()).map(|other| {
            format!(
                "Shortcut '{hotkey}' is already assigned to '{}'.",
                other.name
            )
        })
    };
    if here != previous_here.hotkey {
        if let Some(error) = taken(&effective(&state, &libs), &here) {
            return Err(error);
        }
    }
    if normalized_hotkey != previous_hotkey {
        if let Some(error) = taken(&libs, &normalized_hotkey) {
            return Err(error);
        }
    }
    candidate.disabled = found.as_ref().is_some_and(|(_, m)| m.disabled);

    if macro_id.is_some() && !libs.iter().any(|l| l.id == library_id) {
        return Err("Target library not found.".into());
    }

    // A change that only concerns this computer must not touch the library.
    if let Some((library, previous)) = &found {
        let mut unchanged = candidate.clone();
        unchanged.created_by = previous.created_by.clone();
        unchanged.updated_by = previous.updated_by.clone();
        if library == &library_id && &unchanged == previous {
            if here != previous_here.hotkey && !previous_here.disabled {
                register_hotkey_safe(&app, &here)?;
            }
            update_overrides(&state, |o| {
                local::set_hotkey(o, &new_id, &normalized_hotkey, own_hotkey)
            })?;
            drop(libs);
            refresh_hotkeys(&app);
            let _ = app.emit("macros-updated", ());
            return Ok(snapshot(&state));
        }
    }
    // Refused by the system: say so before anything is saved.
    if here != previous_here.hotkey && !previous_here.disabled {
        register_hotkey_safe(&app, &here)?;
    }

    let device = state.driver.device_name();
    let previous = macro_id.as_deref().and_then(|id| {
        libs.iter()
            .flat_map(|l| l.macros.iter())
            .find(|m| m.id == id)
    });
    match previous {
        Some(previous) => {
            candidate.created_by = previous.created_by.clone();
            candidate.updated_by = Some(device);
        }
        None => candidate.created_by = Some(device),
    }

    if let Some(existing_id) = macro_id.as_deref().filter(|id| !id.is_empty()) {
        // Move or update in target library.
        let mut found = false;
        let mut source_lib_idx = None;
        for (idx, lib) in libs.iter_mut().enumerate() {
            if let Some(pos) = lib.macros.iter().position(|m| m.id == existing_id) {
                found = true;
                if lib.id == library_id {
                    lib.macros[pos] = candidate.clone();
                    lib.updated_at_ms = Some(now_millis());
                } else {
                    lib.macros.remove(pos);
                    lib.updated_at_ms = Some(now_millis());
                    source_lib_idx = Some(idx);
                }
                break;
            }
        }
        if !found {
            return Err("Macro not found.".into());
        }
        if let Some(src_idx) = source_lib_idx {
            if let Some(target_lib) = libs.iter_mut().find(|l| l.id == library_id) {
                target_lib.macros.push(candidate.clone());
                target_lib.updated_at_ms = Some(now_millis());
            } else {
                return Err("Target library not found.".into());
            }
            let src_clone = libs[src_idx].clone();
            write_state_library(&state, &src_clone)?;
        }
    } else {
        if libs.is_empty() {
            libs.push(Library {
                schema_version: CURRENT_SCHEMA_VERSION,
                id: "personal".into(),
                name: "Personal".into(),
                author: None,
                version: Some("1.0.0".into()),
                updated_at_ms: Some(now_millis()),
                macros: vec![],
                source: "local".into(),
            });
        }
        let position = libs.iter().position(|l| l.id == library_id).unwrap_or(0);
        let target_lib = libs.get_mut(position).ok_or("No library available")?;
        target_lib.macros.push(candidate.clone());
        target_lib.updated_at_ms = Some(now_millis());
    }

    for lib in libs.iter() {
        write_state_library(&state, lib)?;
    }
    update_overrides(&state, |o| {
        local::set_hotkey(o, &new_id, &normalized_hotkey, own_hotkey)
    })?;
    drop(libs);
    after_change(&app);
    refresh_hotkeys(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
fn create_macro(
    name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let default_lib_id = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .first()
        .map(|l| l.id.clone())
        .unwrap_or_else(|| "personal".into());
    save_macro(
        default_lib_id,
        None,
        name,
        String::new(),
        String::new(),
        None,
        vec![],
        vec![],
        app,
        state,
    )
}

/// Switches a macro's shortcut and panel entry on or off, on this computer only.
#[tauri::command]
fn set_macro_enabled(
    macro_id: String,
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let shared = libs
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .ok_or("Macro not found.")?;
    update_overrides(&state, |o| local::set_enabled(o, shared, enabled))?;
    drop(libs);
    refresh_hotkeys(&app);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

/// Adds a copy below the original, without its shortcut.
#[tauri::command]
fn duplicate_macro(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let library = libs
        .iter_mut()
        .find(|l| l.macros.iter().any(|m| m.id == macro_id))
        .ok_or("Macro not found.")?;
    let position = library
        .macros
        .iter()
        .position(|m| m.id == macro_id)
        .ok_or("Macro not found.")?;
    let mut copy = library.macros[position].clone();
    copy.id = slug("macro");
    copy.name = format!("{} copy", copy.name);
    copy.hotkey.clear();
    copy.disabled = false;
    copy.created_by = Some(state.driver.device_name());
    copy.updated_by = None;
    validate_macro(&copy)?;
    library.macros.insert(position + 1, copy);
    library.updated_at_ms = Some(now_millis());
    write_state_library(&state, library)?;
    drop(libs);
    after_change(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
fn delete_macro(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    for l in libs.iter_mut() {
        let before = l.macros.len();
        l.macros.retain(|m| m.id != macro_id);
        if l.macros.len() != before {
            l.updated_at_ms = Some(now_millis());
        }
        write_state_library(&state, l)?;
    }
    update_overrides(&state, |o| {
        o.remove(&macro_id);
    })?;
    drop(libs);
    after_change(&app);
    refresh_hotkeys(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
fn append_text_action(
    macro_id: String,
    text: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let action = Action::TypeText { text };
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let lib = libs
        .iter_mut()
        .find(|l| l.macros.iter().any(|m| m.id == macro_id))
        .ok_or("Macro not found")?;
    let m = lib
        .macros
        .iter_mut()
        .find(|m| m.id == macro_id)
        .ok_or("Macro not found")?;
    let mut updated = m.clone();
    updated.actions.push(action);
    updated.updated_by = Some(state.driver.device_name());
    validate_macro(&updated)?;
    *m = updated;
    lib.updated_at_ms = Some(now_millis());
    write_state_library(&state, lib)?;
    drop(libs);
    after_change(&app);
    Ok(snapshot(&state))
}

/// Counts a run and shares the counts through the sync folder.
fn record_run(app: &AppHandle, m: &MacroDef, ok: bool) {
    let state = app.state::<AppState>();
    let Ok(mut stats) = state.stats.lock() else {
        return;
    };
    stats.record(m, ok, now_millis());
    if let Err(error) = stats::save(&state.root, &stats) {
        eprintln!("MacrosInSync: could not save statistics: {error}");
    }
    sharing::publish(&state, &stats);
    update_tooltip(app, &stats);
    let _ = app.emit("stats-updated", ());
    drop(stats);
    achievements::check_later(app, ok);
}

/// The Windows notification area shows the tooltip on hover.
fn update_tooltip(app: &AppHandle, stats: &stats::DeviceStats) {
    #[cfg(windows)]
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let since = (now_millis() / 3_600_000).saturating_sub(23);
        let runs: u64 = stats
            .hours
            .range(since..)
            .flat_map(|(_, counts)| counts.values())
            .map(|count| count.runs)
            .sum();
        let _ = tray.set_tooltip(Some(format!("MacrosInSync: {runs} runs in 24 h")));
    }
    #[cfg(not(windows))]
    let _ = (app, stats);
}

/// Types a macro picked in the panel into the app that was in use before it.
#[tauri::command]
async fn panel_run(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
    panel_state: State<'_, panel::PanelState>,
) -> Result<(), String> {
    let m = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .cloned()
        .ok_or("Macro not found")?;
    panel::hide(&app);
    // Never type unless the other app has the keyboard again.
    let focused = panel_state
        .target()
        .is_some_and(|target| state.driver.focus(target));
    let result = if focused {
        thread::sleep(Duration::from_millis(150));
        let result = execute_macro_def(state.driver.as_ref().as_ref(), &m);
        record_run(&app, &m, result.is_ok());
        result
    } else {
        Err("Could not return to the app you were using.".into())
    };
    if let Err(error) = &result {
        send_notification(&app, &format!("Macro '{}' did not run", m.name), error);
    }
    result
}

#[tauri::command]
fn panel_navigate(tab: String, app: AppHandle) {
    panel::hide(&app);
    restore_window_logged(&app, "main", "panel");
    if !tab.is_empty() {
        let _ = app.emit("navigate-tab", tab);
    }
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    panel::hide(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[derive(Serialize)]
struct StatsReport {
    device_id: String,
    devices: Vec<stats::DeviceStats>,
}

#[tauri::command]
async fn get_stats(state: State<'_, AppState>) -> Result<StatsReport, String> {
    let own = state.stats.lock().map_err(|e| e.to_string())?.clone();
    let folder = state.sync_path.lock().map_err(|e| e.to_string())?.clone();
    let key = state.sharing.stats_key();
    let mut devices = folder.map_or_else(Vec::new, |f| {
        sync::group_stats(&f, &own.device_id, key.as_ref())
    });
    let device_id = own.device_id.clone();
    devices.insert(0, own);
    Ok(StatsReport { device_id, devices })
}

#[tauri::command]
async fn run_macro(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let m = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .cloned()
        .ok_or("Macro not found")?;
    let result = execute_macro_def(state.driver.as_ref().as_ref(), &m);
    record_run(&app, &m, result.is_ok());
    result?;
    Ok(format!("Ran '{}'", m.name))
}

#[tauri::command]
async fn export_macro(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let m = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .cloned()
        .ok_or("Macro not found")?;
    // A shared file should not name the owner's computers.
    let m = MacroDef {
        disabled: false,
        created_by: None,
        updated_by: None,
        ..m
    };
    if let Some(file) = app
        .dialog()
        .file()
        .set_file_name(format!("{}.macro.json", m.name.replace(' ', "-")))
        .blocking_save_file()
    {
        let path = file.into_path().map_err(|e| e.to_string())?;
        fs::write(
            path,
            serde_json::to_vec_pretty(&m).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn apply_sync_folder(
    target: PathBuf,
    app: &AppHandle,
    state: &AppState,
) -> Result<Snapshot, String> {
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    save_sync_config(
        &state.root,
        &SyncConfig {
            sync_path: Some(target.clone()),
            last_sync_ms: None,
        },
    )?;
    *state.sync_path.lock().map_err(|e| e.to_string())? = Some(target);
    sync_folder(app)?;
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(state))
}

#[tauri::command]
async fn choose_sync_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Choose a cloud sync folder")
        .blocking_pick_folder();
    if let Some(p) = picked {
        let path = p.into_path().map_err(|e| e.to_string())?;
        let target = path.join("MacrosInSync");
        return apply_sync_folder(target, &app, &state);
    }
    Ok(snapshot(&state))
}

#[tauri::command]
fn select_sync_provider(
    provider_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let p = detect_providers(state.driver.as_ref().as_ref())
        .into_iter()
        .find(|p| p.id == provider_id && p.exists)
        .ok_or("Provider folder was not detected")?;
    let target = PathBuf::from(p.path.unwrap()).join("MacrosInSync");
    apply_sync_folder(target, &app, &state)
}

#[tauri::command]
fn clear_sync_folder(app: AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    save_sync_config(
        &state.root,
        &SyncConfig {
            sync_path: None,
            last_sync_ms: None,
        },
    )?;
    *state.sync_path.lock().map_err(|e| e.to_string())? = None;
    *state.last_sync_ms.lock().map_err(|e| e.to_string())? = None;
    sync::clear_base(&state.root);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

#[tauri::command]
fn sync_now(app: AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let Some(path) = state.sync_path.lock().map_err(|e| e.to_string())?.clone() else {
        return Err("Choose a sync folder first.".into());
    };
    if !path.is_dir() {
        return Err(format!(
            "Sync folder '{}' is unavailable. Check that your sync client folder exists.",
            path.display()
        ));
    }
    apply_sync_folder(path, &app, &state)
}

#[tauri::command]
fn resolve_sync_conflict(
    local_id: String,
    incoming_id: String,
    strategy: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let local_idx = libs
        .iter()
        .position(|l| l.id == local_id)
        .ok_or("Local library not found")?;
    let incoming_idx = libs
        .iter()
        .position(|l| l.id == incoming_id)
        .ok_or("Sync copy library not found")?;

    let local_clone = libs[local_idx].clone();
    let incoming_clone = libs[incoming_idx].clone();
    backup_library(&state.root, &local_clone)?;
    backup_library(&state.root, &incoming_clone)?;
    if let Some(folder) = state.sync_path.lock().map_err(|e| e.to_string())?.as_ref() {
        sync::record_resolution(&state.root, folder, &local_id, &incoming_clone)?;
    }

    match strategy.as_str() {
        "keep_local" => {
            libs.remove(incoming_idx);
            drop(libs);
            remove_state_library(&state, &incoming_id)?;
        }
        "promote_sync_copy" => {
            let mut promoted = incoming_clone;
            promoted.id = local_clone.id.clone();
            promoted.name = local_clone.name.clone();
            promoted.source = "local".into();
            promoted.updated_at_ms = Some(now_millis());
            libs[local_idx] = promoted.clone();
            libs.remove(incoming_idx);
            drop(libs);
            write_state_library(&state, &promoted)?;
            remove_state_library(&state, &incoming_id)?;
        }
        "keep_both" => {
            let mut kept = incoming_clone;
            kept.id = slug("lib");
            kept.source = "local".into();
            kept.updated_at_ms = Some(now_millis());
            // Strip colliding hotkeys from the preserved copy.
            libs.remove(incoming_idx);
            give_own_ids(&mut kept, &libs);
            let existing_snapshot = effective(&state, &libs);
            for m in &mut kept.macros {
                if find_hotkey_conflict(&existing_snapshot, &m.hotkey, None).is_some() {
                    m.hotkey.clear();
                }
            }
            libs.push(kept.clone());
            drop(libs);
            write_state_library(&state, &kept)?;
            remove_state_library(&state, &incoming_id)?;
        }
        other => return Err(format!("Unknown conflict resolution strategy '{other}'")),
    }

    refresh_hotkeys(&app);

    after_change(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
async fn export_library(
    library_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut lib = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|l| l.id == library_id)
        .cloned()
        .ok_or("Library not found")?;
    // A shared file should not name the owner's computers.
    for m in &mut lib.macros {
        m.created_by = None;
        m.updated_by = None;
    }
    if let Some(file) = app
        .dialog()
        .file()
        .set_file_name(format!("{}.macrolib.json", lib.name.replace(' ', "-")))
        .blocking_save_file()
    {
        let path = file.into_path().map_err(|e| e.to_string())?;
        fs::write(
            path,
            serde_json::to_vec_pretty(&lib).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn inspect_import_file(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportPreview>, String> {
    let Some(file) = app
        .dialog()
        .file()
        .add_filter("Macro library", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("library.json")
        .to_string();
    let file_path = path.to_string_lossy().into_owned();
    let meta = fs::metadata(&path).map_err(|e| format!("Could not inspect file: {e}"))?;
    if meta.len() as usize > MAX_IMPORT_BYTES {
        return Ok(Some(ImportPreview {
            file_name,
            file_path,
            valid: false,
            parse_error: Some(format!(
                "File exceeds the {MAX_IMPORT_BYTES}-byte import safety limit."
            )),
            library: None,
            collisions: vec![],
            unsupported_actions: vec![],
        }));
    }
    let bytes = fs::read(&path).map_err(|e| format!("Could not read file: {e}"))?;
    let existing = effective(&state, &state.libraries.lock().map_err(|e| e.to_string())?);
    Ok(Some(inspect_raw_library_json(
        &bytes, file_name, file_path, &existing,
    )))
}

#[tauri::command]
fn confirm_import_library(
    file_path: String,
    strip_conflicting_hotkeys: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let path = PathBuf::from(&file_path);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("library.json")
        .to_string();
    let bytes = fs::read(&path).map_err(|e| format!("Could not read '{file_name}': {e}"))?;
    let existing = state.libraries.lock().map_err(|e| e.to_string())?.clone();
    let preview = inspect_raw_library_json(&bytes, file_name, file_path, &existing);
    if !preview.valid {
        return Err(preview
            .parse_error
            .unwrap_or_else(|| "Library failed validation.".into()));
    }
    let mut lib = preview.library.ok_or("No library parsed")?;
    // The id becomes a file name, so one from a file is not trusted.
    if !is_file_safe_id(&lib.id) || existing.iter().any(|l| l.id.eq_ignore_ascii_case(&lib.id)) {
        lib.id = slug("imported");
    }
    lib.source = "imported".into();
    lib.updated_at_ms = Some(now_millis());

    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    give_own_ids(&mut lib, &libs);
    let here = effective(&state, &libs);
    for m in &mut lib.macros {
        if m.hotkey.is_empty() {
            continue;
        }
        let collides = find_hotkey_conflict(&here, &m.hotkey, None).is_some();
        if collides {
            if strip_conflicting_hotkeys {
                m.hotkey.clear();
            } else {
                return Err(format!(
                    "Shortcut collision on '{}' ({}). Choose to import with colliding shortcuts unbound.",
                    m.name, m.hotkey
                ));
            }
        } else if register_hotkey_safe(&app, &m.hotkey).is_err() && strip_conflicting_hotkeys {
            m.hotkey.clear();
        }
    }

    write_state_library(&state, &lib)?;
    libs.push(lib);
    drop(libs);
    after_change(&app);
    // Registers only what is switched on.
    refresh_hotkeys(&app);
    Ok(snapshot(&state))
}

#[tauri::command]
async fn import_library(app: AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    if let Some(preview) = inspect_import_file(app.clone(), state.clone()).await? {
        if !preview.valid {
            return Err(preview
                .parse_error
                .unwrap_or_else(|| "Invalid library file".into()));
        }
        return confirm_import_library(preview.file_path, true, app, state);
    }
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_launch_at_login(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let result = state.driver.set_launch_at_login(enabled);
    refresh_tray(&app);
    result.map_err(|e| e.to_string())?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn open_login_items(state: State<'_, AppState>) -> Result<(), String> {
    state.driver.open_login_items().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_shortcuts_paused(
    paused: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    update_preferences(&state, |p| p.shortcuts_paused = paused)?;
    refresh_hotkeys(&app);
    refresh_tray(&app);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_notifications_enabled(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    update_preferences(&state, |p| p.notifications_enabled = enabled)?;
    if enabled {
        notify::request(&app);
    }
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_achievement_notifications(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    update_preferences(&state, |p| p.achievement_notifications = enabled)?;
    if enabled {
        notify::request(&app);
    }
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_theme(theme: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    if !THEMES.contains(&theme.as_str()) {
        return Err(format!("Unknown theme '{theme}'"));
    }
    update_preferences(&state, |p| p.theme = theme)?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_tray_icon(style: String, state: State<'_, AppState>) -> Result<Snapshot, String> {
    if !tray_anim::is_style(&style) {
        return Err(format!("Unknown tray icon '{style}'"));
    }
    update_preferences(&state, |p| p.tray_icon = style.clone())?;
    tray_anim::select(&style);
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_update_settings(
    check: bool,
    install: bool,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    update_preferences(&state, |p| {
        p.check_updates = check;
        p.install_updates = install;
    })?;
    Ok(snapshot(&state))
}

#[tauri::command]
fn get_update_status(app: AppHandle, updates: State<'_, update::Updates>) -> update::UpdateStatus {
    updates.status(&app)
}

#[tauri::command]
async fn check_for_updates(app: AppHandle) {
    update::check(app, true).await;
}

#[tauri::command]
async fn install_update(app: AppHandle) {
    update::apply(app).await;
}

/// Makes the tray's check marks match what is actually in effect.
fn refresh_tray(app: &AppHandle) {
    let (Some(items), Some(state)) = (app.try_state::<TrayItems>(), app.try_state::<AppState>())
    else {
        return;
    };
    let at_login = state.driver.login_item_status() == LoginItemStatus::On;
    if let Err(error) = items.launch_at_login.set_checked(at_login).and_then(|()| {
        items
            .pause_shortcuts
            .set_checked(preferences(&state).shortcuts_paused)
    }) {
        eprintln!("MacrosInSync: could not update the tray menu: {error}");
    }
}

/// The Dock icon is shown only while the window is.
fn show_in_dock(app: &AppHandle, visible: bool) {
    #[cfg(target_os = "macos")]
    if let Err(error) = app.set_dock_visibility(visible) {
        eprintln!("MacrosInSync: could not change Dock visibility: {error}");
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, visible);
}

fn restore_window(app: &AppHandle, label: &str) -> Result<(), String> {
    let win = app
        .get_webview_window(label)
        .ok_or_else(|| format!("window '{label}' is not registered"))?;
    let mut errors = Vec::new();
    show_in_dock(app, true);

    #[cfg(target_os = "macos")]
    if let Err(error) = app.show() {
        errors.push(format!("unhide app: {error}"));
    }
    if let Err(error) = win.unminimize() {
        errors.push(format!("unminimize: {error}"));
    }
    if let Err(error) = win.show() {
        errors.push(format!("show: {error}"));
    }
    if let Err(error) = win.set_focus() {
        errors.push(format!("focus: {error}"));
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn restore_window_logged(app: &AppHandle, label: &str, source: &str) {
    if let Err(error) = restore_window(app, label) {
        eprintln!("MacrosInSync: failed to restore {label} window from {source}: {error}");
    }
}

fn dir_fingerprint(dir: &Path) -> BTreeMap<String, (u64, u128)> {
    let mut map = BTreeMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        map.insert(name.to_string(), (meta.len(), mtime));
    }
    map
}

/// Watches the sync folder, and restores what sleep or a screen lock can drop.
fn start_watcher(app: AppHandle) {
    const TICK: Duration = Duration::from_secs(4);
    // Other computers and teammates are picked up about every five minutes.
    const ACHIEVEMENT_TICKS: u32 = 75;
    let _ = thread::Builder::new()
        .name("macros-watcher".into())
        .spawn(move || {
            let mut last_path: Option<PathBuf> = None;
            let mut last_available = true;
            let mut last_fp: BTreeMap<String, (u64, u128)> = BTreeMap::new();
            let mut last_tick = SystemTime::now();
            let mut was_locked = false;
            let mut was_permitted = app
                .state::<AppState>()
                .driver
                .permissions_status()
                .accessibility;

            let mut ticks = 0;

            loop {
                thread::sleep(TICK);
                let state = app.state::<AppState>();

                if ticks % ACHIEVEMENT_TICKS == 0 {
                    achievements::check_later(&app, false);
                }
                ticks = (ticks + 1) % ACHIEVEMENT_TICKS;

                // A tick far later than asked means the computer slept.
                let now = SystemTime::now();
                let slept = now
                    .duration_since(last_tick)
                    .is_ok_and(|gap| gap > TICK * 4);
                last_tick = now;
                let locked = state.driver.session_locked();
                if !locked && (slept || was_locked) {
                    refresh_hotkeys(&app);
                    let _ = app.emit("macros-updated", ());
                }
                was_locked = locked;

                let permitted = state.driver.permissions_status().accessibility;
                if was_permitted && !permitted {
                    send_notification(
                        &app,
                        "Accessibility permission lost",
                        "Macros cannot type until it is granted again in System Settings.",
                    );
                    let _ = app.emit("macros-updated", ());
                }
                was_permitted = permitted;

                let current_path = state.sync_path.lock().ok().and_then(|p| p.clone());
                let Some(path) = current_path else {
                    last_path = None;
                    last_available = true;
                    last_fp.clear();
                    continue;
                };

                let available = path.is_dir();
                if last_path.as_ref() != Some(&path) {
                    last_path = Some(path.clone());
                    last_available = available;
                    last_fp = if available {
                        dir_fingerprint(&path)
                    } else {
                        BTreeMap::new()
                    };
                    continue;
                }

                if !available {
                    if last_available {
                        last_available = false;
                        let _ = app.emit("macros-updated", ());
                    }
                    continue;
                }

                if !last_available || dir_fingerprint(&path) != last_fp {
                    last_available = true;
                    after_change(&app);
                    // Taken afterwards so that our own writes do not retrigger.
                    last_fp = dir_fingerprint(&path);
                }
            }
        });
}

pub fn run() {
    let driver = Arc::new(native_driver());

    let builder = tauri::Builder::default()
        // First, so that a second copy hands over before doing anything.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            restore_window_logged(app, "main", "second launch");
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default());
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_notification::init());

    let app = builder
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let pressed = normalize_hotkey(&shortcut.to_string());
                    let _ = app.emit("run-hotkey", pressed.clone());
                    let target_shortcut = *shortcut;
                    let app_handle = app.clone();
                    thread::spawn(move || {
                        let state = app_handle.state::<AppState>();
                        let matched = state.libraries.lock().ok().and_then(|libs| {
                            let overrides = state.overrides.lock().ok()?;
                            local::bindings(&libs, &overrides)
                                .bound
                                .into_iter()
                                .map(|(_, m)| m)
                                .find(|m| {
                                    m.hotkey
                                        .parse::<Shortcut>()
                                        .ok()
                                        .is_some_and(|parsed| parsed == target_shortcut)
                                        || normalize_hotkey(&m.hotkey)
                                            .eq_ignore_ascii_case(&pressed)
                                })
                        });
                        if let Some(macro_def) = matched {
                            let res = execute_macro_def(state.driver.as_ref().as_ref(), &macro_def);
                            record_run(&app_handle, &macro_def, res.is_ok());
                            let payload = match res {
                                Ok(()) => MacroRunEvent {
                                    macro_id: macro_def.id.clone(),
                                    name: macro_def.name.clone(),
                                    ok: true,
                                    // The saved form ("Ctrl+1"), not the system's key codes.
                                    message: format!(
                                        "Ran '{}' via {}",
                                        macro_def.name,
                                        macro_def.hotkey.replace("Numpad", "Num ")
                                    ),
                                },
                                Err(err) => MacroRunEvent {
                                    macro_id: macro_def.id.clone(),
                                    name: macro_def.name.clone(),
                                    ok: false,
                                    message: err,
                                },
                            };
                            let in_view = app_handle
                                .get_webview_window("main")
                                .is_some_and(|w| w.is_focused().unwrap_or(false));
                            if !payload.ok && !in_view {
                                send_notification(
                                    &app_handle,
                                    &format!("Macro '{}' did not run", payload.name),
                                    &payload.message,
                                );
                            }
                            let _ = app_handle.emit("macro-executed", payload);
                        }
                    });
                })
                .build(),
        )
        .manage(panel::PanelState::default())
        .on_window_event(|window, event| {
            if window.label() == panel::PANEL_WINDOW {
                if let WindowEvent::Focused(false) = event {
                    panel::hide(window.app_handle());
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Err(error) = window.hide() {
                    eprintln!("MacrosInSync: failed to hide the window: {error}");
                }
                if window.label() == "main" {
                    show_in_dock(window.app_handle(), false);
                }
            }
        })
        .setup(move |app| {
            let root = app.path().app_data_dir()?.join("libraries");
            let sync_cfg = load_sync_config(&root);
            let driver_name = driver.device_name();
            // Read now: the launch event is gone once setup returns.
            let at_login = driver.launched_at_login();
            let (mut libraries, load_issues) = load_libraries_checked(&root, "local");

            if libraries.is_empty() && load_issues.is_empty() {
                let starter = starter_library();
                if write_library(&root, &starter).is_ok() {
                    libraries.push(starter);
                }
            }

            let saved: Preferences = fs::read(preferences_path(&root))
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default();

            let device_stats = stats::load(&root, &driver_name);
            let (overrides, overrides_error) = local::load(&root);
            let overrides_issue = overrides_error.map(|error| LoadIssue {
                file_name: "macro-overrides.json".into(),
                location: "local".into(),
                error,
            });
            let sharing = sharing::Sharing::load(&root);
            let achievements = achievements::Record::load(&root);
            app.manage(AppState {
                libraries: Mutex::new(libraries),
                load_issues: Mutex::new(load_issues),
                root,
                sync_path: Mutex::new(sync_cfg.sync_path),
                last_sync_ms: Mutex::new(sync_cfg.last_sync_ms),
                driver: Arc::clone(&driver),
                app: app.handle().clone(),
                preferences: Mutex::new(saved.clone()),
                stats: Mutex::new(device_stats),
                shortcut_issues: Mutex::new(Vec::new()),
                overrides: Mutex::new(overrides),
                overrides_issue,
                sharing,
                achievements: Mutex::new(achievements),
            });
            after_change(app.handle());
            refresh_hotkeys(app.handle());
            sharing::load_keys(app.handle().clone());
            driver.prevent_app_nap();
            #[cfg(target_os = "macos")]
            if let Some(window) = app.get_webview_window(panel::PANEL_WINDOW) {
                panel::prepare(&window);
            }

            // Native system tray / menu bar item so global hotkeys & folder sync stay active.
            let open_item =
                MenuItem::with_id(app, "open_workspace", "Open Workspace", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(app, "sync_now", "Sync Now", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(
                app,
                "open_settings",
                "Settings...",
                true,
                Some("CmdOrCtrl+,"),
            )?;
            let login_item = CheckMenuItem::with_id(
                app,
                "launch_at_login",
                "Launch at Login",
                true,
                driver.login_item_status() == LoginItemStatus::On,
                None::<&str>,
            )?;
            let pause_item = CheckMenuItem::with_id(
                app,
                "pause_shortcuts",
                "Pause Shortcuts",
                true,
                saved.shortcuts_paused,
                None::<&str>,
            )?;
            let update_item = MenuItem::with_id(
                app,
                "check_updates",
                "Check for Updates...",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Quit MacrosInSync", true, Some("CmdOrCtrl+Q"))?;

            let tray_menu = Menu::with_items(
                app,
                &[
                    &open_item,
                    &sync_item,
                    &pause_item,
                    &login_item,
                    &settings_item,
                    &update_item,
                    &sep,
                    &quit_item,
                ],
            )?;
            app.manage(TrayItems {
                launch_at_login: login_item,
                pause_shortcuts: pause_item,
            });

            let tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&tray_menu)
                // A left click opens the panel; the menu is on the right click.
                .show_menu_on_left_click(false)
                .tooltip("MacrosInSync");

            // The item must be created with its picture: macOS does not show one
            // that starts empty, even when a picture is set afterwards.
            let icon = tray_anim::resting(&saved.tray_icon);
            #[cfg(target_os = "macos")]
            let tray_builder = tray_builder.icon_templated(icon);
            #[cfg(not(target_os = "macos"))]
            let tray_builder = tray_builder.icon(icon);

            tray_builder
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open_workspace" => {
                        restore_window_logged(app, "main", "tray menu");
                    }
                    "open_settings" => {
                        restore_window_logged(app, "main", "tray settings");
                        let _ = app.emit("navigate-tab", "Settings");
                    }
                    "sync_now" => {
                        let state = app.state::<AppState>();
                        let path_opt = state.sync_path.lock().ok().and_then(|p| p.clone());
                        if let Some(path) = path_opt {
                            if path.is_dir() {
                                if let Err(error) = apply_sync_folder(path, app, &state) {
                                    send_notification(app, "Sync failed", &error);
                                }
                            }
                        }
                    }
                    "launch_at_login" => {
                        let state = app.state::<AppState>();
                        let enable = state.driver.login_item_status() != LoginItemStatus::On;
                        if let Err(error) = state.driver.set_launch_at_login(enable) {
                            send_notification(app, "Launch at login", &error.to_string());
                        }
                        // Where a refusal has to be resolved.
                        if state.driver.login_item_status() == LoginItemStatus::NeedsApproval {
                            let _ = state.driver.open_login_items();
                        }
                        refresh_tray(app);
                        let _ = app.emit("macros-updated", ());
                    }
                    "pause_shortcuts" => {
                        let state = app.state::<AppState>();
                        let paused = !preferences(&state).shortcuts_paused;
                        if let Err(error) =
                            update_preferences(&state, |p| p.shortcuts_paused = paused)
                        {
                            send_notification(app, "Pause shortcuts", &error);
                        }
                        refresh_hotkeys(app);
                        refresh_tray(app);
                        let _ = app.emit("macros-updated", ());
                    }
                    "check_updates" => {
                        restore_window_logged(app, "main", "tray updates");
                        let _ = app.emit("navigate-tab", "Updates");
                        tauri::async_runtime::spawn(update::check(app.clone(), true));
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        let target = app.state::<AppState>().driver.focus_target();
                        panel::toggle(app, rect, target);
                    }
                })
                .build(app)?;
            tray_anim::start(app.handle().clone(), &saved.tray_icon);

            start_watcher(app.handle().clone());
            update::start(app.handle().clone());

            // A login stays in the background, unless there is something to fix.
            if at_login && driver.permissions_status().accessibility {
                show_in_dock(app.handle(), false);
            } else {
                restore_window_logged(app.handle(), "main", "launch");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            refresh_permissions,
            open_permission_settings,
            open_permission_guide,
            request_permission,
            create_library,
            delete_library,
            rename_library,
            save_macro,
            create_macro,
            delete_macro,
            duplicate_macro,
            set_macro_enabled,
            append_text_action,
            run_macro,
            get_stats,
            achievements::get_achievements,
            achievements::get_member_achievements,
            sharing::get_sharing,
            sharing::enable_stats_encryption,
            sharing::enter_stats_key,
            sharing::show_stats_key,
            sharing::disable_stats_encryption,
            sharing::create_team,
            sharing::join_team,
            sharing::update_team,
            sharing::show_team_code,
            sharing::leave_team,
            sharing::get_team,
            sharing::rename_team,
            sharing::new_team_code,
            sharing::enter_team_code,
            sharing::close_team,
            panel_run,
            panel_navigate,
            hide_panel,
            quit_app,
            choose_sync_folder,
            select_sync_provider,
            clear_sync_folder,
            sync_now,
            resolve_sync_conflict,
            export_library,
            inspect_import_file,
            confirm_import_library,
            import_library,
            export_macro,
            set_launch_at_login,
            open_login_items,
            set_shortcuts_paused,
            set_notifications_enabled,
            set_achievement_notifications,
            set_theme,
            sharing::new_stats_key,
            set_tray_icon,
            set_update_settings,
            get_update_status,
            check_for_updates,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("failed to build MacrosInSync");

    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            restore_window_logged(_app, "main", "dock reopen");
        }
    });
}
