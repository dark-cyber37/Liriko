# Developing Liriko

> This file only exists on the `dev` branch.

## Branches

| Branch | Purpose |
|---|---|
| `dev` | Day-to-day work. New features land here first. Has these developer docs. CI builds every push. |
| `main` | Stable. Only tested changes merged from `dev`. Version tags (`v0.2.0`) on `main` build the installers and publish a GitHub Release. |

Flow: work on `dev` → CI is green and you've tried it → merge `dev` into `main` (without the dev-only files: `docs/`, `CONTRIBUTING.md`) → tag `main`.

## How features are built

One feature at a time, in small steps:

1. **Pick one target feature** from the [roadmap](ROADMAP.md).
2. **Split it into steps**, ordered easiest → hardest. Each step works on its own and can be tested by itself.
3. **Build one step → test it → commit.** Only then start the next step.

No step adds several unrelated things at once. The current target and its steps are listed below; update the list as steps finish.

### Current target: User guide (0.3)

Markdown pages in `guide/` (kept on `main` by promote), written for the version on this branch; linked from the README.

| # | Step | Size | Status |
|---|---|---|---|
| 1 | Guide home + Getting started; README: 0.3 features, link to the guide | S | done |
| 2 | Using Liriko: tray, Ctrl-hover toolbar, all shortcuts | S | built, reviewing |
| 3 | Look & Theme | S | |
| 4 | Lyrics & languages: sources, wrong lyrics, timing, romaji, dictionary, translation | M | |
| 5 | Window & more (monitors, fullscreen, updates, Discord, battery) + Troubleshooting | M | |
| 6 | Screenshots on each page | S | |

### Done: Linux version (0.3.2 and 0.4)
MPRIS now playing, X11 overlay (XWayland on Wayland), tray over D-Bus, command-line actions for Wayland shortcuts, AppImage + .deb with in-app updates. Left: try it on real GNOME, KDE and NVIDIA machines.

### Done: Simpler tray menu (0.4)
18 → 6 items, layout as one choice, click hides/shows lyrics, double-click opens Settings.

### Done: Auto-update (0.4)
Update notice, skip / remind later, signed update feed, one-click install. Left: the full install test on a dev build; the Microsoft Store build turns the updater off (with the Store work).

## Releases

**Workflow changes go to `main` too.** GitHub won't let the workflow's token create a release for a commit whose `.github/workflows/` differ from the default branch (`main`): it fails with 403 "Resource not accessible by integration". After editing workflows or `.github/scripts` on `dev`, run `scripts\sync-workflows.cmd` (copies them to `main` and pushes).

**In-app update feed.** With the secrets `TAURI_SIGNING_PRIVATE_KEY` (+ `_PASSWORD`) set, every release build signs its installer (`.exe.sig`) and updates `stable.json` / `beta.json` / `dev.json` in the pre-release `update-feed` (`.github/scripts/update-feed.py`). A new stable also replaces `beta.json` when it is newer, so beta testers move on to it. Without the secrets, releases still build, just without the feed.

What the numbers mean and when to bump which: [VERSIONING.md](VERSIONING.md).

One workflow (`.github/workflows/release.yml`) builds Windows (`.exe`, NSIS) and Linux (`.AppImage` + `.deb`, x86_64, on Ubuntu 22.04 so older systems can run them) for three channels. macOS builds are switched off for now (GitHub's Mac runners kept failing); the macOS code stays in the app. To switch them back on, add this to the build matrix in `release.yml` and `ci.yml`, and set `PLATFORMS=windows,linux,macos` for the notes:

```yaml
          - os: macos-latest
            rust-targets: "aarch64-apple-darwin,x86_64-apple-darwin"
            args: "--target universal-apple-darwin --bundles app,dmg"
            files: src-tauri/target/universal-apple-darwin/release/bundle/dmg/*.dmg
```

Channels:

| Channel | Trigger | GitHub release | Files |
|---|---|---|---|
| dev | every push to `dev` | pre-release `dev-latest`, replaced each time, notes = commits since the last stable tag | `Liriko_dev-<run>_…` |
| beta | tag `vX.Y.Z-beta.N` (on `dev`) | pre-release | `Liriko_X.Y.Z-beta.N_…` |
| stable | tag `vX.Y.Z` (must be on `main`) | release marked Latest | `Liriko_X.Y.Z_…` |

The installer version is always the plain `X.Y.Z` (Windows installers need that). For dev builds it comes from `src-tauri/tauri.conf.json` on `dev`, which should be the *next* version. Bump it after each stable release.

Release text comes from `.github/scripts/release-notes.sh`: channel intro, download table with direct links, first-start help per system, and the commits since the previous release. For a stable or beta, write highlights in `.github/release-notes/<tag>.md` before tagging; they go at the top.

Builds get `LIRIKO_CHANNEL` and `LIRIKO_BUILD` at compile time; the settings window shows them (`app_info` command). Your own `cargo run` builds show as "Local build".

## Requirements

- Rust (stable), via [rustup](https://rustup.rs)
- **Windows:** Visual Studio Build Tools with "Desktop development with C++"; WebView2 (built into Windows 11)
- **Linux:** `sudo apt install build-essential libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev` (names differ on other distributions)
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- Optional, to build installers: `cargo install tauri-cli --version "^2" --locked`

## Run

```sh
cd src-tauri
cargo run
```

The UI in `ui/` is plain HTML/CSS/JS, no build step.

## Build installers

```sh
cargo tauri build --bundles nsis                                  # Windows
cargo tauri build --bundles appimage,deb                          # Linux
cargo tauri build --target universal-apple-darwin --bundles app,dmg # macOS (rustup target add aarch64-apple-darwin x86_64-apple-darwin)
```

## Code map

| Path | Job |
|---|---|
| `src-tauri/src/main.rs` | setup, settings logic, commands for the UI |
| `state.rs` | settings, shared state, defaults (presets, hotkeys) |
| `playback.rs` | platform-independent "now playing" publishing |
| `smtc.rs` | Windows now playing (System Media Transport Controls) + album art |
| `nowplaying_linux.rs` | Linux now playing (MPRIS over D-Bus) + album art |
| `linux.rs` | Linux only: X11 pointer / fullscreen queries, session setup, autostart, battery |
| `nowplaying_mac.rs` | macOS now playing (Spotify / Music via AppleScript) |
| `lyrics.rs` | cache, LRCLib, Musixmatch fallback, LRC / enhanced LRC / richsync parsing, offsets, search |
| `musixmatch.rs` | Musixmatch desktop API |
| `enrich.rs` | romanization + translation: picks the service, Google requests, waits after a refusal |
| `azure.rs` | Azure Translator with the user's own key, and the key file (`azure.key`, encrypted on Windows) |
| `lang.rs` | guesses a song's language offline, to skip needless Google requests |
| `hover.rs` | click-through, hide on hover, Ctrl toolbar, snap after drag, fullscreen check |
| `screen.rs` | work area, snapping, position presets, fullscreen detection |
| `contrast.rs` | Windows only: brightness behind the lyrics ("smart contrast") |
| `hotkeys.rs` | editable global shortcuts |
| `tray.rs` | tray / menu bar menu |
| `ui/lyrics-render.js`, `ui/lyrics.css` | shared lyric renderer (overlay + settings preview) |
| `ui/index.html`, `app.js`, `style.css` | the overlay |
| `ui/settings.*` | settings window |

## Platform notes

- macOS has no public system-wide Now Playing API for third-party apps, so Liriko asks Spotify and Music directly. `Info.plist` holds the permission text and hides the Dock icon.
- Smart contrast is Windows-only, fullscreen hide is Windows and Linux; the settings window hides them elsewhere (`data-os`).
- Linux always runs on X11 (XWayland on a Wayland desktop): Wayland has no way to place a window or keep it on top. `LIRIKO_GDK_BACKEND=wayland` overrides this for experiments.
- Linux creates the overlay hidden and shows it in setup: GNOME otherwise adds a title bar's height to the window each time its size is restored. Read its geometry with `rect_of`, never `outer_size`.
- `liriko --toggle` and friends go through the single-instance callback (`run_option`). They use the same action names as the shortcuts; a test keeps both lists in step.
- Transparent windows on macOS need `macOSPrivateApi` (set in `tauri.conf.json`). That rules out the Mac App Store, which is fine for direct downloads.
