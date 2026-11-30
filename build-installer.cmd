@echo off
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Rust not found. Run install-rust.cmd first. & pause & exit /b 1)
cargo tauri --version >nul 2>nul || (
  echo Installing Tauri CLI (one time, a few minutes)...
  cargo install tauri-cli --version "^2" --locked || (pause & exit /b 1)
)
cargo tauri build || (pause & exit /b 1)
echo.
echo Installer:
dir /b "src-tauri\target\release\bundle\nsis\*.exe"
explorer "src-tauri\target\release\bundle\nsis"
pause
