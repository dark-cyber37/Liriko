@echo off
cd /d "%~dp0"
where git >nul 2>nul || (echo Git not found. Install it: winget install -e --id Git.Git & pause & exit /b 1)
if not exist .git git init -b main
git add -A
set "MSG=%~1"
if "%MSG%"=="" set "MSG=Update Liriko"
git commit -m "%MSG%" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>" -m "Claude-Session: https://claude.ai/code/session_01W2ahr5z8sCd1to1a28aenv"
git log --oneline -n 3
pause
