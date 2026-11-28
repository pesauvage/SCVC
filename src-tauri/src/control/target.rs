//! Command target choice (SPEC §1 *Cible des commandes*): a pure function of
//! the players visible now and of the last target piloted.
//!
//! Choices the spec leaves open:
//! - Rule 7 (« un groupe Sonos en pause qui a une source ») also takes a
//!   `STOPPED` group with a source: Sonos stops, rather than pauses, radio
//!   streams, and Play resumes them. See [`TransportState::is_resumable`].
//! - Rule 4 keeps a Spotify API device only while it is the active device:
//!   commands carry no `device_id` (§1), so they always reach the active one.
//! - Name order is case-insensitive, ties broken by id, so the choice is stable.

use super::volume::VolumeMode;

/// Who receives the commands. Identity only: it survives a refresh, a
/// rename or a change of group members.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// A Sonos group, by its coordinator's UUID (`RINCON_…`).
    Sonos(String),
    /// The local Spotify app, and the device it plays on in Spotify Connect.
    LocalSpotify,
    /// The Spotify Web API's active device, by device id.
    SpotifyApi(String),
}

impl Target {
    pub fn volume_mode(&self) -> VolumeMode {
        match self {
            Target::Sonos(_) => VolumeMode::Relative,
            Target::LocalSpotify | Target::SpotifyApi(_) => VolumeMode::Absolute,
        }
    }
}

/// A Sonos group's transport state (`GetTransportInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Playing,
    Transitioning,
    /// `PAUSED_PLAYBACK`.
    Paused,
    Stopped,
}

impl TransportState {
    /// Rule 1: « en lecture ».
    pub fn is_playing(self) -> bool {
        matches!(self, TransportState::Playing | TransportState::Transitioning)
    }

    /// Rule 7: not playing, and Play can resume it if it has a source.
    pub fn is_resumable(self) -> bool {
        matches!(self, TransportState::Paused | TransportState::Stopped)
    }
}

/// A Sonos group, as seen through its coordinator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SonosGroup {
    /// The coordinator's UUID (`RINCON_…`): the group's identity.
    pub coordinator: String,
    /// The rooms of the group, e.g. « Arc Ultra + One ».
    pub name: String,
    pub state: TransportState,
    /// Something to play (a queue, a stream…), so Play can resume it.
    pub has_source: bool,
}

/// The local Spotify app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LocalSpotify {
    #[default]
    NotRunning,
    Running {
        playing: bool,
    },
}

/// A device seen by the Spotify Web API (API mode only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiDevice {
    /// `device.id`, or its name when Spotify gives no id.
    pub id: String,
    pub name: String,
    pub is_active: bool,
    pub is_playing: bool,
    /// Never a target (§1): a Sonos in Spotify Connect is driven over UPnP.
    pub is_restricted: bool,
}

impl ApiDevice {
    fn usable(&self) -> bool {
        !self.is_restricted
    }
}

/// The players visible now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Players {
    /// Sonos groups (empty when Sonos control is off).
    pub sonos: Vec<SonosGroup>,
    pub local_spotify: LocalSpotify,
    /// Spotify Web API devices (empty when API mode is off).
    pub api_devices: Vec<ApiDevice>,
}

impl Players {
    /// Rule 4: the last target is still there to receive commands.
    fn still_has(&self, target: &Target) -> bool {
        match target {
            Target::Sonos(id) => self.sonos.iter().any(|g| &g.coordinator == id),
            Target::LocalSpotify => matches!(self.local_spotify, LocalSpotify::Running { .. }),
            Target::SpotifyApi(id) => self
                .api_devices
                .iter()
                .any(|d| &d.id == id && d.is_active && d.usable()),
        }
    }
}

/// The SPEC §1 rule that chose a target, in priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    SonosPlaying = 1,
    LocalSpotifyPlaying = 2,
    ApiDevicePlaying = 3,
    LastTarget = 4,
    LocalSpotifyRunning = 5,
    ApiDeviceActive = 6,
    SonosPaused = 7,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub target: Target,
    /// Why, for the log.
    pub rule: Rule,
}

/// Shown when [`select`] finds nothing (rule 8).
pub const NO_PLAYER: &str = "Aucun lecteur trouvé";

/// Chooses the target of the next command (SPEC §1), or `None` for rule 8
/// (« Aucun lecteur trouvé », [`NO_PLAYER`]). `last` is the last target
/// piloted, kept in memory only.
pub fn select(players: &Players, last: Option<&Target>) -> Option<Selection> {
    let pick = |target, rule| Some(Selection { target, rule });

    // 1. A playing Sonos group: the last piloted, else by name. It also wins
    //    when the local app plays on it in Spotify Connect (UPnP is faster).
    let playing: Vec<&SonosGroup> = players.sonos.iter().filter(|g| g.state.is_playing()).collect();
    let last_playing = playing
        .iter()
        .copied()
        .find(|g| matches!(last, Some(Target::Sonos(id)) if *id == g.coordinator));
    if let Some(group) = last_playing.or_else(|| first_by_name(&playing)) {
        return pick(Target::Sonos(group.coordinator.clone()), Rule::SonosPlaying);
    }

    // 2. The local Spotify app, playing.
    if players.local_spotify == (LocalSpotify::Running { playing: true }) {
        return pick(Target::LocalSpotify, Rule::LocalSpotifyPlaying);
    }

    // 3. A playing, unrestricted API device.
    if let Some(device) = first_api_device(players, |d| d.is_playing) {
        return pick(Target::SpotifyApi(device.id.clone()), Rule::ApiDevicePlaying);
    }

    // 4. The last target, if still there: Play resumes what was just paused.
    if let Some(last) = last.filter(|t| players.still_has(t)) {
        return pick(last.clone(), Rule::LastTarget);
    }

    // 5. The local Spotify app, running.
    if let LocalSpotify::Running { .. } = players.local_spotify {
        return pick(Target::LocalSpotify, Rule::LocalSpotifyRunning);
    }

    // 6. The active, unrestricted API device.
    if let Some(device) = first_api_device(players, |d| d.is_active) {
        return pick(Target::SpotifyApi(device.id.clone()), Rule::ApiDeviceActive);
    }

    // 7. A paused Sonos group with a source, by name.
    let paused: Vec<&SonosGroup> = players
        .sonos
        .iter()
        .filter(|g| g.state.is_resumable() && g.has_source)
        .collect();
    if let Some(group) = first_by_name(&paused) {
        return pick(Target::Sonos(group.coordinator.clone()), Rule::SonosPaused);
    }

    // 8. « Aucun lecteur trouvé ».
    None
}

fn first_by_name<'a>(groups: &[&'a SonosGroup]) -> Option<&'a SonosGroup> {
    groups
        .iter()
        .copied()
        .min_by_key(|g| (g.name.to_lowercase(), g.coordinator.clone()))
}

/// The unrestricted device matching `wanted`; the active one first if
/// several do, then by name.
fn first_api_device(players: &Players, wanted: impl Fn(&ApiDevice) -> bool) -> Option<&ApiDevice> {
    players
        .api_devices
        .iter()
        .filter(|d| d.usable() && wanted(d))
        .min_by_key(|d| (!d.is_active, d.name.to_lowercase(), d.id.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use TransportState::*;

    fn sonos(id: &str, name: &str, state: TransportState, has_source: bool) -> SonosGroup {
        SonosGroup { coordinator: id.into(), name: name.into(), state, has_source }
    }

    fn api(id: &str, active: bool, playing: bool, restricted: bool) -> ApiDevice {
        ApiDevice {
            id: id.into(),
            name: id.into(),
            is_active: active,
            is_playing: playing,
            is_restricted: restricted,
        }
    }

    const RUNNING: LocalSpotify = LocalSpotify::Running { playing: false };
    const PLAYING: LocalSpotify = LocalSpotify::Running { playing: true };

    fn chosen(players: &Players, last: Option<&Target>) -> (Target, Rule) {
        let s = select(players, last).expect("a target");
        (s.target, s.rule)
    }

    fn s(id: &str) -> Target {
        Target::Sonos(id.into())
    }

    fn a(id: &str) -> Target {
        Target::SpotifyApi(id.into())
    }

    // ---- One scenario per rule ----

    #[test]
    fn rule_1_playing_sonos_group() {
        for state in [Playing, Transitioning] {
            let players = Players {
                sonos: vec![sonos("R_ARC", "Arc Ultra + One", state, true)],
                local_spotify: RUNNING,
                api_devices: vec![api("phone", true, false, false)],
            };
            assert_eq!(chosen(&players, Some(&Target::LocalSpotify)), (s("R_ARC"), Rule::SonosPlaying));
        }
    }

    #[test]
    fn rule_2_local_app_playing() {
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: PLAYING,
            api_devices: vec![api("phone", true, false, false)],
        };
        assert_eq!(chosen(&players, Some(&s("R_ARC"))), (Target::LocalSpotify, Rule::LocalSpotifyPlaying));
    }

    #[test]
    fn rule_3_api_device_playing() {
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: RUNNING,
            api_devices: vec![api("pc", false, false, false), api("phone", true, true, false)],
        };
        assert_eq!(chosen(&players, Some(&s("R_ARC"))), (a("phone"), Rule::ApiDevicePlaying));
    }

    #[test]
    fn rule_4_last_target_lets_play_resume_a_just_paused_player() {
        // The Sonos was just paused from SCVC while the local app is open:
        // Play must go back to the Sonos, not to the app (rule 5).
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: RUNNING,
            api_devices: vec![],
        };
        assert_eq!(chosen(&players, Some(&s("R_ARC"))), (s("R_ARC"), Rule::LastTarget));
        // Same for an API device paused, with the local app open.
        let players = Players {
            local_spotify: RUNNING,
            api_devices: vec![api("phone", true, false, false)],
            ..Players::default()
        };
        assert_eq!(chosen(&players, Some(&a("phone"))), (a("phone"), Rule::LastTarget));
        // And the local app, paused, with a paused Sonos around.
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: RUNNING,
            ..Players::default()
        };
        assert_eq!(
            chosen(&players, Some(&Target::LocalSpotify)),
            (Target::LocalSpotify, Rule::LastTarget)
        );
    }

    #[test]
    fn rule_5_local_app_running() {
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: RUNNING,
            api_devices: vec![api("phone", true, false, false)],
        };
        assert_eq!(chosen(&players, None), (Target::LocalSpotify, Rule::LocalSpotifyRunning));
    }

    #[test]
    fn rule_6_active_api_device() {
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Paused, true)],
            local_spotify: LocalSpotify::NotRunning,
            api_devices: vec![api("pc", false, false, false), api("phone", true, false, false)],
        };
        assert_eq!(chosen(&players, None), (a("phone"), Rule::ApiDeviceActive));
    }

    #[test]
    fn rule_7_paused_sonos_group_with_a_source() {
        let players = Players {
            sonos: vec![
                sonos("R_EMPTY", "Arc", Paused, false),
                sonos("R_ONE", "One", Paused, true),
                sonos("R_BAR", "Bureau", Stopped, true),
            ],
            ..Players::default()
        };
        // « Arc » has nothing to play; « Bureau » (stopped stream) comes before « One ».
        assert_eq!(chosen(&players, None), (s("R_BAR"), Rule::SonosPaused));
    }

    #[test]
    fn rule_8_no_player() {
        assert_eq!(select(&Players::default(), None), None);
        assert_eq!(select(&Players::default(), Some(&Target::LocalSpotify)), None);
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc", Stopped, false)],
            local_spotify: LocalSpotify::NotRunning,
            api_devices: vec![api("phone", false, false, false)],
        };
        assert_eq!(select(&players, None), None);
        assert_eq!(NO_PLAYER, "Aucun lecteur trouvé");
    }

    // ---- Special cases of §1 ----

    #[test]
    fn spotify_connect_on_sonos_picks_the_sonos() {
        // The local app plays on the Sonos: both are playing, and the API
        // sees the Sonos as a restricted active device.
        let players = Players {
            sonos: vec![sonos("R_ARC", "Arc Ultra + One", Playing, true)],
            local_spotify: PLAYING,
            api_devices: vec![ApiDevice {
                id: "Arc Ultra".into(),
                name: "Arc Ultra".into(),
                is_active: true,
                is_playing: true,
                is_restricted: true,
            }],
        };
        assert_eq!(chosen(&players, None), (s("R_ARC"), Rule::SonosPlaying));
        assert_eq!(chosen(&players, Some(&Target::LocalSpotify)), (s("R_ARC"), Rule::SonosPlaying));
    }

    #[test]
    fn several_playing_groups_prefer_the_last_piloted() {
        let players = Players {
            sonos: vec![
                sonos("R_SALON", "Salon", Playing, true),
                sonos("R_CUISINE", "Cuisine", Playing, true),
            ],
            ..Players::default()
        };
        assert_eq!(chosen(&players, Some(&s("R_SALON"))), (s("R_SALON"), Rule::SonosPlaying));
    }

    #[test]
    fn several_playing_groups_fall_back_to_name_order() {
        let players = Players {
            sonos: vec![
                sonos("R_1", "salon", Playing, true),
                sonos("R_2", "Cuisine", Transitioning, true),
                sonos("R_3", "Bureau", Paused, true),
            ],
            ..Players::default()
        };
        // Case-insensitive, and only among the playing groups.
        assert_eq!(chosen(&players, None), (s("R_2"), Rule::SonosPlaying));
        // A last target that is not playing does not break the tie.
        assert_eq!(chosen(&players, Some(&s("R_3"))), (s("R_2"), Rule::SonosPlaying));
        assert_eq!(chosen(&players, Some(&Target::LocalSpotify)), (s("R_2"), Rule::SonosPlaying));
    }

    #[test]
    fn same_names_are_ordered_by_id() {
        let players = Players {
            sonos: vec![sonos("R_B", "One", Playing, true), sonos("R_A", "One", Playing, true)],
            ..Players::default()
        };
        assert_eq!(chosen(&players, None).0, s("R_A"));
    }

    #[test]
    fn last_target_that_disappeared_is_skipped() {
        // The last Sonos group is gone (unplugged): rule 5 applies.
        let players = Players {
            sonos: vec![sonos("R_OTHER", "One", Paused, true)],
            local_spotify: RUNNING,
            api_devices: vec![],
        };
        assert_eq!(chosen(&players, Some(&s("R_GONE"))), (Target::LocalSpotify, Rule::LocalSpotifyRunning));
        // The local app was quit: rule 7 applies.
        let players = Players {
            sonos: vec![sonos("R_OTHER", "One", Paused, true)],
            ..Players::default()
        };
        assert_eq!(chosen(&players, Some(&Target::LocalSpotify)), (s("R_OTHER"), Rule::SonosPaused));
    }

    #[test]
    fn last_api_device_counts_only_while_active() {
        // The phone is still listed but another device took over: commands
        // without device_id would reach the PC, so the phone is not chosen.
        let players = Players {
            api_devices: vec![api("phone", false, false, false), api("pc", true, false, false)],
            ..Players::default()
        };
        assert_eq!(chosen(&players, Some(&a("phone"))), (a("pc"), Rule::ApiDeviceActive));
    }

    #[test]
    fn restricted_api_devices_are_never_chosen() {
        // Playing (rule 3), active (rule 6) and last target (rule 4): all skipped.
        let restricted = api("sonos-connect", true, true, true);
        let players = Players { api_devices: vec![restricted], ..Players::default() };
        assert_eq!(select(&players, None), None);
        assert_eq!(select(&players, Some(&a("sonos-connect"))), None);

        let players = Players {
            api_devices: vec![api("sonos-connect", true, true, true), api("pc", false, false, false)],
            local_spotify: RUNNING,
            ..Players::default()
        };
        assert_eq!(chosen(&players, None), (Target::LocalSpotify, Rule::LocalSpotifyRunning));
    }

    #[test]
    fn target_identity_survives_a_refresh() {
        let before = Players {
            sonos: vec![sonos("R_ARC", "Arc Ultra", Paused, true), sonos("R_BED", "Bedroom", Paused, true)],
            ..Players::default()
        };
        let last = chosen(&before, None).0;
        assert_eq!(last, s("R_ARC"), "first by name before the refresh");
        // After a refresh a room joined the group, which changed its name and
        // its place in name order: it is still the last target, by
        // coordinator id.
        let after = Players {
            sonos: vec![
                sonos("R_BED", "Bedroom", Paused, true),
                sonos("R_ARC", "Salon + Arc Ultra", Paused, true),
            ],
            ..Players::default()
        };
        assert_eq!(chosen(&after, None).0, s("R_BED"));
        assert_eq!(chosen(&after, Some(&last)), (s("R_ARC"), Rule::LastTarget));
    }

    #[test]
    fn volume_mode_follows_the_target() {
        assert_eq!(s("R").volume_mode(), VolumeMode::Relative);
        assert_eq!(Target::LocalSpotify.volume_mode(), VolumeMode::Absolute);
        assert_eq!(a("pc").volume_mode(), VolumeMode::Absolute);
    }
}
