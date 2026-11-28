//! Developer tools for checking the OSD on screen (see CLAUDE.md):
//! - `scvc --osd-demo`: every kind of bubble in turn, every 1.5 s;
//! - `scvc --osd-ramp`: Volume + held from 0 % at the keyboard repeat rate,
//!   to film the bar.
//!
//! Both start 2 s after launch and show bubbles even if the OSD is turned off
//! in the config.

use std::thread;
use std::time::Duration;

use tauri::AppHandle;
use tracing::info;

use crate::osd::{self, OsdContent, OsdIcon};
use crate::shortcuts::RepeatTiming;

const DEMO_FLAG: &str = "--osd-demo";
const RAMP_FLAG: &str = "--osd-ramp";
const START_AFTER: Duration = Duration::from_secs(2);

/// Starts the tools asked for on the command line.
pub fn start_if_requested(app: &AppHandle) {
    let has = |flag: &str| std::env::args().any(|arg| arg == flag);
    if has(DEMO_FLAG) {
        spawn(app, demo);
    }
    if has(RAMP_FLAG) {
        spawn(app, ramp);
    }
}

fn spawn(app: &AppHandle, tool: fn(&AppHandle)) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(START_AFTER);
        tool(&app);
    });
}

fn demo(app: &AppHandle) {
    let contents = [
        OsdContent::Volume(45),
        OsdContent::Volume(0),
        OsdContent::Message { icon: OsdIcon::Pause, text: "Pause".into() },
        OsdContent::Message { icon: OsdIcon::Play, text: "Lecture".into() },
        OsdContent::Message {
            icon: OsdIcon::Next,
            text: "The Star-Bound Bird – PROJECT ACES".into(),
        },
        OsdContent::Message {
            icon: OsdIcon::Previous,
            text: "Un titre extrêmement long qui doit être tronqué proprement dans la bulle".into(),
        },
        OsdContent::Error("Spotify ne répond pas".into()),
        OsdContent::Error(
            "Autorisez SCVC à contrôler Spotify : Réglages Système → Confidentialité et \
             sécurité → Automatisation"
                .into(),
        ),
    ];
    for content in contents {
        info!("osd demo: {content:?}");
        osd::show_always(app, content);
        thread::sleep(Duration::from_millis(1500));
    }
}

fn ramp(app: &AppHandle) {
    let timing = RepeatTiming::current();
    info!("osd ramp: delay {:?}, interval {:?}", timing.delay, timing.interval);
    osd::show_always(app, OsdContent::Volume(0));
    thread::sleep(timing.delay);
    for step in 1..=20 {
        osd::show_always(app, OsdContent::Volume(step * 5));
        thread::sleep(timing.interval);
    }
}
