//! Battery saver: lower frame rate and slower background polling.
//! "auto" turns it on while the PC runs on battery; "always" / "off" force it.

use crate::state::Shared;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Running on battery (no charger). Desktop PCs and unknown states count as plugged in.
#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut st).is_ok() && st.ACLineStatus == 0 }
}

#[cfg(target_os = "linux")]
pub use crate::linux::on_battery;

#[cfg(not(any(windows, target_os = "linux")))]
pub fn on_battery() -> bool {
    false
}

/// Work out the current state and tell the overlay when it changes.
pub fn refresh(app: &AppHandle, sh: &Shared) {
    let mode = sh.settings.lock().unwrap().power_mode.clone();
    let low = match mode.as_str() {
        "always" => true,
        "off" => false,
        _ => on_battery(),
    };
    let was = sh.low_power.swap(low, Ordering::Relaxed);
    if was != low {
        let _ = app.emit("low_power", low);
    }
}

pub fn run(app: AppHandle, sh: Arc<Shared>) {
    // first answer right away (the overlay asks for it on start too)
    let _ = app.emit("low_power", sh.low_power());
    loop {
        refresh(&app, &sh);
        std::thread::sleep(Duration::from_secs(10));
    }
}
