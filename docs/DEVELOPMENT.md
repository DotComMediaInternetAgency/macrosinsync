# Development Guide

## Layout

- `src/`: React + TypeScript desktop UI (`types.ts`, `components/`, `App.tsx`, `index.css`).
- `src-tauri/src/`: Rust core (`lib.rs`, `model.rs`), platform adapters (`platform/mod.rs`, `platform/macos.rs`, `platform/windows.rs`), capabilities, and Tauri configuration.
- `docs/`: product and engineering contracts, including the shared visual rules in [Brand Guidelines](BRAND_GUIDELINES.md) and [Standards](STANDARDS.md).

The project uses npm/Vite for the UI and Cargo/Tauri for the desktop shell. Build, package, install, launch, release, and runtime operations are externally managed by default under workspace instructions. Do not run these operations without explicit authorization for the named action.

## Verification

- **Frontend static typecheck**: `npm run typecheck` (`tsc --noEmit`).
- **Rust / Tauri compilation, bundle, and runtime checks**: Externally managed; run only when explicitly authorized. Do not claim tests, Rust compilation, or a build passed unless they were actually run and observed.
