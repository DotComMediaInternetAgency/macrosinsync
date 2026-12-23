use std::process::Command;
use std::thread;
use std::time::Duration;

use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

use crate::platform::{
    MonitorRect, ParsedKeyChord, PermissionsStatus, PlatformDriver, PlatformError, WindowActionKind,
};

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
}

const EVENT_MARK: i64 = 0x4D49_5359; // "MISY"

pub struct MacOsDriver;

impl MacOsDriver {
    fn ensure_accessibility() -> Result<(), PlatformError> {
        if unsafe { AXIsProcessTrusted() } {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied(
                "macOS Accessibility permission is required. Open System Settings -> Privacy & Security -> Accessibility and enable Macros in Sync.".into(),
            ))
        }
    }

    fn event_source() -> Result<CGEventSource, PlatformError> {
        Self::ensure_accessibility()?;
        CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| {
            PlatformError::PermissionDenied(
                "Unable to create macOS HID event source; verify Accessibility permission.".into(),
            )
        })
    }

    fn post_event(ev: &CGEvent) {
        ev.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, EVENT_MARK);
        ev.post(CGEventTapLocation::HID);
    }

    fn displays() -> Vec<MonitorRect> {
        let ids = CGDisplay::active_displays().unwrap_or_else(|_| vec![CGDisplay::main().id]);
        let mut rects: Vec<MonitorRect> = ids
            .into_iter()
            .map(|id| {
                let b = CGDisplay::new(id).bounds();
                MonitorRect {
                    x: b.origin.x as i32,
                    y: b.origin.y as i32,
                    w: b.size.width as i32,
                    h: b.size.height as i32,
                }
            })
            .collect();
        rects.sort_by_key(|r| (r.x, r.y));
        rects
    }

    fn hid_to_macos_keycode(hid: u16) -> Option<u16> {
        match hid {
            0x04 => Some(0),   // A
            0x05 => Some(11),  // B
            0x06 => Some(8),   // C
            0x07 => Some(2),   // D
            0x08 => Some(14),  // E
            0x09 => Some(3),   // F
            0x0A => Some(5),   // G
            0x0B => Some(4),   // H
            0x0C => Some(34),  // I
            0x0D => Some(38),  // J
            0x0E => Some(40),  // K
            0x0F => Some(37),  // L
            0x10 => Some(46),  // M
            0x11 => Some(45),  // N
            0x12 => Some(31),  // O
            0x13 => Some(35),  // P
            0x14 => Some(12),  // Q
            0x15 => Some(15),  // R
            0x16 => Some(1),   // S
            0x17 => Some(17),  // T
            0x18 => Some(32),  // U
            0x19 => Some(9),   // V
            0x1A => Some(13),  // W
            0x1B => Some(7),   // X
            0x1C => Some(16),  // Y
            0x1D => Some(6),   // Z
            0x1E => Some(18),  // 1
            0x1F => Some(19),  // 2
            0x20 => Some(20),  // 3
            0x21 => Some(21),  // 4
            0x22 => Some(23),  // 5
            0x23 => Some(22),  // 6
            0x24 => Some(26),  // 7
            0x25 => Some(28),  // 8
            0x26 => Some(25),  // 9
            0x27 => Some(29),  // 0
            0x28 => Some(36),  // Return
            0x29 => Some(53),  // Escape
            0x2A => Some(51),  // Delete / Backspace
            0x2B => Some(48),  // Tab
            0x2C => Some(49),  // Space
            0x2D => Some(27),  // -
            0x2E => Some(24),  // =
            0x2F => Some(33),  // [
            0x30 => Some(30),  // ]
            0x31 => Some(42),  // \
            0x33 => Some(41),  // ;
            0x34 => Some(39),  // '
            0x35 => Some(50),  // `
            0x36 => Some(43),  // ,
            0x37 => Some(47),  // .
            0x38 => Some(44),  // /
            0x39 => Some(57),  // Caps Lock
            0x3A => Some(122), // F1
            0x3B => Some(120), // F2
            0x3C => Some(99),  // F3
            0x3D => Some(118), // F4
            0x3E => Some(96),  // F5
            0x3F => Some(97),  // F6
            0x40 => Some(98),  // F7
            0x41 => Some(100), // F8
            0x42 => Some(101), // F9
            0x43 => Some(109), // F10
            0x44 => Some(103), // F11
            0x45 => Some(111), // F12
            0x4A => Some(115), // Home
            0x4B => Some(116), // PageUp
            0x4C => Some(117), // Forward Delete
            0x4D => Some(119), // End
            0x4E => Some(121), // PageDown
            0x4F => Some(124), // Right
            0x50 => Some(123), // Left
            0x51 => Some(125), // Down
            0x52 => Some(126), // Up
            _ => None,
        }
    }

    fn map_modifiers(mods: u8) -> CGEventFlags {
        let mut flags = CGEventFlags::empty();
        if (mods & 1) != 0 {
            flags |= CGEventFlags::CGEventFlagControl;
        }
        if (mods & 2) != 0 {
            flags |= CGEventFlags::CGEventFlagShift;
        }
        if (mods & 4) != 0 {
            flags |= CGEventFlags::CGEventFlagAlternate;
        }
        if (mods & 8) != 0 {
            flags |= CGEventFlags::CGEventFlagCommand;
        }
        flags
    }

    fn click_keycode(src: &CGEventSource, keycode: u16, flags: CGEventFlags) -> Result<(), PlatformError> {
        let down = CGEvent::new_keyboard_event(src.clone(), keycode, true)
            .map_err(|_| PlatformError::Failed("CGEvent key down failed".into()))?;
        down.set_flags(flags);
        Self::post_event(&down);

        thread::sleep(Duration::from_millis(6));

        let up = CGEvent::new_keyboard_event(src.clone(), keycode, false)
            .map_err(|_| PlatformError::Failed("CGEvent key up failed".into()))?;
        up.set_flags(flags);
        Self::post_event(&up);
        Ok(())
    }

    fn front_window_bounds() -> Result<(i32, i32, i32, i32), PlatformError> {
        let script = r#"tell application "System Events"
            set p to first application process whose frontmost is true
            if (count of windows of p) is 0 then error "No active window"
            set w to window 1 of p
            set pos to position of w
            set sz to size of w
            return (item 1 of pos as text) & "," & (item 2 of pos as text) & "," & (item 1 of sz as text) & "," & (item 2 of sz as text)
        end tell"#;
        let out = Command::new("osascript")
            .args(["-e", script])
            .output()
            .map_err(|e| PlatformError::Failed(format!("Could not query front window: {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(PlatformError::Failed(if err.is_empty() {
                "No frontmost application window is available.".into()
            } else {
                format!("Window inspection failed: {err}")
            }));
        }
        let raw = String::from_utf8_lossy(&out.stdout);
        let nums: Vec<i32> = raw
            .trim()
            .split(',')
            .filter_map(|part| part.trim().parse::<i32>().ok())
            .collect();
        if nums.len() != 4 {
            return Err(PlatformError::Failed(format!(
                "Unexpected macOS window geometry: {}",
                raw.trim()
            )));
        }
        Ok((nums[0], nums[1], nums[2], nums[3]))
    }

    fn set_front_window_bounds(x: i32, y: i32, w: i32, h: i32) -> Result<(), PlatformError> {
        let script = format!(
            r#"tell application "System Events"
                set p to first application process whose frontmost is true
                if (count of windows of p) is 0 then error "No active window"
                set w to window 1 of p
                try
                    set value of attribute "AXMinimized" of w to false
                end try
                set position of w to {{{x}, {y}}}
                set size of w to {{{w}, {h}}}
            end tell"#
        );
        let out = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| PlatformError::Failed(format!("Could not update front window: {e}")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(PlatformError::Failed(if err.is_empty() {
                "Failed to move or resize the frontmost window.".into()
            } else {
                format!("Window action failed: {err}")
            }));
        }
        Ok(())
    }
}

impl PlatformDriver for MacOsDriver {
    fn permissions_status(&self) -> PermissionsStatus {
        let accessibility = unsafe { AXIsProcessTrusted() };
        let input_monitoring = unsafe { CGPreflightListenEventAccess() };
        let guidance = if accessibility {
            "Accessibility permission granted. Global shortcuts, text injection, and window actions are ready on this Mac."
        } else {
            "Accessibility permission is required by macOS for simulated keystrokes and window positioning. Click Request / Open Settings, enable Macros in Sync, then click Recheck."
        };
        PermissionsStatus {
            host_os: "macos".into(),
            accessibility,
            input_monitoring,
            window_control_supported: true,
            guidance: guidance.into(),
        }
    }

    fn running_sync_clients(&self) -> Vec<String> {
        let Ok(out) = Command::new("/bin/ps").args(["-axo", "comm"]).output() else {
            return vec![];
        };
        if !out.status.success() {
            return vec![];
        }
        let listing = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        let mut active = Vec::new();
        if listing.contains("onedrive") {
            active.push("onedrive".into());
        }
        if listing.contains("dropbox") {
            active.push("dropbox".into());
        }
        if listing.contains("google drive") || listing.contains("googledrive") {
            active.push("google_drive".into());
        }
        if listing.contains("megasync") || listing.contains("/mega") {
            active.push("mega".into());
        }
        active
    }

    fn open_permission_settings(&self, kind: &str) -> Result<(), PlatformError> {
        let target = match kind {
            "input_monitoring" => {
                "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
            }
            _ => "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        };
        Command::new("open")
            .arg(target)
            .status()
            .map_err(|e| PlatformError::Failed(format!("Could not open System Settings: {e}")))?;
        Ok(())
    }

    fn request_permission(&self, kind: &str) -> Result<PermissionsStatus, PlatformError> {
        unsafe {
            match kind {
                "input_monitoring" => {
                    let _ = CGRequestListenEventAccess();
                }
                "accessibility" => {
                    let _ = CGRequestPostEventAccess();
                }
                _ => {
                    let _ = CGRequestPostEventAccess();
                    let _ = CGRequestListenEventAccess();
                }
            }
        }
        self.open_permission_settings(kind)?;
        Ok(self.permissions_status())
    }

    fn inject_text(&self, text: &str) -> Result<(), PlatformError> {
        let src = Self::event_source()?;
        let lines: Vec<&str> = text.split('\n').collect();
        for (line_idx, line) in lines.iter().enumerate() {
            let clean = line.strip_suffix('\r').unwrap_or(line);
            if !clean.is_empty() {
                // CGEventKeyboardSetUnicodeString caps at 20 UTF-16 code units per event.
                let mut chunk = String::new();
                let mut utf16_len = 0usize;
                for ch in clean.chars() {
                    let ch_len = ch.len_utf16();
                    if utf16_len + ch_len > 16 && !chunk.is_empty() {
                        let down = CGEvent::new_keyboard_event(src.clone(), 0, true)
                            .map_err(|_| PlatformError::Failed("CGEvent text down failed".into()))?;
                        down.set_string(&chunk);
                        Self::post_event(&down);
                        let up = CGEvent::new_keyboard_event(src.clone(), 0, false)
                            .map_err(|_| PlatformError::Failed("CGEvent text up failed".into()))?;
                        Self::post_event(&up);
                        thread::sleep(Duration::from_millis(4));
                        chunk.clear();
                        utf16_len = 0;
                    }
                    chunk.push(ch);
                    utf16_len += ch_len;
                }
                if !chunk.is_empty() {
                    let down = CGEvent::new_keyboard_event(src.clone(), 0, true)
                        .map_err(|_| PlatformError::Failed("CGEvent text down failed".into()))?;
                    down.set_string(&chunk);
                    Self::post_event(&down);
                    let up = CGEvent::new_keyboard_event(src.clone(), 0, false)
                        .map_err(|_| PlatformError::Failed("CGEvent text up failed".into()))?;
                    Self::post_event(&up);
                }
            }
            if line_idx + 1 < lines.len() {
                Self::click_keycode(&src, 36, CGEventFlags::empty())?;
            }
        }
        Ok(())
    }

    fn inject_key_chord(&self, chord: ParsedKeyChord) -> Result<(), PlatformError> {
        let src = Self::event_source()?;
        let keycode = Self::hid_to_macos_keycode(chord.hid_usage).ok_or_else(|| {
            PlatformError::Unavailable(format!(
                "Key usage 0x{:02X} is not mapped for macOS",
                chord.hid_usage
            ))
        })?;
        let flags = Self::map_modifiers(chord.modifiers);
        Self::click_keycode(&src, keycode, flags)
    }

    fn perform_window_action(&self, action: WindowActionKind) -> Result<(), PlatformError> {
        Self::ensure_accessibility()?;
        let displays = Self::displays();
        if displays.is_empty() {
            return Err(PlatformError::Failed("No active displays detected".into()));
        }
        let (wx, wy, ww, wh) = Self::front_window_bounds()?;
        let cx = wx + ww / 2;
        let cy = wy + wh / 2;
        let current_idx = displays
            .iter()
            .position(|d| d.contains_point(cx, cy))
            .unwrap_or(0);
        let cur = displays[current_idx];
        let usable_top = |d: MonitorRect| if d.y == 0 { 25 } else { d.y };

        match action {
            WindowActionKind::Maximize => {
                let top = usable_top(cur);
                Self::set_front_window_bounds(cur.x, top, cur.w, (cur.h - (top - cur.y)).max(200))
            }
            WindowActionKind::Restore => {
                let top = usable_top(cur);
                let avail_h = (cur.h - (top - cur.y)).max(240);
                let target_w = ((cur.w as f64) * 0.78).round() as i32;
                let target_h = ((avail_h as f64) * 0.78).round() as i32;
                let target_x = cur.x + (cur.w - target_w) / 2;
                let target_y = top + (avail_h - target_h) / 2;
                Self::set_front_window_bounds(target_x, target_y, target_w, target_h)
            }
            WindowActionKind::MoveNextMonitor => {
                if displays.len() < 2 {
                    return Err(PlatformError::Unavailable(
                        "Only one active display was detected.".into(),
                    ));
                }
                let next = displays[(current_idx + 1) % displays.len()];
                let top = usable_top(next);
                let avail_h = (next.h - (top - next.y)).max(200);
                let target_w = ww.min(next.w).max(320);
                let target_h = wh.min(avail_h).max(240);
                let rel_x = (wx - cur.x).max(0);
                let rel_y = (wy - cur.y).max(0);
                let target_x = (next.x + rel_x).clamp(next.x, next.x + next.w - target_w);
                let target_y = (top + rel_y).clamp(top, top + avail_h - target_h);
                Self::set_front_window_bounds(target_x, target_y, target_w, target_h)
            }
        }
    }
}
