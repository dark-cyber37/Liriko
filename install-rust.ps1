# Installs what Liriko needs to build: MSVC C++ Build Tools + Rust (rustup, stable-msvc).
$ErrorActionPreference = "Stop"
function Has($cmd) { [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }

if (-not (Has winget)) {
  Write-Host "winget not found. Install 'App Installer' from Microsoft Store, then run this again." -ForegroundColor Red
  pause; exit 1
}

# 1) MSVC build tools (C++ linker + Windows SDK)
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$hasVC = $false
if (Test-Path $vswhere) {
  $hasVC = [bool](& $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
}
if ($hasVC) {
  Write-Host "[ok] MSVC C++ build tools already installed" -ForegroundColor Green
} else {
  Write-Host "[..] Installing Visual Studio 2022 Build Tools (C++), ~2-4 GB, takes a while..." -ForegroundColor Cyan
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements `
    --override "--passive --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
}

# 2) Rust
if (Has rustup) {
  Write-Host "[ok] rustup already installed, updating" -ForegroundColor Green
  rustup update
} else {
  Write-Host "[..] Installing Rust (rustup)..." -ForegroundColor Cyan
  winget install --id Rustlang.Rustup -e --accept-package-agreements --accept-source-agreements
  $env:Path += ";$env:USERPROFILE\.cargo\bin"
}
rustup default stable-msvc

Write-Host ""
rustc --version
cargo --version
Write-Host ""
Write-Host "Done. Open a NEW terminal, then:" -ForegroundColor Green
Write-Host "  cd E:\Liriko\src-tauri"
Write-Host "  cargo run"
pause
