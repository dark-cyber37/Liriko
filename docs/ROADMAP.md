# Liriko roadmap

> Lives on `dev`. Plans, not promises: order and scope can change.
> Effort: **S** days · **M** 1–2 weeks · **L** several weeks · **XL** a release of its own.

## Where we are

**0.2.0** (stable): floating synced lyrics on Windows, karaoke stage + word fill, mini player,
romanization/translation with Latin-first and an offline fallback, lyrics search, saved looks,
editable shortcuts, tap sync, release channels.
**0.3.0 / 0.3.1 / 0.3.2** (stable; 0.3.2 added Linux): Theme tab (background, border, starter themes, share looks), flat Windows 11 settings with light/dark choice,
syllable-based fill, reliable romanization (saved per song) with an offline Japanese dictionary, battery saver, Discord status,
tests in CI, local crash report, and crash-safe settings.
**0.4.0** (stable): opt-in unofficial sources (Musixmatch & Google Translate), Azure Translator with the user's own key,
lookups and translation that retry automatically, auto-update, simpler tray menu,
remix/live & collaboration-aware lyrics matching, instant cached lyrics with background refresh, full user guide (English & Bahasa Indonesia), refreshed brand/tray icons, UI/UX polish, and security/accessibility hardening.
Next on `dev` (**0.5.0**): offline Indian scripts, Azure usage left, taskbar ticker, lyrics library, listening stats, app translations, local lyrics server, and theme gallery.
What is being worked on right now: [HANDOFF.md](HANDOFF.md).

## Goal

Liriko becomes a **public app**: anyone can find it, install it without warnings, and trust it.
Work goes from the easiest feature to the hardest inside each release, and every release ends with a bug sweep.

## Milestones at a glance

| Version | Focus | Features (easy → hard) |
|---|---|---|
| **0.3** ✓ | Polish | Syllable fill · Low-power mode · Discord status · Tests in CI + crash log · Offline Japanese dictionary (pulled forward from 0.7) |
| **0.4** ✓ | Everyday use | Auto-update ✓ · Simpler tray menu ✓ · Opt-in unofficial sources ✓ · User guide (EN + ID) ✓ · Azure Translator (user's own key) ✓ · Refreshed icons & UI/UX polish ✓ |
| **0.5** | Everyday use, part 2 + sharing | Offline Indian scripts · Azure usage left · Taskbar ticker · Lyrics library · Listening stats · App translations · Local lyrics server (OBS + second screen) · Theme gallery |
| **0.6** | Lyrics craft | Local lyrics folder & manual entry · Lyrics editor (line + word tap-sync) · Share fixes to LRCLib · Direct player integrations (exact track metadata) |
| **0.7** | Language | Japanese dictionary → furigana + offline kanji romaji · Word meanings · Learn mode |
| **0.8** | Audio + AI | Audio capture · Auto-fix timing · AI word alignment · Lyrics from audio |
| **1.0** | Public launch | Opt-in unofficial sources · Microsoft Store · winget · privacy page · website + demo |
| any time | Platforms | Linux ✓ (0.3.2, needs testers) · macOS release builds · Android app |

Shared building blocks are built once and reused:
- **Lyrics library** (0.5) → listening stats, quote images, learn mode.
- **Local lyrics server** (0.5) → OBS overlay, second screen, later a phone remote.
- **Local lyrics folder & editor** (0.6) → manual lyrics, editable `.lrc` files, LRCLib sharing, reviewing AI results in 0.8.
- **Japanese dictionary** (0.7) → furigana, kanji romaji offline, word meanings, learn mode.
- **Audio capture + model manager** (0.8) → auto-fix timing, AI alignment, transcription.

## Bug sweep (end of every release)

- [ ] Tests pass in CI (Rust + renderer).
- [ ] Clean install and upgrade on Windows 10 and Windows 11.
- [ ] Two monitors with different scaling, monitor unplugged while running.
- [ ] Fullscreen game/video, sleep and resume, no internet, VPN.
- [ ] Odd songs: no lyrics, instrumental, very long titles, mixed scripts, radio/podcast.
- [ ] Players: Spotify, browser (YouTube Music), Apple Music, foobar2000/MusicBee.
- [ ] CPU and memory after 2 hours; no growth.
- [ ] Settings from the previous version load correctly.
- [ ] Beta for at least a few days, then stable.

---

## 0.3 — Polish

### Syllable-based word fill · S
When a song has no real word timings, words are spread over the line by letter count.
Spread them by **syllables** instead: kana mora, pinyin syllables, Hangul blocks, English vowel groups.
- Where: `ui/lyrics-render.js` (`tokensFor`), syllable counters per script.
- Win: noticeably closer karaoke fill for most songs, no downloads.

### Low-power mode · S
Less work when it isn't needed.
- Pause rendering while hidden, paused or idle; lower frame rate on battery (60 → 30 fps), skip word-fill animation when unplugged if the user wants.
- Setting: Auto (on battery) / Always / Off.

### Discord status · S–M
Show "Listening: Song — Artist" and, optionally, the current lyric line in Discord.
- How: Discord Rich Presence over local IPC (`discord-rich-presence` crate); throttle updates (~15 s).
- Settings: off / song only / song + lyric line.

### Tests in CI + crash log · M
- Rust unit tests already cover romanization; add LRC parsing, candidate ranking, settings migration.
- Renderer tests (`lyrics-render.js`) with Node: token timing, gap detection, stage scrolling.
- Crash log: panics and JS errors written to a local file; **"Copy crash report"** button in Settings. Nothing is sent automatically.

---

## 0.4 — Everyday use

### Auto-update · M ✓ done
Liriko updates itself, following its channel (stable / beta / dev).
- How: Tauri updater plugin; release workflow signs the installer and publishes `latest.json` per channel.
- Needs: an update signing key (kept in GitHub secrets), a "Check for updates" row in Settings.
- Risk: dev builds update often; make "ask before installing" the default.

### Simpler tray menu · S ✓ done
Tray menu trimmed to essential playback controls (18 items → 6): Hide lyrics, Next match, Look ▸ (layout + saved looks), Unlock to move, Settings, Quit. Left-click the icon shows/hides lyrics, double-click opens Settings.

---

## 0.5 — Everyday use, part 2 + sharing

### Offline Indian scripts · S–M
Romanization for Hindi, Telugu and other Indian scripts without going online (today they only get Latin letters from Azure or Google).
- No dictionary or download: these scripts are written as they sound, so a table of letters + a few rules is enough.
- Steps, easiest first: 1) Telugu (letters only) → 2) Hindi/Devanagari (letters + dropping the silent final "a": कमल = *kamal*, नमस्ते = *namaste*) → 3) Tamil, Kannada, Bengali, Punjabi, Malayalam (same rules, new tables).
- Translation still comes from Azure or Google; songs already written in Latin letters ("Hinglish") need nothing.
- Later, optional: Mandarin word splitting so characters with several readings (多音字) read right; pinyin already works offline.

### Azure usage left · S
Show how much of Azure Translator's free 2 million characters a month is left, and say so before it runs out.
- Settings: a small line under the Azure key, for example "about 1.8 million characters left this month".
- One message over the lyrics when little is left (for example at 80% and 95%), each once a month.
- How: every Azure answer says how many characters it cost (`X-metered-usage` header). Liriko adds them up per month on this PC.
- Limits: the key alone can't ask Azure for the real total, so use on another PC or in another app isn't counted. Check which day the free amount starts again.

### Taskbar ticker · M
A slim one-line bar docked just above the taskbar (or at the top of the screen): the current line scrolls through, word fill included.
- A third layout next to Classic and Karaoke stage, with its own size and position memory.
- Later: Windows widget board card, if the widget API allows it for unpackaged apps.

### Lyrics library · M
Liriko remembers what played.
- History of songs with their lyrics (from the cache), searchable by title, artist or a line.
- ★ Favorite lines (shortcut or Ctrl-hover toolbar), list in a Library window.
- **Quote image:** turn a favorite line into a shareable picture using the cover and the current look.
- Stored locally (SQLite); export/import; clear history in Settings.

### Listening stats · M
"Wrapped"-style recap from the library: top songs, artists, languages, hours, longest streak.
- Weekly and yearly view; export as an image.
- Depends on: lyrics library. Local only.

### App translations · M
Liriko's own interface in more languages: Bahasa Indonesia, Japanese first, then community-contributed.
- Strings moved to JSON files per language; Rust (tray, messages) and the web UI share them.
- Language follows Windows, with a choice in Settings.

### Local lyrics server: OBS overlay + second screen · M
A small HTTP + WebSocket server on `127.0.0.1` (LAN optional) that serves the same renderer.
- **OBS overlay:** `http://127.0.0.1:1337/overlay` as a Browser Source, transparent, styled by the active look.
- **Second screen / phone:** `http://<pc-ip>:1337/` on the same Wi-Fi, full-screen karaoke stage; shows a QR code in Settings.
- How: `axum` or `tiny_http` + WebSocket pushing the same `track` / `lyrics` events; reuse `ui/lyrics-render.js`.
- Safety: LAN access is off by default and protected by a short PIN.

### Theme gallery · M
Browse and install looks other people made, right in Settings.
- Builds on **Copy look / Paste look** (0.3): a look is already a small JSON text.
- Gallery = a public GitHub repo of looks with preview images; Settings downloads the index and installs with one click.
- Submissions by pull request, reviewed before listing. Looks hold settings only, never scripts.

---

## 0.6 — Lyrics craft

### Local lyrics folder & manual lyrics entry · S–M
Store and load lyrics as plain `.lrc` / enhanced `.lrc` files in a user-chosen folder on disk (instead of only the internal cache), and allow adding lyrics manually for any song.
- **Editable local files:** Liriko checks the local lyrics folder first, so edits made in any text editor persist and take priority over online sources. Includes a "Save to local folder" action for any loaded song.
- **Manual lyrics entry:** Paste or type lyrics for a playing song (plain or timed `.lrc`) when online sources have no match or the wrong version, and save directly to the local folder.
- **Fallback word-by-word fill:** Line-synced local or manually added lyrics automatically receive Liriko's built-in syllable-based word fill (introduced in 0.3), enhanced with pause/punctuation weighting so untimed words flow naturally without requiring external word timings.

### Built-in lyrics editor · L
A dedicated window for fixing lyrics: play along and tap lines or individual words in, drag line/word timings on a timeline, and edit text.
- Import/export `.lrc` and enhanced LRC (word-level `<mm:ss.xx>` tags); edits save directly to the local lyrics folder.
- Lets users turn plain or manually added lyrics into line-synced or word-synced lyrics by tapping along; later serves as the place to review AI word alignment from 0.8.

### Share fixes to LRCLib · M
Upload corrected synced lyrics so every LRCLib user gets them.
- How: LRCLib's publish API (`/api/request-challenge` → solve the proof-of-work → `/api/publish`).
- Only from the editor, after an explicit "Publish to LRCLib" confirmation; never automatic.
- Depends on: lyrics editor.

### Direct player integrations (exact track metadata) · M–L
Optional direct connections to music players and streaming services for exact title, artist, album, duration, ISRC, and playback position — reducing wrong lyrics matches and sharpening sync beyond OS media controls (SMTC / MPRIS), which remain the zero-setup fallback.
- **Streaming services:** optional Spotify sign-in (Web API with PKCE, refresh token in OS credential storage) and a lightweight browser companion extension for clean YouTube Music / web-player metadata instead of raw page titles.
- **Desktop & local players:** direct metadata and position hooks for players such as foobar2000, MusicBee, VLC, mpv, and Cider (reading exact tags and precise timestamps via local IPC/APIs).
- **Win:** far fewer wrong matches on remixes, collaborations, and non-Latin titles, plus tighter timing. All integrations stay opt-in and respect each service's developer terms.

---

## 0.7 — Language

### Japanese dictionary (shared) · M ✓ done in 0.3
Bundle a morphological analyzer (e.g. `lindera` with IPADIC/UniDic, ~20–50 MB, optional download).
- Gives kanji **readings offline**, so kanji lines get romaji even when Google fails.

### Furigana over kanji · M
Small kana readings above kanji (`<ruby>`), toggle in Settings.
- Depends on: Japanese dictionary. Layout work in the overlay and karaoke stage.

### Word meanings on hover · L
Hold Ctrl and hover a word: reading, romanization and an English meaning.
- Japanese via JMdict (with the dictionary above), Chinese via CC-CEDICT, Korean via a word list; Google as fallback.
- Word splitting for Chinese/Japanese needs the analyzer; space-separated languages are easy.

### Learn mode · L
Learn languages from played songs.
- Save a word or line while it plays (Ctrl-hover → Save); keeps reading, meaning, the line and the song.
- Flashcards with spaced repetition; review in a small window, optionally while the song plays.
- Highlights saved words when they come back in other songs.
- Depends on: lyrics library, word meanings / Japanese dictionary.

---

## 0.8 — Audio + AI (all local, optional download)

### Audio capture + model manager (shared) · M
- Record what Windows plays with WASAPI loopback (`cpal` / `wasapi` crates); nothing leaves the PC.
- Download, update and delete models from Settings; run them with ONNX Runtime (`ort` crate), GPU when available.

### Auto-fix timing · M
Compare when vocals actually start (voice activity on the captured audio) with the lyrics' first lines and set the song's offset automatically. Shown as a suggestion with Undo.

### AI word alignment · XL
Forced alignment: lines up the known lyrics with the vocals for exact word-by-word fill.
- Pipeline: captured audio → vocal separation (Demucs/MDX, optional) → alignment model (MMS / wav2vec2 CTC, 1000+ languages) → word timings cached per song.
- Runs during the first play; better timing from the second play on.
- Keeps the current timing when the model isn't confident (rap, heavy effects, choirs).

### Lyrics from audio · XL
When no source has lyrics: transcribe the vocals locally (Whisper-family model, word timestamps) into synced lyrics, marked "auto-transcribed", editable in the lyrics editor.

---

## 1.0 — Public launch

### Opt-in unofficial sources · S · ✓ pulled forward to 0.4 (DeepL still to do)
Musixmatch (desktop token) and Google Translate are not public APIs and can break or be blocked.
- Public builds start with LRCLib + offline romanization only.
- Settings switch per source, marked "Unofficial, may stop working".
- Official translation choices: Azure Translator with the user's own key ✓ (0.4); DeepL Free with the user's own key; later a local model (0.8 model manager).

### Microsoft Store · M
- Package as MSIX; the Store signs it, so Windows shows no "unknown publisher" warning. Publisher name: **dark-cyber37**.
- Store handles updates; the Store build turns off the built-in updater.
- GitHub releases stay for beta/dev channels.

### winget · S
Submit the GitHub installer to `winget-pkgs` (`winget install Liriko`), updated by the release workflow.

### Privacy page · S
Plain list of what leaves the PC: song title/artist to lyrics sources, lines to translation (when on), nothing else. Linked from Settings and the Store listing.

### Website + demo · M
Landing page (GitHub Pages): demo video, screenshots of looks, download buttons for Store / winget / GitHub.

---

## Platforms (any time)

### macOS release builds · M
The code already supports macOS (Spotify and Music). Missing: reliable builds and trust.
- Build: GitHub's Mac runners, or a Mac using `build-mac.sh`.
- Sign and notarize: Apple Developer account (99 USD/year), so users don't need right-click → Open.

### Linux version · M · released in 0.3.2, needs testers
- Done: MPRIS now playing, overlay on X11 and XWayland, tray, autostart, AppImage + .deb, in-app updates. See `guide/linux.md`.
- Later: global shortcuts through the Wayland portal (GlobalShortcuts), layer-shell overlay for KDE/Sway, smart contrast, ARM and Flatpak builds.

### Android app · L
Floating lyrics on Android phones, sharing the lyrics engine and renderer with the desktop app.
- Reused: Rust lyrics lookup, cache, romanization, Japanese dictionary and translation; the HTML/JS renderer and themes. Tauri 2 can build for Android.
- New, in Kotlin: now playing through a notification listener (needs notification access), a floating overlay service with a WebView ("Display over other apps"), and a notification with controls instead of the tray.
- Not on Android: global hotkeys, hover-hide, smart contrast, the in-app updater (Google Play updates it).
- Steps, easiest first: shared core builds for Android → now playing → full-screen lyrics → floating overlay → Play release.

## Ideas parking lot
Anything new goes here first, then into a milestone.
- Phone remote (play/pause, offset, next match) via the local lyrics server.
- Per-app looks (one look while gaming, another on the desktop).
