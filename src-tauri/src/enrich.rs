//! Romanization + English translation via Google's public translate endpoint
//! (dt=t gives translation, dt=rm gives source transliteration for ja/ko/zh...).

use crate::state::Settings;
use serde_json::Value;

pub struct Enriched {
    pub lang: Option<String>,
    pub roman: Vec<Option<String>>,
    pub trans: Vec<Option<String>>,
}

const CHUNK_CHARS: usize = 1500;

fn is_lyric(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && t.chars().any(|c| c.is_alphanumeric())
}

async fn translate_chunk(http: &reqwest::Client, q: &str) -> Result<(Option<String>, String, String), String> {
    let v: Value = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", "en"), ("dt", "t"), ("dt", "rm")])
        .form(&[("q", q)])
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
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
    } else if parts.len() == n + 1 && parts.last().map_or(false, |l| l.is_empty()) {
        Some(parts[..n].to_vec())
    } else {
        None
    }
}

/// Romanization for a single line (used when the batch result can't be split per line).
async fn google_roman_line(http: &reqwest::Client, line: &str) -> Option<String> {
    let v: Value = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[("client", "gtx"), ("sl", "auto"), ("tl", "en"), ("dt", "rm")])
        .form(&[("q", line)])
        .header("User-Agent", "Mozilla/5.0")
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    let mut roman = String::new();
    for seg in v[0].as_array()? {
        if let Some(r) = seg[3].as_str() {
            roman.push_str(r);
        }
    }
    let roman = roman.split_whitespace().collect::<Vec<_>>().join(" ");
    (!roman.is_empty() && roman != line.trim()).then_some(roman)
}

/// Most lines we look up one by one per song (keeps request count sane).
const MAX_SINGLE_LOOKUPS: usize = 80;

pub async fn run(http: &reqwest::Client, texts: &[String], s: &Settings) -> Result<Enriched, String> {
    let n = texts.len();
    let mut roman: Vec<Option<String>> = vec![None; n];
    let mut trans: Vec<Option<String>> = vec![None; n];
    let mut lang: Option<String> = None;

    // Unique lyric lines only (choruses repeat a lot).
    let mut uniq: Vec<String> = Vec::new();
    for t in texts {
        let t = t.trim().to_string();
        if is_lyric(&t) && !uniq.contains(&t) {
            uniq.push(t);
        }
    }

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

    // 1) Google, whole song in a few requests. Failures are fine: later steps fill in.
    let mut map_trans: Vec<(String, String)> = Vec::new();
    let mut map_roman: Vec<(String, String)> = Vec::new();
    let mut google_ok = false;
    for chunk in chunks.iter().filter(|c| !c.is_empty()) {
        let q = chunk.join("\n");
        let Ok((l, t, r)) = translate_chunk(http, &q).await else { continue };
        google_ok = true;
        if lang.is_none() {
            lang = l;
        }
        if let Some(lines) = split_lines(&t, chunk.len()) {
            map_trans.extend(chunk.iter().cloned().zip(lines));
        }
        if let Some(lines) = split_lines(&r, chunk.len()) {
            map_roman.extend(chunk.iter().cloned().zip(lines));
        }
    }

    let code = lang.clone().unwrap_or_default().to_lowercase();
    let base = code.split('-').next().unwrap_or("").to_string();
    let want_trans = s.translate && !base.is_empty() && base != "en" && !s.excluded_langs.iter().any(|e| e.eq_ignore_ascii_case(&base));
    let want_roman = s.romanize || s.latin_first;

    // 2) + 3) romanization for every non-Latin line still missing one:
    //    Google line by line, then the offline romanizer.
    if want_roman {
        let song_is_japanese = base == "ja" || uniq.iter().any(|l| crate::translit::has_kana(l));
        let mut singles = 0;
        let mut failures = 0;
        for line in uniq.iter().filter(|l| crate::translit::needs_roman(l)) {
            let have = map_roman.iter().any(|(k, v)| k == line && !v.is_empty() && v != line);
            if have {
                continue;
            }
            let mut r = None;
            if google_ok && singles < MAX_SINGLE_LOOKUPS && failures < 3 {
                singles += 1;
                r = google_roman_line(http, line).await;
                if r.is_none() {
                    failures += 1;
                }
            }
            if r.is_none() {
                r = crate::translit::romanize(line, song_is_japanese);
            }
            if let Some(r) = r {
                map_roman.retain(|(k, _)| k != line);
                map_roman.push((line.clone(), r));
            }
        }
    }

    for (i, text) in texts.iter().enumerate() {
        let key = text.trim();
        if want_trans {
            if let Some((_, v)) = map_trans.iter().find(|(k, _)| k == key) {
                if !v.is_empty() && !v.eq_ignore_ascii_case(key) {
                    trans[i] = Some(v.clone());
                }
            }
        }
        // Latin lines (e.g. English lines in a Japanese song) need no romanization.
        if want_roman && crate::translit::needs_roman(key) {
            if let Some((_, v)) = map_roman.iter().find(|(k, _)| k == key) {
                if !v.is_empty() && v != key {
                    roman[i] = Some(v.clone());
                }
            }
        }
    }
    Ok(Enriched { lang: if base.is_empty() { None } else { Some(base) }, roman, trans })
}
