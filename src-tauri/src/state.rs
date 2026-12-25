use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;
use std::sync::Mutex;
use tauri::menu::CheckMenuItem;
use tauri::Wry;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct WinRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub hover_hide: bool,
    pub romanize: bool,
    pub translate: bool,
    /// Unofficial sources, off until the user turns them on (they can break or be blocked).
    /// Musixmatch: more lyrics and word timings. Google: online romanization + translation.
    pub musixmatch: bool,
    pub google: bool,
    /// Azure Translator with the user's own key (the key itself is in azure.key).
    pub azure: bool,
    pub karaoke: bool,
    pub always_on_top: bool,
    pub paused: bool,
    pub mini_mode: bool,
    pub autostart: bool,
    pub show_next: bool,
    pub art_colors: bool,
    pub font_scale: f64,
    pub outline: f64,
    pub text_color: String,
    /// "classic" (current + next line) or "stage" (scrolling karaoke stage).
    pub layout: String,
    /// Lines visible on the karaoke stage.
    pub stage_lines: u32,
    /// "left" | "center" | "right"
    pub align: String,
    /// "top" | "middle" | "bottom"
    pub valign: String,
    /// "bahnschrift" | "segoe" | "sitka" | "gothic"
    pub font: String,
    /// Wider letter/word/line spacing (easier reading, dyslexia-friendly).
    pub spacious: bool,
    /// Theme background: "none" | "solid" | "gradient" | "glass" | "art".
    pub frame: String,
    pub frame_color: String,
    /// Second gradient color.
    pub frame_color2: String,
    /// 0..1
    pub frame_opacity: f64,
    /// "lyrics" (box hugs the lyrics) | "window" (fills the whole overlay).
    pub frame_fit: String,
    pub frame_radius: f64,
    pub frame_padding: f64,
    pub frame_shadow: bool,
    /// Border thickness in px (0 = no border).
    pub border_width: f64,
    /// Hex color or "accent".
    pub border_color: String,
    /// "solid" | "dashed" | "dotted" | "double"
    pub border_style: String,
    pub border_glow: bool,
    /// Hide the overlay after this many seconds without music (0 = never).
    pub idle_hide_secs: u32,
    /// Show romanized (Latin) text as the main line, original script small underneath.
    pub latin_first: bool,
    /// Hide while a fullscreen app (game, video) is in front on the same screen.
    pub hide_fullscreen: bool,
    /// Read the screen behind the lyrics and strengthen the outline on bright backgrounds.
    pub auto_contrast: bool,
    /// Look for a newer Liriko on GitHub (start + every 12 h). Never installs anything.
    pub check_updates: bool,
    /// Update the user chose to skip (e.g. "v0.3.1"); a newer one shows again.
    pub skipped_update: String,
    /// "Remind me later": no update notice before this time (ms since 1970).
    pub update_snooze_until: i64,
    /// Discord status: "off" | "song" (title + artist) | "lyrics" (title + current line).
    pub discord: String,
    /// Battery saver: "auto" (on battery) | "always" | "off".
    pub power_mode: String,
    /// Settings window colors: "system" | "light" | "dark".
    pub ui_theme: String,
    /// Saved looks ("theme presets").
    pub presets: Vec<Preset>,
    /// First-run guide finished.
    pub onboarded: bool,
    /// action -> shortcut, e.g. "stage" -> "Ctrl+Alt+K"
    pub hotkeys: BTreeMap<String, String>,
    pub excluded_langs: Vec<String>,
    pub window: Option<WinRect>,
    pub mini_window: Option<WinRect>,
    /// Unlocked window (drag/resize). Never persisted as true.
    pub move_mode: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hover_hide: true,
            romanize: true,
            translate: true,
            musixmatch: false,
            google: false,
            azure: false,
            karaoke: true,
            always_on_top: true,
            paused: false,
            mini_mode: false,
            autostart: false,
            show_next: true,
            art_colors: true,
            font_scale: 1.0,
            outline: 1.0,
            text_color: "#ffffff".into(),
            layout: "classic".into(),
            stage_lines: 5,
            align: "center".into(),
            valign: "bottom".into(),
            font: "bahnschrift".into(),
            spacious: false,
            frame: "none".into(),
            frame_color: "#0b0e15".into(),
            frame_color2: "#3a1d5c".into(),
            frame_opacity: 0.7,
            frame_fit: "lyrics".into(),
            frame_radius: 14.0,
            frame_padding: 14.0,
            frame_shadow: false,
            border_width: 0.0,
            border_color: "accent".into(),
            border_style: "solid".into(),
            border_glow: false,
            idle_hide_secs: 30,
            latin_first: false,
            hide_fullscreen: true,
            auto_contrast: false,
            check_updates: true,
            skipped_update: String::new(),
            update_snooze_until: 0,
            discord: "off".into(),
            power_mode: "auto".into(),
            ui_theme: "system".into(),
            presets: default_presets(),
            onboarded: false,
            hotkeys: default_hotkeys(),
            excluded_langs: vec!["en".into(), "id".into()],
            window: None,
            mini_window: None,
            move_mode: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Subset of settings (camelCase keys), applied as a patch.
    pub look: serde_json::Value,
}

pub fn default_presets() -> Vec<Preset> {
    use serde_json::json;
    vec![
        Preset {
            name: "Desk".into(),
            look: json!({ "layout": "classic", "align": "center", "valign": "bottom", "font": "bahnschrift",
                          "fontScale": 1.0, "outline": 1.0, "frame": "none", "borderWidth": 0.0, "showNext": true, "karaoke": true }),
        },
        Preset {
            name: "Gaming".into(),
            look: json!({ "layout": "classic", "align": "right", "valign": "top", "font": "segoe",
                          "fontScale": 0.8, "outline": 1.4, "frame": "solid", "frameColor": "#080a0e", "frameOpacity": 0.8, "frameRadius": 12.0, "borderWidth": 0.0, "showNext": false, "karaoke": false }),
        },
        Preset {
            name: "Karaoke night".into(),
            look: json!({ "layout": "stage", "align": "center", "valign": "middle", "font": "bahnschrift",
                          "fontScale": 1.35, "outline": 1.2, "frame": "none", "borderWidth": 0.0, "stageLines": 5, "karaoke": true }),
        },
    ]
}

/// Old "backdrop" switch (dark box) -> solid theme background.
pub fn migrate_look(v: &mut serde_json::Value) {
    let Some(obj) = v.as_object_mut() else { return };
    if let Some(old) = obj.remove("backdrop") {
        if !obj.contains_key("frame") {
            if old.as_bool() == Some(true) {
                obj.insert("frame".into(), "solid".into());
                obj.insert("frameColor".into(), "#080a0e".into());
                obj.insert("frameOpacity".into(), 0.8.into());
                obj.insert("frameRadius".into(), 12.0.into());
            } else {
                obj.insert("frame".into(), "none".into());
            }
        }
    }
}

pub fn default_hotkeys() -> BTreeMap<String, String> {
    [
        // Ctrl+Alt+T opens a terminal on most Linux desktops
        ("tap", if cfg!(target_os = "linux") { "Ctrl+Alt+Y" } else { "Ctrl+Alt+T" }),
        ("stage", "Ctrl+Alt+K"),
        ("align", "Ctrl+Alt+A"),
        ("toggle", "Ctrl+Alt+L"),
        ("unlock", "Ctrl+Alt+U"),
        ("mini", "Ctrl+Alt+M"),
        ("next", "Ctrl+Alt+N"),
        ("earlier", "Ctrl+Alt+Left"),
        ("later", "Ctrl+Alt+Right"),
        ("reset_offset", "Ctrl+Alt+0"),
    ]
    .into_iter()
    .map(|(a, k)| (a.to_string(), k.to_string()))
    .collect()
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    /// Song key (artist + title), shared by all players: used for cache and offsets.
    pub key: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub source_app: String,
    pub duration_sec: f64,
    pub elapsed_sec: f64,
    pub sampled_at_ms: i64,
    pub playing: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Word {
    pub t: f64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Start time in seconds (-1 for unsynced lyrics).
    pub t: f64,
    pub text: String,
    pub roman: Option<String>,
    pub trans: Option<String>,
    /// Word/syllable timings when the source has them.
    pub words: Option<Vec<Word>>,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LyricsPayload {
    pub track_id: String,
    /// "idle" | "loading" | "ok" | "none" | "trying" (the lookup failed, it is tried again)
    pub status: String,
    pub provider: String,
    pub label: String,
    pub lang: Option<String>,
    pub synced: bool,
    pub lines: Vec<Line>,
    pub candidate_index: usize,
    pub candidate_count: usize,
    /// Per-song timing offset in seconds (+ = lyrics later).
    pub offset: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Candidate {
    pub provider: String,
    pub label: String,
    pub synced: Option<String>,
    pub plain: Option<String>,
    /// Musixmatch richsync JSON (word timings).
    pub richsync: Option<String>,
    pub duration: f64,
    pub instrumental: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtPayload {
    pub track_id: String,
    pub url: String,
}

#[derive(Default)]
pub struct Candidates {
    pub track_id: String,
    pub list: Vec<Candidate>,
    pub index: usize,
    /// The list is empty because the lookup failed, not because there are no lyrics.
    pub trying: bool,
}

pub struct MxmSession {
    pub token: String,
    pub expires_ms: i64,
    pub cookie: String,
}

impl Default for MxmSession {
    fn default() -> Self {
        Self { token: String::new(), expires_ms: 0, cookie: "x-mxm-user-id=".into() }
    }
}

pub struct TrayItems {
    pub move_mode: CheckMenuItem<Wry>,
    pub classic: CheckMenuItem<Wry>,
    pub stage: CheckMenuItem<Wry>,
    pub mini: CheckMenuItem<Wry>,
    pub paused: CheckMenuItem<Wry>,
}

#[derive(Default)]
pub struct SearchResults {
    /// Song playing when the search started, so "Use" won't save to a later song.
    pub track_id: Option<String>,
    pub list: Vec<Candidate>,
}

pub struct Shared {
    pub settings: Mutex<Settings>,
    pub track: Mutex<Option<Track>>,
    pub lyrics: Mutex<LyricsPayload>,
    pub candidates: Mutex<Candidates>,
    pub art: Mutex<Option<ArtPayload>>,
    pub offsets: Mutex<HashMap<String, f64>>,
    pub mxm: Mutex<MxmSession>,
    /// Lyrics box in CSS px inside the window: x, y, w, h.
    pub hit_rect: Mutex<Option<(f64, f64, f64, f64)>>,
    pub tray: Mutex<Option<TrayItems>>,
    /// Last time the overlay window was moved (for snap-to-edges after a drag).
    pub last_move: Mutex<Option<Instant>>,
    /// Results of the last manual lyrics search.
    pub search: Mutex<SearchResults>,
    /// Registered global shortcut id -> action.
    pub hotkey_ids: Mutex<HashMap<u32, String>>,
    /// Battery saver active right now (see power.rs).
    pub low_power: std::sync::atomic::AtomicBool,
    pub http: reqwest::Client,
    pub data_dir: PathBuf,
}

/// Settings saved before the source switches existed: those users already had
/// Musixmatch and Google working, so keep them on. New installs start with both off.
pub fn migrate_sources(v: &mut serde_json::Value) {
    let Some(obj) = v.as_object_mut() else { return };
    for key in ["musixmatch", "google"] {
        obj.entry(key).or_insert(serde_json::Value::Bool(true));
    }
}

/// Text of a file saved by hand in any common encoding: UTF-8 with or without a BOM
/// (Notepad "UTF-8 with BOM", PowerShell 5), or UTF-16 with a BOM (Notepad "Unicode").
fn decode_text(bytes: &[u8]) -> Option<String> {
    let utf16 = |rest: &[u8], le: bool| {
        let units: Vec<u16> = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| if le { u16::from_le_bytes(*c) } else { u16::from_be_bytes(*c) })
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).ok(),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

/// Read a JSON file. None when it doesn't exist yet (first run). A file that exists
/// but can't be read as JSON (cut off by a crash, odd encoding) is backed up first,
/// then treated as missing, so the next save never destroys the only copy.
fn read_json(path: &Path) -> Option<serde_json::Value> {
    let bytes = std::fs::read(path).ok()?;
    match decode_text(&bytes).and_then(|t| serde_json::from_str(&t).ok()) {
        Some(v) => Some(v),
        None => {
            crate::util::keep_bad_copy(path);
            None
        }
    }
}

/// settings.json is valid JSON but doesn't fit Settings (e.g. one value has the wrong
/// type after a downgrade or a hand edit). Decide what survives.
fn salvage_settings(v: &serde_json::Value) -> Settings {
    use serde_json::Value;
    // Not even an object: nothing to rescue (the backup still has it).
    let (Some(user), Ok(Value::Object(mut base))) = (v.as_object(), serde_json::to_value(Settings::default())) else {
        return Settings::default();
    };
    let fits = |obj: &serde_json::Map<String, Value>| serde_json::from_value::<Settings>(Value::Object(obj.clone())).is_ok();
    for (key, val) in user {
        let mut trial = base.clone();
        trial.insert(key.clone(), val.clone());
        if fits(&trial) {
            base = trial;
            continue;
        }
        // Lists the user built by hand: keep the good entries, drop only the broken ones.
        let partial = match (key.as_str(), val) {
            ("presets", Value::Array(items)) => Some(Value::Array(
                items.iter().filter(|p| serde_json::from_value::<Preset>((*p).clone()).is_ok()).cloned().collect(),
            )),
            ("hotkeys", Value::Object(map)) => {
                Some(Value::Object(map.iter().filter(|(_, k)| k.is_string()).map(|(a, k)| (a.clone(), k.clone())).collect()))
            }
            _ => None,
        };
        if let Some(p) = partial {
            let mut trial = base.clone();
            trial.insert(key.clone(), p);
            if fits(&trial) {
                base = trial;
            }
        }
    }
    serde_json::from_value(Value::Object(base)).unwrap_or_default()
}

impl Shared {
    /// (karaoke, musixmatch): what a lyrics lookup should ask for right now.
    pub fn lookup_switches(&self) -> (bool, bool) {
        let s = self.settings.lock().unwrap();
        (s.karaoke, s.musixmatch)
    }

    pub fn low_power(&self) -> bool {
        self.low_power.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn load_settings(data_dir: &Path) -> Settings {
        let path = data_dir.join("settings.json");
        let mut s = match read_json(&path) {
            None => Settings::default(),
            Some(mut v) => {
                migrate_look(&mut v);
                migrate_sources(&mut v);
                if let Some(list) = v.get_mut("presets").and_then(|p| p.as_array_mut()) {
                    for p in list {
                        if let Some(look) = p.get_mut("look") {
                            migrate_look(look);
                        }
                    }
                }
                serde_json::from_value(v.clone()).unwrap_or_else(|_| {
                    crate::util::keep_bad_copy(&path);
                    salvage_settings(&v)
                })
            }
        };
        s.move_mode = false;
        for (action, keys) in default_hotkeys() {
            s.hotkeys.entry(action).or_insert(keys);
        }
        if !(0.5..=3.0).contains(&s.font_scale) {
            s.font_scale = 1.0;
        }
        s
    }

    pub fn save_settings(&self) {
        let mut s = self.settings.lock().unwrap().clone();
        s.move_mode = false;
        if let Ok(text) = serde_json::to_string_pretty(&s) {
            if let Err(e) = crate::util::write_atomic(&self.data_dir.join("settings.json"), text.as_bytes()) {
                crate::log::write("SETTINGS", &format!("could not save settings: {e}"));
            }
        }
    }

    pub fn load_offsets(data_dir: &Path) -> HashMap<String, f64> {
        let path = data_dir.join("offsets.json");
        read_json(&path)
            .map(|v| {
                serde_json::from_value(v).unwrap_or_else(|_| {
                    crate::util::keep_bad_copy(&path);
                    HashMap::new()
                })
            })
            .unwrap_or_default()
    }

    pub fn save_offsets(&self) {
        let map = self.offsets.lock().unwrap().clone();
        if let Ok(text) = serde_json::to_string_pretty(&map) {
            if let Err(e) = crate::util::write_atomic(&self.data_dir.join("offsets.json"), text.as_bytes()) {
                crate::log::write("SETTINGS", &format!("could not save timing offsets: {e}"));
            }
        }
    }

    pub fn current_track(&self) -> Option<Track> {
        self.track.lock().unwrap().clone()
    }

    pub fn current_track_id(&self) -> Option<String> {
        self.track.lock().unwrap().as_ref().map(|t| t.id.clone())
    }

    pub fn offset_for(&self, key: &str) -> f64 {
        self.offsets.lock().unwrap().get(key).copied().unwrap_or(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("liriko-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_tmp() {
        let d = temp_dir("atomic");
        let f = d.join("settings.json");
        crate::util::write_atomic(&f, b"one").unwrap();
        crate::util::write_atomic(&f, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(left.is_empty(), "no temp files left behind");
    }

    #[test]
    fn cut_off_settings_are_backed_up_not_lost() {
        let d = temp_dir("cutoff");
        std::fs::write(d.join("settings.json"), r#"{"fontScale": 1.4, "lay"#).unwrap();
        let s = Shared::load_settings(&d);
        assert_eq!(s.font_scale, Settings::default().font_scale);
        let bad = std::fs::read_to_string(d.join("settings.bad.json")).unwrap();
        assert!(bad.contains("1.4"), "the user's file must survive as settings.bad.json");
    }

    #[test]
    fn one_bad_value_does_not_reset_everything() {
        let d = temp_dir("salvage");
        let file = serde_json::json!({
            "fontScale": "big",                 // wrong type: dropped
            "layout": "stage",                  // kept
            "hotkeys": { "next": "Ctrl+Alt+J", "tap": 5 },
            "presets": [ { "name": "Mine", "look": {} }, { "name": 3 } ]
        });
        std::fs::write(d.join("settings.json"), file.to_string()).unwrap();
        let s = Shared::load_settings(&d);
        assert_eq!(s.font_scale, Settings::default().font_scale);
        assert_eq!(s.layout, "stage");
        assert_eq!(s.hotkeys.get("next").map(String::as_str), Some("Ctrl+Alt+J"));
        assert_eq!(s.hotkeys.get("tap"), default_hotkeys().get("tap"), "broken shortcut falls back to its default");
        assert_eq!(s.presets.len(), 1);
        assert_eq!(s.presets[0].name, "Mine");
        assert!(d.join("settings.bad.json").exists());
    }

    #[test]
    fn unofficial_sources_off_for_new_installs_kept_for_existing_users() {
        let fresh = Settings::default();
        assert!(!fresh.musixmatch && !fresh.google, "new installs: LRCLib + offline only");

        let d = temp_dir("sources");
        std::fs::write(d.join("settings.json"), r#"{"fontScale": 1.2}"#).unwrap();
        let old = Shared::load_settings(&d);
        assert!(old.musixmatch && old.google, "0.3 users keep what already worked");

        std::fs::write(d.join("settings.json"), r#"{"musixmatch": false, "google": true}"#).unwrap();
        let chosen = Shared::load_settings(&d);
        assert!(!chosen.musixmatch && chosen.google, "a saved choice is never overridden");
    }

    #[test]
    fn hand_edited_files_in_other_encodings_still_load() {
        let d = temp_dir("encodings");
        let json = r#"{"layout": "stage"}"#;
        let mut bom = vec![0xEF, 0xBB, 0xBF];
        bom.extend_from_slice(json.as_bytes());
        std::fs::write(d.join("settings.json"), &bom).unwrap();
        assert_eq!(Shared::load_settings(&d).layout, "stage", "UTF-8 with BOM");

        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(json.encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(d.join("settings.json"), &utf16).unwrap();
        assert_eq!(Shared::load_settings(&d).layout, "stage", "UTF-16 (Notepad Unicode)");

        std::fs::write(d.join("settings.json"), [0xC3, 0x28, 0x7B]).unwrap();
        let _ = Shared::load_settings(&d);
        assert!(d.join("settings.bad.json").exists(), "unreadable bytes are backed up, not overwritten");
    }

    #[test]
    fn missing_files_are_first_run_not_errors() {
        let d = temp_dir("missing");
        assert_eq!(Shared::load_settings(&d).layout, Settings::default().layout);
        assert!(Shared::load_offsets(&d).is_empty());
        assert!(!d.join("settings.bad.json").exists());
    }

    #[test]
    fn old_backdrop_becomes_solid_frame() {
        let mut v = serde_json::json!({ "backdrop": true, "fontScale": 1.2 });
        migrate_look(&mut v);
        assert_eq!(v["frame"], "solid");
        assert!(v.get("backdrop").is_none());
        let mut off = serde_json::json!({ "backdrop": false });
        migrate_look(&mut off);
        assert_eq!(off["frame"], "none");
    }

    #[test]
    fn unknown_and_missing_settings_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"fontScale": 1.5, "someOldKey": 3}"#).unwrap();
        assert_eq!(s.font_scale, 1.5);
        assert_eq!(s.layout, Settings::default().layout);
        assert_eq!(s.power_mode, "auto");
    }
}
