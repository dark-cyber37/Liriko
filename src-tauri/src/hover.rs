//! Click-through overlay, hide-on-hover, Ctrl+hover controls, snap after drag.

use crate::state::Shared;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

fn cursor() -> Option<(f64, f64)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x as f64, p.y as f64))
}

fn ctrl_down() -> bool {
    unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 }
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
    let mut interactive = false;
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let Some(win) = app.get_webview_window("main") else { continue };
        let (move_mode, hover_hide) = {
            let s = sh.settings.lock().unwrap();
            (s.move_mode, s.hover_hide)
        };

        let over = cursor_over_lyrics(&win, &sh);
        let ctrl = ctrl_down();

        // Ctrl + mouse over the lyrics: the overlay becomes clickable and shows its toolbar.
        // It stays clickable while the mouse stays over it (Ctrl can be released).
        let now_interactive = !move_mode && if interactive { over } else { ctrl && over };
        if now_interactive != interactive {
            interactive = now_interactive;
            let _ = app.emit("interactive", interactive);
        }

        let want_ignore = !(move_mode || interactive);
        if ignoring != Some(want_ignore) && win.set_ignore_cursor_events(want_ignore).is_ok() {
            ignoring = Some(want_ignore);
        }

        let now_hovered = !move_mode && !interactive && hover_hide && over && !ctrl;
        if now_hovered != hovered {
            hovered = now_hovered;
            let _ = app.emit("hover", hovered);
        }

        // Snap to edges shortly after the user stops dragging.
        if move_mode {
            let settled = sh
                .last_move
                .lock()
                .unwrap()
                .map_or(false, |t| t.elapsed() > Duration::from_millis(350));
            if settled {
                *sh.last_move.lock().unwrap() = None;
                if crate::screen::snap(&win) {
                    let _ = app.emit("toast", "Snapped");
                }
            }
        }
    }
}
