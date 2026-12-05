//! Offline Japanese readings (kanji -> kana -> romaji) with Lindera + IPADIC.
//! The dictionary is either built into the app (`ja-dict-embed` feature) or loaded
//! from `<app data>/dict/ipadic` (downloaded copy). Without either, `romaji` returns None
//! and the rest of Liriko falls back to Google / kana-only romanization.

use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static SEG: OnceLock<Option<Segmenter>> = OnceLock::new();
static SOURCE: OnceLock<&'static str> = OnceLock::new();
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Folder a downloaded dictionary lives in.
pub fn dict_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("dict").join("ipadic")
}

/// Remember where app data lives and load the dictionary in the background
/// (it takes a moment; lines asked for before then use the fallback).
pub fn init(data_dir: &Path) {
    let _ = DATA_DIR.set(data_dir.to_path_buf());
    std::thread::spawn(|| {
        let _ = segmenter();
    });
}

fn segmenter() -> Option<&'static Segmenter> {
    SEG.get_or_init(|| {
        let (seg, src) = load();
        let _ = SOURCE.set(src);
        seg
    })
    .as_ref()
}

fn load() -> (Option<Segmenter>, &'static str) {
    #[cfg(feature = "ja-dict-embed")]
    {
        if let Ok(d) = load_dictionary("embedded://ipadic") {
            return (Some(Segmenter::new(Mode::Normal, d, None)), "built-in");
        }
    }
    if let Some(dir) = DATA_DIR.get().map(|d| dict_dir(d)) {
        if dir.is_dir() {
            if let Some(Ok(d)) = dir.to_str().map(|p| load_dictionary(p)) {
                return (Some(Segmenter::new(Mode::Normal, d, None)), "downloaded");
            }
        }
    }
    (None, "none")
}

/// Dictionary ready to use (does not wait for loading).
pub fn available() -> bool {
    matches!(SEG.get(), Some(Some(_)))
}

/// "built-in" | "downloaded" | "none" | "loading" (for the Settings dictionary row, next step)
#[allow(dead_code)]
pub fn source() -> &'static str {
    SOURCE.get().copied().unwrap_or("loading")
}

fn is_kana_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| crate::translit::is_kana(c) || c == 'ー')
}

/// Romaji for one Japanese line, word by word ("dekiru dake uso wa nai you ni").
pub fn romaji(line: &str) -> Option<String> {
    let seg = if available() { segmenter()? } else { return None };
    let mut tokens = seg.segment(Cow::Borrowed(line)).ok()?;
    let mut words: Vec<String> = Vec::new();
    for tok in tokens.iter_mut() {
        let surface = tok.surface.to_string();
        if surface.trim().is_empty() {
            continue;
        }
        let pos = tok.get_detail(0).unwrap_or("").to_string();
        let sub = tok.get_detail(1).unwrap_or("").to_string();
        let reading = tok.get_detail(7).filter(|r| *r != "*" && is_kana_only(r)).map(str::to_string);

        let mut r = match (&reading, pos.as_str()) {
            // particles are written は/へ/を but sung wa/e/o
            (_, "助詞") if surface == "は" => "wa".to_string(),
            (_, "助詞") if surface == "へ" => "e".to_string(),
            (_, "助詞") if surface == "を" => "o".to_string(),
            (Some(k), _) => crate::translit::kana_to_romaji(k),
            (None, _) if is_kana_only(&surface) => crate::translit::kana_to_romaji(&surface),
            _ => surface.clone(), // Latin, numbers, unknown words: keep as written
        };
        if pos == "記号" {
            r = match surface.as_str() {
                "、" | "，" => ",".into(),
                "。" => ".".into(),
                "！" => "!".into(),
                "？" => "?".into(),
                "「" | "」" | "『" | "』" | "・" => String::new(),
                _ => surface.clone(),
            };
        }
        if r.is_empty() {
            continue;
        }
        // endings that belong to the word before: 歌っ+た, 揺れ+て, 見る+でしょ+う, 優し+く
        let attach = pos == "助動詞"
            || pos == "記号"
            || (pos == "助詞" && sub == "接続助詞")
            || sub == "接尾"
            || (pos == "動詞" && sub == "接尾");
        match words.last_mut() {
            Some(last) if attach => last.push_str(&r),
            _ => words.push(r),
        }
    }
    let out = words.join(" ");
    (!out.trim().is_empty()).then_some(out)
}

#[cfg(all(test, feature = "ja-dict-embed"))]
mod tests {
    use super::*;

    fn ro(s: &str) -> String {
        let _ = segmenter();
        romaji(s).unwrap_or_default()
    }

    #[test]
    fn kanji_lines_get_readings() {
        let r = ro("出来るだけ嘘は無いように");
        println!("{r}");
        assert!(r.contains("uso wa"), "{r}");
        assert!(r.starts_with("dekiru"), "{r}");
        let r = ro("水平線が光る朝に");
        println!("{r}");
        assert!(r.contains("suiheisen"), "{r}");
        assert!(r.contains("asa ni"), "{r}");
    }

    #[test]
    fn verb_endings_stay_attached() {
        let r = ro("街の灯りが揺れている");
        println!("{r}");
        assert!(r.contains("yurete"), "{r}");
    }
}
