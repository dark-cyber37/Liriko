@echo off
setlocal
cd /d "%~dp0"
set "TAG=%~1"
if "%TAG%"=="" set /p TAG=Version tag, for example v0.2.0: 
if "%TAG%"=="" exit /b 1
git push
git tag -a %TAG% -m "Liriko %TAG%"
if errorlevel 1 goto :fail
git push origin %TAG%
if errorlevel 1 goto :fail
echo.
echo GitHub is building the installer now. Watching the run...
gh run watch --exit-status
gh release view %TAG% --web
pause
exit /b 0
:fail
echo Tag push failed - copy the error above.
pause
exit /b 1
