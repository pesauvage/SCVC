//! The error messages shown in the bubble and on the tray's error line
//! (SPEC §5, rule E-1). Each one is short: it fits on 2 lines of the bubble
//! at its default width (280 pt) and on 3 lines at its minimum width
//! (260 pt). Where to act goes in the tray menu and the log, not here. The
//! tests of `osd` check every message of [`ALL`] against these bounds.

pub const SPOTIFY_NOT_RUNNING: &str = "Spotify n'est pas lancé";
pub const SPOTIFY_NOT_RESPONDING: &str = "Spotify ne répond pas";
/// The menu's first line, « Autoriser SCVC à piloter Spotify… », opens the
/// right page of System Settings (D2).
pub const SPOTIFY_NOT_PERMITTED: &str = "SCVC n'a pas l'autorisation de piloter Spotify : voir son menu";
pub const SONOS_UNREACHABLE: &str = "Sonos injoignable";
pub const SONOS_ACTION_FAILED: &str = "Action impossible sur cette enceinte";
pub const SONOS_UNSUPPORTED_SOURCE: &str = "Action non disponible sur cette source";
pub const ACTION_FAILED: &str = "Action impossible";
pub const NO_PLAYER: &str = "Aucun lecteur trouvé";

/// Every message the bubble can show as an error.
#[cfg_attr(not(test), allow(dead_code))]
pub const ALL: [&str; 8] = [
    SPOTIFY_NOT_RUNNING,
    SPOTIFY_NOT_RESPONDING,
    SPOTIFY_NOT_PERMITTED,
    SONOS_UNREACHABLE,
    SONOS_ACTION_FAILED,
    SONOS_UNSUPPORTED_SOURCE,
    ACTION_FAILED,
    NO_PLAYER,
];
