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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
                parse_error: Some(format!("JSON parse error: {e}")),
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
                    let kind = act.get("kind").and_then(|k| k.as_str()).unwrap_or("unknown");
                    if !matches!(
                        kind,
                        "type_text" | "key_press" | "delay" | "window_action"
                    ) {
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
