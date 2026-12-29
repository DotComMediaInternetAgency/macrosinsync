//! Settings and commands for encrypted statistics: your own across computers,
//! and a team's. Where the keys are kept is in `keystore`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::stats::DeviceStats;
use crate::team::{Info, InfoState};
use crate::vault::{self, Key};
use crate::{keystore, sync, team, AppState};

const STATS_ACCOUNT: &str = "statistics-key";
const TEAM_ACCOUNT: &str = "team-key";
const TEAM_DIR: &str = "team";
const KEY_MISSING: &str = "The device code is no longer on this computer. Enter it again.";

#[derive(Clone, Serialize, Deserialize)]
struct Membership {
    folder: PathBuf,
    /// Names this computer's file in the team folder.
    file_id: String,
    name: String,
    share_names: bool,
    /// This computer made the team and manages it.
    #[serde(default)]
    creator: bool,
    /// The UTC day this computer joined; 0 for memberships from before.
    #[serde(default)]
    joined_day: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    encrypt_stats: bool,
    team: Option<Membership>,
}

#[derive(Default)]
struct Keys {
    /// The keychain has not answered yet, perhaps because it is asking the user.
    loading: bool,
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

impl Sharing {
    pub fn load(root: &Path) -> Self {
        let config: Config = fs::read(config_path(root))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let keys = Keys {
            loading: config.encrypt_stats || config.team.is_some(),
            ..Keys::default()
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

    fn loading(&self) -> bool {
        self.keys.lock().is_ok_and(|keys| keys.loading)
    }

    pub fn stats_key(&self) -> Option<Key> {
        self.keys.lock().ok().and_then(|keys| keys.stats)
    }

    fn team_key(&self) -> Option<Key> {
        self.keys.lock().ok().and_then(|keys| keys.team)
    }
}

/// Reads the keys away from the startup thread: macOS may first ask the user,
/// and the window and shortcuts must not wait for the answer.
pub fn load_keys(app: AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        if !state.sharing.loading() {
            return;
        }
        let config = state.sharing.config();
        let stats = config
            .encrypt_stats
            .then(|| keystore::load(&state.root, STATS_ACCOUNT, vault::STATS_CODE))
            .flatten();
        let team = config
            .team
            .as_ref()
            .and_then(|_| keystore::load(&state.root, TEAM_ACCOUNT, vault::TEAM_CODE));
        if let Ok(mut keys) = state.sharing.keys.lock() {
            keys.loading = false;
            // A key entered while waiting is newer than the stored one.
            keys.stats = keys.stats.or(stats);
            keys.team = keys.team.or(team);
        }
        if let Err(error) = republish(&state, &app) {
            eprintln!("MacrosInSync: could not share statistics: {error}");
        }
    });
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
        // A closed team, or one with a new code, gets nothing more from here.
        let welcome = match team::info(&membership.folder, &key) {
            InfoState::Missing => true,
            InfoState::Open(info) => !info.closed,
            InfoState::Locked => false,
        };
        if membership.folder.is_dir() && welcome {
            let mut member = team::summary(
                stats,
                &membership.name,
                membership.share_names,
                state.driver.utc_offset_secs(),
            );
            member.joined_day = membership.joined_day;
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

/// This computer's membership and the members' statistics, while the team is
/// open and can be read.
pub fn team_members(state: &AppState) -> Option<(String, Vec<(String, team::Member)>)> {
    let membership = state.sharing.config().team?;
    let key = state.sharing.team_key()?;
    let open = match team::info(&membership.folder, &key) {
        InfoState::Missing => membership.folder.is_dir(),
        InfoState::Open(info) => !info.closed,
        InfoState::Locked => false,
    };
    let members = team::read(&membership.folder, &key).0;
    (open && !members.is_empty()).then_some((membership.file_id, members))
}

#[derive(Serialize)]
pub struct TeamStatus {
    name: String,
    team_name: String,
    creator: bool,
    /// "ok", "new_code", "closed" or "unavailable".
    state: &'static str,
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
    /// This computer's name, offered as your name when creating or joining.
    default_name: String,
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
    adopt_team(&state);
    let team = state.sharing.config().team.map(|membership| {
        let info = state
            .sharing
            .team_key()
            .map(|key| team::info(&membership.folder, &key));
        let (status, problem) = match &info {
            None if state.sharing.loading() => (
                "unavailable",
                Some("Reading the key. If macOS asks for your Keychain once, choose Always Allow."),
            ),
            None => (
                "unavailable",
                Some(
                    "The team key is no longer on this computer. Leave the team and join it again.",
                ),
            ),
            _ if !membership.folder.is_dir() => (
                "unavailable",
                Some("The team folder is not available. Check your cloud app."),
            ),
            Some(InfoState::Locked) => (
                "new_code",
                Some("The team has a new invite code. Enter it to keep sharing."),
            ),
            Some(InfoState::Open(info)) if info.closed => (
                "closed",
                Some("The creator has closed this team. Leave it to start or join another."),
            ),
            _ => ("ok", None),
        };
        TeamStatus {
            team_name: match info {
                Some(InfoState::Open(info)) => info.name,
                _ => "Your team".into(),
            },
            creator: membership.creator,
            state: status,
            problem: problem.map(String::from),
            name: membership.name,
            share_names: membership.share_names,
            folder: membership.folder.to_string_lossy().into_owned(),
        }
    });
    Ok(SharingStatus {
        encrypted: config.encrypt_stats,
        key_missing: config.encrypt_stats && key.is_none() && !state.sharing.loading(),
        locked,
        team,
        default_name: state
            .driver
            .device_name()
            .chars()
            .take(team::MAX_NAME_CHARS)
            .collect(),
    })
}

fn use_stats_key(state: &AppState, app: &AppHandle, key: Key) -> Result<(), String> {
    keystore::store(&state.root, STATS_ACCOUNT, vault::STATS_CODE, &key)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.stats = Some(key);
    let mut config = state.sharing.config();
    config.encrypt_stats = true;
    state.sharing.save(&state.root, config)?;
    republish(state, app)?;
    crate::achievements::check_later(app, false);
    Ok(())
}

/// Returns the key to enter on your other computers.
#[tauri::command]
pub fn enable_stats_encryption(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if sync_folder_of(&state).is_some_and(|folder| sync::has_encrypted_stats(&folder)) {
        return Err(
            "Your sync folder already has a device group. Add this computer with its code instead."
                .into(),
        );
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
        return Err("That code does not match any device group in your sync folder.".into());
    }
    use_stats_key(&state, &app, key)
}

/// Starts the device group over with a new code, which leaves out every
/// computer until it enters that code.
#[tauri::command]
pub fn new_stats_key(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let key = vault::new_key();
    use_stats_key(&state, &app, key)?;
    Ok(vault::to_code(vault::STATS_CODE, &key))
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
    keystore::forget(&state.root, STATS_ACCOUNT);
    republish(&state, &app)
}

fn member_name(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(team::MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err("Enter the name your team will see.".into());
    }
    Ok(name)
}

/// A team made before it had a creator on record: the computer that keeps it in
/// its own sync folder, alone so far, made it.
fn adopt_team(state: &AppState) {
    let mut config = state.sharing.config();
    let (Some(membership), Some(key)) = (config.team.as_mut(), state.sharing.team_key()) else {
        return;
    };
    let own_folder = sync_folder_of(state).map(|folder| folder.join(TEAM_DIR));
    if membership.creator
        || own_folder.as_ref() != Some(&membership.folder)
        || team::info(&membership.folder, &key) != InfoState::Missing
    {
        return;
    }
    let (members, locked) = team::read(&membership.folder, &key);
    if locked > 0 || members.iter().any(|(id, _)| *id != membership.file_id) {
        return;
    }
    let info = Info {
        name: "Your team".into(),
        closed: false,
    };
    if team::write_info(&membership.folder, &key, &info).is_ok() {
        membership.creator = true;
        if let Err(error) = state.sharing.save(&state.root, config) {
            eprintln!("MacrosInSync: could not record the team's creator: {error}");
        }
    }
}

fn join(
    state: &AppState,
    app: &AppHandle,
    key: Key,
    folder: PathBuf,
    name: String,
    share_names: bool,
    creator: bool,
) -> Result<(), String> {
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    keystore::store(&state.root, TEAM_ACCOUNT, vault::TEAM_CODE, &key)?;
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
        creator,
        joined_day: team::local_day(
            crate::model::now_millis() / 1_000,
            state.driver.utc_offset_secs(),
        ),
    });
    state.sharing.save(&state.root, config)?;
    republish(state, app)
}

/// Returns the invite code.
#[tauri::command]
pub fn create_team(
    team_name: String,
    name: String,
    share_names: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    if state.sharing.config().team.is_some() {
        return Err("Leave your current team first.".into());
    }
    let name = member_name(&name)?;
    let team_name = title(&team_name)?;
    let folder = sync_folder_of(&state)
        .ok_or("Connect a sync folder first.")?
        .join(TEAM_DIR);
    if team::occupied(&folder) {
        return Err("This folder already has a team. Join it with its invite code.".into());
    }
    let key = vault::new_key();
    let info = Info {
        name: team_name,
        closed: false,
    };
    team::write_info(&folder, &key, &info)?;
    join(&state, &app, key, folder, name, share_names, true)?;
    Ok(vault::to_code(vault::TEAM_CODE, &key))
}

/// The team folder at or inside `folder` that `key` opens.
fn team_folder(folder: &Path, key: &Key) -> Option<PathBuf> {
    [folder.to_path_buf(), folder.join(TEAM_DIR)]
        .into_iter()
        .find(|candidate| match team::info(candidate, key) {
            InfoState::Open(info) => !info.closed,
            InfoState::Missing => !team::read(candidate, key).0.is_empty(),
            InfoState::Locked => false,
        })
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
    join(&state, &app, key, folder, name, share_names, false)?;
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

fn title(name: &str) -> Result<String, String> {
    let name: String = name.trim().chars().take(team::MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err("Enter a name for the team.".into());
    }
    Ok(name)
}

/// The team this computer created, with its folder and key.
fn managed(state: &AppState) -> Result<(Membership, Key), String> {
    let membership = state
        .sharing
        .config()
        .team
        .ok_or("You are not in a team.")?;
    if !membership.creator {
        return Err("Only the computer that created the team can do this.".into());
    }
    if !membership.folder.is_dir() {
        return Err("The team folder is not available.".into());
    }
    let key = state.sharing.team_key().ok_or(KEY_MISSING)?;
    Ok((membership, key))
}

#[tauri::command]
pub fn rename_team(
    team_name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let (membership, key) = managed(&state)?;
    let info = Info {
        name: title(&team_name)?,
        closed: false,
    };
    team::write_info(&membership.folder, &key, &info)?;
    let _ = app.emit("stats-updated", ());
    Ok(())
}

/// Issues a new invite code, and removes the given members' statistics. Only
/// those given the new code can read or add anything from now on.
#[tauri::command]
pub fn new_team_code(
    remove: Vec<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let (membership, old) = managed(&state)?;
    let info = match team::info(&membership.folder, &old) {
        InfoState::Open(info) => info,
        _ => Info {
            name: "Your team".into(),
            closed: false,
        },
    };
    for id in remove.iter().filter(|id| **id != membership.file_id) {
        // Only the names this folder lists, never a path from elsewhere.
        if id.chars().all(|c| c.is_ascii_alphanumeric()) {
            team::leave(&membership.folder, id)?;
        }
    }
    let key = vault::new_key();
    keystore::store(&state.root, TEAM_ACCOUNT, vault::TEAM_CODE, &key)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.team = Some(key);
    team::write_info(&membership.folder, &key, &info)?;
    republish(&state, &app)?;
    Ok(vault::to_code(vault::TEAM_CODE, &key))
}

/// For a member, after the creator issued a new code.
#[tauri::command]
pub fn enter_team_code(
    code: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let membership = state
        .sharing
        .config()
        .team
        .ok_or("You are not in a team.")?;
    let key = vault::from_code(vault::TEAM_CODE, &code)?;
    if !matches!(team::info(&membership.folder, &key), InfoState::Open(info) if !info.closed) {
        return Err("That code does not open this team.".into());
    }
    keystore::store(&state.root, TEAM_ACCOUNT, vault::TEAM_CODE, &key)?;
    state.sharing.keys.lock().map_err(|e| e.to_string())?.team = Some(key);
    republish(&state, &app)
}

/// Ends the team for everyone, removing every member's statistics from it.
#[tauri::command]
pub fn close_team(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let (membership, key) = managed(&state)?;
    let name = match team::info(&membership.folder, &key) {
        InfoState::Open(info) => info.name,
        _ => String::new(),
    };
    team::close(&membership.folder, &key, &name)?;
    leave_team(app, state)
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
    keystore::forget(&state.root, TEAM_ACCOUNT);
    let _ = app.emit("stats-updated", ());
    Ok(())
}

#[derive(Serialize)]
pub struct TeamEntry {
    /// The member's file name, used to remove them.
    id: String,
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
                id,
                member,
            })
            .collect(),
        locked,
    })
}
