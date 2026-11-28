//! Native on-screen display (OSD): a small bubble that never takes focus,
//! ignores the mouse and hides itself after a short delay.
//!
//! Each platform module exposes `show(&OsdContent)` and `hide()`, which must
//! run on the main thread; [`show`] takes care of that.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::AppHandle;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

/// Windows OSD (layered window) comes with milestone C (SPEC.md §9); until
/// then bubbles are skipped so that the Windows build keeps compiling.
#[cfg(not(target_os = "macos"))]
mod platform {
    pub fn show(_content: &super::OsdContent) {}
    pub fn hide() {}
}

/// How long the bubble stays visible after the last update.
const VISIBLE_FOR: Duration = Duration::from_millis(1200);

/// Glyph drawn next to the text (vector symbols, never emoji).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdIcon {
    Play,
    Pause,
    Next,
    Previous,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OsdContent {
    /// Volume bar with its percentage (0–100).
    Volume(u8),
    /// An icon followed by one line of text (truncated if too long).
    Message { icon: OsdIcon, text: String },
}

/// Bumped on every show; a pending hide only applies to the latest show.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Shows (or updates) the bubble and schedules it to hide after [`VISIBLE_FOR`].
pub fn show(app: &AppHandle, content: OsdContent) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.run_on_main_thread(move || platform::show(&content));

    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(VISIBLE_FOR);
        if GENERATION.load(Ordering::SeqCst) == generation {
            let _ = app.run_on_main_thread(platform::hide);
        }
    });
}

/// Truncates `text` to `max` characters, adding an ellipsis when cut.
pub(crate) fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::truncate;

    #[test]
    fn keeps_short_text() {
        assert_eq!(truncate("Gaffed Card", 40), "Gaffed Card");
    }

    #[test]
    fn cuts_long_text_with_ellipsis() {
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("abcdef", 4).chars().count(), 4);
    }
}
