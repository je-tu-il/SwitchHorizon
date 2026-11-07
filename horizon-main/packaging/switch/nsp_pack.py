#!/usr/bin/env python3
"""
Nintendo Switch NSP packager for Horizon.

Supports:
1. Full encrypted installable Forwarder NSP generation (via nton / hacbrewpack)
   when prod.keys is present in ~/.switch/prod.keys or current directory.
2. Direct PFS0 container creation (.nsp format) for homebrew loaders and DBI.
"""

import argparse
import io
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

PFS0_MAGIC = b'PFS0'

def get_keys_path() -> Path | None:
    """Find prod.keys in standard locations."""
    candidates = [
        Path.cwd() / "prod.keys",
        Path.cwd() / "keys.dat",
        Path.home() / ".switch" / "prod.keys",
        Path.home() / ".switch" / "keys.dat",
    ]
    for p in candidates:
        if p.is_file() and p.stat().st_size > 0:
            return p
    return None

def build_pfs0(files: list[tuple[str, bytes]]) -> bytes:
    """
    Construct a standard Nintendo Switch PFS0 (Partition File System 0) container.
    files: list of (filename, file_bytes)
    """
    num_files = len(files)
    
    # Calculate string table
    string_table = bytearray()
    name_offsets = []
    for name, _ in files:
        name_offsets.append(len(string_table))
        string_table.extend(name.encode('utf-8') + b'\x00')
    
    # Align string table to 0x20 bytes
    str_len = len(string_table)
    aligned_str_len = (str_len + 0x1F) & ~0x1F
    string_table.extend(b'\x00' * (aligned_str_len - str_len))
    
    header_size = 0x10 + (num_files * 0x18) + aligned_str_len
    
    # File entries
    file_entries = bytearray()
    current_data_offset = 0
    aligned_file_data = bytearray()
    
    for (name, data), name_off in zip(files, name_offsets):
        data_size = len(data)
        file_entries.extend(struct.pack('<QQII', current_data_offset, data_size, name_off, 0))
        
        # Append data aligned to 0x20
        aligned_data_len = (data_size + 0x1F) & ~0x1F
        aligned_file_data.extend(data)
        if aligned_data_len > data_size:
            aligned_file_data.extend(b'\x00' * (aligned_data_len - data_size))
        current_data_offset += aligned_data_len
        
    header = bytearray(0x10)
    header[0:4] = PFS0_MAGIC
    struct.pack_into('<I', header, 0x04, num_files)
    struct.pack_into('<I', header, 0x08, aligned_str_len)
    struct.pack_into('<I', header, 0x0C, 0)
    
    return bytes(header) + bytes(file_entries) + bytes(string_table) + bytes(aligned_file_data)

def main():
    parser = argparse.ArgumentParser(description="Package Horizon into a Nintendo Switch NSP.")
    parser.add_argument("--nro", default="horizon-main/target/horizon.nro", help="Path to input .nro file")
    parser.add_argument("--app-json", default="horizon-main/packaging/switch/app.json", help="Path to app.json")
    parser.add_argument("--icon", default="horizon-main/packaging/switch/icon.jpg", help="Path to 256x256 icon.jpg")
    parser.add_argument("--output", default="horizon-main/target/horizon.nsp", help="Output .nsp file path")
    parser.add_argument("--sdmc-path", default="/switch/horizon/horizon.nro", help="Target path on Switch SD card")
    parser.add_argument("--keys", default=None, help="Path to prod.keys (optional)")
    args = parser.parse_args()

    # Load app metadata
    title = "Horizon"
    author = "Horizon Team"
    version = "0.1.0"
    title_id = "0100484F52495A00"
    
    if os.path.exists(args.app_json):
        with open(args.app_json, 'r', encoding='utf-8') as f:
            meta = json.load(f)
            title = meta.get("title", title)
            author = meta.get("author", author)
            version = meta.get("version", version)
            title_id = meta.get("title_id", title_id)

    keys_file = Path(args.keys) if args.keys else get_keys_path()

    print(f"Packaging NSP for '{title}' v{version} (TitleID: {title_id})...")

    # If keys are present, we can use nton to build a fully encrypted, standard installable forwarder NSP
    if keys_file and keys_file.is_file():
        print(f"Found prod.keys at: {keys_file}")
        cmd = [
            sys.executable, "-m", "nton", "build",
            args.nro,
            "-n", title,
            "-p", author,
            "-v", version,
            "--id", title_id,
            "--sdmc", args.sdmc_path,
        ]
        if args.icon and os.path.exists(args.icon):
            cmd.extend(["-i", args.icon])

        print("Executing nton forwarder builder...")
        env = os.environ.copy()
        # Ensure prod.keys in working dir or switch home
        res = subprocess.run(cmd, env=env)
        if res.returncode == 0:
            print(f"Successfully generated forwarder NSP!")
            return

    # Fallback / standalone PFS0 NSP archive generator
    print("Notice: No prod.keys found (required for proprietary Nintendo NCA encryption).")
    print("Generating standard PFS0 container (.nsp) containing the NRO and metadata bundle...")
    
    files_to_pack = []
    
    if os.path.exists(args.nro):
        with open(args.nro, 'rb') as f:
            files_to_pack.append(("horizon.nro", f.read()))
            
    if os.path.exists(args.icon):
        with open(args.icon, 'rb') as f:
            files_to_pack.append(("icon.jpg", f.read()))

    if os.path.exists(args.app_json):
        with open(args.app_json, 'rb') as f:
            files_to_pack.append(("app.json", f.read()))

    # Build PFS0 NSP
    nsp_bytes = build_pfs0(files_to_pack)
    os.makedirs(os.path.dirname(os.path.abspath(args.output)), exist_ok=True)
    with open(args.output, 'wb') as f:
        f.write(nsp_bytes)

    print(f"Packaged PFS0 NSP successfully -> {args.output} ({len(nsp_bytes)} bytes)")
    print("\n[NOTE FOR INSTALLABLE HOME MENU NSP]:")
    print("To install directly onto the Switch HOME Menu (via DBI / Goldleaf / Tinfoil):")
    print("1. Dump your console keys using Lockpick_RCM to 'sdmc:/switch/prod.keys'.")
    print(f"2. Place 'prod.keys' in '{Path.home() / '.switch' / 'prod.keys'}' or '{Path.cwd()}'.")
    print(f"3. Run: python packaging/switch/nsp_pack.py")

if __name__ == "__main__":
    main()
