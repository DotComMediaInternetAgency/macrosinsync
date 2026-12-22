# Windows Platform Specification

## Native responsibilities

The shared Rust core owns macro validation and sequencing. A Windows adapter must own global shortcut registration, keyboard injection, active-window selection, maximize/restore, monitor enumeration, and movement between displays. Surface registration conflicts and permission failures to the user.

## Provider folders

Use environment variables when available, then known default locations as suggestions. Let users choose a custom folder and check that it is writable. Cloud provider installation and sign-in are managed by their own clients.

## Current status

The Tauri shell and shared UI are configured for Windows. Common provider paths are heuristically detected. Native active-window and monitor operations are not implemented. Verify global shortcut and injection behavior with supported Windows versions and security contexts before release.
