# Liriko

Floating, click-through synced lyrics for whatever Windows is playing (Spotify, Apple Music, browsers, foobar…).
One small Tauri 2 app in Rust. No Node server, no .NET helper.

## Features
- Now playing from Windows media controls (SMTC), album art included.
- Lyrics: disk cache → LRCLib → Musixmatch (fallback, and word timings for karaoke).
- **Karaoke stage**: scrolling multi-line layout with countdown dots before lines after a long gap.
- **Word-by-word fill**: words wipe to the accent color using real word timings (Musixmatch richsync / enhanced LRC), otherwise estimated per word.
- Romanization (ja/ko/zh/ru/…) + English translation, per-language exclusions.
- Alignment left / center / right and top / middle / bottom. Fonts: Bahnschrift, Segoe, Sitka, Yu Gothic.
- Click-through overlay that fades when the mouse is over the lyrics.
- **Mini-window mode**: card with cover, title, current + next line. Own size/position.
- Accent color taken from the album art.
- **Per-song timing offset** (saved).
- Move to monitor / position presets, unlock to drag + resize.
- Start with Windows, single instance, settings window, global hotkeys.

## Hotkeys
| Keys | Action |
|---|---|
| Ctrl+Alt+K | Classic / karaoke stage |
| Ctrl+Alt+A | Change alignment |
| Ctrl+Alt+L | Show / hide lyrics |
| Ctrl+Alt+U | Unlock / lock window |
| Ctrl+Alt+M | Mini-window mode |
| Ctrl+Alt+N | Next lyrics match |
| Ctrl+Alt+← / → | Lyrics earlier / later (0.25 s) |
| Ctrl+Alt+0 | Reset timing |

## Code map
| File | Job |
|---|---|
| `src-tauri/src/smtc.rs` | now playing + album art (Windows SMTC) |
| `lyrics.rs` | cache, LRCLib, LRC/enhanced-LRC/richsync parsing, offsets |
| `musixmatch.rs` | Musixmatch desktop API (token, macro.subtitles.get, track.richsync.get) |
| `enrich.rs` | romanization + translation |
| `hover.rs` | click-through + hide on hover |
| `tray.rs` | tray menu |
| `main.rs` | settings logic, commands, hotkeys, single instance, autostart, monitors |
| `ui/lyrics-render.js, lyrics.css` | shared lyric renderer (overlay + settings preview) |
| `ui/index.html, app.js, style.css` | overlay |
| `ui/settings.*` | settings window |

## Build / run
- `install-rust.cmd`: installs MSVC build tools + Rust.
- Dev: `cd src-tauri` then `cargo run`.
- Installer: `build-installer.cmd` (installs tauri-cli once, then `cargo tauri build`; output in `src-tauri\target\release\bundle\nsis`).
- Git: `setup-git.cmd "message"` (commit everything).

## GitHub
- `setup-github.cmd`: installs Git + GitHub CLI if missing, signs you in, creates the private repo `Liriko` and pushes.
- Every push to `main` runs **Build check** (Windows, `cargo build`).
- `release.cmd v0.2.0`: tags the version and pushes it. **Release** workflow builds the installer and publishes a GitHub Release with the `.exe`.

## License
MIT, see `LICENSE`.

Data: `%APPDATA%\dev.fakhrul.liriko\` (`settings.json`, `offsets.json`, `cache\`).
Note: "Start with Windows" registers the exe that is running when you tick it. Tick it from the installed app, not the dev build.
