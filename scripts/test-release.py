"""Offline release and installer tests. Run after package.py, with a POSIX shell."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

import release as rel

DIST = rel.ROOT / "dist"
PREVIOUS = None


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.candidate = self.root / "candidate"
        self.candidate.mkdir()
        for pattern in ("Chiribana-*.zip", "update-*.json", "release.json", rel.SUMS):
            for path in DIST.glob(pattern):
                shutil.copyfile(path, self.candidate / path.name)

    def test_release(self):
        rel.check_sources()
        manifest = rel.verify(self.candidate)
        self.assertEqual(manifest["apiVersion"], 1)
        self.assertEqual(manifest["sdk"]["version"], rel.sdk_version((rel.ROOT / rel.SDK_CARGO).read_bytes()))
        for name, abi, _, _ in rel.TARGETS:
            entry = manifest["modules"][abi]
            self.assertTrue(entry["updateJson"].endswith(f"/update-{name}.json"))
            feed = json.loads((self.candidate / f"update-{name}.json").read_bytes())
            self.assertTrue(feed["zipUrl"].endswith(f"/{manifest['version']}/Chiribana-API-{name}.zip"))
            self.assertEqual(feed["versionCode"], manifest["versionCode"])

    def test_swapped_feed(self):
        shutil.copyfile(self.candidate / "update-arm64.json", self.candidate / "update-x86_64.json")
        with self.assertRaisesRegex(ValueError, "update-x86_64"):
            rel.verify(self.candidate)

    def test_relabelled_package(self):
        shutil.copyfile(self.candidate / "Chiribana-API-arm64.zip", self.candidate / "Chiribana-API-x86_64.zip")
        with self.assertRaisesRegex(ValueError, "library path"):
            rel.verify(self.candidate)

    def test_zip_bytes_changed_even_with_valid_crc(self):
        with (self.candidate / rel.SDK).open("ab") as stream:
            stream.write(b"extra")
        with self.assertRaisesRegex(ValueError, "release.json"):
            rel.verify(self.candidate)

    def test_checksum_changed(self):
        (self.candidate / rel.SUMS).write_bytes(b"")
        with self.assertRaisesRegex(ValueError, rel.SUMS):
            rel.verify(self.candidate)

    def test_invalid_module_metadata(self):
        data = (rel.ROOT / "module.prop").read_bytes().strip()
        for row in (b"versionCode=4", b"id=other", b"invalid"):
            with self.assertRaises(ValueError):
                rel.properties(data + b"\n" + row)

    def test_mixed_elf_or_protocol(self):
        path = self.candidate / "Chiribana-API-x86_64.zip"
        with ZipFile(path) as z, ZipFile(self.candidate / "Chiribana-API-arm64.zip") as arm:
            entries = [(p, z.read(p)) for p in z.infolist()]
            wrong = {"bin/chiribana-api": arm.read("bin/chiribana-api"),
                     "zygisk/x86_64.so": arm.read("zygisk/arm64-v8a.so"),
                     "APIVERSION": b"2\n", "customize.sh": arm.read("customize.sh"),
                     "module.prop": arm.read("module.prop")}
        for key, value in wrong.items():
            with self.subTest(entry=key):
                with ZipFile(path, "w") as out:
                    for p, body in entries:
                        out.writestr(p, value if p.filename == key else body)
                with self.assertRaises(ValueError):
                    rel.verify(self.candidate)

    def test_equal_or_lower_release_refused_before_copy(self):
        dest = self.root / "archive"
        with self.assertRaisesRegex(ValueError, "higher versionCode"):
            rel.archive(self.candidate, dest, DIST)
        self.assertFalse(dest.exists())
        with self.assertRaises(ValueError):
            rel.check_upgrade(rel.verify(DIST), rel.LEGACY)

    def test_installer(self):
        shell = (os.environ.get("TEST_SH") or shutil.which("sh") or
                 ("C:/Program Files/Git/bin/bash.exe" if os.name == "nt" else "/bin/sh"))
        active = self.root / "active"
        staged = self.root / "staged"
        active.mkdir()
        staged.mkdir()
        harness = b"""
MODPATH=staged
ARCH=$1
TEST_ABI=$2
getprop() { [ "$1" = ro.product.cpu.abi ] && printf '%s' "$TEST_ABI"; }
abort() { echo "$*"; exit 42; }
ui_print() { :; }
set_perm_recursive() { echo recursive; }
set_perm() { echo perm; }
"""
        for name, abi, _, _ in rel.TARGETS:
            with ZipFile(self.candidate / f"Chiribana-API-{name}.zip") as z:
                script = z.read("customize.sh")
                props = z.read("module.prop")
                (staged / "module.prop").write_bytes(props)
                (staged / "APIVERSION").write_bytes(z.read("APIVERSION"))
            self.assertEqual(script, rel.installer(abi))
            self.assertEqual(script.count(b"active=/data/adb/modules/chiribana_api"), 1)
            (self.root / "run.sh").write_bytes(harness + script.replace(
                b"active=/data/adb/modules/chiribana_api", b"active=active"))
            arch, other, other_arch = (("arm64", "x86_64", "x64") if name == "arm64"
                                        else ("x64", "arm64-v8a", "arm64"))
            code = rel.properties(props)["versionCode"]
            for path in active.iterdir():
                path.unlink()
            for field, malformed in (
                ("module.prop", props.replace(b"id=chiribana_api", b"id=other")),
                ("module.prop", props.replace(b"versionCode=", b"versionCode=0")),
                ("module.prop", props + b"versionCode=3\n"),
                ("APIVERSION", b"2\n"),
            ):
                with self.subTest(abi=abi, malformed=field):
                    path = staged / field
                    original = path.read_bytes()
                    path.write_bytes(malformed)
                    proc = subprocess.run([shell, "run.sh", arch, abi], cwd=self.root,
                                          capture_output=True, text=True, timeout=15)
                    path.write_bytes(original)
                    self.assertEqual(proc.returncode, 42, proc.stdout + proc.stderr)
                    self.assertNotIn("recursive", proc.stdout)
                    self.assertNotIn("perm", proc.stdout)
            for manager, device, old, protocol, ok in (
                (arch, abi, None, None, True), ("", abi, 1, 1, True),
                (arch, "", code, 1, True), (abi, abi, code, 1, True),
                (other_arch, other, None, None, False), (arch, other, 1, 1, False),
                (other_arch, abi, 1, 1, False), ("", other, None, None, False),
                ("", "", None, None, False), ("arm", abi, 1, 1, False),
                (arch, "armeabi-v7a", 1, 1, False), (arch, abi, code + 1, 1, False),
                (arch, abi, "bad", 1, False), (arch, abi, 1, 2, False),
                (arch, abi, 1, None, False), (arch, abi, "1\nversionCode=2", 1, False),
            ):
                with self.subTest(abi=abi, manager=manager, device=device, old=old, protocol=protocol):
                    for path in active.iterdir():
                        path.unlink()
                    if old is not None:
                        (active / "module.prop").write_bytes(f"id=chiribana_api\nversionCode={old}\n".encode())
                    if protocol is not None:
                        (active / "APIVERSION").write_bytes(str(protocol).encode())
                    before = {p: p.read_bytes() for p in active.iterdir()}
                    proc = subprocess.run([shell, "run.sh", manager, device], cwd=self.root,
                                          capture_output=True, text=True, timeout=15)
                    self.assertEqual(proc.returncode, 0 if ok else 42, proc.stdout + proc.stderr)
                    calls = [s for s in proc.stdout.splitlines() if s in ("recursive", "perm")]
                    self.assertEqual(calls, ["recursive", "perm"] if ok else [])
                    self.assertEqual(before, {p: p.read_bytes() for p in active.iterdir()})

    def test_historical_restore(self):
        if PREVIOUS is None:
            self.skipTest("pass --previous to rehearse with a historical release")
        old = rel.verify(PREVIOUS)
        dest = self.root / "archive"
        rel.archive(self.candidate, dest, PREVIOUS)
        with self.assertRaises(FileExistsError):
            rel.archive(self.candidate, dest, PREVIOUS)
        for abi, entry in old["modules"].items():
            live = self.root / abi
            live.mkdir()
            snapshots = []
            for folder in (PREVIOUS, dest, PREVIOUS):
                with ZipFile(folder / entry["file"]) as z:
                    for key in ("module.prop", "APIVERSION", "customize.sh", "bin/chiribana-api",
                                f"zygisk/{abi}.so"):
                        (live / Path(key).name).write_bytes(z.read(key))
                snapshots.append({p.name: rel.digest(p) for p in live.iterdir()})
            self.assertNotEqual(snapshots[0]["module.prop"], snapshots[1]["module.prop"])
            self.assertEqual(snapshots[0], snapshots[2])
        self.assertEqual(old, rel.verify(PREVIOUS))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--previous", type=Path)
    PREVIOUS = parser.parse_args().previous
    unittest.main(argv=[__file__], verbosity=2)
