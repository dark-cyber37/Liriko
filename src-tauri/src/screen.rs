//! Screen helpers: work area (screen minus taskbar / menu bar / Dock), snap-to-edges,
//! position presets, and fullscreen detection.

use tauri::{PhysicalPosition, WebviewWindow};

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg(windows)]
mod platform {
    use super::Area;
    use tauri::WebviewWindow;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetShellWindow, GetWindowRect,
        GetWindowThreadProcessId,
    };

    pub fn work_area_at(_win: &WebviewWindow, x: i32, y: i32) -> Option<Area> {
        unsafe {
            let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(mon, &mut info).as_bool() {
                let r = info.rcWork;
                Some(Area { left: r.left, top: r.top, right: r.right, bottom: r.bottom })
            } else {
                None
            }
        }
    }

    pub fn fullscreen_app_in_front(our_center: (i32, i32)) -> bool {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd == HWND::default() || hwnd == GetDesktopWindow() || hwnd == GetShellWindow() {
                return false;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid as *mut u32));
            if pid == std::process::id() {
                return false;
            }
            let mut buf = [0u16; 64];
            let n = GetClassNameW(hwnd, &mut buf).max(0) as usize;
            let class = String::from_utf16_lossy(&buf[..n]);
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let ours = MonitorFromPoint(POINT { x: our_center.0, y: our_center.1 }, MONITOR_DEFAULTTONEAREST);
            if mon != ours {
                return false;
            }
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(mon, &mut info).as_bool() {
                return false;
            }
            let m = info.rcMonitor;
            r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Area;
    use tauri::WebviewWindow;

    /// Monitor rectangle minus room for the menu bar (top) and the Dock (bottom).
    pub fn work_area_at(win: &WebviewWindow, x: i32, y: i32) -> Option<Area> {
        let list = win.available_monitors().ok()?;
        let m = list
            .iter()
            .find(|m| {
                let p = m.position();
                let s = m.size();
                x >= p.x && x < p.x + s.width as i32 && y >= p.y && y < p.y + s.height as i32
            })
            .or_else(|| list.first())?;
        // Linux desktops tell where their panels are
        #[cfg(target_os = "linux")]
        {
            let r = m.work_area();
            let (p, s) = (r.position, r.size);
            if s.width > 0 && s.height > 0 {
                return Some(Area { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 });
            }
        }
        let (p, s, k) = (m.position(), m.size(), m.scale_factor());
        Some(Area {
            left: p.x,
            top: p.y + (25.0 * k) as i32,
            right: p.x + s.width as i32,
            bottom: p.y + s.height as i32 - (70.0 * k) as i32,
        })
    }

    #[cfg(target_os = "linux")]
    pub use crate::linux::fullscreen_app_in_front;

    #[cfg(not(target_os = "linux"))]
    pub fn fullscreen_app_in_front(_our_center: (i32, i32)) -> bool {
        false
    }
}

pub use platform::fullscreen_app_in_front;

/// After a drag: pull the window flush to nearby edges, or to the horizontal/vertical center.
/// Returns true when it moved.
pub fn snap(win: &WebviewWindow) -> bool {
    let (Some(p), Ok(scale)) = (crate::rect_of(win), win.scale_factor()) else { return false };
    let (w, h) = (p.w as i32, p.h as i32);
    let Some(r) = platform::work_area_at(win, p.x + w / 2, p.y + h / 2) else { return false };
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
    let (Some(s), Ok(scale)) = (crate::rect_of(win), win.scale_factor()) else { return };
    let Some(r) = platform::work_area_at(win, at.0, at.1) else { return };
    let (w, h) = (s.w as i32, s.h as i32);
    let margin = (24.0 * scale) as i32;
    let x = match preset {
        "bottom-left" | "top-left" => r.left + margin,
        "bottom-right" | "top-right" => r.right - w - margin,
        _ => (r.left + r.right - w) / 2,
    };
    let y = if preset.starts_with("top") { r.top + margin } else { r.bottom - h - margin };
    let _ = win.set_position(PhysicalPosition::new(x, y));
}
