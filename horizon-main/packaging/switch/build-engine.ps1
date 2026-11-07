param([switch]$Check, [switch]$Release, [switch]$RuntimeProbe, [switch]$Launcher,
    [string]$OutFile, [string]$Toolchain = 'nightly-x86_64-pc-windows-gnu')
$ErrorActionPreference = 'Stop'
if ($RuntimeProbe -and $Launcher) { throw 'Choisir le lanceur ou le test du moteur.' }
$projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$devkitRoot = $env:HORIZON_DEVKITPRO
if (-not $devkitRoot) { $devkitRoot = Join-Path $projectRoot 'target/switch-port-research/sysroot/opt/devkitpro' }
$zigCompiler = Join-Path $projectRoot 'target/switch-port-research/toolchains/zig-x86_64-windows-0.15.2/zig.exe'
if (-not (Test-Path -LiteralPath $zigCompiler)) { throw "Compilateur Zig introuvable : $zigCompiler" }
$nativeSysroot = (Join-Path $devkitRoot 'devkitA64/aarch64-none-elf').Replace('\','/')
$env:HORIZON_DEVKITPRO = $devkitRoot
$env:CC_aarch64_horizon_std = "$zigCompiler cc"
$env:AR_aarch64_horizon_std = "$zigCompiler ar"
$env:CFLAGS_aarch64_horizon_std = "--target=aarch64-freestanding-none --sysroot=$nativeSysroot -isystem $nativeSysroot/include -ffreestanding -fPIE"
$env:ZIG_GLOBAL_CACHE_DIR = (Join-Path $projectRoot '../.zig-cache')
$env:ZIG_LOCAL_CACHE_DIR = (Join-Path $projectRoot '../.zig-local-cache')
$env:CARGO_NET_OFFLINE = 'true'
$target = (Join-Path $PSScriptRoot 'aarch64-horizon-std.json')
$arguments = @("+$Toolchain")
if ($Check) { $arguments += 'check' } else { $arguments += 'build' }
$arguments += @('--offline','-Zjson-target-spec','--target',$target)
if ($Launcher) { $arguments += @('--features','launcher','--bin','horizon-switch-launcher') }
elseif ($RuntimeProbe) { $arguments += @('--bin','horizon-runtime-probe') }
else { $arguments += @('--features','game','--bin','horizon-engine') }
if ($Release) { $arguments += '--release' }
Push-Location (Join-Path $projectRoot 'crates/horizon-switch-engine')
try {
    & cargo @arguments
    if ($LASTEXITCODE -ne 0) { throw "Compilation interrompue ($LASTEXITCODE)." }
    if (-not $Check) {
        $profile = if ($Release) { 'release' } else { 'debug' }
        $binaryName = if ($Launcher) { 'horizon-switch-launcher' } elseif ($RuntimeProbe) { 'horizon-runtime-probe' } else { 'horizon-engine' }
        $binary = Join-Path $projectRoot "target/switch-engine/aarch64-horizon-std/$profile/$binaryName"
        $nro = "$binary.nro"
        if (Test-Path -LiteralPath $nro) { Remove-Item -LiteralPath $nro }
        # Convert this exact binary without asking cargo-nx to rebuild other bins.
        $converterRoot = Join-Path $PSScriptRoot 'nro-tool'
        Push-Location $converterRoot
        try {
            & cargo +stable-x86_64-pc-windows-gnu build --offline --locked
            if ($LASTEXITCODE -ne 0) { throw 'Construction du convertisseur NRO interrompue.' }
        } finally { Pop-Location }
        $converter = Join-Path $converterRoot 'target/debug/horizon-nro-tool.exe'
        $name = if ($Launcher) { 'Horizon Switch - Launcher' } elseif ($RuntimeProbe) { 'Horizon Engine - Runtime Test' } else { 'Horizon Minecraft - Switch' }
        $version = if ($Launcher) { '0.3.1' } elseif ($RuntimeProbe) { '0.1.1' } else { '0.1.5' }
        & $converter $binary $nro (Join-Path $PSScriptRoot 'icon.jpg') $name $version
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $nro)) { throw 'Generation du NRO interrompue.' }
        $bytes = [IO.File]::ReadAllBytes($nro)
        if ($bytes.Length -lt 128 -or [Text.Encoding]::ASCII.GetString($bytes,16,4) -ne 'NRO0') { throw 'NRO invalide.' }
        $module = [BitConverter]::ToUInt32($bytes,4)
        $image = [BitConverter]::ToUInt32($bytes,24)
        if ($module -gt $bytes.Length-4 -or $image -gt $bytes.Length-4 -or [Text.Encoding]::ASCII.GetString($bytes,$module,4) -ne 'MOD0' -or [Text.Encoding]::ASCII.GetString($bytes,$image,4) -ne 'ASET') { throw 'Sections Switch manquantes.' }
        if ($module -gt $image-0x3C -or [Text.Encoding]::ASCII.GetString($bytes,$module+0x34,4) -ne 'LNY2' -or [BitConverter]::ToUInt32($bytes,$module+0x38) -ne 1) { throw 'Runtime libnx avec ABI actuelle absent.' }
        if (-not $OutFile) { $OutFile = Join-Path $projectRoot $(if ($Launcher) { 'target/horizon.nro' } else { "target/$binaryName.nro" }) }
        $OutFile = [IO.Path]::GetFullPath($OutFile)
        [IO.Directory]::CreateDirectory((Split-Path -Parent $OutFile)) | Out-Null
        Copy-Item -LiteralPath $nro -Destination $OutFile -Force
        Write-Host "NRO genere : $nro"
    }
} finally { Pop-Location }
