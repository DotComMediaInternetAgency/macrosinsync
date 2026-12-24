# MacrosInSync Agent Guidelines

Follow the workspace rules in `../AGENTS.md` where that file exists, and the project contract in [`docs/DEVELOPER_INSTRUCTIONS.md`](docs/DEVELOPER_INSTRUCTIONS.md).

## Build, install, and runtime boundary

Build, package, install, launch, release, and runtime operations are externally managed by default. User authorization for one named operation does not authorize adjacent operations. Keep work to source, configuration, and documentation unless the user explicitly authorizes a specific external operation. The repository-owned scripts (`scripts/release.mjs`, `scripts/install-macos.sh`, `scripts/install-windows.ps1`) run only on an explicit request; do not add other build/install scripts or imply that documentation commands authorize a build.

## Architecture & Platform Invariants

- Keep OS-specific permission checks, keyboard/text injection, monitor enumeration, and window actions isolated in `src-tauri/src/platform/` (`mod.rs`, `macos.rs`, `windows.rs`) behind `PlatformDriver`.
- Keep macro schema, validation limits, import inspection, and sync conflict diffing in `src-tauri/src/model.rs`, separate from OS window/input side effects.
- Keep `src/` modular (`src/types.ts`, `src/components/`, `src/App.tsx`, `src/index.css`) and drive all status/permission/sync UI from live backend `Snapshot` state.
- On macOS, check `AXIsProcessTrusted()` and `CGPreflightListenEventAccess()` before reporting granted permissions or injecting input; provide direct System Settings deep links when missing.
- On Windows, use native Win32 `SendInput`, `EnumDisplayMonitors`, `ShowWindow`, `SetWindowPos`, and `CreateToolhelp32Snapshot` rather than spawning recurring shell processes.
- Keep tray/Dock restore flows using `restore_window_logged` (macOS `app.show()`, unminimize, show, focus) and never run shell processes inside the background sync watcher.

## Background, input and update invariants

- Post macOS input at the session event tap and wait for shortcut modifiers to be released before typing. HID-tap events look like physical input to tools such as InputInSync.
- Global shortcuts go through `refresh_hotkeys` / `register_hotkey_safe`, which respect **Pause shortcuts** and never bind `-incoming` sync copies.
- Sync only through `sync::reconcile`. Usage counts are published only through `sharing::publish` (`sync::publish_stats` and `team::publish`), and each computer writes and removes only its own files, except when the team's creator removes a member or deletes the team. Do not write to or delete from the sync folder anywhere else. Statistics never include macro text.
- Launch at login shows the status the system reports and is never switched on without the user asking.
- Never restart or install an update while a macro is typing. Never put macro text in notifications or logs.

## Releases

- Change the version only with the owner's confirmation; a bump is `+0.0.1` unless they name another.
- Add user-visible changes under `[Unreleased]` in `CHANGELOG.md`.
- Release only on an explicit request, following `docs/RELEASING.md`. Never run CI on GitHub.
- The repository is public: commit with a GitHub no-reply email, and never commit keys, certificates, real paths, device names or personal macros.

## Documentation invariants

- Update the README and the relevant specification whenever behavior, platform support, persistence, permissions, macro data, or UI changes.
- Keep planned work clearly labeled. Never describe a UI placeholder or schema field as an implemented function.
- Preserve user macro files on parse, migration, and sync errors; save timestamped backups before resolving sync conflicts, report actionable errors, and avoid silent overwrite.
- Keep imported macro actions inspectable before saving and do not add arbitrary shell execution as a default action.
- Keep macOS and Windows user-visible behavior aligned, and document unavoidable differences in the respective platform specs.
- Use `docs/STANDARDS.md` for shared engineering and design invariants.
- Use `docs/BRAND_GUIDELINES.md` as the source of truth for selected identity, asset variants, platform icon use, and brand asset maintenance. Update it and the affected feature docs when branding or icon behavior changes.

## Static Verification

- Run `npm run typecheck` (`tsc --noEmit`) after TypeScript/UI edits; Rust/Tauri compilation, `cargo test`, and runtime verification remain externally managed unless explicitly authorized.
- Keep unit tests in `src-tauri/src/model.rs` and `src-tauri/src/platform/mod.rs` updated whenever macro validation, import inspection, sync conflict diffing, or key-chord parsing changes.
