use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Stable 64-bit FNV-1a hash as hex (used for track ids and cache file names).
pub fn fnv_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

/// Remove (...) and [...] groups.
pub fn strip_brackets(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' | '（' | '【' => depth += 1,
            ')' | ']' | '）' | '】' => {
                if depth > 0 {
                    depth -= 1
                } else {
                    out.push(c)
                }
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// Lowercase, drop brackets / "feat." parts / punctuation, collapse spaces.
pub fn normalize_text(s: &str) -> String {
    let lower = strip_brackets(&s.to_lowercase())
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"");
    let mut cut = lower.as_str();
    for marker in [" feat.", " feat ", " ft.", " ft ", " featuring "] {
        if let Some(i) = cut.find(marker) {
            cut = &cut[..i];
        }
    }
    let cleaned: String = cut
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let s1: Vec<char> = a.chars().collect();
    let s2: Vec<char> = b.chars().collect();
    if s1.is_empty() || s2.is_empty() {
        return 0.0;
    }
    let window = (s1.len().max(s2.len()) / 2).saturating_sub(1);
    let mut m1 = vec![false; s1.len()];
    let mut m2 = vec![false; s2.len()];
    let mut matches = 0usize;
    for i in 0..s1.len() {
        let start = i.saturating_sub(window);
        let end = (i + window + 1).min(s2.len());
        for j in start..end {
            if m2[j] || s1[i] != s2[j] {
                continue;
            }
            m1[i] = true;
            m2[j] = true;
            matches += 1;
            break;
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let mut trans = 0usize;
    let mut k = 0usize;
    for i in 0..s1.len() {
        if !m1[i] {
            continue;
        }
        while !m2[k] {
            k += 1;
        }
        if s1[i] != s2[k] {
            trans += 1;
        }
        k += 1;
    }
    let m = matches as f64;
    let jaro = (m / s1.len() as f64 + m / s2.len() as f64 + (m - trans as f64 / 2.0) / m) / 3.0;
    let mut prefix = 0;
    for i in 0..4.min(s1.len()).min(s2.len()) {
        if s1[i] != s2[i] {
            break;
        }
        prefix += 1;
    }
    jaro + prefix as f64 * 0.1 * (1.0 - jaro)
}

/// The first name in an artist list: "Taylor Swift, Future" / "A & B" / "A x B" -> the first.
fn first_artist(s: &str) -> &str {
    let lower = s.to_lowercase();
    let cut = [",", "&", ";", "/", " x ", " and ", " with ", " feat", " ft."]
        .iter()
        .filter_map(|sep| lower.find(sep))
        .min()
        .unwrap_or(s.len());
    // `lower` may differ in byte length from `s` (rare letters): fall back to all of it
    if lower.len() == s.len() { &s[..cut] } else { s }
}

pub fn artist_match(req: &str, cand: &str) -> bool {
    let (a, b) = (normalize_text(req), normalize_text(cand));
    if a.is_empty() || b.is_empty() {
        return a.is_empty();
    }
    // whole words only: "Ado" is in "Ado feat. X", not in "Adore Delano"
    let padded = |s: &str| format!(" {s} ");
    if a == b || padded(&a).contains(&padded(&b)) || padded(&b).contains(&padded(&a)) {
        return true;
    }
    // Words that say nothing about who it is ("The X" vs "The Y" share only "the").
    const FILLER: [&str; 9] = ["the", "a", "an", "and", "with", "x", "vs", "of", "band"];
    let key = |s: &str| -> Vec<String> {
        s.split(' ').filter(|t| t.chars().count() > 1 && !FILLER.contains(t)).map(String::from).collect()
    };
    let (ka, kb) = (key(&a), key(&b));
    if ka.is_empty() || kb.is_empty() {
        return false;
    }
    // Every telling word of the shorter name appears in the other, in any order
    // ("Yoasobi, Ikura" vs "Ikura & YOASOBI").
    let shared = ka.iter().filter(|t| kb.contains(t)).count();
    if shared == ka.len().min(kb.len()) {
        return true;
    }
    // Collaborations listed differently ("Ed Sheeran, Taylor Swift" vs "Taylor Swift,
    // Future"): one side's lead artist, as whole words, is among the other's artists.
    let lead_in = |x: &str, other: &str| {
        let lead = normalize_text(first_artist(x));
        !key(&lead).is_empty() && padded(other).contains(&padded(&lead))
    };
    if lead_in(req, &b) || lead_in(cand, &a) {
        return true;
    }
    // Typos and spelling variants, judged without the filler words. Only between names
    // of similar length: Jaro-Winkler rewards a shared start, so "Ado" ~ "Adore Delano".
    let (ja, jb) = (ka.join(" "), kb.join(" "));
    let (la, lb) = (ja.chars().count() as f64, jb.chars().count() as f64);
    la.min(lb) / la.max(lb) >= 0.6 && jaro_winkler(&ja, &jb) >= 0.82
}

pub fn title_match(req: &str, cand: &str) -> bool {
    let (a, b) = (normalize_text(req), normalize_text(cand));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b || has_words(&a, &b) || has_words(&b, &a) {
        return true;
    }
    // similar length only, as for artists: "Home" is not a typo of "Homecoming"
    let (la, lb) = (a.chars().count() as f64, b.chars().count() as f64);
    la.min(lb) / la.max(lb) >= 0.6 && jaro_winkler(&a, &b) >= 0.88
}

/// Is `part` in `whole` as whole words? "Hello" is in "Hello Again", not in "Othello".
/// Japanese and others write without spaces, so there any place counts.
fn has_words(whole: &str, part: &str) -> bool {
    if part.is_ascii() { format!(" {whole} ").contains(&format!(" {part} ")) } else { whole.contains(part) }
}

/// The very same title, apart from brackets and an ending like " - Remastered 2011".
pub fn same_title(req: &str, cand: &str) -> bool {
    let names = |s: &str| [normalize_text(s), normalize_text(s.split(" - ").next().unwrap_or(s))];
    let (a, b) = (names(req), names(cand));
    a.iter().any(|x| !x.is_empty() && b.contains(x))
}

pub fn duration_match(req: f64, cand: f64) -> bool {
    req <= 0.0 || cand <= 0.0 || (req - cand).abs() <= 20.0
}

pub fn is_browser(source_app: &str) -> bool {
    let s = source_app.to_lowercase();
    ["chrome", "chromium", "msedge", "firefox", "opera", "brave", "vivaldi", "iexplore", "browser"]
        .iter()
        .any(|b| s.contains(b))
}

/// Clean up titles coming from browsers / YouTube ("Artist - Title (Official Video)").
pub fn clean_track(title: &str, artist: &str, browser: bool) -> (String, String) {
    let mut artist = artist.trim().trim_end_matches(" - Topic").trim().to_string();
    for suffix in ["VEVO", "Vevo", "Official"] {
        if let Some(a) = artist.strip_suffix(suffix) {
            artist = a.trim().to_string();
        }
    }
    let mut title = title.trim().to_string();
    if browser {
        title = strip_brackets(&title);
        if let Some(i) = title.find(" | ") {
            title.truncate(i);
        }
        for sep in [" - ", " – ", " — "] {
            if let Some(i) = title.find(sep) {
                let left = title[..i].trim().to_string();
                let right = title[i + sep.len()..].trim().to_string();
                if !left.is_empty() && !right.is_empty() {
                    artist = left;
                    title = right;
                }
                break;
            }
        }
        title = title
            .replace("Official Music Video", "")
            .replace("Official Video", "")
            .replace("Lyric Video", "")
            .replace("Official Audio", "");
    }
    (
        title.split_whitespace().collect::<Vec<_>>().join(" "),
        artist.split_whitespace().collect::<Vec<_>>().join(" "),
    )
}

/// Revised Romanization of Hangul, syllable by syllable (no sound-change rules).
pub fn romanize_hangul(s: &str) -> String {
    const INI: [&str; 19] = [
        "g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h",
    ];
    const MED: [&str; 21] = [
        "a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu",
        "eu", "ui", "i",
    ];
    const FIN: [&str; 28] = [
        "", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p", "t", "t",
        "ng", "t", "t", "k", "t", "p", "t",
    ];
    let mut out = String::new();
    for c in s.chars() {
        let cp = c as u32;
        if (0xAC00..=0xD7A3).contains(&cp) {
            let idx = cp - 0xAC00;
            let (i, m, f) = ((idx / 588) as usize, ((idx % 588) / 28) as usize, (idx % 28) as usize);
            out.push_str(INI[i]);
            out.push_str(MED[m]);
            out.push_str(FIN[f]);
        } else {
            out.push(c);
        }
    }
    out
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn sniff_image_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

/// Song key used for cache files and per-song offsets.
pub fn song_key(artist: &str, title: &str) -> String {
    fnv_hex(&format!("{}|{}", normalize_text(artist), normalize_text(title)))
}

/// Write a file so that a crash or power cut leaves either the old or the new
/// content, never a half-written file: write "<name>.tmp", flush it to disk, then
/// rename it over the target (replaces it on Windows too).
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    replace_file(path, false, |f| f.write_all(data))
}

/// The same for a secret: on Linux and macOS only this user can read the file, from its
/// first byte on.
pub fn write_atomic_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    replace_file(path, true, |f| f.write_all(data))
}

/// `fill` writes the new content. The old file is only replaced when everything worked.
fn replace_file(path: &Path, private: bool, fill: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>) -> std::io::Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // unique per write: two saves of the same file at once don't share a temp file
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!("{name}.{}-{n}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true);
    if private {
        options.create_new(true); // never write a secret into a file somebody else made
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    } else {
        options.create(true).truncate(true);
    }
    let mut f = options.open(&tmp)?;
    let written = fill(&mut f).and_then(|()| f.sync_all());
    drop(f); // Windows can't rename or remove an open file
    let done = written.and_then(|()| std::fs::rename(&tmp, path));
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
}

/// Keep a copy of a file we could not read ("settings.json" -> "settings.bad.json"),
/// so falling back to defaults never destroys the user's only copy.
pub fn keep_bad_copy(path: &Path) {
    let bad = path.with_extension("bad.json");
    match std::fs::copy(path, &bad) {
        Ok(_) => crate::log::write("SETTINGS", &format!("could not read {}, kept a copy as {}", log_name(path), log_name(&bad))),
        Err(e) => crate::log::write("SETTINGS", &format!("could not read {} and could not back it up: {e}", log_name(path))),
    }
}

/// A file as the log may name it: without its folder, which often holds the user's real name.
/// People paste the log into public bug reports.
pub fn log_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_never_names_a_folder() {
        let file = Path::new("home").join("Real Name").join("settings.json");
        assert_eq!(log_name(&file), "settings.json");
    }

    #[test]
    fn a_failed_save_keeps_the_old_file() {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("liriko-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("azure.key");
        write_atomic_private(&path, b"old").unwrap();
        // the disk is full halfway through the new key
        let failed = replace_file(&path, true, |f| {
            f.write_all(b"ne")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "no half key left behind");

        write_atomic_private(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            // a file that others could read becomes private with the next save
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            write_atomic_private(&path, b"newer").unwrap();
            assert_eq!(mode(&path), 0o600);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn title_match_needs_whole_words() {
        assert!(title_match("Hello", "Hello Again"));
        assert!(title_match("Hello (Official Video)", "Hello"));
        assert!(title_match("Colour", "Color"), "spelling");
        assert!(title_match("残酷な天使のテーゼ", "残酷な天使のテーゼTV版"), "no spaces in Japanese");
        assert!(!title_match("Ye", "Yesterday"));
        assert!(!title_match("Home", "Homecoming"));

        assert!(same_title("Hello", "HELLO (Live)"));
        assert!(same_title("Hello", "Hello - Remastered 2011"));
        assert!(!same_title("Hello", "Hello Again"));
        assert!(!same_title("- Intro", "- Outro"));
    }

    #[test]
    fn artist_match_needs_a_telling_word() {
        assert!(artist_match("YOASOBI", "YOASOBI feat. Ikura"));
        assert!(artist_match("Yoasobi, Ikura", "Ikura & YOASOBI"));
        assert!(artist_match("The Weeknd", "Weeknd"));
        assert!(artist_match("Beyonce", "Beyoncé"), "accent");
        assert!(artist_match("Aimer", "Aimerr"), "typo");
        assert!(!artist_match("The Killers", "The Strokes"), "share only 'the'");
        assert!(!artist_match("Ado", "Adore Delano"), "part of a word");
        assert!(!artist_match("Taylor Swift", "James Taylor"));
        assert!(artist_match("Ed Sheeran, Taylor Swift", "Taylor Swift, Future"), "collab listed differently");
        assert!(artist_match("Ikura & Ado", "Ado, Vaundy"));
        assert!(!artist_match("The Weeknd, Daft Punk", "The Killers, Blondie"), "leads differ, only 'the' shared");
    }
}
