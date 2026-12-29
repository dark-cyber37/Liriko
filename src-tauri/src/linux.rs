//! Linux desktop glue: X11 pointer and window queries, session setup, autostart, battery.
//!
//! The overlay runs on X11. On a Wayland desktop it runs through XWayland, because Wayland
//! itself doesn't let an app place its own window or keep it on top.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, KeyButMask, Window};
use x11rb::rust_connection::RustConnection;

/// The desktop session is Wayland (the overlay itself may still be on X11 through XWayland).
pub fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland")
}

/// Must run first in main(), before GTK starts and before any thread exists.
pub fn prepare_env() {
    let unset = |k: &str| std::env::var_os(k).is_none();
    let has_x11 = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());
    if has_x11 && is_wayland() {
        // The AppImage launcher sets GDK_BACKEND itself; a user's own choice goes in LIRIKO_GDK_BACKEND.
        let backend = std::env::var("LIRIKO_GDK_BACKEND").unwrap_or_else(|_| "x11".into());
        std::env::set_var("GDK_BACKEND", backend);
    }
    // WebKit's DMABUF renderer shows an empty window with NVIDIA's own driver.
    if unset("WEBKIT_DISABLE_DMABUF_RENDERER") && std::path::Path::new("/proc/driver/nvidia/version").exists() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

/// One line for the log, so bug reports say which kind of desktop it is.
pub fn describe() -> String {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| "-".into());
    format!(
        "session={} desktop={} gdk={} package={}",
        if is_wayland() { "wayland" } else { "x11" },
        var("XDG_CURRENT_DESKTOP"),
        var("GDK_BACKEND"),
        if appimage().is_some() { "appimage" } else { "system" },
    )
}

/// Path of the .AppImage file when running from one.
fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}

fn executable() -> PathBuf {
    appimage().or_else(|| std::env::current_exe().ok()).unwrap_or_else(|| "liriko".into())
}

/// What to type to run this copy of Liriko ("liriko" when installed from the .deb).
pub fn command() -> String {
    let exe = executable();
    if exe.parent().is_some_and(|d| d == std::path::Path::new("/usr/bin")) {
        return "liriko".into();
    }
    let s = exe.display().to_string();
    if s.contains(' ') { format!("\"{s}\"") } else { s }
}

/// Start a helper program without the AppImage's library paths (they break system programs).
pub fn system_command(program: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    if std::env::var_os("APPDIR").is_some() {
        for k in [
            "LD_LIBRARY_PATH", "LD_PRELOAD", "GTK_PATH", "GTK_EXE_PREFIX", "GTK_DATA_PREFIX", "GTK_IM_MODULE_FILE",
            "GDK_PIXBUF_MODULE_FILE", "GSETTINGS_SCHEMA_DIR", "GIO_EXTRA_MODULES", "GIO_MODULE_DIR", "PYTHONHOME", "PYTHONPATH",
            "GDK_BACKEND",
        ] {
            c.env_remove(k);
        }
    }
    c
}

// ---------- X11 ----------

struct X {
    conn: RustConnection,
    root: Window,
    active_window: u32,
    wm_state: u32,
    fullscreen: u32,
    wm_pid: u32,
}

static X: Mutex<Option<X>> = Mutex::new(None);

fn open_x() -> Option<X> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots.get(screen)?.root;
    let atom = |name: &str| Some(conn.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom);
    let (active_window, wm_state, fullscreen, wm_pid) = (
        atom("_NET_ACTIVE_WINDOW")?,
        atom("_NET_WM_STATE")?,
        atom("_NET_WM_STATE_FULLSCREEN")?,
        atom("_NET_WM_PID")?,
    );
    Some(X { conn, root, active_window, wm_state, fullscreen, wm_pid })
}

/// Run a query on the shared X connection; a failed one drops it, so the next call reconnects.
fn with_x<T>(f: impl FnOnce(&X) -> Result<T, x11rb::errors::ReplyError>) -> Option<T> {
    let mut g = X.lock().unwrap();
    if g.is_none() {
        *g = open_x();
    }
    let x = g.as_ref()?;
    match f(x) {
        Ok(v) => Some(v),
        // the window we asked about closed meanwhile: the connection is fine
        Err(x11rb::errors::ReplyError::X11Error(_)) => None,
        Err(_) => {
            *g = None;
            None
        }
    }
}

static LAST_POINTER: Mutex<Option<(f64, f64, Instant)>> = Mutex::new(None);

/// Mouse position (physical pixels) and whether Ctrl is held.
pub fn pointer() -> Option<(f64, f64, bool)> {
    let (x, y, ctrl) = with_x(|x| {
        let p = x.conn.query_pointer(x.root)?.reply()?;
        Ok((p.root_x as f64, p.root_y as f64, p.mask.contains(KeyButMask::CONTROL)))
    })?;
    let mut last = LAST_POINTER.lock().unwrap();
    if last.is_none_or(|(lx, ly, _)| (lx, ly) != (x, y)) {
        *last = Some((x, y, Instant::now()));
    }
    Some((x, y, ctrl))
}

/// On Wayland the mouse can't be followed over native windows: its position just stops
/// changing. After a few seconds don't trust it, or the lyrics could stay faded for good.
pub fn pointer_lost() -> bool {
    is_wayland() && LAST_POINTER.lock().unwrap().is_some_and(|(_, _, t)| t.elapsed() > Duration::from_secs(4))
}

/// Is another app's fullscreen window in front on the screen that holds `at`?
pub fn fullscreen_app_in_front(at: (i32, i32)) -> bool {
    with_x(|x| {
        let prop = |w: Window, atom: u32, kind: AtomEnum| -> Result<Vec<u32>, x11rb::errors::ReplyError> {
            let r = x.conn.get_property(false, w, atom, kind, 0, 64)?.reply()?;
            Ok(r.value32().map(|v| v.collect()).unwrap_or_default())
        };
        let Some(&win) = prop(x.root, x.active_window, AtomEnum::WINDOW)?.first() else { return Ok(false) };
        if win == 0 || !prop(win, x.wm_state, AtomEnum::ATOM)?.contains(&x.fullscreen) {
            return Ok(false);
        }
        if prop(win, x.wm_pid, AtomEnum::CARDINAL)?.first() == Some(&std::process::id()) {
            return Ok(false);
        }
        let g = x.conn.get_geometry(win)?.reply()?;
        let o = x.conn.translate_coordinates(win, x.root, 0, 0)?.reply()?;
        let (l, t) = (o.dst_x as i32, o.dst_y as i32);
        Ok(at.0 >= l && at.0 < l + g.width as i32 && at.1 >= t && at.1 < t + g.height as i32)
    })
    .unwrap_or(false)
}

// ---------- autostart ----------

fn autostart_entry(exe: &str) -> String {
    // Exec quoting rules of the desktop entry spec
    let quoted: String = exe
        .chars()
        .flat_map(|c| match c {
            '"' | '`' | '$' => vec!['\\', '\\', c],
            '\\' => vec!['\\'; 4],
            '%' => vec!['%', '%'],
            c => vec![c],
        })
        .collect();
    format!(
        "[Desktop Entry]\nType=Application\nName=Liriko\nComment=Floating synced lyrics\nExec=\"{quoted}\" --autostart\nIcon=liriko\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// Start at login through ~/.config/autostart (GNOME, KDE, Xfce, Cinnamon, ...).
pub fn set_autostart(on: bool) {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let Some(dir) = config.map(|c| c.join("autostart")) else { return };
    let file = dir.join("liriko.desktop");
    if !on {
        let _ = std::fs::remove_file(file);
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    if let Err(e) = std::fs::write(&file, autostart_entry(&executable().display().to_string())) {
        crate::log::write("AUTOSTART", &format!("could not write {}: {e}", crate::util::log_name(&file)));
    }
}

// ---------- battery ----------

/// Running on battery: a system battery is discharging and no charger is connected.
pub fn on_battery() -> bool {
    on_battery_in(std::path::Path::new("/sys/class/power_supply"))
}

fn on_battery_in(dir: &std::path::Path) -> bool {
    let Ok(list) = std::fs::read_dir(dir) else { return false };
    let mut discharging = false;
    for e in list.flatten() {
        let read = |name: &str| std::fs::read_to_string(e.path().join(name)).unwrap_or_default().trim().to_string();
        match read("type").as_str() {
            "Mains" | "USB" if read("online") == "1" => return false,
            // scope "Device" = the battery of a mouse or headset
            "Battery" if read("scope") != "Device" && read("status") == "Discharging" => discharging = true,
            _ => {}
        }
    }
    discharging
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autostart_entry_quotes_the_path() {
        let e = autostart_entry("/home/me/My Apps/100% $x/Liriko.AppImage");
        assert!(e.contains("Exec=\"/home/me/My Apps/100%% \\\\$x/Liriko.AppImage\" --autostart\n"), "{e}");
    }

    #[test]
    fn battery_states() {
        let d = std::env::temp_dir().join(format!("liriko-power-{}", std::process::id()));
        let put = |dev: &str, file: &str, v: &str| {
            std::fs::create_dir_all(d.join(dev)).unwrap();
            std::fs::write(d.join(dev).join(file), format!("{v}\n")).unwrap();
        };
        assert!(!on_battery_in(&d), "desktop PC: nothing there");
        put("hid-mouse", "type", "Battery");
        put("hid-mouse", "scope", "Device");
        put("hid-mouse", "status", "Discharging");
        assert!(!on_battery_in(&d), "a mouse battery doesn't count");
        put("BAT0", "type", "Battery");
        put("BAT0", "status", "Discharging");
        put("AC", "type", "Mains");
        put("AC", "online", "0");
        assert!(on_battery_in(&d));
        put("AC", "online", "1");
        assert!(!on_battery_in(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
