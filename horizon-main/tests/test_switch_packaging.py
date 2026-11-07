"""Artifact checks: a desktop executable must never become a fake Switch build."""
import importlib.util
from pathlib import Path
import struct
import hashlib
import json
import sys
import tempfile
import unittest

SWITCH = Path(__file__).resolve().parents[1] / "packaging/switch"
sys.path.insert(0, str(SWITCH))
from nro_pack import validate_elf, validate_nro

spec = importlib.util.spec_from_file_location("switch_bundle", SWITCH / "make-bundle.py")
bundle = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bundle)


class SwitchArtifacts(unittest.TestCase):
    def test_prepare_bundle_preserves_resources_and_hashes_copied_files(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            engine = root / "test.nro"
            header = bytearray(0x3000)
            header[0x10:0x14] = b"NRO0"
            struct.pack_into("<II", header, 0, 0x14000020, 0x80)
            struct.pack_into("<I", header, 0x18, 0x3000)
            struct.pack_into("<IIIIII", header, 0x20, 0, 0x1000, 0x1000, 0x1000, 0x2000, 0x1000)
            header[0x80:0x84] = b"MOD0"
            engine.write_bytes(header)
            resources = root / "source"
            resources.mkdir()
            (resources / "blocks.json").write_bytes(b"abc")
            output = bundle.prepare(engine, resources, root / "26.3-test", "26.3-test", "26.3", 777)
            manifest = json.loads((output / "manifest.json").read_text())
            self.assertEqual(manifest["protocol"], 777)
            by_path = {f["path"]: f for f in manifest["files"]}
            self.assertEqual(by_path["resources/blocks.json"]["sha256"], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            self.assertEqual(by_path["engine.nro"]["sha256"], hashlib.sha256(header).hexdigest())
            self.assertEqual((resources / "blocks.json").read_bytes(), b"abc")

    def test_reject_windows_and_x86_elf(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "desktop.exe"
            for header in (b"MZ" + bytes(62), b"\x7fELF\x02\x01" + bytes(58)):
                path.write_bytes(header)
                with self.assertRaises(ValueError):
                    validate_elf(path)

    def test_reject_previous_synthetic_nro_layout(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "fake.nro"
            header = bytearray(0x80)
            header[0x10:0x14] = b"NRO0"
            struct.pack_into("<I", header, 0x18, 0x2080)
            struct.pack_into("<II", header, 0x20, 0, 0x2000)
            path.write_bytes(header + b"MZ" + bytes(0x2000))
            with self.assertRaises(ValueError):
                validate_nro(path)

    def test_reject_missing_module_header(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "fake.nro"
            header = bytearray(0x3000)
            header[0x10:0x14] = b"NRO0"
            struct.pack_into("<II", header, 0, 0x14000020, 0x80)
            struct.pack_into("<I", header, 0x18, 0x3000)
            struct.pack_into("<IIIIII", header, 0x20, 0, 0x1000, 0x1000, 0x1000, 0x2000, 0x1000)
            path.write_bytes(header)
            with self.assertRaisesRegex(ValueError, "MOD0"):
                validate_nro(path)

    def test_current_abi_check_rejects_legacy_runtime(self):
        # Validation fixture only: never packaged or accepted as a game build.
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "abi-fixture.nro"
            header = bytearray(0x3000)
            header[0x10:0x14] = b"NRO0"
            struct.pack_into("<II", header, 0, 0x14000020, 0x80)
            struct.pack_into("<I", header, 0x18, 0x3000)
            struct.pack_into("<IIIIII", header, 0x20, 0, 0x1000, 0x1000, 0x1000, 0x2000, 0x1000)
            header[0x80:0x84] = b"MOD0"
            path.write_bytes(header)
            validate_nro(path)
            with self.assertRaisesRegex(ValueError, "ABI"):
                validate_nro(path, require_current_abi=True)
            header[0xB4:0xBC] = b"LNY2\x01\x00\x00\x00"
            path.write_bytes(header)
            validate_nro(path, require_current_abi=True)

    def test_bundle_rejects_escape_and_refuses_to_overwrite(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            output = root / "existing"
            output.mkdir()
            marker = output / "keep.txt"
            marker.write_text("player data")
            with self.assertRaises(ValueError):
                bundle.prepare(root / "engine.nro", root / "resources", output, "existing", "26.3", 777)
            self.assertEqual(marker.read_text(), "player data")
            with self.assertRaises(ValueError):
                bundle.prepare(root / "engine.nro", root / "resources", root / "bad", "../bad", "26.3", 777)


if __name__ == "__main__":
    unittest.main()
