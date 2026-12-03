//! User-editable global shortcuts.

use crate::state::Shared;
use std::collections::HashMap;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// (Re)register every shortcut from settings. Returns readable problems, if any.
pub fn register(app: &AppHandle, sh: &Shared) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let map = sh.settings.lock().unwrap().hotkeys.clone();
    let mut ids: HashMap<u32, String> = HashMap::new();
    let mut problems = Vec::new();
    for (action, keys) in map {
        let keys = keys.trim().to_string();
        if keys.is_empty() {
            continue; // shortcut turned off
        }
        let shortcut = match keys.parse::<Shortcut>() {
            Ok(s) => s,
            Err(_) => {
                problems.push(format!("{keys} is not a valid shortcut"));
                continue;
            }
        };
        let id = shortcut.id();
        if ids.contains_key(&id) {
            problems.push(format!("{keys} is set for two actions"));
            continue;
        }
        match gs.register(shortcut) {
            Ok(_) => {
                ids.insert(id, action);
            }
            Err(_) => problems.push(format!("{keys} is already used by another app")),
        }
    }
    *sh.hotkey_ids.lock().unwrap() = ids;
    problems
}
