<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/liriko-logo-dark.svg">
    <img alt="Liriko" src="assets/brand/liriko-logo-light.svg" width="420">
  </picture>
</p>

# Liriko

Floating, click-through synced lyrics for the song you're playing, on **Windows**. (macOS support is in the code; ready-made Mac downloads come later.)

- Lyrics float over everything and never block your clicks. They fade when your mouse is over them.
- Word-by-word karaoke fill, a scrolling karaoke stage, or a small mini player with the album cover.
- Romanization and English translation, with an option to show **Latin letters first** for scripts you can't read.
- Fix timing with one key (tap sync), pick other lyrics, or search for them yourself.

## Download

Get the latest version from **[Releases](../../releases/latest)**:

| System | File | First start |
|---|---|---|
| Windows 10/11 | `Liriko_x.y.z_x64-setup.exe` | Run the installer. If SmartScreen warns, choose *More info → Run anyway*. |

### Release channels

| Channel | Where | For |
|---|---|---|
| **Stable** | [Latest release](../../releases/latest) | everyone |
| **Beta** | pre-releases named `vX.Y.Z-beta.N` | trying new features early |
| **Dev build** | the [`dev-latest`](../../releases/tag/dev-latest) pre-release, rebuilt on every change | testing; may break |

Settings shows which channel and build you're running, at the bottom of the sidebar.

## What it can follow

- **Windows:** anything that shows in the Windows media controls: Spotify, Apple Music, YouTube Music and other players, and browsers.
- **macOS** (build it yourself for now): Spotify and Apple Music. The first time, macOS asks if Liriko may control them. Choose *OK*.

## Use

Liriko lives in the tray (Windows) or the menu bar (macOS). Everything is in that menu and in **Settings**.

- **Ctrl + mouse over the lyrics** opens a small toolbar: timing, text size, next lyrics, layout.
- **Unlock window** to drag and resize the lyrics. They snap to the screen edges.

### Shortcuts

Change them in Settings → Shortcuts. On macOS, Ctrl is Control and Alt is Option.

| Keys | Action |
|---|---|
| Ctrl+Alt+L | Show or hide lyrics |
| Ctrl+Alt+K | Classic or karaoke stage |
| Ctrl+Alt+M | Mini player |
| Ctrl+Alt+U | Unlock or lock the window |
| Ctrl+Alt+N | Next lyrics match |
| Ctrl+Alt+T | Tap sync: press right as a line starts |
| Ctrl+Alt+← / → | Lyrics earlier / later by 0.25 s |
| Ctrl+Alt+0 | Reset timing for this song |
| Ctrl+Alt+A | Change alignment |

## Where lyrics and translations come from

Liriko looks up lyrics on [LRCLib](https://lrclib.net) first, then Musixmatch. Romanization and translation use Google Translate. Song titles are sent to these services; nothing else leaves your computer. Lyrics remain the property of their owners.

Settings and the lyrics cache are stored locally:
- Windows: `%APPDATA%\app.liriko\`
- macOS: `~/Library/Application Support/app.liriko/`

## Development

Day-to-day work happens on the [`dev`](../../tree/dev) branch, which also has the developer docs. What's planned next: [roadmap](../../blob/dev/docs/ROADMAP.md). `main` only gets tested changes, and releases are built from it.

## License

MIT, see [LICENSE](LICENSE).
