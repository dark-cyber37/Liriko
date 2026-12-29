//! Musixmatch desktop API (same anonymous-token flow the original lyrics-server uses).

use crate::enrich::Fail;
use crate::state::{Candidate, Shared, Track};
use crate::util;
use serde_json::Value;

const BASE: &str = "https://apic-desktop.musixmatch.com/ws/1.1/";
const APP_ID: &str = "web-desktop-app-v1.0";
const TOKEN_TTL_MS: i64 = 60_000;

fn remember_cookie(sh: &Shared, resp: &reqwest::Response) {
    if let Some(v) = resp.headers().get("set-cookie").and_then(|v| v.to_str().ok()) {
        if let Some(pair) = v.split(';').next() {
            if !pair.trim().is_empty() {
                sh.mxm.lock().unwrap().cookie = pair.trim().to_string();
            }
        }
    }
}

fn cookie(sh: &Shared) -> String {
    sh.mxm.lock().unwrap().cookie.clone()
}

async fn token(sh: &Shared) -> Result<String, Fail> {
    {
        let s = sh.mxm.lock().unwrap();
        if !s.token.is_empty() && s.expires_ms > util::now_ms() {
            return Ok(s.token.clone());
        }
    }
    let resp = sh
        .http
        .get(format!("{BASE}token.get"))
        .query(&[("app_id", APP_ID)])
        .header("Accept", "application/json")
        .header("authority", "apic-desktop.musixmatch.com")
        .header("Cookie", cookie(sh))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .map_err(|_| Fail::Offline)?;
    remember_cookie(sh, &resp);
    if !resp.status().is_success() {
        return Err(Fail::Refused);
    }
    let v: Value = resp.json().await.map_err(|_| Fail::Refused)?;
    let tok = v["message"]["body"]["user_token"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("UpgradeOnly"))
        .ok_or(Fail::Refused)?
        .to_string();
    let mut s = sh.mxm.lock().unwrap();
    s.token = tok.clone();
    s.expires_ms = util::now_ms() + TOKEN_TTL_MS;
    Ok(tok)
}

fn sanitize_plain(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let cut = s
        .find("******* This Lyrics is NOT for Commercial use *******")
        .map(|i| &s[..i])
        .unwrap_or(&s);
    cut.trim().to_string()
}

pub async fn fetch(sh: &Shared, t: &Track, want_richsync: bool) -> Result<Option<Candidate>, Fail> {
    let tok = token(sh).await?;
    let dur = (t.duration_sec.round() as i64).to_string();
    let mut q: Vec<(&str, &str)> = vec![
        ("app_id", APP_ID),
        ("format", "json"),
        ("usertoken", tok.as_str()),
        ("q_track", t.title.as_str()),
        ("q_artist", t.artist.as_str()),
        ("namespace", "lyrics_richsynched"),
        ("subtitle_format", "lrc"),
    ];
    if !t.album.is_empty() {
        q.push(("q_album", t.album.as_str()));
    }
    if t.duration_sec > 0.0 {
        q.push(("q_duration", dur.as_str()));
    }
    let resp = sh
        .http
        .get(format!("{BASE}macro.subtitles.get"))
        .query(&q)
        .header("Accept", "application/json")
        .header("authority", "apic-desktop.musixmatch.com")
        .header("Cookie", cookie(sh))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .map_err(|_| Fail::Offline)?;
    remember_cookie(sh, &resp);
    if resp.status().as_u16() == 401 {
        let mut s = sh.mxm.lock().unwrap();
        s.token.clear();
        s.expires_ms = 0;
        return Err(Fail::Refused);
    }
    if !resp.status().is_success() {
        return Err(Fail::Refused);
    }
    let v: Value = resp.json().await.map_err(|_| Fail::Refused)?;
    let calls = &v["message"]["body"]["macro_calls"];
    let track = &calls["matcher.track.get"]["message"]["body"]["track"];
    let name = track["track_name"].as_str().unwrap_or("");
    let artist = track["artist_name"].as_str().unwrap_or("");
    let length = track["track_length"].as_f64().unwrap_or(0.0);
    if !util::title_match(&t.title, name)
        || (!t.artist.is_empty() && !util::artist_match(&t.artist, artist))
        || !util::duration_match(t.duration_sec, length)
    {
        return Ok(None);
    }
    let synced = calls["track.subtitles.get"]["message"]["body"]["subtitle_list"][0]["subtitle"]["subtitle_body"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let plain = calls["track.lyrics.get"]["message"]["body"]["lyrics"]["lyrics_body"]
        .as_str()
        .map(sanitize_plain)
        .filter(|s| !s.is_empty());
    let mut richsync = None;
    if want_richsync && track["has_richsync"].as_i64().unwrap_or(0) == 1 {
        if let Some(id) = track["commontrack_id"].as_i64() {
            richsync = fetch_richsync(sh, &tok, id, length).await;
        }
    }
    if synced.is_none() && plain.is_none() && richsync.is_none() {
        return Ok(None);
    }
    Ok(Some(Candidate {
        provider: "musixmatch".into(),
        label: format!("{name} — {artist}"),
        synced,
        plain,
        richsync,
        duration: length,
        instrumental: false,
    }))
}

/// Word-by-word timings ("richsync"). Returns the raw JSON body.
async fn fetch_richsync(sh: &Shared, tok: &str, commontrack_id: i64, length: f64) -> Option<String> {
    let id = commontrack_id.to_string();
    let len = (length.round() as i64).to_string();
    let resp = sh
        .http
        .get(format!("{BASE}track.richsync.get"))
        .query(&[
            ("app_id", APP_ID),
            ("format", "json"),
            ("usertoken", tok),
            ("commontrack_id", id.as_str()),
            ("f_subtitle_length", len.as_str()),
            ("q_duration", len.as_str()),
        ])
        .header("Accept", "application/json")
        .header("authority", "apic-desktop.musixmatch.com")
        .header("Cookie", cookie(sh))
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .ok()?;
    remember_cookie(sh, &resp);
    if !resp.status().is_success() {
        return None;
    }
    let v: Value = resp.json().await.ok()?;
    v["message"]["body"]["richsync"]["richsync_body"]
        .as_str()
        .map(str::trim)
        .filter(|s| s.starts_with('['))
        .map(String::from)
}
