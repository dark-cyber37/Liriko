# Troubleshooting

*[Bahasa Indonesia](id/troubleshooting.md)*

[← User guide](README.md) · On Linux, also see [Liriko on Linux](linux.md)

## No lyrics appear

1. **Check the Windows media box**: Press a volume key on your keyboard. If your player doesn't appear in the Windows media controls box, Liriko can't see what's playing.
2. **Check if lyrics are hidden**: Click the tray icon, press **Ctrl+Alt+L**, or check **Lyrics shown** at the top of Settings.
3. **Fullscreen app on the same screen**: If **Hide during fullscreen apps** is on (Settings → **Window**), Liriko hides while a fullscreen game or video is in front on that monitor.
4. **Song not found**: Point at the tray icon (or check Settings → **Lyrics → Current source**) to see if Liriko found anything.
   - Try **Search yourself** in Settings → **Lyrics** (try searching with just the song title, or the title in its original language).
   - Turn on **Musixmatch** under Settings → **Lyrics → Online sources** for a wider catalog.

## Wrong lyrics or timing

- **Wrong match**: Press **Ctrl+Alt+N**, click **Next lyrics** on the toolbar, or use **Search yourself** in Settings → **Lyrics** and click **Use** on the right version.
- **Too early or too late**: Hold **Ctrl** and point at the lyrics, then use **Earlier** / **Later** or **Tap sync** (or press **Ctrl+Alt+T** right as a line starts). Changes are saved per song.

## Wrong or missing romaji / translation

- **Japanese kanji showing wrong or missing romaji**: Open Settings → **Lyrics → Japanese dictionary**. If a **Download** button is shown, download the dictionary (~10 MB) so kanji readings work offline.
- **Other scripts (Thai, Arabic, Devanagari, etc.) or no translation**: Turn on **Google Translate** under Settings → **Lyrics → Online sources**, then make sure **English translation** is on.
- **Unofficial sources stopped working**: Both **Musixmatch** and **Google Translate** are unofficial APIs and can occasionally be rate-limited or stop working. You can turn them off anytime in Settings → **Lyrics → Online sources** and use LRCLib + offline romanization.

## Liriko doesn't show in screenshots or recordings

Turn off **Smart contrast** under Settings → **Window → When to step aside**. While Smart contrast is enabled, Liriko hides its overlay from screen capture.

## Windows SmartScreen warning

When running the installer, Windows may show *"Windows protected your PC"*. Liriko is new and not yet code-signed, so Windows doesn't recognize it yet. Click **More info → Run anyway** to continue.

## Resetting settings

- Next to any setting you've changed, click **↺** to put its default back.
- To reset shortcuts, go to Settings → **Shortcuts → Reset all shortcuts**.
- All settings, saved looks, and cached lyrics are stored in `%APPDATA%\app.liriko\` (Linux: `~/.local/share/app.liriko/`).

## Sending a bug report

1. Open Settings → **Window → Help** and click **Copy report** (this copies recent local error logs to your clipboard; nothing is sent automatically).
2. Open a [bug report on GitHub](https://github.com/dark-cyber37/Liriko/issues/new?template=bug_report.yml), describe what happened, and paste the report.

---

[← Window & more](window-and-more.md) · [Back to the guide](README.md)
