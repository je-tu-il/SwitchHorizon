# PowerShell script to build Horizon NSP package
param (
    [string]$OutFile = "horizon-main/target/horizon.nsp"
)

$ErrorActionPreference = "Stop"

Write-Host "=== Packaging Horizon for Nintendo Switch (NSP) ===" -ForegroundColor Cyan

# Step 1: Ensure NRO is built
if (-not (Test-Path "horizon-main/target/horizon.nro")) {
    Write-Host "Building NRO first..." -ForegroundColor Yellow
    & cargo run --manifest-path horizon-main/Cargo.toml -p xtask -- package-nro horizon-main/target/horizon.nro
}

# Step 2: Run nsp_pack.py
$ScriptPath = Join-Path $PSScriptRoot "nsp_pack.py"
python $ScriptPath --nro horizon-main/target/horizon.nro --output $OutFile

Write-Host "NSP packaging complete: $OutFile" -ForegroundColor Green
