//! Click-through overlay + "hide while the mouse is over the lyrics".

use crate::state::Shared;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

fn cursor() -> Option<(f64, f64)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x as f64, p.y as f64))
}

fn cursor_over_lyrics(win: &tauri::WebviewWindow, sh: &Shared) -> bool {
    let Some((cx, cy)) = cursor() else { return false };
    let (Ok(pos), Ok(size), Ok(scale)) = (win.inner_position(), win.inner_size(), win.scale_factor()) else {
        return false;
    };
    let (x, y, w, h) = match *sh.hit_rect.lock().unwrap() {
        Some((x, y, w, h)) => (
            pos.x as f64 + x * scale,
            pos.y as f64 + y * scale,
            w * scale,
            h * scale,
        ),
        None => (pos.x as f64, pos.y as f64, size.width as f64, size.height as f64),
    };
    let pad = 6.0 * scale;
    w > 0.0 && cx >= x - pad && cx <= x + w + pad && cy >= y - pad && cy <= y + h + pad
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    let mut ignoring: Option<bool> = None;
    let mut hovered = false;
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let Some(win) = app.get_webview_window("main") else { continue };
        let (move_mode, hover_hide) = {
            let s = sh.settings.lock().unwrap();
            (s.move_mode, s.hover_hide)
        };

        let want_ignore = !move_mode;
        if ignoring != Some(want_ignore) {
            if win.set_ignore_cursor_events(want_ignore).is_ok() {
                ignoring = Some(want_ignore);
            }
        }

        let now = !move_mode && hover_hide && cursor_over_lyrics(&win, &sh);
        if now != hovered {
            hovered = now;
            let _ = app.emit("hover", hovered);
        }
    }
}
