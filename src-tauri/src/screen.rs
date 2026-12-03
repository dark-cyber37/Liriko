//! Screen helpers: work area (screen minus taskbar) and snap-to-edges.

use tauri::{PhysicalPosition, WebviewWindow};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};

/// Work area of the monitor containing (x, y), in physical pixels.
pub fn work_area_at(x: i32, y: i32) -> Option<RECT> {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut info).as_bool() {
            Some(info.rcWork)
        } else {
            None
        }
    }
}

/// After a drag: pull the window flush to nearby edges, or to the horizontal/vertical center.
/// Returns true when it moved.
pub fn snap(win: &WebviewWindow) -> bool {
    let (Ok(p), Ok(s), Ok(scale)) = (win.outer_position(), win.outer_size(), win.scale_factor()) else {
        return false;
    };
    let (w, h) = (s.width as i32, s.height as i32);
    let Some(r) = work_area_at(p.x + w / 2, p.y + h / 2) else { return false };
    let th = (28.0 * scale) as i32;
    let gap = (12.0 * scale) as i32;

    let (left, right) = (r.left + gap, r.right - gap - w);
    let (top, bottom) = (r.top + gap, r.bottom - gap - h);
    let cx = (r.left + r.right - w) / 2;
    let cy = (r.top + r.bottom - h) / 2;

    let pick = |v: i32, targets: [i32; 3]| -> i32 {
        targets
            .iter()
            .copied()
            .filter(|t| (v - t).abs() <= th)
            .min_by_key(|t| (v - t).abs())
            .unwrap_or(v)
    };
    let x = pick(p.x, [left, cx, right]);
    let y = pick(p.y, [top, cy, bottom]);
    if x != p.x || y != p.y {
        let _ = win.set_position(PhysicalPosition::new(x, y));
        true
    } else {
        false
    }
}

/// Place the window at a preset spot ("bottom-center", "top-left", ...) on the monitor at (x, y).
pub fn place(win: &WebviewWindow, at: (i32, i32), preset: &str) {
    let (Ok(s), Ok(scale)) = (win.outer_size(), win.scale_factor()) else { return };
    let Some(r) = work_area_at(at.0, at.1) else { return };
    let (w, h) = (s.width as i32, s.height as i32);
    let margin = (24.0 * scale) as i32;
    let x = match preset {
        "bottom-left" | "top-left" => r.left + margin,
        "bottom-right" | "top-right" => r.right - w - margin,
        _ => (r.left + r.right - w) / 2,
    };
    let y = if preset.starts_with("top") { r.top + margin } else { r.bottom - h - margin };
    let _ = win.set_position(PhysicalPosition::new(x, y));
}
