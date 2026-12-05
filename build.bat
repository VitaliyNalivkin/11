@echo off
chcp 65001 >nul
cd /d "%~dp0"
where cargo >nul 2>nul
if errorlevel 1 (
  echo Rust ne ustanovlen. Otkryvayu rustup.rs - ustanovite, perezapustite terminal i zapustite build.bat snova.
  start https://rustup.rs
  pause
  exit /b 1
)
cargo build --release
if errorlevel 1 ( pause & exit /b 1 )
copy /y target\release\jarvis.exe JARVIS.exe >nul
echo.
echo Gotovo: JARVIS.exe
pause
