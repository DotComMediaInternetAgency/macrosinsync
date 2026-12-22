# Macros in Sync

**A cross-platform desktop app for creating, running, organizing, and sharing personal macros.**

Macros in Sync is a Tauri desktop application for macOS and Windows. Its first implementation stores macro libraries as readable JSON, supports global shortcuts, provides an explicit cloud-folder selection flow, and lets users import or export library files. Window actions and hosted community discovery are follow-up work until the native adapters and catalog service are in place.

## Current capabilities

| Capability | Status | Description |
| --- | --- | --- |
| Local macro libraries | Available | Create and remove macros and libraries; store readable library JSON in app data. |
| Macro actions | Partial | The editor creates text actions. Imported files can also contain key presses and bounded delays. Imported macros require user-initiated execution. |
| Global shortcuts | Available | Assign a shortcut in macro details; shortcuts are restored from local library files at app startup. The editor uses a text field rather than an OS-aware chord recorder. |
| Cloud folder | Partial | Choose a folder, persist that selection, import files at startup or on demand, and mirror local library writes. The app does not detect whether the provider process is currently running and does not watch for changes continuously. |
| Community libraries | File sharing | Import/export inspectable JSON library files. Online discovery, accounts, publishing, moderation, and ratings need a service. |
| Window and monitor control | Planned | The action schema is present, but native active-window maximize/restore/move actions are not yet wired. |

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — app layers and implementation boundaries.
- [Design system](docs/DESIGN_SYSTEM.md) — visual language and core workflows.
- [Macro format](docs/MACRO_FORMAT.md) — versioned, inspectable macro data.
- [Sync](docs/SYNC.md) — provider detection and current folder behavior.
- [Community](docs/COMMUNITY.md) — local file exchange and future service contract.
- [Security](docs/SECURITY.md) — execution and import safeguards.
- [macOS](docs/PLATFORM_MACOS.md) and [Windows](docs/PLATFORM_WINDOWS.md) — native responsibilities and parity.
- [Standards](docs/STANDARDS.md), [developer instructions](docs/DEVELOPER_INSTRUCTIONS.md), and [development](docs/DEVELOPMENT.md).

## Project structure

`src/` contains the shared React interface. `src-tauri/` contains the Rust desktop shell, macro data model, local storage, provider discovery, and native plugin boundary. `docs/` is the product and engineering contract. Keep UI claims aligned with implemented native behavior.

Three professionally generated keyboard-first PNG icon directions, including macOS/Windows app icons and tray artwork, are in [`brand/concepts/`](brand/concepts/README.md). **Keycap Monogram** is connected to the current app shell and Tauri bundle metadata.

## Permissions and operation boundary

Macro execution can generate keyboard input and may require macOS Accessibility permission. Review imported library contents before running them. The app does not execute arbitrary shell scripts. Build, package, install, launch, release, and runtime operations are externally managed by default under the workspace policy; source and documentation changes do not authorize those operations.
