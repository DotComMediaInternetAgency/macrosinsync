# macOS Platform Specification

## Native responsibilities

The shared Rust core (`model.rs`, `lib.rs`) owns macro validation, persistence, and sequencing. `src-tauri/src/platform/macos.rs` implements `PlatformDriver` for macOS:

- **Permissions**: Checks `AXIsProcessTrusted()` (ApplicationServices) for Accessibility and `CGPreflightListenEventAccess()` (CoreGraphics) for Input Monitoring. `request_permission` calls `CGRequestPostEventAccess()` / `CGRequestListenEventAccess()` and opens `x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility` (or `Privacy_ListenEvent`). Live permission state is rechecked on window focus and via Settings.
- **Keyboard & text injection**: Uses `CGEventSource(HIDSystemState)` and `CGEvent::new_keyboard_event` posted to `CGEventTapLocation::Session` (marked with `EVENT_SOURCE_USER_DATA`). `inject_text` chunks strings to <=16 UTF-16 code units per event (respecting CoreGraphics's 20-unit limit) and sends Return key events for newlines. `inject_key_chord` maps USB HID usage IDs and `CGEventFlags` (`Control`, `Shift`, `Alternate`, `Command`).
- **Window & monitor control**: Enumerates active monitors with `CGDisplay::active_displays()` and `CGDisplay::new(id).bounds()`, and inspects/updates the frontmost window through `AXUIElement` (`AXMinimized`, `AXPosition`, `AXSize`) for `maximize`, `restore`, and `move_next_monitor`. Returns explicit errors if Accessibility is denied, no active window exists, or fewer than two displays are connected.

## Input, login and background

Input is posted at `CGEventTapLocation::Session`, after shortcut modifiers are released (`CGEventSourceFlagsState`). Window actions use the Accessibility API (`AXUIElement`). Launch at login uses `SMAppService` (macOS 13+) and recognises a login launch from its Apple event. The app opts out of App Nap, detects screen lock with `CGSessionCopyCurrentDictionary`, and posts notifications through `UNUserNotificationCenter`, which needs an app bundle.

## Accessibility guide

Asking for Accessibility calls `CGRequestPostEventAccess`, which lists MacrosInSync and shows the system prompt, opens **Privacy & Security → Accessibility**, and shows a floating AppKit panel beside it (`src-tauri/src/platform/permission_panel.rs`) with an arrow at the **+** below the app list. Both follow the System Settings window and the password prompt (`CGWindowListCopyWindowInfo`). macOS has no API for this, and an app without Accessibility cannot read or click controls in another app, so the arrow is placed from the window frame: it can be off when the list is short or a future macOS moves the button. The steps shown depend on whether macOS is 27.3 or later.

## Provider folders & tray behavior

Detects `~/Library/CloudStorage/*` entries for OneDrive, Dropbox, Google Drive, and MEGA plus fallback home folders (`~/OneDrive`, `~/MEGA`), checks directory writability and running sync-client processes on snapshot refresh, and lets users pick any custom folder. Closing the main window hides to the macOS menu bar using `brand/concepts/keycap-monogram/menubar-template-32.png` with Tauri's templated icon API; the template is monochrome and adapts to the menu bar appearance. An animation chosen under Settings → Appearance replaces it with 44 px template frames that move while a macro runs. Dock reopen (`RunEvent::Reopen`) and tray actions restore via `app.show()` + `unminimize` + `show` + `set_focus`. See [Brand and Asset Guidelines](BRAND_GUIDELINES.md) for the shared icon contract.

## Current status

The Tauri shell, shared UI, and `macos.rs` adapter are implemented in source. The source compiles and its unit tests pass. Bundling, signing, permission prompts and runtime behaviour are not yet verified.
