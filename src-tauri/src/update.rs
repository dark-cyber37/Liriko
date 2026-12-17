//! "Update available" notice. Looks at the GitHub releases of Liriko for a newer
//! version in the same channel as this build; never downloads or installs anything.
//!   stable -> newer vX.Y.Z
//!   beta   -> newer vX.Y.Z-beta.N or vX.Y.Z
//!   dev    -> newer dev build (dev-latest)
//!   local  -> nothing (your own build)

use crate::state::Shared;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const RELEASES_API: &str = "https://api.github.com/repos/dark-cyber37/Liriko/releases?per_page=30";
pub const RELEASES_PAGE: &str = "https://github.com/dark-cyber37/Liriko/releases";

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// "idle" | "checking" | "current" | "available" | "failed" | "local"
    pub status: String,
    pub channel: String,
    pub current: String,
    /// newer version found, e.g. "v0.3.1" or "dev build #64"
    pub latest: String,
    pub url: String,
    pub checked_ms: i64,
}

static STATE: Mutex<Option<UpdateState>> = Mutex::new(None);

pub fn channel() -> &'static str {
    option_env!("LIRIKO_CHANNEL").unwrap_or("local")
}

/// What this build is: the tag for stable/beta, the run number for dev.
fn current_label(version: &str) -> String {
    match channel() {
        "beta" => option_env!("LIRIKO_TAG").map(str::to_string).unwrap_or_else(|| format!("v{version}")),
        "dev" => format!("dev build #{}", option_env!("LIRIKO_BUILD").unwrap_or("0")),
        _ => format!("v{version}"),
    }
}

pub fn state() -> UpdateState {
    STATE.lock().unwrap().clone().unwrap_or_default()
}

pub fn available() -> Option<UpdateState> {
    Some(state()).filter(|s| s.status == "available")
}

/// Available and not skipped or snoozed: what the tray and the sidebar pill show.
pub fn to_announce(sh: &Shared) -> Option<UpdateState> {
    let u = available()?;
    let (skipped, until) = {
        let s = sh.settings.lock().unwrap();
        (s.skipped_update.clone(), s.update_snooze_until)
    };
    (u.latest != skipped && crate::util::now_ms() >= until).then_some(u)
}

/// "v1.2.3" or "v1.2.3-beta.4" -> (1, 2, 3, beta number or MAX for a full release).
/// A full release sorts after all of its betas.
pub fn parse_tag(tag: &str) -> Option<(u64, u64, u64, u64)> {
    let t = tag.strip_prefix('v')?;
    let (core, pre) = match t.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (t, None),
    };
    let mut it = core.split('.').map(|x| x.parse::<u64>());
    let (a, b, c) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
    if it.next().is_some() {
        return None;
    }
    let pre = match pre {
        None => u64::MAX,
        Some(p) => p.strip_prefix("beta.")?.parse().ok()?,
    };
    Some((a, b, c, pre))
}

/// Newest release this channel should offer, if it is newer than `current`.
/// `releases`: (tag, name, prerelease, draft, html_url).
pub fn pick(chan: &str, current: &str, releases: &[(String, String, bool, bool, String)]) -> Option<(String, String)> {
    match chan {
        "stable" | "beta" => {
            let cur = parse_tag(current)?;
            releases
                .iter()
                .filter(|r| !r.3)
                .filter_map(|r| parse_tag(&r.0).map(|v| (v, r)))
                .filter(|(v, r)| if chan == "stable" { v.3 == u64::MAX && !r.2 } else { true })
                .filter(|(v, _)| *v > cur)
                .max_by_key(|(v, _)| *v)
                .map(|(_, r)| (r.0.clone(), r.4.clone()))
        }
        "dev" => {
            let cur: u64 = current.rsplit('#').next()?.trim().parse().ok()?;
            let r = releases.iter().find(|r| r.0 == "dev-latest" && !r.3)?;
            // release title: "Liriko dev build #64 (toward 0.4.0)"
            let n: u64 = r.1.split('#').nth(1)?.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
            (n > cur).then(|| (format!("dev build #{n}"), r.4.clone()))
        }
        _ => None,
    }
}

fn set(app: &AppHandle, sh: &Shared, st: UpdateState) {
    let refresh = available().is_some() || st.status == "available";
    *STATE.lock().unwrap() = Some(st.clone());
    let _ = app.emit("update", &st);
    if refresh {
        crate::tray::rebuild(app, sh); // also drops an expired "remind me later"
    }
}

/// Ask GitHub once.
pub async fn check(app: &AppHandle, sh: &Shared) -> UpdateState {
    let version = app.package_info().version.to_string();
    let base = UpdateState { channel: channel().into(), current: current_label(&version), ..Default::default() };
    if channel() == "local" {
        let st = UpdateState { status: "local".into(), ..base };
        set(app, sh, st.clone());
        return st;
    }
    set(app, sh, UpdateState { status: "checking".into(), ..base.clone() });
    let res = sh
        .http
        .get(RELEASES_API)
        .header("User-Agent", "Liriko")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .and_then(|r| r.error_for_status());
    let list: Option<serde_json::Value> = match res {
        Ok(r) => r.json().await.ok(),
        Err(_) => None,
    };
    let now = crate::util::now_ms();
    let Some(serde_json::Value::Array(items)) = list else {
        crate::log::write("UPDATE", "could not reach GitHub releases");
        let st = UpdateState { status: "failed".into(), checked_ms: now, ..base };
        set(app, sh, st.clone());
        return st;
    };
    let releases: Vec<(String, String, bool, bool, String)> = items
        .iter()
        .map(|r| {
            (
                r["tag_name"].as_str().unwrap_or("").to_string(),
                r["name"].as_str().unwrap_or("").to_string(),
                r["prerelease"].as_bool().unwrap_or(false),
                r["draft"].as_bool().unwrap_or(false),
                r["html_url"].as_str().unwrap_or(RELEASES_PAGE).to_string(),
            )
        })
        .collect();
    let st = match pick(channel(), &base.current, &releases) {
        Some((latest, url)) => UpdateState { status: "available".into(), latest, url, checked_ms: now, ..base },
        None => UpdateState { status: "current".into(), checked_ms: now, ..base },
    };
    set(app, sh, st.clone());
    st
}

/// Background: first check shortly after start, then every 12 hours (if enabled).
pub fn run(app: AppHandle, sh: Arc<Shared>) {
    std::thread::sleep(Duration::from_secs(20));
    loop {
        if sh.settings.lock().unwrap().check_updates {
            let (a, s) = (app.clone(), sh.clone());
            tauri::async_runtime::block_on(async move {
                check(&a, &s).await;
            });
        }
        std::thread::sleep(Duration::from_secs(12 * 3600));
    }
}

/// Where this channel's signed update feed lives (written by the release workflow).
pub fn feed_url() -> Option<String> {
    match channel() {
        c @ ("stable" | "beta" | "dev") => {
            Some(format!("https://github.com/dark-cyber37/Liriko/releases/download/update-feed/{c}.json"))
        }
        _ => None,
    }
}

/// Is the feed's version newer than this build? Feed versions: "0.3.1", "0.3.0-beta.3", "0.4.0-dev.80".
/// (Plain semver can't tell betas apart: their installers all say "0.3.0".)
pub fn remote_is_newer(chan: &str, current_label: &str, remote: &str) -> bool {
    match chan {
        "dev" => {
            let num = |s: &str| s.rsplit(|c: char| c == '.' || c == '#').next().and_then(|n| n.trim().parse::<u64>().ok());
            match (remote.contains("-dev."), num(remote), num(current_label)) {
                (true, Some(r), Some(c)) => r > c,
                _ => false,
            }
        }
        _ => match (parse_tag(&format!("v{remote}")), parse_tag(current_label)) {
            (Some(r), Some(c)) => r > c && (chan != "stable" || r.3 == u64::MAX),
            _ => false,
        },
    }
}

/// Download the signed installer from the feed and run it ("passive": small progress window).
/// Liriko closes while the installer runs and starts again afterwards.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let url = feed_url().ok_or("In-app updates are off for your own builds.")?;
    let url = tauri::Url::parse(&url).map_err(|e| e.to_string())?;
    let chan = channel().to_string();
    let current = current_label(&app.package_info().version.to_string());
    let updater = app
        .updater_builder()
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .version_comparator(move |_, release| remote_is_newer(&chan, &current, &release.version.to_string()))
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("Couldn't read the update feed: {e}"))?
        .ok_or("No newer version to install yet. Try the download page.")?;
    crate::log::write("UPDATE", &format!("installing {}", update.version));
    let app2 = app.clone();
    let mut done: u64 = 0;
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                let _ = app2.emit("update_progress", serde_json::json!({ "done": done, "total": total }));
            },
            || {},
        )
        .await
        .map_err(|e| {
            crate::log::write("UPDATE", &format!("install failed: {e}"));
            format!("The update couldn't be installed: {e}")
        })?;
    // Windows: the installer has taken over and Liriko is closing. Elsewhere: restart into the new version.
    app.restart();
}

/// Open a Liriko release page in the browser (only our own GitHub pages).
pub fn open_page(url: &str) -> Result<(), String> {
    if !url.starts_with(RELEASES_PAGE) {
        return Err("not a Liriko release page".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(0x0800_0000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(url).spawn().map_err(|e| e.to_string())?;
    #[cfg(target_os = "linux")]
    crate::linux::system_command("xdg-open").arg(url).spawn().map_err(|e| e.to_string())?;
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    std::process::Command::new("xdg-open").arg(url).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(tag: &str, name: &str, pre: bool) -> (String, String, bool, bool, String) {
        (tag.into(), name.into(), pre, false, format!("{RELEASES_PAGE}/tag/{tag}"))
    }

    #[test]
    fn tags_sort_betas_before_release() {
        assert!(parse_tag("v0.3.0-beta.2") > parse_tag("v0.3.0-beta.1"));
        assert!(parse_tag("v0.3.0") > parse_tag("v0.3.0-beta.9"));
        assert!(parse_tag("v0.10.0") > parse_tag("v0.9.9"));
        assert_eq!(parse_tag("dev-latest"), None);
    }

    #[test]
    fn stable_ignores_betas() {
        let list = vec![rel("v0.4.0-beta.1", "", true), rel("v0.3.1", "", false), rel("dev-latest", "Liriko dev build #80 (toward 0.4.0)", true)];
        assert_eq!(pick("stable", "v0.3.0", &list).map(|x| x.0), Some("v0.3.1".into()));
        assert_eq!(pick("stable", "v0.3.1", &list), None);
    }

    #[test]
    fn beta_sees_newer_beta_and_release() {
        let list = vec![rel("v0.3.0-beta.3", "", true), rel("v0.3.0-beta.2", "", true)];
        assert_eq!(pick("beta", "v0.3.0-beta.2", &list).map(|x| x.0), Some("v0.3.0-beta.3".into()));
        let list = vec![rel("v0.3.0", "", false), rel("v0.3.0-beta.3", "", true)];
        assert_eq!(pick("beta", "v0.3.0-beta.3", &list).map(|x| x.0), Some("v0.3.0".into()));
    }

    #[test]
    fn feed_versions_compare_per_channel() {
        assert!(remote_is_newer("beta", "v0.3.0-beta.2", "0.3.0-beta.3"));
        assert!(remote_is_newer("beta", "v0.3.0-beta.3", "0.3.0"));
        assert!(!remote_is_newer("beta", "v0.3.0", "0.3.0-beta.3"));
        assert!(remote_is_newer("stable", "v0.3.0", "0.3.1"));
        assert!(!remote_is_newer("stable", "v0.3.0", "0.4.0-beta.1"));
        assert!(remote_is_newer("dev", "dev build #79", "0.4.0-dev.80"));
        assert!(!remote_is_newer("dev", "dev build #80", "0.4.0-dev.80"));
    }

    #[test]
    fn dev_compares_build_numbers() {
        let list = vec![rel("dev-latest", "Liriko dev build #80 (toward 0.4.0)", true)];
        assert_eq!(pick("dev", "dev build #79", &list).map(|x| x.0), Some("dev build #80".into()));
        assert_eq!(pick("dev", "dev build #80", &list), None);
    }
}
