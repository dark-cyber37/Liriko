# Lyrics & languages

*[Bahasa Indonesia](id/lyrics-and-languages.md)*

[← User guide](README.md)

Everything about finding lyrics, fixing timing, romanization, and translation is in Settings → **Lyrics**.

## Where lyrics come from

By default, Liriko looks up synced lyrics on **LRCLib**. Once a song's lyrics are loaded, they are cached on your PC so they appear right away the next time you play that song.

You can also turn on **Musixmatch** under **Online sources**:

- Gives you more songs and **word-by-word timing** (for the word-by-word fill effect).
- Sends the song title and artist to Musixmatch.
- Marked **Unofficial** because it is not an official API and may stop working.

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

To translate lyrics into English, turn on **Google Translate** under **Online sources**:

- Sends the lyric lines to Google for **English translation** and romanization (including scripts not handled offline, such as Thai, Arabic, or Devanagari).
- Marked **Unofficial** because it is not an official API and may stop working.

### Azure Translator (your own key)

Google sometimes refuses requests for hours. **Azure Translator** is an official Microsoft service with a free plan of 2 million characters a month, far more than most people listen to.

1. Sign in to the [Azure portal](https://portal.azure.com) and create a **Translator** resource with the pricing tier **Free F0**.
2. Open the resource, then **Keys and Endpoint**. Copy **KEY 1** and the **Location/Region**.
3. In Liriko, turn on **Azure Translator** under **Online sources**, paste both and press **Save**. Liriko checks the key with one tiny translation.

- Liriko asks Azure first. **Google Translate** is only asked when it is on too and Azure couldn't answer.
- The key is saved only on your PC, encrypted on Windows. **Change** replaces it (paste the key again to change only the region), **Remove** deletes it.

Once **Google Translate** or **Azure Translator** is on, two extra options appear under **Language**:

- **English translation**: Turns the translated line on or off.
- **Don't translate**: Skip translation for languages you already understand. Type a language code (for example `en`, `id`, `ms`) and press **Enter** to add it; click the **×** on a chip to remove it.

---

[← Look & Theme](look-and-theme.md) · Next: [Window & more](window-and-more.md) · [Back to the guide](README.md)
