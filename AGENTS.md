# Macros in Sync Agent Guidelines

Follow the workspace rules in `../AGENTS.md` and the project contract in [`docs/DEVELOPER_INSTRUCTIONS.md`](docs/DEVELOPER_INSTRUCTIONS.md).

## Build, install, and runtime boundary

Build, package, install, launch, release, and runtime operations are externally managed by default. User authorization for one named operation does not authorize adjacent operations. Keep work to source, configuration, and documentation unless the user explicitly authorizes a specific external operation. Do not add a local build/install script or imply that documentation commands authorize a build.

## Architecture & Platform Invariants

- Keep OS-specific permission checks, keyboard/text injection, monitor enumeration, and window actions isolated in `src-tauri/src/platform/` (`mod.rs`, `macos.rs`, `windows.rs`) behind `PlatformDriver`.
- Keep macro schema, validation limits, import inspection, and sync conflict diffing in `src-tauri/src/model.rs`, separate from OS window/input side effects.
- Keep `src/` modular (`src/types.ts`, `src/components/`, `src/App.tsx`, `src/index.css`) and drive all status/permission/sync UI from live backend `Snapshot` state.
- On macOS, check `AXIsProcessTrusted()` and `CGPreflightListenEventAccess()` before reporting granted permissions or injecting input; provide direct System Settings deep links when missing.
- On Windows, use native Win32 `SendInput`, `EnumDisplayMonitors`, `ShowWindow`, `SetWindowPos`, and `CreateToolhelp32Snapshot` rather than spawning recurring shell processes.
- Keep tray/Dock restore flows using `restore_window_logged` (macOS `app.show()`, unminimize, show, focus) and never run shell processes inside the background sync watcher.

## Documentation invariants

- Update the README and the relevant specification whenever behavior, platform support, persistence, permissions, macro data, or UI changes.
- Keep planned work clearly labeled. Never describe a UI placeholder or schema field as an implemented function.
- Preserve user macro files on parse, migration, and sync errors; save timestamped backups before resolving sync conflicts, report actionable errors, and avoid silent overwrite.
- Keep imported macro actions inspectable before saving and do not add arbitrary shell execution as a default action.
- Keep macOS and Windows user-visible behavior aligned, and document unavoidable differences in the respective platform specs.
- Use `docs/STANDARDS.md` for shared engineering and design invariants.
- Use `docs/BRAND_GUIDELINES.md` as the source of truth for selected identity, asset variants, platform icon use, and brand asset maintenance. Update it and the affected feature docs when branding or icon behavior changes.

## Static Verification

- Run `npm run typecheck` (`tsc --noEmit`) after TypeScript/UI edits; Rust/Tauri compilation and runtime verification remain externally managed unless explicitly authorized.
