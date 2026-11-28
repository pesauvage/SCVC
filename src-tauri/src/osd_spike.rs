//! Step 3 spike: hard-coded global shortcuts that drive the OSD with a fake
//! player, to check focus, full screen, multi-screen and key auto-repeat.
//! Every shortcut event is printed to stderr with a timestamp.
//! To be replaced by the real shortcut handling in task B4 (SPEC.md §9).

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

use crate::osd::{self, OsdContent, OsdIcon};

static VOLUME: AtomicU8 = AtomicU8::new(50);
static PLAYING: AtomicBool = AtomicBool::new(true);
static START: OnceLock<Instant> = OnceLock::new();

/// macOS hot keys fire once per press, without OS auto-repeat, so volume keys
/// repeat in software while held. `HOLD` is the generation of the current hold;
/// bumping it (on release, or when another key is pressed) stops the repeat.
static HOLD: AtomicU64 = AtomicU64::new(0);
static HELD_KEY: Mutex<Option<Code>> = Mutex::new(None);
/// Safety stop, in case a release event is ever lost.
const MAX_HOLD: Duration = Duration::from_secs(10);

fn mods() -> Modifiers {
    if cfg!(target_os = "macos") {
        Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER
    } else {
        Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT
    }
}

pub fn plugin() -> TauriPlugin<Wry> {
    let keys = [
        Code::ArrowUp,
        Code::ArrowDown,
        Code::Space,
        Code::ArrowRight,
        Code::ArrowLeft,
        Code::KeyW,
    ];
    tauri_plugin_global_shortcut::Builder::new()
        .with_shortcuts(keys.map(|code| Shortcut::new(Some(mods()), code)))
        .expect("invalid spike shortcuts")
        .with_handler(handle)
        .build()
}

fn log(what: std::fmt::Arguments) {
    let t = START.get_or_init(Instant::now).elapsed().as_millis();
    eprintln!("[{t:>7} ms] {what}");
}

fn handle(app: &AppHandle, shortcut: &Shortcut, event: tauri_plugin_global_shortcut::ShortcutEvent) {
    let key = shortcut.key;
    log(format_args!("{key:?} {:?}", event.state()));
    let mut held = HELD_KEY.lock().unwrap();
    if event.state() == ShortcutState::Released {
        if *held == Some(key) {
            *held = None;
            HOLD.fetch_add(1, Ordering::SeqCst);
        }
        return;
    }
    if is_repeatable(key) {
        if *held == Some(key) {
            return; // OS auto-repeat (if any): our own repeat is already running.
        }
        *held = Some(key);
        let generation = HOLD.fetch_add(1, Ordering::SeqCst) + 1;
        start_repeat(app.clone(), key, generation);
    }
    drop(held);
    if let Some(content) = action(key) {
        osd::show(app, content);
    }
}

fn is_repeatable(key: Code) -> bool {
    matches!(key, Code::ArrowUp | Code::ArrowDown)
}

fn start_repeat(app: AppHandle, key: Code, generation: u64) {
    let (delay, interval) = repeat_timing();
    std::thread::spawn(move || {
        let started = Instant::now();
        std::thread::sleep(delay);
        while HOLD.load(Ordering::SeqCst) == generation && started.elapsed() < MAX_HOLD {
            // Releasing a modifier before the key does not end the hot key.
            if !modifiers_held() {
                log(format_args!("{key:?} repeat stopped: modifier released"));
                let mut held = HELD_KEY.lock().unwrap();
                if HOLD.load(Ordering::SeqCst) == generation {
                    *held = None;
                    HOLD.fetch_add(1, Ordering::SeqCst);
                }
                break;
            }
            log(format_args!("{key:?} repeat"));
            if let Some(content) = action(key) {
                osd::show(&app, content);
            }
            std::thread::sleep(interval);
        }
    });
}

/// The user's keyboard repeat settings (System Settings → Keyboard).
#[cfg(target_os = "macos")]
fn repeat_timing() -> (Duration, Duration) {
    let delay = objc2_app_kit::NSEvent::keyRepeatDelay();
    let interval = objc2_app_kit::NSEvent::keyRepeatInterval().max(0.03);
    (Duration::from_secs_f64(delay), Duration::from_secs_f64(interval))
}

#[cfg(not(target_os = "macos"))]
fn repeat_timing() -> (Duration, Duration) {
    (Duration::from_millis(500), Duration::from_millis(33))
}

/// Whether every modifier of the shortcuts is still down.
#[cfg(target_os = "macos")]
fn modifiers_held() -> bool {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags};
    NSEvent::modifierFlags_class().contains(Flags::Control | Flags::Option | Flags::Command)
}

#[cfg(not(target_os = "macos"))]
fn modifiers_held() -> bool {
    true
}

fn action(key: Code) -> Option<OsdContent> {
    Some(match key {
        Code::ArrowUp => step(5),
        Code::ArrowDown => step(-5),
        Code::Space => {
            let playing = !PLAYING.fetch_xor(true, Ordering::SeqCst);
            let (icon, text) = if playing { (OsdIcon::Play, "Lecture") } else { (OsdIcon::Pause, "Pause") };
            OsdContent::Message { icon, text: text.into() }
        }
        Code::ArrowRight => OsdContent::Message {
            icon: OsdIcon::Next,
            text: "The Star-Bound Bird – PROJECT ACES".into(),
        },
        Code::ArrowLeft => OsdContent::Message {
            icon: OsdIcon::Previous,
            text: "Début du morceau".into(),
        },
        Code::KeyW => OsdContent::Message {
            icon: OsdIcon::Warning,
            text: "Un titre extrêmement long qui doit être tronqué proprement dans la bulle".into(),
        },
        _ => return None,
    })
}

/// `scvc --osd-ramp`: simulates holding volume up from 0 % (to film the bar).
fn start_ramp(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(2));
        VOLUME.store(0, Ordering::SeqCst);
        osd::show(&app, OsdContent::Volume(0));
        let (delay, interval) = repeat_timing();
        std::thread::sleep(delay);
        for _ in 0..20 {
            osd::show(&app, step(5));
            std::thread::sleep(interval);
        }
    });
}

/// `scvc --osd-demo`: shows each kind of bubble in turn, every 1.5 s.
pub fn start_demo_if_requested(app: &AppHandle) {
    if std::env::args().any(|a| a == "--osd-ramp") {
        start_ramp(app.clone());
    }
    if !std::env::args().any(|a| a == "--osd-demo") {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let contents = [
            OsdContent::Volume(45),
            OsdContent::Volume(0),
            OsdContent::Message { icon: OsdIcon::Pause, text: "Pause".into() },
            OsdContent::Message {
                icon: OsdIcon::Next,
                text: "The Star-Bound Bird – PROJECT ACES".into(),
            },
            OsdContent::Message {
                icon: OsdIcon::Warning,
                text: "Un titre extrêmement long qui doit être tronqué proprement dans la bulle"
                    .into(),
            },
        ];
        std::thread::sleep(Duration::from_secs(2));
        for content in contents {
            eprintln!("demo: {content:?}");
            osd::show(&app, content);
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
}

fn step(delta: i16) -> OsdContent {
    let current = VOLUME.load(Ordering::SeqCst) as i16;
    let next = (current + delta).clamp(0, 100) as u8;
    VOLUME.store(next, Ordering::SeqCst);
    OsdContent::Volume(next)
}
