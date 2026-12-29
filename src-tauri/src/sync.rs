//! Reconciles the local libraries with the sync folder.
//!
//! Each library is compared with the copy both sides last agreed on
//! (`sync-base.json`, local to this computer), so a change on one side is
//! applied and only changes on both sides become a conflict.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{normalize_hotkey, plan_sync, same_content, Library, LoadIssue, SyncStep};
use crate::stats::DeviceStats;
use crate::vault::{self, Key};
use crate::{backup_library, library_file_path, load_libraries_checked, write_library};

const INCOMING: &str = "-incoming";
const COPY_NAME: &str = " (sync copy)";
const STATS_DIR: &str = "stats";
const SEALED: &str = "enc";
const MAX_STATS_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
struct SyncBase {
    folder: PathBuf,
    libraries: BTreeMap<String, Library>,
}

pub struct SyncOutcome {
    /// Whether the in-memory libraries changed.
    pub local_changed: bool,
    pub issues: Vec<LoadIssue>,
}

fn base_path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("sync-base.json")
}

fn load_base(root: &Path, folder: &Path) -> SyncBase {
    fs::read(base_path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<SyncBase>(&bytes).ok())
        // A different folder has its own history.
        .filter(|base| base.folder == folder)
        .unwrap_or_else(|| SyncBase {
            folder: folder.to_path_buf(),
            libraries: BTreeMap::new(),
        })
}

fn save_base(root: &Path, base: &SyncBase) -> Result<(), String> {
    let path = base_path(root);
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(base).map_err(|e| e.to_string())?;
    fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())
}

fn stats_context(id: &str) -> String {
    format!("stats/{id}")
}

fn read_stats(path: &Path, key: Option<&Key>) -> Option<DeviceStats> {
    if fs::metadata(path).ok()?.len() > MAX_STATS_BYTES {
        return None;
    }
    let mut bytes = fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e == SEALED) {
        let id = path.file_stem()?.to_str()?;
        bytes = vault::open(key?, &stats_context(id), &bytes).ok()?;
    }
    serde_json::from_slice(&bytes).ok()
}

/// Publishes this computer's counts, encrypted when there is a key. Each
/// computer writes and removes only its own files.
pub fn publish_stats(folder: &Path, stats: &DeviceStats, key: Option<&Key>) -> Result<(), String> {
    let directory = folder.join(STATS_DIR);
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let plain = directory.join(format!("{}.json", stats.device_id));
    let sealed = directory.join(format!("{}.{SEALED}", stats.device_id));
    let (target, other) = match key {
        Some(_) => (&sealed, &plain),
        None => (&plain, &sealed),
    };
    let bytes = serde_json::to_vec(stats).map_err(|e| e.to_string())?;
    let unchanged = read_stats(target, key)
        .and_then(|old| serde_json::to_vec(&old).ok())
        .is_some_and(|old| old == bytes);
    if !unchanged {
        let written = match key {
            Some(key) => vault::seal(key, &stats_context(&stats.device_id), &bytes)?,
            None => bytes,
        };
        let temporary = target.with_extension("tmp");
        fs::write(&temporary, written).map_err(|e| e.to_string())?;
        fs::rename(temporary, target).map_err(|e| e.to_string())?;
    }
    // The old copy goes only once the new one reads back.
    if read_stats(target, key).is_none() {
        return Err("The new statistics file could not be read back.".into());
    }
    remove_file_if_present(other.clone())
}

fn stats_files(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder.join(STATS_DIR)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == extension))
        .collect()
}

pub fn has_encrypted_stats(folder: &Path) -> bool {
    !stats_files(folder, SEALED).is_empty()
}

pub fn opens_any_stats(folder: &Path, key: &Key) -> bool {
    stats_files(folder, SEALED)
        .iter()
        .any(|path| read_stats(path, Some(key)).is_some())
}

/// The other computers in your device group: those whose statistics your key
/// opens. Entering the key on a computer is what adds it, so a plain file, such
/// as a teammate's in a shared folder, never counts as yours.
pub fn group_stats(folder: &Path, own_id: &str, key: Option<&Key>) -> Vec<DeviceStats> {
    let Some(key) = key else {
        return Vec::new();
    };
    let mut devices = BTreeMap::new();
    for path in stats_files(folder, SEALED) {
        if let Some(mut stats) = read_stats(&path, Some(key)).filter(|s| s.device_id != own_id) {
            crate::stats::fill_totals(&mut stats);
            devices.insert(stats.device_id.clone(), stats);
        }
    }
    devices.into_values().collect()
}

/// The other computers' counts, and how many are encrypted with a key this
/// computer does not have. A file still downloading is left out.
pub fn other_stats(folder: &Path, own_id: &str, key: Option<&Key>) -> (Vec<DeviceStats>, usize) {
    let mut devices: BTreeMap<String, DeviceStats> = BTreeMap::new();
    let mut locked = 0;
    // Encrypted last, so it wins over a plain file left from before.
    let plain = stats_files(folder, "json");
    for path in plain.into_iter().chain(stats_files(folder, SEALED)) {
        if path.file_stem().is_some_and(|stem| stem == own_id) {
            continue;
        }
        match read_stats(&path, key) {
            Some(mut stats) if stats.device_id != own_id => {
                crate::stats::fill_totals(&mut stats);
                devices.insert(stats.device_id.clone(), stats);
            }
            None if path.extension().is_some_and(|e| e == SEALED) => locked += 1,
            _ => {}
        }
    }
    (devices.into_values().collect(), locked)
}

pub fn clear_base(root: &Path) {
    // Absent is the normal case.
    let _ = fs::remove_file(base_path(root));
}

/// Records that the user has seen the sync copy, so that whatever they keep is
/// pushed instead of raising the same conflict again.
pub fn record_resolution(
    root: &Path,
    folder: &Path,
    local_id: &str,
    incoming: &Library,
) -> Result<(), String> {
    let mut seen = incoming.clone();
    seen.id = local_id.to_string();
    if let Some(name) = seen.name.strip_suffix(COPY_NAME) {
        seen.name = name.to_string();
    }
    let mut base = load_base(root, folder);
    base.libraries.insert(local_id.to_string(), seen);
    save_base(root, &base)
}

/// IDs become file names, so one from a shared folder must not leave it.
fn is_syncable_id(id: &str) -> bool {
    !id.is_empty() && !id.ends_with(INCOMING) && !id.contains(['/', '\\']) && !id.contains("..")
}

fn unreadable_ids(issues: &[LoadIssue]) -> HashSet<String> {
    issues
        .iter()
        .filter_map(|issue| issue.file_name.strip_suffix(".json"))
        .map(str::to_string)
        .collect()
}

fn read_remote(folder: &Path) -> (BTreeMap<String, Library>, Vec<LoadIssue>) {
    let (found, issues) = load_libraries_checked(folder, "sync folder");
    let mut remote = BTreeMap::new();
    for library in found {
        if is_syncable_id(&library.id) {
            remote.entry(library.id.clone()).or_insert(library);
        }
    }
    // Cloud clients can leave renamed duplicates; `<id>.json` is the real one.
    for (id, library) in remote.iter_mut() {
        let own = fs::read(library_file_path(folder, id))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Library>(&bytes).ok());
        if let Some(mut own) = own.filter(|own| &own.id == id) {
            for m in &mut own.macros {
                m.hotkey = normalize_hotkey(&m.hotkey);
            }
            *library = own;
        }
    }
    (remote, issues)
}

fn remove_file_if_present(path: PathBuf) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// Removes a conflict copy that no longer has anything to say.
fn drop_copy(libraries: &mut Vec<Library>, root: &Path, id: &str) -> Result<bool, String> {
    let copy_id = format!("{id}{INCOMING}");
    let Some(position) = libraries.iter().position(|l| l.id == copy_id) else {
        return Ok(false);
    };
    backup_library(root, &libraries[position])?;
    remove_file_if_present(library_file_path(root, &copy_id))?;
    libraries.remove(position);
    Ok(true)
}

fn apply(
    step: SyncStep,
    id: &str,
    libraries: &mut Vec<Library>,
    remote: Option<&Library>,
    base: &mut BTreeMap<String, Library>,
    root: &Path,
    folder: &Path,
) -> Result<bool, String> {
    let position = libraries.iter().position(|l| l.id == id);
    let mut changed = false;
    match step {
        SyncStep::Forget => {
            base.remove(id);
        }
        SyncStep::Record => {
            if let Some(local) = position.map(|i| libraries[i].clone()) {
                base.insert(id.into(), local);
            }
            changed = drop_copy(libraries, root, id)?;
        }
        SyncStep::TakeRemote => {
            let Some(remote) = remote else {
                return Ok(false);
            };
            if let Some(i) = position {
                backup_library(root, &libraries[i])?;
            }
            write_library(root, remote)?;
            match position {
                Some(i) => libraries[i] = remote.clone(),
                None => libraries.push(remote.clone()),
            }
            base.insert(id.into(), remote.clone());
            drop_copy(libraries, root, id)?;
            changed = true;
        }
        SyncStep::PushLocal => {
            let Some(local) = position.map(|i| libraries[i].clone()) else {
                return Ok(false);
            };
            write_library(folder, &local)?;
            base.insert(id.into(), local);
            changed = drop_copy(libraries, root, id)?;
        }
        SyncStep::DeleteLocal => {
            if let Some(i) = position {
                backup_library(root, &libraries[i])?;
                remove_file_if_present(library_file_path(root, id))?;
                libraries.remove(i);
                changed = true;
            }
            base.remove(id);
            changed |= drop_copy(libraries, root, id)?;
        }
        SyncStep::DeleteRemote => {
            if let Some(remote) = remote {
                backup_library(root, remote)?;
            }
            remove_file_if_present(library_file_path(folder, id))?;
            base.remove(id);
        }
        SyncStep::Conflict => {
            let Some(remote) = remote else {
                return Ok(false);
            };
            let mut copy = remote.clone();
            copy.id = format!("{id}{INCOMING}");
            copy.name = format!("{}{COPY_NAME}", remote.name);
            copy.source = "imported".into();
            let existing = libraries.iter().position(|l| l.id == copy.id);
            if existing.is_some_and(|i| same_content(&libraries[i], &copy)) {
                return Ok(false);
            }
            write_library(root, &copy)?;
            match existing {
                Some(i) => libraries[i] = copy,
                None => libraries.push(copy),
            }
            changed = true;
        }
    }
    Ok(changed)
}

/// Brings `libraries`, the local files and the sync folder into agreement. The
/// caller holds the libraries lock for the whole call.
pub fn reconcile(
    libraries: &mut Vec<Library>,
    root: &Path,
    folder: &Path,
) -> Result<SyncOutcome, String> {
    // An unreadable folder must never look like an empty one.
    fs::read_dir(folder).map_err(|e| format!("Could not read the sync folder: {e}"))?;
    let (remote, mut issues) = read_remote(folder);
    let (_, local_issues) = load_libraries_checked(root, "local");

    // A file that cannot be parsed, perhaps half downloaded, is not a deletion.
    let mut skipped = unreadable_ids(&issues);
    skipped.extend(unreadable_ids(&local_issues));
    issues.extend(local_issues);

    let mut base = load_base(root, folder);
    // A folder with no libraries at all was reset or replaced: fill it again
    // rather than deleting everything here.
    if remote.is_empty() && skipped.is_empty() {
        base.libraries.clear();
    }

    let ids: BTreeSet<String> = libraries
        .iter()
        .map(|l| l.id.clone())
        .chain(remote.keys().cloned())
        .chain(base.libraries.keys().cloned())
        .filter(|id| is_syncable_id(id) && !skipped.contains(id))
        .collect();

    let mut local_changed = false;
    for id in ids {
        let step = plan_sync(
            libraries.iter().find(|l| l.id == id),
            remote.get(&id),
            base.libraries.get(&id),
        );
        match apply(
            step,
            &id,
            libraries,
            remote.get(&id),
            &mut base.libraries,
            root,
            folder,
        ) {
            Ok(changed) => local_changed |= changed,
            Err(error) => issues.push(LoadIssue {
                file_name: format!("{id}.json"),
                location: "sync".into(),
                error,
            }),
        }
    }

    libraries.sort_by_key(|l| l.name.to_lowercase());
    save_base(root, &base)?;
    Ok(SyncOutcome {
        local_changed,
        issues,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_computers_holding_your_key_are_in_your_group() {
        let folder = std::env::temp_dir().join(format!("mis-group-{}", std::process::id()));
        let (mine, theirs) = (crate::vault::new_key(), crate::vault::new_key());
        let computer = |id: &str| crate::stats::DeviceStats {
            device_id: id.into(),
            ..Default::default()
        };
        for (id, key) in [
            ("own", Some(&mine)),
            ("laptop", Some(&mine)),
            ("teammate", None),
            ("stranger", Some(&theirs)),
        ] {
            super::publish_stats(&folder, &computer(id), key).unwrap();
        }
        let group = super::group_stats(&folder, "own", Some(&mine));
        assert_eq!(group.len(), 1);
        assert_eq!(group[0].device_id, "laptop");
        assert!(super::group_stats(&folder, "own", None).is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    use super::*;

    #[test]
    fn encrypting_replaces_only_this_computers_plain_file() {
        let folder = std::env::temp_dir().join(format!("mis-stats-{}", std::process::id()));
        let stats = |id: &str| DeviceStats {
            device_id: id.into(),
            device_name: "Studio".into(),
            ..DeviceStats::default()
        };
        publish_stats(&folder, &stats("mine"), None).unwrap();
        publish_stats(&folder, &stats("other"), None).unwrap();
        let key = vault::new_key();
        publish_stats(&folder, &stats("mine"), Some(&key)).unwrap();

        let directory = folder.join(STATS_DIR);
        assert!(!directory.join("mine.json").exists());
        assert!(directory.join("other.json").exists());
        assert_eq!(other_stats(&folder, "other", Some(&key)).0.len(), 1);
        assert_eq!(other_stats(&folder, "other", None).1, 1);
        fs::remove_dir_all(folder).unwrap();
    }

    struct Computer {
        root: PathBuf,
        libraries: Vec<Library>,
    }

    impl Computer {
        fn new(dir: &Path, name: &str) -> Self {
            let root = dir.join(name).join("libraries");
            fs::create_dir_all(&root).unwrap();
            Self {
                root,
                libraries: Vec::new(),
            }
        }

        fn save(&mut self, id: &str, name: &str) {
            let library = Library {
                schema_version: 1,
                id: id.into(),
                name: name.into(),
                author: None,
                version: None,
                updated_at_ms: None,
                macros: vec![],
                source: "local".into(),
            };
            write_library(&self.root, &library).unwrap();
            self.libraries.retain(|l| l.id != id);
            self.libraries.push(library);
        }

        fn delete(&mut self, id: &str) {
            fs::remove_file(library_file_path(&self.root, id)).unwrap();
            self.libraries.retain(|l| l.id != id);
        }

        fn sync(&mut self, folder: &Path) {
            reconcile(&mut self.libraries, &self.root, folder).unwrap();
        }

        fn names(&self) -> Vec<&str> {
            self.libraries.iter().map(|l| l.name.as_str()).collect()
        }

        fn backups(&self) -> usize {
            fs::read_dir(self.root.parent().unwrap().join("backups"))
                .map(|entries| entries.count())
                .unwrap_or(0)
        }
    }

    /// Two computers sharing one folder that already holds `desk` and `other`.
    fn pair(test: &str) -> (PathBuf, PathBuf, Computer, Computer) {
        let dir = std::env::temp_dir().join(format!("misy-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let folder = dir.join("shared");
        fs::create_dir_all(&folder).unwrap();
        let mut a = Computer::new(&dir, "a");
        let mut b = Computer::new(&dir, "b");
        a.save("desk", "Desk");
        a.save("other", "Other");
        a.sync(&folder);
        b.sync(&folder);
        (dir, folder, a, b)
    }

    #[test]
    fn a_change_on_one_computer_reaches_the_other_without_a_conflict() {
        let (dir, folder, mut a, mut b) = pair("edit");
        a.save("desk", "Desk v2");
        a.sync(&folder);
        b.sync(&folder);
        assert_eq!(b.names(), ["Desk v2", "Other"]);
        assert_eq!(b.backups(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_deletion_reaches_the_other_computer_and_keeps_a_backup() {
        let (dir, folder, mut a, mut b) = pair("delete");
        a.delete("desk");
        a.sync(&folder);
        assert!(!library_file_path(&folder, "desk").exists());
        b.sync(&folder);
        assert_eq!(b.names(), ["Other"]);
        assert!(b.backups() >= 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_renamed_file_replaces_the_old_one_on_the_other_computer() {
        let (dir, folder, mut a, mut b) = pair("rename");
        a.delete("desk");
        a.save("office", "Desk");
        a.sync(&folder);
        assert!(!library_file_path(&folder, "desk").exists());
        assert!(library_file_path(&folder, "office").exists());
        b.sync(&folder);
        assert!(!library_file_path(&b.root, "desk").exists());
        assert!(library_file_path(&b.root, "office").exists());
        assert_eq!(b.names(), ["Desk", "Other"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn changes_on_both_computers_conflict_until_resolved() {
        let (dir, folder, mut a, mut b) = pair("conflict");
        a.save("desk", "From A");
        a.sync(&folder);
        b.save("desk", "From B");
        b.sync(&folder);
        assert_eq!(b.names(), ["From A (sync copy)", "From B", "Other"]);

        // Keep local: the copy goes and the local library is pushed.
        let copy = b
            .libraries
            .iter()
            .find(|l| l.id == "desk-incoming")
            .unwrap()
            .clone();
        record_resolution(&b.root, &folder, "desk", &copy).unwrap();
        b.delete("desk-incoming");
        b.sync(&folder);
        a.sync(&folder);
        assert_eq!(a.names(), ["From B", "Other"]);
        assert_eq!(b.names(), ["From B", "Other"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_half_written_file_is_not_a_deletion() {
        let (dir, folder, _a, mut b) = pair("partial");
        fs::write(library_file_path(&folder, "desk"), b"{").unwrap();
        b.sync(&folder);
        assert_eq!(b.names(), ["Desk", "Other"]);
        assert!(library_file_path(&folder, "desk").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_emptied_folder_is_filled_again() {
        let (dir, folder, _a, mut b) = pair("empty");
        fs::remove_dir_all(&folder).unwrap();
        fs::create_dir_all(&folder).unwrap();
        b.sync(&folder);
        assert_eq!(b.names(), ["Desk", "Other"]);
        assert!(library_file_path(&folder, "desk").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
