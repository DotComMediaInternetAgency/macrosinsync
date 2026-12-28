//! Updates from the signed releases on GitHub.
//!
//! macOS replaces the app in place while it runs, so a restart is all that is
//! left. The Windows installer closes the app, so it only runs on "Restart".

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

const FIRST_CHECK: Duration = Duration::from_secs(20);
const INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const NO_BUILD_YET: &str =
    "The latest release is not ready for this computer yet. Check again later.";

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    Ready,
    Failed,
}

#[derive(Clone, Default, Serialize)]
pub struct UpdateStatus {
    pub current: String,
    pub stage: Stage,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub message: Option<String>,
}

struct Pending {
    update: Update,
    /// Downloaded and verified, but not yet installed.
    bytes: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<UpdateStatus>,
    pending: Mutex<Option<Pending>>,
}

impl Updates {
    pub fn status(&self, app: &AppHandle) -> UpdateStatus {
        let mut status = self.status.lock().map(|s| s.clone()).unwrap_or_default();
        status.current = app.package_info().version.to_string();
        status
    }

    fn stage(&self) -> Stage {
        self.status.lock().map(|s| s.stage).unwrap_or_default()
    }

    fn set(&self, stage: Stage, message: Option<String>) {
        if let Ok(mut status) = self.status.lock() {
            status.stage = stage;
            status.message = message;
        }
    }

    /// Claims the updater, unless a step is already running or an update waits.
    fn begin(&self) -> bool {
        let Ok(mut status) = self.status.lock() else {
            return false;
        };
        if matches!(
            status.stage,
            Stage::Checking | Stage::Downloading | Stage::Ready
        ) {
            return false;
        }
        status.stage = Stage::Checking;
        status.message = None;
        true
    }
}

/// A build without the public key cannot verify a download.
fn is_set_up(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str())
        .is_some_and(|key| !key.is_empty())
}

/// Waits until no macro is typing, so that a restart cannot cut one short.
async fn wait_until_idle() {
    while crate::macro_running() {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Looks for a newer release. `manual` also reports that there is none, or why
/// the check failed; background checks stay quiet.
pub async fn check(app: AppHandle, manual: bool) {
    let updates = app.state::<Updates>();
    if !is_set_up(&app) {
        if manual {
            updates.set(
                Stage::Failed,
                Some("Updates are not set up in this build.".into()),
            );
        }
        return;
    }
    if !updates.begin() {
        return;
    }
    let found = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    match found {
        Ok(Some(update)) => {
            if let Ok(mut status) = updates.status.lock() {
                status.version = Some(update.version.clone());
                status.notes = update.body.clone();
                status.stage = Stage::Available;
            }
            if let Ok(mut pending) = updates.pending.lock() {
                *pending = Some(Pending {
                    update,
                    bytes: None,
                });
            }
            if crate::installs_updates(&app) {
                download(app.clone()).await;
            } else {
                prompt(&app).await;
            }
        }
        Ok(None) => updates.set(if manual { Stage::UpToDate } else { Stage::Idle }, None),
        // A release is published one platform at a time, so this computer's
        // build can be a while behind. That is not a failure.
        Err(Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => {
            if manual {
                updates.set(Stage::UpToDate, Some(NO_BUILD_YET.into()));
            } else {
                updates.set(Stage::Idle, None);
            }
        }
        Err(error) => {
            eprintln!("MacrosInSync: update check failed: {error}");
            if manual {
                updates.set(Stage::Failed, Some(format!("Could not check: {error}")));
            } else {
                updates.set(Stage::Idle, None);
            }
        }
    }
}

async fn download(app: AppHandle) {
    let updates = app.state::<Updates>();
    let Some(update) = updates
        .pending
        .lock()
        .ok()
        .and_then(|p| p.as_ref().map(|p| p.update.clone()))
    else {
        return;
    };
    updates.set(Stage::Downloading, None);
    let bytes = match update.download(|_, _| {}, || {}).await {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("MacrosInSync: update download failed: {error}");
            updates.set(Stage::Failed, Some(format!("Could not download: {error}")));
            return;
        }
    };
    let keep = if cfg!(target_os = "macos") {
        wait_until_idle().await;
        if let Err(error) = update.install(&bytes) {
            eprintln!("MacrosInSync: update install failed: {error}");
            updates.set(Stage::Failed, Some(format!("Could not install: {error}")));
            return;
        }
        None
    } else {
        Some(bytes)
    };
    if let Ok(mut pending) = updates.pending.lock() {
        if let Some(pending) = pending.as_mut() {
            pending.bytes = keep;
        }
    }
    updates.set(Stage::Ready, None);
    prompt(&app).await;
}

/// Shows the window once, but never while a macro is typing.
async fn prompt(app: &AppHandle) {
    wait_until_idle().await;
    crate::restore_window_logged(app, "main", "update");
}

/// "Update" on an available release, or "Restart now" on a prepared one.
pub async fn apply(app: AppHandle) {
    let updates = app.state::<Updates>();
    match updates.stage() {
        Stage::Available | Stage::Failed => download(app.clone()).await,
        Stage::Ready => {
            wait_until_idle().await;
            let waiting = updates.pending.lock().ok().and_then(|p| {
                p.as_ref()
                    .and_then(|p| p.bytes.clone().map(|b| (p.update.clone(), b)))
            });
            // On Windows the installer closes and reopens the app itself.
            if let Some((update, bytes)) = waiting {
                if let Err(error) = update.install(bytes) {
                    updates.set(Stage::Ready, Some(format!("Could not install: {error}")));
                    return;
                }
            }
            app.restart();
        }
        _ => {}
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if crate::checks_updates(&app) {
                check(app.clone(), false).await;
            }
            tokio::time::sleep(INTERVAL).await;
        }
    });
}
