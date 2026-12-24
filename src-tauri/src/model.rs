use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use crate::platform::{parse_key_chord, WindowActionKind};

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const MAX_IMPORT_BYTES: usize = 1_048_576;
pub const MAX_ACTIONS_PER_MACRO: usize = 64;
pub const MAX_TYPE_TEXT_BYTES: usize = 4096;
pub const MAX_DELAY_MS: u64 = 30_000;
pub const MAX_TOTAL_DELAY_MS: u64 = 120_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    TypeText { text: String },
    KeyPress { key: String },
    Delay { milliseconds: u64 },
    WindowAction { action: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MacroDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub hotkey: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub actions: Vec<Action>,
    /// Switched off: its shortcut is not registered and the panel hides it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    /// Device names; absent on macros made before they were recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_by: Option<String>,
}

fn default_schema_version() -> u32 {
    CURRENT_SCHEMA_VERSION
}

fn local_source() -> String {
    "local".into()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub updated_at_ms: Option<u64>,
    #[serde(default)]
    pub macros: Vec<MacroDef>,
    #[serde(default = "local_source")]
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LoadIssue {
    pub file_name: String,
    pub location: String,
    pub error: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SyncConflict {
    pub local_id: String,
    pub incoming_id: String,
    pub library_name: String,
    pub local_macro_count: usize,
    pub incoming_macro_count: usize,
    pub local_updated_at_ms: Option<u64>,
    pub incoming_updated_at_ms: Option<u64>,
    pub differences: Vec<ConflictDiffItem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConflictDiffItem {
    pub macro_id: String,
    pub name: String,
    pub status: String, // "unchanged" | "modified" | "added_in_sync" | "only_in_local"
    pub local_summary: String,
    pub incoming_summary: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ShortcutCollision {
    pub macro_id: String,
    pub macro_name: String,
    pub hotkey: String,
    pub existing_macro_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnsupportedActionNote {
    pub macro_name: String,
    pub step_index: usize,
    pub kind: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImportPreview {
    pub file_name: String,
    pub file_path: String,
    pub valid: bool,
    pub parse_error: Option<String>,
    pub library: Option<Library>,
    pub collisions: Vec<ShortcutCollision>,
    pub unsupported_actions: Vec<UnsupportedActionNote>,
}

pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn normalize_hotkey(hotkey: &str) -> String {
    hotkey
        .split('+')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("+")
}

pub fn validate_action(action: &Action, step_number: usize) -> Result<(), String> {
    match action {
        Action::TypeText { text } => {
            if text.is_empty() {
                return Err(format!("Step {step_number:02}: Type text cannot be empty."));
            }
            if text.len() > MAX_TYPE_TEXT_BYTES {
                return Err(format!(
                    "Step {step_number:02}: Type text is limited to {MAX_TYPE_TEXT_BYTES} bytes."
                ));
            }
        }
        Action::KeyPress { key } => {
            parse_key_chord(key).map_err(|e| format!("Step {step_number:02}: {e}"))?;
        }
        Action::Delay { milliseconds } => {
            if *milliseconds == 0 || *milliseconds > MAX_DELAY_MS {
                return Err(format!(
                    "Step {step_number:02}: Delay must be between 1 and {MAX_DELAY_MS} ms."
                ));
            }
        }
        Action::WindowAction { action } => {
            if WindowActionKind::parse(action).is_none() {
                return Err(format!(
                    "Step {step_number:02}: Unsupported window action '{action}'."
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_macro(macro_def: &MacroDef) -> Result<(), String> {
    if macro_def.name.trim().is_empty() {
        return Err("Macro name cannot be empty.".into());
    }
    if macro_def.actions.len() > MAX_ACTIONS_PER_MACRO {
        return Err(format!(
            "A macro can contain at most {MAX_ACTIONS_PER_MACRO} steps."
        ));
    }
    let mut total_delay: u64 = 0;
    for (idx, action) in macro_def.actions.iter().enumerate() {
        validate_action(action, idx + 1)?;
        if let Action::Delay { milliseconds } = action {
            total_delay = total_delay.saturating_add(*milliseconds);
        }
    }
    if total_delay > MAX_TOTAL_DELAY_MS {
        return Err(format!(
            "Total delay across a macro is limited to {MAX_TOTAL_DELAY_MS} ms."
        ));
    }
    Ok(())
}

/// What to do with one library so that this computer and the sync folder agree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncStep {
    /// Gone on both sides.
    Forget,
    /// Both sides already match.
    Record,
    TakeRemote,
    PushLocal,
    DeleteLocal,
    DeleteRemote,
    /// Both sides changed since they last matched.
    Conflict,
}

/// Whether `id` is safe as a file name, here and on every computer that syncs.
pub fn is_file_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.ends_with("-incoming")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Whether two copies hold the same content, whenever and wherever they were saved.
pub fn same_content(a: &Library, b: &Library) -> bool {
    a.schema_version == b.schema_version
        && a.id == b.id
        && a.name == b.name
        && a.author == b.author
        && a.version == b.version
        && a.macros == b.macros
}

/// Three-way decision. `base` is the copy both sides last agreed on.
pub fn plan_sync(
    local: Option<&Library>,
    remote: Option<&Library>,
    base: Option<&Library>,
) -> SyncStep {
    let unchanged = |side: &Library| base.is_some_and(|base| same_content(base, side));
    match (local, remote) {
        (None, None) => SyncStep::Forget,
        (Some(local), Some(remote)) if same_content(local, remote) => SyncStep::Record,
        (Some(local), Some(_)) if unchanged(local) => SyncStep::TakeRemote,
        (Some(_), Some(remote)) if unchanged(remote) => SyncStep::PushLocal,
        (Some(_), Some(_)) => SyncStep::Conflict,
        // Deleted elsewhere, unless it was edited here since: an edit wins.
        (Some(local), None) if unchanged(local) => SyncStep::DeleteLocal,
        (Some(_), None) => SyncStep::PushLocal,
        (None, Some(remote)) if unchanged(remote) => SyncStep::DeleteRemote,
        (None, Some(_)) => SyncStep::TakeRemote,
    }
}

pub fn find_hotkey_conflict<'a>(
    libraries: &'a [Library],
    hotkey: &str,
    exclude_macro_id: Option<&str>,
) -> Option<&'a MacroDef> {
    let target = normalize_hotkey(hotkey).to_ascii_lowercase();
    if target.is_empty() {
        return None;
    }
    libraries
        .iter()
        .flat_map(|lib| lib.macros.iter())
        .find(|m| {
            if exclude_macro_id.is_some_and(|ex| ex == m.id) {
                return false;
            }
            normalize_hotkey(&m.hotkey).to_ascii_lowercase() == target
        })
}

pub fn inspect_raw_library_json(
    bytes: &[u8],
    file_name: String,
    file_path: String,
    existing_libraries: &[Library],
) -> ImportPreview {
    if bytes.len() > MAX_IMPORT_BYTES {
        return ImportPreview {
            file_name,
            file_path,
            valid: false,
            parse_error: Some(format!(
                "File exceeds the {MAX_IMPORT_BYTES}-byte import safety limit."
            )),
            library: None,
            collisions: vec![],
            unsupported_actions: vec![],
        };
    }

    let raw_val: serde_json::Value = match serde_json::from_slice(bytes) {
        Ok(v) => v,
        Err(e) => {
            return ImportPreview {
                file_name,
                file_path,
                valid: false,
                parse_error: Some(format!("This is not a valid library file: {e}")),
                library: None,
                collisions: vec![],
                unsupported_actions: vec![],
            };
        }
    };

    if let Some(sv) = raw_val.get("schema_version").and_then(|v| v.as_u64()) {
        if sv > u64::from(CURRENT_SCHEMA_VERSION) {
            return ImportPreview {
                file_name,
                file_path,
                valid: false,
                parse_error: Some(format!(
                    "Unsupported schema_version {sv}; this app supports up to version {CURRENT_SCHEMA_VERSION}."
                )),
                library: None,
                collisions: vec![],
                unsupported_actions: vec![],
            };
        }
    }

    // Scan for unknown action kinds before strict enum deserialization.
    let mut unsupported_actions = Vec::new();
    if let Some(macros) = raw_val.get("macros").and_then(|m| m.as_array()) {
        for m in macros {
            let m_name = m
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Unnamed macro")
                .to_string();
            if let Some(actions) = m.get("actions").and_then(|a| a.as_array()) {
                for (idx, act) in actions.iter().enumerate() {
                    let kind = act
                        .get("kind")
                        .and_then(|k| k.as_str())
                        .unwrap_or("unknown");
                    if !matches!(kind, "type_text" | "key_press" | "delay" | "window_action") {
                        unsupported_actions.push(UnsupportedActionNote {
                            macro_name: m_name.clone(),
                            step_index: idx + 1,
                            kind: kind.to_string(),
                        });
                    }
                }
            }
        }
    }

    if !unsupported_actions.is_empty() {
        return ImportPreview {
            file_name,
            file_path,
            valid: false,
            parse_error: Some(
                "This file contains unsupported action types and was not imported.".into(),
            ),
            library: None,
            collisions: vec![],
            unsupported_actions,
        };
    }

    let mut lib: Library = match serde_json::from_value(raw_val) {
        Ok(l) => l,
        Err(e) => {
            return ImportPreview {
                file_name,
                file_path,
                valid: false,
                parse_error: Some(format!("Invalid library structure: {e}")),
                library: None,
                collisions: vec![],
                unsupported_actions: vec![],
            };
        }
    };

    if lib.name.trim().is_empty() {
        return ImportPreview {
            file_name,
            file_path,
            valid: false,
            parse_error: Some("Library name cannot be empty.".into()),
            library: None,
            collisions: vec![],
            unsupported_actions: vec![],
        };
    }

    let mut seen_ids = HashSet::new();
    for m in &mut lib.macros {
        m.hotkey = normalize_hotkey(&m.hotkey);
        if m.id.trim().is_empty() || !seen_ids.insert(m.id.clone()) {
            return ImportPreview {
                file_name,
                file_path,
                valid: false,
                parse_error: Some(format!(
                    "Library contains an empty or duplicate macro ID ('{}').",
                    m.id
                )),
                library: None,
                collisions: vec![],
                unsupported_actions: vec![],
            };
        }
        if let Err(err) = validate_macro(m) {
            return ImportPreview {
                file_name,
                file_path,
                valid: false,
                parse_error: Some(format!("Macro '{}': {err}", m.name)),
                library: None,
                collisions: vec![],
                unsupported_actions: vec![],
            };
        }
    }

    let mut collisions = Vec::new();
    for m in &lib.macros {
        if let Some(existing) = find_hotkey_conflict(existing_libraries, &m.hotkey, None) {
            collisions.push(ShortcutCollision {
                macro_id: m.id.clone(),
                macro_name: m.name.clone(),
                hotkey: m.hotkey.clone(),
                existing_macro_name: existing.name.clone(),
            });
        }
    }

    lib.source = "imported".into();
    ImportPreview {
        file_name,
        file_path,
        valid: true,
        parse_error: None,
        library: Some(lib),
        collisions,
        unsupported_actions: vec![],
    }
}

pub fn build_sync_conflicts(libraries: &[Library]) -> Vec<SyncConflict> {
    let mut conflicts = Vec::new();
    for incoming in libraries {
        let Some(local_id) = incoming.id.strip_suffix("-incoming") else {
            continue;
        };
        let Some(local) = libraries.iter().find(|l| l.id == local_id) else {
            continue;
        };
        let mut differences = Vec::new();
        for lm in &local.macros {
            if let Some(rm) = incoming.macros.iter().find(|m| m.id == lm.id) {
                let status = if lm == rm { "unchanged" } else { "modified" };
                differences.push(ConflictDiffItem {
                    macro_id: lm.id.clone(),
                    name: lm.name.clone(),
                    status: status.into(),
                    local_summary: macro_summary(lm),
                    incoming_summary: macro_summary(rm),
                });
            } else {
                differences.push(ConflictDiffItem {
                    macro_id: lm.id.clone(),
                    name: lm.name.clone(),
                    status: "only_in_local".into(),
                    local_summary: macro_summary(lm),
                    incoming_summary: "Not in sync copy".into(),
                });
            }
        }
        for rm in &incoming.macros {
            if !local.macros.iter().any(|m| m.id == rm.id) {
                differences.push(ConflictDiffItem {
                    macro_id: rm.id.clone(),
                    name: rm.name.clone(),
                    status: "added_in_sync".into(),
                    local_summary: "Not in local".into(),
                    incoming_summary: macro_summary(rm),
                });
            }
        }

        conflicts.push(SyncConflict {
            local_id: local.id.clone(),
            incoming_id: incoming.id.clone(),
            library_name: local.name.clone(),
            local_macro_count: local.macros.len(),
            incoming_macro_count: incoming.macros.len(),
            local_updated_at_ms: local.updated_at_ms,
            incoming_updated_at_ms: incoming.updated_at_ms,
            differences,
        });
    }
    conflicts
}

fn macro_summary(m: &MacroDef) -> String {
    let steps = m.actions.len();
    let hk = if m.hotkey.is_empty() {
        "Unassigned"
    } else {
        m.hotkey.as_str()
    };
    format!("{steps} step{} · {hk}", if steps == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_macro(id: &str, name: &str, hotkey: &str) -> MacroDef {
        MacroDef {
            disabled: false,
            created_by: None,
            updated_by: None,
            id: id.into(),
            name: name.into(),
            description: String::new(),
            hotkey: hotkey.into(),
            tags: vec![],
            actions: vec![Action::TypeText {
                text: "hello".into(),
            }],
        }
    }

    fn sample_library(id: &str, name: &str, macros: Vec<MacroDef>) -> Library {
        Library {
            schema_version: CURRENT_SCHEMA_VERSION,
            id: id.into(),
            name: name.into(),
            author: Some("Test".into()),
            version: Some("1.0.0".into()),
            updated_at_ms: Some(1_700_000_000_000),
            macros,
            source: "local".into(),
        }
    }

    #[test]
    fn only_a_switched_off_macro_says_so_in_the_file() {
        let mut m = sample_macro("m", "Macro", "");
        assert!(!serde_json::to_string(&m).unwrap().contains("disabled"));
        m.disabled = true;
        let json = serde_json::to_string(&m).unwrap();
        assert!(serde_json::from_str::<MacroDef>(&json).unwrap().disabled);
    }

    #[test]
    fn library_ids_cannot_leave_the_library_folder() {
        for id in ["macboss", "lib-1798", "My_Macros"] {
            assert!(is_file_safe_id(id), "{id}");
        }
        for id in [
            "",
            "../x",
            "a/b",
            "a\\b",
            "con.json",
            "x-incoming",
            "two words",
        ] {
            assert!(!is_file_safe_id(id), "{id}");
        }
    }

    #[test]
    fn plan_sync_applies_one_sided_changes_and_flags_two_sided_ones() {
        let base = sample_library("desk", "Desk", vec![]);
        let edited = sample_library("desk", "Desk edited", vec![]);
        let other = sample_library("desk", "Desk other", vec![]);
        let mut resaved = base.clone();
        resaved.updated_at_ms = Some(1);
        resaved.source = "imported".into();

        let plan = |l, r, b| plan_sync(l, r, b);
        assert_eq!(plan(Some(&base), Some(&resaved), None), SyncStep::Record);
        assert_eq!(
            plan(Some(&base), Some(&edited), Some(&base)),
            SyncStep::TakeRemote
        );
        assert_eq!(
            plan(Some(&edited), Some(&base), Some(&base)),
            SyncStep::PushLocal
        );
        assert_eq!(
            plan(Some(&edited), Some(&other), Some(&base)),
            SyncStep::Conflict
        );
        assert_eq!(plan(Some(&edited), Some(&other), None), SyncStep::Conflict);
        assert_eq!(plan(Some(&base), None, Some(&base)), SyncStep::DeleteLocal);
        assert_eq!(plan(Some(&edited), None, Some(&base)), SyncStep::PushLocal);
        assert_eq!(plan(Some(&base), None, None), SyncStep::PushLocal);
        assert_eq!(plan(None, Some(&base), Some(&base)), SyncStep::DeleteRemote);
        assert_eq!(plan(None, Some(&edited), Some(&base)), SyncStep::TakeRemote);
        assert_eq!(plan(None, Some(&base), None), SyncStep::TakeRemote);
        assert_eq!(plan(None, None, Some(&base)), SyncStep::Forget);
    }

    #[test]
    fn normalize_hotkey_trims_and_joins_segments() {
        assert_eq!(normalize_hotkey(" Ctrl +  Alt + F "), "Ctrl+Alt+F");
        assert_eq!(normalize_hotkey("   "), "");
    }

    #[test]
    fn validate_action_enforces_bounds() {
        assert!(validate_action(&Action::TypeText { text: "".into() }, 1).is_err());
        assert!(validate_action(
            &Action::TypeText {
                text: "a".repeat(MAX_TYPE_TEXT_BYTES + 1),
            },
            1
        )
        .is_err());
        assert!(validate_action(&Action::TypeText { text: "ok".into() }, 1).is_ok());

        assert!(validate_action(&Action::Delay { milliseconds: 0 }, 1).is_err());
        assert!(validate_action(
            &Action::Delay {
                milliseconds: MAX_DELAY_MS + 1,
            },
            1
        )
        .is_err());
        assert!(validate_action(&Action::Delay { milliseconds: 250 }, 1).is_ok());

        assert!(validate_action(
            &Action::WindowAction {
                action: "maximize".into(),
            },
            1
        )
        .is_ok());
        assert!(validate_action(
            &Action::WindowAction {
                action: "minimize_all".into(),
            },
            1
        )
        .is_err());
    }

    #[test]
    fn validate_macro_enforces_step_and_total_delay_limits() {
        let mut m = sample_macro("m1", "Valid", "Ctrl+Alt+F");
        assert!(validate_macro(&m).is_ok());

        m.name = "   ".into();
        assert!(validate_macro(&m).is_err());

        m.name = "Too many".into();
        m.actions = vec![Action::Delay { milliseconds: 10 }; MAX_ACTIONS_PER_MACRO + 1];
        assert!(validate_macro(&m).is_err());

        m.actions = vec![
            Action::Delay {
                milliseconds: MAX_DELAY_MS
            };
            5
        ];
        assert!(validate_macro(&m).is_err());
    }

    #[test]
    fn find_hotkey_conflict_matches_normalized_and_respects_exclusion() {
        let libs = vec![sample_library(
            "lib1",
            "Starter",
            vec![sample_macro("m1", "Focus", "Ctrl+Alt+F")],
        )];
        assert!(find_hotkey_conflict(&libs, " ctrl + alt + f ", None).is_some());
        assert!(find_hotkey_conflict(&libs, "Ctrl+Alt+F", Some("m1")).is_none());
        assert!(find_hotkey_conflict(&libs, "", None).is_none());
    }

    #[test]
    fn inspect_raw_library_json_rejects_oversized_and_unsupported_actions() {
        let oversized = vec![b' '; MAX_IMPORT_BYTES + 1];
        let preview =
            inspect_raw_library_json(&oversized, "big.json".into(), "/tmp/big.json".into(), &[]);
        assert!(!preview.valid);
        assert!(preview.parse_error.unwrap().contains("safety limit"));

        let unsupported = br#"{
            "schema_version": 1,
            "id": "ext",
            "name": "External",
            "macros": [{
                "id": "m1",
                "name": "Bad",
                "actions": [{ "kind": "run_shell", "cmd": "ls" }]
            }]
        }"#;
        let preview =
            inspect_raw_library_json(unsupported, "bad.json".into(), "/tmp/bad.json".into(), &[]);
        assert!(!preview.valid);
        assert_eq!(preview.unsupported_actions.len(), 1);
        assert_eq!(preview.unsupported_actions[0].kind, "run_shell");
    }

    #[test]
    fn inspect_raw_library_json_defaults_schema_version_and_detects_collisions() {
        let existing = vec![sample_library(
            "local",
            "Local",
            vec![sample_macro("m0", "Existing", "Ctrl+Alt+F")],
        )];
        let raw = br#"{
            "id": "shared",
            "name": "Shared Pack",
            "macros": [{
                "id": "m1",
                "name": "Imported Focus",
                "hotkey": " Ctrl + Alt + F ",
                "actions": [{ "kind": "type_text", "text": "hi" }]
            }]
        }"#;
        let preview = inspect_raw_library_json(
            raw,
            "shared.json".into(),
            "/tmp/shared.json".into(),
            &existing,
        );
        assert!(preview.valid);
        let lib = preview.library.expect("expected parsed library");
        assert_eq!(lib.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(lib.source, "imported");
        assert_eq!(lib.macros[0].hotkey, "Ctrl+Alt+F");
        assert_eq!(preview.collisions.len(), 1);
        assert_eq!(preview.collisions[0].existing_macro_name, "Existing");
    }

    #[test]
    fn inspect_raw_library_json_rejects_future_schema_and_duplicate_ids() {
        let future = br#"{"schema_version": 99, "id": "f", "name": "Future", "macros": []}"#;
        assert!(
            !inspect_raw_library_json(future, "f.json".into(), "/tmp/f.json".into(), &[]).valid
        );

        let dup = br#"{
            "schema_version": 1,
            "id": "d",
            "name": "Dup",
            "macros": [
                { "id": "same", "name": "One", "actions": [] },
                { "id": "same", "name": "Two", "actions": [] }
            ]
        }"#;
        assert!(!inspect_raw_library_json(dup, "d.json".into(), "/tmp/d.json".into(), &[]).valid);
    }

    #[test]
    fn build_sync_conflicts_diffs_local_and_incoming_libraries() {
        let mut modified_remote = sample_macro("m2", "Two", "Ctrl+Alt+2");
        modified_remote
            .actions
            .push(Action::Delay { milliseconds: 50 });

        let libs = vec![
            sample_library(
                "desk",
                "Desk",
                vec![
                    sample_macro("m1", "One", "Ctrl+Alt+1"),
                    sample_macro("m2", "Two", "Ctrl+Alt+2"),
                    sample_macro("m3", "Local Only", ""),
                ],
            ),
            sample_library(
                "desk-incoming",
                "Desk (sync copy)",
                vec![
                    sample_macro("m1", "One", "Ctrl+Alt+1"),
                    modified_remote,
                    sample_macro("m4", "Sync Added", "Ctrl+Alt+4"),
                ],
            ),
        ];

        let conflicts = build_sync_conflicts(&libs);
        assert_eq!(conflicts.len(), 1);
        let statuses: Vec<(&str, &str)> = conflicts[0]
            .differences
            .iter()
            .map(|d| (d.macro_id.as_str(), d.status.as_str()))
            .collect();
        assert_eq!(
            statuses,
            vec![
                ("m1", "unchanged"),
                ("m2", "modified"),
                ("m3", "only_in_local"),
                ("m4", "added_in_sync"),
            ]
        );
    }
}
