//! Discord status: "Listening to <song>" with the artist or the current lyric line.
//! Talks to the Discord desktop app over its local pipe; does nothing when Discord isn't running.

use crate::state::Shared;
use discord_rich_presence::activity::{Activity, ActivityType, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Discord application "Liriko" (public id, not a secret). Its "liriko" art asset is the app icon.
/// Empty = feature off until an id is filled in.
pub const CLIENT_ID: &str = "1578791421131890842";

#[derive(PartialEq, Clone)]
struct Shown {
    details: String,
    state: String,
    start: i64,
    end: i64,
}

/// Current lyric line for the playing position (Latin first when the user reads that way).
fn current_line(sh: &Shared, elapsed: f64, latin: bool) -> Option<String> {
    let lyr = sh.lyrics.lock().unwrap();
    if lyr.status != "ok" || !lyr.synced {
        return None;
    }
    let e = elapsed - lyr.offset + 0.25;
    let line = lyr.lines.iter().rev().find(|l| l.t <= e)?;
    let text = if latin { line.roman.clone().unwrap_or_else(|| line.text.clone()) } else { line.text.clone() };
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn wanted(sh: &Shared) -> Option<Shown> {
    let (mode, latin) = {
        let s = sh.settings.lock().unwrap();
        (s.discord.clone(), s.latin_first)
    };
    if mode == "off" || CLIENT_ID.is_empty() {
        return None;
    }
    let t = sh.current_track()?;
    if !t.playing || t.title.is_empty() {
        return None; // paused or stopped: clear the status
    }
    let elapsed = t.elapsed_sec + (crate::util::now_ms() - t.sampled_at_ms) as f64 / 1000.0;
    let state = if mode == "lyrics" {
        current_line(sh, elapsed, latin).map(|l| format!("♪ {l}")).unwrap_or_else(|| format!("by {}", t.artist))
    } else {
        format!("by {}", t.artist)
    };
    let now = crate::util::now_ms();
    let start = now - (elapsed * 1000.0) as i64;
    let end = if t.duration_sec > 0.0 { start + (t.duration_sec * 1000.0) as i64 } else { 0 };
    // Discord shows at most 128 characters per field
    let cut = |s: String| s.chars().take(120).collect::<String>();
    Some(Shown { details: cut(t.title), state: cut(state), start: start / 1000 * 1000, end: end / 1000 * 1000 })
}

pub fn run(sh: Arc<Shared>) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut shown: Option<Shown> = None;
    let mut last_send = Instant::now() - Duration::from_secs(60);
    let mut last_try = Instant::now() - Duration::from_secs(60);
    loop {
        std::thread::sleep(Duration::from_secs(if sh.low_power() { 4 } else { 2 }));
        let want = wanted(&sh);

        // nothing to show: clear and disconnect
        let Some(w) = want else {
            if let Some(mut c) = client.take() {
                let _ = c.clear_activity();
                let _ = c.close();
            }
            shown = None;
            continue;
        };

        // connect (Discord may start later; retry every 30 s)
        if client.is_none() {
            if last_try.elapsed() < Duration::from_secs(30) {
                continue;
            }
            last_try = Instant::now();
            let mut c = DiscordIpcClient::new(CLIENT_ID);
            if c.connect().is_err() {
                continue;
            }
            client = Some(c);
            shown = None;
        }

        // Discord allows about 5 updates per 20 s: same song, small time drift -> skip
        let same_text = shown.as_ref().map_or(false, |s| s.details == w.details && s.state == w.state);
        let drift = shown.as_ref().map_or(i64::MAX, |s| (s.start - w.start).abs());
        if same_text && drift < 3000 {
            continue;
        }
        if last_send.elapsed() < Duration::from_secs(5) {
            continue;
        }

        let mut ts = Timestamps::new().start(w.start);
        if w.end > 0 {
            ts = ts.end(w.end);
        }
        let act = Activity::new()
            .activity_type(ActivityType::Listening)
            .details(w.details.clone())
            .state(w.state.clone())
            .timestamps(ts)
            .assets(Assets::new().large_image("liriko").large_text("Liriko"));
        let ok = client.as_mut().map_or(false, |c| c.set_activity(act).is_ok());
        last_send = Instant::now();
        if ok {
            shown = Some(w);
        } else {
            // Discord closed: drop the connection, reconnect later
            if let Some(mut c) = client.take() {
                let _ = c.close();
            }
        }
    }
}
