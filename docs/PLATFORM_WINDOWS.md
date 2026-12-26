# Windows Platform Specification

## Native responsibilities

The shared Rust core (`model.rs`, `lib.rs`) owns macro validation, persistence, and sequencing. `src-tauri/src/platform/windows.rs` implements `PlatformDriver` using `windows-sys` (`Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_WindowsAndMessaging`, `Win32_Graphics_Gdi`):

- **Permissions & UIPI**: Standard desktop `SendInput`, `RegisterHotKey`, and Win32 window calls are available without a macOS-style Accessibility gate. Target windows running with higher integrity/Administrator elevation are isolated by Windows UIPI; failures from `SetWindowPos` surface an explicit UI error.
- **Keyboard & text injection**: Uses `SendInput` with `KEYEVENTF_UNICODE` (and `VK_RETURN` for newlines) for `inject_text`, and `MapVirtualKeyW` + `SendInput` (including `KEYEVENTF_EXTENDEDKEY` for navigation and Windows keys) for `inject_key_chord`.
- **Window & monitor control**: Uses `GetForegroundWindow`, `ShowWindow` (`SW_MAXIMIZE`, `SW_RESTORE`), `EnumDisplayMonitors` + `GetMonitorInfoW` (`rcWork` work areas so taskbars are respected), `MonitorFromWindow`, `GetWindowRect`, and `SetWindowPos` for `maximize`, `restore`, and `move_next_monitor`. Returns explicit errors when no foreground window is active or only one monitor is attached.

## Input, login and background

Typing waits for modifiers to be released (`GetAsyncKeyState`). Launch at login is a `HKCU` Run entry with `--login`, which starts hidden; a switch-off in Task Manager (`StartupApproved`) is reported as needing approval. Notifications use `tauri-plugin-notification`. The installer is per-machine NSIS.

## Provider folders & tray behavior

Uses `%OneDrive%` when set and standard `%USERPROFILE%` paths (`OneDrive`, `Dropbox`, `Google Drive`, `MEGA`) as suggestions, checks folder writability and running sync processes via native Win32 `CreateToolhelp32Snapshot`, and lets users pick any custom folder. Closing the window hides to the Windows notification area using `brand/concepts/keycap-monogram/tray-windows-32.png` so global hotkeys and folder sync remain active. This is the light mark, cropped close so it stays legible at tray size, on a transparent background for contrast on the dark Windows tray surface; see [Brand and Asset Guidelines](BRAND_GUIDELINES.md). An animation chosen under Settings → Appearance replaces it with 32 px colour frames that move while a macro runs; Windows shows no movement while the icon is in the closed hidden-icons overflow.

## Current status

The Tauri shell, shared UI, and `windows.rs` adapter are implemented in source. The platform adapter cross-compiles for `x86_64-pc-windows-msvc`. The whole app has not been built on Windows, and packaging and runtime behaviour are not yet verified.
