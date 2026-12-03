//! Romanization + English translation via Google's public translate endpoint
//! (dt=t gives translation, dt=rm gives source transliteration for ja/ko/zh...).

use crate::state::Settings;
use crate::util;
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
    for u in uniq {
        if size + u.len() > CHUNK_CHARS && !chunks.last().unwrap().is_empty() {
            chunks.push(Vec::new());
            size = 0;
        }
        size += u.len() + 1;
        chunks.last_mut().unwrap().push(u);
    }

    let mut map_trans: Vec<(String, String)> = Vec::new();
    let mut map_roman: Vec<(String, String)> = Vec::new();
    for chunk in chunks.iter().filter(|c| !c.is_empty()) {
        let q = chunk.join("\n");
        let (l, t, r) = translate_chunk(http, &q).await?;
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
    let roman_lang = matches!(base.as_str(), "ja" | "ko" | "zh" | "ru" | "uk" | "el" | "th" | "hi" | "ar" | "fa" | "he");
    let want_roman = (s.romanize || s.latin_first) && roman_lang;

    for (i, text) in texts.iter().enumerate() {
        let key = text.trim();
        if want_trans {
            if let Some((_, v)) = map_trans.iter().find(|(k, _)| k == key) {
                if !v.is_empty() && !v.eq_ignore_ascii_case(key) {
                    trans[i] = Some(v.clone());
                }
            }
        }
        if want_roman {
            let mut r = map_roman.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
            if r.as_deref().map_or(true, str::is_empty) && util::has_hangul(key) {
                r = Some(util::romanize_hangul(key));
            }
            if let Some(r) = r {
                if !r.is_empty() && r != key {
                    roman[i] = Some(r);
                }
            }
        }
    }
    Ok(Enriched { lang: if base.is_empty() { None } else { Some(base) }, roman, trans })
}
