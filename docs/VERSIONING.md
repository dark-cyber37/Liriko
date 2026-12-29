# Versions

Liriko uses `MAJOR.MINOR.PATCH` ([Semantic Versioning](https://semver.org)), tagged as `vX.Y.Z`.

## What each number means

| Change | Example | Means | Contains | Comes from |
|---|---|---|---|---|
| **Patch** | `v0.3.0 → v0.3.1` | Fixes for the release you have | Bug fixes, crash fixes, lyrics-source fixes, wording and translation fixes, small visual polish | `main` (hotfix) |
| **Minor** | `v0.3.x → v0.4.0` | A roadmap milestone is done | New features, new settings, UI changes, settings migrations | `dev` → `main` |
| **Major** | `v0.x → v1.0.0` | Public launch | Microsoft Store, opt-in unofficial sources, privacy page; settings stay compatible from here on | `dev` → `main` |

Rules of thumb:
- **A patch never adds a feature or a setting.** If it needs a new row in Settings, it waits for the next minor.
- **A patch never breaks saved settings, looks or the lyrics cache.** Updating from `0.3.0` to `0.3.4` is always safe.
- **One minor = one roadmap milestone** ([roadmap](ROADMAP.md)). Unfinished items move to the next minor instead of holding the release.
- **Before `1.0`**, a minor may change how something works (and migrates old settings). **From `1.0` on**, breaking changes need a new major.

## Pre-releases

| Tag | Meaning |
|---|---|
| `dev-latest` | Every push to `dev`. Newest code, may break. |
| `vX.Y.Z-beta.N` | Feature-complete candidate for the next minor (`v0.4.0-beta.1`, `-beta.2`, …). Only fixes between betas. |
| `vX.Y.Z` | Stable. Same code as the last beta, plus any last fixes. |

Patches usually skip beta. A risky patch can get one (`v0.3.2-beta.1`).

## How a release happens

**Minor (new features):**
1. Finish the milestone on `dev`; `tauri.conf.json` on `dev` already says the target (e.g. `0.4.0`).
2. Write highlights in `.github/release-notes/v0.4.0.md`.
3. `beta.cmd v0.4.0-beta.1` → test with the bug sweep in the roadmap → more betas if needed.
4. `promote.cmd` (merge `dev` into `main`) → `release.cmd v0.4.0`. `dev` moves on to `0.5.0`.

**Patch (fix for the released version):**
1. Make the fix in the `main` folder only (no unreleased features ride along).
2. `commit.cmd "Fix …" main` → `release.cmd v0.4.1`.
3. `sync-dev.cmd` brings the fix back into `dev` (merges `main` into `dev`).

## Where the version lives

- The tag (`vX.Y.Z`) decides the release; the release workflow builds installers with that number.
- `src-tauri/tauri.conf.json` on `dev` holds the *next* minor, so dev builds show what they're heading toward. `release.cmd` bumps it.
- Settings → bottom of the sidebar shows the version, channel and build you're running.
