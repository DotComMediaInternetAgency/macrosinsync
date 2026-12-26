# Architecture

MacrosInSync is a local-first desktop macro manager for macOS and Windows. The React UI is shared. Rust owns library persistence, validation, import inspection, sync-conflict diffing, macro execution coordination, and OS-facing integrations through Tauri commands and platform adapters.

```mermaid
flowchart LR
  UI[React desktop UI] <--> IPC[Tauri commands and events]
  IPC <--> Core[Macro model, validation, storage]
  Core --> Hotkey[Global shortcut plugin]
  Core --> Platform[PlatformDriver: macOS / Windows]
  Platform --> Input[CGEvent / SendInput]
  Platform --> Window[CGDisplay + AX / Win32 Window APIs]
  Core <--> Files[Local libraries, backups, optional sync folder]
  Files --> Provider[OneDrive / MEGA / Dropbox / Drive client]
  Community[File exchange & future catalog] -. inspect-before-import .-> Core
```

## Stack and ownership

| Layer | Ownership |
| --- | --- |
| `src/` | Shared React UI (`Sidebar`, `MacroWorkspace`, `LibrariesView`, `MacroEditorModal`, `ImportReview`, `SettingsView`), CSS tokens, and Tauri IPC bindings. |
| `src-tauri/src/lib.rs` | App lifecycle, Tauri IPC commands, global shortcut registration/dispatch, atomic writes, and backup/sync orchestration. |
| `src-tauri/src/model.rs` | Versioned macro and library structs (`schema_version: 1`), action/size/delay validation, collision checks, import inspection, and conflict diffs. |
| `src-tauri/src/platform/` | Native `PlatformDriver` adapters (`macos.rs` and `windows.rs`) for OS permissions, key/text injection, monitor enumeration, and window control. |
| Storage | App data `libraries/` + `backups/` + `sync-folder.json`, plus optional user-selected cloud-client folder. Provider clients handle remote transfer and credentials. |
| `src-tauri/src/stats.rs` | Per-device usage counts. |
| `src-tauri/src/local.rs` | This computer's own shortcuts and switches, and which macro each shortcut runs here. |
| `src-tauri/src/sharing.rs`, `team.rs`, `vault.rs`, `keystore.rs` | Encryption settings and commands, team files, sealing, and where keys are kept. |
| `src-tauri/src/sync.rs` | Three-way reconciliation with the sync folder. |
| `src-tauri/src/achievements.rs` | Achievement rules (pure, over usage statistics), the local record of what was earned, and when to announce it. |
| `src-tauri/src/notify.rs`, `update.rs` | Native notifications; signed updates from GitHub releases. |
| Community service (future) | Search, publishing, accounts, moderation, version metadata, and abuse reporting. Not yet built and never allowed to trigger local execution remotely. |

## Brand asset integration

`src-tauri/src/tray_anim.rs` owns the tray icon: one thread waits for macro runs and swaps the frames of the chosen style every 100 ms, for at least 1.5 s per run, then returns to the style's resting picture. Choosing a style plays it once for the same minimum time. The choice is stored as `tray_icon` in this computer's preferences and is not synced.

Keycap Monogram is the shared identity. The sidebar uses `brand/logo-mark-dark.png`; native tray asset selection is platform-specific and documented in [Brand Guidelines](BRAND_GUIDELINES.md), [PLATFORM_MACOS.md](PLATFORM_MACOS.md), and [PLATFORM_WINDOWS.md](PLATFORM_WINDOWS.md). The default Tauri bundle icons are configured in `src-tauri/tauri.conf.json` and currently use the dark app icon exports. Artwork in `brand/` is the source for product identity; platform-ready assets under `src-tauri/icons/` are bundle inputs.

## Execution flow

1. Load and validate local libraries (`load_libraries_checked`), surfacing malformed JSON files in `load_issues` without overwriting them.
2. Show the user the macro name, shortcut, and numbered action sequence.
3. Receive an explicit Run request or an enabled registered global shortcut (`ShortcutState::Pressed`).
4. Validate action count, text size, delay bounds, key chords, and OS permission state (`AXIsProcessTrusted` on macOS).
5. Execute sequentially (`type_text`, `key_press`, `delay`, `window_action`) and return step-indexed actionable errors on failure.

No community or cloud service can execute a macro remotely. Macro actions run on the local machine after a local trigger.

## Current implementation boundary

Implemented end-to-end in source: local library CRUD, versioned JSON import/export with pre-import inspection, `type_text`, `key_press` (named keys and modifier chords), bounded `delay`, native `window_action` (`maximize`, `restore`, `move_next_monitor`), cloud-folder detection (including running client process & writability) with startup/on-demand/background-watcher mirroring and guided `(sync copy)` conflict resolution, live macOS Accessibility/Input Monitoring status + System Settings links, interactive global shortcut recording, and native system tray integration. A hosted community catalog service remains future work.
