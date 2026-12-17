#!/usr/bin/env bash
# Writes the GitHub release text to stdout.
# usage: release-notes.sh <channel: stable|beta|dev> <tag> <label> [owner/repo]
#   label = the part used in file names: 0.3.0, 0.3.0-beta.1, dev-42
set -euo pipefail
channel=$1; tag=$2; label=$3
repo=${4:-${GITHUB_REPOSITORY:-dark-cyber37/Liriko}}

# what this release is built from
ref=HEAD
if [[ "$channel" != dev ]] && git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then ref="refs/tags/$tag"; fi
sha=$(git rev-parse --short "$ref^{commit}")

# the release we compare with
case $channel in
  stable) prev=$(git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude '*-*' "$ref^" 2>/dev/null || true) ;;
  beta)   prev=$(git describe --tags --abbrev=0 --match 'v[0-9]*' "$ref^" 2>/dev/null || true) ;;
  *)      prev=$(git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude '*-*' "$ref" 2>/dev/null || true) ;;
esac

win="Liriko_${label}_x64-setup.exe"
mac="Liriko_${label}_universal.dmg"
appimage="Liriko_${label}_amd64.AppImage"
deb="Liriko_${label}_amd64.deb"
dl="https://github.com/$repo/releases/download/$tag"

case $channel in
  stable) intro="**Stable release.** Recommended for everyone." ;;
  beta)   intro="**Beta.** New features that are nearly ready. Things may still change; please report anything odd." ;;
  *)      intro="**Dev build** of the latest work on \`dev\` (commit \`$sha\`). Newest features first, may be unstable. Replaced by every new push." ;;
esac

echo "$intro"
echo

# optional hand-written highlights: .github/release-notes/<tag>.md
# (taken from the release's own commit, or from the working copy when added later)
if [[ "$channel" != dev ]]; then
  if git cat-file -e "$ref:.github/release-notes/$tag.md" 2>/dev/null; then
    highlights=$(git show "$ref:.github/release-notes/$tag.md")
  elif [[ -f ".github/release-notes/$tag.md" ]]; then
    highlights=$(cat ".github/release-notes/$tag.md")
  else
    highlights=""
  fi
  if [[ -n "$highlights" ]]; then
    echo "## Highlights"
    echo
    echo "$highlights"
    echo
  fi
fi

# Platforms we ship (PLATFORMS="windows", "windows,linux", ...), and which installers
# actually made it (DIST = folder with the built files; unset = assume all)
PLATFORMS="${PLATFORMS:-windows}"
ships() { [[ ",$PLATFORMS," == *",$1,"* ]]; }
has() { [[ -z "${DIST:-}" || -f "$DIST/$1" ]]; }
missing=()
echo "## Download"
echo
echo "| System | File |"
echo "|---|---|"
if ships windows; then
  if has "$win"; then echo "| Windows 10 / 11 (64-bit) | [\`$win\`]($dl/$win) |"; else missing+=("Windows"); fi
fi
if ships linux; then
  if has "$appimage"; then echo "| Linux, most distributions (64-bit) | [\`$appimage\`]($dl/$appimage) |"; else missing+=("Linux AppImage"); fi
  if has "$deb"; then echo "| Ubuntu 22.04+, Debian 12+, Mint 21+ | [\`$deb\`]($dl/$deb) |"; else missing+=("Linux .deb"); fi
fi
if ships macos; then
  if has "$mac"; then echo "| macOS 11+ (Apple Silicon and Intel) | [\`$mac\`]($dl/$mac) |"; else missing+=("macOS"); fi
fi
if (( ${#missing[@]} )); then
  echo
  echo "> The ${missing[*]} build didn't finish this time (GitHub's build machines were busy). Use the previous build, or try the next one."
fi
echo

echo "## First start"
echo
if ships windows; then
  echo "- **Windows:** run the installer. If SmartScreen warns, choose *More info → Run anyway* (Liriko isn't code-signed yet). Liriko starts in the tray, next to the clock."
fi
if ships linux; then
  echo "- **Linux, .deb:** \`sudo apt install ./$deb\`, then start Liriko from the app menu."
  echo "- **Linux, AppImage:** \`chmod +x $appimage\`, then run it. No tray icon (GNOME without the AppIndicator extension)? Start Liriko again to open Settings. On Wayland, shortcuts are set in your system's keyboard settings; Settings → Shortcuts lists the commands."
fi
if ships macos; then
  echo "- **macOS:** open the \`.dmg\` and drag Liriko to Applications. The first time, right-click Liriko and choose *Open* (it isn't notarized yet). Liriko lives in the menu bar. When macOS asks whether Liriko may control Spotify or Music, choose *OK*; that's how it sees what's playing."
fi
echo "- Play a song, and hold **Ctrl** over the lyrics for the toolbar. Everything else is in Settings."
echo

if [[ -n "$prev" ]]; then echo "## Changes since $prev"; else echo "## Changes"; fi
echo
changes=$(git log --no-merges --format='- %s' ${prev:+$prev..}"$ref" | grep -vE '^- (Start [0-9.]+ on dev|Merge )' | head -80 || true)
if [[ -n "$changes" ]]; then echo "$changes"; else echo "- Rebuild, no code changes."; fi
echo
if [[ -n "$prev" ]]; then
  to=$([[ "$channel" == dev ]] && git rev-parse "$ref" || echo "$tag")
  echo "**Full changelog:** https://github.com/$repo/compare/$prev...$to"
fi
