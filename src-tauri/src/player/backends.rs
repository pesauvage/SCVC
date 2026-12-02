//! The real backends behind [`super::executor`]'s traits.

use crate::sonos::{self, Group, PlayPause, Previous, Sonos, SonosError, Source, Track};

use super::executor::{Failure, NowPlaying, SonosBackend, SpotifyBackend};

/// The Sonos backend, created on first use: on the worker thread, outside
/// any tokio context, as `Sonos` requires.
pub struct LazySonos {
    hosts: Vec<String>,
    inner: Option<Sonos>,
}

impl LazySonos {
    pub fn new(hosts: Vec<String>) -> Self {
        Self { hosts, inner: None }
    }

    fn get(&mut self) -> Result<&mut Sonos, SonosError> {
        if self.inner.is_none() {
            self.inner = Some(Sonos::new(&self.hosts)?);
        }
        Ok(self.inner.as_mut().expect("just created"))
    }
}

impl SonosBackend for LazySonos {
    fn needs_discovery(&self) -> bool {
        self.inner.as_ref().is_none_or(Sonos::needs_discovery)
    }

    fn discover(&mut self) -> Result<usize, SonosError> {
        self.get()?.discover().map(<[Group]>::len)
    }

    fn groups(&self) -> Vec<Group> {
        self.inner.as_ref().map(|s| s.groups().to_vec()).unwrap_or_default()
    }

    fn transport_state(&mut self, group: &Group) -> Result<sonos::TransportState, SonosError> {
        self.get()?.transport_state(group)
    }

    fn source(&mut self, group: &Group) -> Result<Source, SonosError> {
        self.get()?.source(group)
    }

    fn track(&mut self, group: &Group) -> Result<Option<Track>, SonosError> {
        self.get()?.track(group)
    }

    fn group_volume(&mut self, group: &Group) -> Result<u8, SonosError> {
        self.get()?.group_volume(group)
    }

    fn snapshot_group_volume(&mut self, group: &Group) -> Result<(), SonosError> {
        self.get()?.snapshot_group_volume(group)
    }

    fn set_relative_group_volume(&mut self, group: &Group, delta: i32) -> Result<u8, SonosError> {
        self.get()?.set_relative_group_volume(group, delta)
    }

    fn play_pause(&mut self, group: &Group) -> Result<PlayPause, SonosError> {
        self.get()?.play_pause(group)
    }

    fn next(&mut self, group: &Group) -> Result<(), SonosError> {
        self.get()?.next(group)
    }

    fn previous(&mut self, group: &Group) -> Result<Previous, SonosError> {
        self.get()?.previous(group)
    }
}

/// The local Spotify app: Apple Events on macOS, the media controls and the
/// volume mixer on Windows.
#[cfg(any(target_os = "macos", windows))]
pub struct LocalSpotifyApp;

#[cfg(any(target_os = "macos", windows))]
mod local {
    use super::{Failure, LocalSpotifyApp, NowPlaying, SpotifyBackend};
    use crate::player::executor::FailureKind;
    use crate::spotify_app::{self as app, Playback, SpotifyError};

    fn failure(error: SpotifyError) -> Failure {
        let kind = match error {
            SpotifyError::NotRunning => FailureKind::SpotifyNotRunning,
            // Windows asks no permission to drive Spotify.
            #[cfg(target_os = "macos")]
            SpotifyError::PermissionDenied(_) => FailureKind::SpotifyNotPermitted,
            _ => FailureKind::Other,
        };
        Failure { kind, message: error.user_message().into(), detail: error.to_string() }
    }

    impl SpotifyBackend for LocalSpotifyApp {
        fn is_running(&mut self) -> bool {
            app::is_running()
        }

        fn playing(&mut self) -> Result<bool, Failure> {
            app::playback().map(|p| p == Playback::Playing).map_err(failure)
        }

        fn now_playing(&mut self) -> Result<NowPlaying, Failure> {
            app::now_playing()
                .map(|now| NowPlaying { position: now.position, title: now.title, artist: now.artist })
                .map_err(failure)
        }

        fn track_id(&mut self) -> Result<Option<String>, Failure> {
            app::track_id().map_err(failure)
        }

        fn volume(&mut self) -> Result<u8, Failure> {
            app::volume().map_err(failure)
        }

        fn set_volume(&mut self, volume: u8) -> Result<(), Failure> {
            app::set_volume(volume).map_err(failure)
        }

        fn play_pause(&mut self) -> Result<(), Failure> {
            app::play_pause().map_err(failure)
        }

        fn next(&mut self) -> Result<(), Failure> {
            app::next().map_err(failure)
        }

        fn previous(&mut self) -> Result<(), Failure> {
            app::previous().map_err(failure)
        }
    }
}

/// No local app on other systems (out of scope, SPEC §1): never running,
/// so `select` never picks it.
#[cfg(not(any(target_os = "macos", windows)))]
pub struct LocalSpotifyApp;

#[cfg(not(any(target_os = "macos", windows)))]
impl SpotifyBackend for LocalSpotifyApp {
    fn is_running(&mut self) -> bool {
        false
    }

    fn playing(&mut self) -> Result<bool, Failure> {
        Err(not_running())
    }

    fn now_playing(&mut self) -> Result<NowPlaying, Failure> {
        Err(not_running())
    }

    fn track_id(&mut self) -> Result<Option<String>, Failure> {
        Err(not_running())
    }

    fn volume(&mut self) -> Result<u8, Failure> {
        Err(not_running())
    }

    fn set_volume(&mut self, _volume: u8) -> Result<(), Failure> {
        Err(not_running())
    }

    fn play_pause(&mut self) -> Result<(), Failure> {
        Err(not_running())
    }

    fn next(&mut self) -> Result<(), Failure> {
        Err(not_running())
    }

    fn previous(&mut self) -> Result<(), Failure> {
        Err(not_running())
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn not_running() -> Failure {
    Failure {
        kind: super::executor::FailureKind::SpotifyNotRunning,
        message: crate::messages::Text::SpotifyNotRunning.get().into(),
        detail: "no local Spotify app on this OS".into(),
    }
}
