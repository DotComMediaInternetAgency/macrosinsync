//! The menu bar or notification area icon: the chosen style rests, and animates
//! while a macro runs.

use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

use tauri::{image::Image, include_image, AppHandle};

use crate::tray_frames::{FRAMES, FRAME_COUNT};

/// The ordinary icon, which never moves. It is the default.
pub const STILL: &str = "still";

const FRAME: Duration = Duration::from_millis(100);
/// Many macros finish at once, so the animation plays at least this long.
const MINIMUM: Duration = Duration::from_millis(1500);

#[cfg(target_os = "macos")]
const STILL_ICON: Image<'static> =
    include_image!("../brand/concepts/keycap-monogram/menubar-template-32.png");
#[cfg(not(target_os = "macos"))]
const STILL_ICON: Image<'static> =
    include_image!("../brand/concepts/keycap-monogram/tray-windows-32.png");

enum Message {
    Select(String),
    Begin,
    End,
}

static SENDER: OnceLock<Sender<Message>> = OnceLock::new();

/// The saved choice if it is one this version has, otherwise the still icon.
pub fn known_style(style: &str) -> &str {
    if FRAMES.iter().any(|(id, _, _)| *id == style) {
        style
    } else {
        STILL
    }
}

pub fn is_style(style: &str) -> bool {
    known_style(style) == style
}

type Animation = (
    &'static Image<'static>,
    &'static [Image<'static>; FRAME_COUNT],
);

/// The resting picture and moving frames of a style; the still icon has neither.
fn animation(style: &str) -> Option<Animation> {
    FRAMES
        .iter()
        .find(|(id, _, _)| *id == style)
        .map(|(_, rest, frames)| (rest, frames))
}

/// The picture a style shows while no macro runs.
pub fn resting(style: &str) -> Image<'static> {
    animation(style).map_or(STILL_ICON, |(rest, _)| rest.clone())
}

fn show(app: &AppHandle, image: Image<'static>) {
    let Some(tray) = app.tray_by_id(crate::TRAY_ID) else {
        return;
    };
    #[cfg(target_os = "macos")]
    let result = tray.set_icon_templated(Some(image));
    #[cfg(not(target_os = "macos"))]
    let result = tray.set_icon(Some(image));
    if let Err(error) = result {
        eprintln!("MacrosInSync: could not change the tray icon: {error}");
    }
}

fn keeps_playing(running: bool, elapsed: Duration) -> bool {
    running || elapsed < MINIMUM
}

fn animate(app: AppHandle, messages: Receiver<Message>, mut style: String) {
    show(&app, resting(&style));
    // Set while the animation plays.
    let mut started: Option<Instant> = None;
    let mut running = false;
    let mut frame = 0;
    loop {
        let message = if started.is_some() {
            messages.recv_timeout(FRAME)
        } else {
            messages.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match message {
            Ok(Message::Begin) => {
                running = true;
                if animation(&style).is_some() {
                    started = Some(Instant::now());
                }
            }
            Ok(Message::End) => running = false,
            Ok(Message::Select(next)) => {
                style = next;
                frame = 0;
                show(&app, resting(&style));
                // Play once, so picking a style shows how it moves.
                started = animation(&style).map(|_| Instant::now());
            }
            Err(RecvTimeoutError::Timeout) => {
                let (Some(since), Some((_, frames))) = (started, animation(&style)) else {
                    continue;
                };
                if keeps_playing(running, since.elapsed()) {
                    frame = (frame + 1) % FRAME_COUNT;
                    show(&app, frames[frame].clone());
                } else {
                    frame = 0;
                    started = None;
                    show(&app, resting(&style));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Shows the chosen icon and waits for macros to run. Call once the tray exists.
pub fn start(app: AppHandle, style: &str) {
    let (sender, receiver) = mpsc::channel();
    if SENDER.set(sender).is_ok() {
        let style = known_style(style).to_string();
        thread::spawn(move || animate(app, receiver, style));
    }
}

fn send(message: Message) {
    if let Some(sender) = SENDER.get() {
        let _ = sender.send(message);
    }
}

pub fn select(style: &str) {
    send(Message::Select(style.to_string()));
}

/// Held while a macro runs; dropping it lets the animation finish.
pub struct Running;

pub fn running() -> Running {
    send(Message::Begin);
    Running
}

impl Drop for Running {
    fn drop(&mut self) {
        send(Message::End);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_styles_fall_back_to_the_still_icon() {
        assert_eq!(known_style("runner"), "runner");
        assert_eq!(known_style("removed-style"), STILL);
        assert!(is_style(STILL));
        assert!(!is_style("removed-style"));
    }

    #[test]
    fn short_macros_still_play_for_the_minimum_time() {
        assert!(keeps_playing(false, Duration::from_millis(100)));
        assert!(keeps_playing(true, MINIMUM * 2));
        assert!(!keeps_playing(false, MINIMUM));
    }
}
