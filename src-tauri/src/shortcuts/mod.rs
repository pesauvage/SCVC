//! Global shortcuts (SPEC §2, §7 *Raccourcis*).
//!
//! The shortcuts are read from `[shortcuts]` in the config, checked, and
//! registered with the OS through `tauri-plugin-global-shortcut`
//! (`RegisterEventHotKey` on macOS, `RegisterHotKey` on Windows): there is no
//! keyboard hook. Each key event reaches a single handler as an
//! [`ActionEvent`]; Volume ± also repeat in software while held ([`repeat`]).
//!
//! Problems never stop the app: an empty, invalid, duplicated or refused
//! shortcut is logged and kept as a [`Status`] for the tray and the Settings.

mod repeat;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};
use tracing::{info, warn};

use crate::config::{self, Platform};
use repeat::Dispatcher;
pub use repeat::RepeatTiming;

/// What a shortcut does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    VolumeUp,
    VolumeDown,
    PlayPause,
    NextTrack,
    PrevTrack,
}

impl Action {
    /// Every action, in the order of the config file. When two actions share
    /// a shortcut, the first one in this order keeps it.
    pub const ALL: [Action; 5] = [
        Action::VolumeUp,
        Action::VolumeDown,
        Action::PlayPause,
        Action::NextTrack,
        Action::PrevTrack,
    ];

    /// The action's key in the `[shortcuts]` table.
    pub fn config_key(self) -> &'static str {
        match self {
            Action::VolumeUp => "volume_up",
            Action::VolumeDown => "volume_down",
            Action::PlayPause => "play_pause",
            Action::NextTrack => "next_track",
            Action::PrevTrack => "prev_track",
        }
    }

    /// Only Volume ± repeat while held (SPEC §4 *Volume ±*).
    pub fn repeats(self) -> bool {
        matches!(self, Action::VolumeUp | Action::VolumeDown)
    }

    fn shortcut_text(self, shortcuts: &config::Shortcuts) -> &str {
        match self {
            Action::VolumeUp => &shortcuts.volume_up,
            Action::VolumeDown => &shortcuts.volume_down,
            Action::PlayPause => &shortcuts.play_pause,
            Action::NextTrack => &shortcuts.next_track,
            Action::PrevTrack => &shortcuts.prev_track,
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.config_key())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyState {
    /// The shortcut went down.
    Pressed,
    /// Software repeat while the shortcut is held (Volume ± only).
    Repeated,
    /// The shortcut went up.
    Released,
}

/// What the handler receives. Act on `Pressed` and `Repeated`; `Released`
/// is informational.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionEvent {
    pub action: Action,
    pub state: KeyState,
}

/// Why a shortcut text cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    /// A `+` with nothing on one side, as in `"Ctrl++Up"`.
    EmptyPart,
    /// Only modifiers, as in `"Ctrl+Alt"`.
    MissingKey,
    /// A part before the key that is not a modifier, as in `"Up+Ctrl"`.
    NotAModifier(String),
    /// A key name that is not recognised.
    UnknownKey(String),
    /// Hardware media keys would need a keyboard hook on macOS (out of v1).
    MediaKey(String),
    /// macOS 15+ refuses shortcuts without Cmd or Ctrl (SPEC §7).
    NeedsCmdOrCtrl,
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShortcutError::EmptyPart => f.write_str("empty part around a '+'"),
            ShortcutError::MissingKey => f.write_str("no key after the modifiers"),
            ShortcutError::NotAModifier(part) => {
                write!(f, "\"{part}\" is not a modifier (the key must come last)")
            }
            ShortcutError::UnknownKey(key) => write!(f, "unknown key \"{key}\""),
            ShortcutError::MediaKey(key) => write!(f, "media key \"{key}\" is not supported"),
            ShortcutError::NeedsCmdOrCtrl => f.write_str("macOS needs Cmd or Ctrl in the shortcut"),
        }
    }
}

impl std::error::Error for ShortcutError {}

/// Parses a shortcut from the config, such as `"Ctrl+Alt+Cmd+Up"`: modifiers
/// first, then one key, joined by `+`, case-insensitive. An empty text means
/// no shortcut (`Ok(None)`).
///
/// - Modifiers: `Ctrl`/`Control`, `Alt`/`Option`, `Cmd`/`Command`/`Super`/`Win`,
///   `Shift`.
/// - Keys: the plugin's names, which include the physical key codes of
///   `KeyboardEvent.code` used by the Settings (SPEC §7): `Up` or `ArrowUp`,
///   `A` or `KeyA`, `1` or `Digit1`, `Space`, `F13`…
pub fn parse(text: &str, platform: Platform) -> Result<Option<Shortcut>, ShortcutError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(ShortcutError::EmptyPart);
    }
    let (key, modifier_parts) = parts.split_last().expect("split yields at least one part");
    let mut modifiers = Modifiers::empty();
    for part in modifier_parts {
        modifiers |= modifier(part).ok_or_else(|| ShortcutError::NotAModifier((*part).to_owned()))?;
    }
    if modifier(key).is_some() {
        return Err(ShortcutError::MissingKey);
    }
    let code = parse_key(key)?;
    if platform == Platform::MacOs && !modifiers.intersects(Modifiers::CONTROL | Modifiers::SUPER) {
        return Err(ShortcutError::NeedsCmdOrCtrl);
    }
    Ok(Some(Shortcut::new(Some(modifiers), code)))
}

fn modifier(name: &str) -> Option<Modifiers> {
    Some(match name.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => Modifiers::CONTROL,
        "alt" | "option" | "opt" => Modifiers::ALT,
        "cmd" | "command" | "super" | "meta" | "win" => Modifiers::SUPER,
        "shift" => Modifiers::SHIFT,
        _ => return None,
    })
}

fn parse_key(name: &str) -> Result<Code, ShortcutError> {
    // A lone key goes through the plugin's own key table, so that every name
    // it knows is accepted here, with the same aliases.
    let code = name
        .parse::<Shortcut>()
        .map_err(|_| ShortcutError::UnknownKey(name.to_owned()))?
        .key;
    if is_media_key(code) {
        return Err(ShortcutError::MediaKey(name.to_owned()));
    }
    Ok(code)
}

/// Keys that the plugin catches with an event tap on macOS, which needs the
/// Accessibility permission; SPEC §2 rules out any keyboard hook.
fn is_media_key(code: Code) -> bool {
    matches!(
        code,
        Code::AudioVolumeDown
            | Code::AudioVolumeUp
            | Code::AudioVolumeMute
            | Code::MediaPlay
            | Code::MediaPause
            | Code::MediaPlayPause
            | Code::MediaStop
            | Code::MediaTrackNext
            | Code::MediaTrackPrevious
    )
}

/// Where an action's shortcut stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Empty in the config (cleared on purpose).
    Unset,
    Registered,
    Invalid(ShortcutError),
    /// Same shortcut as this other action, which keeps it.
    Conflict(Action),
    /// The OS refused it (taken by another app, or reserved), with its reason.
    Refused(String),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Status::Unset => f.write_str("not set"),
            Status::Registered => f.write_str("registered"),
            Status::Invalid(error) => write!(f, "invalid: {error}"),
            Status::Conflict(other) => write!(f, "same shortcut as {other}, not registered"),
            Status::Refused(reason) => write!(f, "refused by the OS: {reason}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionStatus {
    pub action: Action,
    /// The shortcut as written in the config.
    pub text: String,
    pub status: Status,
}

/// Parses every action's shortcut and spots duplicates. Returns, per action,
/// the shortcut to register, or the status that explains why there is none.
fn plan(shortcuts: &config::Shortcuts, platform: Platform) -> Vec<(Action, Result<Shortcut, Status>)> {
    let mut planned: Vec<(Action, Result<Shortcut, Status>)> = Vec::new();
    for action in Action::ALL {
        let result = match parse(action.shortcut_text(shortcuts), platform) {
            Ok(Some(shortcut)) => {
                let owner = planned.iter().find_map(|(other, result)| match result {
                    Ok(taken) if same_keys(taken, &shortcut) => Some(*other),
                    _ => None,
                });
                match owner {
                    Some(other) => Err(Status::Conflict(other)),
                    None => Ok(shortcut),
                }
            }
            Ok(None) => Err(Status::Unset),
            Err(error) => Err(Status::Invalid(error)),
        };
        planned.push((action, result));
    }
    planned
}

fn same_keys(a: &Shortcut, b: &Shortcut) -> bool {
    a.mods == b.mods && a.key == b.key
}

/// Owns the registered shortcuts and their statuses (Tauri managed state).
pub struct ShortcutManager {
    dispatcher: Arc<Dispatcher>,
    statuses: Mutex<Vec<ActionStatus>>,
}

impl ShortcutManager {
    /// `handler` receives every action event: on the main thread for presses
    /// and releases, on a timer thread for repeats. It must return quickly.
    pub fn new(handler: impl Fn(ActionEvent) + Send + Sync + 'static) -> Self {
        Self {
            dispatcher: Dispatcher::new(handler),
            statuses: Mutex::new(Vec::new()),
        }
    }

    /// Registers the shortcuts of `shortcuts`, replacing any registered
    /// before (the Settings will call it again after a change). Returns and
    /// keeps the status of each action.
    pub fn register(&self, app: &AppHandle, shortcuts: &config::Shortcuts) -> Vec<ActionStatus> {
        let global = app.global_shortcut();
        if let Err(e) = global.unregister_all() {
            warn!("cannot unregister the previous shortcuts: {e}");
        }
        self.dispatcher.stop_repeat();

        let statuses: Vec<ActionStatus> = plan(shortcuts, Platform::CURRENT)
            .into_iter()
            .map(|(action, planned)| {
                let status = match planned {
                    Ok(shortcut) => {
                        let dispatcher = Arc::clone(&self.dispatcher);
                        let registered = global.on_shortcut(shortcut, move |_app, shortcut, event| {
                            dispatcher.on_key(action, shortcut.mods, event.state);
                        });
                        match registered {
                            Ok(()) => Status::Registered,
                            Err(e) => Status::Refused(e.to_string()),
                        }
                    }
                    Err(status) => status,
                };
                let text = action.shortcut_text(shortcuts).to_owned();
                match status {
                    Status::Registered => info!("shortcut {action} = \"{text}\": {status}"),
                    _ => warn!("shortcut {action} = \"{text}\": {status}"),
                }
                ActionStatus { action, text, status }
            })
            .collect();

        let registered = statuses.iter().filter(|s| s.status == Status::Registered).count();
        info!("{registered} of {} shortcuts registered", statuses.len());
        *self.lock() = statuses.clone();
        statuses
    }

    /// The status of each action after the last [`register`](Self::register).
    /// For the tray and the Settings (milestone D).
    #[allow(dead_code)]
    pub fn statuses(&self) -> Vec<ActionStatus> {
        self.lock().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Vec<ActionStatus>> {
        self.statuses.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Platform = Platform::MacOs;
    const WIN: Platform = Platform::Windows;

    fn shortcut(modifiers: Modifiers, code: Code) -> Option<Shortcut> {
        Some(Shortcut::new(Some(modifiers), code))
    }

    #[test]
    fn parses_the_default_shortcuts() {
        let hyper = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
        let mac = config::Shortcuts::defaults_for(MAC);
        assert_eq!(parse(&mac.volume_up, MAC), Ok(shortcut(hyper, Code::ArrowUp)));
        assert_eq!(parse(&mac.volume_down, MAC), Ok(shortcut(hyper, Code::ArrowDown)));
        assert_eq!(parse(&mac.play_pause, MAC), Ok(shortcut(hyper, Code::Space)));
        assert_eq!(parse(&mac.next_track, MAC), Ok(shortcut(hyper, Code::ArrowRight)));
        assert_eq!(parse(&mac.prev_track, MAC), Ok(shortcut(hyper, Code::ArrowLeft)));

        let meh = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT;
        let windows = config::Shortcuts::defaults_for(WIN);
        assert_eq!(parse(&windows.volume_up, WIN), Ok(shortcut(meh, Code::ArrowUp)));
        assert_eq!(parse(&windows.prev_track, WIN), Ok(shortcut(meh, Code::ArrowLeft)));
    }

    #[test]
    fn accepts_aliases_case_and_spaces() {
        let expected = shortcut(Modifiers::CONTROL | Modifiers::SUPER, Code::ArrowUp);
        for text in [
            "Ctrl+Cmd+Up",
            "control+command+ArrowUp",
            " cmd + ctrl + up ",
            "CTRL+SUPER+arrowup",
            "Ctrl+Meta+Up",
        ] {
            assert_eq!(parse(text, MAC), Ok(expected), "{text}");
        }
        assert_eq!(parse("Option+Cmd+KeyA", MAC), Ok(shortcut(Modifiers::ALT | Modifiers::SUPER, Code::KeyA)));
        assert_eq!(parse("Ctrl+A", MAC), Ok(shortcut(Modifiers::CONTROL, Code::KeyA)));
        assert_eq!(parse("Ctrl+Digit1", MAC), Ok(shortcut(Modifiers::CONTROL, Code::Digit1)));
        assert_eq!(parse("Ctrl+Shift+F13", MAC), Ok(shortcut(Modifiers::CONTROL | Modifiers::SHIFT, Code::F13)));
        assert_eq!(parse("Win+Space", WIN), Ok(shortcut(Modifiers::SUPER, Code::Space)));
    }

    #[test]
    fn empty_text_means_no_shortcut() {
        assert_eq!(parse("", MAC), Ok(None));
        assert_eq!(parse("   ", WIN), Ok(None));
    }

    #[test]
    fn rejects_malformed_text() {
        assert_eq!(parse("Ctrl++Up", MAC), Err(ShortcutError::EmptyPart));
        assert_eq!(parse("Ctrl+Up+", MAC), Err(ShortcutError::EmptyPart));
        assert_eq!(parse("+Up", MAC), Err(ShortcutError::EmptyPart));
        assert_eq!(parse("Ctrl+Alt", MAC), Err(ShortcutError::MissingKey));
        assert_eq!(parse("Shift", WIN), Err(ShortcutError::MissingKey));
        assert_eq!(parse("Up+Ctrl", MAC), Err(ShortcutError::NotAModifier("Up".into())));
        assert_eq!(parse("Ctrl+Hyper+Up", MAC), Err(ShortcutError::NotAModifier("Hyper".into())));
        assert_eq!(parse("Ctrl+Up+Down", MAC), Err(ShortcutError::NotAModifier("Up".into())));
    }

    #[test]
    fn rejects_unknown_and_media_keys() {
        assert_eq!(parse("Ctrl+Alt+Cmd+Upp", MAC), Err(ShortcutError::UnknownKey("Upp".into())));
        assert_eq!(parse("Ctrl+é", MAC), Err(ShortcutError::UnknownKey("é".into())));
        assert_eq!(parse("Ctrl+Plus", WIN), Err(ShortcutError::UnknownKey("Plus".into())));
        assert_eq!(
            parse("Ctrl+MediaPlayPause", MAC),
            Err(ShortcutError::MediaKey("MediaPlayPause".into()))
        );
        assert_eq!(parse("Ctrl+VolumeUp", WIN), Err(ShortcutError::MediaKey("VolumeUp".into())));
    }

    #[test]
    fn macos_needs_cmd_or_ctrl() {
        for text in ["Alt+Up", "Alt+Shift+Up", "Shift+F13", "F13"] {
            assert_eq!(parse(text, MAC), Err(ShortcutError::NeedsCmdOrCtrl), "{text}");
            assert!(parse(text, WIN).unwrap().is_some(), "{text} on Windows");
        }
        assert!(parse("Cmd+Up", MAC).unwrap().is_some());
        assert!(parse("Ctrl+Up", MAC).unwrap().is_some());
    }

    #[test]
    fn errors_read_well_in_the_log() {
        assert_eq!(
            Status::Invalid(ShortcutError::UnknownKey("Upp".into())).to_string(),
            "invalid: unknown key \"Upp\""
        );
        assert_eq!(
            Status::Conflict(Action::VolumeUp).to_string(),
            "same shortcut as volume_up, not registered"
        );
    }

    fn statuses(planned: &[(Action, Result<Shortcut, Status>)]) -> Vec<(Action, Option<Status>)> {
        planned
            .iter()
            .map(|(action, result)| (*action, result.as_ref().err().cloned()))
            .collect()
    }

    #[test]
    fn plans_the_defaults_without_problem() {
        for platform in [MAC, WIN] {
            let planned = plan(&config::Shortcuts::defaults_for(platform), platform);
            let actions: Vec<Action> = planned.iter().map(|(action, _)| *action).collect();
            assert_eq!(actions, Action::ALL);
            assert!(planned.iter().all(|(_, result)| result.is_ok()), "{planned:?}");
        }
    }

    #[test]
    fn duplicates_keep_the_first_action() {
        let shortcuts = config::Shortcuts {
            play_pause: "Ctrl+Alt+Cmd+Up".into(),
            // Same keys, written differently.
            prev_track: "cmd+alt+ctrl+ArrowUp".into(),
            next_track: String::new(),
            ..config::Shortcuts::defaults_for(MAC)
        };
        let planned = plan(&shortcuts, MAC);
        assert_eq!(
            statuses(&planned),
            [
                (Action::VolumeUp, None),
                (Action::VolumeDown, None),
                (Action::PlayPause, Some(Status::Conflict(Action::VolumeUp))),
                (Action::NextTrack, Some(Status::Unset)),
                (Action::PrevTrack, Some(Status::Conflict(Action::VolumeUp))),
            ]
        );
    }

    #[test]
    fn invalid_or_unset_shortcuts_conflict_with_nothing() {
        let shortcuts = config::Shortcuts {
            volume_up: "Alt+Up".into(),
            volume_down: String::new(),
            play_pause: "Ctrl+Alt+Cmd+Upp".into(),
            next_track: "Alt+Up".into(),
            prev_track: String::new(),
        };
        let planned = plan(&shortcuts, MAC);
        assert_eq!(
            statuses(&planned),
            [
                (Action::VolumeUp, Some(Status::Invalid(ShortcutError::NeedsCmdOrCtrl))),
                (Action::VolumeDown, Some(Status::Unset)),
                (Action::PlayPause, Some(Status::Invalid(ShortcutError::UnknownKey("Upp".into())))),
                (Action::NextTrack, Some(Status::Invalid(ShortcutError::NeedsCmdOrCtrl))),
                (Action::PrevTrack, Some(Status::Unset)),
            ]
        );
    }

    #[test]
    fn different_modifiers_are_not_a_conflict() {
        let shortcuts = config::Shortcuts {
            volume_down: "Ctrl+Alt+Up".into(),
            ..config::Shortcuts::defaults_for(MAC)
        };
        assert!(plan(&shortcuts, MAC).iter().all(|(_, result)| result.is_ok()));
    }

    #[test]
    fn only_volume_repeats() {
        let repeating: Vec<Action> = Action::ALL.into_iter().filter(|a| a.repeats()).collect();
        assert_eq!(repeating, [Action::VolumeUp, Action::VolumeDown]);
    }
}
