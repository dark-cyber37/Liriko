//! Platform-independent part of "now playing": decide when to push track updates,
//! start the lyrics lookup on a new song, and keep album art in sync.

use crate::state::{ArtPayload, Shared, Track};
use crate::util;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const MAX_ART_TRIES: u32 = 8;

pub struct Publisher {
    last_emit: Instant,
    art_tries: u32,
}

impl Default for Publisher {
    fn default() -> Self {
        Self { last_emit: Instant::now() - Duration::from_secs(60), art_tries: 0 }
    }
}

impl Publisher {
    /// Feed the latest reading. Returns true when the caller should try to read album art now.
    pub fn update(&mut self, app: &AppHandle, sh: &Arc<Shared>, snapshot: Option<Track>) -> bool {
        let prev = sh.current_track();
        match (snapshot, prev) {
            (Some(t), prev) => {
                let changed = prev.as_ref().map_or(true, |p| p.id != t.id);
                let drift = prev.as_ref().map_or(true, |p| {
                    let predicted = p.elapsed_sec
                        + if p.playing { (t.sampled_at_ms - p.sampled_at_ms) as f64 / 1000.0 } else { 0.0 };
                    p.playing != t.playing || (predicted - t.elapsed_sec).abs() > 1.0
                });
                if changed || drift || self.last_emit.elapsed() > Duration::from_secs(5) {
                    *sh.track.lock().unwrap() = Some(t.clone());
                    let _ = app.emit("track", &t);
                    self.last_emit = Instant::now();
                }
                if changed {
                    self.art_tries = 0;
                    *sh.art.lock().unwrap() = None;
                    let _ = app.emit("art", ArtPayload { track_id: t.id.clone(), url: String::new() });
                    let (app2, sh2) = (app.clone(), sh.clone());
                    tauri::async_runtime::spawn(async move {
                        crate::lyrics::load(app2, sh2, t).await;
                    });
                }
                // Players often publish the cover a moment after the title: retry a few times.
                let have_art = sh.art.lock().unwrap().is_some();
                if !have_art && self.art_tries < MAX_ART_TRIES {
                    self.art_tries += 1;
                    return true;
                }
                false
            }
            (None, Some(mut p)) if p.playing => {
                p.elapsed_sec += (util::now_ms() - p.sampled_at_ms) as f64 / 1000.0;
                p.sampled_at_ms = util::now_ms();
                p.playing = false;
                *sh.track.lock().unwrap() = Some(p.clone());
                let _ = app.emit("track", &p);
                false
            }
            _ => false,
        }
    }
}

/// Store and broadcast album art (a data: URL or an https URL).
pub fn set_art(app: &AppHandle, sh: &Shared, track_id: &str, url: String) {
    if url.is_empty() {
        return;
    }
    let p = ArtPayload { track_id: track_id.to_string(), url };
    *sh.art.lock().unwrap() = Some(p.clone());
    let _ = app.emit("art", p);
}

/// Poll interval: quick while playing, relaxed otherwise.
pub fn poll_delay(sh: &Shared) -> Duration {
    let playing = sh.track.lock().unwrap().as_ref().map_or(false, |t| t.playing);
    let slow = sh.low_power();
    Duration::from_millis(match (playing, slow) {
        (true, false) => 400,
        (true, true) => 800,
        (false, false) => 1500,
        (false, true) => 3000,
    })
}
