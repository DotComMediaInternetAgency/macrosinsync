//! The statistics panel that opens from the menu bar or notification area icon.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition, Rect, WebviewWindow};

pub const PANEL_WINDOW: &str = "tray-panel";
const GAP: i32 = 6;
/// A click on the icon first takes the focus away, which hides the panel; the
/// same click must not open it again.
const REOPEN_GUARD: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct PanelState {
    hidden_at: Mutex<Option<Instant>>,
    /// The app that was in use when the panel opened.
    target: Mutex<Option<u64>>,
}

impl PanelState {
    pub fn target(&self) -> Option<u64> {
        self.target.lock().ok().and_then(|target| *target)
    }

    pub fn set_target(&self, value: Option<u64>) {
        if let Ok(mut target) = self.target.lock() {
            *target = value;
        }
    }
}

pub fn hide(app: &AppHandle) {
    let Some(window) = app.get_webview_window(PANEL_WINDOW) else {
        return;
    };
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    if let Err(error) = window.hide() {
        eprintln!("MacrosInSync: could not hide the panel: {error}");
    }
    if let Ok(mut hidden) = app.state::<PanelState>().hidden_at.lock() {
        *hidden = Some(Instant::now());
    }
}

/// Opens the panel beside the icon that was clicked, or closes it.
pub fn toggle(app: &AppHandle, icon: Rect, target: Option<u64>) {
    let Some(window) = app.get_webview_window(PANEL_WINDOW) else {
        return;
    };
    let state = app.state::<PanelState>();
    let just_hidden = state
        .hidden_at
        .lock()
        .ok()
        .and_then(|hidden| *hidden)
        .is_some_and(|at| at.elapsed() < REOPEN_GUARD);
    if window.is_visible().unwrap_or(false) {
        hide(app);
        return;
    }
    if just_hidden {
        return;
    }
    state.set_target(target);
    if let Err(error) = show(app, &window, icon) {
        eprintln!("MacrosInSync: could not open the panel: {error}");
    }
}

fn show(app: &AppHandle, window: &WebviewWindow, icon: Rect) -> tauri::Result<()> {
    let scale = window.scale_factor()?;
    let at = icon.position.to_physical::<i32>(scale);
    let icon_size = icon.size.to_physical::<i32>(scale);
    let size = window.outer_size()?;
    let (width, height) = (size.width as i32, size.height as i32);
    let center = at.x + icon_size.width / 2;
    let mut x = center - width / 2;
    let mut y = at.y + icon_size.height + GAP;

    if let Some(monitor) = app.monitor_from_point(f64::from(center), f64::from(at.y))? {
        let origin = monitor.position();
        let bounds = monitor.size();
        // The notification area is usually at the bottom of the screen.
        if at.y > origin.y + bounds.height as i32 / 2 {
            y = at.y - height - GAP;
        }
        let right = origin.x + bounds.width as i32 - width - GAP;
        x = x.clamp(origin.x + GAP, right.max(origin.x + GAP));
    }

    window.set_position(PhysicalPosition::new(x, y))?;
    #[cfg(target_os = "macos")]
    app.show()?;
    window.show()?;
    window.set_focus()
}

/// Rounds the borderless window and lets it appear over full-screen apps.
#[cfg(target_os = "macos")]
pub fn prepare(window: &WebviewWindow) {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    let Ok(pointer) = window.ns_window() else {
        return;
    };
    // SAFETY: called on the main thread during setup with a live NSWindow.
    unsafe {
        let Some(native) = pointer.cast::<AnyObject>().as_ref() else {
            return;
        };
        let clear: *const AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![native, setOpaque: false];
        let _: () = msg_send![native, setBackgroundColor: clear];
        let content: *const AnyObject = msg_send![native, contentView];
        if let Some(content) = content.as_ref() {
            let _: () = msg_send![content, setWantsLayer: true];
            let layer: *const AnyObject = msg_send![content, layer];
            if let Some(layer) = layer.as_ref() {
                let _: () = msg_send![layer, setCornerRadius: 14.0f64];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
        // Can join all Spaces, and may sit beside a full-screen window.
        let behavior: usize = (1 << 0) | (1 << 8);
        let _: () = msg_send![native, setCollectionBehavior: behavior];
        // Above ordinary windows, like a menu.
        let _: () = msg_send![native, setLevel: 101isize];
    }
}
