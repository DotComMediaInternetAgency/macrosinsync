//! What this computer does differently from the synced libraries: its own
//! shortcuts and on/off switches. Kept in app data, never in the sync folder.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{normalize_hotkey, now_millis, Library, MacroDef};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalMacro {
    /// Used instead of the shared shortcut; empty means none on this computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}

/// By macro id, so renaming a library or moving a macro keeps them.
pub type Overrides = BTreeMap<String, LocalMacro>;

fn path(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("macro-overrides.json")
}

/// A damaged file is set aside, not overwritten, and reported.
pub fn load(root: &Path) -> (Overrides, Option<String>) {
    let file = path(root);
    let Ok(bytes) = fs::read(&file) else {
        return (Overrides::new(), None);
    };
    match serde_json::from_slice(&bytes) {
        Ok(overrides) => (overrides, None),
        Err(error) => {
            let kept = file.with_extension(format!("damaged-{}.json", now_millis()));
            let _ = fs::rename(&file, &kept);
            (
                Overrides::new(),
                Some(format!(
                    "This computer's shortcuts and switches could not be read and were set aside: {error}"
                )),
            )
        }
    }
}

pub fn save(root: &Path, overrides: &Overrides) -> Result<(), String> {
    let file = path(root);
    let temporary = file.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(overrides).map_err(|e| e.to_string())?;
    fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    fs::rename(temporary, file).map_err(|e| e.to_string())
}

fn prune(overrides: &mut Overrides, id: &str) {
    if overrides.get(id) == Some(&LocalMacro::default()) {
        overrides.remove(id);
    }
}

/// `own` is None to follow the shared shortcut.
pub fn set_hotkey(overrides: &mut Overrides, id: &str, shared: &str, own: Option<String>) {
    let own = own
        .map(|hotkey| normalize_hotkey(&hotkey))
        .filter(|hotkey| hotkey != shared);
    overrides.entry(id.into()).or_default().hotkey = own;
    prune(overrides, id);
}

pub fn set_enabled(overrides: &mut Overrides, shared: &MacroDef, enabled: bool) {
    let off = !enabled;
    overrides.entry(shared.id.clone()).or_default().disabled =
        (off != shared.disabled).then_some(off);
    prune(overrides, &shared.id);
}

/// The macro as it behaves here.
pub fn applied(macro_def: &MacroDef, overrides: &Overrides) -> MacroDef {
    let mut applied = macro_def.clone();
    if let Some(own) = overrides.get(&macro_def.id) {
        if let Some(hotkey) = &own.hotkey {
            applied.hotkey = hotkey.clone();
        }
        applied.disabled = own.disabled.unwrap_or(applied.disabled);
    }
    applied
}

pub fn effective(libraries: &[Library], overrides: &Overrides) -> Vec<Library> {
    libraries
        .iter()
        .map(|library| Library {
            macros: library
                .macros
                .iter()
                .map(|m| applied(m, overrides))
                .collect(),
            ..library.clone()
        })
        .collect()
}

pub struct Bindings {
    /// Macros whose shortcut should be registered, with their library's id.
    pub bound: Vec<(String, MacroDef)>,
    /// Library id and reason, for each shortcut two macros ask for.
    pub clashes: Vec<(String, String)>,
}

/// Which macro each shortcut runs on this computer. A shortcut chosen here
/// wins over a shared one that arrived by sync. Sync copies get none.
pub fn bindings(libraries: &[Library], overrides: &Overrides) -> Bindings {
    let mut wanted: Vec<(String, MacroDef)> = libraries
        .iter()
        .filter(|l| !l.id.ends_with("-incoming"))
        .flat_map(|l| {
            l.macros
                .iter()
                .map(|m| (l.id.clone(), applied(m, overrides)))
        })
        .filter(|(_, m)| !m.disabled && !m.hotkey.is_empty())
        .collect();
    wanted.sort_by_key(|(_, m)| overrides.get(&m.id).is_none_or(|own| own.hotkey.is_none()));

    let mut taken: HashMap<String, String> = HashMap::new();
    let mut result = Bindings {
        bound: Vec::new(),
        clashes: Vec::new(),
    };
    for (library_id, m) in wanted {
        match taken.get(&m.hotkey.to_ascii_lowercase()) {
            Some(other) => result.clashes.push((
                library_id,
                format!(
                    "'{}' has no shortcut here: {} runs '{other}'.",
                    m.name, m.hotkey
                ),
            )),
            None => {
                taken.insert(m.hotkey.to_ascii_lowercase(), m.name.clone());
                result.bound.push((library_id, m));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn macro_def(id: &str, hotkey: &str) -> MacroDef {
        MacroDef {
            id: id.into(),
            name: id.into(),
            hotkey: hotkey.into(),
            ..MacroDef::default()
        }
    }

    fn library(macros: Vec<MacroDef>) -> Library {
        Library {
            schema_version: 1,
            id: "desk".into(),
            name: "Desk".into(),
            author: None,
            version: None,
            updated_at_ms: None,
            macros,
            source: "local".into(),
        }
    }

    #[test]
    fn a_choice_made_here_leaves_the_library_alone() {
        let libraries = vec![library(vec![macro_def("a", "Ctrl+1")])];
        let mut overrides = Overrides::new();
        set_hotkey(&mut overrides, "a", "Ctrl+1", Some("Ctrl+Numpad1".into()));
        assert_eq!(
            effective(&libraries, &overrides)[0].macros[0].hotkey,
            "Ctrl+Numpad1"
        );
        assert_eq!(libraries[0].macros[0].hotkey, "Ctrl+1");

        // Choosing what is already shared follows the shared shortcut again.
        set_hotkey(&mut overrides, "a", "Ctrl+1", Some("Ctrl+1".into()));
        assert!(overrides.is_empty());
    }

    #[test]
    fn a_computer_switches_a_macro_off_or_on_for_itself() {
        let mut shared = macro_def("a", "Ctrl+1");
        let mut overrides = Overrides::new();
        set_enabled(&mut overrides, &shared, false);
        assert!(applied(&shared, &overrides).disabled);
        set_enabled(&mut overrides, &shared, true);
        assert!(overrides.is_empty());

        shared.disabled = true;
        set_enabled(&mut overrides, &shared, true);
        assert!(!applied(&shared, &overrides).disabled);
    }

    #[test]
    fn a_shortcut_chosen_here_wins_over_a_shared_one() {
        let libraries = vec![library(vec![
            macro_def("new", "Ctrl+2"),
            macro_def("mine", "Ctrl+1"),
        ])];
        let mut overrides = Overrides::new();
        set_hotkey(&mut overrides, "mine", "Ctrl+1", Some("Ctrl+2".into()));
        let found = bindings(&libraries, &overrides);
        assert_eq!(found.bound.len(), 1);
        assert_eq!(found.bound[0].1.id, "mine");
        assert_eq!(found.clashes.len(), 1);
    }
}
