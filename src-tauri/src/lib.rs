mod model;
mod platform;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::model::{
    build_sync_conflicts, find_hotkey_conflict, inspect_raw_library_json, normalize_hotkey,
    now_millis, validate_macro, Action, ImportPreview, Library, LoadIssue, MacroDef, SyncConflict,
    CURRENT_SCHEMA_VERSION, MAX_IMPORT_BYTES,
};
use crate::platform::{
    native_driver, parse_key_chord, PermissionsStatus, PlatformDriver, PlatformError,
    WindowActionKind,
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
}

fn slug(prefix: &str) -> String {
    format!("{prefix}-{}", now_millis())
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
                    error: format!("Malformed JSON (preserved on disk): {err}"),
                });
            }
        }
    }

    libraries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    (libraries, issues)
}

fn starter_library() -> Library {
    Library {
        schema_version: CURRENT_SCHEMA_VERSION,
        id: "starter".into(),
        name: "Getting started".into(),
        author: Some("Macros in Sync".into()),
        version: Some("1.0.0".into()),
        updated_at_ms: Some(now_millis()),
        source: "local".into(),
        macros: vec![
            MacroDef {
                id: "focus".into(),
                name: "Focus session".into(),
                description: "Type a short focus check-in line at the current cursor.".into(),
                hotkey: "Ctrl+Alt+F".into(),
                tags: vec!["workflow".into(), "focus".into()],
                actions: vec![Action::TypeText {
                    text: "Focus mode is ready.".into(),
                }],
            },
            MacroDef {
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

fn libraries_equal_ignoring_timestamp(a: &Library, b: &Library) -> bool {
    let mut ac = a.clone();
    let mut bc = b.clone();
    ac.updated_at_ms = None;
    bc.updated_at_ms = None;
    ac == bc
}

fn merge_remote_library(libraries: &mut Vec<Library>, mut remote: Library) {
    if let Some(local) = libraries.iter().find(|library| library.id == remote.id) {
        if libraries_equal_ignoring_timestamp(local, &remote) {
            return;
        }
        let incoming_id = format!("{}-incoming", remote.id);
        remote.name = format!("{} (sync copy)", remote.name);
        remote.id = incoming_id.clone();
        remote.source = "imported".into();
        if let Some(existing) = libraries.iter_mut().find(|l| l.id == incoming_id) {
            *existing = remote;
        } else {
            libraries.push(remote);
        }
        return;
    }
    if let Some(existing) = libraries.iter_mut().find(|l| l.id == remote.id) {
        *existing = remote;
    } else {
        libraries.push(remote);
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
    write_library(&state.root, library)?;
    if let Some(sync_path) = state.sync_path.lock().map_err(|e| e.to_string())?.as_ref() {
        if sync_path != &state.root && sync_path.is_dir() {
            write_library(sync_path, library)?;
        }
    }
    Ok(())
}

fn remove_state_library(state: &AppState, library_id: &str) -> Result<(), String> {
    let local_file = library_file_path(&state.root, library_id);
    if local_file.exists() {
        fs::remove_file(local_file).map_err(|e| e.to_string())?;
    }
    if let Some(sync_path) = state.sync_path.lock().map_err(|e| e.to_string())?.as_ref() {
        if sync_path != &state.root && sync_path.is_dir() {
            let remote_file = library_file_path(sync_path, library_id);
            if remote_file.exists() {
                fs::remove_file(remote_file).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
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
    if clean.is_empty() {
        return Ok(());
    }
    app.global_shortcut()
        .register(clean.as_str())
        .map_err(|e| format!("Could not register shortcut '{clean}': {e}"))
}

fn unregister_hotkey_safe(app: &AppHandle, hotkey: &str) {
    let clean = normalize_hotkey(hotkey);
    if !clean.is_empty() {
        let _ = app.global_shortcut().unregister(clean.as_str());
    }
}

fn snapshot(state: &AppState) -> Snapshot {
    let sync_path = state.sync_path.lock().ok().and_then(|p| p.clone());
    let last_sync_ms = state.last_sync_ms.lock().ok().and_then(|t| *t);
    let libraries = state
        .libraries
        .lock()
        .map(|x| x.clone())
        .unwrap_or_default();
    let load_issues = state
        .load_issues
        .lock()
        .map(|x| x.clone())
        .unwrap_or_default();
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
    } else if sync_error.is_some() {
        "Sync folder offline · using local copy".into()
    } else if !conflicts.is_empty() {
        format!(
            "{} sync conflict{} need review",
            conflicts.len(),
            if conflicts.len() == 1 { "" } else { "s" }
        )
    } else if !load_issues.is_empty() {
        format!(
            "{} file load issue{} reported",
            load_issues.len(),
            if load_issues.len() == 1 { "" } else { "s" }
        )
    } else if sync_path.is_some() {
        "All local libraries synced".into()
    } else {
        "Local libraries ready".into()
    };

    Snapshot {
        libraries,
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
    }
}

fn execute_macro_def(driver: &dyn PlatformDriver, m: &MacroDef) -> Result<(), String> {
    validate_macro(m)?;
    for (idx, action) in m.actions.iter().enumerate() {
        let step_num = idx + 1;
        let step_res: Result<(), PlatformError> = match action {
            Action::TypeText { text } => driver.inject_text(text),
            Action::KeyPress { key } => {
                let chord = parse_key_chord(key).map_err(PlatformError::Failed)?;
                driver.inject_key_chord(chord)
            }
            Action::Delay { milliseconds } => {
                thread::sleep(Duration::from_millis((*milliseconds).min(30_000)));
                Ok(())
            }
            Action::WindowAction { action } => {
                let kind = WindowActionKind::parse(action).ok_or_else(|| {
                    PlatformError::Failed(format!("Unsupported window action '{action}'"))
                })?;
                driver.perform_window_action(kind)
            }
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

#[tauri::command]
fn open_permission_settings(kind: String, state: State<'_, AppState>) -> Result<(), String> {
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
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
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
    let removed = libs.remove(pos);
    for m in &removed.macros {
        unregister_hotkey_safe(&app, &m.hotkey);
    }
    drop(libs);
    remove_state_library(&state, &removed.id)?;
    let _ = app.emit("macros-updated", ());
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
    };
    validate_macro(&candidate)?;

    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    if let Some(conflict) =
        find_hotkey_conflict(&libs, &normalized_hotkey, macro_id.as_deref())
    {
        return Err(format!(
            "Shortcut '{normalized_hotkey}' is already assigned to '{}'.",
            conflict.name
        ));
    }

    let previous_hotkey = macro_id
        .as_deref()
        .and_then(|id| {
            libs.iter()
                .flat_map(|l| l.macros.iter())
                .find(|m| m.id == id)
                .map(|m| m.hotkey.clone())
        })
        .unwrap_or_default();

    if !normalized_hotkey.is_empty() && normalized_hotkey != previous_hotkey {
        register_hotkey_safe(&app, &normalized_hotkey)?;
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
            if !normalized_hotkey.is_empty() && normalized_hotkey != previous_hotkey {
                unregister_hotkey_safe(&app, &normalized_hotkey);
            }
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
        let target_lib = libs
            .iter_mut()
            .find(|l| l.id == library_id)
            .or_else(|| libs.first_mut())
            .ok_or("No library available")?;
        target_lib.macros.push(candidate.clone());
        target_lib.updated_at_ms = Some(now_millis());
    }

    if !previous_hotkey.is_empty() && previous_hotkey != normalized_hotkey {
        unregister_hotkey_safe(&app, &previous_hotkey);
    }

    for lib in libs.iter() {
        write_state_library(&state, lib)?;
    }
    drop(libs);
    let _ = app.emit("macros-updated", ());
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
        vec![],
        vec![],
        app,
        state,
    )
}

#[tauri::command]
fn delete_macro(
    macro_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    let old_hotkeys = libs
        .iter()
        .flat_map(|library| library.macros.iter())
        .filter(|macro_def| macro_def.id == macro_id)
        .map(|macro_def| macro_def.hotkey.clone())
        .filter(|hotkey| !hotkey.is_empty())
        .collect::<Vec<_>>();
    for hotkey in old_hotkeys {
        unregister_hotkey_safe(&app, &hotkey);
    }
    for l in libs.iter_mut() {
        let before = l.macros.len();
        l.macros.retain(|m| m.id != macro_id);
        if l.macros.len() != before {
            l.updated_at_ms = Some(now_millis());
        }
        write_state_library(&state, l)?;
    }
    drop(libs);
    let _ = app.emit("macros-updated", ());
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
    validate_macro(&updated)?;
    *m = updated;
    lib.updated_at_ms = Some(now_millis());
    write_state_library(&state, lib)?;
    drop(libs);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

#[tauri::command]
fn set_macro_hotkey(
    macro_id: String,
    hotkey: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let hotkey = normalize_hotkey(&hotkey);
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    if let Some(conflict) = find_hotkey_conflict(&libs, &hotkey, Some(&macro_id)) {
        return Err(format!(
            "Shortcut '{hotkey}' is already bound to '{}'.",
            conflict.name
        ));
    }
    let previous = libs
        .iter()
        .flat_map(|library| library.macros.iter())
        .find(|macro_def| macro_def.id == macro_id)
        .map(|macro_def| macro_def.hotkey.clone())
        .ok_or("Macro not found")?;

    if !hotkey.is_empty() && hotkey != previous {
        register_hotkey_safe(&app, &hotkey)?;
    }
    if !previous.is_empty() && hotkey != previous {
        unregister_hotkey_safe(&app, &previous);
    }

    let lib = libs
        .iter_mut()
        .find(|l| l.macros.iter().any(|m| m.id == macro_id))
        .ok_or("Macro not found")?;
    let m = lib
        .macros
        .iter_mut()
        .find(|m| m.id == macro_id)
        .ok_or("Macro not found")?;
    m.hotkey = hotkey;
    lib.updated_at_ms = Some(now_millis());
    write_state_library(&state, lib)?;
    drop(libs);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

#[tauri::command]
fn run_macro(macro_id: String, state: State<'_, AppState>) -> Result<String, String> {
    let m = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .cloned()
        .ok_or("Macro not found")?;
    execute_macro_def(state.driver.as_ref().as_ref(), &m)?;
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

fn apply_sync_folder(target: PathBuf, app: &AppHandle, state: &AppState) -> Result<Snapshot, String> {
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let (incoming, mut issues) = load_libraries_checked(&target, "sync folder");
    let mut libraries = state.libraries.lock().map_err(|e| e.to_string())?;
    let prev_ids: std::collections::HashSet<String> = libraries
        .iter()
        .flat_map(|l| l.macros.iter().map(|m| m.id.clone()))
        .collect();
    for remote in incoming {
        merge_remote_library(&mut libraries, remote);
    }
    let sync_time = now_millis();
    save_sync_config(
        &state.root,
        &SyncConfig {
            sync_path: Some(target.clone()),
            last_sync_ms: Some(sync_time),
        },
    )?;
    *state.sync_path.lock().map_err(|e| e.to_string())? = Some(target.clone());
    *state.last_sync_ms.lock().map_err(|e| e.to_string())? = Some(sync_time);
    for lib in libraries.iter() {
        write_state_library(state, lib)?;
    }
    // Register global shortcuts for newly merged non-conflict macros.
    for lib in libraries.iter().filter(|l| !l.id.ends_with("-incoming")) {
        for m in &lib.macros {
            if !prev_ids.contains(&m.id) && !m.hotkey.is_empty() {
                if let Err(err) = register_hotkey_safe(app, &m.hotkey) {
                    issues.push(LoadIssue {
                        file_name: format!("{}.json", lib.id),
                        location: "shortcut".into(),
                        error: err,
                    });
                }
            }
        }
    }
    drop(libraries);

    let (_, local_issues) = load_libraries_checked(&state.root, "local");
    issues.extend(local_issues);
    *state.load_issues.lock().map_err(|e| e.to_string())? = issues;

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
        let target = path.join("Macros in Sync");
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
    let target = PathBuf::from(p.path.unwrap()).join("Macros in Sync");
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

    match strategy.as_str() {
        "keep_local" => {
            for m in &incoming_clone.macros {
                if !local_clone.macros.iter().any(|lm| lm.hotkey == m.hotkey) {
                    unregister_hotkey_safe(&app, &m.hotkey);
                }
            }
            libs.remove(incoming_idx);
            drop(libs);
            remove_state_library(&state, &incoming_id)?;
        }
        "promote_sync_copy" => {
            for m in &local_clone.macros {
                unregister_hotkey_safe(&app, &m.hotkey);
            }
            let mut promoted = incoming_clone;
            promoted.id = local_clone.id.clone();
            promoted.name = local_clone.name.clone();
            promoted.source = "local".into();
            promoted.updated_at_ms = Some(now_millis());
            for m in &mut promoted.macros {
                if !m.hotkey.is_empty() && register_hotkey_safe(&app, &m.hotkey).is_err() {
                    m.hotkey.clear();
                }
            }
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
            let existing_snapshot = libs.clone();
            for m in &mut kept.macros {
                if find_hotkey_conflict(&existing_snapshot, &m.hotkey, None).is_some() {
                    m.hotkey.clear();
                }
            }
            libs.remove(incoming_idx);
            libs.push(kept.clone());
            drop(libs);
            write_state_library(&state, &kept)?;
            remove_state_library(&state, &incoming_id)?;
        }
        other => return Err(format!("Unknown conflict resolution strategy '{other}'")),
    }

    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}

#[tauri::command]
async fn export_library(
    library_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let lib = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .find(|l| l.id == library_id)
        .cloned()
        .ok_or("Library not found")?;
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
    let existing = state.libraries.lock().map_err(|e| e.to_string())?.clone();
    Ok(Some(inspect_raw_library_json(
        &bytes,
        file_name,
        file_path,
        &existing,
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
    if lib.id.trim().is_empty() || existing.iter().any(|l| l.id == lib.id) {
        lib.id = slug("imported");
    }
    lib.source = "imported".into();
    lib.updated_at_ms = Some(now_millis());

    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    for m in &mut lib.macros {
        if m.hotkey.is_empty() {
            continue;
        }
        let collides = find_hotkey_conflict(&libs, &m.hotkey, None).is_some();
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
    let _ = app.emit("macros-updated", ());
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

fn restore_window(app: &AppHandle, label: &str) -> Result<(), String> {
    let win = app
        .get_webview_window(label)
        .ok_or_else(|| format!("window '{label}' is not registered"))?;
    let mut errors = Vec::new();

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
        eprintln!("Macros in Sync: failed to restore {label} window from {source}: {error}");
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

fn start_sync_watcher(app: AppHandle) {
    let _ = thread::Builder::new()
        .name("macros-sync-watcher".into())
        .spawn(move || {
            let mut last_path: Option<PathBuf> = None;
            let mut last_available = true;
            let mut last_fp: BTreeMap<String, (u64, u128)> = BTreeMap::new();

            loop {
                thread::sleep(Duration::from_secs(4));
                let state = app.state::<AppState>();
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

                let next_fp = dir_fingerprint(&path);
                if !last_available || next_fp != last_fp {
                    last_available = true;
                    last_fp = next_fp;

                    let (incoming, mut issues) = load_libraries_checked(&path, "sync folder");
                    if let Ok(mut libs) = state.libraries.lock() {
                        let before = libs.clone();
                        let prev_ids: std::collections::HashSet<String> = before
                            .iter()
                            .flat_map(|l| l.macros.iter().map(|m| m.id.clone()))
                            .collect();

                        for remote in incoming {
                            merge_remote_library(&mut libs, remote);
                        }

                        let changed = *libs != before;
                        if changed {
                            let sync_time = now_millis();
                            if let Ok(mut ts) = state.last_sync_ms.lock() {
                                *ts = Some(sync_time);
                            }
                            let _ = save_sync_config(
                                &state.root,
                                &SyncConfig {
                                    sync_path: Some(path.clone()),
                                    last_sync_ms: Some(sync_time),
                                },
                            );
                            for lib in libs.iter() {
                                let _ = write_library(&state.root, lib);
                            }
                            for lib in libs.iter().filter(|l| !l.id.ends_with("-incoming")) {
                                for m in &lib.macros {
                                    if !prev_ids.contains(&m.id) && !m.hotkey.is_empty() {
                                        if let Err(err) = register_hotkey_safe(&app, &m.hotkey) {
                                            issues.push(LoadIssue {
                                                file_name: format!("{}.json", lib.id),
                                                location: "shortcut".into(),
                                                error: err,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let (_, local_issues) = load_libraries_checked(&state.root, "local");
                    issues.extend(local_issues);
                    if let Ok(mut slot) = state.load_issues.lock() {
                        *slot = issues;
                    }
                    // Refresh fingerprint after any local merges to avoid self-triggering.
                    last_fp = dir_fingerprint(&path);
                    let _ = app.emit("macros-updated", ());
                }
            }
        });
}

pub fn run() {
    let driver = Arc::new(native_driver());

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let pressed = normalize_hotkey(&shortcut.to_string());
                    let _ = app.emit("run-hotkey", pressed.clone());
                    let target_shortcut = shortcut.clone();
                    let app_handle = app.clone();
                    thread::spawn(move || {
                        let state = app_handle.state::<AppState>();
                        let matched = state
                            .libraries
                            .lock()
                            .ok()
                            .and_then(|libs| {
                                libs.iter()
                                    .flat_map(|l| l.macros.iter())
                                    .find(|m| {
                                        m.hotkey
                                            .parse::<Shortcut>()
                                            .ok()
                                            .is_some_and(|parsed| parsed == target_shortcut)
                                            || normalize_hotkey(&m.hotkey)
                                                .eq_ignore_ascii_case(&pressed)
                                    })
                                    .cloned()
                            });
                        if let Some(macro_def) = matched {
                            let res = execute_macro_def(state.driver.as_ref().as_ref(), &macro_def);
                            let payload = match res {
                                Ok(()) => MacroRunEvent {
                                    macro_id: macro_def.id.clone(),
                                    name: macro_def.name.clone(),
                                    ok: true,
                                    message: format!("Ran '{}' via {}", macro_def.name, pressed),
                                },
                                Err(err) => MacroRunEvent {
                                    macro_id: macro_def.id.clone(),
                                    name: macro_def.name.clone(),
                                    ok: false,
                                    message: err,
                                },
                            };
                            let _ = app_handle.emit("macro-executed", payload);
                        }
                    });
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(move |app| {
            let root = app.path().app_data_dir()?.join("libraries");
            let sync_cfg = load_sync_config(&root);
            let (mut libraries, mut load_issues) = load_libraries_checked(&root, "local");

            if libraries.is_empty() && load_issues.is_empty() {
                let starter = starter_library();
                if write_library(&root, &starter).is_ok() {
                    libraries.push(starter);
                }
            }

            let mut last_sync_ms = sync_cfg.last_sync_ms;
            if let Some(path) = sync_cfg.sync_path.as_ref() {
                if path.is_dir() {
                    let (remote_libs, remote_issues) = load_libraries_checked(path, "sync folder");
                    load_issues.extend(remote_issues);
                    for remote in remote_libs {
                        merge_remote_library(&mut libraries, remote);
                    }
                    for library in &libraries {
                        if let Err(error) = write_library(&root, library) {
                            load_issues.push(LoadIssue {
                                file_name: format!("{}.json", library.id),
                                location: "local".into(),
                                error: format!("Could not save synced library: {error}"),
                            });
                        }
                    }
                    last_sync_ms = Some(now_millis());
                } else {
                    load_issues.push(LoadIssue {
                        file_name: path.display().to_string(),
                        location: "sync folder".into(),
                        error: "Configured sync folder is currently offline or missing; local libraries were kept untouched.".into(),
                    });
                }
            }

            for shortcut in libraries
                .iter()
                .flat_map(|library| library.macros.iter())
                .map(|macro_def| macro_def.hotkey.as_str())
                .filter(|shortcut| !shortcut.is_empty())
            {
                if let Err(error) = register_hotkey_safe(app.handle(), shortcut) {
                    eprintln!("Macros in Sync: shortcut registration failed: {error}");
                }
            }

            app.manage(AppState {
                libraries: Mutex::new(libraries),
                load_issues: Mutex::new(load_issues),
                root,
                sync_path: Mutex::new(sync_cfg.sync_path),
                last_sync_ms: Mutex::new(last_sync_ms),
                driver: Arc::clone(&driver),
            });

            // Native system tray / menu bar item so global hotkeys & folder sync stay active.
            let open_item =
                MenuItem::with_id(app, "open_workspace", "Open Workspace", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(app, "sync_now", "Sync Now", true, None::<&str>)?;
            let settings_item =
                MenuItem::with_id(app, "open_settings", "Settings...", true, Some("CmdOrCtrl+,"))?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit Macros in Sync", true, Some("CmdOrCtrl+Q"))?;

            let tray_menu = Menu::with_items(
                app,
                &[&open_item, &sync_item, &settings_item, &sep, &quit_item],
            )?;

            let tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("Macros in Sync");

            #[cfg(target_os = "macos")]
            let tray_builder = tray_builder
                .icon_templated(tauri::include_image!(
                    "../brand/concepts/keycap-monogram/menubar-template-32.png"
                ));
            #[cfg(not(target_os = "macos"))]
            let tray_builder = tray_builder
                .icon(tauri::include_image!(
                    "../brand/concepts/keycap-monogram/symbol-on-dark-32.png"
                ));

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
                                let _ = apply_sync_folder(path, app, &state);
                            }
                        }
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
                        ..
                    } = event
                    {
                        restore_window_logged(tray.app_handle(), "main", "tray click");
                    }
                })
                .build(app)?;

            start_sync_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            refresh_permissions,
            open_permission_settings,
            request_permission,
            create_library,
            delete_library,
            save_macro,
            create_macro,
            delete_macro,
            append_text_action,
            set_macro_hotkey,
            run_macro,
            choose_sync_folder,
            select_sync_provider,
            clear_sync_folder,
            sync_now,
            resolve_sync_conflict,
            export_library,
            inspect_import_file,
            confirm_import_library,
            import_library,
            export_macro
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Macros in Sync");

    app.run(|_app, _event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = _event {
            restore_window_logged(_app, "main", "dock reopen");
        }
    });
}
