use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN,
    VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, IsIconic, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE,
};

use crate::platform::{
    MonitorRect, ParsedKeyChord, PermissionsStatus, PlatformDriver, PlatformError, WindowActionKind,
};

pub struct WindowsDriver;

impl WindowsDriver {
    fn send_vk(vk: u16, scan: u16, flags: u32) {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
        }
    }

    fn hid_to_vk(hid: u16) -> Option<u16> {
        match hid {
            0x04..=0x1D => Some(0x41 + (hid - 0x04)), // A-Z
            0x1E..=0x26 => Some(0x31 + (hid - 0x1E)), // 1-9
            0x27 => Some(0x30),                       // 0
            0x28 => Some(0x0D),                       // Enter
            0x29 => Some(0x1B),                       // Escape
            0x2A => Some(0x08),                       // Backspace
            0x2B => Some(0x09),                       // Tab
            0x2C => Some(0x20),                       // Space
            0x2D => Some(0xBD),                       // -
            0x2E => Some(0xBB),                       // =
            0x2F => Some(0xDB),                       // [
            0x30 => Some(0xDD),                       // ]
            0x31 => Some(0xDC),                       // \
            0x33 => Some(0xBA),                       // ;
            0x34 => Some(0xDE),                       // '
            0x35 => Some(0xC0),                       // `
            0x36 => Some(0xBC),                       // ,
            0x37 => Some(0xBE),                       // .
            0x38 => Some(0xBF),                       // /
            0x39 => Some(0x14),                       // Caps Lock
            0x3A..=0x45 => Some(0x70 + (hid - 0x3A)), // F1-F12
            0x49 => Some(0x2D),                       // Insert
            0x4A => Some(0x24),                       // Home
            0x4B => Some(0x21),                       // PageUp
            0x4C => Some(0x2E),                       // Delete
            0x4D => Some(0x23),                       // End
            0x4E => Some(0x22),                       // PageDown
            0x4F => Some(0x27),                       // Right
            0x50 => Some(0x25),                       // Left
            0x51 => Some(0x28),                       // Down
            0x52 => Some(0x26),                       // Up
            _ => None,
        }
    }

    fn monitors() -> Vec<(HMONITOR, MonitorRect)> {
        unsafe extern "system" fn cb(
            monitor: HMONITOR,
            _hdc: HDC,
            _rect: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = &mut *(lparam as *mut Vec<(HMONITOR, MonitorRect)>);
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                let r = info.rcWork;
                list.push((
                    monitor,
                    MonitorRect {
                        x: r.left,
                        y: r.top,
                        w: r.right - r.left,
                        h: r.bottom - r.top,
                    },
                ));
            }
            1
        }
        let mut list: Vec<(HMONITOR, MonitorRect)> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(cb),
                (&mut list as *mut Vec<(HMONITOR, MonitorRect)>) as LPARAM,
            );
        }
        list.sort_by_key(|(_, r)| (r.x, r.y));
        list
    }
}

impl PlatformDriver for WindowsDriver {
    fn permissions_status(&self) -> PermissionsStatus {
        PermissionsStatus {
            host_os: "windows".into(),
            accessibility: true,
            input_monitoring: true,
            window_control_supported: true,
            guidance: "Windows SendInput, RegisterHotKey, and Win32 window controls are active for standard desktop applications. Administrator-elevated target windows follow Windows UIPI isolation.".into(),
        }
    }

    fn running_sync_clients(&self) -> Vec<String> {
        let mut active = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == -1isize as _ {
                return active;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut has_next = Process32FirstW(snap, &mut entry) != 0;
            while has_next {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                if name.contains("onedrive") && !active.iter().any(|s| s == "onedrive") {
                    active.push("onedrive".into());
                } else if name.contains("dropbox") && !active.iter().any(|s| s == "dropbox") {
                    active.push("dropbox".into());
                } else if name.contains("googledrive") && !active.iter().any(|s| s == "google_drive") {
                    active.push("google_drive".into());
                } else if name.contains("megasync") && !active.iter().any(|s| s == "mega") {
                    active.push("mega".into());
                }
                has_next = Process32NextW(snap, &mut entry) != 0;
            }
            CloseHandle(snap);
        }
        active
    }

    fn open_permission_settings(&self, _kind: &str) -> Result<(), PlatformError> {
        Ok(())
    }

    fn request_permission(&self, _kind: &str) -> Result<PermissionsStatus, PlatformError> {
        Ok(self.permissions_status())
    }

    fn inject_text(&self, text: &str) -> Result<(), PlatformError> {
        for ch in text.chars() {
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                let scan = unsafe { MapVirtualKeyW(u32::from(VK_RETURN), MAPVK_VK_TO_VSC) } as u16;
                Self::send_vk(VK_RETURN, scan, 0);
                Self::send_vk(VK_RETURN, scan, KEYEVENTF_KEYUP);
                continue;
            }
            let mut buf = [0u16; 2];
            for &unit in ch.encode_utf16(&mut buf) {
                Self::send_vk(0, unit, KEYEVENTF_UNICODE);
                Self::send_vk(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
            }
        }
        Ok(())
    }

    fn inject_key_chord(&self, chord: ParsedKeyChord) -> Result<(), PlatformError> {
        let vk = Self::hid_to_vk(chord.hid_usage).ok_or_else(|| {
            PlatformError::Unavailable(format!(
                "Key usage 0x{:02X} is not mapped for Windows",
                chord.hid_usage
            ))
        })?;
        let mut mod_vks = Vec::new();
        if (chord.modifiers & 1) != 0 {
            mod_vks.push(VK_CONTROL);
        }
        if (chord.modifiers & 2) != 0 {
            mod_vks.push(VK_SHIFT);
        }
        if (chord.modifiers & 4) != 0 {
            mod_vks.push(VK_MENU);
        }
        if (chord.modifiers & 8) != 0 {
            mod_vks.push(VK_LWIN);
        }

        for &mvk in &mod_vks {
            let scan = unsafe { MapVirtualKeyW(u32::from(mvk), MAPVK_VK_TO_VSC) } as u16;
            let ext = if mvk == VK_LWIN { KEYEVENTF_EXTENDEDKEY } else { 0 };
            Self::send_vk(mvk, scan, ext);
        }

        let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
        let ext = if matches!(chord.hid_usage, 0x49..=0x52) {
            KEYEVENTF_EXTENDEDKEY
        } else {
            0
        };
        Self::send_vk(vk, scan, ext);
        thread::sleep(Duration::from_millis(6));
        Self::send_vk(vk, scan, ext | KEYEVENTF_KEYUP);

        for &mvk in mod_vks.iter().rev() {
            let scan = unsafe { MapVirtualKeyW(u32::from(mvk), MAPVK_VK_TO_VSC) } as u16;
            let ext = if mvk == VK_LWIN { KEYEVENTF_EXTENDEDKEY } else { 0 };
            Self::send_vk(mvk, scan, ext | KEYEVENTF_KEYUP);
        }
        Ok(())
    }

    fn perform_window_action(&self, action: WindowActionKind) -> Result<(), PlatformError> {
        let fg: HWND = unsafe { GetForegroundWindow() };
        if fg.is_null() {
            return Err(PlatformError::Failed(
                "No foreground window is available to control.".into(),
            ));
        }

        match action {
            WindowActionKind::Maximize => {
                unsafe {
                    ShowWindow(fg, SW_MAXIMIZE);
                }
                Ok(())
            }
            WindowActionKind::Restore => {
                unsafe {
                    ShowWindow(fg, SW_RESTORE);
                }
                Ok(())
            }
            WindowActionKind::MoveNextMonitor => {
                let monitors = Self::monitors();
                if monitors.len() < 2 {
                    return Err(PlatformError::Unavailable(
                        "Only one active display was detected.".into(),
                    ));
                }
                let cur_mon = unsafe { MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) };
                let cur_idx = monitors
                    .iter()
                    .position(|(h, _)| *h == cur_mon)
                    .unwrap_or(0);
                let cur = monitors[cur_idx].1;
                let next = monitors[(cur_idx + 1) % monitors.len()].1;

                let was_zoomed = unsafe { IsZoomed(fg) != 0 };
                let was_iconic = unsafe { IsIconic(fg) != 0 };
                if was_zoomed || was_iconic {
                    unsafe {
                        ShowWindow(fg, SW_RESTORE);
                    }
                }

                let mut rect = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                if unsafe { GetWindowRect(fg, &mut rect) } == 0 {
                    return Err(PlatformError::Failed(
                        "Could not read the active window position.".into(),
                    ));
                }
                let ww = (rect.right - rect.left).min(next.w).max(320);
                let wh = (rect.bottom - rect.top).min(next.h).max(240);
                let rel_x = (rect.left - cur.x).max(0);
                let rel_y = (rect.top - cur.y).max(0);
                let target_x = (next.x + rel_x).clamp(next.x, next.x + next.w - ww);
                let target_y = (next.y + rel_y).clamp(next.y, next.y + next.h - wh);

                let ok = unsafe {
                    SetWindowPos(
                        fg,
                        std::ptr::null_mut(),
                        target_x,
                        target_y,
                        ww,
                        wh,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
                if ok == 0 {
                    return Err(PlatformError::Failed(
                        "Windows declined moving the active window (check UIPI elevation).".into(),
                    ));
                }
                if was_zoomed {
                    unsafe {
                        ShowWindow(fg, SW_MAXIMIZE);
                    }
                }
                Ok(())
            }
        }
    }
}
