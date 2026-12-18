# Lyrics & languages

*[Bahasa Indonesia](id/lyrics-and-languages.md)*

[← User guide](README.md)

Everything about finding lyrics, fixing timing, romanization, and translation is in Settings → **Lyrics**.

## Where lyrics come from

By default, Liriko looks up synced lyrics on **LRCLib**. Once a song's lyrics are loaded, they are cached on your PC so they appear right away the next time you play that song.

Liriko also asks **Musixmatch** when LRCLib has no synced lyrics, or for word timing while **Word-by-word fill** is on:

- Gives you more songs and **word-by-word timing** (for the word-by-word fill effect).
- Sends the song title and artist to Musixmatch.
- It is not an official API and may stop working.

In 0.3.2, Musixmatch and Google Translate can't be switched off. From 0.4 on, both are off until you turn them on.

## Wrong or missing lyrics

You can see where the current lyrics came from under **Current source** (or by pointing at the tray icon).

- **Try the next match**: Click **Try next match** in Settings → **Lyrics**, click **Next lyrics** on the toolbar, choose **Wrong lyrics? Next match** in the tray menu, or press **Ctrl+Alt+N**.
- **Search yourself**: In Settings → **Lyrics → Find lyrics**, type the **Artist** and **Song title** and click **Search**. Click **Use** on the version you want — your pick is saved for that song.
  If nothing turns up, try searching with just the song title, or the title in its original language.

## Timing

If the lyrics appear too early or too late for the current song:

- **Nudge by 0.25 s**: Use **−** / **+** in Settings → **Lyrics → Timing**, **Earlier** / **Later** on the toolbar, or **Ctrl+Alt+←** / **→**.
- **Tap sync**: Click **Tap sync** (in Settings or on the toolbar) or press **Ctrl+Alt+T** right as a line starts playing. Liriko lines the song up from that moment.
- **Reset**: Click **Reset** in Settings or press **Ctrl+Alt+0** to go back to `0.00 s`.

Timing changes are saved **per song**, so the next time the track plays it stays in sync.

## Romanization and the Japanese dictionary

Under **Language**:

- **Romanization**: Shows Latin letters for non-Latin scripts.
  Offline romanization works without sending anything online for **Japanese** (kana, plus kanji with the dictionary), **Korean** (Hangul), **Chinese** (pinyin), **Cyrillic**, and **Greek**.
- **Latin letters first** *(also a quick toggle at the top of Settings)*: Shows the romanized line as the main big text and the original script small underneath.

### Japanese dictionary

Kanji can have different readings depending on context, so offline Japanese romaji uses a local dictionary:

- In builds where it is **built in**, it works automatically.
- Otherwise, Settings → **Lyrics → Japanese dictionary** shows a **Download** button (a one-time ~10 MB download). Once installed, you can remove it anytime with **Remove**.

## Translation

Liriko uses **Google Translate** for the English translation and to romanize scripts not handled offline, such as Thai, Arabic, or Devanagari:

- Sends the lyric lines to Google.
- It is not an official API and may stop working.

Two options under **Language** control the translation:

- **English translation**: Turns the translated line on or off.
- **Don't translate**: Skip translation for languages you already understand. Type a language code (for example `en`, `id`, `ms`) and press **Enter** to add it; click the **×** on a chip to remove it.

---

[← Look & Theme](look-and-theme.md) · Next: [Window & more](window-and-more.md) · [Back to the guide](README.md)
