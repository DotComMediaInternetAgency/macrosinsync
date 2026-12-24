//! Where the statistics keys are kept on this computer.
//!
//! Windows uses Credential Manager. macOS uses a file only its user can read:
//! without an Apple Developer ID, the Keychain asks again after every update.

use std::path::Path;

use crate::vault::{self, Key};

#[cfg(any(target_os = "windows", target_os = "macos"))]
const SERVICE: &str = "com.macrosinsync.app";

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn entry(account: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, account).map_err(|e| e.to_string())
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn credential(account: &str, prefix: &str) -> Option<Key> {
    let code = entry(account).ok()?.get_password().ok()?;
    vault::from_code(prefix, &code).ok()
}

#[cfg(target_os = "windows")]
pub fn load(_root: &Path, account: &str, prefix: &str) -> Option<Key> {
    credential(account, prefix)
}

#[cfg(target_os = "windows")]
pub fn store(_root: &Path, account: &str, prefix: &str, key: &Key) -> Result<(), String> {
    entry(account)?
        .set_password(&vault::to_code(prefix, key))
        .map_err(|e| format!("Could not save the key: {e}"))
}

#[cfg(target_os = "windows")]
pub fn forget(_root: &Path, account: &str) {
    // Absent is the normal case.
    if let Ok(entry) = entry(account) {
        let _ = entry.delete_credential();
    }
}

#[cfg(not(target_os = "windows"))]
mod file {
    use std::collections::BTreeMap;
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};

    fn path(root: &Path) -> PathBuf {
        root.parent().unwrap_or(root).join("keys.json")
    }

    pub fn read(root: &Path) -> BTreeMap<String, String> {
        fs::read(path(root))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Readable by its owner only from the moment it exists.
    pub fn write(root: &Path, keys: &BTreeMap<String, String>) -> Result<(), String> {
        let target = path(root);
        let temporary = target.with_extension("json.tmp");
        let _ = fs::remove_file(&temporary);
        let bytes = serde_json::to_vec_pretty(keys).map_err(|e| e.to_string())?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .and_then(|mut file| file.write_all(&bytes))
            .map_err(|e| format!("Could not save the key: {e}"))?;
        fs::rename(temporary, target).map_err(|e| format!("Could not save the key: {e}"))
    }
}

#[cfg(not(target_os = "windows"))]
fn from_file(root: &Path, account: &str, prefix: &str) -> Option<Key> {
    vault::from_code(prefix, file::read(root).get(account)?).ok()
}

#[cfg(not(target_os = "windows"))]
pub fn load(root: &Path, account: &str, prefix: &str) -> Option<Key> {
    if let Some(key) = from_file(root, account, prefix) {
        return Some(key);
    }
    // Moves a key that an earlier build put in the Keychain, once.
    #[cfg(target_os = "macos")]
    if let Some(key) = credential(account, prefix) {
        if store(root, account, prefix, &key).is_ok()
            && from_file(root, account, prefix) == Some(key)
        {
            if let Ok(entry) = entry(account) {
                let _ = entry.delete_credential();
            }
        }
        return Some(key);
    }
    None
}

#[cfg(not(target_os = "windows"))]
pub fn store(root: &Path, account: &str, prefix: &str, key: &Key) -> Result<(), String> {
    let mut keys = file::read(root);
    keys.insert(account.into(), vault::to_code(prefix, key));
    file::write(root, &keys)
}

#[cfg(not(target_os = "windows"))]
pub fn forget(root: &Path, account: &str) {
    let mut keys = file::read(root);
    if keys.remove(account).is_some() {
        if let Err(error) = file::write(root, &keys) {
            eprintln!("MacrosInSync: {error}");
        }
    }
}

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keys_are_kept_where_only_their_owner_reads() {
        let dir = std::env::temp_dir().join(format!("mis-keys-{}", std::process::id()));
        let root = dir.join("libraries");
        std::fs::create_dir_all(&root).unwrap();
        let key = vault::new_key();
        store(&root, "team-key", vault::TEAM_CODE, &key).unwrap();
        assert_eq!(from_file(&root, "team-key", vault::TEAM_CODE), Some(key));
        let mode = std::fs::metadata(dir.join("keys.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        forget(&root, "team-key");
        assert_eq!(from_file(&root, "team-key", vault::TEAM_CODE), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
