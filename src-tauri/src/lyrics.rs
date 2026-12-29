//! Lyrics lookup: disk cache (if still good) -> LRCLib -> Musixmatch (opt-in; when LRCLib has nothing synced, or for word timings).

use crate::enrich::{fail_kind, Fail};
use crate::state::{Candidate, Line, LyricsPayload, Shared, Track, Word};
use crate::util;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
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

/// Does this HTTP error status mean "no such lyrics", rather than "something went wrong"?
fn means_not_found(status: u16) -> bool {
    // LEARN(human): 404 = no match. 400 = LRCLib can't use the question (it says so for
    // tracks over an hour long). Asking again gives the same answer, so it isn't a failure.
    matches!(status, 400 | 404)
}

/// Ask LRCLib. `Ok(Null)` = it answered that it has nothing.
async fn get_json(http: &reqwest::Client, url: &str, query: &[(&str, &str)]) -> Result<Value, Fail> {
    let sent = http.get(url).query(query).header("User-Agent", UA).send().await;
    let resp = sent.map_err(|e| fail_kind(false, e.is_timeout()))?;
    if means_not_found(resp.status().as_u16()) {
        return Ok(Value::Null);
    }
    if !resp.status().is_success() {
        return Err(Fail::Refused);
    }
    resp.json().await.map_err(|e| fail_kind(true, e.is_timeout()))
}

/// Sum up one round of requests: `None` = every one was answered properly.
fn round_failure(results: &[Option<Fail>]) -> Option<Fail> {
    // LEARN(human): "offline" only when nobody answered at all. If even one request got an
    // answer, the server is up but struggling, so it counts as a refusal (longer wait).
    if results.iter().all(|r| r.is_none()) {
        None
    } else if results.iter().all(|r| *r == Some(Fail::Offline)) {
        Some(Fail::Offline)
    } else {
        Some(Fail::Refused)
    }
}

/// The matches found, plus why the search is incomplete if a request failed.
pub async fn lrclib(http: &reqwest::Client, t: &Track) -> (Vec<Candidate>, Option<Fail>) {
    let mut out: Vec<(bool, Candidate)> = Vec::new(); // (has the very same title, lyrics)
    let mut asked: Vec<Option<Fail>> = Vec::new();

    // 1) exact match endpoint
    if t.duration_sec > 0.0 && !t.artist.is_empty() {
        let dur = (t.duration_sec.round() as i64).to_string();
        let q = [
            ("artist_name", t.artist.as_str()),
            ("track_name", t.title.as_str()),
            ("album_name", t.album.as_str()),
            ("duration", dur.as_str()),
        ];
        let got = get_json(http, "https://lrclib.net/api/get", &q).await;
        asked.push(got.as_ref().err().copied());
        if let Some(c) = got.ok().as_ref().and_then(cand_from_lrclib) {
            out.push((true, c));
        }
    }

    // 2) search endpoint(s)
    let mut results: Vec<Value> = Vec::new();
    let q1 = [("track_name", t.title.as_str()), ("artist_name", t.artist.as_str())];
    let got = get_json(http, "https://lrclib.net/api/search", &q1).await;
    asked.push(got.as_ref().err().copied());
    if let Ok(Value::Array(a)) = got {
        results.extend(a);
    }
    if results.is_empty() {
        let both = format!("{} {}", t.artist, t.title);
        let q2 = [("q", both.trim())];
        let got = get_json(http, "https://lrclib.net/api/search", &q2).await;
        asked.push(got.as_ref().err().copied());
        if let Ok(Value::Array(a)) = got {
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
            let same = util::same_title(&t.title, title);
            match out.iter_mut().find(|(_, o)| o.synced == c.synced && o.plain == c.plain) {
                Some((known, _)) => *known |= same,
                None => out.push((same, c)),
            }
        }
    }
    (best_first(out, t.duration_sec), round_failure(&asked))
}

/// The 8 best matches: the very same title first, then timed lyrics, then the closest length.
fn best_first(mut found: Vec<(bool, Candidate)>, target: f64) -> Vec<Candidate> {
    // LEARN(human): the title goes before timed lyrics. Timed lyrics of "Hello Again" are worth
    // nothing while "Hello" plays, but untimed lyrics of the right song can still be read.
    let off = |c: &Candidate| if target > 0.0 && c.duration > 0.0 { (c.duration - target).abs() } else { 99.0 };
    found.sort_by(|(same_a, a), (same_b, b)| {
        same_b.cmp(same_a).then(b.synced.is_some().cmp(&a.synced.is_some())).then(off(a).total_cmp(&off(b)))
    });
    found.truncate(8);
    found.into_iter().map(|(_, c)| c).collect()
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
    // Rust also reads "nan" and "inf" as numbers, and lines with such a time can't be sorted
    Some(m * 60.0 + s).filter(|t| t.is_finite())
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

/// The cache file for this recording. One per song, except when the song's file holds
/// lyrics to keep for another version (live, remix): then this version gets a
/// file of its own, named by its length, so neither replaces the other.
fn cache_file(sh: &Shared, t: &Track) -> std::path::PathBuf {
    let main = cache_path(sh, t);
    if read_cache(&main).is_some_and(|e| kept_for_other_version(&e, t.duration_sec)) {
        let secs = (t.duration_sec / 10.0).round() as i64 * 10; // players disagree by a second or two
        return sh.data_dir.join("cache").join(format!("{}.{secs}s.json", t.key));
    }
    main
}

fn kept_for_other_version(e: &CacheEntry, track_sec: f64) -> bool {
    (e.picked || e.keep_first) && !same_version(e, track_sec)
}

/// One song's cached lookup, plus what is needed to judge whether it is still good.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CacheEntry {
    /// When the lookup ran (ms since epoch).
    pub at_ms: i64,
    /// Length of the track it was made for; 0 = unknown.
    pub track_sec: f64,
    /// Musixmatch was asked (the switch was on).
    pub musixmatch: bool,
    /// Word timings were wanted (karaoke on).
    pub karaoke: bool,
    /// The user chose these lyrics with Search yourself: never replace them automatically.
    pub picked: bool,
    /// Came from 0.3, which didn't note who chose the first match. It may be the user's
    /// pick, so refreshes add new results after it.
    pub keep_first: bool,
    /// Part of the lookup failed, so better lyrics may have been missed.
    pub incomplete: bool,
    pub list: Vec<Candidate>,
}

impl CacheEntry {
    /// Timed lyrics, or a track known to have no words (instrumental): nothing to retry for.
    pub fn has_synced(&self) -> bool {
        self.list.iter().any(|c| c.synced.is_some() || c.richsync.is_some() || c.instrumental)
    }
    pub fn has_words(&self) -> bool {
        self.list.iter().any(|c| c.richsync.is_some())
    }
}

/// Read a cache file. 0.3 wrote a bare list of candidates: that still loads,
/// dated by the file's own time, with Musixmatch counted as asked, and its first match kept.
pub fn read_cache(path: &std::path::Path) -> Option<CacheEntry> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    if v.is_array() {
        let at_ms = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        return Some(CacheEntry { at_ms, musixmatch: true, keep_first: true, list: serde_json::from_value(v).ok()?, ..Default::default() });
    }
    serde_json::from_value(v).ok()
}

fn write_cache(path: &std::path::Path, entry: &CacheEntry) {
    if let Ok(s) = serde_json::to_string(entry) {
        if let Err(e) = util::write_atomic(path, s.as_bytes()) {
            crate::log::write("CACHE", &format!("save failed: {e}"));
        }
    }
}

/// Held while a Search pick is put in place, and while a lookup checks for a pick and then
/// saves or shows its result. So a pick can't slip in between the check and the save.
/// Take it before `candidates`, never after.
static PICK_LOCK: Mutex<()> = Mutex::new(());

/// Save a lookup's entry, unless the file now holds a pick made while we were looking.
/// Hold `PICK_LOCK`. False = not saved, the pick stays.
fn save_unless_picked(path: &std::path::Path, entry: &CacheEntry) -> bool {
    // LEARN(human): look at the file again right before writing. What we read before the
    // lookup can be many seconds old, and the user's own choice always wins.
    if read_cache(path).is_some_and(|e| e.picked) {
        return false;
    }
    write_cache(path, entry);
    true
}

/// A refresh of a saved song brought nothing. Remember the attempt, so it isn't repeated
/// on every play (the wait in needs_refresh starts again).
fn note_empty_refresh(path: &std::path::Path, e: CacheEntry, failed: Option<Fail>, musixmatch: bool, karaoke: bool) {
    // LEARN(human): a failed lookup never got a real "no", so it isn't an attempt. The old
    // time stays, and the next play tries again.
    if failed.is_none() {
        let _guard = PICK_LOCK.lock().unwrap();
        save_unless_picked(path, &CacheEntry { at_ms: util::now_ms(), musixmatch, karaoke, incomplete: false, ..e });
    }
}

/// The entry to save after a lookup found something. Earlier results stay reachable with
/// "Next match". `failed` = why part of the lookup failed, if it did.
fn refreshed(
    old: Option<&CacheEntry>,
    found: Vec<Candidate>,
    failed: Option<Fail>,
    track_sec: f64,
    musixmatch: bool,
    karaoke: bool,
) -> CacheEntry {
    let saved = old.map_or(&[][..], |e| &e.list);
    let keep_first = old.is_some_and(|e| e.keep_first);
    // LEARN(human): a note "keep the first one" travels with the file. Marking it `picked`
    // would also work, but then the song would never be looked up again.
    let first = saved.iter().take(keep_first as usize);
    let mut list: Vec<Candidate> = Vec::new();
    for c in first.chain(&found).chain(saved) {
        if !list.iter().any(|x| same_lyrics(x, c)) {
            list.push(c.clone());
        }
    }
    CacheEntry { at_ms: util::now_ms(), track_sec, musixmatch, karaoke, picked: false, keep_first, incomplete: failed.is_some(), list }
}

/// Same recording? The cache key drops "(Live)", "(Extended Mix)" and such, so a
/// remix shares its file with the original. Their lengths usually tell them apart.
pub fn same_version(e: &CacheEntry, track_sec: f64) -> bool {
    if e.keep_first && e.track_sec <= 0.0 {
        // The first match can be a pick of any length; the ones after it came from the lookup
        // for this recording. So one that fits is enough.
        let mut known = e.list.iter().map(|c| c.duration).filter(|d| *d > 0.0).peekable();
        return known.peek().is_none() || known.any(|d| util::duration_match(track_sec, d));
    }
    let made_for = if e.track_sec > 0.0 {
        e.track_sec
    } else {
        e.list.iter().map(|c| c.duration).find(|d| *d > 0.0).unwrap_or(0.0)
    };
    util::duration_match(track_sec, made_for)
}

/// Is a cached lookup worth redoing now? Called only for entries the user didn't pick
/// and that match this recording. `age_ms` = how old it is; `mxm` / `karaoke` = the
/// switches as they are now. Redoing costs one LRCLib (+ Musixmatch) round on song start.
pub fn needs_refresh(e: &CacheEntry, age_ms: i64, mxm: bool, karaoke: bool) -> bool {
    const HOUR: i64 = 60 * 60 * 1000;
    let wants_words = karaoke && mxm && !e.has_words();
    // 1) Something new can be asked now (switch turned on since): redo at once.
    //    Musixmatch is only asked when lines lack timing or karaoke wants word timings.
    if mxm && !e.musixmatch && (!e.has_synced() || karaoke) {
        return true;
    }
    if wants_words && !e.karaoke {
        return true;
    }
    // LEARN(human): a request that failed never said "no timed lyrics", so the 12 hours below
    // don't count yet: the next play asks again. With timed lyrics saved, nothing was lost.
    if e.incomplete && !e.has_synced() {
        return true;
    }
    // 2) Something is missing although everyone answered: retry, but not on every play.
    //    No timed lines hurts most, so it retries sooner than missing word timings.
    (!e.has_synced() && age_ms > 12 * HOUR) || (wants_words && age_ms > 72 * HOUR)
}

/// All matches for a song, plus why part of the lookup is incomplete if a source failed.
async fn lookup(sh: &Shared, t: &Track, karaoke: bool, mxm: bool) -> (Vec<Candidate>, Option<Fail>) {
    let (mut cands, mut failed) = lrclib(&sh.http, t).await;
    let has_synced = cands.iter().any(|c| c.synced.is_some());
    // Musixmatch (opt-in): fallback when LRCLib has nothing synced, or for word timings (karaoke).
    if mxm && (!has_synced || karaoke) {
        match crate::musixmatch::fetch(sh, t, karaoke).await {
            Ok(Some(m)) => {
                if m.richsync.is_some() || !has_synced {
                    cands.insert(0, m);
                } else {
                    cands.push(m);
                }
            }
            Ok(None) => {}
            Err(why) => {
                if failed.is_none() {
                    failed = Some(why);
                }
            }
        }
    }
    (cands, failed)
}

fn same_lyrics(a: &Candidate, b: &Candidate) -> bool {
    a.synced == b.synced && a.plain == b.plain && a.richsync == b.richsync
}

/// Counts `load` calls. Only the newest one may keep looking, so a song that is left and
/// reopened never has two retry loops.
static LOAD_TURN: AtomicU64 = AtomicU64::new(0);

/// Seconds to wait before looking again, for failure number `n` (from 0) of this kind in a row.
fn lookup_wait_secs(why: Fail, n: usize) -> u64 {
    match why {
        Fail::Offline => retry_wait_secs(n),
        // LEARN(human): an error means LRCLib is up but busy or unwell, and asking more makes
        // that worse. So 5 minutes first (as for Google), then 10, then every 30.
        Fail::Refused => [300, 600].get(n).copied().unwrap_or(1800),
    }
}

/// The failure to wait for and its number in a row. A new kind of failure starts again at 0:
/// an hour offline must not turn the first refusal into a 30-minute wait.
fn count_failure(last: Option<(Fail, usize)>, why: Fail) -> (Fail, usize) {
    match last {
        Some((w, n)) if w == why => (why, n + 1),
        _ => (why, 0),
    }
}

/// Does a lookup without lyrics change the message on screen? The first one does, and so does
/// a real "not found" after failures. One more failure doesn't: "trying again" is still true.
fn is_news(failures: Option<(Fail, usize)>, failed: Option<Fail>) -> bool {
    failures.is_none() || failed.is_none()
}

/// The status of a song without lyrics.
fn empty_status(trying: bool) -> &'static str {
    // LEARN(human): "we couldn't ask" and "there are none" look the same on screen, but only
    // one of them can still change by itself. So each gets a name of its own.
    if trying { "trying" } else { "none" }
}

/// Is this lookup still needed? Not after a newer `load`, on another song, or once the song
/// has lyrics (found, or picked with Search yourself).
fn still_wanted(newest: bool, playing: Option<&str>, on_hand: &crate::state::Candidates, track_id: &str) -> bool {
    newest && playing == Some(track_id) && (on_hand.track_id != track_id || on_hand.list.is_empty())
}

fn keep_looking(sh: &Shared, turn: u64, track_id: &str) -> bool {
    let newest = LOAD_TURN.load(Ordering::SeqCst) == turn;
    let playing = sh.current_track_id();
    still_wanted(newest, playing.as_deref(), &sh.candidates.lock().unwrap(), track_id)
}

/// Wait in short steps, so a loop nobody needs ends soon. False = stop looking.
async fn wait_while_wanted(sh: &Shared, turn: u64, track_id: &str, secs: u64) -> bool {
    const STEP: u64 = 15; // every wait above is a multiple of this
    for _ in 0..secs / STEP {
        crate::enrich::pause(STEP * 1000).await;
        if !keep_looking(sh, turn, track_id) {
            return false;
        }
    }
    true
}

pub async fn load(app: AppHandle, sh: Arc<Shared>, t: Track) {
    let turn = LOAD_TURN.fetch_add(1, Ordering::SeqCst) + 1;
    {
        // Matches left from an earlier play of this song would look like "lyrics found".
        let mut g = sh.candidates.lock().unwrap();
        if g.track_id == t.id {
            g.list.clear();
            g.index = 0;
            g.trying = false;
        }
    }
    emit_lyrics(
        &app,
        &sh,
        LyricsPayload { track_id: t.id.clone(), status: "loading".into(), ..Default::default() },
    );

    let path = cache_file(&sh, &t);
    let (karaoke, mxm) = sh.lookup_switches();
    // Cached lyrics for another version of the song (live, remix) don't count.
    let cached = read_cache(&path).filter(|e| !e.list.is_empty() && same_version(e, t.duration_sec));
    let fresh = cached
        .as_ref()
        .is_some_and(|e| e.picked || !needs_refresh(e, util::now_ms() - e.at_ms, mxm, karaoke));

    // Saved lyrics show at once, even when they are due for a refresh: the lookup
    // below may take many seconds on a slow network and would leave "loading" up.
    let shown: Vec<Candidate> = cached.as_ref().map(|e| e.list.clone()).unwrap_or_default();
    if !shown.is_empty() {
        if !set_candidates(&sh, &t.id, shown.clone(), 0) {
            return; // song changed meanwhile
        }
        tauri::async_runtime::spawn(apply_candidate(app.clone(), sh.clone(), t.id.clone(), 0));
        if fresh {
            return;
        }
    }

    // Usually one round. Again on a timer only while lookups fail and there is nothing to show.
    let mut failures: Option<(Fail, usize)> = None;
    let (found, failed, karaoke, mxm) = loop {
        let (karaoke, mxm) = sh.lookup_switches(); // may have changed during a wait
        let (found, failed) = lookup(&sh, &t, karaoke, mxm).await;
        if !found.is_empty() {
            break (found, failed, karaoke, mxm);
        }
        if let Some(e) = cached {
            note_empty_refresh(&path, e, failed, mxm, karaoke);
            return;
        }
        let news = is_news(failures, failed);
        {
            let _guard = PICK_LOCK.lock().unwrap();
            if !keep_looking(&sh, turn, &t.id) {
                return;
            }
            if news && set_candidates(&sh, &t.id, Vec::new(), 0) {
                sh.candidates.lock().unwrap().trying = failed.is_some();
            }
        }
        if news {
            apply_candidate(app.clone(), sh.clone(), t.id.clone(), 0).await;
        }
        let Some(why) = failed else { return }; // a real "not found"
        let (why, n) = count_failure(failures, why);
        failures = Some((why, n));
        if !wait_while_wanted(&sh, turn, &t.id, lookup_wait_secs(why, n)).await {
            return;
        }
    };
    let entry = refreshed(cached.as_ref(), found, failed, t.duration_sec, mxm, karaoke);
    let show_first = {
        let _guard = PICK_LOCK.lock().unwrap();
        if !save_unless_picked(&path, &entry) {
            return; // the user picked lyrics with Search yourself while we were looking
        }
        // Swap the new results in. If the user already moved to another match, keep
        // showing that one (the merge above keeps it in the list).
        let now_showing = {
            let g = sh.candidates.lock().unwrap();
            (g.track_id == t.id).then(|| g.list.get(g.index).cloned()).flatten()
        };
        let keep_idx = now_showing
            .as_ref()
            .filter(|c| shown.first().is_none_or(|first| !same_lyrics(first, c)))
            .and_then(|c| entry.list.iter().position(|f| same_lyrics(f, c)));
        match keep_idx {
            Some(i) => {
                set_candidates(&sh, &t.id, entry.list, i); // list grows, same lyrics on screen
                false
            }
            None => {
                let unchanged = now_showing.as_ref().is_some_and(|c| same_lyrics(&entry.list[0], c));
                set_candidates(&sh, &t.id, entry.list, 0) && !unchanged
            }
        }
    };
    if show_first {
        apply_candidate(app, sh, t.id, 0).await;
    }
}

/// Put a candidate list in place for `track_id`, if that song is still playing.
fn set_candidates(sh: &Shared, track_id: &str, list: Vec<Candidate>, index: usize) -> bool {
    if sh.current_track_id().as_deref() != Some(track_id) {
        return false;
    }
    let mut g = sh.candidates.lock().unwrap();
    g.track_id = track_id.to_string();
    g.list = list;
    g.index = index;
    g.trying = false;
    true
}

/// Seconds to wait before retry number `n` (from 0) after failing offline.
pub fn retry_wait_secs(n: usize) -> u64 {
    // LEARN(human): quick tries first, for a short Wi-Fi drop; then one every 2 minutes,
    // so a long time offline costs almost nothing.
    [15, 30, 60].get(n).copied().unwrap_or(120)
}

fn wants_enrichment(s: &crate::state::Settings) -> bool {
    s.romanize || s.translate || s.latin_first
}

/// Counts `apply_candidate` calls. Each call takes the next number, and only the newest
/// one may keep retrying: this is what stops two retry loops running side by side.
static APPLY_TURN: AtomicU64 = AtomicU64::new(0);

pub async fn apply_candidate(app: AppHandle, sh: Arc<Shared>, track_id: String, idx: usize) {
    let (picked, turn, trying) = {
        let g = sh.candidates.lock().unwrap();
        if g.track_id != track_id {
            return;
        }
        let turn = APPLY_TURN.fetch_add(1, Ordering::SeqCst) + 1;
        (g.list.get(idx).cloned().map(|c| (c, g.list.len())), turn, g.trying)
    };
    let Some((cand, count)) = picked else {
        emit_lyrics(
            &app,
            &sh,
            LyricsPayload { track_id, status: empty_status(trying).into(), ..Default::default() },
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
    if payload.lines.is_empty() || !wants_enrichment(&settings) {
        return;
    }
    let need_roman = settings.romanize || settings.latin_first;
    let texts: Vec<String> = payload.lines.iter().map(|l| l.text.clone()).collect();
    let key = sh.current_track().filter(|t| t.id == track_id).map(|t| t.key);
    let memo_path = key.as_ref().map(|k| sh.data_dir.join("cache").join(format!("{k}.enrich.json")));
    let sig = crate::enrich::signature(&texts);
    let prior = memo_path.as_deref().and_then(|p| read_memos(p).into_iter().find(|m| m.sig == sig));

    // Saved result first: shows instantly, no network.
    if let Some(m) = &prior {
        if !show_memo(&app, &sh, &mut payload, m, &settings) {
            return;
        }
    }

    let sources = crate::enrich::Sources::of(&settings);
    if sources.any() && prior.as_ref().is_some_and(|m| m.complete(need_roman)) {
        return;
    }

    // No translation service on, or it has nothing to add: offline romanization only,
    // nothing leaves the PC. A saved result keeps its lines; offline fills the ones it lacks.
    let ask = sources.any()
        && crate::enrich::worth_asking(&texts, need_roman, settings.translate, &settings.excluded_langs, prior.as_ref());
    if !ask {
        // The language helps the word-by-word timing, as an online answer would have.
        let lang = if sources.any() { crate::lang::guess(&texts).map(String::from) } else { None };
        if need_roman || lang.is_some() {
            let mut shown = crate::enrich::offline(&texts);
            if let Some(m) = &prior {
                for (slot, saved) in shown.roman.iter_mut().zip(&m.roman) {
                    if saved.is_some() {
                        *slot = saved.clone();
                    }
                }
                shown.lang = m.lang.clone();
            }
            shown.lang = shown.lang.or(lang);
            if shown.lang.is_some() || shown.roman.iter().any(|r| r.is_some()) {
                show_memo(&app, &sh, &mut payload, &shown, &settings);
            }
        }
        return;
    }

    if prior.is_none() && need_roman {
        let quick = crate::enrich::offline(&texts);
        if quick.roman.iter().any(|r| r.is_some()) && !show_memo(&app, &sh, &mut payload, &quick, &settings) {
            return;
        }
    }
    let mut song = OnScreen { app: &app, sh: &sh, turn, payload, memo_path, settings };
    crate::enrich::keep_asking(sources, &mut song, need_roman, prior).await;
}

/// The song `apply_candidate` put on screen, while it asks for a translation or waits to ask.
struct OnScreen<'a> {
    app: &'a AppHandle,
    sh: &'a Shared,
    turn: u64,
    payload: LyricsPayload,
    memo_path: Option<std::path::PathBuf>,
    settings: crate::state::Settings,
}

impl crate::enrich::Song for OnScreen<'_> {
    fn wanted(&mut self, prior: Option<&crate::enrich::Memo>) -> bool {
        if APPLY_TURN.load(Ordering::SeqCst) != self.turn
            || self.sh.current_track_id().as_deref() != Some(self.payload.track_id.as_str())
            || !same_on_screen(&self.sh.lyrics.lock().unwrap(), &self.payload)
        {
            return false; // another song, match or set of lines, or a newer call took over
        }
        self.settings = self.sh.settings.lock().unwrap().clone();
        let s = &self.settings;
        let texts: Vec<String> = self.payload.lines.iter().map(|l| l.text.clone()).collect();
        crate::enrich::Sources::of(s).any()
            && crate::enrich::worth_asking(&texts, s.romanize || s.latin_first, s.translate, &s.excluded_langs, prior)
    }

    async fn ask(&mut self, prior: Option<&crate::enrich::Memo>) -> crate::enrich::Memo {
        fetch_and_show(self.app, self.sh, self.turn, &mut self.payload, self.memo_path.as_deref(), prior, &self.settings).await
    }

    async fn sleep(&mut self, ms: u64) {
        crate::enrich::pause(ms).await;
    }

    fn playing(&self) -> bool {
        self.sh.current_track().is_some_and(|t| t.playing)
    }
}

fn read_memos(path: &std::path::Path) -> Vec<crate::enrich::Memo> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Save a memo first in the song's file, next to those of its other matches.
fn save_memo(path: &std::path::Path, memo: &crate::enrich::Memo) {
    let mut memos = read_memos(path); // read again: another call may have saved meanwhile
    if memos.iter().any(|m| m.sig == memo.sig && m.trans_ok && !memo.trans_ok) {
        return; // that call got the translation: keep it
    }
    memos.retain(|m| m.sig != memo.sig);
    memos.insert(0, memo.clone());
    memos.truncate(4);
    if let Ok(s) = serde_json::to_string(&memos) {
        if let Err(e) = util::write_atomic(path, s.as_bytes()) {
            crate::log::write("CACHE", &format!("save failed: {e}"));
        }
    }
}

/// Ask online for what `prior` lacks, save the result, and show it if it brought news.
async fn fetch_and_show(
    app: &AppHandle,
    sh: &Shared,
    turn: u64,
    payload: &mut LyricsPayload,
    memo_path: Option<&std::path::Path>,
    prior: Option<&crate::enrich::Memo>,
    s: &crate::state::Settings,
) -> crate::enrich::Memo {
    let texts: Vec<String> = payload.lines.iter().map(|l| l.text.clone()).collect();
    let memo = {
        let want = crate::enrich::Want { roman: s.romanize || s.latin_first, translate: s.translate, excluded: &s.excluded_langs };
        crate::enrich::Sources::of(s).run(&sh.http, &texts, &want, prior).await
    };
    if let Some(p) = memo_path {
        save_memo(p, &memo);
    }
    if let Some(until) = crate::enrich::pause_news() {
        let _ = app.emit("google_pause", until);
    }
    if let Some(problem) = crate::azure::AZURE.news() {
        let _ = app.emit("azure_problem", problem.map(|p| p.text()));
    }
    // `prior` is on screen already: don't redraw the same lines after every failed retry
    let news = prior.is_none_or(|p| p.lang != memo.lang || p.roman != memo.roman || p.trans != memo.trans);
    // a newer call shows its own result, with newer settings
    if news && APPLY_TURN.load(Ordering::SeqCst) == turn {
        show_memo(app, sh, payload, &memo, s);
    }
    memo
}

/// Same song, same match, and still the same lines (a background refresh can swap in
/// new lyrics at the same index while an enrichment is running).
fn same_on_screen(cur: &LyricsPayload, p: &LyricsPayload) -> bool {
    cur.track_id == p.track_id
        && cur.candidate_index == p.candidate_index
        && cur.lines.len() == p.lines.len()
        && cur.lines.iter().zip(&p.lines).all(|(a, b)| a.text == b.text)
}

/// Put a memo's romanization/translation on the lines and show them, if this match is
/// still on screen. Returns false when the song or match changed meanwhile.
fn show_memo(
    app: &AppHandle,
    sh: &Shared,
    payload: &mut LyricsPayload,
    m: &crate::enrich::Memo,
    s: &crate::state::Settings,
) -> bool {
    let offset = {
        let cur = sh.lyrics.lock().unwrap();
        if !same_on_screen(&cur, payload) {
            return false;
        }
        cur.offset // keep any timing change made while we were fetching
    };
    let lang = m.lang.clone().unwrap_or_default();
    let want_trans = s.translate
        && crate::enrich::Sources::of(s).any()
        && !lang.is_empty()
        && crate::enrich::translatable(&lang, &s.excluded_langs);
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
/// the user picks the right one. An error only when nothing was found and LRCLib didn't answer.
pub async fn search(sh: &Arc<Shared>, artist: String, title: String) -> Result<Vec<SearchHit>, String> {
    let track_id = sh.current_track().map(|t| t.id);
    let artist = artist.trim().to_string();
    let title = title.trim().to_string();
    let mut list: Vec<Candidate> = Vec::new();

    let mut results: Vec<Value> = Vec::new();
    let mut asked: Vec<Option<Fail>> = Vec::new();
    if !title.is_empty() {
        let q = [("track_name", title.as_str()), ("artist_name", artist.as_str())];
        let got = get_json(&sh.http, "https://lrclib.net/api/search", &q).await;
        asked.push(got.as_ref().err().copied());
        if let Ok(Value::Array(a)) = got {
            results.extend(a);
        }
    }
    if results.len() < 3 {
        let both = format!("{artist} {title}");
        let q = [("q", both.trim())];
        let got = get_json(&sh.http, "https://lrclib.net/api/search", &q).await;
        asked.push(got.as_ref().err().copied());
        if let Ok(Value::Array(a)) = got {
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

    let (karaoke, mxm) = sh.lookup_switches();
    if !title.is_empty() && mxm {
        let probe = Track { artist: artist.clone(), title: title.clone(), ..Default::default() };
        if let Ok(Some(m)) = crate::musixmatch::fetch(sh, &probe, karaoke).await {
            list.insert(0, m);
        }
    }

    let hits: Vec<SearchHit> = list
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
    *sh.search.lock().unwrap() = crate::state::SearchResults { track_id, list };
    match search_problem(&asked) {
        Some(why) if hits.is_empty() => Err(why.into()),
        _ => Ok(hits),
    }
}

/// Why an empty search doesn't mean that there are no lyrics. `None` = LRCLib really has none.
fn search_problem(asked: &[Option<Fail>]) -> Option<&'static str> {
    Some(match round_failure(asked)? {
        Fail::Offline => "Can't reach LRCLib. Check your connection, then search again.",
        Fail::Refused => "LRCLib didn't answer properly. Search again in a minute.",
    })
}

/// Refuse to apply a search pick if a different song started playing since the search.
fn pick_target(searched_id: Option<&str>, playing_id: &str) -> Result<(), &'static str> {
    if searched_id.is_some_and(|id| id != playing_id) {
        return Err("Another song is playing now");
    }
    Ok(())
}

/// Use one search result for the song playing now (and remember it in the cache).
pub fn use_search_result(app: &AppHandle, sh: &Arc<Shared>, index: usize) -> Result<(), String> {
    let (searched_id, cand) = {
        let g = sh.search.lock().unwrap();
        let c = g.list.get(index).cloned().ok_or("Search again, the results are gone")?;
        (g.track_id.clone(), c)
    };
    let track = sh.current_track().ok_or("Play the song first")?;
    pick_target(searched_id.as_deref(), &track.id)?;
    let guard = PICK_LOCK.lock().unwrap(); // a running lookup must see all of this or none
    let list = {
        let mut g = sh.candidates.lock().unwrap();
        if g.track_id != track.id {
            g.track_id = track.id.clone();
            g.list.clear();
        }
        g.list.retain(|x| !same_lyrics(x, &cand));
        g.list.insert(0, cand);
        g.index = 0;
        g.list.clone()
    };
    let (karaoke, musixmatch) = sh.lookup_switches();
    let entry = CacheEntry { at_ms: util::now_ms(), track_sec: track.duration_sec, musixmatch, karaoke, picked: true, keep_first: false, incomplete: false, list };
    write_cache(&cache_file(sh, &track), &entry);
    drop(guard);
    let (app2, sh2, id) = (app.clone(), sh.clone(), track.id.clone());
    tauri::async_runtime::spawn(async move { apply_candidate(app2, sh2, id, 0).await });
    let _ = app.emit("toast", "Lyrics picked and saved for this song");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(synced: bool, words: bool, dur: f64) -> Candidate {
        Candidate {
            provider: "test".into(),
            synced: synced.then(|| "[00:01.00] hi".into()),
            plain: Some("hi".into()),
            richsync: words.then(|| "[]".into()),
            duration: dur,
            ..Default::default()
        }
    }

    /// A local server that gives one fixed answer to one request.
    fn answer_once(status: &str, body: &str) -> String {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", server.local_addr().unwrap());
        let reply = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        std::thread::spawn(move || {
            let (mut c, _) = server.accept().unwrap();
            let _ = c.read(&mut [0; 4096]);
            let _ = c.write_all(reply.as_bytes());
        });
        url
    }

    #[test]
    fn the_same_title_wins_over_a_closer_length() {
        // "Hello" (295 s) plays
        let of = |label: &str, same, synced, dur| (same, Candidate { label: label.into(), ..cand(synced, false, dur) });
        let found = vec![of("Hello Again", false, true, 295.0), of("Hello, untimed", true, false, 295.0), of("Hello", true, true, 298.0)];
        let labels: Vec<String> = best_first(found, 295.0).into_iter().map(|c| c.label).collect();
        assert_eq!(labels, ["Hello", "Hello, untimed", "Hello Again"]);
    }

    #[test]
    fn broken_time_tags_are_skipped() {
        let mut src = String::new();
        for i in 0..30 {
            src += &format!("[00:{:02}.00]line\n", (i * 7) % 30);
            if i % 7 == 3 {
                src += "[nan:00]broken\n[inf:00]broken\n[00:1e999]broken\n";
            }
        }
        let lines = parse_lrc(&src);
        assert_eq!(lines.len(), 30);
        assert!(lines.is_sorted_by(|a, b| a.0 <= b.0) && lines.iter().all(|l| l.1 == "line"));
    }

    #[test]
    fn failed_is_not_the_same_as_not_found() {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let ask = |url: String| tauri::async_runtime::block_on(get_json(&http, &url, &[]));
        let nothing = Ok(Value::Null);
        assert_eq!(ask(answer_once("404 Not Found", "{}")), nothing);
        assert_eq!(ask(answer_once("400 Bad Request", "{}")), nothing, "track over an hour long");
        assert_eq!(ask(answer_once("200 OK", "[]")), Ok(Value::Array(vec![])));
        assert_eq!(ask(answer_once("429 Too Many Requests", "{}")), Err(Fail::Refused));
        assert_eq!(ask(answer_once("500 Internal Server Error", "{}")), Err(Fail::Refused));
        assert_eq!(ask(answer_once("200 OK", "<html>")), Err(Fail::Refused), "bad JSON");
        assert_eq!(ask("http://127.0.0.1:1/".into()), Err(Fail::Offline), "nobody there");
    }

    #[test]
    fn a_round_is_offline_only_when_nobody_answered() {
        let (off, no) = (Some(Fail::Offline), Some(Fail::Refused));
        assert_eq!(round_failure(&[None, None, None]), None);
        assert_eq!(round_failure(&[off, off, off]), off);
        assert_eq!(round_failure(&[off, None, None]), no, "one timed out, the others answered");
        assert_eq!(round_failure(&[off, no]), no);
    }

    #[test]
    fn an_empty_search_says_when_lrclib_did_not_answer() {
        let (off, no) = (Some(Fail::Offline), Some(Fail::Refused));
        assert_eq!(search_problem(&[None, None]), None, "it answered: there really is nothing");
        assert!(search_problem(&[off, off]).unwrap().starts_with("Can't reach LRCLib"));
        assert!(search_problem(&[no, None]).unwrap().contains("in a minute"));
    }

    #[test]
    fn refresh_rule() {
        const H: i64 = 60 * 60 * 1000;
        let entry = |synced, words, mxm, karaoke| CacheEntry {
            musixmatch: mxm,
            karaoke,
            list: vec![cand(synced, words, 200.0)],
            ..Default::default()
        };
        // complete: kept, however old
        assert!(!needs_refresh(&entry(true, false, false, false), 900 * H, false, false));
        assert!(!needs_refresh(&entry(true, true, true, true), 900 * H, true, true));
        // Musixmatch just turned on and lines lack timing: at once
        assert!(needs_refresh(&entry(false, false, false, false), 0, true, false));
        // ...but timed lines and no karaoke: Musixmatch wouldn't be asked anyway
        assert!(!needs_refresh(&entry(true, false, false, false), 0, true, false));
        // karaoke just turned on: at once
        assert!(needs_refresh(&entry(true, false, true, false), 0, true, true));
        // plain only (timeout?): wait 12 h, then retry
        assert!(!needs_refresh(&entry(false, false, true, false), 2 * H, true, false));
        assert!(needs_refresh(&entry(false, false, true, false), 13 * H, true, false));
        // karaoke asked, no word timings: wait 3 days
        assert!(!needs_refresh(&entry(true, false, true, true), 24 * H, true, true));
        assert!(needs_refresh(&entry(true, false, true, true), 73 * H, true, true));
        // instrumental: nothing to find, never retried
        let instr = CacheEntry { musixmatch: true, list: vec![Candidate { instrumental: true, ..Default::default() }], ..Default::default() };
        assert!(!needs_refresh(&instr, 900 * H, true, false));
        // Musixmatch off: missing word timings can't be fixed, don't retry for them
        assert!(!needs_refresh(&entry(true, false, true, true), 900 * H, false, true));
    }

    #[test]
    fn five_minute_wait_is_for_refusals_only() {
        const MIN: i64 = 60 * 1000;
        let now = 100 * MIN;
        let failed = |mins_ago: i64, offline| crate::enrich::Memo { at_ms: now - mins_ago * MIN, offline, ..Default::default() };
        assert_eq!(failed(1, false).wait_ms(now), Some(4 * MIN), "refused 1 min ago: wait");
        assert_eq!(failed(6, false).wait_ms(now), None, "refused 6 min ago: try again");
        assert_eq!(failed(1, true).wait_ms(now), None, "offline 1 min ago: try again");
        assert_eq!(failed(-90, false).wait_ms(now), None, "PC clock set back: don't wait for hours");
    }

    #[test]
    fn a_refusing_server_is_asked_less_than_an_unreachable_one() {
        let waits = |why| (0..5).map(|n| lookup_wait_secs(why, n)).collect::<Vec<u64>>();
        assert_eq!(waits(Fail::Offline), [15, 30, 60, 120, 120]);
        assert_eq!(waits(Fail::Refused), [300, 600, 1800, 1800, 1800]);
        assert!((0..5).all(|n| lookup_wait_secs(Fail::Refused, n) > lookup_wait_secs(Fail::Offline, 99)));
        // wait_while_wanted counts in steps of 15 s
        assert!(waits(Fail::Offline).iter().chain(&waits(Fail::Refused)).all(|s| s % 15 == 0));
    }

    #[test]
    fn a_new_kind_of_failure_starts_counting_again() {
        let first = count_failure(None, Fail::Offline);
        assert_eq!(first, (Fail::Offline, 0));
        let second = count_failure(Some(first), Fail::Offline);
        assert_eq!(second, (Fail::Offline, 1));
        assert_eq!(count_failure(Some(second), Fail::Refused), (Fail::Refused, 0));
    }

    #[test]
    fn looking_stops_when_no_longer_needed() {
        use crate::state::Candidates;
        let on_hand = |id: &str, list| Candidates { track_id: id.into(), list, ..Default::default() };
        let none = on_hand("s", vec![]);
        assert!(still_wanted(true, Some("s"), &none, "s"));
        assert!(still_wanted(true, Some("s"), &on_hand("before", vec![cand(true, false, 200.0)]), "s"), "last song's lyrics");
        assert!(!still_wanted(true, Some("s"), &on_hand("s", vec![cand(true, false, 200.0)]), "s"), "found or picked");
        assert!(!still_wanted(true, Some("t"), &none, "s"), "another song");
        assert!(!still_wanted(true, None, &none, "s"), "nothing playing");
        assert!(!still_wanted(false, Some("s"), &none, "s"), "song left and reopened: the newer load goes on");
    }

    #[test]
    fn a_failed_lookup_is_not_shown_as_no_lyrics() {
        assert_eq!((empty_status(true), empty_status(false)), ("trying", "none"));
        let failing = Some((Fail::Offline, 3));
        assert!(is_news(None, Some(Fail::Offline)), "first failure");
        assert!(is_news(None, None), "nobody has lyrics");
        assert!(!is_news(failing, Some(Fail::Offline)) && !is_news(failing, Some(Fail::Refused)), "still trying");
        assert!(is_news(failing, None), "online again, and nobody has lyrics");
    }

    #[test]
    fn retry_waits_grow_then_stay_at_two_minutes() {
        let waits: Vec<u64> = (0..6).map(retry_wait_secs).collect();
        assert_eq!(waits, [15, 30, 60, 120, 120, 120]);
    }

    #[test]
    fn late_failure_does_not_replace_a_saved_translation() {
        let p = std::env::temp_dir().join(format!("liriko-memo-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let failed = crate::enrich::Memo { sig: "a".into(), offline: true, ..Default::default() };
        let done = crate::enrich::Memo { trans_ok: true, offline: false, ..failed.clone() };
        save_memo(&p, &failed);
        assert!(!read_memos(&p)[0].trans_ok);
        save_memo(&p, &done);
        save_memo(&p, &failed);
        let saved = read_memos(&p);
        assert_eq!(saved.len(), 1);
        assert!(saved[0].trans_ok);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn retry_stops_when_match_or_lines_change() {
        let line = |t: &str| Line { text: t.into(), ..Default::default() };
        let p = LyricsPayload { track_id: "s".into(), lines: vec![line("a")], ..Default::default() };
        assert!(same_on_screen(&p.clone(), &p));
        assert!(!same_on_screen(&LyricsPayload { track_id: "t".into(), ..p.clone() }, &p));
        assert!(!same_on_screen(&LyricsPayload { candidate_index: 1, ..p.clone() }, &p));
        assert!(!same_on_screen(&LyricsPayload { lines: vec![line("b")], ..p.clone() }, &p));
    }

    #[test]
    fn old_cache_files_still_load() {
        let d = std::env::temp_dir().join(format!("liriko-cache-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("song.json");
        std::fs::write(&p, serde_json::to_string(&vec![cand(true, false, 210.0)]).unwrap()).unwrap();
        let e = read_cache(&p).expect("0.3 bare list");
        assert_eq!(e.list.len(), 1);
        assert!(e.musixmatch && !e.picked && e.at_ms > 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn named(name: &str, synced: bool, words: bool, dur: f64) -> Candidate {
        Candidate { plain: Some(name.into()), ..cand(synced, words, dur) }
    }

    fn names(e: &CacheEntry) -> Vec<&str> {
        e.list.iter().filter_map(|c| c.plain.as_deref()).collect()
    }

    #[test]
    fn a_late_lookup_never_replaces_a_pick() {
        let p = std::env::temp_dir().join(format!("liriko-pick-{}.json", std::process::id()));
        let old = CacheEntry { at_ms: 5, list: vec![named("old", false, false, 200.0)], ..Default::default() };
        write_cache(&p, &old);
        // not picked: an empty refresh still sets the new time
        note_empty_refresh(&p, old.clone(), None, true, true);
        assert!(read_cache(&p).unwrap().at_ms > 5);

        // picked while the lookup that read `old` was still running
        let pick = CacheEntry { at_ms: 7, picked: true, list: vec![named("pick", true, false, 200.0)], ..Default::default() };
        write_cache(&p, &pick);
        note_empty_refresh(&p, old.clone(), None, true, true);
        assert!(!save_unless_picked(&p, &refreshed(Some(&old), vec![named("new", true, true, 200.0)], None, 200.0, true, true)));
        let e = read_cache(&p).unwrap();
        assert!(e.picked && e.at_ms == 7);
        assert_eq!(names(&e), ["pick"]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn first_match_from_0_3_stays_first() {
        let p = std::env::temp_dir().join(format!("liriko-keep-{}.json", std::process::id()));
        // written by 0.3: a bare list, first match without timed lines
        let old = vec![named("old", false, false, 200.0), named("old2", false, false, 200.0)];
        std::fs::write(&p, serde_json::to_string(&old).unwrap()).unwrap();

        let e = read_cache(&p).unwrap();
        assert!(needs_refresh(&e, 0, true, true), "still looked up again");
        write_cache(&p, &refreshed(Some(&e), vec![named("timed", true, false, 200.0)], None, 200.0, true, true));
        let e = read_cache(&p).unwrap(); // 0.4 format now
        assert_eq!(names(&e), ["old", "timed", "old2"]);

        // an online "nothing found" in between must not lose the note
        note_empty_refresh(&p, e, None, true, true);
        let e = read_cache(&p).unwrap();
        // the lookup can also return the old match again
        let better = vec![named("words", true, true, 200.0), old[0].clone()];
        write_cache(&p, &refreshed(Some(&e), better, None, 200.0, true, true));
        let e = read_cache(&p).unwrap();
        assert_eq!(names(&e), ["old", "words", "timed", "old2"]);
        assert!(!e.picked);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn new_results_still_go_first_in_0_4_files() {
        let e: CacheEntry = serde_json::from_str(r#"{"atMs":5,"trackSec":200.0,"list":[]}"#).unwrap();
        assert!(!e.keep_first, "0.4 files without the note");
        let e = CacheEntry { list: vec![named("old", true, false, 200.0)], ..e };
        let e = refreshed(Some(&e), vec![named("new", true, true, 200.0)], None, 200.0, true, true);
        assert_eq!(names(&e), ["new", "old"]);
        assert!(!e.keep_first);
        assert_eq!(names(&refreshed(None, vec![named("new", true, false, 200.0)], None, 200.0, true, true)), ["new"]);
    }

    #[test]
    fn a_remix_does_not_overwrite_lyrics_from_0_3() {
        let old = |list| CacheEntry { keep_first: true, list, ..Default::default() };
        let song = old(vec![named("a", true, false, 200.0)]);
        assert!(!kept_for_other_version(&song, 205.0));
        assert!(kept_for_other_version(&song, 370.0), "the remix gets its own file");
        // a pick of another length, in front of what the lookup had found for this song
        let picked = old(vec![named("pick", true, false, 300.0), named("a", true, false, 200.0)]);
        assert!(same_version(&picked, 200.0));
        assert!(same_version(&old(vec![named("a", true, false, 0.0)]), 200.0), "no lengths known");
    }

    #[test]
    fn failed_refresh_is_not_an_attempt() {
        let p = std::env::temp_dir().join(format!("liriko-refresh-{}.json", std::process::id()));
        let old = CacheEntry { at_ms: 5, list: vec![cand(false, false, 200.0)], ..Default::default() };
        write_cache(&p, &old);
        for why in [Fail::Offline, Fail::Refused] {
            note_empty_refresh(&p, old.clone(), Some(why), true, true);
            let e = read_cache(&p).unwrap();
            assert!(e.at_ms == 5 && !e.musixmatch && !e.karaoke, "{why:?}: file must stay as it was");
        }
        note_empty_refresh(&p, old, None, true, true); // online, nothing found
        let e = read_cache(&p).unwrap();
        assert!(e.at_ms > 5 && e.musixmatch && e.karaoke);
        assert_eq!(e.list.len(), 1, "saved lyrics are kept");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn a_partly_failed_lookup_is_repeated_on_the_next_play() {
        let p = std::env::temp_dir().join(format!("liriko-partly-{}.json", std::process::id()));
        let due = |e: &CacheEntry| needs_refresh(e, 0, true, true);
        let plain = || vec![named("plain", false, false, 200.0)];
        for why in [Fail::Offline, Fail::Refused] {
            write_cache(&p, &refreshed(None, plain(), Some(why), 200.0, true, true));
            assert!(due(&read_cache(&p).unwrap()), "{why:?}: ask again");
        }
        let partly = read_cache(&p).unwrap();
        // everyone answered this time: back to the 12 hours, with or without a match
        assert!(!due(&refreshed(Some(&partly), plain(), None, 200.0, true, true)));
        note_empty_refresh(&p, partly.clone(), None, true, true);
        assert!(!due(&read_cache(&p).unwrap()));
        // timed lyrics are what we wanted: a failure next to them doesn't matter
        let timed = vec![named("timed", true, false, 200.0)];
        assert!(!due(&refreshed(Some(&partly), timed, Some(Fail::Offline), 200.0, true, true)));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn remix_does_not_reuse_the_original() {
        let e = CacheEntry { track_sec: 210.0, list: vec![cand(true, false, 210.0)], ..Default::default() };
        assert!(same_version(&e, 214.0), "a few seconds off is the same recording");
        assert!(!same_version(&e, 370.0), "extended mix");
        assert!(same_version(&e, 0.0), "player gave no length: can't tell, trust the cache");
        let old = CacheEntry { list: vec![cand(true, false, 210.0)], ..Default::default() };
        assert!(!same_version(&old, 370.0), "old files fall back to the candidate's own length");
    }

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

    #[test]
    fn search_pick_refuses_a_different_song() {
        assert!(pick_target(Some("song-a"), "song-a").is_ok());
        assert!(pick_target(None, "song-a").is_ok(), "searching before playing still works");
        assert!(pick_target(Some("song-a"), "song-b").is_err(), "skipping to another song rejects stale pick");
    }

    #[test]
    fn failed_musixmatch_next_to_plain_lyrics_retries_on_next_play() {
        let e = refreshed(None, vec![cand(false, false, 180.0)], Some(Fail::Refused), 180.0, true, true);
        assert!(e.incomplete);
        assert!(needs_refresh(&e, 1_000, true, true), "failed Musixmatch does not freeze plain lyrics for 12h");
    }
}
