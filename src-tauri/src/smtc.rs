//! Reads "now playing" from Windows (System Media Transport Controls).
//! Same idea as lyrics-smtc-bridge.exe, but in-process.

use crate::state::{ArtPayload, Shared, Track};
use crate::util;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::core::Interface;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IInputStream};

const TICKS_PER_SEC: f64 = 10_000_000.0;
/// 100ns ticks between 1601-01-01 and 1970-01-01.
const EPOCH_DIFF_TICKS: i64 = 116_444_736_000_000_000;
const MAX_ART_TRIES: u32 = 8;

fn now_ticks() -> i64 {
    util::now_ms() * 10_000 + EPOCH_DIFF_TICKS
}

fn status_rank(s: Status) -> i32 {
    if s == Status::Playing {
        4
    } else if s == Status::Paused {
        3
    } else if s == Status::Stopped || s == Status::Changing {
        2
    } else {
        1
    }
}

fn read_session(s: &Session) -> windows::core::Result<Option<(i32, Track)>> {
    let source_app = s.SourceAppUserModelId()?.to_string_lossy();
    let status = s.GetPlaybackInfo()?.PlaybackStatus()?;
    let props = s.TryGetMediaPropertiesAsync()?.get()?;
    let raw_title = props.Title()?.to_string_lossy();
    if raw_title.trim().is_empty() {
        return Ok(None);
    }
    let raw_artist = props.Artist()?.to_string_lossy();
    let album = props.AlbumTitle()?.to_string_lossy();

    let tl = s.GetTimelineProperties()?;
    let start = tl.StartTime()?.Duration;
    let end = tl.EndTime()?.Duration;
    let pos = tl.Position()?.Duration as f64 / TICKS_PER_SEC;
    let duration = ((end - start).max(0)) as f64 / TICKS_PER_SEC;
    let last_update = tl.LastUpdatedTime()?.UniversalTime;

    let playing = status == Status::Playing;
    let mut elapsed = pos;
    if playing && last_update > 0 {
        let delta = (now_ticks() - last_update) as f64 / TICKS_PER_SEC;
        // Ignore nonsense timestamps (some apps never update them).
        if (0.0..3600.0).contains(&delta) {
            elapsed += delta;
        }
    }
    if duration > 0.0 {
        elapsed = elapsed.clamp(0.0, duration);
    }

    let browser = util::is_browser(&source_app);
    // Browser heuristic from the original bridge: skip things that are surely not songs.
    if browser && duration > 0.0 && !(30.0..=20.0 * 60.0).contains(&duration) {
        return Ok(None);
    }
    let (title, artist) = util::clean_track(&raw_title, &raw_artist, browser);
    let id = util::fnv_hex(&format!(
        "{}|{}|{}|{}",
        source_app.to_lowercase(),
        title.to_lowercase(),
        artist.to_lowercase(),
        album.to_lowercase()
    ));
    let key = util::song_key(&artist, &title);

    Ok(Some((
        status_rank(status),
        Track {
            id,
            key,
            title,
            artist,
            album,
            source_app,
            duration_sec: duration,
            elapsed_sec: elapsed,
            sampled_at_ms: util::now_ms(),
            playing,
        },
    )))
}

fn pick_best(mgr: &Manager) -> windows::core::Result<Option<(Track, Session)>> {
    let current_app = mgr
        .GetCurrentSession()
        .and_then(|s| s.SourceAppUserModelId())
        .map(|h| h.to_string_lossy())
        .unwrap_or_default();
    let mut best: Option<(i32, Track, Session)> = None;
    for s in mgr.GetSessions()? {
        if let Ok(Some((mut rank, t))) = read_session(&s) {
            rank *= 2;
            if t.source_app == current_app {
                rank += 1;
            }
            if best.as_ref().map_or(true, |(r, _, _)| rank > *r) {
                best = Some((rank, t, s));
            }
        }
    }
    Ok(best.map(|(_, t, s)| (t, s)))
}

/// Album art as a data: URL.
fn read_art(s: &Session) -> windows::core::Result<Option<String>> {
    let props = s.TryGetMediaPropertiesAsync()?.get()?;
    let thumb = props.Thumbnail()?;
    let stream = thumb.OpenReadAsync()?.get()?;
    let size = stream.Size()?;
    if size == 0 || size > 8_000_000 {
        return Ok(None);
    }
    let input: IInputStream = stream.cast()?;
    let reader = DataReader::CreateDataReader(&input)?;
    reader.LoadAsync(size as u32)?.get()?;
    let mut buf = vec![0u8; size as usize];
    reader.ReadBytes(&mut buf)?;
    let mime = util::sniff_image_mime(&buf)
        .map(String::from)
        .or_else(|| stream.ContentType().ok().map(|h| h.to_string_lossy()))
        .filter(|m| m.starts_with("image/"))
        .unwrap_or_else(|| "image/jpeg".into());
    Ok(Some(format!("data:{mime};base64,{}", util::base64(&buf))))
}

fn request_manager() -> windows::core::Result<Manager> {
    Manager::RequestAsync()?.get()
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
    let mgr = loop {
        match request_manager() {
            Ok(m) => break m,
            Err(_) => std::thread::sleep(Duration::from_secs(3)),
        }
    };

    let mut last_emit = Instant::now() - Duration::from_secs(60);
    let mut art_tries: u32 = 0;
    loop {
        let snapshot = pick_best(&mgr).ok().flatten();
        let prev = sh.current_track();

        match (snapshot, prev) {
            (Some((t, session)), prev) => {
                let changed = prev.as_ref().map_or(true, |p| p.id != t.id);
                let drift = prev.as_ref().map_or(true, |p| {
                    let predicted = p.elapsed_sec
                        + if p.playing { (t.sampled_at_ms - p.sampled_at_ms) as f64 / 1000.0 } else { 0.0 };
                    p.playing != t.playing || (predicted - t.elapsed_sec).abs() > 1.0
                });
                if changed || drift || last_emit.elapsed() > Duration::from_secs(5) {
                    *sh.track.lock().unwrap() = Some(t.clone());
                    let _ = app.emit("track", &t);
                    last_emit = Instant::now();
                }
                if changed {
                    art_tries = 0;
                    *sh.art.lock().unwrap() = None;
                    let _ = app.emit("art", ArtPayload { track_id: t.id.clone(), url: String::new() });
                    let (app2, sh2, t2) = (app.clone(), sh.clone(), t.clone());
                    tauri::async_runtime::spawn(async move {
                        crate::lyrics::load(app2, sh2, t2).await;
                    });
                }
                // Album art: players often publish the thumbnail a moment after the title.
                let have_art = sh.art.lock().unwrap().is_some();
                if !have_art && art_tries < MAX_ART_TRIES {
                    art_tries += 1;
                    if let Ok(Some(url)) = read_art(&session) {
                        let p = ArtPayload { track_id: t.id.clone(), url };
                        *sh.art.lock().unwrap() = Some(p.clone());
                        let _ = app.emit("art", p);
                    }
                }
            }
            (None, Some(mut p)) if p.playing => {
                p.elapsed_sec += (util::now_ms() - p.sampled_at_ms) as f64 / 1000.0;
                p.sampled_at_ms = util::now_ms();
                p.playing = false;
                *sh.track.lock().unwrap() = Some(p.clone());
                let _ = app.emit("track", &p);
            }
            _ => {}
        }

        let playing = sh.track.lock().unwrap().as_ref().map_or(false, |t| t.playing);
        std::thread::sleep(Duration::from_millis(if playing { 400 } else { 1500 }));
    }
}
