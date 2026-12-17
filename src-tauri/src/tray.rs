use crate::state::{Settings, Shared, TrayItems};
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// Which of the three layouts is on: (classic, karaoke stage, mini player).
fn layout_flags(s: &Settings) -> (bool, bool, bool) {
    if s.mini_mode {
        (false, false, true)
    } else if s.layout == "stage" {
        (false, true, false)
    } else {
        (true, false, false)
    }
}

/// Menu label with its current shortcut on the right ("Hide lyrics\tCtrl+Alt+L").
fn with_key(label: &str, s: &Settings, action: &str) -> String {
    match s.hotkeys.get(action).filter(|k| !k.is_empty()) {
        // Linux trays show a tab as a plain gap; on Wayland the shortcuts don't exist
        #[cfg(target_os = "linux")]
        Some(k) if !crate::linux::is_wayland() => format!("{label}  ({k})"),
        #[cfg(target_os = "linux")]
        Some(_) => label.to_string(),
        #[cfg(not(target_os = "linux"))]
        Some(k) => format!("{label}\t{k}"),
        None => label.to_string(),
    }
}

/// Build the whole tray menu from the current settings (also used to rebuild it).
/// Only what you need while a song plays; everything else lives in Settings and in
/// the Ctrl-hover toolbar on the lyrics.
fn make_menu(app: &AppHandle, sh: &Shared) -> tauri::Result<Menu<Wry>> {
    let s = sh.settings.lock().unwrap().clone();
    let none = None::<&str>;

    let paused = CheckMenuItem::with_id(app, "paused", with_key("Hide lyrics", &s, "toggle"), true, s.paused, none)?;
    let next = MenuItem::with_id(app, "next_candidate", with_key("Wrong lyrics? Next match", &s, "next"), true, none)?;
    let move_mode = CheckMenuItem::with_id(app, "move_mode", with_key("Unlock to move", &s, "unlock"), true, s.move_mode, none)?;
    let settings = MenuItem::with_id(app, "open_settings", "Settings…", true, none)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Liriko", true, none)?;

    // "Look": the layout (one of three is ticked), then the saved looks.
    let (is_classic, is_stage, is_mini) = layout_flags(&s);
    let classic = CheckMenuItem::with_id(app, "layout:classic", "Classic", true, is_classic, none)?;
    let stage = CheckMenuItem::with_id(app, "layout:stage", with_key("Karaoke stage", &s, "stage"), true, is_stage, none)?;
    let mini = CheckMenuItem::with_id(app, "layout:mini", with_key("Mini player", &s, "mini"), true, is_mini, none)?;
    let look_sep = PredefinedMenuItem::separator(app)?;
    let mut preset_items: Vec<MenuItem<Wry>> = Vec::new();
    for (i, p) in s.presets.iter().enumerate() {
        preset_items.push(MenuItem::with_id(app, format!("preset:{i}"), &p.name, true, none)?);
    }
    let mut look_refs: Vec<&dyn IsMenuItem<Wry>> = vec![&classic, &stage, &mini];
    if !preset_items.is_empty() {
        look_refs.push(&look_sep);
        look_refs.extend(preset_items.iter().map(|m| m as &dyn IsMenuItem<Wry>));
    }
    let looks = Submenu::with_items(app, "Look", true, &look_refs)?;

    let sep = PredefinedMenuItem::separator(app)?;

    // "Update available" on top when GitHub has a newer version for this channel
    let update = match crate::update::to_announce(sh) {
        Some(u) => Some(Submenu::with_items(
            app,
            format!("Update available: {}", u.latest),
            true,
            &[
                &MenuItem::with_id(app, "install_update", "Install now…", crate::update::feed_url().is_some(), none)?,
                &MenuItem::with_id(app, "open_update", "Open the download page", true, none)?,
                &MenuItem::with_id(app, "update_later", "Remind me tomorrow", true, none)?,
                &MenuItem::with_id(app, "update_skip", format!("Skip {}", u.latest), true, none)?,
            ],
        )?),
        None => None,
    };
    let sep0 = PredefinedMenuItem::separator(app)?;
    let mut items: Vec<&dyn IsMenuItem<Wry>> = Vec::new();
    if let Some(u) = &update {
        items.push(u);
        items.push(&sep0);
    }
    items.extend_from_slice(&[&paused, &next, &looks, &move_mode, &sep, &settings, &quit]);
    let menu = Menu::with_items(app, &items)?;

    *sh.tray.lock().unwrap() = Some(TrayItems {
        move_mode: move_mode.clone(),
        classic: classic.clone(),
        stage: stage.clone(),
        mini: mini.clone(),
        paused: paused.clone(),
    });
    Ok(menu)
}

/// Rebuild the tray menu (after presets change).
pub fn rebuild(app: &AppHandle, sh: &Shared) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("liriko"), make_menu(app, sh)) {
        let _ = tray.set_menu(Some(menu));
    }
}

pub fn build(app: &AppHandle, sh: Arc<Shared>) -> tauri::Result<()> {
    let menu = make_menu(app, &sh)?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "app icon missing"))?;

    TrayIconBuilder::with_id("liriko")
        .icon(icon)
        .tooltip("Liriko")
        .menu(&menu)
        // right-click opens the menu; left-click hides/shows lyrics; double-click opens Settings
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| on_icon(tray.app_handle(), event))
        .on_menu_event(move |app, event| {
            let sh = app.state::<Arc<Shared>>().inner().clone();
            let id = event.id.as_ref();
            if let Some(i) = id.strip_prefix("preset:").and_then(|n| n.parse::<usize>().ok()) {
                crate::apply_preset(app, &sh, i);
                return;
            }
            match id {
                "move_mode" => crate::update_settings(app, &sh, |s| s.move_mode = !s.move_mode),
                "layout:classic" => crate::update_settings(app, &sh, |s| {
                    s.mini_mode = false;
                    s.layout = "classic".into();
                }),
                "layout:stage" => crate::update_settings(app, &sh, |s| {
                    s.mini_mode = false;
                    s.layout = "stage".into();
                }),
                "layout:mini" => crate::update_settings(app, &sh, |s| s.mini_mode = true),
                "paused" => crate::update_settings(app, &sh, |s| s.paused = !s.paused),
                "next_candidate" => crate::lyrics::next_candidate(app, &sh),
                "open_update" => {
                    if let Some(u) = crate::update::available() {
                        let _ = crate::update::open_page(&u.url);
                    }
                }
                "install_update" => {
                    let _ = crate::open_settings_at(app, "window");
                }
                "update_later" => {
                    let until = crate::util::now_ms() + 24 * 3600 * 1000;
                    crate::update_settings(app, &sh, |s| s.update_snooze_until = until);
                }
                "update_skip" => {
                    if let Some(u) = crate::update::available() {
                        crate::update_settings(app, &sh, |s| s.skipped_update = u.latest.clone());
                    }
                }
                "open_settings" => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::open_settings_window(&app);
                    });
                }
                "quit" => {
                    crate::remember_window(app, &sh);
                    sh.save_settings();
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;
    Ok(())
}

/// Counts clicks on the icon, so a single click can wait and see if a double-click follows.
static CLICKS: AtomicU64 = AtomicU64::new(0);
/// Until when (ms) clicks belong to a double-click that already opened Settings.
static IGNORE_UNTIL: AtomicU64 = AtomicU64::new(0);
const DOUBLE_CLICK_MS: u64 = 280;
#[cfg(target_os = "linux")]
static LAST_CLICK: AtomicU64 = AtomicU64::new(0);

fn on_icon(app: &AppHandle, event: TrayIconEvent) {
    let now = crate::util::now_ms().max(0) as u64;
    match event {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
            if now < IGNORE_UNTIL.load(Ordering::SeqCst) {
                return; // second half of a double-click
            }
            // Linux trays send two plain clicks for a double-click
            #[cfg(target_os = "linux")]
            if now.saturating_sub(LAST_CLICK.swap(now, Ordering::SeqCst)) < DOUBLE_CLICK_MS {
                CLICKS.fetch_add(1, Ordering::SeqCst); // cancels the waiting single click
                IGNORE_UNTIL.store(now + 400, Ordering::SeqCst);
                crate::show_settings(app);
                return;
            }
            let me = CLICKS.fetch_add(1, Ordering::SeqCst) + 1;
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(DOUBLE_CLICK_MS));
                if CLICKS.load(Ordering::SeqCst) == me {
                    let sh = app.state::<Arc<Shared>>().inner().clone();
                    crate::update_settings(&app, &sh, |s| s.paused = !s.paused);
                }
            });
        }
        TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
            CLICKS.fetch_add(1, Ordering::SeqCst); // cancels the waiting single click
            IGNORE_UNTIL.store(now + 400, Ordering::SeqCst);
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::open_settings_window(&app);
            });
        }
        _ => {}
    }
}

/// Keep tray check marks in sync with settings.
pub fn sync(sh: &Shared, s: &Settings) {
    if let Some(t) = sh.tray.lock().unwrap().as_ref() {
        let _ = t.move_mode.set_checked(s.move_mode);
        // clicking a ticked entry unticks it natively: always re-tick the current one
        let (c, st, m) = layout_flags(s);
        let _ = t.classic.set_checked(c);
        let _ = t.stage.set_checked(st);
        let _ = t.mini.set_checked(m);
        let _ = t.paused.set_checked(s.paused);
    }
}
