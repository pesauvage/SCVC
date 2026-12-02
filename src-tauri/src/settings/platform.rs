//! What the Settings window reads from the system: the accent colour and
//! the local Spotify app. macOS here; Windows gets a fallback until
//! milestone C plugs its own (accent from `UISettings`, Spotify's process).

use serde::Serialize;

/// The system's accent colour, as CSS (`#RRGGBB`), resolved for the light
/// and the dark appearance: the webview follows the window's appearance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Accent {
    pub light: String,
    pub dark: String,
}

/// The local Spotify app (Settings → Players).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyApp {
    /// `None` when this system cannot tell (Windows until milestone C).
    pub running: Option<bool>,
    pub automation: Automation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Automation {
    Granted,
    Denied,
    NotAsked,
    /// Spotify is not running: macOS cannot tell.
    Unknown,
    /// No such permission (Windows).
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    None,
}

#[cfg(target_os = "macos")]
pub fn accent() -> Option<Accent> {
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColor, NSColorSpace};

    let hex = |name: &objc2_foundation::NSString| {
        let appearance = NSAppearance::appearanceNamed(name)?;
        let resolved = std::cell::RefCell::new(None);
        let block = block2::RcBlock::new(|| {
            let srgb = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace());
            *resolved.borrow_mut() = srgb.map(|c| {
                let channel = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                format!("#{:02X}{:02X}{:02X}", channel(c.redComponent()), channel(c.greenComponent()), channel(c.blueComponent()))
            });
        });
        appearance.performAsCurrentDrawingAppearance(&block);
        drop(block);
        resolved.into_inner()
    };
    // SAFETY: AppKit's appearance names are static strings.
    let (aqua, dark_aqua) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    Some(Accent { light: hex(aqua)?, dark: hex(dark_aqua)? })
}

/// Windows: milestone C reads the accent (`UISettings::GetColorValue(
/// UIColorType::Accent)`, and the light/dark variants); until then the
/// webview uses Windows' default blue.
#[cfg(not(target_os = "macos"))]
pub fn accent() -> Option<Accent> {
    None
}

#[cfg(target_os = "macos")]
pub fn spotify_app() -> SpotifyApp {
    use crate::spotify_mac;

    if !spotify_mac::is_running() {
        return SpotifyApp { running: Some(false), automation: Automation::Unknown };
    }
    let automation = match spotify_mac::automation() {
        Some(spotify_mac::Automation::Granted) => Automation::Granted,
        Some(spotify_mac::Automation::Denied) => Automation::Denied,
        Some(spotify_mac::Automation::NotAsked) => Automation::NotAsked,
        Some(spotify_mac::Automation::Unknown) | None => Automation::Unknown,
    };
    SpotifyApp { running: Some(true), automation }
}

/// Windows: milestone C tells whether Spotify runs (its media session, or
/// its process); there is no permission to ask.
#[cfg(not(target_os = "macos"))]
pub fn spotify_app() -> SpotifyApp {
    SpotifyApp { running: None, automation: Automation::None }
}
