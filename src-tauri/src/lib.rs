use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Action {
    TypeText { text: String },
    KeyPress { key: String },
    Delay { milliseconds: u64 },
    WindowAction { action: String },
}
#[derive(Clone, Serialize, Deserialize)]
struct MacroDef {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    hotkey: String,
    #[serde(default)]
    tags: Vec<String>,
    actions: Vec<Action>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Library {
    id: String,
    name: String,
    macros: Vec<MacroDef>,
    #[serde(default = "local_source")]
    source: String,
}
fn local_source() -> String {
    "local".into()
}
#[derive(Clone, Serialize)]
struct Provider {
    id: String,
    label: String,
    path: Option<String>,
    exists: bool,
}
#[derive(Serialize)]
struct Snapshot {
    libraries: Vec<Library>,
    providers: Vec<Provider>,
    selected_provider: Option<String>,
    sync_path: Option<String>,
    status: String,
}
struct AppState {
    libraries: Mutex<Vec<Library>>,
    root: PathBuf,
    sync_path: Mutex<Option<PathBuf>>,
}

fn slug() -> String {
    format!(
        "macro-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    )
}
fn providers() -> Vec<Provider> {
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
        .map(|(id, label, path)| Provider {
            id: id.into(),
            label: label.into(),
            exists: path.is_dir(),
            path: path.is_dir().then(|| path.to_string_lossy().into_owned()),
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
fn load_libraries(root: &Path) -> Vec<Library> {
    let _ = fs::create_dir_all(root);
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read(e.path()).ok())
        .filter_map(|b| serde_json::from_slice::<Library>(&b).ok())
        .collect()
}
fn merge_remote_library(libraries: &mut Vec<Library>, mut remote: Library) {
    if let Some(local) = libraries.iter().find(|library| library.id == remote.id) {
        if serde_json::to_vec(local).ok() == serde_json::to_vec(&remote).ok() {
            return;
        }
        let incoming_id = format!("{}-incoming", remote.id);
        remote.name = format!("{} (sync copy)", remote.name);
        remote.id = incoming_id.clone();
        remote.source = "imported".into();
        if let Some(existing) = libraries
            .iter_mut()
            .find(|library| library.id == incoming_id)
        {
            *existing = remote;
        } else {
            libraries.push(remote);
        }
        return;
    }
    if let Some(existing) = libraries.iter_mut().find(|library| library.id == remote.id) {
        *existing = remote;
    } else {
        libraries.push(remote);
    }
}
fn write_library(root: &Path, library: &Library) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join(format!("{}.json", library.id));
    let temp = path.with_extension("json.tmp");
    fs::write(
        &temp,
        serde_json::to_vec_pretty(library).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(temp, path).map_err(|e| e.to_string())
}
fn write_state_library(state: &AppState, library: &Library) -> Result<(), String> {
    write_library(&state.root, library)?;
    if let Some(sync_path) = state.sync_path.lock().map_err(|e| e.to_string())?.as_ref() {
        if sync_path != &state.root {
            write_library(sync_path, library)?;
        }
    }
    Ok(())
}
fn sync_config_path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("sync-folder.json")
}
fn load_sync_path(root: &Path) -> Option<PathBuf> {
    let bytes = fs::read(sync_config_path(root)).ok()?;
    let path = serde_json::from_slice::<PathBuf>(&bytes).ok()?;
    path.is_dir().then_some(path)
}
fn save_sync_path(root: &Path, path: &Path) -> Result<(), String> {
    let config_path = sync_config_path(root);
    let temporary = config_path.with_extension("json.tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    fs::rename(temporary, config_path).map_err(|error| error.to_string())
}
fn snapshot(state: &AppState) -> Snapshot {
    let sync = state.sync_path.lock().ok().and_then(|p| p.clone());
    Snapshot {
        libraries: state
            .libraries
            .lock()
            .map(|x| x.clone())
            .unwrap_or_default(),
        providers: providers(),
        selected_provider: None,
        sync_path: sync.map(|p| p.to_string_lossy().into_owned()),
        status: if cfg!(debug_assertions) {
            "Local libraries ready"
        } else {
            "Local libraries ready"
        }
        .into(),
    }
}
#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    snapshot(&state)
}
#[tauri::command]
fn create_library(
    name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let lib = Library {
        id: slug(),
        name,
        macros: vec![],
        source: "local".into(),
    };
    write_state_library(&state, &lib)?;
    state.libraries.lock().map_err(|e| e.to_string())?.push(lib);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}
#[tauri::command]
fn create_macro(
    name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let mut libs = state.libraries.lock().map_err(|e| e.to_string())?;
    if libs.is_empty() {
        libs.push(Library {
            id: "personal".into(),
            name: "Personal".into(),
            macros: vec![],
            source: "local".into(),
        });
    }
    libs[0].macros.push(MacroDef {
        id: slug(),
        name,
        description: String::new(),
        hotkey: String::new(),
        tags: vec![],
        actions: vec![],
    });
    for lib in libs.iter() {
        write_state_library(&state, lib)?;
    }
    drop(libs);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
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
        app.global_shortcut()
            .unregister(hotkey.as_str())
            .map_err(|e| format!("Could not release shortcut: {e}"))?;
    }
    for l in libs.iter_mut() {
        l.macros.retain(|m| m.id != macro_id);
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
    if text.len() > 4096 {
        return Err("Text action is limited to 4096 bytes".into());
    }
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
    m.actions.push(Action::TypeText { text });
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
    let hotkey = hotkey.trim().to_string();
    let previous = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|library| library.macros.iter())
        .find(|macro_def| macro_def.id == macro_id)
        .map(|macro_def| macro_def.hotkey.clone())
        .ok_or("Macro not found")?;
    if !hotkey.is_empty() && hotkey != previous {
        app.global_shortcut()
            .register(hotkey.as_str())
            .map_err(|e| format!("Could not register shortcut: {e}"))?;
    }
    if !previous.is_empty() && hotkey != previous {
        app.global_shortcut()
            .unregister(previous.as_str())
            .map_err(|e| format!("Could not release previous shortcut: {e}"))?;
    }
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
    m.hotkey = hotkey;
    write_state_library(&state, lib)?;
    drop(libs);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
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
        .set_file_name(format!("{}.macro.json", m.name.replace(' ', '-')))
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
#[tauri::command]
fn run_macro(macro_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let m = state
        .libraries
        .lock()
        .map_err(|e| e.to_string())?
        .iter()
        .flat_map(|l| l.macros.iter())
        .find(|m| m.id == macro_id)
        .cloned()
        .ok_or("Macro not found")?;
    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| format!("Input permission unavailable: {e}"))?;
    for action in m.actions {
        match action {
            Action::TypeText { text } => enigo.text(&text).map_err(|e| e.to_string())?,
            Action::KeyPress { key } => {
                let c = key.chars().next().ok_or("Key action is empty")?;
                enigo
                    .key(Key::Unicode(c), Direction::Click)
                    .map_err(|e| e.to_string())?;
            }
            Action::Delay { milliseconds } => {
                thread::sleep(Duration::from_millis(milliseconds.min(30_000)))
            }
            Action::WindowAction { .. } => {
                return Err("Window actions are not available in this build yet.".into())
            }
        }
    }
    Ok(())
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
        fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        let incoming = load_libraries(&target);
        let mut libraries = state.libraries.lock().map_err(|e| e.to_string())?;
        for remote in incoming {
            merge_remote_library(&mut libraries, remote);
        }
        save_sync_path(&state.root, &target)?;
        *state.sync_path.lock().map_err(|e| e.to_string())? = Some(target.clone());
        for lib in libraries.iter() {
            write_state_library(&state, lib)?;
        }
    }
    Ok(snapshot(&state))
}
#[tauri::command]
fn select_sync_provider(
    provider_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Snapshot, String> {
    let p = providers()
        .into_iter()
        .find(|p| p.id == provider_id && p.exists)
        .ok_or("Provider folder was not detected")?;
    let target = PathBuf::from(p.path.unwrap()).join("Macros in Sync");
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let incoming = load_libraries(&target);
    let mut libraries = state.libraries.lock().map_err(|e| e.to_string())?;
    for remote in incoming {
        merge_remote_library(&mut libraries, remote);
    }
    save_sync_path(&state.root, &target)?;
    *state.sync_path.lock().map_err(|e| e.to_string())? = Some(target.clone());
    for lib in libraries.iter() {
        write_state_library(&state, lib)?;
    }
    drop(libraries);
    let _ = app.emit("macros-updated", ());
    Ok(snapshot(&state))
}
#[tauri::command]
fn sync_now(app: AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    let Some(path) = state.sync_path.lock().map_err(|e| e.to_string())?.clone() else {
        return Err("Choose a sync folder first".into());
    };
    let incoming = load_libraries(&path);
    let mut libraries = state.libraries.lock().map_err(|e| e.to_string())?;
    for remote in incoming {
        merge_remote_library(&mut libraries, remote);
    }
    for library in libraries.iter() {
        write_state_library(&state, library)?;
    }
    drop(libraries);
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
        .set_file_name(format!("{}.macrolib.json", lib.name.replace(' ', '-')))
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
async fn import_library(app: AppHandle, state: State<'_, AppState>) -> Result<Snapshot, String> {
    if let Some(file) = app
        .dialog()
        .file()
        .add_filter("Macro library", &["json"])
        .blocking_pick_file()
    {
        let path = file.into_path().map_err(|e| e.to_string())?;
        let mut lib: Library = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Invalid library: {e}"))?;
        lib.source = "imported".into();
        if lib.id.is_empty() {
            lib.id = slug();
        }
        for shortcut in lib
            .macros
            .iter()
            .map(|macro_def| macro_def.hotkey.as_str())
            .filter(|shortcut| !shortcut.is_empty())
        {
            app.global_shortcut()
                .register(shortcut)
                .map_err(|error| format!("Could not register imported shortcut: {error}"))?;
        }
        write_state_library(&state, &lib)?;
        state.libraries.lock().map_err(|e| e.to_string())?.push(lib);
        let _ = app.emit("macros-updated", ());
    }
    Ok(snapshot(&state))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        let _ = app.emit("run-hotkey", shortcut.to_string());
                    }
                })
                .build(),
        )
        .setup(|app| {
            let root = app.path().app_data_dir()?.join("libraries");
            let sync_path = load_sync_path(&root);
            let mut libraries = load_libraries(&root);
            if let Some(path) = sync_path.as_ref() {
                for remote in load_libraries(path) {
                    merge_remote_library(&mut libraries, remote);
                }
                for library in &libraries {
                    if let Err(error) = write_library(&root, library) {
                        eprintln!("Macros in Sync: could not save synced library: {error}");
                    }
                }
            }
            for shortcut in libraries
                .iter()
                .flat_map(|library| library.macros.iter())
                .map(|macro_def| macro_def.hotkey.as_str())
                .filter(|shortcut| !shortcut.is_empty())
            {
                if let Err(error) = app.global_shortcut().register(shortcut) {
                    eprintln!("Macros in Sync: shortcut registration failed: {error}");
                }
            }
            app.manage(AppState {
                libraries: Mutex::new(libraries),
                root,
                sync_path: Mutex::new(sync_path),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            create_library,
            create_macro,
            delete_macro,
            append_text_action,
            set_macro_hotkey,
            run_macro,
            choose_sync_folder,
            select_sync_provider,
            sync_now,
            export_library,
            import_library,
            export_macro
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Macros in Sync");
}
