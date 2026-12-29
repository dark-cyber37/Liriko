#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod azure;
#[cfg(windows)]
mod contrast;
mod discord;
mod enrich;
mod hotkeys;
mod hover;
mod jadict;
mod lang;
#[cfg(target_os = "linux")]
mod linux;
mod log;
mod lyrics;
mod musixmatch;
mod playback;
mod power;
mod screen;
// "now playing" source: Windows media controls, MPRIS on Linux, or Spotify/Music on macOS
#[cfg(windows)]
mod smtc;
#[cfg(target_os = "macos")]
#[path = "nowplaying_mac.rs"]
mod smtc;
#[cfg(target_os = "linux")]
#[path = "nowplaying_linux.rs"]
mod smtc;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod smtc {
    // No now-playing source on this platform yet.
    pub fn run(_app: tauri::AppHandle, _sh: std::sync::Arc<crate::state::Shared>) {}
}
mod state;
mod translit;
mod tray;
mod update;
mod util;

use state::{Candidates, LyricsPayload, MxmSession, Settings, Shared, WinRect};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};
use tauri_plugin_global_shortcut::ShortcutState;

const NORMAL_SIZE: (f64, f64) = (900.0, 190.0);
const MINI_SIZE: (f64, f64) = (460.0, 150.0);

const TRAY_ON: &[u8] = include_bytes!("../icons/tray-on.png");
const TRAY_OFF: &[u8] = include_bytes!("../icons/tray-off.png");
const TRAY_HIDDEN: &[u8] = include_bytes!("../icons/tray-hidden.png");

/// Position and size of the overlay: always read through this, so it matches what
/// `set_position` / `set_size` take.
pub fn rect_of(win: &WebviewWindow) -> Option<WinRect> {
    // some window managers report a title bar for the overlay although it has none
    #[cfg(target_os = "linux")]
    let (p, s) = (win.inner_position().ok()?, win.inner_size().ok()?);
    #[cfg(not(target_os = "linux"))]
    let (p, s) = (win.outer_position().ok()?, win.outer_size().ok()?);
    Some(WinRect { x: p.x, y: p.y, w: s.width, h: s.height })
}

fn apply_rect(win: &WebviewWindow, r: WinRect) {
    let _ = win.set_position(PhysicalPosition::new(r.x, r.y));
    let _ = win.set_size(PhysicalSize::new(r.w.max(200), r.h.max(80)));
}

/// Save the window's position/size into the slot of the current mode (normal or mini).
pub fn remember_window(app: &AppHandle, sh: &Shared) {
    if let Some(r) = app.get_webview_window("main").as_ref().and_then(rect_of) {
        let mut s = sh.settings.lock().unwrap();
        if s.mini_mode {
            s.mini_window = Some(r);
        } else {
            s.window = Some(r);
        }
    }
}

#[cfg(windows)]
fn set_autostart(on: bool) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string();
    let args: Vec<String> = if on {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        vec!["add".into(), key, "/v".into(), "Liriko".into(), "/t".into(), "REG_SZ".into(), "/d".into(), format!("\"{exe}\""), "/f".into()]
    } else {
        vec!["delete".into(), key, "/v".into(), "Liriko".into(), "/f".into()]
    };
    let _ = std::process::Command::new("reg").args(&args).creation_flags(CREATE_NO_WINDOW).status();
}

/// macOS: a LaunchAgent starts Liriko at login.
#[cfg(target_os = "macos")]
fn set_autostart(on: bool) {
    let Some(home) = std::env::var_os("HOME") else { return };
    let dir = std::path::PathBuf::from(home).join("Library/LaunchAgents");
    let plist = dir.join("app.liriko.plist");
    if !on {
        let _ = std::fs::remove_file(plist);
        return;
    }
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>app.liriko</string>
  <key>ProgramArguments</key><array><string>{exe}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
    );
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(plist, body);
}

#[cfg(target_os = "linux")]
use linux::set_autostart;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn set_autostart(_on: bool) {}

/// Tray icon + tooltip follow the state: lyrics showing, none found, or hidden.
pub fn refresh_tray(app: &AppHandle, sh: &Shared) {
    let Some(tray) = app.tray_by_id("liriko") else { return };
    let paused = sh.settings.lock().unwrap().paused;
    let (status, label) = {
        let l = sh.lyrics.lock().unwrap();
        (l.status.clone(), l.label.clone())
    };
    let title = sh.current_track().map(|t| t.title).unwrap_or_default();
    let (icon, tip) = tray_look(paused, &status, &label, &title);
    if let Ok(img) = tauri::image::Image::from_bytes(icon) {
        let _ = tray.set_icon(Some(img));
    }
    let _ = tray.set_tooltip(Some(tip));
}

/// The tray's icon and tooltip for a lyrics status.
fn tray_look(paused: bool, status: &str, label: &str, title: &str) -> (&'static [u8], String) {
    let (icon, tip): (&[u8], String) = if paused {
        (TRAY_HIDDEN, "Liriko: lyrics hidden".into())
    } else {
        match status {
            "ok" => (TRAY_ON, format!("Liriko: {}", if label.is_empty() { title } else { label })),
            "loading" => (TRAY_ON, format!("Liriko: looking for lyrics for {title}")),
            "none" => (TRAY_OFF, format!("Liriko: no lyrics found for {title}")),
            "trying" => (TRAY_OFF, "Liriko: Can't reach the lyrics services. Trying again by itself.".into()),
            _ => (TRAY_OFF, "Liriko: waiting for music".into()),
        }
    };
    // second line teaches the clicks (Windows tooltips are cut at ~127 characters)
    let hint = if paused { "Click to show lyrics · Double-click: Settings" } else { "Click to hide lyrics · Double-click: Settings" };
    let first: String = tip.chars().take(120 - hint.len().min(60)).collect();
    (icon, format!("{first}\n{hint}"))
}

pub fn toggle_layout(s: &mut Settings) {
    s.layout = if s.layout == "stage" { "classic".into() } else { "stage".into() };
}

/// Grow the window for the karaoke stage / shrink back for classic, keeping the
/// edge it is anchored to (bottom by default) in place.
fn fit_height_for_layout(win: &WebviewWindow, s: &Settings) {
    let (Some(r), Ok(scale)) = (rect_of(win), win.scale_factor()) else { return };
    let h = r.h as f64 / scale;
    let target = if s.layout == "stage" {
        h.max(40.0 + 62.0 * s.stage_lines as f64 * s.font_scale.max(0.8))
    } else if h > 260.0 {
        190.0
    } else {
        h
    };
    if (target - h).abs() < 1.0 {
        return;
    }
    let new_h = (target * scale).round() as i32;
    let y = match s.valign.as_str() {
        "top" => r.y,
        "middle" => r.y + (r.h as i32 - new_h) / 2,
        _ => r.y + r.h as i32 - new_h,
    };
    let _ = win.set_size(PhysicalSize::new(r.w, new_h as u32));
    let _ = win.set_position(PhysicalPosition::new(r.x, y));
}

/// Change settings, apply side effects, persist, tell the UI and the tray.
pub fn update_settings(app: &AppHandle, sh: &Arc<Shared>, f: impl FnOnce(&mut Settings)) {
    let (old, new) = {
        let mut g = sh.settings.lock().unwrap();
        let old = g.clone();
        f(&mut g);
        (old, g.clone())
    };

    if old.skipped_update != new.skipped_update || old.update_snooze_until != new.update_snooze_until {
        tray::rebuild(app, sh);
    }
    if old.power_mode != new.power_mode {
        power::refresh(app, sh);
    }
    if old.ui_theme != new.ui_theme {
        if let Some(w) = app.get_webview_window("settings") {
            let _ = w.set_theme(ui_theme(&new.ui_theme));
        }
    }

    if let Some(win) = app.get_webview_window("main") {
        if old.mini_mode != new.mini_mode {
            // remember the size of the mode we are leaving, then restore the other one
            if let Some(r) = rect_of(&win) {
                let mut g = sh.settings.lock().unwrap();
                if old.mini_mode {
                    g.mini_window = Some(r);
                } else {
                    g.window = Some(r);
                }
            }
            let target = {
                let g = sh.settings.lock().unwrap();
                if new.mini_mode { g.mini_window } else { g.window }
            };
            match target {
                Some(r) => apply_rect(&win, r),
                None => {
                    let (w, h) = if new.mini_mode { MINI_SIZE } else { NORMAL_SIZE };
                    let _ = win.set_size(LogicalSize::new(w, h));
                }
            }
        }
        if !new.mini_mode && (old.layout != new.layout || (new.layout == "stage" && old.stage_lines != new.stage_lines)) {
            fit_height_for_layout(&win, &new);
            remember_window(app, sh);
        }
        if old.always_on_top != new.always_on_top {
            let _ = win.set_always_on_top(new.always_on_top);
        }
        if new.move_mode && !old.move_mode {
            let _ = win.set_focus();
        }
    }
    if old.move_mode && !new.move_mode {
        remember_window(app, sh);
    }
    if old.autostart != new.autostart {
        set_autostart(new.autostart);
    }

    sh.save_settings();
    let current = sh.settings.lock().unwrap().clone();
    if old.presets != new.presets || old.hotkeys != new.hotkeys {
        tray::rebuild(app, sh);
    }
    tray::sync(sh, &current);
    refresh_tray(app, sh);
    if old.hotkeys != new.hotkeys {
        let problems = hotkeys::register(app, sh);
        let _ = app.emit("hotkey_problems", problems);
    }
    let _ = app.emit("settings", &current);

    if old.romanize != new.romanize
        || old.translate != new.translate
        || old.latin_first != new.latin_first
        || old.google != new.google
        || old.azure != new.azure
        || old.excluded_langs != new.excluded_langs
    {
        lyrics::refresh_current(app, sh);
    }
}

fn place_on(win: &WebviewWindow, mon: &tauri::Monitor, preset: &str) {
    let p = mon.position();
    let s = mon.size();
    let center = (p.x + s.width as i32 / 2, p.y + s.height as i32 / 2);
    screen::place(win, center, preset);
}

pub fn move_to_monitor(app: &AppHandle, sh: &Arc<Shared>, index: usize) {
    let Some(win) = app.get_webview_window("main") else { return };
    let Ok(list) = win.available_monitors() else { return };
    if let Some(m) = list.get(index) {
        place_on(&win, m, "bottom-center");
        remember_window(app, sh);
        sh.save_settings();
    }
}

fn move_to_preset_impl(app: &AppHandle, sh: &Arc<Shared>, preset: &str) {
    let Some(win) = app.get_webview_window("main") else { return };
    if let Ok(Some(m)) = win.current_monitor() {
        place_on(&win, &m, preset);
        remember_window(app, sh);
        sh.save_settings();
    }
}

/// Open Settings on one page ("window", "lyrics", ...).
pub fn open_settings_at(app: &AppHandle, tab: &str) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.emit("goto", tab);
        return open_settings_window(app);
    }
    *PENDING_TAB.lock().unwrap() = Some(tab.to_string());
    open_settings_window(app)
}

/// Tab to show when the settings page asks on start (see `start_tab`).
static PENDING_TAB: Mutex<Option<String>> = Mutex::new(None);

#[tauri::command]
fn start_tab() -> Option<String> {
    PENDING_TAB.lock().unwrap().take()
}

pub fn open_settings_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    let theme = ui_theme(&app.state::<Arc<Shared>>().settings.lock().unwrap().ui_theme);
    tauri::WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App("settings.html".into()))
        .title("Liriko Settings")
        .inner_size(1080.0, 740.0)
        .min_inner_size(720.0, 560.0)
        .resizable(true)
        .theme(theme)
        .center()
        .build()?;
    Ok(())
}

/// Title bar theme for the settings window: None follows Windows.
fn ui_theme(v: &str) -> Option<tauri::Theme> {
    match v {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

pub fn hotkey(app: &AppHandle, sh: &Arc<Shared>, action: &str) {
    match action {
        "toggle" => update_settings(app, sh, |s| s.paused = !s.paused),
        "unlock" => update_settings(app, sh, |s| s.move_mode = !s.move_mode),
        "mini" => update_settings(app, sh, |s| s.mini_mode = !s.mini_mode),
        "stage" => update_settings(app, sh, toggle_layout),
        "align" => update_settings(app, sh, |s| {
            s.align = match s.align.as_str() {
                "left" => "center",
                "center" => "right",
                _ => "left",
            }
            .into()
        }),
        "next" => lyrics::next_candidate(app, sh),
        "tap" => lyrics::tap_sync(app, sh),
        "earlier" => lyrics::nudge_offset(app, sh, -0.25),
        "later" => lyrics::nudge_offset(app, sh, 0.25),
        "reset_offset" => lyrics::nudge_offset(app, sh, 0.0),
        _ => {}
    }
}

// ---------- commands ----------

#[tauri::command]
fn get_snapshot(sh: State<'_, Arc<Shared>>) -> serde_json::Value {
    serde_json::json!({
        "track": *sh.track.lock().unwrap(),
        "lyrics": *sh.lyrics.lock().unwrap(),
        "settings": *sh.settings.lock().unwrap(),
        "art": *sh.art.lock().unwrap(),
    })
}

/// Merge a partial settings object (camelCase keys) into the settings, validate, apply.
pub fn patch_settings(app: &AppHandle, sh: &Arc<Shared>, patch: &serde_json::Value) -> Result<(), String> {
    let cur = sh.settings.lock().unwrap().clone();
    let mut v = serde_json::to_value(&cur).map_err(|e| e.to_string())?;
    let mut patch = patch.clone();
    state::migrate_look(&mut patch);
    if let (Some(obj), Some(p)) = (v.as_object_mut(), patch.as_object()) {
        for (k, val) in p {
            if k != "moveMode" {
                obj.insert(k.clone(), val.clone());
            }
        }
    }
    let mut next: Settings = serde_json::from_value(v).map_err(|e| e.to_string())?;
    next.move_mode = cur.move_mode;
    if !(0.5..=3.0).contains(&next.font_scale) {
        next.font_scale = cur.font_scale;
    }
    next.outline = next.outline.clamp(0.0, 3.0);
    next.stage_lines = next.stage_lines.clamp(3, 9);
    next.frame_opacity = next.frame_opacity.clamp(0.0, 1.0);
    next.frame_radius = next.frame_radius.clamp(0.0, 48.0);
    next.frame_padding = next.frame_padding.clamp(0.0, 48.0);
    next.border_width = next.border_width.clamp(0.0, 8.0);
    if !matches!(next.frame.as_str(), "none" | "solid" | "gradient" | "glass" | "art") {
        next.frame = "none".into();
    }
    if !matches!(next.discord.as_str(), "off" | "song" | "lyrics") {
        next.discord = "off".into();
    }
    if !matches!(next.power_mode.as_str(), "auto" | "always" | "off") {
        next.power_mode = "auto".into();
    }
    if !matches!(next.ui_theme.as_str(), "system" | "light" | "dark") {
        next.ui_theme = "system".into();
    }
    if !matches!(next.frame_fit.as_str(), "lyrics" | "window") {
        next.frame_fit = "lyrics".into();
    }
    if !matches!(next.border_style.as_str(), "solid" | "dashed" | "dotted" | "double") {
        next.border_style = "solid".into();
    }
    next.idle_hide_secs = next.idle_hide_secs.min(3600);
    if !matches!(next.layout.as_str(), "classic" | "stage") {
        next.layout = cur.layout.clone();
    }
    if !matches!(next.align.as_str(), "left" | "center" | "right") {
        next.align = cur.align.clone();
    }
    if !matches!(next.valign.as_str(), "top" | "middle" | "bottom") {
        next.valign = cur.valign.clone();
    }
    update_settings(app, sh, move |s| *s = next);
    Ok(())
}

#[tauri::command]
fn set_settings(app: AppHandle, sh: State<'_, Arc<Shared>>, patch: serde_json::Value) -> Result<(), String> {
    patch_settings(&app, sh.inner(), &patch)
}

/// Apply a saved look by its position in the preset list.
pub fn apply_preset(app: &AppHandle, sh: &Arc<Shared>, index: usize) {
    let preset = sh.settings.lock().unwrap().presets.get(index).cloned();
    if let Some(p) = preset {
        if patch_settings(app, sh, &p.look).is_ok() {
            let _ = app.emit("toast", format!("Look: {}", p.name));
        }
    }
}

#[tauri::command]
fn apply_preset_cmd(app: AppHandle, sh: State<'_, Arc<Shared>>, index: usize) {
    apply_preset(&app, sh.inner(), index);
}

#[tauri::command]
async fn search_lyrics(
    sh: State<'_, Arc<Shared>>,
    artist: String,
    title: String,
) -> Result<Vec<lyrics::SearchHit>, String> {
    lyrics::search(sh.inner(), artist, title).await
}

#[tauri::command]
fn use_search_result(app: AppHandle, sh: State<'_, Arc<Shared>>, index: usize) -> Result<(), String> {
    lyrics::use_search_result(&app, sh.inner(), index)
}

#[tauri::command]
fn hotkey_problems(app: AppHandle, sh: State<'_, Arc<Shared>>) -> Vec<String> {
    hotkeys::register(&app, sh.inner())
}

#[tauri::command]
async fn open_settings(app: AppHandle) -> Result<(), String> {
    open_settings_window(&app).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_monitors(app: AppHandle) -> Vec<String> {
    app.get_webview_window("main")
        .and_then(|w| w.available_monitors().ok())
        .map(|list| {
            list.iter()
                .enumerate()
                .map(|(i, m)| format!("Monitor {} ({}×{})", i + 1, m.size().width, m.size().height))
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
fn move_monitor(app: AppHandle, sh: State<'_, Arc<Shared>>, index: usize) {
    move_to_monitor(&app, sh.inner(), index);
}

#[tauri::command]
fn move_preset(app: AppHandle, sh: State<'_, Arc<Shared>>, preset: String) {
    move_to_preset_impl(&app, sh.inner(), &preset);
}

#[tauri::command]
fn nudge_offset(app: AppHandle, sh: State<'_, Arc<Shared>>, delta: f64) {
    lyrics::nudge_offset(&app, sh.inner(), delta);
}

#[tauri::command]
fn start_drag(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
fn set_hit_rect(sh: State<'_, Arc<Shared>>, x: f64, y: f64, w: f64, h: f64) {
    *sh.hit_rect.lock().unwrap() = if w > 0.0 && h > 0.0 { Some((x, y, w, h)) } else { None };
}

#[tauri::command]
fn next_candidate(app: AppHandle, sh: State<'_, Arc<Shared>>) {
    lyrics::next_candidate(&app, sh.inner());
}

#[tauri::command]
fn set_move_mode(app: AppHandle, sh: State<'_, Arc<Shared>>, on: bool) {
    update_settings(&app, sh.inner(), |s| s.move_mode = on);
}

#[tauri::command]
fn tap_sync(app: AppHandle, sh: State<'_, Arc<Shared>>) {
    lyrics::tap_sync(&app, sh.inner());
}

/// Factory defaults, so the settings window can offer "reset" per setting.
#[tauri::command]
fn update_state() -> update::UpdateState {
    update::state()
}

#[tauri::command]
async fn update_check(app: AppHandle, sh: State<'_, Arc<Shared>>) -> Result<update::UpdateState, ()> {
    Ok(update::check(&app, sh.inner()).await)
}

#[tauri::command]
async fn update_install(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

#[tauri::command]
fn open_release(url: String) -> Result<(), String> {
    update::open_page(&url)
}

/// JavaScript errors from the windows go into the same local log.
#[tauri::command]
fn log_error(window: tauri::WebviewWindow, message: String) {
    let msg: String = message.chars().take(2000).collect();
    log::write("JS", &format!("[{}] {msg}", window.label()));
}

#[tauri::command]
fn crash_report() -> String {
    log::report()
}

/// When Liriko may ask Google again (ms since 1970), or null when it isn't pausing.
#[tauri::command]
fn google_pause() -> Option<i64> {
    enrich::pause_until()
}

/// Azure row in Settings. The key itself never goes back to a window.
#[tauri::command]
fn azure_state() -> serde_json::Value {
    let a = &azure::AZURE;
    serde_json::json!({ "saved": a.has_key(), "region": a.region(), "problem": a.problem().map(|p| p.text()) })
}

/// Check a key with one tiny translation, then keep it. A key Azure rejects is not saved.
#[tauri::command]
async fn azure_save(app: AppHandle, sh: State<'_, Arc<Shared>>, key: String, region: String) -> Result<String, String> {
    let key = azure::Key::new(&key, &region)?;
    let answer = azure::try_key(&key).await;
    if answer == Err(azure::Problem::Key) {
        return Err(azure::Problem::Key.text().into());
    }
    azure::save(Some(key))?;
    lyrics::refresh_current(&app, sh.inner());
    Ok(match answer {
        Ok(true) => "Saved. The key works.".into(),
        Ok(false) => "Saved, but not checked: no connection to Azure.".into(),
        Err(p) => format!("Saved. {}", p.text()),
    })
}

#[tauri::command]
fn azure_remove(app: AppHandle, sh: State<'_, Arc<Shared>>) -> Result<(), String> {
    azure::save(None)?;
    lyrics::refresh_current(&app, sh.inner());
    Ok(())
}

/// Japanese dictionary row in Settings.
#[tauri::command]
fn dict_status() -> serde_json::Value {
    serde_json::json!({ "source": jadict::source(), "sizeMb": jadict::DICT_MB })
}

#[tauri::command]
async fn dict_download(app: AppHandle, sh: State<'_, Arc<Shared>>) -> Result<(), String> {
    let http = sh.http.clone();
    let mut last = 0u64;
    jadict::download(&http, |done, total| {
        // about every 2% is enough for a progress bar
        if done - last > total / 50 || done >= total {
            last = done;
            let _ = app.emit("dict_progress", serde_json::json!({ "done": done, "total": total }));
        }
    })
    .await?;
    // songs already shown get the better romaji
    lyrics::refresh_current(&app, sh.inner());
    Ok(())
}

#[tauri::command]
fn dict_remove() -> Result<(), String> {
    jadict::remove()
}

#[tauri::command]
fn power_state(sh: State<'_, Arc<Shared>>) -> serde_json::Value {
    serde_json::json!({ "low": sh.low_power(), "battery": power::on_battery() })
}

#[tauri::command]
fn settings_defaults() -> serde_json::Value {
    serde_json::to_value(Settings::default()).unwrap_or_default()
}

/// Window chrome info for the settings page (kept for older pages; Mica removed).
#[tauri::command]
fn window_info() -> serde_json::Value {
    serde_json::json!({ "mica": false })
}

/// Version and release channel ("stable", "beta", "dev", or "local" for your own builds).
#[tauri::command]
fn app_info(app: AppHandle) -> serde_json::Value {
    serde_json::json!({
        "version": app.package_info().version.to_string(),
        "channel": option_env!("LIRIKO_CHANNEL").unwrap_or("local"),
        "build": option_env!("LIRIKO_BUILD").unwrap_or(""),
        "discord": !discord::CLIENT_ID.is_empty(),
        "waylandCommand": wayland_command(),
    })
}

/// On a Wayland desktop: the command to bind to keys in the system settings, because
/// Wayland doesn't pass global shortcuts to apps. None everywhere else.
fn wayland_command() -> Option<String> {
    #[cfg(target_os = "linux")]
    return linux::is_wayland().then(linux::command);
    #[cfg(not(target_os = "linux"))]
    None
}

/// Started with an option while Liriko runs ("liriko --toggle"): the running copy does it.
fn run_option(app: &AppHandle, args: &[String]) {
    let Some(sh) = app.try_state::<Arc<Shared>>().map(|s| s.inner().clone()) else { return };
    let action = args.iter().skip(1).find_map(|a| option_action(a));
    match action {
        Some("quit") => {
            remember_window(app, &sh);
            sh.save_settings();
            app.exit(0);
        }
        Some("settings") => show_settings(app),
        Some(a) => hotkey(app, &sh, a),
        // Opened again from the app menu. Linux desktops may have no tray: show Settings there.
        None if cfg!(target_os = "linux") => show_settings(app),
        None => {
            let _ = app.emit("toast", "Liriko is already running (tray icon)");
        }
    }
}

/// "--reset-offset" -> "reset_offset": the same actions as the global shortcuts, plus two.
fn option_action(arg: &str) -> Option<&'static str> {
    const ACTIONS: [&str; 12] = [
        "toggle", "unlock", "mini", "stage", "align", "next", "tap", "earlier", "later", "reset_offset", "settings", "quit",
    ];
    let name = arg.strip_prefix("--")?.replace('-', "_");
    ACTIONS.into_iter().find(|a| *a == name)
}

fn show_settings(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = open_settings_window(&app);
    });
}

/// "windows" | "macos" | "linux": the UI hides options that don't apply.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
fn lock_window(app: AppHandle, sh: State<'_, Arc<Shared>>) {
    update_settings(&app, sh.inner(), |s| s.move_mode = false);
}

fn main() {
    #[cfg(target_os = "linux")]
    linux::prepare_env();
    #[allow(unused_mut)]
    let mut context = tauri::generate_context!();
    // Shown in setup instead: if it appears before its title bar is off, GNOME adds the title
    // bar's height to the window.
    #[cfg(target_os = "linux")]
    for w in &mut context.config_mut().app.windows {
        w.visible = false;
    }
    tauri::Builder::default()
        // First plugin, so a second copy quits before anything else starts.
        // The running copy reacts instead (no fixed port another app could hold).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| run_option(app, &args)))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            // "liriko --quit" while nothing runs: nothing to do (a running copy has handled it by now)
            if std::env::args().skip(1).any(|a| option_action(&a) == Some("quit")) {
                std::process::exit(0);
            }
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(data_dir.join("cache"))?;
            log::init(&data_dir, &app.package_info().version.to_string());
            #[cfg(target_os = "linux")]
            log::write("LINUX", &linux::describe());
            jadict::init(&data_dir);
            azure::init(&data_dir);

            let settings = Shared::load_settings(&data_dir);
            let offsets = Shared::load_offsets(&data_dir);
            let http = reqwest::Client::builder()
                .timeout(Duration::from_secs(12))
                .build()
                .map_err(|e| e.to_string())?;

            let sh = Arc::new(Shared {
                settings: Mutex::new(settings.clone()),
                track: Mutex::new(None),
                lyrics: Mutex::new(LyricsPayload { status: "idle".into(), ..Default::default() }),
                candidates: Mutex::new(Candidates::default()),
                art: Mutex::new(None),
                offsets: Mutex::new(offsets),
                mxm: Mutex::new(MxmSession::default()),
                hit_rect: Mutex::new(None),
                tray: Mutex::new(None),
                last_move: Mutex::new(None),
                search: Mutex::new(state::SearchResults::default()),
                hotkey_ids: Mutex::new(Default::default()),
                low_power: Default::default(),
                http,
                data_dir,
            });
            app.manage(sh.clone());

            if let Some(win) = app.get_webview_window("main") {
                let slot = if settings.mini_mode { settings.mini_window } else { settings.window };
                match slot {
                    Some(r) => apply_rect(&win, r),
                    None if settings.mini_mode => {
                        let _ = win.set_size(LogicalSize::new(MINI_SIZE.0, MINI_SIZE.1));
                    }
                    None => {}
                }
                let _ = win.set_always_on_top(settings.always_on_top);
                #[cfg(target_os = "linux")]
                let _ = win.show();
            }

            let tray = tray::build(&handle, sh.clone());
            #[cfg(target_os = "linux")]
            if let Err(e) = &tray {
                // not every Linux desktop has a tray; Settings opens by starting Liriko again
                log::write("TRAY", &format!("no tray icon: {e}"));
            }
            #[cfg(not(target_os = "linux"))]
            tray?;
            refresh_tray(&handle, &sh);

            // Global hotkeys (editable in Settings → Shortcuts)
            handle.plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, shortcut, event| {
                        if event.state() != ShortcutState::Pressed {
                            return;
                        }
                        let sh = app.state::<Arc<Shared>>().inner().clone();
                        let action = sh.hotkey_ids.lock().unwrap().get(&shortcut.id()).cloned();
                        if let Some(action) = action {
                            hotkey(app, &sh, &action);
                        }
                    })
                    .build(),
            )?;
            hotkeys::register(&handle, &sh);

            // First run: open settings with the guide.
            if !settings.onboarded {
                let a = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = open_settings_window(&a);
                });
            }

            {
                let (a, s) = (handle.clone(), sh.clone());
                std::thread::spawn(move || smtc::run(a, s));
            }
            {
                let (a, s) = (handle.clone(), sh.clone());
                std::thread::spawn(move || hover::run(a, s));
            }
            {
                let (a, s) = (handle.clone(), sh.clone());
                std::thread::spawn(move || power::run(a, s));
            }
            {
                let (a, s) = (handle.clone(), sh.clone());
                std::thread::spawn(move || update::run(a, s));
            }
            {
                let s = sh.clone();
                std::thread::spawn(move || discord::run(s));
            }
            #[cfg(windows)]
            {
                let (a, s) = (handle.clone(), sh.clone());
                std::thread::spawn(move || contrast::run(a, s));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::Moved(_) = event {
                    if let Some(sh) = window.app_handle().try_state::<Arc<Shared>>() {
                        *sh.last_move.lock().unwrap() = Some(Instant::now());
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_settings,
            open_settings,
            list_monitors,
            move_monitor,
            move_preset,
            nudge_offset,
            start_drag,
            set_hit_rect,
            next_candidate,
            set_move_mode,
            apply_preset_cmd,
            search_lyrics,
            use_search_result,
            hotkey_problems,
            platform,
            app_info,
            settings_defaults,
            window_info,
            power_state,
            dict_status,
            google_pause,
            azure_state,
            azure_save,
            azure_remove,
            log_error,
            update_state,
            update_check,
            open_release,
            update_install,
            start_tab,
            crash_report,
            dict_download,
            dict_remove,
            tap_sync,
            lock_window
        ])
        .run(context)
        .expect("error while running Liriko");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_cover_every_shortcut() {
        for action in state::default_hotkeys().keys() {
            assert_eq!(option_action(&format!("--{}", action.replace('_', "-"))), Some(action.as_str()));
        }
        assert_eq!(option_action("--settings"), Some("settings"));
        assert_eq!(option_action("--autostart"), None);
        assert_eq!(option_action("toggle"), None);
    }

    #[test]
    fn the_tray_tells_a_failed_lookup_from_no_lyrics() {
        let first_line = |status| tray_look(false, status, "", "Song").1.lines().next().unwrap().to_string();
        assert_eq!(first_line("trying"), "Liriko: Can't reach the lyrics services. Trying again by itself.");
        assert_eq!(first_line("none"), "Liriko: no lyrics found for Song");
        assert_eq!(first_line("ok"), "Liriko: Song");
        assert!(tray_look(false, "trying", "", "Song").1.chars().count() < 128, "Windows cuts longer tooltips");
    }
}
