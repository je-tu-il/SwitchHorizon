#!/usr/bin/env python3
"""Prepare a local SD-card bundle from an already ported engine and owned resources.

This does not compile the desktop engine for Switch or download Minecraft.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tempfile
from nro_pack import validate_nro


def valid_component(name, limit=64):
    return 0 < len(name) <= limit and bool(re.fullmatch(r"[A-Za-z0-9_.-]+", name)) and name not in (".", "..")


def prepare(engine, resources, output, version_id, minecraft, protocol):
    engine, resources, output = Path(engine).resolve(), Path(resources).resolve(), Path(output).resolve()
    if not valid_component(version_id) or version_id.startswith('.') or not valid_component(minecraft) or not 0 <= protocol <= 2147483647:
        raise ValueError("Invalid version ID, Minecraft version or protocol")
    if output.name != version_id:
        raise ValueError("The output folder name must match --id")
    if output.exists() or output.is_relative_to(resources):
        raise ValueError("Output must be a new directory outside the resource source")
    validate_nro(engine)
    if not resources.is_dir():
        raise ValueError("Expected a directory of resources prepared by horizon-prepare")
    sources = [(engine, "engine.nro")]
    names = {"engine.nro"}
    for source in sorted(resources.rglob("*")):
        if source.is_symlink():
            raise ValueError("Resource symlinks must be resolved before preparing a bundle")
        if not source.is_file():
            continue
        relative = "resources/" + source.relative_to(resources).as_posix()
        if len(relative) > 240 or not all(valid_component(n, 255) for n in relative.split("/")) or relative.lower() in names:
            raise ValueError(f"Unsupported or duplicate SD path: {relative}")
        names.add(relative.lower())
        sources.append((source, relative))
    if not 2 <= len(sources) <= 32768 or not any(s.stat().st_size for s, _ in sources[1:]):
        raise ValueError("Missing resources or too many files")
    if sum(s.stat().st_size for s, _ in sources) > 16 * 1024**3:
        raise ValueError("Bundle exceeds 16 GiB")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".horizon-bundle-", dir=output.parent) as staging:
        stage = Path(staging) / version_id
        files = []
        for source, relative in sources:
            dest = stage / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, dest)
            with dest.open("rb") as stream:
                digest = hashlib.file_digest(stream, "sha256").hexdigest()
            files.append({"path": relative, "size": dest.stat().st_size, "sha256": digest})
        manifest = {"schema": 1, "id": version_id, "minecraft": minecraft, "protocol": protocol, "files": files}
        encoded = (json.dumps(manifest, indent=2) + "\n").encode("utf-8")
        if len(encoded) > 8 * 1024 * 1024:
            raise ValueError("Manifest exceeds the launcher's 8 MiB limit")
        (stage / "manifest.json").write_bytes(encoded)
        stage.rename(output)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", type=Path, required=True)
    parser.add_argument("--resources", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--id", required=True)
    parser.add_argument("--minecraft", required=True)
    parser.add_argument("--protocol", type=int, required=True)
    args = parser.parse_args()
    output = prepare(args.engine, args.resources, args.output, args.id, args.minecraft, args.protocol)
    print(f"Bundle prepared: {output}")
    print(f"Copy this folder into sdmc:/switch/horizon/inbox/{args.id}, then select Installer.")


if __name__ == "__main__":
    main()
