//! Linux "now playing": reads every player that speaks MPRIS on the session D-Bus
//! (Spotify, Firefox, Chromium, VLC, mpv, Rhythmbox, ...).

use crate::state::{Shared, Track};
use crate::util;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedValue, Value};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const MAX_ART_BYTES: u64 = 8_000_000;

type Props = HashMap<String, OwnedValue>;

/// What one player reports, before cleaning up the title.
#[derive(Debug, Default, PartialEq)]
struct Reading {
    status: String,
    title: String,
    artist: String,
    album: String,
    art: String,
    duration: f64,
    /// None when the player doesn't report a position.
    position: Option<f64>,
}

fn plain<'a>(v: &'a Value<'a>) -> &'a Value<'a> {
    match v {
        Value::Value(inner) => plain(inner),
        v => v,
    }
}

/// Players disagree on number types (the spec says i64; some send u64, i32 or doubles).
fn number(v: &Value) -> Option<f64> {
    Some(match plain(v) {
        Value::I64(n) => *n as f64,
        Value::U64(n) => *n as f64,
        Value::I32(n) => *n as f64,
        Value::U32(n) => *n as f64,
        Value::F64(n) => *n,
        _ => return None,
    })
}

/// A string, or a list of strings joined with ", " (artists are a list).
fn text(v: &Value) -> String {
    match plain(v) {
        Value::Str(s) => s.to_string(),
        Value::Array(a) => a.iter().map(text).filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(", "),
        _ => String::new(),
    }
}

fn read_props(props: &Props) -> Reading {
    let mut r = Reading {
        status: props.get("PlaybackStatus").map(|v| text(v)).unwrap_or_default(),
        position: props.get("Position").and_then(|v| number(v)).map(|us| us / 1_000_000.0),
        ..Default::default()
    };
    if let Some(Value::Dict(meta)) = props.get("Metadata").map(|v| plain(v)) {
        for (k, v) in meta.iter() {
            match text(k).as_str() {
                "xesam:title" => r.title = text(v),
                "xesam:artist" => r.artist = text(v),
                "xesam:album" => r.album = text(v),
                "mpris:artUrl" => r.art = text(v),
                "mpris:length" => r.duration = number(v).unwrap_or(0.0).max(0.0) / 1_000_000.0,
                _ => {}
            }
        }
    }
    r
}

/// "org.mpris.MediaPlayer2.firefox.instance_1_42" -> "firefox"
fn app_name(bus: &str) -> String {
    let name = bus.strip_prefix(PREFIX).unwrap_or(bus);
    name.split(".instance").next().unwrap_or(name).to_string()
}

fn status_rank(s: &str) -> i32 {
    match s {
        "Playing" => 3,
        "Paused" => 2,
        _ => 1,
    }
}

/// Follows one player's position. Some players never update `Position` (or don't have it):
/// then the time is counted here, from the moment the song was first seen.
#[derive(Default)]
struct Clock {
    song: String,
    raw: Option<f64>,
    pos: f64,
    at_ms: i64,
    playing: bool,
}

impl Clock {
    fn update(&mut self, song: &str, raw: Option<f64>, playing: bool, now_ms: i64) -> f64 {
        if song != self.song {
            *self = Clock { song: song.to_string(), raw, pos: raw.unwrap_or(0.0), at_ms: now_ms, playing };
            return self.pos;
        }
        if raw.is_some() && raw != self.raw {
            self.pos = raw.unwrap_or(0.0);
        } else if self.playing {
            self.pos += (now_ms - self.at_ms).max(0) as f64 / 1000.0;
        }
        self.raw = raw;
        self.at_ms = now_ms;
        self.playing = playing;
        self.pos
    }
}

fn to_track(app: &str, r: &Reading, clock: &mut Clock, now_ms: i64) -> Option<Track> {
    if r.title.trim().is_empty() {
        return None;
    }
    let browser = util::is_browser(app);
    // same rule as on Windows: skip browser media that is surely not a song
    if browser && r.duration > 0.0 && !(30.0..=20.0 * 60.0).contains(&r.duration) {
        return None;
    }
    let (title, artist) = util::clean_track(&r.title, &r.artist, browser);
    let id = util::fnv_hex(&format!(
        "{}|{}|{}|{}",
        app.to_lowercase(),
        title.to_lowercase(),
        artist.to_lowercase(),
        r.album.to_lowercase()
    ));
    let playing = r.status == "Playing";
    let elapsed = clock.update(&id, r.position, playing, now_ms).max(0.0);
    Some(Track {
        key: util::song_key(&artist, &title),
        id,
        title,
        artist,
        album: r.album.clone(),
        source_app: app.to_string(),
        duration_sec: r.duration,
        elapsed_sec: if r.duration > 0.0 { elapsed.min(r.duration) } else { elapsed },
        sampled_at_ms: now_ms,
        playing,
    })
}

fn players(conn: &Connection) -> zbus::Result<Vec<String>> {
    let reply = conn.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "ListNames",
        &(),
    )?;
    let names: Vec<String> = reply.body().deserialize()?;
    Ok(names
        .into_iter()
        // playerctld only mirrors the other players
        .filter(|n| n.starts_with(PREFIX) && !n.ends_with(".playerctld"))
        .collect())
}

fn read_player(conn: &Connection, bus: &str) -> zbus::Result<Reading> {
    let reply = conn.call_method(
        Some(bus),
        PLAYER_PATH,
        Some("org.freedesktop.DBus.Properties"),
        "GetAll",
        &(PLAYER_IFACE,),
    )?;
    let props: Props = reply.body().deserialize()?;
    Ok(read_props(&props))
}

/// Cover art as something the overlay may load: https and data: URLs pass, local files
/// are read and inlined.
fn art_url(raw: &str) -> Option<String> {
    let raw = raw.trim();
    // old Spotify builds publish links that no longer resolve
    if let Some(id) = raw.strip_prefix("https://open.spotify.com/image/") {
        return Some(format!("https://i.scdn.co/image/{id}"));
    }
    if raw.starts_with("https://") || raw.starts_with("data:image/") {
        return Some(raw.to_string());
    }
    let path = tauri::Url::parse(raw).ok().filter(|u| u.scheme() == "file")?.to_file_path().ok()?;
    let size = std::fs::metadata(&path).ok()?.len();
    if size == 0 || size > MAX_ART_BYTES {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let mime = util::sniff_image_mime(&bytes)?;
    Some(format!("data:{mime};base64,{}", util::base64(&bytes)))
}

fn connect() -> zbus::Result<Connection> {
    // a frozen player must not stop the lyrics of the others
    Builder::session()?.method_timeout(Duration::from_millis(800)).build()
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    let mut publisher = crate::playback::Publisher::default();
    let mut clocks: HashMap<String, Clock> = HashMap::new();
    let mut reported = false;
    loop {
        let conn = match connect() {
            Ok(c) => c,
            Err(e) => {
                if !reported {
                    reported = true;
                    crate::log::write("MPRIS", &format!("no session D-Bus, can't see what's playing: {e}"));
                }
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
        };
        while let Ok(names) = players(&conn) {
            clocks.retain(|bus, _| names.contains(bus));
            let last_app = sh.current_track().map(|t| t.source_app).unwrap_or_default();
            let mut best: Option<(i32, Track, String)> = None;
            for bus in &names {
                let Ok(r) = read_player(&conn, bus) else { continue };
                let name = app_name(bus);
                let clock = clocks.entry(bus.clone()).or_default();
                let Some(t) = to_track(&name, &r, clock, util::now_ms()) else { continue };
                // playing beats paused; on a tie stay with the player already shown
                let rank = status_rank(&r.status) * 2 + i32::from(name == last_app);
                if best.as_ref().is_none_or(|(b, _, _)| rank > *b) {
                    best = Some((rank, t, r.art));
                }
            }
            let art = best.as_ref().map(|(_, t, a)| (t.id.clone(), a.clone()));
            if publisher.update(&app, &sh, best.map(|(_, t, _)| t)) {
                if let Some((id, url)) = art.and_then(|(id, raw)| art_url(&raw).map(|u| (id, u))) {
                    crate::playback::set_art(&app, &sh, &id, url);
                }
            }
            std::thread::sleep(crate::playback::poll_delay(&sh));
        }
        std::thread::sleep(Duration::from_secs(1)); // bus went away: reconnect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(v: Value<'_>) -> OwnedValue {
        v.try_to_owned().unwrap()
    }

    fn props(length: Value<'static>, artist: Value<'static>) -> Props {
        let meta: HashMap<String, Value> = HashMap::from([
            ("xesam:title".to_string(), Value::from("Yoru ni Kakeru")),
            ("xesam:artist".to_string(), artist),
            ("xesam:album".to_string(), Value::from("The Book")),
            ("mpris:length".to_string(), length),
        ]);
        HashMap::from([
            ("PlaybackStatus".to_string(), owned(Value::from("Playing"))),
            ("Position".to_string(), owned(Value::from(12_500_000i64))),
            ("Metadata".to_string(), owned(Value::from(meta))),
        ])
    }

    #[test]
    fn reads_metadata_whatever_the_number_type() {
        for length in [Value::from(261_000_000i64), Value::from(261_000_000u64), Value::from(261_000_000f64)] {
            let r = read_props(&props(length, Value::from(vec!["YOASOBI", "Ayase"])));
            assert_eq!(r.title, "Yoru ni Kakeru");
            assert_eq!(r.artist, "YOASOBI, Ayase");
            assert_eq!(r.album, "The Book");
            assert_eq!(r.duration, 261.0);
            assert_eq!(r.position, Some(12.5));
            assert_eq!(r.status, "Playing");
        }
        // some players send the artist as plain text
        assert_eq!(read_props(&props(Value::from(1i64), Value::from("YOASOBI"))).artist, "YOASOBI");
    }

    #[test]
    fn empty_player_is_no_track() {
        assert!(to_track("spotify", &read_props(&Props::new()), &mut Clock::default(), 0).is_none());
    }

    #[test]
    fn bus_names_become_app_names() {
        assert_eq!(app_name("org.mpris.MediaPlayer2.spotify"), "spotify");
        assert_eq!(app_name("org.mpris.MediaPlayer2.firefox.instance_1_42"), "firefox");
        assert_eq!(app_name("org.mpris.MediaPlayer2.chromium.instance4242"), "chromium");
        assert!(util::is_browser("chromium"));
    }

    #[test]
    fn clock_trusts_players_that_report_and_counts_for_those_that_do_not() {
        // a player that reports: its value is used as is
        let mut c = Clock::default();
        assert_eq!(c.update("a", Some(5.0), true, 0), 5.0);
        assert_eq!(c.update("a", Some(5.5), true, 500), 5.5);
        assert_eq!(c.update("a", Some(90.0), true, 1000), 90.0, "seek");
        // stuck at 0 (or missing): count from when the song started
        for raw in [Some(0.0), None] {
            let mut c = Clock::default();
            c.update("a", raw, true, 0);
            assert_eq!(c.update("a", raw, true, 3000), 3.0);
            assert_eq!(c.update("a", raw, false, 4000), 4.0, "paused just now");
            assert_eq!(c.update("a", raw, false, 9000), 4.0, "stays put while paused");
            assert_eq!(c.update("a", raw, true, 10_000), 4.0);
            assert_eq!(c.update("a", raw, true, 11_000), 5.0);
            assert_eq!(c.update("b", raw, true, 12_000), 0.0, "next song starts over");
        }
    }

    #[test]
    fn local_covers_are_inlined() {
        let f = std::env::temp_dir().join(format!("liriko cover {}.png", std::process::id()));
        std::fs::write(&f, [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
        let url = tauri::Url::from_file_path(&f).unwrap();
        assert!(art_url(url.as_str()).unwrap().starts_with("data:image/png;base64,"));
        let _ = std::fs::remove_file(&f);
        assert_eq!(art_url(url.as_str()), None);
        assert_eq!(art_url("http://example.com/a.png"), None, "blocked by the CSP anyway");
        assert_eq!(art_url("https://open.spotify.com/image/abc").as_deref(), Some("https://i.scdn.co/image/abc"));
    }
}
