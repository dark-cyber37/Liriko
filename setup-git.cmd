@echo off
cd /d "%~dp0"
where git >nul 2>nul || (echo Git not found. Install it: winget install -e --id Git.Git & pause & exit /b 1)
if not exist .git git init -b main
git add -A
git commit -m "Liriko: floating synced lyrics overlay (Tauri 2)" -m "SMTC now playing, LRCLib + Musixmatch lyrics with richsync karaoke, romanization/translation, hover-hide, mini mode, hotkeys, per-song offsets, settings window." -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git log --oneline -n 3
pause
