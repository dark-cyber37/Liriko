@echo off
setlocal
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 goto :norust

cargo tauri --version >nul 2>nul
if not errorlevel 1 goto :build
echo Installing Tauri CLI - one time, takes a few minutes...
cargo install tauri-cli --version "^2" --locked
if errorlevel 1 goto :fail

:build
cargo tauri build
if errorlevel 1 goto :fail
echo.
echo Installer:
dir /b "src-tauri\target\release\bundle\nsis\*.exe"
explorer "src-tauri\target\release\bundle\nsis"
pause
exit /b 0

:norust
echo Rust not found. Run install-rust.cmd first.
pause
exit /b 1

:fail
echo.
echo Build failed - copy the error above.
pause
exit /b 1
