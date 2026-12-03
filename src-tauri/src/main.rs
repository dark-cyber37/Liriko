#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod enrich;
mod hover;
mod lyrics;
mod musixmatch;
mod screen;
mod smtc;
mod state;
mod tray;
mod util;

use state::{Candidates, LyricsPayload, MxmSession, Settings, Shared, WinRect};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Port used only to make sure a single Liriko runs at a time.
const INSTANCE_PORT: u16 = 47613;
const NORMAL_SIZE: (f64, f64) = (900.0, 190.0);
const MINI_SIZE: (f64, f64) = (460.0, 150.0);

const TRAY_ON: &[u8] = include_bytes!("../icons/tray-on.png");
const TRAY_OFF: &[u8] = include_bytes!("../icons/tray-off.png");
const TRAY_HIDDEN: &[u8] = include_bytes!("../icons/tray-hidden.png");

const HOTKEYS: [(Code, &str); 10] = [
    (Code::KeyT, "tap"),
    (Code::KeyK, "stage"),
    (Code::KeyA, "align"),
    (Code::KeyL, "toggle"),
    (Code::KeyU, "unlock"),
    (Code::KeyM, "mini"),
    (Code::KeyN, "next"),
    (Code::ArrowLeft, "earlier"),
    (Code::ArrowRight, "later"),
    (Code::Digit0, "reset_offset"),
];

fn rect_of(win: &WebviewWindow) -> Option<WinRect> {
    let p = win.outer_position().ok()?;
    let s = win.outer_size().ok()?;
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

/// Tray icon + tooltip follow the state: lyrics showing, none found, or hidden.
pub fn refresh_tray(app: &AppHandle, sh: &Shared) {
    let Some(tray) = app.tray_by_id("liriko") else { return };
    let paused = sh.settings.lock().unwrap().paused;
    let (status, label) = {
        let l = sh.lyrics.lock().unwrap();
        (l.status.clone(), l.label.clone())
    };
    let title = sh.current_track().map(|t| t.title).unwrap_or_default();
    let (icon, tip): (&[u8], String) = if paused {
        (TRAY_HIDDEN, "Liriko: lyrics hidden (Ctrl+Alt+L to show)".into())
    } else {
        match status.as_str() {
            "ok" => (TRAY_ON, format!("Liriko: {}", if label.is_empty() { title } else { label })),
            "loading" => (TRAY_ON, format!("Liriko: looking for lyrics for {title}")),
            "none" => (TRAY_OFF, format!("Liriko: no lyrics found for {title}")),
            _ => (TRAY_OFF, "Liriko: waiting for music".into()),
        }
    };
    if let Ok(img) = tauri::image::Image::from_bytes(icon) {
        let _ = tray.set_icon(Some(img));
    }
    let tip: String = tip.chars().take(120).collect();
    let _ = tray.set_tooltip(Some(tip));
}

pub fn toggle_layout(s: &mut Settings) {
    s.layout = if s.layout == "stage" { "classic".into() } else { "stage".into() };
}

/// Grow the window for the karaoke stage / shrink back for classic, keeping the
/// edge it is anchored to (bottom by default) in place.
fn fit_height_for_layout(win: &WebviewWindow, s: &Settings) {
    let (Ok(pos), Ok(size), Ok(scale)) = (win.outer_position(), win.outer_size(), win.scale_factor()) else { return };
    let h = size.height as f64 / scale;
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
        "top" => pos.y,
        "middle" => pos.y + (size.height as i32 - new_h) / 2,
        _ => pos.y + size.height as i32 - new_h,
    };
    let _ = win.set_size(PhysicalSize::new(size.width, new_h as u32));
    let _ = win.set_position(PhysicalPosition::new(pos.x, y));
}

/// Change settings, apply side effects, persist, tell the UI and the tray.
pub fn update_settings(app: &AppHandle, sh: &Arc<Shared>, f: impl FnOnce(&mut Settings)) {
    let (old, new) = {
        let mut g = sh.settings.lock().unwrap();
        let old = g.clone();
        f(&mut g);
        (old, g.clone())
    };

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
    tray::sync(sh, &current);
    refresh_tray(app, sh);
    let _ = app.emit("settings", &current);

    if old.romanize != new.romanize
        || old.translate != new.translate
        || old.latin_first != new.latin_first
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

pub fn open_settings_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App("settings.html".into()))
        .title("Liriko Settings")
        .inner_size(880.0, 700.0)
        .min_inner_size(560.0, 520.0)
        .resizable(true)
        .center()
        .build()?;
    Ok(())
}

fn hotkey(app: &AppHandle, sh: &Arc<Shared>, action: &str) {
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

#[tauri::command]
fn set_settings(app: AppHandle, sh: State<'_, Arc<Shared>>, patch: serde_json::Value) -> Result<(), String> {
    let cur = sh.settings.lock().unwrap().clone();
    let mut v = serde_json::to_value(&cur).map_err(|e| e.to_string())?;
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
    update_settings(&app, sh.inner(), move |s| *s = next);
    Ok(())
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

#[tauri::command]
fn lock_window(app: AppHandle, sh: State<'_, Arc<Shared>>) {
    update_settings(&app, sh.inner(), |s| s.move_mode = false);
}

fn main() {
    // Single instance: if the port is taken, ping the running copy and quit.
    let instance = match TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) {
        Ok(l) => l,
        Err(_) => {
            let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], INSTANCE_PORT).into(), Duration::from_millis(500));
            return;
        }
    };

    tauri::Builder::default()
        .setup(move |app| {
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(data_dir.join("cache"))?;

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
            }

            tray::build(&handle, sh.clone())?;
            refresh_tray(&handle, &sh);

            // Global hotkeys: Ctrl+Alt + T/K/A/L/U/M/N/←/→/0
            let mods = Modifiers::CONTROL | Modifiers::ALT;
            handle.plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(move |app, shortcut, event| {
                        if event.state() != ShortcutState::Pressed {
                            return;
                        }
                        let sh = app.state::<Arc<Shared>>().inner().clone();
                        for (code, action) in HOTKEYS {
                            if shortcut.matches(mods, code) {
                                hotkey(app, &sh, action);
                            }
                        }
                    })
                    .build(),
            )?;
            for (code, _) in HOTKEYS {
                let _ = handle.global_shortcut().register(Shortcut::new(Some(mods), code));
            }

            // Another copy was started: just say hi from this one.
            {
                let a = handle.clone();
                std::thread::spawn(move || {
                    for conn in instance.incoming() {
                        if conn.is_ok() {
                            let _ = a.emit("toast", "Liriko is already running (tray icon)");
                        }
                    }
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
            tap_sync,
            lock_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running Liriko");
}
