//! Romanization + English translation via Google's public translate endpoint
//! (dt=t gives translation, dt=rm gives source transliteration for ja/ko/zh...).

use serde::{Deserialize, Serialize};
use serde_json::Value;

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
}

impl Memo {
    /// Nothing left to fetch for these needs.
    pub fn complete(&self, need_roman: bool) -> bool {
        self.trans_ok && (self.roman_ok || !need_roman)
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

const CHUNK_CHARS: usize = 1500;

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

async fn translate_chunk(http: &reqwest::Client, q: &str) -> Result<(Option<String>, String, String), (Fail, String)> {
    let v: Value = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", "en"), ("dt", "t"), ("dt", "rm")])
        .form(&[("q", q)])
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .map_err(|e| (fail_kind(false, e.is_timeout()), e.to_string()))?
        .error_for_status()
        .map_err(|e| (Fail::Refused, e.to_string()))?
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
async fn google_roman_line(http: &reqwest::Client, line: &str) -> Single {
    let resp = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", "en"), ("dt", "rm")])
        .form(&[("q", line)])
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await;
    let Ok(resp) = resp else { return Single::Blocked(Fail::Offline) };
    if !resp.status().is_success() {
        return Single::Blocked(Fail::Refused);
    }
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

/// Most lines we look up one by one per song (keeps request count sane).
const MAX_SINGLE_LOOKUPS: usize = 60;

/// Fill in romanization + translation for `texts`, starting from what `prior` already has.
/// Always returns a memo (possibly partial); never throws away earlier results.
pub async fn run(http: &reqwest::Client, texts: &[String], need_roman: bool, prior: Option<&Memo>) -> Memo {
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
    memo.at_ms = crate::util::now_ms();
    memo.offline = false; // `prior` may carry the last run's answer
    let mut fails: Vec<Fail> = Vec::new();
    memo.texts = texts.iter().map(|t| t.trim().to_string()).collect();

    // Unique lyric lines only (choruses repeat a lot).
    let mut uniq: Vec<String> = Vec::new();
    for t in texts {
        let t = t.trim().to_string();
        if is_lyric(&t) && !uniq.contains(&t) {
            uniq.push(t);
        }
    }
    let idx_of = |line: &str| texts.iter().position(|t| t.trim() == line);
    let firm = |m: &Memo, line: &str| idx_of(line).is_some_and(|i| m.roman_firm[i] && m.roman[i].is_some());

    let mut map_trans: Vec<(String, String)> = Vec::new();
    // line -> (romanization, from Google?)
    let mut map_roman: Vec<(String, String, bool)> = Vec::new();
    let mut google_ok = memo.trans_ok;

    // 1) Google, whole song in a few requests (skipped when translation is already saved).
    if !memo.trans_ok || (need_roman && !memo.roman_ok) {
        let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
        let mut size = 0;
        for u in uniq.iter() {
            if size + u.len() > CHUNK_CHARS && !chunks.last().unwrap().is_empty() {
                chunks.push(Vec::new());
                size = 0;
            }
            size += u.len() + 1;
            chunks.last_mut().unwrap().push(u.clone());
        }
        let mut all_ok = true;
        for chunk in chunks.iter().filter(|c| !c.is_empty()) {
            let q = chunk.join("\n");
            match translate_chunk(http, &q).await {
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
        let mut blocked = !google_ok;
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
                match google_roman_line(http, line).await {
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
        memo.roman_ok = google_ok && all_google && !blocked;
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
        let failed = tauri::async_runtime::block_on(run(&http, &texts, true, None));
        assert!(failed.offline && !failed.trans_ok);

        let prior = Memo { trans_ok: true, ..failed };
        let next = tauri::async_runtime::block_on(run(&http, &texts, false, Some(&prior)));
        assert!(!next.offline, "nothing failed this time: the old flag must not stick");
    }
}
