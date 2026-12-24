# Macro and Library Format

## File shape

Libraries are versioned JSON objects (`schema_version: 1`) with a stable ID, display name, optional author/version/timestamp metadata, source (`"local"` or `"imported"`), and list of macros. Early draft files without `schema_version` are accepted on load and default to version `1`.

```json
{
  "schema_version": 1,
  "id": "starter",
  "name": "Getting started",
  "author": "MacrosInSync",
  "version": "1.0.0",
  "updated_at_ms": 1766440000000,
  "source": "local",
  "macros": [
    {
      "id": "focus",
      "name": "Focus session",
      "description": "Type a short focus check-in line at the current cursor.",
      "hotkey": "Ctrl+Alt+F",
      "tags": ["workflow", "focus"],
      "actions": [
        { "kind": "type_text", "text": "Focus mode is ready." }
      ]
    }
  ]
}
```

## Action types

- `type_text`: types a non-empty UTF-8 string (up to `4096` bytes) via the platform adapter (`CGEvent` chunked Unicode + Return on macOS; `SendInput` `KEYEVENTF_UNICODE` + `VK_RETURN` on Windows).
- `key_press`: parses and injects a single key or modifier chord (`Ctrl`, `Shift`, `Alt`/`Option`, `Cmd`/`Win`/`CmdOrCtrl` + letters, digits, `F1`–`F12`, `Return`/`Enter`, `Tab`, `Escape`, `Space`, `Backspace`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, arrow keys, and common punctuation).
- `delay`: pauses sequentially for `1`–`30,000` ms (`120,000` ms max combined delay per macro).
- `window_action`: dispatches `"maximize"`, `"restore"`, or `"move_next_monitor"` through the native macOS/Windows platform adapter.

## Validation & compatibility rules

- Import size is capped at `1,048,576` bytes (`1 MB`) and `64` actions per macro.
- Files with a `schema_version > 1`, duplicate/empty macro IDs, unsupported action kinds, or malformed JSON are rejected during `inspect_import_file` / `load_libraries_checked` without modifying or overwriting existing files on disk.

## Device names

A macro may carry `created_by` and `updated_by`, the name of the computer that made it and last changed it. Both are optional and absent on older macros. Exported macros and libraries leave them out.

## Switched-off macros

`"disabled": true` on a macro keeps it in the library but releases its shortcut and hides it from the menu bar panel. The field is left out while a macro is on. A switched-off macro still reserves its shortcut.
