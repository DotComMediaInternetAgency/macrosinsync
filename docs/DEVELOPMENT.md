# Development Guide

## Layout

- `src/`: React + TypeScript desktop UI.
- `src-tauri/`: Rust/Tauri desktop shell, command handlers, and capabilities.
- `docs/`: product and engineering contracts.

The project uses npm/Vite for the UI and Cargo/Tauri for the desktop shell. Build, package, install, launch, release, and runtime operations are externally managed by default under workspace instructions. Do not run these operations without explicit authorization for the named action.

## Verification

No composed repository verification gate has been established yet. Add a documented static/typecheck gate and cross-platform CI after dependencies and platform adapters settle. Do not claim tests or a build passed unless they were run and observed.
