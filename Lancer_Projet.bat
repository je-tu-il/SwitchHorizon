@echo off
chcp 65001 >nul
echo ========================================================
echo     SwitchHorizon - Outils de Build & Inspection
echo ========================================================
echo.
echo 1. Lire la documentation de passation
echo 2. Compiler le lanceur (Zig)
echo 3. Compiler le moteur (Rust ARM64)
echo 4. Quitter
echo.
set /p choice="Votre choix [1-4] : "

if "%choice%"=="1" (
    notepad PASSATION_SWITCH_HORIZON.md
    exit /b 0
)
if "%choice%"=="2" (
    cd /d "%~dp0horizon-switch-main"
    zig build -Doptimize=ReleaseFast
    pause
    exit /b 0
)
if "%choice%"=="3" (
    cd /d "%~dp0horizon-main"
    cargo build --release --target aarch64-unknown-none
    pause
    exit /b 0
)
exit /b 0
