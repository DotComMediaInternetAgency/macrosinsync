# Developer Instructions

Use this document with [STANDARDS.md](STANDARDS.md), [ARCHITECTURE.md](ARCHITECTURE.md), and the platform/sync/security specifications.

## Ownership

- `src/` owns shared presentation and interaction state; native behavior must come from Tauri commands/events.
- `src-tauri/` owns IPC, app lifecycle, local storage, and orchestration.
- Keep macro parsing and validation separate from OS input/window operations.
- Implement native actions behind explicit macOS and Windows adapters with parity documented.
- Keep cloud provider clients outside the app; use their local folders unless a separately approved API integration is designed.
- Keep community catalog concerns separate from local macro execution.

## Change contract

1. Update README and the relevant feature specification with every user-visible change.
2. Keep docs honest about current versus planned behavior.
3. Preserve data on errors and make failures actionable.
4. Validate imported files before storing or running them.
5. Keep global hotkey lifecycle synchronized with macro edits and app shutdown.
6. Add migration and conflict behavior before promising durable cross-device sync.

## Operations

Build, package, install, launch, release, and runtime actions are externally managed by default. An explicit request authorizes only the named operation. Do not run an adjacent operation based on that authorization.
