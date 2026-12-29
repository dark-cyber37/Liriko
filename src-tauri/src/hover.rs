//! Click-through overlay, hide-on-hover, Ctrl+hover controls, snap after drag.

use crate::state::Shared;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
#[cfg(windows)]
fn cursor(_win: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    Some((p.x as f64, p.y as f64))
}

#[cfg(target_os = "linux")]
fn cursor(_win: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    crate::linux::pointer().map(|(x, y, _)| (x, y))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn cursor(win: &tauri::WebviewWindow) -> Option<(f64, f64)> {
    let p = win.cursor_position().ok()?;
    Some((p.x, p.y))
}

#[cfg(windows)]
fn ctrl_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 }
}

#[cfg(target_os = "macos")]
fn ctrl_down() -> bool {
    // Modifier state of the current session; needs no special permission.
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }
    const COMBINED_SESSION_STATE: i32 = 0;
    const FLAG_MASK_CONTROL: u64 = 0x0004_0000;
    unsafe { CGEventSourceFlagsState(COMBINED_SESSION_STATE) & FLAG_MASK_CONTROL != 0 }
}

#[cfg(target_os = "linux")]
fn ctrl_down() -> bool {
    crate::linux::pointer().is_some_and(|(_, _, ctrl)| ctrl)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn ctrl_down() -> bool {
    false
}

fn cursor_over_lyrics(win: &tauri::WebviewWindow, sh: &Shared) -> bool {
    let Some((cx, cy)) = cursor(win) else { return false };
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
    let mut fullscreen = false;
    let mut tick: u32 = 0;
    loop {
        tick = tick.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(if sh.low_power() { 80 } else { 40 }));
        let Some(win) = app.get_webview_window("main") else { continue };
        let (move_mode, hover_hide, hide_fullscreen) = {
            let s = sh.settings.lock().unwrap();
            (s.move_mode, s.hover_hide, s.hide_fullscreen)
        };

        // About once a second: is a fullscreen game/video in front on our screen?
        if tick.is_multiple_of(25) {
            let now_fs = hide_fullscreen
                && !move_mode
                && crate::rect_of(&win).is_some_and(|r| {
                    crate::screen::fullscreen_app_in_front((r.x + r.w as i32 / 2, r.y + r.h as i32 / 2))
                });
            if now_fs != fullscreen {
                fullscreen = now_fs;
                let _ = app.emit("fullscreen", fullscreen);
            }
        }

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
        #[cfg(target_os = "linux")]
        let now_hovered = now_hovered && !crate::linux::pointer_lost();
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
                .is_some_and(|t| t.elapsed() > Duration::from_millis(350));
            if settled {
                *sh.last_move.lock().unwrap() = None;
                if crate::screen::snap(&win) {
                    let _ = app.emit("toast", "Snapped");
                }
            }
        }
    }
}
