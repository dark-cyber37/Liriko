//! Lyrics lookup: disk cache -> LRCLib -> Musixmatch (only when LRCLib has nothing synced).

use crate::state::{Candidate, Line, LyricsPayload, Shared, Track, Word};
use crate::util;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

const UA: &str = "Liriko/0.1 (personal floating lyrics overlay)";

fn cand_from_lrclib(v: &Value) -> Option<Candidate> {
    let synced = v["syncedLyrics"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let plain = v["plainLyrics"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
    let instrumental = v["instrumental"].as_bool() == Some(true);
    if synced.is_none() && plain.is_none() && !instrumental {
        return None;
    }
    Some(Candidate {
        provider: "lrclib".into(),
        label: format!(
            "{} — {}",
            v["trackName"].as_str().unwrap_or("?"),
            v["artistName"].as_str().unwrap_or("?")
        ),
        synced,
        plain,
        richsync: None,
        duration: v["duration"].as_f64().unwrap_or(0.0),
        instrumental,
    })
}

async fn get_json(http: &reqwest::Client, url: &str, query: &[(&str, &str)]) -> Option<Value> {
    let resp = http.get(url).query(query).header("User-Agent", UA).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<Value>().await.ok()
}

pub async fn lrclib(http: &reqwest::Client, t: &Track) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();

    // 1) exact match endpoint
    if t.duration_sec > 0.0 && !t.artist.is_empty() {
        let dur = (t.duration_sec.round() as i64).to_string();
        let q = [
            ("artist_name", t.artist.as_str()),
            ("track_name", t.title.as_str()),
            ("album_name", t.album.as_str()),
            ("duration", dur.as_str()),
        ];
        if let Some(v) = get_json(http, "https://lrclib.net/api/get", &q).await {
            if let Some(c) = cand_from_lrclib(&v) {
                out.push(c);
            }
        }
    }

    // 2) search endpoint(s)
    let mut results: Vec<Value> = Vec::new();
    let q1 = [("track_name", t.title.as_str()), ("artist_name", t.artist.as_str())];
    if let Some(Value::Array(a)) = get_json(http, "https://lrclib.net/api/search", &q1).await {
        results.extend(a);
    }
    if results.is_empty() {
        let both = format!("{} {}", t.artist, t.title);
        let q2 = [("q", both.trim())];
        if let Some(Value::Array(a)) = get_json(http, "https://lrclib.net/api/search", &q2).await {
            results.extend(a);
        }
    }
    for v in results {
        let title = v["trackName"].as_str().unwrap_or("");
        let artist = v["artistName"].as_str().unwrap_or("");
        let dur = v["duration"].as_f64().unwrap_or(0.0);
        if !util::title_match(&t.title, title) {
            continue;
        }
        if !t.artist.is_empty() && !util::artist_match(&t.artist, artist) {
            continue;
        }
        if !util::duration_match(t.duration_sec, dur) {
            continue;
        }
        if let Some(c) = cand_from_lrclib(&v) {
            let dup = out.iter().any(|o| o.synced == c.synced && o.plain == c.plain);
            if !dup {
                out.push(c);
            }
        }
    }

    let target = t.duration_sec;
    out.sort_by(|a, b| {
        let sa = a.synced.is_some() as i32;
        let sb = b.synced.is_some() as i32;
        sb.cmp(&sa).then_with(|| {
            let da = if target > 0.0 && a.duration > 0.0 { (a.duration - target).abs() } else { 99.0 };
            let db = if target > 0.0 && b.duration > 0.0 { (b.duration - target).abs() } else { 99.0 };
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    out.truncate(8);
    out
}

/// Parse LRC: "[mm:ss.xx]text", multiple time tags allowed, metadata tags skipped.
/// Enhanced LRC word tags ("<mm:ss.xx>word") become word timings.
pub fn parse_lrc(src: &str) -> Vec<(f64, String, Option<Vec<Word>>)> {
    let mut out = Vec::new();
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            if let Some(t) = parse_time(tag) {
                times.push(t);
            }
            rest = &rest[end + 1..];
        }
        if times.is_empty() {
            continue;
        }
        let (text, words) = parse_word_tags(rest);
        for t in times {
            out.push((t, text.clone(), words.clone()));
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn parse_word_tags(s: &str) -> (String, Option<Vec<Word>>) {
    let mut text = String::new();
    let mut words: Vec<Word> = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        if rest.starts_with('<') {
            if let Some(end) = rest.find('>') {
                if let Some(t) = parse_time(&rest[1..end]) {
                    words.push(Word { t, text: String::new() });
                }
                rest = &rest[end + 1..];
                continue;
            }
        }
        let next = rest.find('<').filter(|&i| i > 0).unwrap_or(rest.len());
        let chunk = &rest[..next];
        text.push_str(chunk);
        if let Some(w) = words.last_mut() {
            w.text.push_str(chunk);
        }
        rest = &rest[next..];
    }
    words.retain(|w| !w.text.is_empty());
    let text = text.trim().to_string();
    if words.len() >= 2 {
        if let Some(w) = words.first_mut() {
            w.text = w.text.trim_start().to_string();
        }
        (text, Some(words))
    } else {
        (text, None)
    }
}

fn parse_time(tag: &str) -> Option<f64> {
    let (m, s) = tag.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    let s: f64 = s.trim().replace(':', ".").parse().ok()?;
    Some(m * 60.0 + s)
}

fn lines_from_richsync(body: &str) -> Vec<Line> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(body) else { return Vec::new() };
    let mut out = Vec::new();
    for it in items {
        let ts = it["ts"].as_f64().unwrap_or(-1.0);
        if ts < 0.0 {
            continue;
        }
        let words: Vec<Word> = it["l"]
            .as_array()
            .map(|l| {
                l.iter()
                    .filter_map(|w| {
                        let c = w["c"].as_str()?;
                        Some(Word { t: ts + w["o"].as_f64().unwrap_or(0.0), text: c.to_string() })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let text = it["x"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| words.iter().map(|w| w.text.as_str()).collect::<String>());
        out.push(Line {
            t: ts,
            text: text.trim().to_string(),
            roman: None,
            trans: None,
            words: if words.is_empty() { None } else { Some(words) },
        });
    }
    out
}

fn build_lines(c: &Candidate) -> (bool, Vec<Line>) {
    if let Some(r) = &c.richsync {
        let lines = lines_from_richsync(r);
        if !lines.is_empty() {
            return (true, lines);
        }
    }
    if let Some(s) = &c.synced {
        let lines: Vec<Line> = parse_lrc(s)
            .into_iter()
            .map(|(t, text, words)| Line { t, text, roman: None, trans: None, words })
            .collect();
        if !lines.is_empty() {
            return (true, lines);
        }
    }
    if c.instrumental && c.plain.is_none() {
        return (false, vec![Line { t: -1.0, text: "♪ Instrumental ♪".into(), ..Default::default() }]);
    }
    let lines = c
        .plain
        .as_deref()
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| Line { t: -1.0, text: l.to_string(), ..Default::default() })
        .collect();
    (false, lines)
}

pub fn emit_lyrics(app: &AppHandle, sh: &Shared, p: LyricsPayload) {
    *sh.lyrics.lock().unwrap() = p.clone();
    let _ = app.emit("lyrics", p);
    crate::refresh_tray(app, sh);
}

fn cache_path(sh: &Shared, t: &Track) -> std::path::PathBuf {
    sh.data_dir.join("cache").join(format!("{}.json", t.key))
}

pub async fn load(app: AppHandle, sh: Arc<Shared>, t: Track) {
    emit_lyrics(
        &app,
        &sh,
        LyricsPayload { track_id: t.id.clone(), status: "loading".into(), ..Default::default() },
    );

    let path = cache_path(&sh, &t);
    let mut cands: Vec<Candidate> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    if cands.is_empty() {
        cands = lrclib(&sh.http, &t).await;
        let (karaoke, mxm) = {
            let s = sh.settings.lock().unwrap();
            (s.karaoke, s.musixmatch)
        };
        let has_synced = cands.iter().any(|c| c.synced.is_some());
        // Musixmatch (opt-in): fallback when LRCLib has nothing synced, or for word timings (karaoke).
        if mxm && (!has_synced || karaoke) {
            if let Some(m) = crate::musixmatch::fetch(&sh, &t, karaoke).await {
                if m.richsync.is_some() || !has_synced {
                    cands.insert(0, m);
                } else {
                    cands.push(m);
                }
            }
        }
        if !cands.is_empty() {
            if let Ok(s) = serde_json::to_string(&cands) {
                let _ = std::fs::write(&path, s);
            }
        }
    }

    if sh.current_track_id().as_deref() != Some(t.id.as_str()) {
        return; // song changed while we were searching
    }
    {
        let mut g = sh.candidates.lock().unwrap();
        g.track_id = t.id.clone();
        g.list = cands;
        g.index = 0;
    }
    apply_candidate(app, sh, t.id, 0).await;
}

pub async fn apply_candidate(app: AppHandle, sh: Arc<Shared>, track_id: String, idx: usize) {
    let picked = {
        let g = sh.candidates.lock().unwrap();
        if g.track_id != track_id {
            return;
        }
        g.list.get(idx).cloned().map(|c| (c, g.list.len()))
    };
    let Some((cand, count)) = picked else {
        emit_lyrics(
            &app,
            &sh,
            LyricsPayload { track_id, status: "none".into(), ..Default::default() },
        );
        return;
    };

    let (synced, lines) = build_lines(&cand);
    let mut payload = LyricsPayload {
        track_id: track_id.clone(),
        status: if lines.is_empty() { "none".into() } else { "ok".into() },
        provider: cand.provider.clone(),
        label: cand.label.clone(),
        lang: None,
        synced,
        lines,
        candidate_index: idx,
        candidate_count: count,
        offset: sh.current_track().filter(|t| t.id == track_id).map(|t| sh.offset_for(&t.key)).unwrap_or(0.0),
    };
    emit_lyrics(&app, &sh, payload.clone());

    let settings = sh.settings.lock().unwrap().clone();
    if payload.lines.is_empty() || !(settings.romanize || settings.translate || settings.latin_first) {
        return;
    }
    let need_roman = settings.romanize || settings.latin_first;
    let texts: Vec<String> = payload.lines.iter().map(|l| l.text.clone()).collect();
    let key = sh.current_track().filter(|t| t.id == track_id).map(|t| t.key);
    let memo_path = key.as_ref().map(|k| sh.data_dir.join("cache").join(format!("{k}.enrich.json")));
    let mut memos: Vec<crate::enrich::Memo> = memo_path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let sig = crate::enrich::signature(&texts);
    let prior = memos.iter().find(|m| m.sig == sig).cloned();

    // Saved result first: shows instantly, no network.
    if let Some(m) = &prior {
        if !show_memo(&app, &sh, &track_id, idx, &mut payload, m, &settings) {
            return;
        }
    }

    // Google off: offline romanization only, nothing leaves the PC. A saved result
    // (from when Google was on) keeps its lines; offline fills the ones it lacks.
    if !settings.google {
        if need_roman {
            let mut shown = crate::enrich::offline(&texts);
            if let Some(m) = &prior {
                for (slot, saved) in shown.roman.iter_mut().zip(&m.roman) {
                    if saved.is_some() {
                        *slot = saved.clone();
                    }
                }
                shown.lang = m.lang.clone().or(shown.lang);
            }
            if shown.roman.iter().any(|r| r.is_some()) {
                show_memo(&app, &sh, &track_id, idx, &mut payload, &shown, &settings);
            }
        }
        return;
    }

    if let Some(m) = &prior {
        // complete, or tried less than 5 minutes ago (don't hammer a rate-limited Google)
        if m.complete(need_roman) || util::now_ms() - m.at_ms < 5 * 60 * 1000 {
            return;
        }
    }

    if prior.is_none() && need_roman {
        let quick = crate::enrich::offline(&texts);
        if quick.roman.iter().any(|r| r.is_some()) && !show_memo(&app, &sh, &track_id, idx, &mut payload, &quick, &settings) {
            return;
        }
    }
    let memo = crate::enrich::run(&sh.http, &texts, need_roman, prior.as_ref()).await;
    if let Some(p) = &memo_path {
        memos.retain(|m| m.sig != sig);
        memos.insert(0, memo.clone());
        memos.truncate(4);
        if let Ok(s) = serde_json::to_string(&memos) {
            let _ = std::fs::write(p, s);
        }
    }
    show_memo(&app, &sh, &track_id, idx, &mut payload, &memo, &settings);
}

/// Put a memo's romanization/translation on the lines and show them, if this match is
/// still on screen. Returns false when the song or match changed meanwhile.
fn show_memo(
    app: &AppHandle,
    sh: &Shared,
    track_id: &str,
    idx: usize,
    payload: &mut LyricsPayload,
    m: &crate::enrich::Memo,
    s: &crate::state::Settings,
) -> bool {
    let offset = {
        let cur = sh.lyrics.lock().unwrap();
        if cur.track_id != track_id || cur.candidate_index != idx {
            return false;
        }
        cur.offset // keep any timing change made while we were fetching
    };
    let lang = m.lang.clone().unwrap_or_default();
    let want_trans = s.translate
        && s.google
        && !lang.is_empty()
        && lang != "en"
        && !s.excluded_langs.iter().any(|e| e.eq_ignore_ascii_case(&lang));
    let want_roman = s.romanize || s.latin_first;
    for (i, line) in payload.lines.iter_mut().enumerate() {
        line.roman = if want_roman { m.roman.get(i).cloned().flatten() } else { None };
        line.trans = if want_trans { m.trans.get(i).cloned().flatten() } else { None };
    }
    payload.lang = m.lang.clone();
    payload.offset = offset;
    emit_lyrics(app, sh, payload.clone());
    true
}

/// Cycle to the next lyrics match for the current song ("wrong lyrics" button).
pub fn next_candidate(app: &AppHandle, sh: &Arc<Shared>) {
    let next = {
        let mut g = sh.candidates.lock().unwrap();
        if g.list.len() < 2 {
            return;
        }
        g.index = (g.index + 1) % g.list.len();
        let c = &g.list[g.index];
        let _ = app.emit("toast", format!("Lyrics match {}/{} · {}", g.index + 1, g.list.len(), c.label));
        (g.track_id.clone(), g.index)
    };
    let (app, sh) = (app.clone(), sh.clone());
    tauri::async_runtime::spawn(async move { apply_candidate(app, sh, next.0, next.1).await });
}

/// Re-run romanize/translate for whatever is showing (after a settings change).
pub fn refresh_current(app: &AppHandle, sh: &Arc<Shared>) {
    let cur = {
        let g = sh.candidates.lock().unwrap();
        (g.track_id.clone(), g.index)
    };
    if cur.0.is_empty() {
        return;
    }
    let (app, sh) = (app.clone(), sh.clone());
    tauri::async_runtime::spawn(async move { apply_candidate(app, sh, cur.0, cur.1).await });
}

/// Store a timing offset for a song and push it to the UI.
fn set_offset(app: &AppHandle, sh: &Arc<Shared>, t: &Track, value: f64) {
    {
        let mut map = sh.offsets.lock().unwrap();
        if value == 0.0 {
            map.remove(&t.key);
        } else {
            map.insert(t.key.clone(), value);
        }
    }
    sh.save_offsets();
    let payload = {
        let mut l = sh.lyrics.lock().unwrap();
        if l.track_id == t.id {
            l.offset = value;
            Some(l.clone())
        } else {
            None
        }
    };
    if let Some(p) = payload {
        let _ = app.emit("lyrics", p);
    }
}

/// Shift lyrics timing for the current song. `delta == 0.0` resets.
pub fn nudge_offset(app: &AppHandle, sh: &Arc<Shared>, delta: f64) {
    let Some(t) = sh.current_track() else { return };
    let value = if delta == 0.0 {
        0.0
    } else {
        ((sh.offset_for(&t.key) + delta) * 100.0).round() / 100.0
    };
    set_offset(app, sh, &t, value);
    let _ = app.emit("toast", format!("Lyrics offset {:+.2} s", value));
}

/// "Tap to sync": the user taps right when a line starts being sung.
/// The nearest line is lined up with this moment.
pub fn tap_sync(app: &AppHandle, sh: &Arc<Shared>) {
    let Some(t) = sh.current_track() else { return };
    let raw = t.elapsed_sec
        + if t.playing { (util::now_ms() - t.sampled_at_ms) as f64 / 1000.0 } else { 0.0 };
    let best = {
        let l = sh.lyrics.lock().unwrap();
        if l.track_id != t.id || !l.synced {
            None
        } else {
            l.lines
                .iter()
                .filter(|x| !x.text.is_empty())
                .map(|x| (x.t, x.text.clone()))
                .min_by(|a, b| {
                    (a.0 - raw).abs().partial_cmp(&(b.0 - raw).abs()).unwrap_or(std::cmp::Ordering::Equal)
                })
        }
    };
    let Some((line_t, text)) = best else {
        let _ = app.emit("toast", "Tap sync needs synced lyrics");
        return;
    };
    if (line_t - raw).abs() > 8.0 {
        let _ = app.emit("toast", "No line near this moment. Tap right as a line starts.");
        return;
    }
    let value = ((raw - line_t) * 100.0).round() / 100.0;
    set_offset(app, sh, &t, value);
    let short: String = text.chars().take(28).collect();
    let _ = app.emit("toast", format!("Synced to \u{201c}{short}\u{201d} ({:+.2} s)", value));
}

// ---------- manual search ----------

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub index: usize,
    pub provider: String,
    pub label: String,
    /// "word-synced" | "synced" | "plain" | "instrumental"
    pub kind: String,
    pub duration: f64,
    pub preview: String,
}

fn kind_of(c: &Candidate) -> &'static str {
    if c.richsync.is_some() {
        "word-synced"
    } else if c.synced.is_some() {
        "synced"
    } else if c.instrumental && c.plain.is_none() {
        "instrumental"
    } else {
        "plain"
    }
}

/// Search LRCLib + Musixmatch for what the user typed. No automatic filtering:
/// the user picks the right one.
pub async fn search(sh: &Arc<Shared>, artist: String, title: String) -> Vec<SearchHit> {
    let artist = artist.trim().to_string();
    let title = title.trim().to_string();
    let mut list: Vec<Candidate> = Vec::new();

    let mut results: Vec<Value> = Vec::new();
    if !title.is_empty() {
        let q = [("track_name", title.as_str()), ("artist_name", artist.as_str())];
        if let Some(Value::Array(a)) = get_json(&sh.http, "https://lrclib.net/api/search", &q).await {
            results.extend(a);
        }
    }
    if results.len() < 3 {
        let both = format!("{artist} {title}");
        let q = [("q", both.trim())];
        if let Some(Value::Array(a)) = get_json(&sh.http, "https://lrclib.net/api/search", &q).await {
            results.extend(a);
        }
    }
    for v in results.iter() {
        if let Some(c) = cand_from_lrclib(v) {
            let dup = list.iter().any(|o| o.synced == c.synced && o.plain == c.plain);
            if !dup {
                list.push(c);
            }
        }
        if list.len() >= 15 {
            break;
        }
    }
    list.sort_by_key(|c| match kind_of(c) {
        "word-synced" => 0,
        "synced" => 1,
        "plain" => 2,
        _ => 3,
    });

    let (karaoke, mxm) = {
        let s = sh.settings.lock().unwrap();
        (s.karaoke, s.musixmatch)
    };
    if !title.is_empty() && mxm {
        let probe = Track { artist: artist.clone(), title: title.clone(), ..Default::default() };
        if let Some(m) = crate::musixmatch::fetch(sh, &probe, karaoke).await {
            list.insert(0, m);
        }
    }

    let hits = list
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let (_, lines) = build_lines(c);
            let preview = lines
                .iter()
                .filter(|l| !l.text.is_empty())
                .take(2)
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            SearchHit {
                index: i,
                provider: c.provider.clone(),
                label: c.label.clone(),
                kind: kind_of(c).into(),
                duration: c.duration,
                preview,
            }
        })
        .collect();
    *sh.search.lock().unwrap() = list;
    hits
}

/// Use one search result for the song playing now (and remember it in the cache).
pub fn use_search_result(app: &AppHandle, sh: &Arc<Shared>, index: usize) -> Result<(), String> {
    let cand = sh.search.lock().unwrap().get(index).cloned().ok_or("Search again, the results are gone")?;
    let track = sh.current_track().ok_or("Play the song first, then pick its lyrics")?;
    let list = {
        let mut g = sh.candidates.lock().unwrap();
        if g.track_id != track.id {
            g.track_id = track.id.clone();
            g.list.clear();
        }
        g.list.retain(|x| !(x.synced == cand.synced && x.plain == cand.plain && x.richsync == cand.richsync));
        g.list.insert(0, cand);
        g.index = 0;
        g.list.clone()
    };
    if let Ok(s) = serde_json::to_string(&list) {
        let _ = std::fs::write(cache_path(sh, &track), s);
    }
    let (app2, sh2, id) = (app.clone(), sh.clone(), track.id.clone());
    tauri::async_runtime::spawn(async move { apply_candidate(app2, sh2, id, 0).await });
    let _ = app.emit("toast", "Lyrics picked and saved for this song");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_lines_sorted_and_metadata_skipped() {
        let l = parse_lrc("[ar:Someone]\n[00:12.50]second\n[00:01.00]first\nno tag here\n");
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].1, "first");
        assert!((l[1].0 - 12.5).abs() < 1e-9);
    }

    #[test]
    fn lrc_repeated_time_tags() {
        let l = parse_lrc("[00:05.00][01:05.00]chorus");
        assert_eq!(l.len(), 2);
        assert!((l[1].0 - 65.0).abs() < 1e-9);
    }

    #[test]
    fn enhanced_lrc_word_timings() {
        let l = parse_lrc("[00:10.00]<00:10.00>Hold <00:10.40>the <00:10.80>night");
        let words = l[0].2.as_ref().expect("word timings");
        assert_eq!(l[0].1, "Hold the night");
        assert_eq!(words.len(), 3);
        assert_eq!(words[1].text.trim(), "the");
        assert!((words[2].t - 10.8).abs() < 1e-9);
    }

    #[test]
    fn time_formats() {
        assert_eq!(parse_time("01:02.5"), Some(62.5));
        assert_eq!(parse_time("00:03:25"), Some(3.25));
        assert_eq!(parse_time("ti:Title"), None);
    }
}
