//! Pure parsing of what the speakers send: SOAP replies, the zone group
//! topology, DIDL metadata, times and source URIs. No I/O here, so all of it
//! is unit-tested against responses captured from real speakers (Arc Ultra +
//! One, firmware 98.0, in `fixtures/`; IDs, household and track anonymised).

use std::time::Duration;

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

use super::{Group, Source, Speaker, Track, TransportState, DEFAULT_PORT};

/// What a SOAP call returned with a parseable body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// The out arguments of `<{Action}Response>`, in document order.
    Values(Vec<(String, String)>),
    /// A SOAP fault; `code` is the UPnP error code (`701`…) when present.
    Fault {
        code: Option<u32>,
        description: Option<String>,
    },
}

/// Parses a SOAP envelope: either the `{action}Response` element or a fault.
pub fn soap_reply(body: &str, action: &str) -> Result<Reply, String> {
    let wanted = format!("{action}Response");
    let mut reader = Reader::from_str(body);
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) if local(&e) == wanted => {
                return read_values(&mut reader).map(Reply::Values)
            }
            Event::Empty(e) if local(&e) == wanted => return Ok(Reply::Values(Vec::new())),
            Event::Start(e) if local(&e) == "Fault" => return read_fault(&mut reader),
            Event::Eof => return Err(format!("no <{wanted}> in the reply")),
            _ => {}
        }
    }
}

/// Children of the response element, as (name, unescaped text).
fn read_values(reader: &mut Reader<&[u8]>) -> Result<Vec<(String, String)>, String> {
    let mut values = Vec::new();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => {
                let name = local(&e).to_owned();
                values.push((name, element_text(reader)?));
            }
            Event::Empty(e) => values.push((local(&e).to_owned(), String::new())),
            Event::End(_) => return Ok(values),
            Event::Eof => return Err("truncated reply".into()),
            _ => {}
        }
    }
}

/// `errorCode` and `errorDescription` anywhere inside `<s:Fault>`.
fn read_fault(reader: &mut Reader<&[u8]>) -> Result<Reply, String> {
    let (mut code, mut description) = (None, None);
    let mut depth = 0usize;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Start(e) => match local(&e) {
                "errorCode" => code = element_text(reader)?.trim().parse().ok(),
                "errorDescription" => description = Some(element_text(reader)?),
                _ => depth += 1,
            },
            Event::End(_) if depth == 0 => break,
            Event::End(_) => depth -= 1,
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(Reply::Fault { code, description })
}

/// Text content of the element whose start tag was just read, up to its end
/// tag, with entity and character references resolved. Text of nested
/// elements is included.
fn element_text(reader: &mut Reader<&[u8]>) -> Result<String, String> {
    let mut text = String::new();
    let mut depth = 0usize;
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::CData(c) => text.push_str(&c.xml10_content()),
            Event::GeneralRef(r) => push_reference(&mut text, &r)?,
            Event::Start(_) => depth += 1,
            Event::End(_) if depth == 0 => return Ok(text),
            Event::End(_) => depth -= 1,
            Event::Eof => return Err("unexpected end of document".into()),
            _ => {}
        }
    }
}

fn push_reference(text: &mut String, reference: &BytesRef) -> Result<(), String> {
    if let Some(c) = reference.resolve_char_ref().map_err(|e| e.to_string())? {
        text.push(c);
    } else if let Some(s) = resolve_predefined_entity(reference) {
        text.push_str(s);
    } else {
        // Unknown entity: keep it as written rather than fail.
        text.push('&');
        text.push_str(reference);
        text.push(';');
    }
    Ok(())
}

fn local<'a>(e: &'a BytesStart<'_>) -> &'a str {
    e.local_name().into_inner()
}

/// Unescaped attribute values of an element, by local name.
fn attribute(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes().flatten().find_map(|a| {
        (a.key.local_name().into_inner() == name)
            .then(|| a.normalized_value(XmlVersion::Implicit1_0).ok())
            .flatten()
            .map(|v| v.into_owned())
    })
}

/// Looks up an out argument of a [`Reply::Values`].
pub fn value<'a>(values: &'a [(String, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// Groups from the `ZoneGroupState` value of `GetZoneGroupState` (an XML
/// document of its own). Hidden members (the second speaker of a stereo pair),
/// home-theatre satellites and bridges are left out; groups are sorted by
/// display name.
pub fn zone_groups(state: &str) -> Result<Vec<Group>, String> {
    struct Pending {
        id: String,
        coordinator: String,
        members: Vec<Speaker>,
    }
    let mut reader = Reader::from_str(state);
    let mut groups = Vec::new();
    let mut current: Option<Pending> = None;
    let mut member_depth = 0usize;
    loop {
        let event = reader.read_event().map_err(|e| e.to_string())?;
        match &event {
            Event::Start(e) | Event::Empty(e) => {
                let is_start = matches!(event, Event::Start(_));
                match local(e) {
                    "ZoneGroup" => {
                        current = Some(Pending {
                            id: attribute(e, "ID").unwrap_or_default(),
                            coordinator: attribute(e, "Coordinator").unwrap_or_default(),
                            members: Vec::new(),
                        });
                    }
                    // Satellites are nested in their main speaker's element.
                    "ZoneGroupMember" if member_depth == 0 => {
                        if is_start {
                            member_depth = 1;
                        }
                        if let (Some(group), Some(speaker)) = (current.as_mut(), member(e)) {
                            group.members.push(speaker);
                        }
                    }
                    _ if member_depth > 0 && is_start => member_depth += 1,
                    _ => {}
                }
            }
            Event::End(e) => {
                if member_depth > 0 {
                    member_depth -= 1;
                } else if local_end(e) == "ZoneGroup" {
                    if let Some(pending) = current.take() {
                        let coordinator = pending
                            .members
                            .iter()
                            .find(|m| m.uuid == pending.coordinator)
                            .cloned();
                        // A group whose coordinator is hidden or a bridge has
                        // nothing to control.
                        if let Some(coordinator) = coordinator {
                            let mut members = pending.members;
                            members.sort_by_key(|m| m.room.to_lowercase());
                            groups.push(Group {
                                id: pending.id,
                                coordinator,
                                members,
                            });
                        }
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    groups.sort_by_key(|g| g.name().to_lowercase());
    Ok(groups)
}

fn local_end<'a>(e: &'a quick_xml::events::BytesEnd<'_>) -> &'a str {
    e.local_name().into_inner()
}

/// A visible, controllable member, or `None` for hidden speakers and bridges.
fn member(e: &BytesStart<'_>) -> Option<Speaker> {
    let flag = |name| attribute(e, name).is_some_and(|v| v == "1");
    if flag("Invisible") || flag("IsZoneBridge") {
        return None;
    }
    Some(Speaker {
        uuid: attribute(e, "UUID")?,
        room: attribute(e, "ZoneName")?,
        host: host_from_location(&attribute(e, "Location")?)?,
    })
}

/// `ip:port` from a device description URL such as
/// `http://192.168.1.79:1400/xml/device_description.xml`.
pub fn host_from_location(location: &str) -> Option<String> {
    let rest = location.trim().strip_prefix("http://")?;
    let authority = rest.split('/').next()?;
    if authority.is_empty() {
        return None;
    }
    Some(if authority.contains(':') {
        authority.to_owned()
    } else {
        format!("{authority}:{DEFAULT_PORT}")
    })
}

/// Normalises a host typed in `sonos_hosts` (`192.168.1.20` or
/// `192.168.1.20:1400`) to `ip:port`; `None` if blank.
pub fn normalize_host(host: &str) -> Option<String> {
    let host = host.trim();
    let host = host.strip_prefix("http://").unwrap_or(host);
    let host = host.split('/').next().unwrap_or_default();
    if host.is_empty() {
        None
    } else if host.contains(':') {
        Some(host.to_owned())
    } else {
        Some(format!("{host}:{DEFAULT_PORT}"))
    }
}

/// Title and artist from DIDL-Lite metadata (`TrackMetaData`); `None` when
/// empty, `NOT_IMPLEMENTED` or without a title.
pub fn didl_track(didl: &str) -> Option<Track> {
    let didl = didl.trim();
    if didl.is_empty() || didl == "NOT_IMPLEMENTED" {
        return None;
    }
    let mut reader = Reader::from_str(didl);
    let (mut title, mut artist, mut res) = (None, None, None);
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                let name = e.name().into_inner().to_owned();
                match name.as_str() {
                    "dc:title" if title.is_none() => title = element_text(&mut reader).ok(),
                    "dc:creator" if artist.is_none() => artist = element_text(&mut reader).ok(),
                    "res" if res.is_none() => res = element_text(&mut reader).ok(),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let clean = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    Some(Track {
        title: clean(title)?,
        artist: clean(artist),
        uri: res.as_deref().and_then(spotify_uri),
    })
}

/// The Spotify URI in a DIDL `res`: `x-sonos-spotify:spotify:track:<id>?sid=…`
/// (Spotify Connect) or `x-sonos-spotify:spotify%3atrack%3a<id>?sid=…` (an
/// item queued from the Sonos app) give `spotify:track:<id>`.
fn spotify_uri(res: &str) -> Option<String> {
    let rest = res.trim().strip_prefix("x-sonos-spotify:")?;
    let uri = rest.split('?').next()?.replace("%3a", ":").replace("%3A", ":");
    (uri.starts_with("spotify:") && uri.len() > "spotify:".len()).then_some(uri)
}

/// `H:MM:SS` (optionally with a fraction) as used by `RelTime`; `None` for
/// `NOT_IMPLEMENTED` or anything else.
pub fn parse_rel_time(text: &str) -> Option<Duration> {
    let mut parts = text.trim().split(':');
    let (h, m, s) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let hours: u64 = h.parse().ok()?;
    let minutes: u64 = m.parse().ok()?;
    let seconds: f64 = s.parse().ok()?;
    if minutes >= 60 || !(0.0..60.0).contains(&seconds) {
        return None;
    }
    Some(Duration::from_secs(hours * 3600 + minutes * 60) + Duration::from_secs_f64(seconds))
}

impl TransportState {
    /// From `CurrentTransportState`.
    pub fn from_upnp(state: &str) -> Self {
        match state.trim() {
            "PLAYING" => Self::Playing,
            "TRANSITIONING" => Self::Transitioning,
            "PAUSED_PLAYBACK" => Self::Paused,
            "STOPPED" => Self::Stopped,
            "NO_MEDIA_PRESENT" => Self::NoMedia,
            other => Self::Other(other.to_owned()),
        }
    }
}

impl Source {
    /// Classifies the `CurrentURI` of `GetMediaInfo`.
    pub fn from_uri(uri: &str) -> Self {
        let uri = uri.trim();
        if uri.is_empty() {
            Self::None
        } else if uri.starts_with("x-rincon-queue:") {
            Self::Queue
        } else if let Some(rest) = uri.strip_prefix("x-sonos-vli:") {
            // x-sonos-vli:RINCON_…:2,spotify:<session>
            let app = rest
                .split_once(',')
                .and_then(|(_, tail)| tail.split(':').next())
                .unwrap_or_default();
            Self::App(app.to_owned())
        } else if uri.starts_with("x-sonos-htastream:") {
            Self::Tv
        } else if uri.starts_with("x-rincon-stream:") {
            Self::LineIn
        } else if let Some(coordinator) = uri.strip_prefix("x-rincon:") {
            Self::GroupMember(coordinator.to_owned())
        } else {
            Self::Stream
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZONE_GROUP_STATE: &str = include_str!("fixtures/zone_group_state.xml");

    fn values(reply: Reply) -> Vec<(String, String)> {
        match reply {
            Reply::Values(v) => v,
            fault => panic!("expected values, got {fault:?}"),
        }
    }

    fn reply(body: &str, action: &str) -> Vec<(String, String)> {
        values(soap_reply(body, action).unwrap())
    }

    #[test]
    fn topology_of_the_real_group() {
        let reply = reply(ZONE_GROUP_STATE, "GetZoneGroupState");
        let state = value(&reply, "ZoneGroupState").unwrap();
        assert!(state.starts_with("<ZoneGroupState><ZoneGroups><ZoneGroup "));
        let groups = zone_groups(state).unwrap();
        assert_eq!(groups.len(), 1);
        let group = &groups[0];
        assert_eq!(group.id, "RINCON_000E58A0000101400:2958202115");
        assert_eq!(group.coordinator.room, "One");
        assert_eq!(group.coordinator.host, "192.168.1.200:1400");
        assert_eq!(group.coordinator.uuid, "RINCON_000E58A0000101400");
        let rooms: Vec<_> = group.members.iter().map(|m| m.room.as_str()).collect();
        assert_eq!(rooms, ["Arc Ultra", "One"]);
        assert_eq!(group.members[0].host, "192.168.1.79:1400");
        assert_eq!(group.name(), "Arc Ultra + One");
    }

    #[test]
    fn topology_skips_hidden_members_satellites_and_bridges() {
        // Synthetic, in the format of the real reply: a home theatre with a
        // sub, a stereo pair, a bridge, and a group of one.
        let state = r#"<ZoneGroupState><ZoneGroups>
<ZoneGroup Coordinator="RINCON_A" ID="RINCON_A:1">
  <ZoneGroupMember UUID="RINCON_A" Location="http://10.0.0.2:1400/xml/device_description.xml" ZoneName="Salon">
    <Satellite UUID="RINCON_SUB" Location="http://10.0.0.3:1400/xml/device_description.xml" ZoneName="Salon" Invisible="1"/>
  </ZoneGroupMember>
  <ZoneGroupMember UUID="RINCON_B" Location="http://10.0.0.4:1400/xml/device_description.xml" ZoneName="Caf&#xE9; &amp; Bar"/>
  <ZoneGroupMember UUID="RINCON_B2" Location="http://10.0.0.5:1400/xml/device_description.xml" ZoneName="Caf&#xE9; &amp; Bar" Invisible="1"/>
</ZoneGroup>
<ZoneGroup Coordinator="RINCON_BRIDGE" ID="RINCON_BRIDGE:3">
  <ZoneGroupMember UUID="RINCON_BRIDGE" Location="http://10.0.0.6:1400/xml/device_description.xml" ZoneName="Bridge" IsZoneBridge="1"/>
</ZoneGroup>
<ZoneGroup Coordinator="RINCON_C" ID="RINCON_C:2">
  <ZoneGroupMember UUID="RINCON_C" Location="http://10.0.0.7:1400/xml/device_description.xml" ZoneName="Bureau"/>
</ZoneGroup>
</ZoneGroups><VanishedDevices></VanishedDevices></ZoneGroupState>"#;
        let groups = zone_groups(state).unwrap();
        let names: Vec<_> = groups.iter().map(Group::name).collect();
        assert_eq!(names, ["Bureau", "Café & Bar + Salon"]);
        let salon = &groups[1];
        assert_eq!(salon.coordinator.room, "Salon");
        assert_eq!(salon.coordinator.host, "10.0.0.2:1400");
        assert_eq!(salon.members.len(), 2);
    }

    #[test]
    fn group_name_lists_each_room_once() {
        let speaker = |uuid: &str, room: &str| Speaker {
            uuid: uuid.into(),
            room: room.into(),
            host: "10.0.0.1:1400".into(),
        };
        let group = Group {
            id: "g".into(),
            coordinator: speaker("A", "Cuisine"),
            members: vec![speaker("A", "Cuisine"), speaker("B", "Cuisine"), speaker("C", "Bureau")],
        };
        assert_eq!(group.name(), "Bureau + Cuisine");
    }

    #[test]
    fn transport_info() {
        let paused = reply(include_str!("fixtures/transport_info_paused.xml"), "GetTransportInfo");
        let state = value(&paused, "CurrentTransportState").unwrap();
        assert_eq!(TransportState::from_upnp(state), TransportState::Paused);
        assert!(!TransportState::from_upnp(state).is_playing());

        let stopped = reply(include_str!("fixtures/transport_info_stopped.xml"), "GetTransportInfo");
        let state = TransportState::from_upnp(value(&stopped, "CurrentTransportState").unwrap());
        assert_eq!(state, TransportState::Stopped);

        let playing = reply(include_str!("fixtures/transport_info_playing.xml"), "GetTransportInfo");
        let state = TransportState::from_upnp(value(&playing, "CurrentTransportState").unwrap());
        assert_eq!(state, TransportState::Playing);
        assert!(state.is_playing());
        assert!(TransportState::from_upnp("TRANSITIONING").is_playing());
        assert_eq!(TransportState::from_upnp("NO_MEDIA_PRESENT"), TransportState::NoMedia);
        assert_eq!(TransportState::from_upnp("WEIRD"), TransportState::Other("WEIRD".into()));
    }

    #[test]
    fn position_info_while_playing_spotify_connect() {
        let reply = reply(
            include_str!("fixtures/position_info_spotify_connect_playing.xml"),
            "GetPositionInfo",
        );
        let position = parse_rel_time(value(&reply, "RelTime").unwrap());
        assert_eq!(position, Some(Duration::from_secs(1)));
        assert_eq!(super::super::previous_action(position), super::super::Previous::PreviousTrack);
        // Title and artist anonymised; structure and escaping as captured.
        let track = didl_track(value(&reply, "TrackMetaData").unwrap()).unwrap();
        assert_eq!(track.title, "Main Theme: Part 1 - Live");
        assert_eq!(track.artist.as_deref(), Some("The Placeholders"));
        assert_eq!(track.uri.as_deref(), Some("spotify:track:0000000000000000000000"));
        assert_eq!(value(&reply, "TrackDuration"), Some("0:06:05"));
    }

    #[test]
    fn position_info_when_spotify_connect_is_paused() {
        // Spotify Connect paused before any playback reports neither position
        // nor metadata. Once it has played, a paused session keeps both, like
        // the playing reply (checked on the speakers, 28/11/2026).
        let reply = reply(
            include_str!("fixtures/position_info_spotify_connect_paused.xml"),
            "GetPositionInfo",
        );
        assert_eq!(value(&reply, "RelTime"), Some("NOT_IMPLEMENTED"));
        assert_eq!(parse_rel_time(value(&reply, "RelTime").unwrap()), None);
        assert_eq!(didl_track(value(&reply, "TrackMetaData").unwrap()), None);
    }

    #[test]
    fn rel_time() {
        assert_eq!(parse_rel_time("0:00:00"), Some(Duration::ZERO));
        assert_eq!(parse_rel_time("0:00:03"), Some(Duration::from_secs(3)));
        assert_eq!(parse_rel_time("0:03:25"), Some(Duration::from_secs(205)));
        assert_eq!(parse_rel_time("1:02:03"), Some(Duration::from_secs(3723)));
        assert_eq!(parse_rel_time("0:00:04.500"), Some(Duration::from_millis(4500)));
        for bad in ["NOT_IMPLEMENTED", "", "3:25", "0:61:00", "0:00:60", "a:b:c", "0:00:01:00"] {
            assert_eq!(parse_rel_time(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn didl_with_escaping() {
        // DIDL arrives escaped inside the SOAP value; once unescaped by the
        // SOAP parser, its own text is escaped once more.
        let soap = "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body>\
            <u:GetPositionInfoResponse xmlns:u=\"urn:schemas-upnp-org:service:AVTransport:1\">\
            <RelTime>0:00:01</RelTime><TrackMetaData>&lt;DIDL-Lite xmlns:dc=&quot;http://purl.org/dc/elements/1.1/&quot; \
            xmlns=&quot;urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/&quot;&gt;&lt;item id=&quot;-1&quot;&gt;\
            &lt;dc:title&gt;Mrs. Robinson &amp;amp; &amp;lt;Live&amp;gt; &amp;#233;t&amp;#xE9;&lt;/dc:title&gt;\
            &lt;dc:creator&gt;Simon &amp;amp; Garfunkel&lt;/dc:creator&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</TrackMetaData>\
            </u:GetPositionInfoResponse></s:Body></s:Envelope>";
        let reply = reply(soap, "GetPositionInfo");
        let track = didl_track(value(&reply, "TrackMetaData").unwrap()).unwrap();
        assert_eq!(track.title, "Mrs. Robinson & <Live> été");
        assert_eq!(track.artist.as_deref(), Some("Simon & Garfunkel"));
        assert_eq!(track.to_string(), "Mrs. Robinson & <Live> été – Simon & Garfunkel");
    }

    #[test]
    fn spotify_uri_from_res() {
        let connect = "x-sonos-spotify:spotify:track:6b6VMblT0uECqqifTi4o7H?sid=9&flags=0&sn=2";
        assert_eq!(spotify_uri(connect).as_deref(), Some("spotify:track:6b6VMblT0uECqqifTi4o7H"));
        let queued = "x-sonos-spotify:spotify%3atrack%3a6b6VMblT0uECqqifTi4o7H?sid=12&flags=8224&sn=1";
        assert_eq!(spotify_uri(queued).as_deref(), Some("spotify:track:6b6VMblT0uECqqifTi4o7H"));
        let episode = " x-sonos-spotify:spotify%3Aepisode%3A0abc?sid=9 ";
        assert_eq!(spotify_uri(episode).as_deref(), Some("spotify:episode:0abc"));
        for other in [
            "x-sonos-vli:RINCON_000E58A0000101400:2,spotify:0123456789abcdef0123456789abcdef",
            "x-sonosapi-stream:s1234?sid=254",
            "x-sonos-spotify:?sid=9",
            "x-sonos-spotify:spotify:?sid=9",
            "",
        ] {
            assert_eq!(spotify_uri(other), None, "{other:?}");
        }
        // In a DIDL item, next to the title.
        let didl = "<DIDL-Lite xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><item>\
            <res duration=\"0:06:05\">x-sonos-spotify:spotify:track:abc?sid=9&amp;flags=0</res>\
            <dc:title>Everflow</dc:title></item></DIDL-Lite>";
        assert_eq!(didl_track(didl).unwrap().uri.as_deref(), Some("spotify:track:abc"));
        let radio = "<DIDL-Lite xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><item>\
            <res>x-sonosapi-stream:s1234?sid=254</res><dc:title>Radio</dc:title></item></DIDL-Lite>";
        assert_eq!(didl_track(radio).unwrap().uri, None);
    }

    #[test]
    fn didl_without_artist_or_title() {
        let no_artist = "<DIDL-Lite xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><item>\
            <dc:title>Radio</dc:title><dc:creator></dc:creator></item></DIDL-Lite>";
        let track = didl_track(no_artist).unwrap();
        assert_eq!(track.artist, None);
        assert_eq!(track.to_string(), "Radio");
        let no_title = "<DIDL-Lite xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><item>\
            <dc:creator>Someone</dc:creator></item></DIDL-Lite>";
        assert_eq!(didl_track(no_title), None);
        assert_eq!(didl_track(""), None);
        assert_eq!(didl_track("NOT_IMPLEMENTED"), None);
        assert_eq!(didl_track("<DIDL-Lite><unclosed>"), None);
    }

    #[test]
    fn group_volume_replies() {
        let get = reply(include_str!("fixtures/group_volume.xml"), "GetGroupVolume");
        assert_eq!(value(&get, "CurrentVolume"), Some("24"));
        let set = reply(
            include_str!("fixtures/set_relative_group_volume.xml"),
            "SetRelativeGroupVolume",
        );
        assert_eq!(value(&set, "NewVolume"), Some("24"));
        let snapshot = reply(include_str!("fixtures/snapshot_group_volume.xml"), "SnapshotGroupVolume");
        assert!(snapshot.is_empty());
    }

    #[test]
    fn upnp_faults() {
        for (body, code) in [
            (include_str!("fixtures/fault_701_not_coordinator.xml"), 701),
            (include_str!("fixtures/fault_401_invalid_action.xml"), 401),
            (include_str!("fixtures/fault_402_invalid_args.xml"), 402),
        ] {
            assert_eq!(
                soap_reply(body, "SetRelativeGroupVolume").unwrap(),
                Reply::Fault {
                    code: Some(code),
                    description: None
                }
            );
        }
        let described = "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><s:Fault>\
            <faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail>\
            <UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode> 711 </errorCode>\
            <errorDescription>Illegal seek target</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>";
        assert_eq!(
            soap_reply(described, "Seek").unwrap(),
            Reply::Fault {
                code: Some(711),
                description: Some("Illegal seek target".into())
            }
        );
    }

    #[test]
    fn malformed_replies() {
        assert!(soap_reply("", "GetVolume").is_err());
        assert!(soap_reply("<html><body>Not found</body></html>", "GetVolume").is_err());
        assert!(soap_reply(include_str!("fixtures/group_volume.xml"), "GetVolume").is_err());
        let truncated = &include_str!("fixtures/group_volume.xml")[..200];
        assert!(soap_reply(truncated, "GetGroupVolume").is_err());
    }

    #[test]
    fn sources() {
        let media = reply(include_str!("fixtures/media_info_spotify_connect.xml"), "GetMediaInfo");
        let uri = value(&media, "CurrentURI").unwrap();
        assert_eq!(Source::from_uri(uri), Source::App("spotify".into()));
        assert!(Source::from_uri(uri).is_spotify_connect());

        let member = reply(include_str!("fixtures/media_info_member.xml"), "GetMediaInfo");
        let uri = value(&member, "CurrentURI").unwrap();
        assert_eq!(
            Source::from_uri(uri),
            Source::GroupMember("RINCON_000E58A0000101400".into())
        );

        // Formats documented by the spike (SPEC §9, step 0) and common Sonos URIs.
        assert_eq!(Source::from_uri("x-rincon-queue:RINCON_000E58A0000101400#0"), Source::Queue);
        assert_eq!(Source::from_uri("x-sonos-htastream:RINCON_000E58A0000201400:spdif"), Source::Tv);
        assert_eq!(Source::from_uri("x-rincon-stream:RINCON_000E58A0000101400"), Source::LineIn);
        assert_eq!(
            Source::from_uri("x-sonos-vli:RINCON_000E58A0000101400:1,airplay:abc"),
            Source::App("airplay".into())
        );
        assert_eq!(Source::from_uri("x-sonosapi-stream:s1234?sid=254"), Source::Stream);
        assert_eq!(Source::from_uri(""), Source::None);

        assert!(!Source::Tv.supports_transport());
        assert!(!Source::LineIn.supports_transport());
        assert!(Source::Queue.supports_transport());
        assert!(Source::App("spotify".into()).supports_transport());
        assert!(!Source::None.can_resume());
        assert!(!Source::Tv.can_resume());
        assert!(!Source::LineIn.can_resume());
        assert!(Source::Queue.can_resume());
        assert!(Source::Stream.can_resume());
        assert!(Source::App("spotify".into()).can_resume());
    }

    #[test]
    fn hosts() {
        assert_eq!(
            host_from_location("http://192.168.1.79:1400/xml/device_description.xml").as_deref(),
            Some("192.168.1.79:1400")
        );
        assert_eq!(host_from_location("http://10.0.0.2/desc.xml").as_deref(), Some("10.0.0.2:1400"));
        assert_eq!(host_from_location("https://10.0.0.2:1443/desc.xml"), None);
        assert_eq!(host_from_location("http:///x"), None);
        assert_eq!(normalize_host(" 192.168.1.20 ").as_deref(), Some("192.168.1.20:1400"));
        assert_eq!(normalize_host("192.168.1.20:1401").as_deref(), Some("192.168.1.20:1401"));
        assert_eq!(normalize_host("http://192.168.1.20/").as_deref(), Some("192.168.1.20:1400"));
        assert_eq!(normalize_host("  "), None);
    }
}
