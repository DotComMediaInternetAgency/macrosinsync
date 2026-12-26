//! Cross-platform OS adapter boundary for MacrosInSync.
//!
//! Abstracts permissions, keyboard/text injection, monitor enumeration, and
//! active-window control across macOS and Windows.

use serde::{Deserialize, Serialize};
use std::fmt;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub mod permission_panel;
#[cfg(target_os = "windows")]
mod windows;

#[derive(Debug, Clone)]
pub enum PlatformError {
    PermissionDenied(String),
    Unavailable(String),
    Failed(String),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::PermissionDenied(msg)
            | PlatformError::Unavailable(msg)
            | PlatformError::Failed(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for PlatformError {}

/// Whether the system starts the app at login, as the system reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoginItemStatus {
    On,
    Off,
    /// Registered, but switched off or awaiting approval in system settings.
    NeedsApproval,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionsStatus {
    pub host_os: String,
    pub accessibility: bool,
    pub input_monitoring: bool,
    pub window_control_supported: bool,
    pub guidance: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl MonitorRect {
    pub fn contains_point(self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowActionKind {
    Maximize,
    Restore,
    MoveNextMonitor,
}

impl WindowActionKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "maximize" => Some(Self::Maximize),
            "restore" => Some(Self::Restore),
            "move_next_monitor" => Some(Self::MoveNextMonitor),
            _ => None,
        }
    }
}

/// Parsed USB HID usage ID and modifier bitmask (`Ctrl=1, Shift=2, Alt=4, Meta/Win/Cmd=8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedKeyChord {
    pub hid_usage: u16,
    pub modifiers: u8,
}

pub fn parse_key_chord(raw: &str) -> Result<ParsedKeyChord, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Key action cannot be empty".into());
    }

    // Single Unicode character fallback (matches early MACRO_FORMAT drafts).
    if trimmed.chars().count() == 1 && !trimmed.contains('+') {
        let ch = trimmed.chars().next().unwrap();
        if let Some((hid, shift)) = char_to_hid(ch) {
            return Ok(ParsedKeyChord {
                hid_usage: hid,
                modifiers: if shift { 2 } else { 0 },
            });
        }
        return Err(format!("Unsupported key '{trimmed}'"));
    }

    let mut modifiers: u8 = 0;
    let mut main_hid: Option<u16> = None;

    for part in trimmed.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= 1,
            "shift" => modifiers |= 2,
            "alt" | "option" | "opt" => modifiers |= 4,
            "cmd" | "command" | "super" | "meta" | "win" | "cmdorctrl" | "commandorcontrol" => {
                #[cfg(target_os = "macos")]
                {
                    if matches!(
                        part.to_ascii_lowercase().as_str(),
                        "cmdorctrl" | "commandorcontrol"
                    ) {
                        modifiers |= 8;
                    } else if matches!(
                        part.to_ascii_lowercase().as_str(),
                        "cmd" | "command" | "super" | "meta" | "win"
                    ) {
                        modifiers |= 8;
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    if matches!(
                        part.to_ascii_lowercase().as_str(),
                        "cmdorctrl" | "commandorcontrol"
                    ) {
                        modifiers |= 1;
                    } else {
                        modifiers |= 8;
                    }
                }
            }
            other => {
                if main_hid.is_some() {
                    return Err(format!(
                        "Key chord '{trimmed}' has more than one primary key"
                    ));
                }
                main_hid = Some(
                    named_key_to_hid(other)
                        .ok_or_else(|| format!("Unsupported key name '{part}' in '{trimmed}'"))?,
                );
            }
        }
    }

    let hid_usage = main_hid.ok_or_else(|| {
        format!("Key chord '{trimmed}' must end with a non-modifier key (e.g. Ctrl+Alt+F)")
    })?;

    Ok(ParsedKeyChord {
        hid_usage,
        modifiers,
    })
}

fn char_to_hid(ch: char) -> Option<(u16, bool)> {
    match ch {
        'a'..='z' => Some((0x04 + (ch as u16 - 'a' as u16), false)),
        'A'..='Z' => Some((0x04 + (ch as u16 - 'A' as u16), true)),
        '1'..='9' => Some((0x1E + (ch as u16 - '1' as u16), false)),
        '0' => Some((0x27, false)),
        '\n' | '\r' => Some((0x28, false)),
        '\t' => Some((0x2B, false)),
        ' ' => Some((0x2C, false)),
        '-' => Some((0x2D, false)),
        '=' => Some((0x2E, false)),
        '[' => Some((0x2F, false)),
        ']' => Some((0x30, false)),
        '\\' => Some((0x31, false)),
        ';' => Some((0x33, false)),
        '\'' => Some((0x34, false)),
        '`' => Some((0x35, false)),
        ',' => Some((0x36, false)),
        '.' => Some((0x37, false)),
        '/' => Some((0x38, false)),
        _ => None,
    }
}

fn named_key_to_hid(name: &str) -> Option<u16> {
    if name.chars().count() == 1 {
        let ch = name.chars().next()?;
        return char_to_hid(ch).map(|(hid, _)| hid);
    }
    match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => Some(0x28),
        "esc" | "escape" => Some(0x29),
        "backspace" | "bksp" => Some(0x2A),
        "tab" => Some(0x2B),
        "space" | "spacebar" => Some(0x2C),
        "minus" => Some(0x2D),
        "equal" | "equals" | "plus" => Some(0x2E),
        "capslock" => Some(0x39),
        "f1" => Some(0x3A),
        "f2" => Some(0x3B),
        "f3" => Some(0x3C),
        "f4" => Some(0x3D),
        "f5" => Some(0x3E),
        "f6" => Some(0x3F),
        "f7" => Some(0x40),
        "f8" => Some(0x41),
        "f9" => Some(0x42),
        "f10" => Some(0x43),
        "f11" => Some(0x44),
        "f12" => Some(0x45),
        "insert" => Some(0x49),
        "home" => Some(0x4A),
        "pageup" | "pgup" => Some(0x4B),
        "delete" | "del" => Some(0x4C),
        "end" => Some(0x4D),
        "pagedown" | "pgdn" => Some(0x4E),
        "right" | "arrowright" => Some(0x4F),
        "left" | "arrowleft" => Some(0x50),
        "down" | "arrowdown" => Some(0x51),
        "up" | "arrowup" => Some(0x52),
        _ => None,
    }
}

/// What the permission guide needs to know to follow System Settings.
#[derive(Debug, Clone, Default)]
pub struct PermissionGuideContext {
    pub accessibility: bool,
    /// The System Settings window: left, top, width, height.
    pub settings_frame: Option<(i32, i32, i32, i32)>,
    /// A sheet or dialog of System Settings is in front of the list.
    pub sheet_open: bool,
    pub auth_prompt_visible: bool,
}

pub trait PlatformDriver: Send + Sync {
    /// The app in use now, to hand the keyboard back to later.
    fn focus_target(&self) -> Option<u64> {
        None
    }

    /// Brings `target` to the front; true once it has the keyboard.
    fn focus(&self, _target: u64) -> bool {
        false
    }

    /// The computer's name as its owner set it.
    fn device_name(&self) -> String {
        "This computer".into()
    }

    /// Seconds to add to UTC for local time now.
    fn utc_offset_secs(&self) -> i64 {
        0
    }

    fn permission_guide_context(&self) -> PermissionGuideContext {
        PermissionGuideContext {
            accessibility: self.permissions_status().accessibility,
            ..Default::default()
        }
    }
    fn permissions_status(&self) -> PermissionsStatus;
    fn running_sync_clients(&self) -> Vec<String>;
    fn open_permission_settings(&self, kind: &str) -> Result<(), PlatformError>;
    fn request_permission(&self, kind: &str) -> Result<PermissionsStatus, PlatformError>;
    fn inject_text(&self, text: &str) -> Result<(), PlatformError>;
    fn inject_key_chord(&self, chord: ParsedKeyChord) -> Result<(), PlatformError>;
    fn perform_window_action(&self, action: WindowActionKind) -> Result<(), PlatformError>;

    /// Blocks until the shortcut's modifier keys are up, so that they cannot
    /// turn typed text into commands.
    fn wait_for_modifier_release(&self) -> Result<(), PlatformError> {
        Ok(())
    }
    fn login_item_status(&self) -> LoginItemStatus {
        LoginItemStatus::Off
    }
    fn set_launch_at_login(&self, _enabled: bool) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(
            "Launch at login is only supported on macOS and Windows.".into(),
        ))
    }
    fn open_login_items(&self) -> Result<(), PlatformError> {
        Ok(())
    }
    /// Only meaningful while the app is still finishing its launch.
    fn launched_at_login(&self) -> bool {
        false
    }
    fn session_locked(&self) -> bool {
        false
    }
    /// Keeps the system from throttling a background app that waits for shortcuts.
    fn prevent_app_nap(&self) {}
}

/// How long to wait for the shortcut keys to be released.
pub const MODIFIER_RELEASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Polls `held` until no modifier is down, or gives up after the timeout.
pub fn wait_until_released(held: impl Fn() -> bool) -> Result<(), PlatformError> {
    let started = std::time::Instant::now();
    while held() {
        if started.elapsed() >= MODIFIER_RELEASE_TIMEOUT {
            return Err(PlatformError::Failed(
                "Shortcut keys were still held, so nothing was typed. Release them and try again."
                    .into(),
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // Lets the target app see the key releases before input arrives.
    std::thread::sleep(std::time::Duration::from_millis(30));
    Ok(())
}

pub fn native_driver() -> Box<dyn PlatformDriver> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsDriver)
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsDriver)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Box::new(UnsupportedDriver)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
struct UnsupportedDriver;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl PlatformDriver for UnsupportedDriver {
    fn permissions_status(&self) -> PermissionsStatus {
        PermissionsStatus {
            host_os: std::env::consts::OS.into(),
            accessibility: false,
            input_monitoring: false,
            window_control_supported: false,
            guidance: "Native macro input requires macOS or Windows.".into(),
        }
    }

    fn running_sync_clients(&self) -> Vec<String> {
        vec![]
    }

    fn open_permission_settings(&self, _kind: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(
            "System permission settings links are only supported on macOS and Windows.".into(),
        ))
    }

    fn request_permission(&self, _kind: &str) -> Result<PermissionsStatus, PlatformError> {
        Err(PlatformError::Unavailable(
            "Permission requests are only supported on macOS and Windows.".into(),
        ))
    }

    fn inject_text(&self, _text: &str) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(
            "Keyboard injection is only supported on macOS and Windows.".into(),
        ))
    }

    fn inject_key_chord(&self, _chord: ParsedKeyChord) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(
            "Key press injection is only supported on macOS and Windows.".into(),
        ))
    }

    fn perform_window_action(&self, _action: WindowActionKind) -> Result<(), PlatformError> {
        Err(PlatformError::Unavailable(
            "Window actions are only supported on macOS and Windows.".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_key_chord_supports_mixed_case_named_keys_and_modifiers() {
        let chord = parse_key_chord("Ctrl+Alt+Right").expect("Ctrl+Alt+Right should parse");
        assert_eq!(chord.hid_usage, 0x4F);
        assert_eq!(chord.modifiers, 1 | 4);

        let ret = parse_key_chord("Return").expect("Return should parse");
        assert_eq!(ret.hid_usage, 0x28);
        assert_eq!(ret.modifiers, 0);

        let fn_key = parse_key_chord("Shift+F12").expect("Shift+F12 should parse");
        assert_eq!(fn_key.hid_usage, 0x45);
        assert_eq!(fn_key.modifiers, 2);
    }

    #[test]
    fn parse_key_chord_handles_single_chars_and_errors() {
        let upper = parse_key_chord("A").expect("single uppercase char should parse");
        assert_eq!(upper.hid_usage, 0x04);
        assert_eq!(upper.modifiers, 2);

        assert!(parse_key_chord("").is_err());
        assert!(parse_key_chord("Ctrl+Shift").is_err());
        assert!(parse_key_chord("Ctrl+A+B").is_err());
        assert!(parse_key_chord("Ctrl+NonExistentKey").is_err());
    }

    #[test]
    fn window_action_and_monitor_rect_helpers_behave_as_expected() {
        assert_eq!(
            WindowActionKind::parse("Maximize"),
            Some(WindowActionKind::Maximize)
        );
        assert_eq!(
            WindowActionKind::parse("move_next_monitor"),
            Some(WindowActionKind::MoveNextMonitor)
        );
        assert_eq!(WindowActionKind::parse("unknown"), None);

        let rect = MonitorRect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        };
        assert!(rect.contains_point(0, 0));
        assert!(rect.contains_point(1919, 1079));
        assert!(!rect.contains_point(1920, 1080));
    }
}
