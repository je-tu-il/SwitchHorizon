#!/usr/bin/env python3
"""Build the libnx/std launcher and validate the exact ARM64/NRO artifacts."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
from nro_pack import validate_elf, validate_nro


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--release', action='store_true')
    parser.add_argument('--offline', action='store_true')
    parser.add_argument('--toolchain', default='nightly-x86_64-pc-windows-gnu' if os.name == 'nt' else 'nightly')
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    output = (args.output or root / 'target/horizon.nro').resolve()
    if os.name == 'nt':
        shell = shutil.which('pwsh') or shutil.which('powershell')
        command = [shell, '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
                   str(root / 'packaging/switch/build-nro.ps1'), '-Toolchain', args.toolchain,
                   '-OutFile', str(output)]
        if args.release:
            command.append('-Release')
        if args.offline:
            command.append('-Offline')
        subprocess.run(command, cwd=root, check=True)
    else:
        native = root / 'crates/horizon-switch-engine'
        sdk = Path(os.getenv('HORIZON_DEVKITPRO', root / 'target/switch-port-research/sysroot/opt/devkitpro'))
        if not (sdk / 'libnx/lib/libnx.a').is_file():
            parser.error('Current libnx/newlib SDK required; set HORIZON_DEVKITPRO. The legacy nx launcher is not built.')
        target = root / 'packaging/switch/aarch64-horizon-std.json'
        env = dict(os.environ, HORIZON_DEVKITPRO=str(sdk), CARGO_TARGET_DIR=str(root / 'target/switch-engine'))
        if args.offline:
            env['CARGO_NET_OFFLINE'] = 'true'
        flags = ['--release'] if args.release else []
        offline = ['--offline'] if args.offline else []
        subprocess.run(['cargo', f'+{args.toolchain}', 'build', '--locked', *offline,
                        '--target', str(target), '--features', 'launcher', '--bin', 'horizon-switch-launcher', *flags],
                       cwd=native, env=env, check=True)
        binary = root / f'target/switch-engine/aarch64-horizon-std/{"release" if args.release else "debug"}/horizon-switch-launcher'
        validate_elf(binary)
        converter_root = root / 'packaging/switch/nro-tool'
        host_env = dict(env, CARGO_TARGET_DIR=str(converter_root / 'target'))
        subprocess.run(['cargo', '+stable', 'build', '--locked', *offline], cwd=converter_root, env=host_env, check=True)
        nro = Path(str(binary) + '.nro')
        nro.unlink(missing_ok=True)
        subprocess.run([str(converter_root / 'target/debug/horizon-nro-tool'), str(binary), str(nro),
                        str(root / 'packaging/switch/icon.jpg'), 'Horizon Switch - Launcher', '0.3.1'], check=True)
        validate_nro(nro, require_assets=True, require_current_abi=True)
        output.parent.mkdir(parents=True, exist_ok=True)
        if output != nro:
            shutil.copy2(nro, output)
    validate_nro(output, require_assets=True, require_current_abi=True)
    print(f'Current libnx launcher: {output}')


if __name__ == '__main__':
    main()
