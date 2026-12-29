# MacrosInSync

**Your text macros and shortcuts on macOS and Windows, kept in step through your own cloud folder.** No account and no server: libraries are readable JSON files that stay on your computers.

<img src="brand/concepts/keycap-monogram/app-icon-dark.png" alt="MacrosInSync icon" width="128">

> **Status: first release (0.1.0), for macOS on Apple silicon.** Windows has not been built or tested as a full app yet.

## Install

Download the `.dmg` from the [Releases](https://github.com/DotComMediaInternetAgency/macrosinsync/releases) page (macOS 13 or later, Apple silicon) and drag MacrosInSync to Applications. There is no Windows download yet.

The macOS build is not notarised by Apple, so macOS blocks it the first time. Try to open it, then choose **Open Anyway** under System Settings → Privacy & Security.

## Security

Macros type into whichever app is focused, so inspect imported libraries before running them. Libraries, including their text, are **stored unencrypted** and copied to any sync folder you choose: do not put passwords or keys in macros. The only network requests the app makes itself are update checks to GitHub. See [SECURITY.md](SECURITY.md).

MacrosInSync is a Tauri desktop application for macOS and Windows. It stores versioned macro libraries as readable JSON, registers global shortcuts with an interactive chord recorder, checks live OS permissions, mirrors libraries into a user-selected cloud folder with guided sync-conflict review, and lets users inspect portable library files before importing.

## Current capabilities

| Capability | Status | Description |
| --- | --- | --- |
| Local macro libraries | Available | Create, inspect, edit, export, and remove local libraries and macros; store versioned readable JSON in app data (`schema_version: 1`) while preserving malformed files on disk. |
| Guided onboarding & UI | Available | First-launch 5-step interactive tutorial (reopenable anytime via **Guide**), tactile keycap micro-interactions, and `prefers-reduced-motion` support. |
| Macro actions | Available | Create, reorder, and execute `type_text`, `key_press` (named keys and modifier chords), `delay`, and `window_action` (`maximize`, `restore`, `move_next_monitor`) steps sequentially. |
| Global shortcuts | Available | Record modifier + key chords in the macro editor (with `Escape` to cancel and duplicate detection), include numpad keys, and trigger them with Tauri global shortcuts. Shortcuts are shared through the library; each computer can choose its own instead, and switch macros off for itself. |
| Native OS permissions & adapters | Available | macOS checks `AXIsProcessTrusted()` / `CGPreflightListenEventAccess()`, requests access, and opens System Settings privacy panes; Windows uses Win32 `SendInput`, `EnumDisplayMonitors`, `ShowWindow`, and `SetWindowPos`. |
| Cloud folder sync | Available | Detect local OneDrive, Dropbox, Google Drive, and MEGA folders (plus running client process & writability) or pick a custom folder; apply one-sided changes and flag two-sided ones, at startup, on demand, and via a background folder watcher (`4s` poll); preserve configured paths if offline; register non-colliding remote hotkeys; mirror writes atomically; and resolve `(sync copy)` conflicts with timestamped local backups. |
| Library files | Available | Export a library, and import one on the Libraries page after inspecting author, version, every step, shortcut collisions and unsupported actions. Libraries and their files can be renamed and deleted. An online catalog is not built. |
| Background and login | Available | Optional launch at login, hidden start, one running copy, shortcuts re-registered after sleep or unlock, and **Pause shortcuts**. |
| Notifications | Available | Failed macros, lost Accessibility permission, sync conflicts and earned achievements, without macro text. |
| Achievements | Available; not yet verified in a built app | An Achievements page of badges with progress, a Dashboard summary and pooled team milestones, worked out from the usage statistics. |
| Updates | Available on macOS | Signed updates from GitHub releases with **Check for updates** and **Install automatically**. |
| Dashboard | Available | Runs, characters typed and most used macros, for this computer and your **My devices** group. In a team, a **Team** tab shows the team's totals. |
| Encrypted statistics and teams | Available | Optionally encrypt the statistics your computers share. A Community page shows your team's counts from an encrypted `team` folder, joined with an invite code. |
| Menu bar and tray panel | Available on macOS; untested on Windows | Left click for statistics, search and run; right click for the menu. |
| System tray integration | Available | Native macOS menu bar template (`brand/concepts/keycap-monogram/menubar-template-32.png`) and Windows tray symbol (`brand/concepts/keycap-monogram/tray-windows-32.png`) with `Open Workspace`, `Sync Now`, `Settings...`, and `Quit`, keeping global hotkeys and sync active when the window is hidden. Settings → Appearance can replace the still icon with one of ten animations that play while a macro runs. |

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — app layers, Rust core/platform split, and implementation boundaries.
- [Design system](docs/DESIGN_SYSTEM.md) — visual language, tokens, and core desktop workflows.
- [Brand guidelines](docs/BRAND_GUIDELINES.md) — selected identity, light/dark variants, and platform asset use.
- [Macro format](docs/MACRO_FORMAT.md) — versioned, inspectable macro data and validation limits.
- [Sync](docs/SYNC.md) — provider detection, atomic writes, and conflict resolution.
- [Library exchange](docs/COMMUNITY.md) — inspect-before-import file exchange and future service contract.
- [Security](docs/SECURITY.md) — execution safeguards and OS permission gates.
- [macOS](docs/PLATFORM_MACOS.md) and [Windows](docs/PLATFORM_WINDOWS.md) — native adapter APIs and platform notes.
- [Releasing and updates](docs/RELEASING.md) and [changelog](CHANGELOG.md).
- [Standards](docs/STANDARDS.md), [developer instructions](docs/DEVELOPER_INSTRUCTIONS.md), and [development](docs/DEVELOPMENT.md).

## Project structure

- `src/` contains the shared React + TypeScript interface (`src/types.ts`, `src/components/`, `src/App.tsx`, `src/index.css`).
- `src-tauri/src/` contains `lib.rs` (Tauri commands, hotkey lifecycle, persistence), `model.rs` (schema, validation, import inspection, conflict diffs), and `platform/` (`mod.rs`, `macos.rs`, `windows.rs`).
- `docs/` is the product and engineering contract. Keep UI claims aligned with implemented native behavior.

Three keyboard-first PNG icon directions, including light/dark app icons, surface-matched menu-bar/tray symbols, and a monochrome macOS template, are in [`brand/concepts/`](brand/concepts/README.md). **Keycap Monogram** is connected to the UI sidebar and Tauri bundle metadata.

## Permissions and operation boundary

Macro execution simulates keyboard input and repositions windows, which requires macOS Accessibility permission (and optionally Input Monitoring for low-level listeners). Windows uses standard desktop `SendInput` / Win32 window APIs subject to UIPI elevation boundaries. Review imported library contents before running them; the app does not execute arbitrary shell scripts. Build, package, install, launch, release, and runtime operations are externally managed by default under workspace policy; source and documentation changes do not authorize those operations.

Linux is not supported.

## License

[MIT](LICENSE).
