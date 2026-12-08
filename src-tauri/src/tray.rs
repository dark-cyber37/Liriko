use crate::state::{Settings, Shared, TrayItems};
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

/// Menu label with its current shortcut on the right ("Hide lyrics\tCtrl+Alt+L").
fn with_key(label: &str, s: &Settings, action: &str) -> String {
    match s.hotkeys.get(action).filter(|k| !k.is_empty()) {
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

    // "Look": layout on top, then the saved looks.
    let stage = CheckMenuItem::with_id(app, "stage", with_key("Karaoke stage", &s, "stage"), true, s.layout == "stage", none)?;
    let mini_mode = CheckMenuItem::with_id(app, "mini_mode", with_key("Mini player", &s, "mini"), true, s.mini_mode, none)?;
    let look_sep = PredefinedMenuItem::separator(app)?;
    let mut preset_items: Vec<MenuItem<Wry>> = Vec::new();
    for (i, p) in s.presets.iter().enumerate() {
        preset_items.push(MenuItem::with_id(app, format!("preset:{i}"), &p.name, true, none)?);
    }
    let mut look_refs: Vec<&dyn IsMenuItem<Wry>> = vec![&stage, &mini_mode];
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
        mini_mode: mini_mode.clone(),
        stage: stage.clone(),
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
        .on_menu_event(move |app, event| {
            let sh = app.state::<Arc<Shared>>().inner().clone();
            let id = event.id.as_ref();
            if let Some(i) = id.strip_prefix("preset:").and_then(|n| n.parse::<usize>().ok()) {
                crate::apply_preset(app, &sh, i);
                return;
            }
            match id {
                "move_mode" => crate::update_settings(app, &sh, |s| s.move_mode = !s.move_mode),
                "mini_mode" => crate::update_settings(app, &sh, |s| s.mini_mode = !s.mini_mode),
                "stage" => crate::update_settings(app, &sh, crate::toggle_layout),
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

/// Keep tray check marks in sync with settings.
pub fn sync(sh: &Shared, s: &Settings) {
    if let Some(t) = sh.tray.lock().unwrap().as_ref() {
        let _ = t.move_mode.set_checked(s.move_mode);
        let _ = t.mini_mode.set_checked(s.mini_mode);
        let _ = t.stage.set_checked(s.layout == "stage");
        let _ = t.paused.set_checked(s.paused);
    }
}
