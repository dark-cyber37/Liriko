//! Offline Japanese readings (kanji -> kana -> romaji) with Lindera + IPADIC.
//! The dictionary is either built into the app (`ja-dict-embed` feature) or loaded
//! from `<app data>/dict/ipadic` (downloaded copy). Without either, `romaji` returns None
//! and the rest of Liriko falls back to Google / kana-only romanization.

use lindera::dictionary::load_dictionary;
use lindera::mode::Mode;
use lindera::segmenter::Segmenter;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{OnceLock, RwLock};

/// Loaded once per session and kept for the app's lifetime (a download swaps it in).
static SEG: RwLock<Option<&'static Segmenter>> = RwLock::new(None);
static SOURCE: RwLock<&'static str> = RwLock::new("loading");
static LOADING: AtomicBool = AtomicBool::new(false);
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Download: a release asset on our GitHub (the same files the embedded build uses),
/// checked against this SHA-256 before it is unpacked. New file = new tag + new hash.
pub const DICT_URL: &str = "https://github.com/dark-cyber37/Liriko/releases/download/dict-ipadic-v1/liriko-dict-ipadic.zip";
pub const DICT_SHA256: &str = "27f257ad72a1cd9f2c75b9ad2f290d4feb6faaebacd0eb7184abe39f269a9198";
pub const DICT_MB: u32 = 10;

/// Folder a downloaded dictionary lives in.
pub fn dict_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("dict").join("ipadic")
}

/// Remember where app data lives and load the dictionary in the background
/// (it takes a moment; lines asked for before then use the fallback).
pub fn init(data_dir: &Path) {
    let _ = DATA_DIR.set(data_dir.to_path_buf());
    std::thread::spawn(reload);
}

/// (Re)load: built-in first, else the downloaded copy.
pub fn reload() {
    if LOADING.swap(true, Ordering::SeqCst) {
        return;
    }
    let (seg, src) = load();
    *SEG.write().unwrap() = seg.map(|s| &*Box::leak(Box::new(s)));
    *SOURCE.write().unwrap() = src;
    LOADING.store(false, Ordering::SeqCst);
}

fn load() -> (Option<Segmenter>, &'static str) {
    #[cfg(feature = "ja-dict-embed")]
    {
        if let Ok(d) = load_dictionary("embedded://ipadic") {
            return (Some(Segmenter::new(Mode::Normal, d, None)), "built-in");
        }
    }
    if let Some(dir) = DATA_DIR.get().map(|d| dict_dir(d)) {
        if dir.join("metadata.json").is_file() {
            if let Some(Ok(d)) = dir.to_str().map(load_dictionary) {
                return (Some(Segmenter::new(Mode::Normal, d, None)), "downloaded");
            }
        }
    }
    (None, "none")
}

fn segmenter() -> Option<&'static Segmenter> {
    *SEG.read().unwrap()
}

/// Dictionary ready to use (does not wait for loading).
pub fn available() -> bool {
    segmenter().is_some()
}

/// "built-in" | "downloaded" | "none" | "loading"
pub fn source() -> &'static str {
    if LOADING.load(Ordering::SeqCst) {
        "loading"
    } else {
        *SOURCE.read().unwrap()
    }
}

/// Download, verify and unpack the dictionary, then load it.
/// `progress(done_bytes, total_bytes)` is called while downloading.
pub async fn download(http: &reqwest::Client, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let data_dir = DATA_DIR.get().ok_or("not ready")?.clone();
    let mut resp = http
        .get(DICT_URL)
        .timeout(std::time::Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download failed: {e}"))?;
    let total = resp.content_length().unwrap_or((DICT_MB as u64) << 20);
    // The server's size is only a hint: reserve at most twice the known size, and
    // stop a download that grows far past it (the hash check would fail anyway).
    let limit = (DICT_MB as u64 * 2) << 20;
    let mut bytes: Vec<u8> = Vec::with_capacity(total.min(limit) as usize);
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("Download failed: {e}"))? {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err("The download is much bigger than expected, so it was stopped. Try again later.".into());
        }
        bytes.extend_from_slice(&chunk);
        progress(bytes.len() as u64, total);
    }
    let hash = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect::<String>();
    if hash != DICT_SHA256 {
        return Err("The downloaded file is damaged or not the right one. Try again later.".into());
    }
    let dict = dict_dir(&data_dir);
    tauri::async_runtime::spawn_blocking(move || unpack(&bytes, &dict))
        .await
        .map_err(|e| e.to_string())??;
    reload();
    if available() { Ok(()) } else { Err("Downloaded, but the dictionary could not be loaded.".into()) }
}

/// Unzip into a temp folder next to the target, then swap it in.
fn unpack(bytes: &[u8], dict: &Path) -> Result<(), String> {
    let parent = dict.parent().ok_or("bad path")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = parent.join("ipadic.part");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        if f.is_dir() {
            continue;
        }
        // only plain file names, no folders or ".." (zip-slip safe)
        let Some(name) = f.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_owned())) else { continue };
        let mut out = std::fs::File::create(tmp.join(name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
    }
    if !tmp.join("metadata.json").is_file() {
        return Err("The download didn't contain a dictionary.".into());
    }
    let _ = std::fs::remove_dir_all(dict);
    std::fs::rename(&tmp, dict).map_err(|e| e.to_string())
}

/// Delete the downloaded copy (built-in dictionaries stay).
pub fn remove() -> Result<(), String> {
    let data_dir = DATA_DIR.get().ok_or("not ready")?;
    let dir = dict_dir(data_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    if source() == "downloaded" {
        *SEG.write().unwrap() = None;
        *SOURCE.write().unwrap() = "none";
    }
    Ok(())
}

fn is_kana_only(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| crate::translit::is_kana(c) || c == 'ー')
}

/// Romaji for one Japanese line, word by word ("dekiru dake uso wa nai you ni").
pub fn romaji(line: &str) -> Option<String> {
    let seg = segmenter()?;
    let mut tokens = seg.segment(Cow::Borrowed(line)).ok()?;
    let mut words: Vec<String> = Vec::new();
    for tok in tokens.iter_mut() {
        let surface = tok.surface.to_string();
        if surface.trim().is_empty() {
            continue;
        }
        // field names from the IPADIC schema (metadata.json), safer than positions
        let pos = tok.get("part_of_speech").unwrap_or("").to_string();
        let sub = tok.get("part_of_speech_subcategory_1").unwrap_or("").to_string();
        let reading = tok.get("reading").filter(|r| *r != "*" && is_kana_only(r)).map(str::to_string);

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
        if !available() {
            reload();
        }
        while LOADING.load(Ordering::SeqCst) || !available() {
            if !LOADING.load(Ordering::SeqCst) {
                reload();
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn unpack_keeps_plain_names_and_refuses_escapes() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            w.start_file("ipadic/metadata.json", opt).unwrap();
            w.write_all(b"{}").unwrap();
            w.start_file("../evil.txt", opt).unwrap();
            w.write_all(b"no").unwrap();
            w.finish().unwrap();
        }
        let root = std::env::temp_dir().join(format!("liriko-unpack-{}", std::process::id()));
        let dict = root.join("dict").join("ipadic");
        unpack(buf.get_ref(), &dict).unwrap();
        assert_eq!(std::fs::read(dict.join("metadata.json")).unwrap(), b"{}");
        assert!(!root.join("dict").join("evil.txt").exists() && !root.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
