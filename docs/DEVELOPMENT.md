# Development Guide

## Layout

- `src/`: React + TypeScript desktop UI (`types.ts`, `components/`, `App.tsx`, `index.css`).
- `src-tauri/src/`: Rust core (`lib.rs`, `model.rs`), platform adapters (`platform/mod.rs`, `platform/macos.rs`, `platform/windows.rs`), capabilities, and Tauri configuration.
- `docs/`: product and engineering contracts, including the shared visual rules in [Brand Guidelines](BRAND_GUIDELINES.md) and [Standards](STANDARDS.md).

The project uses npm/Vite for the UI and Cargo/Tauri for the desktop shell. Build, package, install, launch, release, and runtime operations are externally managed by default under workspace instructions. Do not run these operations without explicit authorization for the named action.

## Verification

- **Frontend static typecheck**: `npm run typecheck` (`tsc --noEmit`, requires `node_modules` installed).
- **Rust unit tests**: Unit tests for macro validation, import inspection, sync-conflict diffing, and key-chord parsing live in `src-tauri/src/model.rs` and `src-tauri/src/platform/mod.rs` (run externally via `cargo test --manifest-path src-tauri/Cargo.toml`).
- **Rust lint and format**: `cargo clippy` and `cargo fmt --check` with `--manifest-path src-tauri/Cargo.toml`.
- **Composed release gate**: `npm run verify:prebuild` (typecheck and `cargo test`). It compiles Rust, so it needs the same authorization as a build; `scripts/release.mjs` runs it.
- **Rust / Tauri compilation, bundle, and runtime checks**: Externally managed; run only when explicitly authorized. Do not claim tests, Rust compilation, or a build passed unless they were actually run and observed.
