//! Local crash and error log: <app data>/logs/liriko.log. Nothing is sent anywhere;
//! Settings has a "Copy report" button so a user can paste it into a bug report.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static PATH: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());
/// App version from tauri.conf.json (Cargo.toml's version is not kept in step).
static VERSION: OnceLock<String> = OnceLock::new();
const MAX_BYTES: u64 = 256 * 1024;

pub fn init(data_dir: &Path, version: &str) {
    let _ = VERSION.set(version.to_string());
    let dir = data_dir.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    let _ = PATH.set(dir.join("liriko.log"));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        write("PANIC", &format!("{info}\n{bt}"));
        default(info);
    }));
    write("START", &format!("Liriko {version} ({})", std::env::consts::OS));
}

fn stamp() -> String {
    let ms = crate::util::now_ms();
    let s = ms / 1000;
    // UTC date-time without extra crates
    let (d, rem) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    let (y, m, day) = civil(d);
    format!("{y:04}-{m:02}-{day:02} {:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Days since 1970-01-01 -> (year, month, day). (Howard Hinnant's algorithm.)
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Append one entry. Keeps the file under 256 KB by dropping the older half.
pub fn write(kind: &str, msg: &str) {
    let Some(path) = PATH.get() else { return };
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if std::fs::metadata(path).map_or(0, |m| m.len()) > MAX_BYTES {
        if let Ok(text) = std::fs::read_to_string(path) {
            let _ = std::fs::write(path, newer_half(&text));
        }
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {kind} {}", stamp(), msg.trim_end());
    }
}

/// The newer half of the log, starting at a line break.
/// The cut moves to a character boundary first: slicing inside a multi-byte
/// character (Japanese titles, lyrics) would panic.
fn newer_half(text: &str) -> &str {
    let mut half = text.len() / 2;
    while !text.is_char_boundary(half) {
        half += 1;
    }
    let cut = text[half..].find('\n').map_or(half, |i| half + i + 1);
    &text[cut..]
}

fn version() -> &'static str {
    VERSION.get().map_or("?", String::as_str)
}

/// Text for "Copy report": app/OS info + the last part of the log.
pub fn report() -> String {
    let log = PATH.get().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let tail: Vec<&str> = log.lines().rev().take(200).collect::<Vec<_>>().into_iter().rev().collect();
    format!(
        "Liriko {} · {} {} · channel {}\n---\n{}",
        version(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        option_env!("LIRIKO_CHANNEL").unwrap_or("local"),
        if tail.is_empty() { "(log is empty)".to_string() } else { tail.join("\n") }
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn newer_half_never_splits_a_character() {
        // every byte offset of a kana line must give a valid slice
        for pad in 0..4 {
            let text = format!("{}あいうえお\nかきくけこ\nさしすせそ\n", "x".repeat(pad));
            let rest = super::newer_half(&text);
            assert!(text.ends_with(rest));
            assert!(rest.is_empty() || rest.ends_with('\n'));
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(super::civil(0), (1970, 1, 1));
        assert_eq!(super::civil(19_723), (2024, 1, 1));
        assert_eq!(super::civil(20_454), (2026, 1, 1));
    }
}
