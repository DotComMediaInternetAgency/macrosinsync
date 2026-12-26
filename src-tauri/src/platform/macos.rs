use std::ffi::c_void;
use std::process::Command;
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use core_foundation::base::{CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionaryRef;
use core_foundation::string::{CFString, CFStringRef};
use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGSize};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{class, msg_send};
use objc2_foundation::{
    NSActivityOptions, NSAppleEventDescriptor, NSAppleEventManager, NSProcessInfo, NSString,
    NSTimeZone,
};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::platform::{
    wait_until_released, LoginItemStatus, MonitorRect, ParsedKeyChord, PermissionGuideContext,
    PermissionsStatus, PlatformDriver, PlatformError, WindowActionKind,
};

type AXUIElementRef = *const c_void;
const AX_SUCCESS: i32 = 0;
const AX_VALUE_CGPOINT: u32 = 1;
const AX_VALUE_CGSIZE: u32 = 2;
/// Shift, Control, Option and Command in `CGEventFlags`.
const MODIFIER_FLAGS: u64 = 0x0002_0000 | 0x0004_0000 | 0x0008_0000 | 0x0010_0000;
const HID_SYSTEM_STATE: i32 = 1;

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> AXUIElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementSetAttributeValue(
        element: AXUIElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> i32;
    fn AXUIElementSetMessagingTimeout(element: AXUIElementRef, seconds: f32) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> CFTypeRef;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
}

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCopyComputerName(store: *const c_void, encoding: *mut u32) -> CFStringRef;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
    fn CGWindowListCopyWindowInfo(option: u32, window: u32) -> CFTypeRef;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(value: CFTypeRef);
    fn CFDictionaryGetValue(dictionary: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
    fn CFBooleanGetValue(value: CFTypeRef) -> u8;
}

const EVENT_MARK: i64 = 0x4D49_5359; // "MISY"

/// An owned Core Foundation reference, released when dropped.
struct Owned(CFTypeRef);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the value came from a Create or Copy call.
            unsafe { CFRelease(self.0) };
        }
    }
}

fn ax_copy(element: AXUIElementRef, name: &str) -> Option<Owned> {
    let attribute = CFString::new(name);
    let mut value: CFTypeRef = std::ptr::null();
    // SAFETY: `element` is live and `value` receives an owned reference.
    let status = unsafe {
        AXUIElementCopyAttributeValue(element, attribute.as_concrete_TypeRef(), &mut value)
    };
    (status == AX_SUCCESS && !value.is_null()).then(|| Owned(value))
}

fn ax_set(element: AXUIElementRef, name: &str, value: CFTypeRef) -> bool {
    let attribute = CFString::new(name);
    // SAFETY: `element` and `value` are live for the duration of the call.
    unsafe {
        AXUIElementSetAttributeValue(element, attribute.as_concrete_TypeRef(), value) == AX_SUCCESS
    }
}

fn frontmost_pid() -> Option<i32> {
    // SAFETY: documented NSWorkspace and NSRunningApplication selectors.
    unsafe {
        let workspace: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let app: Option<Retained<AnyObject>> = msg_send![&*workspace, frontmostApplication];
        let app = app?;
        let pid: i32 = msg_send![&*app, processIdentifier];
        Some(pid)
    }
}

/// The focused window of the frontmost app, through the Accessibility API.
fn front_window() -> Result<Owned, PlatformError> {
    let missing = || PlatformError::Failed("No active window is available to control.".into());
    let pid = frontmost_pid().ok_or_else(missing)?;
    // SAFETY: returns an owned element for any process ID.
    let app = Owned(unsafe { AXUIElementCreateApplication(pid) });
    if app.0.is_null() {
        return Err(missing());
    }
    // SAFETY: `app` is live.
    unsafe { AXUIElementSetMessagingTimeout(app.0, 0.5) };
    ax_copy(app.0, "AXFocusedWindow").ok_or_else(missing)
}

/// The app's own login item.
fn login_service() -> Retained<SMAppService> {
    // SAFETY: the class exists on macOS 13, the minimum this app supports.
    unsafe { SMAppService::mainAppService() }
}

struct Activity(#[allow(dead_code)] Retained<ProtocolObject<dyn NSObjectProtocol>>);
// SAFETY: the token is never used again; it only has to stay alive.
unsafe impl Send for Activity {}
unsafe impl Sync for Activity {}

pub struct MacOsDriver;

impl MacOsDriver {
    fn ensure_accessibility() -> Result<(), PlatformError> {
        if unsafe { AXIsProcessTrusted() } {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied(
                "macOS Accessibility permission is required. Open System Settings -> Privacy & Security -> Accessibility and enable MacrosInSync.".into(),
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

    /// Posts at the session tap, as apps should. Events posted at the HID tap
    /// look like physical input to tools such as InputInSync.
    fn post_event(ev: &CGEvent) {
        ev.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, EVENT_MARK);
        ev.post(CGEventTapLocation::Session);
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

    fn click_keycode(
        src: &CGEventSource,
        keycode: u16,
        flags: CGEventFlags,
    ) -> Result<(), PlatformError> {
        let down = CGEvent::new_keyboard_event(src.clone(), keycode, true)
            .map_err(|_| PlatformError::Failed("CGEvent key down failed".into()))?;
        down.set_flags(flags);
        Self::post_event(&down);

        thread::sleep(Duration::from_millis(6));

        let up = CGEvent::new_keyboard_event(src.clone(), keycode, false)
            .map_err(|_| PlatformError::Failed("CGEvent key up failed".into()))?;
        // Released with no flags, so no modifier is left looking held.
        up.set_flags(CGEventFlags::empty());
        Self::post_event(&up);
        Ok(())
    }

    fn window_bounds(window: AXUIElementRef) -> Result<(i32, i32, i32, i32), PlatformError> {
        let unreadable = || PlatformError::Failed("Could not read the active window.".into());
        let position = ax_copy(window, "AXPosition").ok_or_else(unreadable)?;
        let size = ax_copy(window, "AXSize").ok_or_else(unreadable)?;
        let mut point = CGPoint::new(0.0, 0.0);
        let mut extent = CGSize::new(0.0, 0.0);
        // SAFETY: each output matches the requested AXValue type.
        let read = unsafe {
            AXValueGetValue(
                position.0,
                AX_VALUE_CGPOINT,
                (&mut point as *mut CGPoint).cast(),
            ) && AXValueGetValue(size.0, AX_VALUE_CGSIZE, (&mut extent as *mut CGSize).cast())
        };
        if !read {
            return Err(unreadable());
        }
        Ok((
            point.x as i32,
            point.y as i32,
            extent.width as i32,
            extent.height as i32,
        ))
    }

    fn set_window_bounds(
        window: AXUIElementRef,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> Result<(), PlatformError> {
        // Fails harmlessly for windows that are not minimized.
        ax_set(
            window,
            "AXMinimized",
            CFBoolean::false_value().as_CFTypeRef(),
        );
        let point = CGPoint::new(f64::from(x), f64::from(y));
        let extent = CGSize::new(f64::from(w), f64::from(h));
        // SAFETY: each pointer matches the AXValue type it is created as.
        let (position, size) = unsafe {
            (
                Owned(AXValueCreate(
                    AX_VALUE_CGPOINT,
                    (&point as *const CGPoint).cast(),
                )),
                Owned(AXValueCreate(
                    AX_VALUE_CGSIZE,
                    (&extent as *const CGSize).cast(),
                )),
            )
        };
        let moved = ax_set(window, "AXPosition", position.0);
        let sized = ax_set(window, "AXSize", size.0);
        if moved && sized {
            Ok(())
        } else {
            Err(PlatformError::Failed(
                "The active window refused to be moved or resized.".into(),
            ))
        }
    }
}

/// Owner and frame of each on-screen window. Neither needs Screen Recording
/// permission.
type WindowFrame = (i32, i32, i32, i32);

fn on_screen_windows() -> Vec<(String, Option<WindowFrame>)> {
    const ON_SCREEN_ONLY: u32 = 1;
    let list = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY, 0) };
    if list.is_null() {
        return Vec::new();
    }
    // CFArray and CFDictionary are toll-free bridged to their Foundation types.
    let array: &AnyObject = unsafe { &*list.cast::<AnyObject>() };
    let mut windows = Vec::new();
    unsafe {
        let count: usize = msg_send![array, count];
        for index in 0..count {
            let info: *const AnyObject = msg_send![array, objectAtIndex: index];
            let owner: *const NSString =
                msg_send![info, objectForKey: &*NSString::from_str("kCGWindowOwnerName")];
            let Some(owner) = owner.as_ref() else {
                continue;
            };
            let bounds: *const AnyObject =
                msg_send![info, objectForKey: &*NSString::from_str("kCGWindowBounds")];
            let frame = bounds.as_ref().and_then(|bounds| {
                let value = |key: &str| {
                    let number: *const AnyObject =
                        msg_send![bounds, objectForKey: &*NSString::from_str(key)];
                    number.as_ref().map(|number| {
                        let value: f64 = msg_send![number, doubleValue];
                        value as i32
                    })
                };
                Some((value("X")?, value("Y")?, value("Width")?, value("Height")?))
            });
            windows.push((owner.to_string(), frame));
        }
        CFRelease(list);
    }
    windows
}

impl PlatformDriver for MacOsDriver {
    fn focus_target(&self) -> Option<u64> {
        frontmost_pid()
            .filter(|pid| u32::try_from(*pid).is_ok_and(|pid| pid != std::process::id()))
            .and_then(|pid| u64::try_from(pid).ok())
    }

    fn focus(&self, target: u64) -> bool {
        let Ok(pid) = i32::try_from(target) else {
            return false;
        };
        unsafe {
            let running: Option<Retained<AnyObject>> = msg_send![
                class!(NSRunningApplication),
                runningApplicationWithProcessIdentifier: pid
            ];
            let Some(running) = running else {
                return false;
            };
            // NSApplicationActivateIgnoringOtherApps
            let _: bool = msg_send![&*running, activateWithOptions: 2usize];
        }
        for _ in 0..40 {
            if frontmost_pid() == Some(pid) {
                return true;
            }
            thread::sleep(Duration::from_millis(25));
        }
        false
    }

    fn utc_offset_secs(&self) -> i64 {
        NSTimeZone::localTimeZone().secondsFromGMT() as i64
    }

    fn device_name(&self) -> String {
        let name =
            unsafe { SCDynamicStoreCopyComputerName(std::ptr::null(), std::ptr::null_mut()) };
        if name.is_null() {
            return "Mac".into();
        }
        unsafe { CFString::wrap_under_create_rule(name) }.to_string()
    }

    fn permission_guide_context(&self) -> PermissionGuideContext {
        let mut context = PermissionGuideContext {
            accessibility: unsafe { AXIsProcessTrusted() },
            ..Default::default()
        };
        let mut settings_windows = Vec::new();
        for (owner, frame) in on_screen_windows() {
            match owner.as_str() {
                "SecurityAgent" | "CoreServicesUIAgent" => context.auth_prompt_visible = true,
                "System Settings" => settings_windows.extend(frame),
                _ => {}
            }
        }
        // The largest is the window itself; any other is a sheet or dialog.
        let area = |f: &WindowFrame| i64::from(f.2) * i64::from(f.3);
        context.settings_frame = settings_windows.iter().copied().max_by_key(area);
        context.sheet_open = settings_windows
            .iter()
            .filter(|f| f.2 > 200 && f.3 > 100)
            .count()
            > 1;
        context
    }

    fn permissions_status(&self) -> PermissionsStatus {
        let accessibility = unsafe { AXIsProcessTrusted() };
        let input_monitoring = unsafe { CGPreflightListenEventAccess() };
        let guidance = if accessibility {
            "Accessibility permission granted. Global shortcuts, text injection, and window actions are ready on this Mac."
        } else {
            "Accessibility permission is required by macOS for simulated keystrokes and window positioning. Open Settings shows a step-by-step guide beside System Settings."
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
                        let down =
                            CGEvent::new_keyboard_event(src.clone(), 0, true).map_err(|_| {
                                PlatformError::Failed("CGEvent text down failed".into())
                            })?;
                        down.set_string(&chunk);
                        down.set_flags(CGEventFlags::empty());
                        Self::post_event(&down);
                        let up = CGEvent::new_keyboard_event(src.clone(), 0, false)
                            .map_err(|_| PlatformError::Failed("CGEvent text up failed".into()))?;
                        up.set_flags(CGEventFlags::empty());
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
                    down.set_flags(CGEventFlags::empty());
                    Self::post_event(&down);
                    let up = CGEvent::new_keyboard_event(src.clone(), 0, false)
                        .map_err(|_| PlatformError::Failed("CGEvent text up failed".into()))?;
                    up.set_flags(CGEventFlags::empty());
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
        let window = front_window()?;
        let (wx, wy, ww, wh) = Self::window_bounds(window.0)?;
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
                Self::set_window_bounds(
                    window.0,
                    cur.x,
                    top,
                    cur.w,
                    (cur.h - (top - cur.y)).max(200),
                )
            }
            WindowActionKind::Restore => {
                let top = usable_top(cur);
                let avail_h = (cur.h - (top - cur.y)).max(240);
                let target_w = ((cur.w as f64) * 0.78).round() as i32;
                let target_h = ((avail_h as f64) * 0.78).round() as i32;
                let target_x = cur.x + (cur.w - target_w) / 2;
                let target_y = top + (avail_h - target_h) / 2;
                Self::set_window_bounds(window.0, target_x, target_y, target_w, target_h)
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
                Self::set_window_bounds(window.0, target_x, target_y, target_w, target_h)
            }
        }
    }

    fn wait_for_modifier_release(&self) -> Result<(), PlatformError> {
        // SAFETY: a plain read of the physical modifier state.
        wait_until_released(|| unsafe {
            CGEventSourceFlagsState(HID_SYSTEM_STATE) & MODIFIER_FLAGS != 0
        })
    }

    fn login_item_status(&self) -> LoginItemStatus {
        // SAFETY: a plain property read.
        match unsafe { login_service().status() } {
            SMAppServiceStatus::Enabled => LoginItemStatus::On,
            SMAppServiceStatus::RequiresApproval => LoginItemStatus::NeedsApproval,
            _ => LoginItemStatus::Off,
        }
    }

    fn set_launch_at_login(&self, enabled: bool) -> Result<(), PlatformError> {
        let service = login_service();
        // SAFETY: called on the app's own service.
        let result = unsafe {
            if enabled {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        match result {
            Ok(()) => Ok(()),
            // Already in the requested state, or waiting for the user's approval.
            Err(_) if (self.login_item_status() != LoginItemStatus::Off) == enabled => Ok(()),
            Err(error) => Err(PlatformError::Failed(
                error.localizedDescription().to_string(),
            )),
        }
    }

    fn open_login_items(&self) -> Result<(), PlatformError> {
        // SAFETY: the class exists on every supported macOS.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
        Ok(())
    }

    fn launched_at_login(&self) -> bool {
        let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
            return false;
        };
        // `keyAEPropData` is `keyAELaunchedAsLogInItem` for a login item.
        let (key, login_item) = (u32::from_be_bytes(*b"prdt"), u32::from_be_bytes(*b"lgit"));
        // SAFETY: the selector takes a four-character code and returns a descriptor.
        let reason: Option<Retained<NSAppleEventDescriptor>> =
            unsafe { msg_send![&*event, paramDescriptorForKeyword: key] };
        reason.is_some_and(|reason| reason.enumCodeValue() == login_item)
    }

    fn session_locked(&self) -> bool {
        // SAFETY: returns an owned dictionary, or null outside a GUI session.
        let session = Owned(unsafe { CGSessionCopyCurrentDictionary() }.cast());
        if session.0.is_null() {
            return false;
        }
        let key = CFString::new("CGSSessionScreenIsLocked");
        // SAFETY: the dictionary is live; the value is borrowed from it.
        unsafe {
            let value = CFDictionaryGetValue(session.0.cast(), key.as_CFTypeRef());
            !value.is_null() && CFBooleanGetValue(value) != 0
        }
    }

    fn prevent_app_nap(&self) {
        static ACTIVITY: OnceLock<Activity> = OnceLock::new();
        ACTIVITY.get_or_init(|| {
            Activity(
                NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                    NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
                    &NSString::from_str("Waiting for macro shortcuts"),
                ),
            )
        });
    }
}
