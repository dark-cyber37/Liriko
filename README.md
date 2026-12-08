<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/liriko-logo-dark.svg">
    <img alt="Liriko" src="assets/brand/liriko-logo-light.svg" width="360">
  </picture>
</p>

<p align="center"><b>Synced lyrics that float over your desktop.</b><br>
Sing along, read along, and understand songs in any language.</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/dark-cyber37/Liriko?label=download&color=2ec4a6"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3a7bd5">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/dark-cyber37/Liriko?color=8a8f98"></a>
</p>

> [!TIP]
> **Liriko 0.3 beta is out:** custom themes, Discord status, battery saver and offline Japanese romaji.
> [Download the beta](https://github.com/dark-cyber37/Liriko/releases/tag/v0.3.0-beta.2) · [Report a bug](https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml) (Settings → Window → **Copy report** helps a lot)

<p align="center"><img alt="Japanese lyrics filling word by word, with romaji and an English translation underneath" src="assets/screenshots/hero.png"></p>

## Features

- **Always on top, never in the way.** Clicks pass straight through, and the lyrics fade while your mouse is over them.
- **Karaoke fill.** Words light up as they are sung.
- **Three layouts.** Current and next line, a scrolling karaoke stage, or a mini player with the album cover.
- **Read any language.** Romanization and English translation under each line, or put the Latin letters first. Japanese kanji can be read offline.
- **Fix it in one key.** Nudge timing, tap along to sync, try another match, or search lyrics yourself.
- **Make it yours.** Fonts, colors, a background and border behind the lyrics, and looks you can save and share.
- **Plays well with the rest.** Discord "Listening to" status, a battery saver, and update notices.

| Karaoke stage | Mini player | Latin letters first |
|---|---|---|
| <img alt="Karaoke stage" src="assets/screenshots/stage.png"> | <img alt="Mini player" src="assets/screenshots/mini.png"> | <img alt="Romaji as the main line" src="assets/screenshots/latin.png"> |

## Get started

1. Download `Liriko_x.y.z_x64-setup.exe` from **[the latest release](../../releases/latest)** and run it.
   If Windows SmartScreen appears, choose *More info → Run anyway*.
2. Play a song in Spotify, Apple Music, YouTube Music, or any app that shows in the Windows media controls.
3. The lyrics appear. **Click the tray icon** to hide or show them, **double-click** it for Settings.

**Learn more in the [user guide](guide/README.md)**: placing the lyrics, themes, romaji, fixing timing, and troubleshooting.

## Controls

- **Ctrl + hover** over the lyrics shows a toolbar: timing, text size, next match, layout.
- **Unlock** (tray menu or Ctrl+Alt+U) to drag and resize. The window snaps to screen edges.

| Keys | Action |
|---|---|
| Ctrl+Alt+L | Show or hide lyrics |
| Ctrl+Alt+K | Switch to or from the karaoke stage |
| Ctrl+Alt+M | Mini player |
| Ctrl+Alt+U | Unlock or lock the window |
| Ctrl+Alt+N | Next lyrics match |
| Ctrl+Alt+T | Tap sync: press as a line starts |
| Ctrl+Alt+← / → | Lyrics 0.25 s earlier / later |
| Ctrl+Alt+0 | Reset timing for this song |
| Ctrl+Alt+A | Change alignment |

All shortcuts can be changed in Settings → Shortcuts.

## Privacy

Liriko sends the song title and artist to [LRCLib](https://lrclib.net) and Musixmatch to find lyrics, and the lyric lines to Google Translate for romanization and translation. Update checks ask GitHub for the newest version; Discord status (off by default) goes to the Discord app on your PC. Nothing else leaves your computer. Settings and the lyrics cache stay in `%APPDATA%\app.liriko\`.

Lyrics belong to their respective owners.

## Release channels

| Channel | Where | For |
|---|---|---|
| **Stable** | [Latest release](../../releases/latest) | everyone |
| **Beta** | pre-releases named `vX.Y.Z-beta.N` | trying new features early |
| **Dev** | the [`dev-latest`](../../releases/tag/dev-latest) pre-release | testing; may break |

## Spread the word

Know someone who sings along to songs they can't read? Send them this:

```text
Liriko: floating synced lyrics for Windows, with karaoke fill, romaji and translation.
https://github.com/dark-cyber37/Liriko
```

## Contributing

Development happens on the [`dev`](../../tree/dev) branch, with setup notes and the [roadmap](../../blob/dev/docs/ROADMAP.md).

## License

[MIT](LICENSE)
