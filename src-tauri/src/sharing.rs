//! Settings and commands for encrypted statistics: your own across computers,
//! and a team's. Keys live in the system's credential store, not in files.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

use crate::stats::DeviceStats;
use crate::vault::{self, Key};
use crate::{sync, team, AppState};

const SERVICE: &str = "com.macrosinsync.app";
const STATS_ACCOUNT: &str = "statistics-key";
const TEAM_ACCOUNT: &str = "team-key";
const TEAM_DIR: &str = "team";
const KEY_MISSING: &str = "The key is not in this computer's keychain. Enter it again.";

#[derive(Clone, Serialize, Deserialize)]
struct Membership {
    folder: PathBuf,
    /// Names this computer's file in the team folder.
    file_id: String,
    name: String,
    share_names: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    encrypt_stats: bool,
    team: Option<Membership>,
}

#[derive(Default)]
struct Keys {
    stats: Option<Key>,
    team: Option<Key>,
}

#[derive(Default)]
pub struct Sharing {
    config: Mutex<Config>,
    keys: Mutex<Keys>,
}

fn config_path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("sharing.json")
}

fn entry(account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, account).map_err(|e| e.to_string())
}

fn stored_key(account: &str, prefix: &str) -> Option<Key> {
    let code = entry(account).ok()?.get_password().ok()?;
    vault::from_code(prefix, &code).ok()
}

fn store_key(account: &str, prefix: &str, key: &Key) -> Result<(), String> {
    entry(account)?
        .set_password(&vault::to_code(prefix, key))
        .map_err(|e| format!("Could not save the key in the keychain: {e}"))
}

fn forget_key(account: &str) {
    // Absent is the normal case.
    if let Ok(entry) = entry(account) {
        let _ = entry.delete_credential();
    }
}

impl Sharing {
    pub fn load(root: &Path) -> Self {
        let config: Config = fs::read(config_path(root))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let keys = Keys {
            stats: config
                .encrypt_stats
                .then(|| stored_key(STATS_ACCOUNT, vault::STATS_CODE))
                .flatten(),
            team: config
                .team
                .as_ref()
                .and_then(|_| stored_key(TEAM_ACCOUNT, vault::TEAM_CODE)),
        };
        Self {
            config: Mutex::new(config),
            keys: Mutex::new(keys),
        }
    }

    fn config(&self) -> Config {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn save(&self, root: &Path, config: Config) -> Result<(), String> {
        let path = config_path(root);
        let temporary = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?;
        fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        fs::rename(temporary, path).map_err(|e| e.to_string())?;
        *self.config.lock().map_err(|e| e.to_string())? = config;
        Ok(())
    }

    pub fn stats_key(&self) -> Option<Key> {
        self.keys.lock().ok().and_then(|keys| keys.stats)
    }

    fn team_key(&self) -> Option<Key> {
        self.keys.lock().ok().and_then(|keys| keys.team)
    }
}

fn sync_folder_of(state: &AppState) -> Option<PathBuf> {
    state
        .sync_path
        .lock()
        .ok()
        .and_then(|path| path.clone())
        .filter(|folder| folder.is_dir() && *folder != state.root)
}

/// Shares this computer's counts. With encryption on and no key, nothing is
/// written rather than falling back to plain text.
pub fn publish(state: &AppState, stats: &DeviceStats) {
    let config = state.sharing.config();
    if let Some(folder) = sync_folder_of(state) {
        let key = state.sharing.stats_key();
        if !config.encrypt_stats || key.is_some() {
            if let Err(error) = sync::publish_stats(&folder, stats, key.as_ref()) {
                eprintln!("MacrosInSync: could not sync statistics: {error}");
            }
        }
    }
    if let (Some(membership), Some(key)) = (config.team, state.sharing.team_key()) {
        // A missing folder may be a cloud app that has not started yet.
        if membership.folder.is_dir() {
            let member = team::summary(stats, &membership.name, membership.share_names);
            if let Err(error) =
                team::publish(&membership.folder, &membership.file_id, &key, &member)
            {
                eprintln!("MacrosInSync: could not share team statistics: {error}");
            }
        }
    }
}

fn republish(state: &AppState, app: &AppHandle) -> Result<(), String> {
    let stats = state.stats.lock().map_err(|e| e.to_string())?.clone();
    publish(state, &stats);
    let _ = app.emit("stats-updated", ());
    Ok(())
}

#[derive(Serialize)]
pub struct TeamStatus {
    name: String,
    share_names: bool,
    folder: String,
    problem: Option<String>,
}

#[derive(Serialize)]
pub struct SharingStatus {
    encrypted: bool,
    key_missing: bool,
    /// Computers whose statistics this one cannot read.
    locked: usize,
    team: Option<TeamStatus>,
}

#[tauri::command]
pub fn get_sharing(state: State<'_, AppState>) -> Result<SharingStatus, String> {
    let config = state.sharing.config();
    let key = state.sharing.stats_key();
    let own = state
        .stats
        .lock()
        .map_err(|e| e.to_string())?
        .device_id
        .clone();
    let locked =
        sync_folder_of(&state).map_or(0, |folder| sync::other_stats(&folder, &own, key.as_ref()).1);
    let team = config.team.map(|membership| TeamStatus {
        problem: if state.sharing.team_key().is_none() {
            Some("The team key is not in the keychain. Leave the team and join it again.".into())
        } else if !membership.folder.is_dir() {
            Some("The team folder is not available. Check your cloud app.".into())
        } else {
            None
        },
        name: membership.name,
        share_names: membership.share_names,
        folder: membership.folder.to_string_lossy().into_owned(),
    });
    Ok(SharingStatus {
        encrypted: config.encrypt_stats,
        key_missing: config.encrypt_stats && key.is_none(),
        locked,
        team,
    })
}

fn use_stats_key(state: &AppState, app: &AppHandle, key: Key) -> Result<(), String> {
    store_key(STATS_ACCOUNT, vault::STATS_CODE, &key)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.stats = Some(key);
    let mut config = state.sharing.config();
    config.encrypt_stats = true;
    state.sharing.save(&state.root, config)?;
    republish(state, app)
}

/// Returns the key to enter on your other computers.
#[tauri::command]
pub fn enable_stats_encryption(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if sync_folder_of(&state).is_some_and(|folder| sync::has_encrypted_stats(&folder)) {
        return Err("Another computer already encrypts statistics. Enter its key instead.".into());
    }
    let key = vault::new_key();
    use_stats_key(&state, &app, key)?;
    Ok(vault::to_code(vault::STATS_CODE, &key))
}

#[tauri::command]
pub fn enter_stats_key(
    code: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let key = vault::from_code(vault::STATS_CODE, &code)?;
    if sync_folder_of(&state).is_some_and(|folder| {
        sync::has_encrypted_stats(&folder) && !sync::opens_any_stats(&folder, &key)
    }) {
        return Err("That key does not open the statistics in your sync folder.".into());
    }
    use_stats_key(&state, &app, key)
}

#[tauri::command]
pub fn show_stats_key(state: State<'_, AppState>) -> Result<String, String> {
    let key = state.sharing.stats_key().ok_or(KEY_MISSING)?;
    Ok(vault::to_code(vault::STATS_CODE, &key))
}

#[tauri::command]
pub fn disable_stats_encryption(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut config = state.sharing.config();
    config.encrypt_stats = false;
    state.sharing.save(&state.root, config)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.stats = None;
    forget_key(STATS_ACCOUNT);
    republish(&state, &app)
}

fn member_name(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(team::MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err("Enter the name your team will see.".into());
    }
    Ok(name)
}

fn join(
    state: &AppState,
    app: &AppHandle,
    key: Key,
    folder: PathBuf,
    name: String,
    share_names: bool,
) -> Result<(), String> {
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    store_key(TEAM_ACCOUNT, vault::TEAM_CODE, &key)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.team = Some(key);
    let mut config = state.sharing.config();
    // Random, so the file name says nothing about who it belongs to.
    let file_id = vault::new_key()[..12]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    config.team = Some(Membership {
        folder,
        file_id,
        name,
        share_names,
    });
    state.sharing.save(&state.root, config)?;
    republish(state, app)
}

/// Returns the invite code.
#[tauri::command]
pub fn create_team(
    name: String,
    share_names: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if state.sharing.config().team.is_some() {
        return Err("Leave your current team first.".into());
    }
    let name = member_name(&name)?;
    let folder = sync_folder_of(&state)
        .ok_or("Connect a sync folder first.")?
        .join(TEAM_DIR);
    if team::has_members(&folder) {
        return Err("This folder already has a team. Join it with its invite code.".into());
    }
    let key = vault::new_key();
    join(&state, &app, key, folder, name, share_names)?;
    Ok(vault::to_code(vault::TEAM_CODE, &key))
}

/// The team folder at or inside `folder` that `key` opens.
fn team_folder(folder: &Path, key: &Key) -> Option<PathBuf> {
    [folder.to_path_buf(), folder.join(TEAM_DIR)]
        .into_iter()
        .find(|candidate| !team::read(candidate, key).0.is_empty())
}

/// Uses the team in your sync folder, or asks for the folder shared with you.
/// Returns false when no folder was picked.
#[tauri::command]
pub async fn join_team(
    code: String,
    name: String,
    share_names: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    if state.sharing.config().team.is_some() {
        return Err("Leave your current team first.".into());
    }
    let name = member_name(&name)?;
    let key = vault::from_code(vault::TEAM_CODE, &code)?;
    let folder = match sync_folder_of(&state).and_then(|folder| team_folder(&folder, &key)) {
        Some(folder) => folder,
        None => {
            let Some(picked) = app
                .dialog()
                .file()
                .set_title("Choose the team folder shared with you")
                .blocking_pick_folder()
            else {
                return Ok(false);
            };
            let picked = picked.into_path().map_err(|e| e.to_string())?;
            team_folder(&picked, &key).ok_or(
                "No team for this code in that folder. Check that your cloud app has downloaded it.",
            )?
        }
    };
    join(&state, &app, key, folder, name, share_names)?;
    Ok(true)
}

#[tauri::command]
pub fn update_team(
    name: String,
    share_names: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut config = state.sharing.config();
    let membership = config.team.as_mut().ok_or("You are not in a team.")?;
    membership.name = member_name(&name)?;
    membership.share_names = share_names;
    state.sharing.save(&state.root, config)?;
    republish(&state, &app)
}

#[tauri::command]
pub fn show_team_code(state: State<'_, AppState>) -> Result<String, String> {
    let key = state.sharing.team_key().ok_or(KEY_MISSING)?;
    Ok(vault::to_code(vault::TEAM_CODE, &key))
}

/// Removes this computer's statistics from the team folder, and its key.
#[tauri::command]
pub fn leave_team(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let mut config = state.sharing.config();
    if let Some(membership) = config.team.take() {
        if membership.folder.is_dir() {
            team::leave(&membership.folder, &membership.file_id)?;
        }
    }
    state.sharing.save(&state.root, config)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.team = None;
    forget_key(TEAM_ACCOUNT);
    let _ = app.emit("stats-updated", ());
    Ok(())
}

#[derive(Serialize)]
pub struct TeamEntry {
    own: bool,
    #[serde(flatten)]
    member: team::Member,
}

#[derive(Serialize, Default)]
pub struct TeamReport {
    entries: Vec<TeamEntry>,
    locked: usize,
}

#[tauri::command]
pub async fn get_team(state: State<'_, AppState>) -> Result<TeamReport, String> {
    let (Some(membership), Some(key)) = (state.sharing.config().team, state.sharing.team_key())
    else {
        return Ok(TeamReport::default());
    };
    let (members, locked) = team::read(&membership.folder, &key);
    Ok(TeamReport {
        entries: members
            .into_iter()
            .map(|(id, member)| TeamEntry {
                own: id == membership.file_id,
                member,
            })
            .collect(),
        locked,
    })
}
