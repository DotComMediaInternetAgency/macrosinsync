# Library Sync

## Storage model

Local libraries live in the application data `libraries/` directory as readable JSON (`schema_version: 1`). Users can choose a custom folder or pick a detected OneDrive, MEGA, Dropbox, or Google Drive folder. Macros in Sync never requests or stores provider credentials; desktop sync clients own remote transfer and authentication.

## Current behavior

- **Folder selection & config**: Selecting a provider or custom folder creates a `Macros in Sync` subfolder, persists the selection and `last_sync_ms` in `sync-folder.json` atomically (`*.tmp` + `rename`), and supports disconnecting via `clear_sync_folder` without removing local libraries. `detect_providers` reports folder existence, writability, and whether the provider's desktop client process is running. If a configured folder is temporarily offline/missing on startup, `sync_path` is preserved and `sync_error` / `load_issues` alert the user without deleting local data.
- **Startup, on-demand & background sync**: Reads remote library files at startup, on **Sync now**, and via a pure-Rust background watcher (`start_sync_watcher`, polling file metadata every `4s` without spawning shell processes), registers non-colliding global shortcuts for newly merged remote libraries, mirrors local writes/deletions atomically into the sync folder when reachable, and surfaces malformed JSON files via `load_issues` without discarding local data.
- **Guided conflict review**: When a local and remote library share the same `id` with different content (ignoring `updated_at_ms`), both are retained by creating `<id>-incoming` (`"{name} (sync copy)"`). The **Libraries & Sync Conflicts** view compares macros side-by-side and lets the user resolve via **Keep local**, **Promote sync copy**, or **Keep both**, writing timestamped backups of both files to `backups/` before applying any change.

## Future sync enhancements

- Add per-library revision vectors / content hashes to distinguish concurrent edits from fast-forward updates across offline devices.
