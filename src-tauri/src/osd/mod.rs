//! Native on-screen display (OSD, SPEC §5): a small bubble at the bottom
//! centre of the screen that holds the mouse. It never takes focus and lets
//! clicks through. It stays [`VISIBLE_FOR`] after the last update, then
//! fades out; fades are skipped when the user asked to reduce motion.
//!
//! Each platform module exposes `show(&OsdContent)` and `hide(generation)`,
//! which run on the main thread; [`show`] takes care of that.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use tracing::warn;

use crate::config::ConfigStore;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

/// Windows OSD (layered window) comes with milestone C (SPEC §9); until
/// then bubbles are skipped so that the Windows build keeps compiling.
#[cfg(not(target_os = "macos"))]
mod platform {
    pub fn show(_content: &super::OsdContent) {}
    pub fn hide(_generation: u64) {}
}

/// How long the bubble stays fully visible after the last update.
pub const VISIBLE_FOR: Duration = Duration::from_millis(1200);
/// Fade durations (skipped when reducing motion).
const FADE_IN_SECS: f64 = 0.12;
const FADE_OUT_SECS: f64 = 0.25;
/// Titles are cut to this many characters, ellipsis included (SPEC §5).
pub const MAX_TITLE_CHARS: usize = 40;
/// Errors wrap on a few lines instead: some carry instructions (SPEC §4).
pub const MAX_ERROR_CHARS: usize = 120;

/// Glyph drawn before a message (vector symbols, never emoji).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdIcon {
    Play,
    Pause,
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OsdContent {
    /// Volume bar with its percentage (0–100).
    Volume(u8),
    /// An icon and one line of text, such as a title (cut to
    /// [`MAX_TITLE_CHARS`]).
    Message { icon: OsdIcon, text: String },
    /// A warning icon and a message on up to three lines.
    Error(String),
}

impl OsdContent {
    /// Clamps the volume and cuts long texts.
    fn fitted(self) -> Self {
        match self {
            OsdContent::Volume(percent) => OsdContent::Volume(percent.min(100)),
            OsdContent::Message { icon, text } => OsdContent::Message {
                icon,
                text: truncate(&text, MAX_TITLE_CHARS),
            },
            OsdContent::Error(text) => OsdContent::Error(truncate(&text, MAX_ERROR_CHARS)),
        }
    }
}

/// Whether [`show`] put the bubble on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum Shown {
    Displayed,
    /// The OSD is turned off in the config: errors must be shown elsewhere
    /// (tray badge and menu, SPEC §5 *Quand l'OSD est désactivé*).
    Suppressed,
}

/// Shows (or updates) the bubble, unless the OSD is turned off in the config.
/// Callable from any thread.
pub fn show(app: &AppHandle, content: OsdContent) -> Shown {
    let enabled = app
        .try_state::<ConfigStore>()
        .is_none_or(|store| store.get().osd_enabled);
    if !enabled {
        return Shown::Suppressed;
    }
    show_always(app, content);
    Shown::Displayed
}

/// Shows the bubble whatever the config says (the `--osd-*` dev tools).
pub fn show_always(app: &AppHandle, content: OsdContent) {
    let content = content.fitted();
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if let Err(e) = app.run_on_main_thread(move || platform::show(&content)) {
        warn!("cannot show the OSD: {e}");
    }
    hide_timer(app).schedule(generation, Instant::now() + VISIBLE_FOR);
}

/// Bumped on every show: a hide only applies to the latest show, and a
/// fade-out interrupted by a show does not end by hiding the bubble.
static GENERATION: AtomicU64 = AtomicU64::new(0);

fn is_current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
}

/// One thread for the whole app hides the bubble when it is due; each show
/// pushes the deadline back.
struct HideTimer {
    due: Mutex<Option<(u64, Instant)>>,
    wake: Condvar,
}

static HIDE_TIMER: OnceLock<Arc<HideTimer>> = OnceLock::new();

fn hide_timer(app: &AppHandle) -> &'static HideTimer {
    HIDE_TIMER.get_or_init(|| {
        let timer = Arc::new(HideTimer {
            due: Mutex::new(None),
            wake: Condvar::new(),
        });
        let thread_timer = Arc::clone(&timer);
        let app = app.clone();
        let spawned = std::thread::Builder::new()
            .name("osd-hide".into())
            .spawn(move || thread_timer.run(&app));
        if let Err(e) = spawned {
            warn!("cannot start the OSD timer, bubbles will stay on screen: {e}");
        }
        timer
    })
}

impl HideTimer {
    fn schedule(&self, generation: u64, at: Instant) {
        *self.lock() = Some((generation, at));
        self.wake.notify_one();
    }

    fn run(&self, app: &AppHandle) {
        let mut due = self.lock();
        loop {
            let Some((generation, at)) = *due else {
                due = self.wake.wait(due).unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            let now = Instant::now();
            if now < at {
                due = self
                    .wake
                    .wait_timeout(due, at - now)
                    .map(|(guard, _)| guard)
                    .unwrap_or_else(|poisoned| poisoned.into_inner().0);
                continue;
            }
            *due = None;
            drop(due);
            // Checked again on the main thread, where shows are applied.
            let hide = move || {
                if is_current(generation) {
                    platform::hide(generation);
                }
            };
            if let Err(e) = app.run_on_main_thread(hide) {
                warn!("cannot hide the OSD: {e}");
            }
            due = self.lock();
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<(u64, Instant)>> {
        self.due.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Cuts `text` to at most `max` characters, ending with « … » when cut.
/// Works on characters, never inside one, and drops the spaces and joiners
/// left before the ellipsis.
pub(crate) fn truncate(text: &str, max: usize) -> String {
    let text = text.trim();
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    // A zero-width joiner or a variation selector would glue the ellipsis to
    // half an emoji.
    let mut cut = kept
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '\u{200D}' | '\u{FE0E}' | '\u{FE0F}'))
        .to_owned();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_short_text() {
        assert_eq!(truncate("Gaffed Card", 40), "Gaffed Card");
        assert_eq!(truncate("", 40), "");
        let exactly_40 = "a".repeat(40);
        assert_eq!(truncate(&exactly_40, 40), exactly_40);
    }

    #[test]
    fn cuts_long_text_with_an_ellipsis() {
        assert_eq!(truncate("abcdef", 4), "abc…");
        let title = "Un titre extrêmement long qui doit être tronqué proprement dans la bulle";
        let cut = truncate(title, MAX_TITLE_CHARS);
        assert_eq!(cut, "Un titre extrêmement long qui doit être…");
        assert_eq!(cut.chars().count(), MAX_TITLE_CHARS);
    }

    #[test]
    fn counts_characters_not_bytes() {
        // Multi-byte characters: no panic, no broken character.
        assert_eq!(truncate("ééééé", 4), "ééé…");
        assert_eq!(truncate("日本語のタイトル", 5), "日本語の…");
        assert_eq!(truncate("🎵🎵🎵🎵🎵", 3), "🎵🎵…");
    }

    #[test]
    fn no_space_or_joiner_before_the_ellipsis() {
        assert_eq!(truncate("abc   defgh", 6), "abc…");
        // Family emoji: man, ZWJ, woman, ZWJ, girl.
        assert_eq!(truncate("ab👨\u{200D}👩\u{200D}👧", 5), "ab👨…");
        assert_eq!(truncate("ab❤\u{FE0F}cdef", 5), "ab❤…");
    }

    #[test]
    fn trims_surrounding_spaces() {
        assert_eq!(truncate("  Pause \n", 40), "Pause");
    }

    #[test]
    fn content_is_fitted_before_display() {
        assert_eq!(OsdContent::Volume(130).fitted(), OsdContent::Volume(100));
        let long = "x".repeat(200);
        let OsdContent::Message { text, .. } =
            OsdContent::Message { icon: OsdIcon::Next, text: long.clone() }.fitted()
        else {
            unreachable!()
        };
        assert_eq!(text.chars().count(), MAX_TITLE_CHARS);
        let OsdContent::Error(text) = OsdContent::Error(long).fitted() else { unreachable!() };
        assert_eq!(text.chars().count(), MAX_ERROR_CHARS);
    }
}
