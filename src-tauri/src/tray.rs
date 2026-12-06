use crate::state::{Settings, Shared, TrayItems};
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

/// Build the whole tray menu from the current settings (also used to rebuild it).
fn make_menu(app: &AppHandle, sh: &Shared) -> tauri::Result<Menu<Wry>> {
    let s = sh.settings.lock().unwrap().clone();
    let none = None::<&str>;

    let move_mode = CheckMenuItem::with_id(app, "move_mode", "Unlock window (move / resize)", true, false, none)?;
    let mini_mode = CheckMenuItem::with_id(app, "mini_mode", "Mini-window mode", true, s.mini_mode, none)?;
    let hover_hide = CheckMenuItem::with_id(app, "hover_hide", "Hide when mouse is over lyrics", true, s.hover_hide, none)?;
    let always_on_top = CheckMenuItem::with_id(app, "always_on_top", "Always on top", true, s.always_on_top, none)?;
    let paused = CheckMenuItem::with_id(app, "paused", "Hide lyrics (Ctrl+Alt+L)", true, s.paused, none)?;
    let romanize = CheckMenuItem::with_id(app, "romanize", "Romanization", true, s.romanize, none)?;
    let translate = CheckMenuItem::with_id(app, "translate", "English translation", true, s.translate, none)?;
    let karaoke = CheckMenuItem::with_id(app, "karaoke", "Word-by-word fill", true, s.karaoke, none)?;
    let stage = CheckMenuItem::with_id(app, "stage", "Karaoke stage (Ctrl+Alt+K)", true, s.layout == "stage", none)?;
    let latin = CheckMenuItem::with_id(app, "latin", "Latin letters first", true, s.latin_first, none)?;
    let tap = MenuItem::with_id(app, "tap_sync", "Tap to sync now (Ctrl+Alt+T)", true, none)?;
    let autostart = CheckMenuItem::with_id(app, "autostart", "Start with Windows", true, s.autostart, none)?;
    let exclude = MenuItem::with_id(app, "exclude_lang", "Don't translate this song's language", true, none)?;
    let next = MenuItem::with_id(app, "next_candidate", "Wrong lyrics? Try next match (Ctrl+Alt+N)", true, none)?;
    let settings = MenuItem::with_id(app, "open_settings", "Settings…", true, none)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Liriko", true, none)?;

    // "Move to monitor" submenu, built from the monitors present at startup.
    let mut monitor_items: Vec<MenuItem<Wry>> = Vec::new();
    if let Some(win) = app.get_webview_window("main") {
        if let Ok(list) = win.available_monitors() {
            for (i, m) in list.iter().enumerate() {
                let size = m.size();
                let label = format!("Monitor {} ({}×{})", i + 1, size.width, size.height);
                monitor_items.push(MenuItem::with_id(app, format!("mon:{i}"), label, true, none)?);
            }
        }
    }
    let monitor_refs: Vec<&dyn IsMenuItem<Wry>> = monitor_items.iter().map(|m| m as &dyn IsMenuItem<Wry>).collect();
    let monitors = Submenu::with_items(app, "Move to monitor", !monitor_refs.is_empty(), &monitor_refs)?;

    // "Look" submenu: saved theme presets.
    let mut preset_items: Vec<MenuItem<Wry>> = Vec::new();
    for (i, p) in s.presets.iter().enumerate() {
        preset_items.push(MenuItem::with_id(app, format!("preset:{i}"), &p.name, true, none)?);
    }
    let preset_refs: Vec<&dyn IsMenuItem<Wry>> = preset_items.iter().map(|m| m as &dyn IsMenuItem<Wry>).collect();
    let looks = Submenu::with_items(app, "Look", !preset_refs.is_empty(), &preset_refs)?;

    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let sep4 = PredefinedMenuItem::separator(app)?;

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
    let mut items: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = Vec::new();
    if let Some(u) = &update {
        items.push(u);
        items.push(&sep0);
    }
    items.extend_from_slice(&[
        &move_mode, &mini_mode, &monitors, &hover_hide, &always_on_top, &paused, &sep1,
        &looks, &stage, &karaoke, &romanize, &latin, &translate, &exclude, &sep2,
        &next, &tap, &settings, &sep3,
        &autostart, &sep4, &quit,
    ]);
    let menu = Menu::with_items(app, &items)?;

    *sh.tray.lock().unwrap() = Some(TrayItems {
        move_mode: move_mode.clone(),
        mini_mode: mini_mode.clone(),
        hover_hide: hover_hide.clone(),
        romanize: romanize.clone(),
        translate: translate.clone(),
        karaoke: karaoke.clone(),
        stage: stage.clone(),
        latin: latin.clone(),
        always_on_top: always_on_top.clone(),
        paused: paused.clone(),
        autostart: autostart.clone(),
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
            if let Some(i) = id.strip_prefix("mon:").and_then(|n| n.parse::<usize>().ok()) {
                crate::move_to_monitor(app, &sh, i);
                return;
            }
            if let Some(i) = id.strip_prefix("preset:").and_then(|n| n.parse::<usize>().ok()) {
                crate::apply_preset(app, &sh, i);
                return;
            }
            match id {
                "move_mode" => crate::update_settings(app, &sh, |s| s.move_mode = !s.move_mode),
                "mini_mode" => crate::update_settings(app, &sh, |s| s.mini_mode = !s.mini_mode),
                "hover_hide" => crate::update_settings(app, &sh, |s| s.hover_hide = !s.hover_hide),
                "romanize" => crate::update_settings(app, &sh, |s| s.romanize = !s.romanize),
                "translate" => crate::update_settings(app, &sh, |s| s.translate = !s.translate),
                "karaoke" => crate::update_settings(app, &sh, |s| s.karaoke = !s.karaoke),
                "stage" => crate::update_settings(app, &sh, crate::toggle_layout),
                "latin" => crate::update_settings(app, &sh, |s| s.latin_first = !s.latin_first),
                "tap_sync" => crate::lyrics::tap_sync(app, &sh),
                "always_on_top" => crate::update_settings(app, &sh, |s| s.always_on_top = !s.always_on_top),
                "paused" => crate::update_settings(app, &sh, |s| s.paused = !s.paused),
                "autostart" => crate::update_settings(app, &sh, |s| s.autostart = !s.autostart),
                "exclude_lang" => {
                    let lang = sh.lyrics.lock().unwrap().lang.clone();
                    if let Some(lang) = lang {
                        crate::update_settings(app, &sh, |s| {
                            if !s.excluded_langs.contains(&lang) {
                                s.excluded_langs.push(lang.clone());
                            }
                        });
                    }
                }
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
        let _ = t.hover_hide.set_checked(s.hover_hide);
        let _ = t.romanize.set_checked(s.romanize);
        let _ = t.translate.set_checked(s.translate);
        let _ = t.karaoke.set_checked(s.karaoke);
        let _ = t.stage.set_checked(s.layout == "stage");
        let _ = t.latin.set_checked(s.latin_first);
        let _ = t.always_on_top.set_checked(s.always_on_top);
        let _ = t.paused.set_checked(s.paused);
        let _ = t.autostart.set_checked(s.autostart);
    }
}
