# Handoff

> The one place that says where Liriko stands. Read it first, update it after each step: what is done, what is still open.
> Plans for later: [ROADMAP.md](ROADMAP.md). How to build and release: [DEVELOPMENT.md](DEVELOPMENT.md).

Last updated: 2026-12-29, tagging 0.4.0-beta.7.

## Now

| | |
|---|---|
| Stable | 0.3.2 (Windows + Linux) |
| Beta | 0.4.0-beta.7 (29 Dec) |
| `dev` | 0.4.0, beta.7 (ready for final check before 0.4.0 stable) |

## Current target: ship 0.4.0

| # | Step | Done when | Status |
|---|---|---|---|
| 1 | Try Azure with a real key | One Hindi and one Japanese song show an English translation, and the Hindi song shows Latin letters | done (23 Dec) |
| 2 | Release 0.4.0-beta.4 | Build is green, and beta.3 offers and installs it from Settings → Window | done (23 Dec) |
| 3 | Bug sweep on beta.6 | The checklist in ROADMAP.md is ticked after a few days of use | open |
| 4 | Release 0.4.0 | Highlights are in `.github/release-notes/v0.4.0.md`, 0.3.2 offers the update | open |

Only fixes until 0.4.0 is out ([VERSIONING.md](VERSIONING.md)).

**After that:** offline Indian scripts (0.5), Telugu first.

## Done since beta.3

- **Bahasa Indonesia:** README and the whole guide.
- **Lyrics lookup:** a failed request is no longer treated as "not found", and it is tried again by itself. A hand-picked match survives a lookup that was still running. Lyrics saved by 0.3 stay first.
- **New in beta.5, lyrics lookup:** when part of a lookup fails and only untimed lyrics are found, the next play asks again instead of waiting 12 hours.
- **New in beta.5, translation:** when Azure can't be reached and Google refuses, the song on screen keeps trying Azure, and Google again after its pause. Tested with stand-in servers only.
- **New for beta.6, Azure key row:** after a key is saved it is one line ("Key saved. Region: …") with Change and Remove. Problems with the key show in that row, Remove asks first, and a refresh never closes the form while a key is being typed.
- **New for beta.6, four fixes:**
  - The Azure key is never sent on to another server by a redirect; a redirect counts as a refusal.
  - Linux: a failed save of a new Azure key keeps the old one, and the file stays readable by the user only.
  - Nothing is sent for translation while the music is paused. It goes on when the music plays.
  - A failed lookup says "Can't reach the lyrics services. Trying again by itself." in the overlay, Settings and the tray. "No lyrics found" only shows when LRCLib answered.
- **New for beta.6, small fixes from the audit of 24 Dec:**
  - Settings: a click on a row's text switches that setting. Before, it reset the setting to its default. Switches and sliders now have a name for screen readers.
  - Right song: the very same title comes before a closer length, and titles match on whole words ("Hello" no longer finds "Othello").
  - Search says when LRCLib can't be reached, instead of "Nothing found".
  - A failed dictionary download or removal shows the reason.
  - No empty coloured box stays after "No lyrics found" has faded.
  - A broken time tag in public lyrics no longer stops the lookup.
  - Copy report names the settings file without its folder, so it can't show the Windows account name that way.
  - Release builds (dev, beta, stable) run the tests first and use one exact version of the Tauri tool. `main` needs the same workflow file before the next release build (`sync-workflows.cmd`), or GitHub refuses to publish.
- **New for beta.6, polish & remaining audit fixes (25–26 Dec):**
  - Refreshed brand assets: optically balanced app icon, sharper dark/light logos, native transparent Windows 11 tray icons, updated social preview, new album art in `mini.png`, and a Settings/Theme showcase (`settings.png`) in both `README.md` and `README.id.md`.
  - Settings keeps keyboard focus when saved looks, shortcuts, or language chips re-render.
  - Clicking **Use** in Search refuses to save if a different song started playing since the search.
  - Transient Musixmatch network/HTTP errors count as failures instead of freezing as "no lyrics".
  - Release notes drafted in `.github/release-notes/v0.4.0-beta.6.md`.
- **New for beta.7, UI/UX polish (26–29 Dec):**
  - Bottom-left sidebar **Update** pill jumps to Settings → Window → **Updates** instead of opening GitHub.
  - Two-click confirmation before deleting a saved look, **Save look** button directly on the Theme tab, and **Bright bg / Dark bg** toggle on the live preview.
  - Single-row compact overlay toolbar with live offset readout and **Settings** kept visible in Mini player.
  - Modal focus trap + Share backdrop dismiss, `Esc` to lock Move mode, non-overlapping Move banner on top-aligned lyrics, `<mark>` search highlighting in **Find a setting**, narrow-window 2-column quick toggles, and circular color swatches.
  - Release notes in `.github/release-notes/v0.4.0-beta.7.md`.
- **Google Translate:** a refusal pauses it for every song (5, 15, then 60 minutes), Liriko says so, and the song on screen is translated when the pause ends. A whole song goes in one request, and songs that need nothing are not sent.
- **Azure Translator:** official service with the user's own key, off by default, asked before Google. It translates, and gives Latin letters for scripts this PC can't romanize. The key is encrypted on Windows; on Linux it is a plain file only the user can read.

## Known gaps

- **Azure:** tried with a real key on Windows, with Hindi and Japanese. A refusal, a used-up free amount and the switch to Google are tested with a stand-in server only. It uses API v3.0; Microsoft has a newer version with another format (2026-06-06), no end date for v3.0 found.
- **Google:** real Google refused nearly every request on 23 Dec. The 5-minute pause was seen working against it; the translation that follows a pause was only tested with a stand-in, and the real 15 and 60 minute waits were never sat through. A long song in one request has not been answered by real Google yet. The pause is forgotten on restart.
- **Not tried live:** a hand pick surviving a late lookup, 0.3 lyrics staying first, a finished translation after reconnecting.
- **Azure key row:** tested in a browser with made-up keys and stand-in answers, not in the running app and not with a real screen reader.
- **Linux:** the lookup, Google and Azure work was never run there, only built and unit-tested by GitHub. GNOME, KDE and NVIDIA machines still need testers.
- **Going back to 0.3:** it can't read lyrics saved by 0.4 and may overwrite them. This goes in the 0.4.0 release notes.
- **Found in the review for beta.4 (23 Dec), none serious, not fixed:**
  - Azure: when a long song needs two requests and the second fails, the retry sends both again. An answer that comes too late may also count against the free amount.
- **The four fixes for beta.6:** tested with stand-in servers and in a browser, not in the running app. The Linux key save was only run by GitHub's Linux build check, not on a real machine.
- **The small audit fixes for beta.6:** unit tests and a headless browser with stand-in answers only, not the running app or a real screen reader. The new test step in the release build has not run on GitHub yet.
- **Audit of 24 Dec, still open:** after a quick skip, the lookup may use the old song's length (seen in the code only). The rest is minor.
- **Language guess:** Indonesian, Malay and Hindi (in either script) are not recognised offline, so those songs are sent once even when the language is under "Don't translate".

## Decisions

- 22 Dec: lyrics saved by 0.3 stay first after an update; better matches are added after them. Those songs don't get word timings by themselves.
- 23 Dec: Azure with the user's own key is the official way to translate; Google stays as an unofficial fallback.
- 23 Dec: "Azure usage left" moves to 0.5.
- 23 Dec: Azure key row collapses to one line after a key is saved, in beta.6.
- 23 Dec: unfinished 0.4 features move to 0.5 instead of holding the release.
