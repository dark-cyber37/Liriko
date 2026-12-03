//! macOS "now playing": asks Spotify and Apple Music through AppleScript.
//! macOS no longer lets third-party apps read the system-wide Now Playing info,
//! so these two players are supported. The first query triggers macOS's
//! "Liriko wants to control Spotify/Music" permission prompt.

use crate::state::{Shared, Track};
use crate::util;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tauri::AppHandle;

// One line per running player: app, title, artist, album, duration(s), position(s), state, artwork url
const SCRIPT: &str = r#"
set out to ""
set sep to (ASCII character 31)
if application "Spotify" is running then
  tell application "Spotify"
    if player state is not stopped then
      set t to current track
      set out to out & "Spotify" & sep & (name of t) & sep & (artist of t) & sep & (album of t) & sep & ((duration of t) / 1000) & sep & (player position) & sep & (player state as text) & sep & (artwork url of t) & linefeed
    end if
  end tell
end if
if application "Music" is running then
  tell application "Music"
    if player state is not stopped then
      set t to current track
      set out to out & "Music" & sep & (name of t) & sep & (artist of t) & sep & (album of t) & sep & (duration of t) & sep & (player position) & sep & (player state as text) & sep & "" & linefeed
    end if
  end tell
end if
return out
"#;

fn num(s: &str) -> f64 {
    // AppleScript formats numbers with the user's locale (12,5 in some regions)
    s.trim().replace(',', ".").parse().unwrap_or(0.0)
}

fn query() -> Vec<(Track, String)> {
    let Ok(out) = Command::new("osascript").arg("-e").arg(SCRIPT).output() else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut list = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\u{1f}').collect();
        if f.len() < 7 || f[1].trim().is_empty() {
            continue;
        }
        let (app, raw_title, raw_artist, album) = (f[0], f[1], f[2], f[3].to_string());
        let duration = num(f[4]);
        let position = num(f[5]);
        let playing = f[6].trim().eq_ignore_ascii_case("playing");
        let art = f.get(7).map(|s| s.trim().to_string()).unwrap_or_default();
        let (title, artist) = util::clean_track(raw_title, raw_artist, false);
        let id = util::fnv_hex(&format!(
            "{}|{}|{}|{}",
            app.to_lowercase(),
            title.to_lowercase(),
            artist.to_lowercase(),
            album.to_lowercase()
        ));
        let key = util::song_key(&artist, &title);
        list.push((
            Track {
                id,
                key,
                title,
                artist,
                album,
                source_app: app.to_string(),
                duration_sec: duration,
                elapsed_sec: if duration > 0.0 { position.clamp(0.0, duration) } else { position },
                sampled_at_ms: util::now_ms(),
                playing,
            },
            art,
        ));
    }
    // a playing player wins over a paused one
    list.sort_by_key(|(t, _)| !t.playing);
    list
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    let mut publisher = crate::playback::Publisher::default();
    loop {
        let best = query().into_iter().next();
        let art = best.as_ref().map(|(t, a)| (t.id.clone(), a.clone()));
        if publisher.update(&app, &sh, best.map(|(t, _)| t)) {
            if let Some((id, url)) = art {
                if url.starts_with("http") {
                    crate::playback::set_art(&app, &sh, &id, url);
                }
            }
        }
        // osascript is heavier than SMTC: poll a little slower
        std::thread::sleep(crate::playback::poll_delay(&sh).max(Duration::from_millis(700)));
    }
}
