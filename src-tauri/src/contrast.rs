//! Smart contrast: measure how bright the screen is behind the lyrics.
//! The overlay is excluded from screen capture while this is on, so it measures
//! the real background and not its own text.

use crate::state::Shared;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
    SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HALFTONE,
    SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE};

const SW: i32 = 24;
const SH: i32 = 8;

fn hwnd_of(win: &WebviewWindow) -> Option<HWND> {
    let handle = win.window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as _)),
        _ => None,
    }
}

/// Hide (or show) the overlay from screenshots / recordings.
pub fn set_capture_excluded(win: &WebviewWindow, excluded: bool) {
    if let Some(hwnd) = hwnd_of(win) {
        unsafe {
            let _ = SetWindowDisplayAffinity(hwnd, if excluded { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }
}

/// Average brightness (0..1) of a screen rectangle, physical pixels.
fn brightness(x: i32, y: i32, w: i32, h: i32) -> Option<f64> {
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(HWND::default());
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, SW, SH);
        let old = SelectObject(mem, bmp);
        SetStretchBltMode(mem, HALFTONE);
        let copied = StretchBlt(mem, 0, 0, SW, SH, screen, x, y, w, h, SRCCOPY).as_bool();

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SW,
                biHeight: -SH,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0 as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (SW * SH * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, SH as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);

        SelectObject(mem, old);
        let _ = DeleteObject(bmp);
        let _ = DeleteDC(mem);
        ReleaseDC(HWND::default(), screen);

        if !copied || lines == 0 {
            return None;
        }
        let mut sum = 0.0;
        for p in px.chunks_exact(4) {
            // BGRA
            sum += (0.0722 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.2126 * p[2] as f64) / 255.0;
        }
        Some(sum / (SW * SH) as f64)
    }
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    let mut last: f64 = -1.0;
    let mut excluded = false;
    loop {
        std::thread::sleep(Duration::from_millis(if sh.low_power() { 3000 } else { 1200 }));
        let Some(win) = app.get_webview_window("main") else { continue };
        let on = sh.settings.lock().unwrap().auto_contrast;
        if on != excluded {
            set_capture_excluded(&win, on);
            excluded = on;
            if !on {
                last = -1.0;
                let _ = app.emit("backdrop_luma", -1.0);
            }
        }
        if !on {
            continue;
        }
        let (Ok(pos), Ok(size), Ok(scale)) = (win.inner_position(), win.inner_size(), win.scale_factor()) else {
            continue;
        };
        let rect = *sh.hit_rect.lock().unwrap();
        let (x, y, w, h) = match rect {
            Some((x, y, w, h)) => (
                pos.x + (x * scale) as i32,
                pos.y + (y * scale) as i32,
                (w * scale) as i32,
                (h * scale) as i32,
            ),
            None => (pos.x, pos.y, size.width as i32, size.height as i32),
        };
        if let Some(b) = brightness(x, y, w, h) {
            if (b - last).abs() > 0.04 {
                last = b;
                let _ = app.emit("backdrop_luma", (b * 100.0).round() / 100.0);
            }
        }
    }
}
