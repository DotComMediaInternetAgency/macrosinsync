# Macros in Sync

**A cross-platform desktop app for creating, running, organizing, and sharing personal macros.**

Macros in Sync is a Tauri desktop application for macOS and Windows. It stores versioned macro libraries as readable JSON, registers global shortcuts with an interactive chord recorder, checks live OS permissions, mirrors libraries into a user-selected cloud folder with guided sync-conflict review, and lets users inspect portable library files before importing.

## Current capabilities

| Capability | Status | Description |
| --- | --- | --- |
| Local macro libraries | Available | Create, inspect, edit, export, and remove local libraries and macros; store versioned readable JSON in app data (`schema_version: 1`) while preserving malformed files on disk. |
| Guided onboarding & UI | Available | First-launch 5-step interactive tutorial (reopenable anytime via **Guide**), tactile keycap micro-interactions, and `prefers-reduced-motion` support. |
| Macro actions | Available | Create, reorder, and execute `type_text`, `key_press` (named keys and modifier chords), `delay`, and `window_action` (`maximize`, `restore`, `move_next_monitor`) steps sequentially. |
| Global shortcuts | Available | Record modifier + key chords in the macro editor (with `Escape` to cancel and duplicate detection), persist shortcuts in library JSON, and trigger execution via Tauri global shortcuts. |
| Native OS permissions & adapters | Available | macOS checks `AXIsProcessTrusted()` / `CGPreflightListenEventAccess()`, requests access, and opens System Settings privacy panes; Windows uses Win32 `SendInput`, `EnumDisplayMonitors`, `ShowWindow`, and `SetWindowPos`. |
| Cloud folder sync | Available | Detect local OneDrive, Dropbox, Google Drive, and MEGA folders (plus running client process & writability) or pick a custom folder; sync at startup, on demand, and via a background folder watcher (`4s` poll); preserve configured paths if offline; register non-colliding remote hotkeys; mirror writes atomically; and resolve `(sync copy)` conflicts with timestamped local backups. |
| Community libraries | File sharing | Export libraries and inspect `.json` files (author, version, complete action sequence, shortcut collisions, unsupported actions) before importing for manual execution. Hosted online discovery needs a separate service. |
| System tray integration | Available | Native macOS menu bar template (`brand/concepts/keycap-monogram/menubar-template-32.png`) and Windows tray symbol (`brand/concepts/keycap-monogram/symbol-on-dark-32.png`) with `Open Workspace`, `Sync Now`, `Settings...`, and `Quit`, keeping global hotkeys and sync active when the window is hidden. |

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — app layers, Rust core/platform split, and implementation boundaries.
- [Design system](docs/DESIGN_SYSTEM.md) — visual language, tokens, and core desktop workflows.
- [Brand guidelines](docs/BRAND_GUIDELINES.md) — selected identity, light/dark variants, and platform asset use.
- [Macro format](docs/MACRO_FORMAT.md) — versioned, inspectable macro data and validation limits.
- [Sync](docs/SYNC.md) — provider detection, atomic writes, and conflict resolution.
- [Community](docs/COMMUNITY.md) — inspect-before-import file exchange and future service contract.
- [Security](docs/SECURITY.md) — execution safeguards and OS permission gates.
- [macOS](docs/PLATFORM_MACOS.md) and [Windows](docs/PLATFORM_WINDOWS.md) — native adapter APIs and platform notes.
- [Standards](docs/STANDARDS.md), [developer instructions](docs/DEVELOPER_INSTRUCTIONS.md), and [development](docs/DEVELOPMENT.md).

## Project structure

- `src/` contains the shared React + TypeScript interface (`src/types.ts`, `src/components/`, `src/App.tsx`, `src/index.css`).
- `src-tauri/src/` contains `lib.rs` (Tauri commands, hotkey lifecycle, persistence), `model.rs` (schema, validation, import inspection, conflict diffs), and `platform/` (`mod.rs`, `macos.rs`, `windows.rs`).
- `docs/` is the product and engineering contract. Keep UI claims aligned with implemented native behavior.

Three keyboard-first PNG icon directions, including light/dark app icons, surface-matched menu-bar/tray symbols, and a monochrome macOS template, are in [`brand/concepts/`](brand/concepts/README.md). **Keycap Monogram** is connected to the UI sidebar and Tauri bundle metadata.

## Permissions and operation boundary

Macro execution simulates keyboard input and repositions windows, which requires macOS Accessibility permission (and optionally Input Monitoring for low-level listeners). Windows uses standard desktop `SendInput` / Win32 window APIs subject to UIPI elevation boundaries. Review imported library contents before running them; the app does not execute arbitrary shell scripts. Build, package, install, launch, release, and runtime operations are externally managed by default under workspace policy; source and documentation changes do not authorize those operations.
