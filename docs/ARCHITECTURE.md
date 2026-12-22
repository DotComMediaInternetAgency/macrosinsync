# Architecture

Macros in Sync is a local-first desktop macro manager for macOS and Windows. The React UI is shared. Rust owns library persistence, validation, macro execution coordination, and OS-facing integrations through Tauri commands and plugins.

```mermaid
flowchart LR
  UI[React desktop UI] <--> IPC[Tauri commands and events]
  IPC <--> Core[Macro model, validation, storage]
  Core --> Hotkey[Global shortcut plugin]
  Core --> Input[Input adapter]
  Core --> Window[Window and display adapter]
  Core <--> Files[Local libraries and optional sync folder]
  Files --> Provider[OneDrive / MEGA / Dropbox / Drive client]
  Community[Future community catalog] -. import/export contract .-> Core
```

## Stack and ownership

| Layer | Ownership |
| --- | --- |
| `src/` | Shared React experience, navigation, macro details, settings, and user feedback. |
| `src-tauri/` | App lifecycle, Tauri IPC, native dialogs, global shortcut integration, and Rust core. |
| Macro model | Versioned macro and library structures, validation, migration, and action dispatch. |
| Storage | App data files plus a user-selected provider-managed folder. The provider client handles account authentication and remote transfer. |
| Platform adapters | Native input, active-window selection, window bounds, monitor layout, and OS permission checks. |
| Community service (future) | Search, publishing, accounts, moderation, version metadata, and abuse reporting. It is not part of local macro execution. |

## Execution flow

1. Load and validate local libraries.
2. Show the user the macro name, shortcut, and action sequence.
3. Receive an explicit Run request or an enabled registered global shortcut.
4. Validate action count, text size, delay limits, and supported action types.
5. Execute sequentially and return an actionable failure to the UI.

No community or cloud service should be able to execute a macro remotely. Macro actions run on the local machine after a local trigger.

## Current implementation boundary

The initial Rust model and UI cover local library data, JSON import/export, text input, key press, bounded delay, provider folder selection with startup/on-demand reads and mirrored writes, and global shortcut assignment with startup registration. Window actions are modeled but return an explicit unavailable error. Provider folders are not watched continuously; conflicting same-ID library edits create a retained “sync copy” for user review. A hosted community catalog is not included.
