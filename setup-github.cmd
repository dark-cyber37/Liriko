@echo off
setlocal
cd /d "%~dp0"

where git >nul 2>nul
if errorlevel 1 (
  echo Installing Git...
  winget install -e --id Git.Git --accept-package-agreements --accept-source-agreements
  echo Close this window, open a new terminal, and run setup-github.cmd again.
  pause
  exit /b 0
)

where gh >nul 2>nul
if errorlevel 1 (
  echo Installing GitHub CLI...
  winget install -e --id GitHub.cli --accept-package-agreements --accept-source-agreements
  echo Close this window, open a new terminal, and run setup-github.cmd again.
  pause
  exit /b 0
)

gh auth status >nul 2>nul
if errorlevel 1 (
  echo Sign in to GitHub - a browser window opens.
  gh auth login --hostname github.com --git-protocol https --web
  if errorlevel 1 goto :fail
)
gh auth setup-git

if not exist .git git init -b main
git add -A
git diff --cached --quiet
if errorlevel 1 git commit -m "Add GitHub setup, CI, release workflow and MIT license" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>" -m "Claude-Session: https://claude.ai/code/session_01W2ahr5z8sCd1to1a28aenv"

git remote get-url origin >nul 2>nul
if errorlevel 1 (
  echo Creating private repo Liriko on GitHub...
  gh repo create Liriko --private --source . --remote origin --description "Floating synced lyrics for Windows" --push
  if errorlevel 1 goto :fail
) else (
  git push -u origin HEAD
  if errorlevel 1 goto :fail
)

echo.
gh repo view --web
echo Done. Your code is on GitHub.
pause
exit /b 0

:fail
echo.
echo Something went wrong - copy the error above.
pause
exit /b 1
