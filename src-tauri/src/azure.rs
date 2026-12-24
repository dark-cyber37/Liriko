//! Azure Translator: Microsoft's official translation service, with the user's own key.
//! `translate` gives the English lines. `transliterate` gives Latin letters, and is only
//! used for scripts this PC can't romanize by itself.

use crate::enrich::{batches, begin, fail_kind, uniq_lines, Fail, Memo, Pause, Want};
use crate::translit::{has_kana, needs_roman, romanize};
use reqwest::header::HeaderValue;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::Duration;

/// No `Debug` on purpose: the key must never end up in the log.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    key: String,
    /// Empty for a "Global" resource, which needs none.
    region: String,
}

impl Key {
    /// Tidy up what was pasted. Err = a text for the user.
    pub fn new(key: &str, region: &str) -> Result<Key, &'static str> {
        let key = key.trim().to_string();
        if !(20..=200).contains(&key.len()) || !key.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("That doesn't look like an Azure key. Copy KEY 1 from the Azure portal.");
        }
        // the portal shows "Southeast Asia" in some places and "southeastasia" in others
        let region: String = region.split_whitespace().collect::<String>().to_lowercase();
        if !region.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("That doesn't look like an Azure region. Example: southeastasia.");
        }
        Ok(Key { key, region: if region == "global" { String::new() } else { region } })
    }
}

/// Why Azure said no.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    Key,
    Used,
    Busy,
    Other,
}

impl Problem {
    fn from_status(status: u16) -> Problem {
        match status {
            401 => Problem::Key,
            403 => Problem::Used,
            429 => Problem::Busy,
            _ => Problem::Other,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Problem::Key => "Azure didn't accept the key. Check the key and the region.",
            Problem::Used => "Azure said no. This month's free amount may be used up.",
            Problem::Busy => "Azure needs a short break. Liriko tries again later.",
            Problem::Other => "Azure has a problem right now. Liriko tries again later.",
        }
    }
}

#[derive(Default)]
struct Status {
    key: Option<Key>,
    pause: Pause,
    problem: Option<Problem>,
    /// `problem` changed and the windows don't know yet.
    changed: bool,
}

pub struct Azure {
    url: String,
    http: reqwest::Client,
    status: Mutex<Status>,
    pub(crate) now: Box<dyn Fn() -> i64 + Send + Sync>,
}

pub static AZURE: LazyLock<Azure> = LazyLock::new(|| Azure::new("https://api.cognitive.microsofttranslator.com"));

/// Azure's own client: it never follows a redirect.
fn client() -> reqwest::Client {
    // LEARN(human): when a request is sent on to another server, the client only takes off the
    // secrets it knows, such as `Authorization`. Our key is in a header it doesn't know, so it
    // would travel along. Azure has no reason to redirect: one counts as a refusal.
    let builder = reqwest::Client::builder().timeout(Duration::from_secs(12)).redirect(reqwest::redirect::Policy::none());
    // the tests' servers are on this PC, never behind a proxy
    let builder = if cfg!(test) { builder.no_proxy() } else { builder };
    builder.build().expect("Azure's HTTP client")
}

impl Azure {
    pub(crate) fn new(url: &str) -> Self {
        Azure { url: url.to_string(), http: client(), status: Mutex::default(), now: Box::new(crate::util::now_ms) }
    }

    pub fn has_key(&self) -> bool {
        self.status.lock().unwrap().key.is_some()
    }

    pub fn region(&self) -> String {
        self.status.lock().unwrap().key.as_ref().map(|k| k.region.clone()).unwrap_or_default()
    }

    pub fn problem(&self) -> Option<Problem> {
        self.status.lock().unwrap().problem
    }

    /// The problem, but only when it changed since the last call. Some(None) = solved.
    pub fn news(&self) -> Option<Option<Problem>> {
        let mut s = self.status.lock().unwrap();
        std::mem::take(&mut s.changed).then_some(s.problem)
    }

    /// Use another key (or none). Old problems and pauses belonged to the old key.
    pub fn set_key(&self, key: Option<Key>) {
        *self.status.lock().unwrap() = Status { key, ..Default::default() };
    }

    /// How long until Azure may be asked again. None = now.
    pub(crate) fn wait_ms(&self) -> Option<i64> {
        let now = (self.now)();
        self.status.lock().unwrap().pause.until(now).map(|until| until - now)
    }

    /// Every request to Azure goes through here: one result per text, in the same order.
    async fn ask(&self, path: &str, query: &[(&str, &str)], texts: &[&str]) -> Result<Vec<Value>, Fail> {
        if self.wait_ms().is_some() {
            return Err(Fail::Refused);
        }
        let Some(key) = self.status.lock().unwrap().key.clone() else { return Err(Fail::Refused) };
        let mut secret = HeaderValue::from_str(&key.key).map_err(|_| Fail::Refused)?;
        secret.set_sensitive(true);
        let mut req = self
            .http
            .post(format!("{}/{path}", self.url))
            .query(&[("api-version", "3.0")])
            .query(query)
            .header("Ocp-Apim-Subscription-Key", secret)
            .json(&texts.iter().map(|t| json!({ "Text": t })).collect::<Vec<_>>());
        if !key.region.is_empty() {
            req = req.header("Ocp-Apim-Subscription-Region", &key.region);
        }
        let resp = req.send().await.map_err(|e| {
            crate::log::write("AZURE", &format!("{path} failed: {e}"));
            fail_kind(false, e.is_timeout())
        })?;
        let code = resp.status().as_u16();
        let body = resp.json::<Value>().await;
        if code != 200 {
            // Azure's own number says more than the HTTP one, e.g. 401000
            let detail = body.ok().and_then(|b| b["error"]["code"].as_i64()).unwrap_or(0);
            crate::log::write("AZURE", &format!("{path} refused: {code} ({detail})"));
            self.refused(&key, code);
            return Err(Fail::Refused);
        }
        let items = body.map_err(|e| fail_kind(true, e.is_timeout()))?;
        let items = items.as_array().filter(|a| a.len() == texts.len()).cloned().ok_or(Fail::Refused)?;
        let now = (self.now)();
        let mut s = self.status.lock().unwrap();
        if s.key.as_ref() == Some(&key) {
            s.pause.answered(now);
            s.changed |= s.problem.take().is_some();
        }
        Ok(items)
    }

    fn refused(&self, key: &Key, code: u16) {
        let now = (self.now)();
        let mut s = self.status.lock().unwrap();
        // LEARN(human): 400 means "this one question was odd", so other songs may still ask.
        // An answer for a key that was replaced meanwhile says nothing about the new key.
        if code == 400 || s.key.as_ref() != Some(key) {
            return;
        }
        s.pause.refused(now);
        let problem = Some(Problem::from_status(code));
        s.changed |= s.problem != problem;
        s.problem = problem;
    }

    /// Try the key with one tiny translation. Ok(false) = no connection, so not checked.
    async fn check(&self) -> Result<bool, Problem> {
        match self.ask("translate", &[("to", "en")], &["hola"]).await {
            Ok(_) => Ok(true),
            Err(Fail::Offline) => Ok(false),
            Err(Fail::Refused) => Err(self.problem().unwrap_or(Problem::Other)),
        }
    }

    /// Fill in what `prior` lacks. Always returns a memo (possibly partial).
    /// Leaves `at_ms` alone: that is the time Google was asked.
    pub(crate) async fn run(&self, texts: &[String], want: &Want<'_>, prior: Option<&Memo>) -> Memo {
        let mut memo = begin(texts, prior);
        let uniq = uniq_lines(texts);
        let mut fail = None;
        memo.lang = memo.lang.take().or_else(|| crate::lang::guess(texts).map(String::from));

        // 1) English, unless nobody would see it: Azure counts every letter.
        let wanted = want.translate && memo.lang.as_deref().is_none_or(|l| crate::enrich::translatable(l, want.excluded));
        if wanted && !memo.trans_ok {
            let mut seen: Vec<(String, usize)> = Vec::new(); // language -> letters
            let mut ok = true;
            for batch in batches(&uniq) {
                let lines: Vec<&str> = batch.iter().map(String::as_str).collect();
                let items = match self.ask("translate", &[("to", "en")], &lines).await {
                    Ok(items) => items,
                    Err(why) => {
                        fail = Some(why);
                        ok = false;
                        break;
                    }
                };
                for (line, item) in lines.iter().zip(&items) {
                    if let Some(l) = item["detectedLanguage"]["language"].as_str() {
                        let l = l.to_lowercase().split('-').next().unwrap_or("").to_string();
                        match seen.iter_mut().find(|(k, _)| *k == l) {
                            Some((_, n)) => *n += line.chars().count(),
                            None => seen.push((l, line.chars().count())),
                        }
                    }
                    let english = item["translations"][0]["text"].as_str().unwrap_or("").trim();
                    if !english.is_empty() && !english.eq_ignore_ascii_case(line) {
                        fill(texts, line, |i| memo.trans[i] = Some(english.to_string()));
                    }
                }
            }
            memo.trans_ok = ok;
            // LEARN(human): Azure names a language for every line and is easily wrong on short
            // ones, so the language with the most letters wins, not the first one.
            if memo.lang.is_none() {
                memo.lang = seen.into_iter().max_by_key(|(_, n)| *n).map(|(l, _)| l);
            }
        }

        // 2) Latin letters: on this PC where possible, the rest from Azure.
        if want.roman {
            let lang = memo.lang.clone().unwrap_or_default();
            let japanese = lang == "ja" || uniq.iter().any(|l| has_kana(l));
            let mut ask: Vec<(Script, Vec<&str>)> = Vec::new();
            for line in uniq.iter().filter(|l| needs_roman(l)) {
                if texts.iter().position(|t| t.trim() == line).is_some_and(|i| memo.roman_firm[i] && memo.roman[i].is_some()) {
                    continue;
                }
                let local = romanize(line, japanese);
                let good = local.as_deref().is_some_and(|r| !needs_roman(r));
                if let Some(r) = local {
                    fill(texts, line, |i| memo.roman[i] = Some(r.clone()));
                }
                if let (false, Some(script)) = (good, script_of(line, &lang, japanese)) {
                    match ask.iter_mut().find(|(s, _)| *s == script) {
                        Some((_, lines)) => lines.push(line),
                        None => ask.push((script, vec![line])),
                    }
                }
            }
            let mut ok = fail.is_none();
            // Azure takes at most 10 lines per request here
            let mut parts: Vec<(Script, &[&str])> = Vec::new();
            for (script, lines) in &ask {
                for ten in lines.chunks(10) {
                    parts.push((*script, ten));
                }
            }
            for ((lang, script), lines) in parts {
                if !ok {
                    break;
                }
                let query = [("language", lang), ("fromScript", script), ("toScript", "Latn")];
                match self.ask("transliterate", &query, lines).await {
                    Ok(items) => {
                        for (line, item) in lines.iter().zip(&items) {
                            let latin = item["text"].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
                            if !latin.is_empty() && latin != **line {
                                fill(texts, line, |i| {
                                    memo.roman[i] = Some(latin.clone());
                                    memo.roman_firm[i] = true;
                                });
                            }
                        }
                    }
                    Err(why) => {
                        fail = Some(why);
                        ok = false;
                    }
                }
            }
            memo.roman_ok = ok;
        }
        memo.offline = fail == Some(Fail::Offline);
        memo
    }
}

/// Call `f` for every place this line is sung.
fn fill(texts: &[String], line: &str, mut f: impl FnMut(usize)) {
    for (i, _) in texts.iter().enumerate().filter(|(_, t)| t.trim() == line) {
        f(i);
    }
}

/// Azure's names for (language, script).
type Script = (&'static str, &'static str);

/// What Azure must be told to romanize this line. None = it can't, or this PC does it.
fn script_of(line: &str, lang: &str, japanese: bool) -> Option<Script> {
    if line.chars().count() > 1000 {
        return None; // over Azure's limit; no real lyric line is
    }
    // One script, several languages: the song's language decides, else the most common one.
    let pick = |langs: &[&'static str]| langs.iter().copied().find(|l| *l == lang).unwrap_or(langs[0]);
    line.chars().find_map(|c| {
        Some(match c {
            '\u{0900}'..='\u{097F}' => (pick(&["hi", "mr", "ne", "sa", "gom", "mai", "brx"]), "Deva"),
            '\u{0980}'..='\u{09FF}' => (pick(&["bn", "as"]), "Beng"),
            '\u{0A00}'..='\u{0A7F}' => ("pa", "Guru"),
            '\u{0A80}'..='\u{0AFF}' => ("gu", "Gujr"),
            '\u{0B00}'..='\u{0B7F}' => ("or", "Orya"),
            '\u{0B80}'..='\u{0BFF}' => ("ta", "Taml"),
            '\u{0C00}'..='\u{0C7F}' => ("te", "Telu"),
            '\u{0C80}'..='\u{0CFF}' => ("kn", "Knda"),
            '\u{0D00}'..='\u{0D7F}' => ("ml", "Mlym"),
            '\u{0D80}'..='\u{0DFF}' => ("si", "Sinh"),
            '\u{0E00}'..='\u{0E7F}' => ("th", "Thai"),
            '\u{0590}'..='\u{05FF}' => ("he", "Hebr"),
            '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' => (pick(&["ar", "fa", "ur", "sd", "ks"]), "Arab"),
            '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}' if japanese => ("ja", "Jpan"),
            _ => return None,
        })
    })
}

// ---------- the key on disk ----------
// Not in settings.json: that file goes to every window and is easily shared.

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// Try a key that is not saved yet, without touching the one in use.
pub async fn try_key(key: &Key) -> Result<bool, Problem> {
    let azure = Azure::new(&AZURE.url);
    azure.set_key(Some(key.clone()));
    azure.check().await
}

/// Load the saved key at start.
pub fn init(data_dir: &Path) {
    let path = data_dir.join("azure.key");
    if let Ok(bytes) = std::fs::read(&path) {
        let key = unlock(&bytes).and_then(|b| serde_json::from_slice(&b).ok());
        if key.is_none() {
            crate::log::write("AZURE", "the saved key can't be read (other Windows account?): enter it again");
        }
        AZURE.set_key(key);
    }
    let _ = FILE.set(path);
}

/// Keep this key (None = forget it), on disk and in use.
pub fn save(key: Option<Key>) -> Result<(), String> {
    let path = FILE.get().ok_or("not ready")?;
    match &key {
        Some(k) => {
            let bytes = lock(&serde_json::to_vec(k).map_err(|e| e.to_string())?).ok_or("Windows couldn't encrypt the key.")?;
            write_private(path, &bytes).map_err(|e| format!("The key couldn't be saved: {e}"))?;
        }
        None => match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("The key couldn't be removed: {e}")),
            _ => {}
        },
    }
    AZURE.set_key(key);
    Ok(())
}

#[cfg(windows)]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::util::write_atomic(path, bytes)
}

/// Readable by this user only.
#[cfg(not(windows))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::remove_file(path);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?.write_all(bytes)
}

// LEARN(human): on Windows the file is locked with DPAPI: only this Windows account can open
// it, so a copy of the folder on another PC is useless. Elsewhere the file's rights protect it.
#[cfg(windows)]
fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: `input` points at `data`, which outlives the call and is only read. On success
    // Windows allocates `out`; it is copied, then freed once.
    unsafe {
        if protect {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(HLOCAL(out.pbData as *mut _));
        Some(bytes)
    }
}

#[cfg(windows)]
fn lock(plain: &[u8]) -> Option<Vec<u8>> {
    dpapi(plain, true)
}
#[cfg(windows)]
fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
    dpapi(locked, false)
}
#[cfg(not(windows))]
fn lock(plain: &[u8]) -> Option<Vec<u8>> {
    Some(plain.to_vec())
}
#[cfg(not(windows))]
fn unlock(locked: &[u8]) -> Option<Vec<u8>> {
    Some(locked.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enrich::{Google, Sources};
    use std::sync::Arc;

    /// Not real keys.
    const KEY: &str = "0000test0000test0000test0000test";

    type Requests = Arc<Mutex<Vec<(String, Vec<String>)>>>;

    /// A local server in Azure's place. `reply` gets the request's head and texts, and gives
    /// status + body. Returns its address and what it was asked.
    fn fake(reply: impl Fn(&str, &[String]) -> (u16, Value) + Send + 'static) -> (String, Requests) {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let seen: Requests = Arc::default();
        let log = seen.clone();
        std::thread::spawn(move || {
            for c in server.incoming() {
                let mut c = c.unwrap();
                let mut got = Vec::new();
                let (head, body) = loop {
                    let mut buf = [0; 4096];
                    let n = c.read(&mut buf).unwrap();
                    assert!(n > 0, "request cut off");
                    got.extend_from_slice(&buf[..n]);
                    let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                    let head = String::from_utf8_lossy(&got[..end]).to_lowercase();
                    let len: usize = head.lines().find_map(|l| l.strip_prefix("content-length: ")).unwrap().parse().unwrap();
                    if got.len() >= end + 4 + len {
                        break (head, got[end + 4..].to_vec());
                    }
                };
                // Google's stand-in gets a form instead of JSON
                let texts: Vec<String> = serde_json::from_slice::<Vec<Value>>(&body)
                    .map(|v| v.iter().map(|t| t["Text"].as_str().unwrap().to_string()).collect())
                    .unwrap_or_default();
                let (status, body) = reply(&head, &texts);
                log.lock().unwrap().push((head, texts));
                let body = body.to_string();
                let _ = write!(c, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        (url, seen)
    }

    /// What a working Azure answers: "EN <line>" and "la <n>".
    fn works(head: &str, texts: &[String]) -> (u16, Value) {
        let one = |t: &String| {
            if head.starts_with("post /transliterate") {
                json!({ "text": format!("la {}", t.chars().count()), "script": "Latn" })
            } else {
                let lang = if t.is_ascii() { "en" } else { "hi" };
                let english = if t.is_ascii() { t.clone() } else { format!("EN {t}") };
                json!({ "detectedLanguage": { "language": lang, "score": 1.0 }, "translations": [{ "text": english, "to": "en" }] })
            }
        };
        (200, texts.iter().map(one).collect())
    }

    fn azure(url: &str) -> Azure {
        let a = Azure::new(url);
        a.set_key(Some(Key::new(KEY, "Southeast Asia").ok().unwrap()));
        a
    }

    fn http() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().unwrap()
    }

    fn lines(l: &[&str]) -> Vec<String> {
        l.iter().map(|t| t.to_string()).collect()
    }

    const ALL: Want = Want { roman: true, translate: true, excluded: &[] };

    fn ask(a: &Azure, texts: &[String], want: &Want, prior: Option<&Memo>) -> Memo {
        tauri::async_runtime::block_on(a.run(texts, want, prior))
    }

    #[test]
    fn a_hindi_song_gets_english_and_latin_letters() {
        let (url, seen) = fake(works);
        let mut song: Vec<String> = (1..=12).map(|n| "आ".repeat(n)).collect();
        song.push("Come on".into());
        song.push(song[0].clone()); // a line that is sung twice
        let m = ask(&azure(&url), &song, &ALL, None);
        assert!(m.complete(true) && !m.offline);
        assert_eq!(m.lang.as_deref(), Some("hi"));
        assert_eq!(m.trans[1].as_deref(), Some("EN आआ"));
        assert_eq!(m.roman[11].as_deref(), Some("la 12"));
        assert_eq!((&m.trans[13], &m.roman[13]), (&m.trans[0], &m.roman[0]), "both places");
        assert_eq!((&m.trans[12], &m.roman[12]), (&None, &None), "an English line needs nothing");

        let seen = seen.lock().unwrap();
        let sizes: Vec<usize> = seen.iter().map(|(_, t)| t.len()).collect();
        assert_eq!(sizes, [13, 10, 2], "one translation, then Latin letters in tens");
        let head = &seen[0].0;
        assert!(head.starts_with("post /translate?api-version=3.0&to=en "), "{head}");
        assert!(head.contains(&format!("ocp-apim-subscription-key: {KEY}")));
        assert!(head.contains("ocp-apim-subscription-region: southeastasia"));
        assert!(seen[1].0.starts_with("post /transliterate?api-version=3.0&language=hi&fromscript=deva&toscript=latn "));
    }

    #[test]
    fn nothing_is_sent_that_this_pc_can_do_or_nobody_sees() {
        let (url, seen) = fake(works);
        let a = azure(&url);
        let sent = || std::mem::take(&mut *seen.lock().unwrap()).into_iter().map(|(h, _)| h[6..13].to_string()).collect::<Vec<_>>();
        let korean = lines(&["안녕하세요", "사랑해"]);
        let m = ask(&a, &korean, &ALL, None);
        assert!(m.complete(true) && m.roman[0].is_some());
        assert_eq!(sent(), ["transla"], "Korean is romanized on this PC");

        let hindi = lines(&["तुम ही देखो ना"]);
        let m = ask(&a, &hindi, &Want { translate: false, ..ALL }, None);
        assert!(m.roman_ok && !m.trans_ok && m.roman[0].is_some());
        assert_eq!(sent().len(), 1, "translation off: only Latin letters");

        let telugu = lines(&["నువ్వే"]);
        ask(&a, &telugu, &Want { roman: false, excluded: &["te".into()], ..ALL }, None);
        assert_eq!(sent().len(), 0, "under Don't translate");

        ask(&a, &hindi, &Want { roman: false, ..ALL }, Some(&m));
        assert_eq!(sent(), ["transla"], "the translation is still missing");
    }

    #[test]
    fn a_wrong_key_is_reported_and_not_tried_for_every_song() {
        let (url, seen) = fake(|_, _| (401, json!({ "error": { "code": 401000, "message": "no" } })));
        let a = azure(&url);
        let song = lines(&["तुम ही देखो ना"]);
        let m = ask(&a, &song, &ALL, None);
        assert!(!m.trans_ok && !m.roman_ok && !m.offline);
        ask(&a, &song, &ALL, None);
        assert_eq!(seen.lock().unwrap().len(), 1);
        assert_eq!(a.news(), Some(Some(Problem::Key)));
        assert_eq!(a.news(), None, "told once");

        a.set_key(Some(Key::new(KEY, "").ok().unwrap()));
        assert!(a.problem().is_none() && a.wait_ms().is_none(), "a new key starts fresh");
    }

    #[test]
    fn a_problem_goes_away_when_azure_answers_again() {
        let (url, seen) = fake(|head, texts| if texts[0] == "एक" { (403, json!({})) } else { works(head, texts) });
        let mut a = azure(&url);
        let clock = Arc::new(std::sync::atomic::AtomicI64::new(1_000_000_000));
        let c = clock.clone();
        a.now = Box::new(move || c.load(std::sync::atomic::Ordering::SeqCst));
        ask(&a, &lines(&["एक"]), &ALL, None);
        assert_eq!(a.news(), Some(Some(Problem::Used)));
        assert_eq!(a.wait_ms(), Some(5 * 60_000));
        clock.fetch_add(5 * 60_000, std::sync::atomic::Ordering::SeqCst);
        assert!(ask(&a, &lines(&["दो"]), &ALL, None).complete(true));
        assert_eq!(a.news(), Some(None), "solved");
        assert_eq!(seen.lock().unwrap().len(), 3);
    }

    #[test]
    fn one_odd_song_does_not_stop_the_others() {
        let (url, _) = fake(|_, _| (400, json!({})));
        let a = azure(&url);
        assert!(!ask(&a, &lines(&["एक"]), &ALL, None).trans_ok);
        assert!(a.wait_ms().is_none() && a.problem().is_none());
        // an answer with a line too few can't be matched to the lines
        let (url, _) = fake(|_, _| (200, json!([])));
        let m = ask(&azure(&url), &lines(&["एक"]), &ALL, None);
        assert!(!m.trans_ok && m.trans[0].is_none());
    }

    #[test]
    fn google_only_gets_what_azure_left_open() {
        let song = lines(&["तुम ही देखो ना"]);
        let google_says = |_: &str, _: &[String]| (200, json!([[["Look", "x"], [null, null, null, "dekho"]], null, "hi"]));
        let both = |status: u16| {
            let (azure_url, _) = fake(move |h, t| if status == 200 { works(h, t) } else { (status, json!({})) });
            let (google_url, asked) = fake(google_says);
            let (a, g) = (azure(&azure_url), Google::new(&google_url));
            let m = tauri::async_runtime::block_on(Sources::pair(&a, &g).run(&http(), &song, &ALL, None));
            let n = asked.lock().unwrap().len();
            (m.trans[0].clone().unwrap(), n)
        };
        assert_eq!(both(200), ("EN तुम ही देखो ना".into(), 0));
        assert_eq!(both(429), ("Look".into(), 1));
    }

    /// A song that stays on screen; its clock only moves when it sleeps.
    struct Playing<'a> {
        azure: &'a Azure,
        clock: Arc<std::sync::atomic::AtomicI64>,
        asked_at: Vec<i64>,
    }

    impl crate::enrich::Song for Playing<'_> {
        fn wanted(&mut self, _: Option<&Memo>) -> bool {
            true
        }
        async fn ask(&mut self, prior: Option<&Memo>) -> Memo {
            self.asked_at.push(self.clock.load(std::sync::atomic::Ordering::SeqCst) / 60_000);
            assert!(self.asked_at.len() < 5, "asks without end");
            Sources::azure_only(self.azure).run(&http(), &lines(&["एक"]), &ALL, prior).await
        }
        async fn sleep(&mut self, ms: u64) {
            self.clock.fetch_add(ms as i64, std::sync::atomic::Ordering::SeqCst);
        }
    }

    #[test]
    fn the_song_on_screen_asks_again_when_azures_pause_ends() {
        let play = |first: (u16, Value)| {
            let n = std::sync::atomic::AtomicUsize::new(0);
            let (url, _) = fake(move |h, t| if n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 { first.clone() } else { works(h, t) });
            let mut a = azure(&url);
            let clock = Arc::new(std::sync::atomic::AtomicI64::new(0));
            let c = clock.clone();
            a.now = Box::new(move || c.load(std::sync::atomic::Ordering::SeqCst));
            let mut song = Playing { azure: &a, clock, asked_at: vec![] };
            tauri::async_runtime::block_on(crate::enrich::keep_asking(Sources::azure_only(&a), &mut song, true, None));
            song.asked_at
        };
        assert_eq!(play((429, json!({}))), [0, 5]);
        assert_eq!(play((200, json!("odd"))), [0], "an unusable answer is not asked for again");
    }

    #[test]
    fn a_redirect_never_gets_the_key() {
        use std::io::{Read, Write};
        let (elsewhere, seen) = fake(works);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for c in server.incoming() {
                let mut c = c.unwrap();
                let _ = c.read(&mut [0; 16384]);
                // 307 = send the same request, body and all, over there
                let _ = write!(c, "HTTP/1.1 307 X\r\nLocation: {elsewhere}/translate\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            }
        });
        let a = azure(&url);
        let m = ask(&a, &lines(&["एक"]), &ALL, None);
        assert!(seen.lock().unwrap().is_empty(), "the other server was asked, with the key");
        assert!(!m.trans_ok && !m.offline);
        assert_eq!(a.problem(), Some(Problem::Other), "a redirect counts as a refusal");
    }

    #[test]
    fn no_connection_counts_as_offline() {
        let m = ask(&azure("http://127.0.0.1:1"), &lines(&["एक"]), &ALL, None);
        assert!(m.offline && !m.trans_ok);
    }

    #[test]
    fn pasted_keys_are_tidied() {
        let k = Key::new(&format!(" {KEY}\n"), " Southeast Asia ").ok().unwrap();
        assert_eq!((k.key.as_str(), k.region.as_str()), (KEY, "southeastasia"));
        assert_eq!(Key::new(KEY, "Global").ok().unwrap().region, "");
        assert!(Key::new("short", "").is_err());
        assert!(Key::new(&"é".repeat(20), "").is_err());
        assert!(Key::new(KEY, "https://x").is_err());
    }

    #[test]
    fn the_key_file_can_be_read_back() {
        let plain = KEY.as_bytes();
        let locked = lock(plain).unwrap();
        assert!(unlock(&locked).as_deref() == Some(plain));
        if cfg!(windows) {
            assert!(!locked.windows(8).any(|w| w == &plain[..8]), "encrypted on Windows");
            assert!(unlock(b"not a locked file").is_none());
        }
    }
}
