# macOS Platform Specification

## Native responsibilities

The shared Rust core owns macro validation and sequencing. A macOS adapter must own global shortcut registration, keyboard injection, active-window selection, maximize/restore, monitor enumeration, window movement, and permission status. Keep Accessibility permission messaging explicit and never claim it is granted without checking the OS.

## Provider folders

OneDrive, Dropbox, Google Drive, and MEGA folder locations vary by client version and account configuration. Treat discovered paths as suggestions, allow user selection, and verify the path is writable. Do not assume one fixed Google Drive account directory.

## Current status

The Tauri shell and shared UI are configured for macOS. Provider folder discovery is heuristic. Native active-window and monitor operations are not implemented. Macro text/key input depends on the Enigo adapter and macOS Accessibility permissions; verify exact behavior on supported macOS versions before release.
