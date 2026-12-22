# Macro and Library Format

## File shape

Libraries are JSON objects with a stable ID, name, and list of macros. Each macro has a stable ID, display name, description, shortcut string, tags, and ordered actions. The current Rust structs are the first draft and do not yet include a schema version; add `schema_version` before relying on long-lived shared files.

```json
{
  "id": "personal-workflow",
  "name": "Workflows",
  "source": "local",
  "macros": [{
    "id": "focus-session",
    "name": "Focus session",
    "description": "A small writing setup.",
    "hotkey": "Ctrl+Alt+F",
    "tags": ["focus"],
    "actions": [{ "kind": "type_text", "text": "Ready to focus" }]
  }]
}
```

## Action types

- `type_text`: type a bounded UTF-8 string using the native input adapter.
- `key_press`: currently presses the first Unicode character of the supplied string. Named keys and modifier combinations need a defined parser before they are offered in the editor. The current UI action builder only creates `type_text` steps.
- `delay`: pause for a bounded number of milliseconds.
- `window_action`: reserved for `maximize`, `restore`, and `move_next_monitor`; unavailable until native window adapters are implemented.

## Compatibility rules

Add an explicit schema version, migration functions, size limits, and unknown-action handling before publishing a stable format. Import must validate each field, preserve the original file, and show unsupported actions before execution. Never silently drop actions during a migration.
