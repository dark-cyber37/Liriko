<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/liriko-logo-dark.svg">
    <img alt="Liriko" src="assets/brand/liriko-logo-light.svg" width="360">
  </picture>
</p>

<p align="center">
  <b>Synced lyrics that float over your desktop — click-through, customizable, and effortless.</b><br>
  Works automatically with Spotify, Apple Music, YouTube Music, and any browser.
</p>

<p align="center">
  <a href="../../releases/latest"><img alt="Download" src="https://img.shields.io/github/v/release/dark-cyber37/Liriko?label=download&color=2ec4a6"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-3a7bd5">
  <img alt="Linux: AppImage and deb" src="https://img.shields.io/badge/Linux-AppImage%20%7C%20deb-e0a030">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/dark-cyber37/Liriko?color=8a8f98"></a>
</p>
<p align="center"><b>English</b> · <a href="README.id.md">Bahasa Indonesia</a></p>

<p align="center">
  <a href="../../releases/latest"><b>Download</b></a> ·
  <a href="guide/README.md"><b>User Guide</b></a> ·
  <a href="../../blob/dev/docs/ROADMAP.md"><b>Roadmap</b></a> ·
  <a href="https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml"><b>Report a Bug</b></a>
</p>

> [!TIP]
> **0.3.2 is out** (now on Linux too) and **0.4.0-beta.7** is live to test (in-app updates, opt-in online sources, Azure Translator with your own key, automatic retries after a network drop, smarter remix & collab matching, and refreshed UI/icons).
> [Download latest](https://github.com/dark-cyber37/Liriko/releases/latest) · [Try 0.4 beta](https://github.com/dark-cyber37/Liriko/releases)

<p align="center">
  <img alt="Liriko karaoke stage floating over a Windows desktop" src="assets/screenshots/demo.gif">
</p>

## Why Liriko?

- **Never gets in your way.** Always on top with full click-through — clicks pass straight to your game or app, and lyrics fade while your mouse is over them.
- **Sing along in any language.** Word-by-word karaoke fill, offline romanization (including an offline Japanese kanji dictionary), **Latin letters first** mode, and optional English translation.
- **Make it your own.** Switch between **Classic**, **Karaoke stage**, and **Mini player** layouts. Customize fonts, colors, glass/gradient/album-art backgrounds, and neon borders — then **Copy / Paste look** to share styles with friends.
- **Fix anything in one key.** Nudge timing, tap along to sync (`Ctrl+Alt+T`, on Linux `Ctrl+Alt+Y`), switch to the next lyrics match (`Ctrl+Alt+N`), or search LRCLib yourself.
- **Built for daily use.** Discord *"Listening to"* status, automatic battery saver, fullscreen hiding, and smart contrast.

<table>
  <tr>
    <td align="center" width="50%">
      <img alt="Japanese lyrics filling word by word, with romaji and an English translation underneath" src="assets/screenshots/hero.png"><br>
      <b>Word fill + romaji + translation</b><br>
      <sub>Follow along in any language</sub>
    </td>
    <td align="center" width="50%">
      <img alt="Karaoke stage" src="assets/screenshots/stage.png"><br>
      <b>Karaoke stage</b><br>
      <sub>Scroll through the whole song</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img alt="Mini player" src="assets/screenshots/mini.png"><br>
      <b>Mini player</b><br>
      <sub>Compact card with album art</sub>
    </td>
    <td align="center" width="50%">
      <img alt="Romaji as the main line" src="assets/screenshots/latin.png"><br>
      <b>Latin letters first</b><br>
      <sub>Sing along without reading kanji or hangul</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img alt="Liriko Settings — Theme tab with live preview" src="assets/screenshots/settings.png"><br>
  <b>Custom themes &amp; live preview</b> — pick a starting point, tweak backgrounds and borders, and share looks as JSON.
</p>

## Get started in 30 seconds

1. **Download & run** `Liriko_x.y.z_x64-setup.exe` from **[the latest release](../../releases/latest)**.
   *(New & unsigned app: if Windows SmartScreen appears, click **More info → Run anyway**.)*
   **Linux** (new in 0.3.2): get the `.AppImage` or `.deb` and see [Install on Linux](guide/linux.md).
2. **Play a song** in Spotify, Apple Music, YouTube Music, or any player that shows in your system's media controls.
3. **Enjoy.** Liriko lives in your system tray — **click** the icon to hide/show lyrics, **double-click** for Settings.

Read the **[User Guide](guide/README.md)** for layouts, themes, romaji, timing, and troubleshooting.

## Quick controls

| Action | How |
|---|---|
| **Show / hide lyrics** | Click the tray icon or press `Ctrl+Alt+L` |
| **Lyrics toolbar** *(timing, size, layout)* | Hold `Ctrl` and point at the lyrics |
| **Next lyrics match** | `Ctrl+Alt+N` or tray menu |
| **Tap sync** | `Ctrl+Alt+T` right as a line starts |
| **Move & resize** | `Ctrl+Alt+U` (unlock, drag, click **Lock**) |
| **Open Settings** | Double-click the tray icon |

See [all shortcuts →](guide/using-liriko.md#shortcuts)

<details>
<summary><b>Privacy &amp; what leaves your PC</b></summary>

- Liriko sends only the song title and artist to [LRCLib](https://lrclib.net) to fetch lyrics.
- **Musixmatch** and **Google Translate** are **off by default** and clearly marked *Unofficial* in Settings → Lyrics → Online sources. Romanization works offline without them.
- **Azure Translator** is also off by default. With your own key, it sends the lyric lines to Microsoft. The key is saved only on your PC, encrypted on Windows.
- Update checks ask GitHub for the newest version; Discord status (off by default) talks only to the local Discord desktop app.
- Settings, saved looks, and cached lyrics stay on your PC in `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`). Lyrics belong to their respective owners.

</details>

<details>
<summary><b>Release channels</b></summary>

| Channel | Where | Best for |
|---|---|---|
| **Stable** | [Latest release](../../releases/latest) | Everyday use |
| **Beta** | Pre-releases named `vX.Y.Z-beta.N` | Trying new features early |
| **Dev** | [`dev-latest`](../../releases/tag/dev-latest) | Testing bleeding-edge builds |

</details>

## Spread the word & contribute

If Liriko makes listening to music better, **give the repo a ⭐** or share it with someone who sings along to songs in another language:

```text
Liriko: floating synced lyrics for Windows and Linux, with karaoke fill, romaji and translation.
https://github.com/dark-cyber37/Liriko
```

Want to help shape what's next? Check the **[roadmap](../../blob/dev/docs/ROADMAP.md)**, open an issue, or contribute on the [`dev`](../../tree/dev) branch.

---

[MIT License](LICENSE)
