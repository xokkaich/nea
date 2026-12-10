@echo off
rem Builds nea.exe on this computer and puts it in the "dist" folder.
rem Needs: rustup (https://rustup.rs), Visual Studio Build Tools with the
rem Windows SDK, and the WebView2 runtime. The first build takes a while.
cd /d "%~dp0"
where cargo >nul 2>nul || (echo Install Rust first: https://rustup.rs & pause & exit /b 1)
cargo build --release || (echo Build failed. & pause & exit /b 1)
if not exist dist mkdir dist
copy /y target\release\nea.exe dist\nea.exe >nul
echo Done: %cd%\dist\nea.exe
pause
