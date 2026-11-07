#!/usr/bin/env python3
"""Validate real Switch artifacts; never wrap desktop bytes in an NRO header."""
import argparse
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile


def validate_elf(path):
    with Path(path).open("rb") as stream:
        header = stream.read(64)
    if len(header) != 64 or header[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", header, 18)[0] != 183:
        raise ValueError("Expected an AArch64 ELF, not a Windows/Linux desktop executable")


def validate_nro(path, require_assets=False, require_current_abi=False):
    path = Path(path)
    with path.open("rb") as stream:
        header = stream.read(0x80)
        if len(header) < 0x80 or header[0x10:0x14] != b"NRO0":
            raise ValueError("Missing NRO0 header")
        word = lambda offset: struct.unpack_from("<I", header, offset)[0]
        image_size = word(0x18)
        text, ro, data = (struct.unpack_from("<II", header, offset) for offset in (0x20, 0x28, 0x30))
        if (image_size > path.stat().st_size or text[0] != 0 or text[1] < 0x80
                or text[1] != ro[0] or ro[0] + ro[1] != data[0]
                or data[0] + data[1] != image_size or any(n % 4096 for s in (text, ro, data) for n in s)
                or word(0) & 0xfc000000 != 0x14000000):
            raise ValueError("Invalid NRO segment layout or AArch64 entry point")
        stream.seek(word(4))
        if stream.read(4) != b"MOD0":
            raise ValueError("Missing Switch MOD0 module header")
        if require_current_abi:
            # libnx's real CRT0 carries this MOD0 extension after LNY0 and LNY1.
            # Never add a compatibility badge to a runtime that lacks the fix.
            stream.seek(word(4) + 0x34)
            if stream.read(8) != b"LNY2\x01\x00\x00\x00":
                raise ValueError("Missing current libnx ABI revision 1 runtime declaration")
        if require_assets:
            stream.seek(image_size)
            aset = stream.read(0x38)
            if len(aset) != 0x38 or aset[:4] != b"ASET":
                raise ValueError("Missing launcher icon and application metadata")
            for offset in (8, 24):
                start, size = struct.unpack_from("<QQ", aset, offset)
                if not size or start < 0x38 or image_size + start + size > path.stat().st_size:
                    raise ValueError("Invalid appended icon/NACP section")
            if struct.unpack_from("<Q", aset, 32)[0] != 0x4000:
                raise ValueError("Invalid NACP size")
    return image_size


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--config", type=Path, default=Path(__file__).with_name("app.json"))
    parser.add_argument("--icon", type=Path, default=Path(__file__).with_name("icon.jpg"))
    args = parser.parse_args()
    validate_elf(args.binary)
    tool = shutil.which("elf2nro") or shutil.which(str(Path(os.getenv("DEVKITPRO", "/opt/devkitpro")) / "tools/bin/elf2nro"))
    if not tool:
        parser.error("elf2nro unavailable. Use build-nro.ps1/build-nro.sh (installed cargo-nx). No synthetic fallback exists.")
    nacptool = shutil.which("nacptool")
    if not nacptool:
        parser.error("nacptool is required with elf2nro; use cargo-nx instead")
    config = json.loads(args.config.read_text(encoding="utf-8"))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        nacp = Path(folder) / "horizon.nacp"
        subprocess.run([nacptool, "--create", config["name"], config["author"], config["version"], str(nacp)], check=True)
        subprocess.run([tool, str(args.binary), str(args.output), f"--icon={args.icon}", f"--nacp={nacp}"], check=True)
    validate_nro(args.output, require_assets=True)


if __name__ == "__main__":
    main()
