//! Stand-in player until the backends are wired (task B4, SPEC §9): each
//! shortcut action is logged and shown with a sample bubble, so that the
//! shortcuts and the key repeat can be tried on their own. To be replaced by
//! the command queue.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};

use tauri::AppHandle;
use tracing::{debug, info};

use crate::osd::{self, OsdContent, OsdIcon, Shown};
use crate::shortcuts::{Action, ActionEvent, KeyState};

const SAMPLE_TITLES: [&str; 3] = [
    "The Star-Bound Bird – PROJECT ACES",
    "Clair de lune – Claude Debussy",
    "Un titre extrêmement long qui doit être tronqué proprement dans la bulle – Artiste",
];

/// The handler to give to the shortcut manager.
pub fn handler(app: AppHandle, volume_step: u8) -> impl Fn(ActionEvent) + Send + Sync + 'static {
    let player = FakePlayer {
        volume: AtomicU8::new(50),
        playing: AtomicBool::new(true),
        track: AtomicUsize::new(0),
        step: volume_step,
    };
    move |event| {
        match event.state {
            KeyState::Repeated => debug!("shortcut {} repeated", event.action),
            KeyState::Pressed | KeyState::Released => {
                info!("shortcut {} {:?} (placeholder player)", event.action, event.state)
            }
        }
        if event.state == KeyState::Released {
            return;
        }
        if let Some(content) = player.act(event) {
            if osd::show(&app, content) == Shown::Suppressed {
                debug!("OSD turned off, no bubble");
            }
        }
    }
}

struct FakePlayer {
    volume: AtomicU8,
    playing: AtomicBool,
    track: AtomicUsize,
    step: u8,
}

impl FakePlayer {
    fn act(&self, event: ActionEvent) -> Option<OsdContent> {
        let pressed = event.state == KeyState::Pressed;
        Some(match event.action {
            Action::VolumeUp => OsdContent::Volume(self.change_volume(i16::from(self.step))),
            Action::VolumeDown => OsdContent::Volume(self.change_volume(-i16::from(self.step))),
            Action::PlayPause if pressed => {
                let playing = !self.playing.fetch_xor(true, Ordering::SeqCst);
                let (icon, text) = if playing {
                    (OsdIcon::Play, "Lecture")
                } else {
                    (OsdIcon::Pause, "Pause")
                };
                OsdContent::Message { icon, text: text.into() }
            }
            Action::NextTrack if pressed => {
                let track = (self.track.load(Ordering::SeqCst) + 1) % SAMPLE_TITLES.len();
                self.track.store(track, Ordering::SeqCst);
                OsdContent::Message { icon: OsdIcon::Next, text: SAMPLE_TITLES[track].into() }
            }
            Action::PrevTrack if pressed => OsdContent::Message {
                icon: OsdIcon::Previous,
                text: "Début du morceau".into(),
            },
            _ => return None,
        })
    }

    fn change_volume(&self, delta: i16) -> u8 {
        let current = i16::from(self.volume.load(Ordering::SeqCst));
        let next = (current + delta).clamp(0, 100) as u8;
        self.volume.store(next, Ordering::SeqCst);
        next
    }
}
