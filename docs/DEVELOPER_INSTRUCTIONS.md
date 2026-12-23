# Developer Instructions

Use this document with [STANDARDS.md](STANDARDS.md), [BRAND_GUIDELINES.md](BRAND_GUIDELINES.md), [ARCHITECTURE.md](ARCHITECTURE.md), and the platform/sync/security specifications.

## Ownership

- `src/` owns shared presentation and interaction state:
  - `src/types.ts`: shared TypeScript types aligned with Rust `Snapshot`, `ImportPreview`, `SyncConflict`, and `PermissionsStatus`.
  - `src/components/`: modular views (`Sidebar`, `MacroWorkspace`, `LibrariesView`, `MacroEditorModal`, `CommunityView`, `SettingsView`, `OnboardingModal`).
  - `src/App.tsx`: Tauri IPC orchestration, event listeners (`macros-updated`, `macro-executed`, window-focus permission recheck), and honest browser preview fallback.
- `src-tauri/src/model.rs` owns versioned library/macro structs (`schema_version: 1`), size/delay/action validation, key-collision checks, raw JSON import inspection, and sync-conflict diff construction.
  - `src-tauri/src/platform/` owns native OS integration behind `PlatformDriver`:
    - `mod.rs`: `PlatformDriver` trait, `ParsedKeyChord` parser, `WindowActionKind`, `PermissionsStatus`, and `MonitorRect`.
    - `macos.rs`: `AXIsProcessTrusted`, `CGPreflightListenEventAccess`, `CGRequestPostEventAccess`, System Settings privacy URLs, chunked `CGEvent` keyboard/text injection, `CGDisplay` + `System Events` window management, and running sync-client detection.
    - `windows.rs`: `windows-sys` `SendInput` Unicode/virtual-key injection, `EnumDisplayMonitors`, `ShowWindow`, `SetWindowPos` across monitor work areas, and `CreateToolhelp32Snapshot` process detection.
- `src-tauri/src/lib.rs` owns Tauri commands, global shortcut registration/execution, system tray integration (`TrayIconBuilder`), background sync folder watching (`start_sync_watcher`), atomic file persistence, backups, and sync folder orchestration.
- Keep cloud provider clients outside the app; use their local folders unless a separately approved API integration is designed.
- Keep community catalog concerns separate from local macro execution.
- Follow [BRAND_GUIDELINES.md](BRAND_GUIDELINES.md) when using or changing brand artwork. Keep one selected mark across UI and native surfaces, choose surface-matched variants, and document platform-specific asset selection.

## Change contract

1. Update README and the relevant feature specification with every user-visible change.
2. Keep docs honest about current versus planned behavior.
3. Preserve data on parse, sync, and migration errors; always write timestamped backups before resolving sync conflicts, and make failures actionable.
4. Validate imported files via `inspect_import_file` / `inspect_raw_library_json` before storing or running them.
5. Keep global hotkey lifecycle synchronized with macro creates, edits, deletions, library deletions, conflict resolutions, background sync merges, and imports.
6. Use `restore_window_logged` for tray and macOS Dock reopen actions so closing the window hides cleanly while hotkeys and sync continue running.
7. Run allowed static checks (`npm run typecheck`) after frontend changes and document external Rust/Tauri verification boundaries.
8. For brand or icon changes, update `brand/concepts/README.md`, `BRAND_GUIDELINES.md`, the README, and relevant design/platform docs. Verify asset paths and transparency; do not claim an alternate icon is packaged unless the bundle config selects it.

## Operations

Build, package, install, launch, release, and runtime actions are externally managed by default. An explicit request authorizes only the named operation. Do not run an adjacent operation based on that authorization.
