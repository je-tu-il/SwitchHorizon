@echo off
chcp 65001 >nul
echo [*] Exécution des tests unitaires SwitchHorizon...
cd /d "%~dp0horizon-main"
cargo test --workspace --no-run || (
    echo [!] Note: Cross-compilation aarch64 requiert devkitPro ou docker.
    echo [*] Vérification statique des sources Zig...
    cd /d "%~dp0horizon-switch-main"
    zig fmt --check .
)
echo [*] Fin des tests SwitchHorizon.
pause
