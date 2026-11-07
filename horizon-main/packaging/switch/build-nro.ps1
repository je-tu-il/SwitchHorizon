param(
    [switch]$Release,
    [switch]$Offline,
    [string]$OutFile,
    [string]$Toolchain = 'nightly-x86_64-pc-windows-gnu'
)
$ErrorActionPreference = 'Stop'
# All launcher builds use the current libnx/newlib runtime, shared with the game.
# SDK dependencies are already installed; build-engine always builds offline.
$arguments = @{ Launcher = $true; Release = $Release; Toolchain = $Toolchain }
if ($OutFile) { $arguments.OutFile = $OutFile }
& (Join-Path $PSScriptRoot 'build-engine.ps1') @arguments
