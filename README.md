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
  <img alt="Linux: AppImage and deb" src="https://img.shields.io/badge/Linux-AppImage%20%7C%20deb-e0a030">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/dark-cyber37/Liriko?color=8a8f98"></a>
</p>
<p align="center"><b>English</b> · <a href="README.id.md">Bahasa Indonesia</a></p>

> [!TIP]
> **Liriko 0.3.2 runs on Linux**, as an AppImage and a `.deb`. [Install on Linux →](guide/linux.md)
> [Download](https://github.com/dark-cyber37/Liriko/releases/latest) · [Report a bug](https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml) (Settings → Window → **Copy report** helps a lot)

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
   On **Linux**, get the `.deb` or `.AppImage` and follow [Liriko on Linux](guide/linux.md).
2. Play a song in Spotify, Apple Music, YouTube Music, or any app that shows in your system's media controls.
3. The lyrics appear. **Click the tray icon** to hide or show them, **double-click** it for Settings.

**Learn more in the [user guide](guide/README.md)**: placing the lyrics, themes, romaji, fixing timing, and troubleshooting.

## Controls

- **Tray icon:** click to hide or show the lyrics, double-click for Settings, right-click for the menu.
- **Ctrl + point at the lyrics:** a toolbar for timing, text size, next match and layout.
- **Shortcuts** work everywhere, even in games: **Ctrl+Alt+L** hides the lyrics, **Ctrl+Alt+N** tries the next match. [All shortcuts →](guide/using-liriko.md#shortcuts) On Wayland, [set them in your system](guide/linux.md#shortcuts-on-wayland).

## Privacy

Liriko sends the song title and artist to [LRCLib](https://lrclib.net) and Musixmatch to find lyrics, and the lyric lines to Google Translate for romanization and translation. Update checks ask GitHub for the newest version; Discord status (off by default) goes to the Discord app on your PC. Nothing else leaves your computer. Settings and the lyrics cache stay in `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`).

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
Liriko: floating synced lyrics for Windows and Linux, with karaoke fill, romaji and translation.
https://github.com/dark-cyber37/Liriko
```

## Contributing

Development happens on the [`dev`](../../tree/dev) branch, with setup notes and the [roadmap](../../blob/dev/docs/ROADMAP.md).

## License

[MIT](LICENSE)
