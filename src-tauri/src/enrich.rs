//! Romanization + English translation: Azure first (azure.rs, the user's own key), then
//! Google's public translate endpoint (dt=t gives translation, dt=rm gives source
//! transliteration for ja/ko/zh...).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{LazyLock, Mutex};

use crate::azure::{Azure, AZURE};

/// Romanization + translation for one set of lyric lines, saved per song so a replay
/// needs no network. `*_ok` false = something failed (rate limit, offline): retry later.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Memo {
    pub sig: String,
    /// The lines themselves (lets you read the cache file; used by the local debug script).
    #[serde(default)]
    pub texts: Vec<String>,
    pub lang: Option<String>,
    pub roman: Vec<Option<String>>,
    pub trans: Vec<Option<String>>,
    /// Per line: romanization came from Google (trusted), not the offline fallback.
    #[serde(default)]
    pub roman_firm: Vec<bool>,
    pub roman_ok: bool,
    pub trans_ok: bool,
    pub at_ms: i64,
    /// The last run failed because Google couldn't be reached, not because it refused.
    #[serde(default)]
    pub offline: bool,
    /// In the last run Azure couldn't be reached and Google refused. Not saved: it only
    /// keeps the song on screen asking.
    #[serde(skip)]
    pub azure_down: bool,
}

impl Memo {
    /// Nothing left to fetch for these needs.
    pub fn complete(&self, need_roman: bool) -> bool {
        self.trans_ok && (self.roman_ok || !need_roman)
    }

    /// Time left of the 5 minutes to leave Google alone after an answer that wasn't enough.
    /// Being offline is no reason to wait. Still counts after a restart, unlike `Pause`.
    pub fn wait_ms(&self, now: i64) -> Option<i64> {
        let left = self.at_ms + 5 * MIN_MS - now;
        // more than 5 minutes left = the PC clock was set back
        (!self.offline && (1..=5 * MIN_MS).contains(&left)).then_some(left)
    }
}

/// Stable fingerprint of the lines (FNV-1a), so a memo is only reused for the same lyrics.
pub fn signature(texts: &[String]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for t in texts {
        for b in t.trim().bytes().chain(std::iter::once(b'\n')) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{:016x}", h)
}

/// Most text in one request to Google, line breaks included.
// LEARN(human): 5000, because the longest song saved so far needs about 4300: every song so far
// fits in one request. Counted in bytes, not letters: one Hindi or Japanese letter takes 3.
const BATCH_BYTES: usize = 5000;

/// Cut the lines into as few requests as possible. A line is never cut in two.
pub(crate) fn batches(lines: &[String]) -> Vec<&[String]> {
    let mut out = Vec::new();
    let (mut start, mut size) = (0, 0);
    for (i, line) in lines.iter().enumerate() {
        if i > start && size + line.len() > BATCH_BYTES {
            out.push(&lines[start..i]);
            (start, size) = (i, 0);
        }
        size += line.len() + 1;
    }
    if start < lines.len() {
        out.push(&lines[start..]);
    }
    out
}

fn is_lyric(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && t.chars().any(|c| c.is_alphanumeric())
}

/// Why a request failed (Google here, LRCLib in lyrics.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fail {
    /// No answer at all (no network, connection dropped, timeout): fine to retry soon.
    Offline,
    /// The server answered, but with an error (429 rate limit) or an unreadable body: wait.
    Refused,
}

/// Sort a failed request. `answered` = response headers had arrived.
pub fn fail_kind(answered: bool, timed_out: bool) -> Fail {
    // LEARN(human): only "nobody answered" counts as offline. A bad reply means someone
    // did answer, so we stay polite and keep the long wait.
    if !answered || timed_out {
        Fail::Offline
    } else {
        Fail::Refused
    }
}

const MIN_MS: i64 = 60 * 1000;

/// How long to leave Google alone after refusal number `n` in a row (from 0).
fn pause_ms(n: usize) -> i64 {
    // LEARN(human): short first, because a refusal is sometimes over in minutes; then
    // longer, because asking again and again gets us nothing but more refusals.
    [5, 15].get(n).copied().unwrap_or(60) * MIN_MS
}

/// The wait after a refusal, shared by all songs. Kept in memory only.
#[derive(Default)]
pub(crate) struct Pause {
    until_ms: i64,
    /// Refusals since the last good answer.
    refusals: usize,
    /// This pause still has to be shown to the user.
    unseen: bool,
}

impl Pause {
    fn active(&self, now: i64) -> bool {
        // Never longer than the longest pause, even if the PC clock was set back.
        now < self.until_ms && self.until_ms - now <= pause_ms(usize::MAX)
    }

    /// Returns the length of the new pause. None = already pausing (the refused request
    /// was sent before the pause began), which must not make the wait longer.
    pub(crate) fn refused(&mut self, now: i64) -> Option<i64> {
        if self.active(now) {
            return None;
        }
        let ms = pause_ms(self.refusals);
        self.refusals += 1;
        self.until_ms = now + ms;
        self.unseen = true;
        Some(ms)
    }

    /// When the pause ends, or None when there is none.
    pub(crate) fn until(&self, now: i64) -> Option<i64> {
        self.active(now).then_some(self.until_ms)
    }

    /// The end of a pause nobody was told about yet: gives it once, then None.
    fn news(&mut self, now: i64) -> Option<i64> {
        // LEARN(human): one message per pause. Songs skipped during it stay quiet, or
        // every new song would bring the same bad news again.
        let fresh = std::mem::take(&mut self.unseen);
        self.until(now).filter(|_| fresh)
    }

    pub(crate) fn answered(&mut self, now: i64) {
        if !self.active(now) {
            self.refusals = 0;
        }
    }
}

/// Where translations come from, and whether we may ask right now.
pub struct Google {
    url: String,
    pause: Mutex<Pause>,
    /// Tests put a clock here that they can move, so they need no real waiting.
    now: Box<dyn Fn() -> i64 + Send + Sync>,
}

static GOOGLE: LazyLock<Google> = LazyLock::new(|| Google::new("https://translate.googleapis.com/translate_a/single"));

/// End of the current pause (ms since 1970), for Settings.
pub fn pause_until() -> Option<i64> {
    GOOGLE.pause.lock().unwrap().until((GOOGLE.now)())
}

/// The same, but only once per pause: for the message over the lyrics.
pub fn pause_news() -> Option<i64> {
    GOOGLE.pause.lock().unwrap().news((GOOGLE.now)())
}

impl Google {
    pub(crate) fn new(url: &str) -> Self {
        Google { url: url.to_string(), pause: Mutex::default(), now: Box::new(crate::util::now_ms) }
    }

    fn paused(&self) -> bool {
        self.pause.lock().unwrap().active((self.now)())
    }

    /// How long this song must still wait before it may ask. None = it may ask now.
    fn wait_ms(&self, prior: Option<&Memo>) -> Option<i64> {
        let now = (self.now)();
        let pause = self.pause.lock().unwrap().until(now).map(|until| until - now);
        pause.or_else(|| prior.and_then(|m| m.wait_ms(now)))
    }

    /// Every request to Google goes through here, so none can slip past the pause.
    async fn ask(&self, http: &reqwest::Client, parts: &[&str], q: &str) -> Result<reqwest::Response, (Fail, String)> {
        if self.paused() {
            return Err((Fail::Refused, "not sent, Google refused a short while ago".into()));
        }
        let resp = http
            .post(&self.url)
            .query(&[("client", "gtx"), ("sl", "auto"), ("tl", "en")])
            .query(&parts.iter().map(|p| ("dt", *p)).collect::<Vec<_>>())
            .form(&[("q", q)])
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .map_err(|e| (fail_kind(false, e.is_timeout()), e.to_string()))?;
        let now = (self.now)();
        match resp.error_for_status() {
            Ok(resp) => {
                self.pause.lock().unwrap().answered(now);
                Ok(resp)
            }
            Err(e) => {
                if let Some(ms) = self.pause.lock().unwrap().refused(now) {
                    crate::log::write("GOOGLE", &format!("refused: no requests for {} min", ms / MIN_MS));
                }
                Err((Fail::Refused, e.to_string()))
            }
        }
    }
}

async fn translate_chunk(google: &Google, http: &reqwest::Client, q: &str) -> Result<(Option<String>, String, String), (Fail, String)> {
    let v: Value = google
        .ask(http, &["t", "rm"], q)
        .await?
        .json()
        .await
        .map_err(|e| (fail_kind(true, e.is_timeout()), e.to_string()))?;
    let mut trans = String::new();
    let mut roman = String::new();
    if let Some(segs) = v[0].as_array() {
        for seg in segs {
            if let (Some(t), Some(_)) = (seg[0].as_str(), seg[1].as_str()) {
                trans.push_str(t);
            } else if let Some(r) = seg[3].as_str() {
                roman.push_str(r);
            }
        }
    }
    Ok((v[2].as_str().map(String::from), trans, roman))
}

fn split_lines(s: &str, n: usize) -> Option<Vec<String>> {
    let parts: Vec<String> = s.split('\n').map(|l| l.trim().to_string()).collect();
    if parts.len() == n {
        Some(parts)
    } else if parts.len() == n + 1 && parts.last().is_some_and(|l| l.is_empty()) {
        Some(parts[..n].to_vec())
    } else {
        None
    }
}

enum Single {
    Got(String),
    Empty,
    /// Network error or Google said no (429 rate limit): stop asking for this song.
    Blocked(Fail),
}

/// Romanization for a single line (used when the batch result can't be split per line).
async fn google_roman_line(google: &Google, http: &reqwest::Client, line: &str) -> Single {
    let resp = match google.ask(http, &["rm"], line).await {
        Ok(resp) => resp,
        Err((why, _)) => return Single::Blocked(why),
    };
    let Ok(v) = resp.json::<Value>().await else { return Single::Empty };
    let mut roman = String::new();
    for seg in v[0].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        if let Some(r) = seg[3].as_str() {
            roman.push_str(r);
        }
    }
    let roman = roman.split_whitespace().collect::<Vec<_>>().join(" ");
    if !roman.is_empty() && roman != line.trim() {
        Single::Got(roman)
    } else {
        Single::Empty
    }
}

pub async fn pause(ms: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_millis(ms))).await;
}

/// The song on screen, as `keep_asking` needs it (tests use a pretend one).
pub trait Song {
    /// Still on screen, and could Google still add something?
    fn wanted(&mut self, prior: Option<&Memo>) -> bool;
    /// Ask Google once, then save and show the answer.
    async fn ask(&mut self, prior: Option<&Memo>) -> Memo;
    async fn sleep(&mut self, ms: u64);
    /// Is the music playing, not paused?
    fn playing(&self) -> bool;
}

/// What the user would see of an answer.
pub struct Want<'a> {
    pub roman: bool,
    pub translate: bool,
    /// Languages under "Don't translate".
    pub excluded: &'a [String],
}

/// The translation services that are switched on.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    azure: Option<&'a Azure>,
    google: Option<&'a Google>,
}

impl Sources<'static> {
    pub fn of(s: &crate::state::Settings) -> Self {
        Sources { azure: (s.azure && AZURE.has_key()).then(|| &*AZURE), google: s.google.then(|| &*GOOGLE) }
    }
}

#[cfg(test)]
impl<'a> Sources<'a> {
    pub fn pair(azure: &'a Azure, google: &'a Google) -> Self {
        Sources { azure: Some(azure), google: Some(google) }
    }
    pub fn azure_only(azure: &'a Azure) -> Self {
        Sources { azure: Some(azure), google: None }
    }
}

impl Sources<'_> {
    pub fn any(&self) -> bool {
        self.azure.is_some() || self.google.is_some()
    }

    /// How long until the first of them may be asked for this song. None = now.
    fn wait_ms(&self, prior: Option<&Memo>) -> Option<i64> {
        let azure = self.azure.map(|a| a.wait_ms());
        let google = self.google.map(|g| g.wait_ms(prior));
        // None sorts before Some: a service that is ready wins
        azure.into_iter().chain(google).min().flatten()
    }

    /// Fill in romanization + translation for `texts`, starting from what `prior` already has.
    /// Always returns a memo (possibly partial); never throws away earlier results.
    pub async fn run(&self, http: &reqwest::Client, texts: &[String], want: &Want<'_>, prior: Option<&Memo>) -> Memo {
        let google = self.google.filter(|g| g.wait_ms(prior).is_none());
        let mut memo = None;
        if let Some(azure) = self.azure.filter(|a| a.wait_ms().is_none()) {
            let m = azure.run(texts, want, prior).await;
            // LEARN(human): Azure goes first because it is the official one, with the user's own
            // key. Google only gets the song when Azure left something open.
            if m.complete(want.roman) || !worth_asking(texts, want.roman, want.translate, want.excluded, Some(&m)) {
                return m;
            }
            memo = Some(m);
        }
        match google {
            Some(g) => {
                let azure_down = memo.as_ref().is_some_and(|m| m.offline);
                let mut m = run_with(g, http, texts, want.roman, memo.as_ref().or(prior)).await;
                // LEARN(human): the memo has room for one reason, and Google's "no" replaced
                // Azure's "no connection". This keeps the second reason, so Azure gets another try.
                m.azure_down = azure_down && g.paused();
                m
            }
            None => memo.unwrap_or_else(|| begin(texts, prior)),
        }
    }
}

/// Ask for this song's translation. While every service pauses or can't be reached, wait and
/// ask again, for as long as the song is wanted. Nothing is asked while the music is paused.
pub async fn keep_asking(sources: Sources<'_>, song: &mut impl Song, need_roman: bool, mut prior: Option<Memo>) {
    const STEP_MS: i64 = 15 * 1000;
    const PAUSED_STEP_MS: u64 = 1000;
    let mut offline_tries = 0;
    loop {
        // LEARN(human): don't sleep the whole pause in one go. Short naps with a look at the
        // clock notice a new song soon, and still end on time if the PC slept meanwhile.
        while let Some(left) = sources.wait_ms(prior.as_ref()) {
            song.sleep(left.min(STEP_MS) as u64).await;
            if !song.wanted(prior.as_ref()) {
                return;
            }
        }
        // LEARN(human): a paused song can stay on screen all night. So nothing is sent until the
        // music plays again; short naps here, so the translation comes right after "play".
        while !song.playing() {
            song.sleep(PAUSED_STEP_MS).await;
            if !song.wanted(prior.as_ref()) {
                return;
            }
        }
        let memo = song.ask(prior.as_ref()).await;
        if memo.complete(need_roman) {
            return;
        }
        if sources.wait_ms(prior.as_ref()).is_some() {
            offline_tries = 0; // refused: the wait above lasts until this pause ends
        } else if memo.offline || memo.azure_down {
            song.sleep(crate::lyrics::retry_wait_secs(offline_tries) * 1000).await;
            offline_tries += 1;
            if !song.wanted(Some(&memo)) {
                return;
            }
        } else {
            return; // answered, but not usable: asking again now would bring the same
        }
        prior = Some(memo);
    }
}

/// Instant offline romanization (no network), shown while Google is still answering.
pub fn offline(texts: &[String]) -> Memo {
    let japanese = texts.iter().any(|t| crate::translit::has_kana(t));
    Memo {
        sig: signature(texts),
        roman: texts
            .iter()
            .map(|t| if crate::translit::needs_roman(t) { crate::translit::romanize(t.trim(), japanese) } else { None })
            .collect(),
        trans: vec![None; texts.len()],
        ..Default::default()
    }
}

/// Is a translation from this language ever shown?
pub fn translatable(lang: &str, excluded: &[String]) -> bool {
    lang != "en" && !excluded.iter().any(|e| e.eq_ignore_ascii_case(lang))
}

/// Could Google add anything the user would see? False for songs that need no translation
/// (English, a language under "Don't translate", or translation off) and whose
/// romanization is saved already or can be made on this PC.
pub fn worth_asking(texts: &[String], need_roman: bool, translate: bool, excluded: &[String], prior: Option<&Memo>) -> bool {
    let lang = prior.and_then(|m| m.lang.as_deref()).or_else(|| crate::lang::guess(texts));
    // LEARN(human): an unknown language counts as "translate it": one request too many is
    // better than a translation that never comes.
    if translate && lang.is_none_or(|l| translatable(l, excluded)) {
        return true;
    }
    let japanese = texts.iter().any(|t| crate::translit::has_kana(t));
    let saved = |i: usize| prior.is_some_and(|m| m.roman.get(i).is_some_and(|r| r.is_some()));
    need_roman
        && texts.iter().enumerate().any(|(i, t)| {
            crate::translit::needs_roman(t)
                && !saved(i)
                && crate::translit::romanize(t.trim(), japanese).is_none_or(|r| crate::translit::needs_roman(&r))
        })
}

/// Most lines we look up one by one per song (keeps request count sane).
const MAX_SINGLE_LOOKUPS: usize = 60;

/// The memo to fill in: a copy of `prior` when it is for the same lines, else an empty one.
pub(crate) fn begin(texts: &[String], prior: Option<&Memo>) -> Memo {
    let n = texts.len();
    let sig = signature(texts);
    let prior = prior.filter(|m| m.sig == sig && m.roman.len() == n && m.trans.len() == n);
    let mut memo = prior.cloned().unwrap_or(Memo {
        sig,
        roman: vec![None; n],
        trans: vec![None; n],
        ..Default::default()
    });
    if memo.roman_firm.len() != n {
        memo.roman_firm = vec![false; n];
    }
    memo.offline = false; // `prior` may carry the last run's answer
    memo.azure_down = false;
    memo.texts = texts.iter().map(|t| t.trim().to_string()).collect();
    memo
}

/// Unique lyric lines only (choruses repeat a lot).
pub(crate) fn uniq_lines(texts: &[String]) -> Vec<String> {
    let mut uniq: Vec<String> = Vec::new();
    for t in texts {
        let t = t.trim().to_string();
        if is_lyric(&t) && !uniq.contains(&t) {
            uniq.push(t);
        }
    }
    uniq
}

async fn run_with(google: &Google, http: &reqwest::Client, texts: &[String], need_roman: bool, prior: Option<&Memo>) -> Memo {
    let mut memo = begin(texts, prior);
    memo.at_ms = (google.now)();
    let mut fails: Vec<Fail> = Vec::new();
    let uniq = uniq_lines(texts);
    let idx_of = |line: &str| texts.iter().position(|t| t.trim() == line);
    let firm = |m: &Memo, line: &str| idx_of(line).is_some_and(|i| m.roman_firm[i] && m.roman[i].is_some());

    let mut map_trans: Vec<(String, String)> = Vec::new();
    // line -> (romanization, from Google?)
    let mut map_roman: Vec<(String, String, bool)> = Vec::new();
    let mut google_ok = memo.trans_ok;

    // 1) Google, the whole song in one request if it fits (skipped when translation is already saved).
    if !memo.trans_ok || (need_roman && !memo.roman_ok) {
        let mut all_ok = true;
        for chunk in batches(&uniq) {
            let q = chunk.join("\n");
            match translate_chunk(google, http, &q).await {
                Ok((l, t, r)) => {
                    google_ok = true;
                    if memo.lang.is_none() {
                        memo.lang = l.map(|c| c.to_lowercase().split('-').next().unwrap_or("").to_string()).filter(|c| !c.is_empty());
                    }
                    match split_lines(&t, chunk.len()) {
                        Some(lines) => map_trans.extend(chunk.iter().cloned().zip(lines)),
                        None => all_ok = false,
                    }
                    if let Some(lines) = split_lines(&r, chunk.len()) {
                        map_roman.extend(chunk.iter().cloned().zip(lines).map(|(k, v)| (k, v, true)));
                    }
                }
                Err((why, e)) => {
                    crate::log::write("GOOGLE", &format!("batch failed: {e}"));
                    fails.push(why);
                    all_ok = false;
                    break; // offline or rate-limited: don't keep hammering
                }
            }
        }
        if all_ok && google_ok {
            memo.trans_ok = true;
        }
    }

    // 2) + 3) romanization for every non-Latin line still missing one:
    //    saved result, batch result, Google line by line, then the offline romanizer.
    if need_roman {
        let song_is_japanese = memo.lang.as_deref() == Some("ja") || uniq.iter().any(|l| crate::translit::has_kana(l));
        let mut singles = 0;
        let mut blocked = !google_ok || !fails.is_empty(); // a batch just failed: no single lines either
        let mut all_google = true;
        for line in uniq.iter().filter(|l| crate::translit::needs_roman(l)) {
            if firm(&memo, line) {
                continue;
            }
            if map_roman.iter().any(|(k, v, _)| k == line && !v.is_empty() && v != line) {
                continue;
            }
            let mut r = None;
            let mut from_google = false;
            let mut answered = false;
            // Japanese with the offline dictionary: no need to ask Google line by line.
            if song_is_japanese && crate::jadict::available() {
                if let Some(v) = crate::translit::romanize(line, true) {
                    map_roman.retain(|(k, _, _)| k != line);
                    map_roman.push((line.clone(), v, false));
                    continue;
                }
            }
            if !blocked && singles < MAX_SINGLE_LOOKUPS {
                if singles > 0 {
                    pause(120).await; // gentle on Google
                }
                singles += 1;
                match google_roman_line(google, http, line).await {
                    Single::Got(v) => {
                        r = Some(v);
                        from_google = true;
                        answered = true;
                    }
                    Single::Empty => answered = true, // Google has none: asking again won't help
                    Single::Blocked(why) => {
                        crate::log::write("GOOGLE", "line lookup refused (rate limit or offline)");
                        fails.push(why);
                        blocked = true;
                    }
                }
            }
            if !answered {
                all_google = false;
            }
            if r.is_none() {
                // offline romanizer, else whatever we had before
                r = crate::translit::romanize(line, song_is_japanese)
                    .or_else(|| idx_of(line).and_then(|i| memo.roman[i].clone()));
            }
            if let Some(r) = r {
                map_roman.retain(|(k, _, _)| k != line);
                map_roman.push((line.clone(), r, from_google));
            }
        }
        memo.roman_ok = google_ok && all_google; // a blocked line has cleared all_google
    }

    // One refusal is enough to keep the long wait.
    memo.offline = !fails.is_empty() && !fails.contains(&Fail::Refused);

    for (i, text) in texts.iter().enumerate() {
        let key = text.trim();
        if let Some((_, v)) = map_trans.iter().find(|(k, _)| k == key) {
            if !v.is_empty() && !v.eq_ignore_ascii_case(key) {
                memo.trans[i] = Some(v.clone());
            }
        }
        // Latin lines (e.g. English lines in a Japanese song) need no romanization.
        if need_roman && crate::translit::needs_roman(key) {
            if let Some((_, v, g)) = map_roman.iter().find(|(k, _, _)| k == key) {
                if !v.is_empty() && v != key {
                    memo.roman[i] = Some(v.clone());
                    memo.roman_firm[i] = *g;
                }
            }
        }
    }
    memo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_ignores_outer_spaces_but_not_order() {
        let a = vec!["夜明け ".to_string(), "Hello".to_string()];
        let b = vec!["夜明け".to_string(), " Hello".to_string()];
        let c = vec!["Hello".to_string(), "夜明け".to_string()];
        assert_eq!(signature(&a), signature(&b));
        assert_ne!(signature(&a), signature(&c));
    }

    #[test]
    fn offline_romanizes_only_non_latin_lines() {
        let m = offline(&["きみのこえ".to_string(), "Hello".to_string()]);
        assert!(m.roman[0].is_some());
        assert!(m.roman[1].is_none());
        assert!(!m.complete(true));
    }

    #[test]
    fn a_whole_song_fits_in_one_batch() {
        let sizes = |lines: &[String]| batches(lines).iter().map(|b| b.len()).collect::<Vec<_>>();
        // 68 Hindi lines, 4351 bytes: a little more than the longest song saved so far
        let hindi = vec!["तुम ही देखो ना यह क्या हो".to_string(); 68];
        let bytes = hindi.join("\n").len();
        assert!((4300..=BATCH_BYTES).contains(&bytes), "{bytes}");
        assert_eq!(sizes(&hindi), [68]);

        assert!(sizes(&[]).is_empty(), "no lines, no request");
        // 99 + 1 line break each: 50 lines are 4999 bytes, the 51st doesn't fit
        assert_eq!(sizes(&vec!["a".repeat(99); 120]), [50, 50, 20]);
        assert_eq!(sizes(&["a".repeat(4999), "".into(), "b".into()]), [2, 1], "exactly full");
        assert_eq!(sizes(&["a".into(), "b".repeat(6000), "c".into()]), [1, 1, 1], "a huge line goes alone");
    }

    #[test]
    fn google_is_asked_only_when_it_can_help() {
        let ask = |lines: &[&str], roman, translate, excluded: &str, prior: Option<&Memo>| {
            let texts: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
            worth_asking(&texts, roman, translate, &[excluded.to_string()], prior)
        };
        let english = ["I know you're waiting", "Under the open sky", "Don't look back", "It's all that we need"];
        assert!(!ask(&english, true, true, "", None), "English");
        let (korean, hindi) = (["안녕하세요", "사랑해"], ["तुम ही देखो ना"]);
        assert!(ask(&korean, true, true, "", None));
        assert!(!ask(&korean, true, true, "KO", None), "under Don't translate, romanized on this PC");
        assert!(!ask(&korean, true, false, "", None), "translation off, romanized on this PC");
        assert!(ask(&hindi, true, false, "", None), "only Google can romanize Hindi today");
        assert!(!ask(&hindi, false, false, "", None), "nothing wanted");
        assert!(ask(&["你好", "안녕 तुम"], true, false, "", None), "one line has a part we can't do");

        let saved = Memo { lang: Some("hi".into()), roman: vec![Some("tum hi dekho na".into())], ..Default::default() };
        assert!(!ask(&hindi, true, true, "hi", Some(&saved)), "language and romanization known from last time");
        assert!(ask(&hindi, true, true, "", Some(&saved)), "translation still missing");
    }

    #[test]
    fn only_no_answer_counts_as_offline() {
        assert_eq!(fail_kind(false, false), Fail::Offline); // couldn't connect
        assert_eq!(fail_kind(false, true), Fail::Offline); // timed out
        assert_eq!(fail_kind(true, true), Fail::Offline); // timed out halfway through the reply
        assert_eq!(fail_kind(true, false), Fail::Refused); // reply made no sense
    }

    #[test]
    fn old_memo_without_offline_flag_loads() {
        let old = r#"{"sig":"x","lang":null,"roman":[null],"trans":[null],"roman_ok":false,"trans_ok":false,"at_ms":5}"#;
        let m: Memo = serde_json::from_str(old).expect("0.3 memo");
        assert!(!m.offline);
        assert_eq!(m.at_ms, 5);
    }

    #[test]
    fn run_marks_offline_and_clears_it_again() {
        // a proxy port nobody listens on = no network, for this client only
        let dead = reqwest::Proxy::all("http://127.0.0.1:1").unwrap();
        let http = reqwest::Client::builder().proxy(dead).build().unwrap();
        let texts = vec!["तुम ही देखो ना".to_string()];
        let failed = tauri::async_runtime::block_on(run_with(&Google::new("http://127.0.0.1:1/"), &http, &texts, true, None));
        assert!(failed.offline && !failed.trans_ok);

        let prior = Memo { trans_ok: true, ..failed };
        let next = tauri::async_runtime::block_on(run_with(&Google::new("http://127.0.0.1:1/"), &http, &texts, false, Some(&prior)));
        assert!(!next.offline, "nothing failed this time: the old flag must not stick");
    }

    /// A local server that answers request after request: `replies` in order, then the last
    /// one again. `HANGS_UP` closes the connection without an answer, like a dropped network.
    /// Returns its address and a counter of the requests it got.
    fn fake_google(replies: &[(&'static str, &'static str)]) -> (Google, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let google = Google::new(&format!("http://{}/", server.local_addr().unwrap()));
        let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (seen, replies) = (count.clone(), replies.to_vec());
        std::thread::spawn(move || {
            for c in server.incoming() {
                let mut c = c.unwrap();
                let n = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let (status, body) = replies[n.min(replies.len() - 1)];
                let _ = c.read(&mut [0; 16384]);
                if status.is_empty() {
                    continue;
                }
                let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (google, count)
    }

    const NO: (&str, &str) = ("429 Too Many Requests", "");
    const HANGS_UP: (&str, &str) = ("", "");

    fn song(google: &Google, texts: &[&str], prior: Option<&Memo>) -> Memo {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let texts: Vec<String> = texts.iter().map(|t| t.to_string()).collect();
        tauri::async_runtime::block_on(run_with(google, &http, &texts, true, prior))
    }

    #[test]
    fn one_refusal_stops_the_next_songs_until_the_pause_ends() {
        let ok = ("200 OK", r#"[[["Come","आओ"],[null,null,null,"aao"]],null,"hi"]"#);
        let (google, count) = fake_google(&[NO, ok]);
        let asked = || count.load(std::sync::atomic::Ordering::SeqCst);

        let first = song(&google, &["तुम ही देखो ना"], None);
        assert!(!first.trans_ok && !first.offline);
        song(&google, &["चलो"], None);
        song(&google, &["सुनो"], None);
        assert_eq!(asked(), 1, "other songs must not ask during the pause");
        let news = || google.pause.lock().unwrap().news(crate::util::now_ms());
        assert!(news().is_some());
        assert_eq!(news(), None, "one message per pause");

        google.pause.lock().unwrap().until_ms = 0; // the pause is over
        let later = song(&google, &["आओ"], None);
        assert_eq!(asked(), 2);
        assert_eq!(later.trans[0].as_deref(), Some("Come"));
        assert_eq!(google.pause.lock().unwrap().refusals, 0, "a good answer starts the count again");
    }

    /// A song in front of a fake Google, with a clock that only moves when it sleeps.
    struct Playing<'a> {
        azure: Option<&'a Azure>,
        google: &'a Google,
        clock: std::sync::Arc<std::sync::atomic::AtomicI64>,
        /// Another song starts at this time.
        leaves_at: i64,
        /// The PC sleeps this long during the first nap.
        pc_sleeps: i64,
        /// The music is paused from .. until these times.
        paused: std::ops::Range<i64>,
        /// When it asked, in ms.
        asked_at: Vec<i64>,
        memo: Option<Memo>,
        messages: usize,
    }

    impl<'a> Playing<'a> {
        fn sources(&self) -> Sources<'a> {
            Sources { azure: self.azure, google: Some(self.google) }
        }
        fn now(&self) -> i64 {
            self.clock.load(std::sync::atomic::Ordering::SeqCst)
        }
        fn play(&mut self, prior: Option<Memo>) {
            tauri::async_runtime::block_on(keep_asking(self.sources(), self, true, prior));
        }
    }

    const LINE: &str = "आओ";
    const T0: i64 = 1_000 * MIN_MS;
    const YES: (&str, &str) = ("200 OK", r#"[[["Come","आओ"],[null,null,null,"aao"]],null,"hi"]"#);

    impl Song for Playing<'_> {
        fn wanted(&mut self, _: Option<&Memo>) -> bool {
            self.now() < self.leaves_at
        }
        async fn ask(&mut self, prior: Option<&Memo>) -> Memo {
            self.asked_at.push(self.now() - T0);
            let http = reqwest::Client::builder().no_proxy().build().unwrap();
            let want = Want { roman: true, translate: true, excluded: &[] };
            let memo = self.sources().run(&http, &[LINE.to_string()], &want, prior).await;
            self.messages += self.google.pause.lock().unwrap().news(self.now()).is_some() as usize;
            self.memo = Some(memo.clone());
            memo
        }
        async fn sleep(&mut self, ms: u64) {
            assert!(ms <= 120_000, "naps stay short");
            let ms = ms as i64 + std::mem::take(&mut self.pc_sleeps);
            self.clock.fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
        }
        fn playing(&self) -> bool {
            !self.paused.contains(&self.now())
        }
    }

    /// Runs `f` with a song in front of a fake Google; returns the requests that got there.
    fn play_with(replies: &[(&'static str, &'static str)], f: impl FnOnce(&mut Playing)) -> usize {
        let (mut google, count) = fake_google(replies);
        let clock = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(T0));
        let c = clock.clone();
        google.now = Box::new(move || c.load(std::sync::atomic::Ordering::SeqCst));
        f(&mut Playing { azure: None, google: &google, clock, leaves_at: i64::MAX, pc_sleeps: 0, paused: 0..0, asked_at: vec![], memo: None, messages: 0 });
        count.load(std::sync::atomic::Ordering::SeqCst)
    }

    #[test]
    fn a_refused_song_asks_again_when_each_pause_ends() {
        let sent = play_with(&[NO, NO, NO, YES], |s| {
            s.play(None);
            assert_eq!(s.asked_at, [0, 5 * MIN_MS, 20 * MIN_MS, 80 * MIN_MS], "pauses of 5, 15 and 60 min");
            assert_eq!(s.messages, 3, "one message per pause");
            assert_eq!(s.memo.as_ref().unwrap().trans[0].as_deref(), Some("Come"));
        });
        assert_eq!(sent, 4);
    }

    #[test]
    fn a_song_started_during_a_pause_asks_once_when_it_ends() {
        let sent = play_with(&[YES], |s| {
            s.google.pause.lock().unwrap().refused(T0 - 2 * MIN_MS); // another song was refused
            s.play(None);
            assert_eq!(s.asked_at, [3 * MIN_MS]);
        });
        assert_eq!(sent, 1);
    }

    #[test]
    fn a_song_played_again_during_a_pause_still_gets_its_turn() {
        // saved a moment after the pause began, so its own 5 minutes end a little later
        let refused = Memo { sig: signature(&[LINE.into()]), at_ms: T0 - 2 * MIN_MS + 700, ..Default::default() };
        let sent = play_with(&[YES], |s| {
            s.google.pause.lock().unwrap().refused(T0 - 2 * MIN_MS);
            s.play(Some(refused.clone()));
            assert_eq!(s.asked_at, [3 * MIN_MS + 700]);
        });
        assert_eq!(sent, 1);
        // Liriko was restarted: the pause is forgotten, the song's own wait is not
        let sent = play_with(&[YES], |s| {
            s.play(Some(refused));
            assert_eq!(s.asked_at, [3 * MIN_MS + 700]);
        });
        assert_eq!(sent, 1);
    }

    #[test]
    fn a_song_that_is_left_does_not_ask_again() {
        let sent = play_with(&[NO, YES], |s| {
            s.leaves_at = T0 + 2 * MIN_MS;
            s.play(None);
            assert!(s.now() - s.leaves_at <= 15_000, "noticed within 15 s");
        });
        assert_eq!(sent, 1);
        let sent = play_with(&[NO, YES], |s| {
            s.leaves_at = T0 + 5 * MIN_MS; // exactly when the pause ends
            s.play(None);
        });
        assert_eq!(sent, 1);
    }

    #[test]
    fn nothing_is_asked_while_the_music_is_paused() {
        // refused, then paused before the 5 minutes are over
        let sent = play_with(&[NO, YES], |s| {
            s.paused = T0 + MIN_MS..T0 + 60 * MIN_MS;
            s.play(None);
            assert_eq!(s.asked_at, [0, 60 * MIN_MS], "goes on when the music does");
            assert_eq!(s.memo.as_ref().unwrap().trans[0].as_deref(), Some("Come"));
        });
        assert_eq!(sent, 2);
        // offline: the quick tries stop too
        play_with(&[HANGS_UP, YES], |s| {
            s.paused = T0 + 5_000..T0 + 60 * MIN_MS;
            s.play(None);
            assert_eq!(s.asked_at, [0, 60 * MIN_MS]);
        });
        // another song starts during the pause
        let sent = play_with(&[YES], |s| {
            s.paused = T0..i64::MAX;
            s.leaves_at = T0 + MIN_MS;
            s.play(None);
        });
        assert_eq!(sent, 0);
    }

    #[test]
    fn azure_is_not_asked_while_the_music_is_paused() {
        let (server, count) = fake_google(&[HANGS_UP]);
        let azure = Azure::new(&server.url);
        azure.set_key(crate::azure::Key::new("0000test0000test0000test0000test", "").ok()); // not a real key
        play_with(&[NO], |s| {
            let (clock, paused, leaves_at) = (s.clock.clone(), T0 + 20_000..i64::MAX, T0 + 60 * MIN_MS);
            let mut s = Playing { azure: Some(&azure), google: s.google, clock, leaves_at, pc_sleeps: 0, paused, asked_at: vec![], memo: None, messages: 0 };
            s.play(None);
            assert_eq!(s.asked_at, [0, 15_000]);
        });
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[test]
    fn a_pc_that_slept_through_the_pause_asks_at_once() {
        let sent = play_with(&[NO, YES], |s| {
            s.pc_sleeps = 30 * MIN_MS;
            s.play(None);
            assert_eq!(s.asked_at, [0, 30 * MIN_MS + 15_000]);
        });
        assert_eq!(sent, 2);
    }

    #[test]
    fn an_unreadable_answer_is_not_asked_for_again() {
        assert_eq!(play_with(&[("200 OK", "<html>")], |s| s.play(None)), 1);
    }

    #[test]
    fn offline_tries_keep_their_short_waits() {
        play_with(&[YES], |s| {
            let mut dead = Google::new("http://127.0.0.1:1/");
            let c = s.clock.clone();
            dead.now = Box::new(move || c.load(std::sync::atomic::Ordering::SeqCst));
            let mut s = Playing { azure: None, google: &dead, clock: s.clock.clone(), leaves_at: T0 + 20_000, pc_sleeps: 0, paused: 0..0, asked_at: vec![], memo: None, messages: 0 };
            s.play(None);
            assert_eq!(s.asked_at, [0, 15_000]);
        });
    }

    /// Plays a song with Google and Azure on; returns when it asked, the requests that got to
    /// Google, and the English.
    fn play_both(azure: &[(&'static str, &'static str)], google: &[(&'static str, &'static str)]) -> (Vec<i64>, usize, Option<String>) {
        let (server, _) = fake_google(azure);
        let azure = Azure::new(&server.url);
        azure.set_key(crate::azure::Key::new("0000test0000test0000test0000test", "").ok()); // not a real key
        let mut end = (vec![], None);
        let sent = play_with(google, |s| {
            let clock = s.clock.clone();
            let leaves_at = T0 + 60 * MIN_MS; // so a test that fails still ends
            let mut s = Playing { azure: Some(&azure), google: s.google, clock, leaves_at, pc_sleeps: 0, paused: 0..0, asked_at: vec![], memo: None, messages: 0 };
            s.play(None);
            end = (s.asked_at, s.memo.unwrap().trans[0].clone());
        });
        (end.0, sent, end.1)
    }

    #[test]
    fn azure_is_tried_again_while_google_refuses() {
        let english = ("200 OK", r#"[{"detectedLanguage":{"language":"hi"},"translations":[{"text":"Come on"}]}]"#);
        let latin = ("200 OK", r#"[{"text":"aao"}]"#);
        let (asked_at, sent, got) = play_both(&[HANGS_UP, HANGS_UP, english, latin], &[NO]);
        assert_eq!(asked_at, [0, 15_000, 45_000]);
        assert_eq!(sent, 1, "Google is left alone during its pause");
        assert_eq!(got.as_deref(), Some("Come on"));
    }

    #[test]
    fn google_gets_another_turn_when_azure_stays_away() {
        let (asked_at, sent, got) = play_both(&[HANGS_UP], &[NO, YES]);
        assert_eq!(asked_at, [0, 15_000, 45_000, 105_000, 225_000, 345_000], "the pause ends at 300 s");
        assert_eq!((sent, got.as_deref()), (2, Some("Come")));
        // an unusable answer is still not asked for again
        let (asked_at, sent, _) = play_both(&[HANGS_UP], &[("200 OK", "<html>")]);
        assert_eq!((asked_at.len(), sent), (1, 1));
    }

    #[test]
    fn a_refused_batch_is_not_followed_by_single_lines() {
        // the translation is saved already, only the romanization is missing
        let (google, count) = fake_google(&[NO]);
        let line = "तुम ही देखो ना";
        let prior = Memo {
            sig: signature(&[line.to_string()]),
            roman: vec![None],
            trans: vec![Some("Look".into())],
            trans_ok: true,
            ..Default::default()
        };
        let m = song(&google, &[line], Some(&prior));
        assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(m.trans_ok && !m.roman_ok);
        assert_eq!(m.trans[0].as_deref(), Some("Look"), "the saved translation stays");
    }

    #[test]
    fn pause_grows_with_each_refusal_and_never_gets_stuck() {
        let mut p = Pause::default();
        let mut now = 1_000 * MIN_MS;
        for want in [5, 15, 60, 60] {
            assert_eq!(p.refused(now), Some(want * MIN_MS));
            assert_eq!(p.refused(now + 1), None, "a late refusal doesn't make it longer");
            p.answered(now + 1);
            assert!(p.active(now + want * MIN_MS - 1), "a late good answer doesn't end it");
            now += want * MIN_MS;
            assert!(!p.active(now));
        }
        p.answered(now);
        assert_eq!(p.refused(now), Some(5 * MIN_MS), "back to the short pause");
        assert_eq!(p.until(now), Some(now + 5 * MIN_MS));
        assert_eq!(p.news(now + 5 * MIN_MS), None, "over already: nothing to tell");
        assert!(!p.active(now - 24 * 60 * MIN_MS), "PC clock set back a day");
    }
}
