# Liriko roadmap

> Lives on `dev`. Plans, not promises: order and scope can change.
> Effort: **S** days · **M** 1–2 weeks · **L** several weeks · **XL** a release of its own.

## Where we are

**0.2.0** (stable): floating synced lyrics on Windows, karaoke stage + word fill, mini player,
romanization/translation with Latin-first and an offline fallback, lyrics search, saved looks,
editable shortcuts, tap sync, release channels.

## Milestones at a glance

| Version | Theme | Features |
|---|---|---|
| **0.3** | Polish and sharing | Syllable-based fill · Auto-update · Discord status · Local lyrics server (OBS overlay + second screen) |
| **0.4** | Lyrics craft | Lyrics editor · Share fixes to LRCLib · Spotify account link |
| **0.5** | Language | Japanese dictionary → furigana + offline kanji romaji · Word meanings on hover |
| **0.6** | Audio + AI | Audio capture · Auto-fix timing · AI word alignment · Lyrics from audio |
| any time | Platforms and community | macOS release builds · Linux version · Theme gallery |

Shared building blocks are built once and reused:
- **Local lyrics server** (0.3) → OBS overlay, second screen, later a phone remote.
- **Lyrics editor** (0.4) → LRCLib sharing, reviewing AI results in 0.6.
- **Japanese dictionary** (0.5) → furigana, kanji romaji offline, word meanings.
- **Audio capture + model manager** (0.6) → auto-fix timing, AI alignment, transcription.

---

## 0.3 — Polish and sharing

### Syllable-based word fill · S
When a song has no real word timings, words are spread over the line by letter count.
Spread them by **syllables** instead: kana mora, pinyin syllables, Hangul blocks, English vowel groups.
- Where: `ui/lyrics-render.js` (`tokensFor`), syllable counters per script.
- Win: noticeably closer karaoke fill for most songs, no downloads.

### Auto-update · M
Liriko updates itself, following its channel (stable / beta / dev).
- How: Tauri updater plugin; release workflow signs the installer and publishes `latest.json` per channel.
- Needs: an update signing key (kept in GitHub secrets), a "Check for updates" row in Settings.
- Risk: dev builds update often; make "ask before installing" the default.

### Discord status · S–M
Show "Listening: Song — Artist" and, optionally, the current lyric line in Discord.
- How: Discord Rich Presence over local IPC (`discord-rich-presence` crate); throttle updates (~15 s).
- Settings: off / song only / song + lyric line.

### Local lyrics server: OBS overlay + second screen · M
A small HTTP + WebSocket server on `127.0.0.1` (LAN optional) that serves the same renderer.
- **OBS overlay:** `http://127.0.0.1:1337/overlay` as a Browser Source, transparent, styled by the active look.
- **Second screen / phone:** `http://<pc-ip>:1337/` on the same Wi-Fi, full-screen karaoke stage; shows a QR code in Settings.
- How: `axum` or `tiny_http` + WebSocket pushing the same `track` / `lyrics` events; reuse `ui/lyrics-render.js`.
- Safety: LAN access is off by default and protected by a short PIN.

---

## 0.4 — Lyrics craft

### Built-in lyrics editor · L
A window to fix lyrics yourself: play along and tap lines in, drag line/word timings on a timeline, edit text.
- Import/export `.lrc` and enhanced LRC (word tags); edits are saved to the song's cache.
- Shares the timing logic with tap sync; later the place to review AI alignment.

### Share fixes to LRCLib · M
Upload corrected synced lyrics so every LRCLib user gets them.
- How: LRCLib's publish API (`/api/request-challenge` → solve the proof-of-work → `/api/publish`).
- Only from the editor, after an explicit "Publish to LRCLib" confirmation; never automatic.
- Depends on: lyrics editor.

### Spotify account link · M
Optional sign-in with Spotify for the exact track ID, duration and position.
- Win: far fewer wrong lyrics matches (exact title/artist/ISRC), sharper timing than Windows media controls.
- How: Spotify Web API with PKCE login (no secret in the app), refresh token stored in Windows Credential Manager.
- Note: Spotify's developer terms apply; keep it optional.

---

## 0.5 — Language

### Japanese dictionary (shared) · M
Bundle a morphological analyzer (e.g. `lindera` with IPADIC/UniDic, ~20–50 MB, optional download).
- Gives kanji **readings offline**, so kanji lines get romaji even when Google fails.

### Furigana over kanji · M
Small kana readings above kanji (`<ruby>`), toggle in Settings.
- Depends on: Japanese dictionary. Layout work in the overlay and karaoke stage.

### Word meanings on hover · L
Hold Ctrl and hover a word: reading, romanization and an English meaning.
- Japanese via JMdict (with the dictionary above), Chinese via CC-CEDICT, Korean via a word list; Google as fallback.
- Word splitting for Chinese/Japanese needs the analyzer; space-separated languages are easy.

---

## 0.6 — Audio + AI (all local, optional download)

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

## Platforms and community

### macOS release builds · M
The code already supports macOS (Spotify and Music). Missing: reliable builds and trust.
- Build: GitHub's Mac runners, or a Mac using `build-mac.sh`.
- Sign and notarize: Apple Developer account (99 USD/year), so users don't need right-click → Open.

### Linux version · M
- Now playing via **MPRIS** over D-Bus (`mpris` crate): Spotify, browsers, most players.
- Transparent click-through windows depend on the compositor (works on most X11 and KDE; GNOME Wayland is limited).
- Ship AppImage and .deb from the release workflow.

### Theme gallery · L
Looks become shareable files (JSON + optional CSS) with a preview, installable from a gallery page.
- Safety: custom CSS only, no scripts; themes run in the same sandboxed overlay.
- Later: submit themes through a GitHub repo, listed in Settings.

---

## Ideas parking lot
Anything new goes here first, then into a milestone.
