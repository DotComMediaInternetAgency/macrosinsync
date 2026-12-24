//! Native notifications. Bodies name the macro and the problem, never the text
//! a macro types.

use tauri::AppHandle;

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::atomic::{AtomicU8, Ordering};

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent,
        UNNotificationRequest, UNNotificationSettings, UNUserNotificationCenter,
    };
    use std::ptr::NonNull;
    use tauri::AppHandle;

    const UNKNOWN: u8 = 0;
    const NOT_DETERMINED: u8 = 1;
    const DENIED: u8 = 2;
    const GRANTED: u8 = 3;
    static STATUS: AtomicU8 = AtomicU8::new(UNKNOWN);

    /// The notification center raises an exception outside an app bundle.
    fn bundled() -> bool {
        NSBundle::mainBundle().bundleIdentifier().is_some()
    }

    /// The last answer from the system; asking again refreshes it for next time.
    pub fn permission(_app: &AppHandle) -> &'static str {
        if !bundled() {
            return "unavailable";
        }
        let handler = RcBlock::new(|settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the system passes a valid object for the call.
            let status = unsafe { settings.as_ref() }.authorizationStatus();
            let value = if status == UNAuthorizationStatus::NotDetermined {
                NOT_DETERMINED
            } else if status == UNAuthorizationStatus::Denied {
                DENIED
            } else {
                GRANTED
            };
            STATUS.store(value, Ordering::Relaxed);
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&handler);
        match STATUS.load(Ordering::Relaxed) {
            NOT_DETERMINED => "not_determined",
            DENIED => "denied",
            GRANTED => "granted",
            _ => "unknown",
        }
    }

    /// Asks for permission (the system prompts only once), then runs `then`.
    fn authorized(then: impl Fn() + 'static) {
        if !bundled() {
            return;
        }
        let handler = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            STATUS.store(
                if granted.as_bool() { GRANTED } else { DENIED },
                Ordering::Relaxed,
            );
            if granted.as_bool() {
                then();
            }
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &handler,
            );
    }

    pub fn request(_app: &AppHandle) {
        authorized(|| {});
    }

    pub fn send(_app: &AppHandle, title: &str, body: &str) {
        let (title, body) = (title.to_string(), body.to_string());
        authorized(move || {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&body));
            let id = NSString::from_str(&format!("misy-{}", crate::model::now_millis()));
            let request =
                UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
            UNUserNotificationCenter::currentNotificationCenter()
                .addNotificationRequest_withCompletionHandler(&request, None);
        });
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use tauri::AppHandle;
    use tauri_plugin_notification::NotificationExt;

    /// Windows has no permission prompt; the user controls this in Settings.
    pub fn permission(_app: &AppHandle) -> &'static str {
        "system"
    }

    pub fn request(_app: &AppHandle) {}

    pub fn send(app: &AppHandle, title: &str, body: &str) {
        if let Err(error) = app.notification().builder().title(title).body(body).show() {
            eprintln!("Macros in Sync: notification failed: {error}");
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use tauri::AppHandle;

    pub fn permission(_app: &AppHandle) -> &'static str {
        "unavailable"
    }
    pub fn request(_app: &AppHandle) {}
    pub fn send(_app: &AppHandle, _title: &str, _body: &str) {}
}

pub fn permission(app: &AppHandle) -> &'static str {
    imp::permission(app)
}

pub fn request(app: &AppHandle) {
    imp::request(app);
}

pub fn send(app: &AppHandle, title: &str, body: &str) {
    imp::send(app, title, body);
}
