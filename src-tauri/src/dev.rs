//! Developer tools (see CLAUDE.md):
//! - `scvc --osd-demo`: every kind of bubble in turn, every 1.5 s;
//! - `scvc --osd-ramp`: Volume + held from 0 % at the keyboard repeat rate,
//!   to film the bar;
//! - `scvc --dev-actions "vol+ vol+ vol- playpause playpause next prev"`:
//!   once the players are known (startup discovery done), sends these
//!   actions to the controller as if their shortcuts were pressed, to check
//!   the whole pipeline on the real players without the keyboard. The
//!   shortcuts keep working meanwhile.
//!
//! The OSD tools start 2 s after launch and show bubbles even if the OSD is
//! turned off in the config.

use std::thread;
use std::time::Duration;

use tauri::AppHandle;
use tracing::{info, warn};

use crate::osd::{self, OsdContent, OsdIcon};
use crate::player::Player;
use crate::shortcuts::{Action, RepeatTiming};

const DEMO_FLAG: &str = "--osd-demo";
const RAMP_FLAG: &str = "--osd-ramp";
const ACTIONS_FLAG: &str = "--dev-actions";
const START_AFTER: Duration = Duration::from_secs(2);
/// `--dev-actions` waits at most this long for the startup discovery.
const READY_TIMEOUT: Duration = Duration::from_secs(15);
/// Between the presses of `vol+*N`: the keyboard repeat interval (SPEC §4).
const HOLD_INTERVAL: Duration = Duration::from_millis(87);

/// Starts the tools asked for on the command line.
pub fn start_if_requested(app: &AppHandle, player: Option<&Player>) {
    let has = |flag: &str| std::env::args().any(|arg| arg == flag);
    if has(DEMO_FLAG) {
        spawn(app, demo);
    }
    if has(RAMP_FLAG) {
        spawn(app, ramp);
    }
    let script = std::env::args().skip_while(|arg| arg != ACTIONS_FLAG).nth(1);
    if let Some(script) = script {
        match (parse_actions(&script), player) {
            (Ok(steps), Some(player)) => {
                let player = player.clone();
                thread::spawn(move || play(&player, &steps));
            }
            (Ok(_), None) => warn!("{ACTIONS_FLAG}: no player controller"),
            (Err(e), _) => warn!("{ACTIONS_FLAG} \"{script}\": {e}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Press(Action),
    Wait(Duration),
}

/// Parses `--dev-actions`: words separated by spaces, among `vol+`, `vol-`,
/// `playpause`, `next`, `prev`, optionally followed by `*N` to press N times
/// at the keyboard repeat rate (a held key), and `wait:MS`. Each action is
/// followed by a pause long enough to see its effect (the new title after
/// Next or Previous).
fn parse_actions(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for word in text.split_whitespace() {
        if let Some(ms) = word.strip_prefix("wait:") {
            let ms = ms.parse().map_err(|_| format!("bad delay in \"{word}\""))?;
            steps.push(Step::Wait(Duration::from_millis(ms)));
            continue;
        }
        let (name, count) = match word.split_once('*') {
            Some((name, count)) => {
                let count: u32 = count.parse().map_err(|_| format!("bad count in \"{word}\""))?;
                (name, count.max(1))
            }
            None => (word, 1),
        };
        let action = match name {
            "vol+" => Action::VolumeUp,
            "vol-" => Action::VolumeDown,
            "playpause" => Action::PlayPause,
            "next" => Action::NextTrack,
            "prev" => Action::PrevTrack,
            _ => return Err(format!("unknown action \"{name}\"")),
        };
        for n in 1..=count {
            steps.push(Step::Press(action));
            steps.push(Step::Wait(if n < count { HOLD_INTERVAL } else { pause_after(action) }));
        }
    }
    Ok(steps)
}

/// Long enough to see the result: the new title comes within 2 s of Next or
/// Previous, and `next prev` must stay under 3 s of play, or Previous would
/// restart the new track instead of going back.
fn pause_after(action: Action) -> Duration {
    Duration::from_millis(match action {
        Action::VolumeUp | Action::VolumeDown => 400,
        Action::PlayPause => 1500,
        Action::NextTrack | Action::PrevTrack => 2500,
    })
}

fn play(player: &Player, steps: &[Step]) {
    if !player.wait_ready(READY_TIMEOUT) {
        warn!("dev actions: players still unknown after {READY_TIMEOUT:?}, starting anyway");
    }
    info!("dev actions: {} steps", steps.len());
    for step in steps {
        match *step {
            Step::Press(action) => {
                info!("dev actions: {action}");
                player.send(action);
            }
            Step::Wait(delay) => thread::sleep(delay),
        }
    }
    info!("dev actions: done");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Step {
        Step::Wait(Duration::from_millis(n))
    }

    #[test]
    fn parses_actions_with_their_pauses() {
        let steps = parse_actions(" vol+  playpause next prev vol- ").unwrap();
        assert_eq!(
            steps,
            [
                Step::Press(Action::VolumeUp),
                ms(400),
                Step::Press(Action::PlayPause),
                ms(1500),
                Step::Press(Action::NextTrack),
                ms(2500),
                Step::Press(Action::PrevTrack),
                ms(2500),
                Step::Press(Action::VolumeDown),
                ms(400),
            ]
        );
    }

    #[test]
    fn repeats_at_the_keyboard_rate_and_waits() {
        let steps = parse_actions("vol-*3 wait:250").unwrap();
        let hold = Step::Wait(HOLD_INTERVAL);
        let down = Step::Press(Action::VolumeDown);
        assert_eq!(steps, [down, hold, down, hold, down, ms(400), ms(250)]);
    }

    #[test]
    fn rejects_unknown_words() {
        assert!(parse_actions("vol+ mute").unwrap_err().contains("mute"));
        assert!(parse_actions("vol+*x").is_err());
        assert!(parse_actions("wait:soon").is_err());
        assert_eq!(parse_actions("").unwrap(), []);
    }
}
