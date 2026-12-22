# Design System

## Product tone

Macros in Sync should feel like a calm, capable automation desk: warm charcoal surfaces, restrained amber actions, clear labels, and compact controls. Show what a macro will do before asking the user to run it. Avoid a game-like “record and hope” presentation.

## Main desktop layout

- **Sidebar:** My Macros, Libraries, Community, and Settings. Show provider sync state near the bottom.
- **Header:** Current location, local status, and account/avatar affordance only when account features exist.
- **Macro list:** searchable rows with name, short description, tags, and shortcut.
- **Details panel:** explicit Run action, shortcut, and numbered readable action sequence.
- **Create/edit flow:** name, description, action builder, shortcut recorder, and a review summary before saving.
- **Settings:** detected providers, selected folder, permission state, and import/export controls.

## Key states

Design empty, loading, provider-not-found, permission-denied, malformed-file, sync-conflict, and macro-failure states. Never show a connected provider or successful shortcut when no live result confirms it. Community should state when only local file sharing is available.

## Accessibility

Use semantic buttons and labels, visible keyboard focus, readable contrast, reduced-motion support, and keyboard-operable dialogs. Hotkey recording must allow Escape to cancel and visibly report duplicate shortcuts.

## Brand and asset direction

Three keyboard-first PNG concepts are in [`../brand/concepts/`](../brand/concepts/README.md): Key Pair, Modifier Orbit, and Shortcut Cluster. Key Pair is currently selected in the UI and Tauri bundle metadata. Each has transparent wordmark and symbol PNGs, plus macOS/Windows app icon and tray variants. Keep assets local and offline-safe. Tray artwork exists, while tray registration in the app remains future work.
