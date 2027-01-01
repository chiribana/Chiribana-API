"""Offline tests for license extraction, comparison and release archive checks."""
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import release_licenses as lic


def archive(entries):
    buffer = BytesIO()
    with ZipFile(buffer, "w") as out:
        for name, data in entries.items():
            out.writestr(name, data)
    buffer.seek(0)
    return buffer


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        self.files = {name: lic.read_lf(lic.ROOT / name) for name in lic.PROJECT_FILES}

    def test_project_files(self):
        lic.verify_archive(archive(self.files))

    def test_each_notice_is_required_and_compared(self):
        for name in self.files:
            with self.subTest(name=name):
                missing = self.files.copy()
                missing.pop(name)
                with self.assertRaisesRegex(ValueError, name):
                    lic.verify_archive(archive(missing))
                with self.assertRaisesRegex(ValueError, name):
                    lic.verify_archive(archive(self.files | {name: b"truncated"}))

    def test_duplicate_case_variant(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            lic.verify_archive(archive(self.files | {"license": b"shadow"}))

    def test_android_supplement(self):
        extra = {"licenses/android/NOTICE": lic.ROOT / "NOTICE"}
        with self.assertRaisesRegex(ValueError, "licenses/android/NOTICE"):
            lic.verify_archive(archive(self.files), extra)
        lic.verify_archive(archive(self.files | {"licenses/android/NOTICE": self.files["NOTICE"]}), extra)

    def test_stale_notices_do_not_get_overwritten(self):
        with patch.object(lic, "render", return_value="changed dependency"):
            with self.assertRaisesRegex(ValueError, "stale"):
                lic.check_source()
        self.assertEqual(self.files[lic.INVENTORY], lic.read_lf(lic.ROOT / lic.INVENTORY))


class CrateTests(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.pkg = dict(name="sample", source=lic.CRATES_IO, license="MIT", license_file=None,
                        manifest_path=str(self.root / "Cargo.toml"))
        (self.root / "LICENSE-MIT").write_text("Permission is hereby granted\n", encoding="utf-8")

    def test_unicode_and_source_attribution(self):
        self.pkg["license"] = "(MIT OR Apache-2.0) AND Unicode-3.0"
        with self.assertRaises(FileNotFoundError):
            list(lic.crate_notices(self.pkg))
        (self.root / "LICENSE-UNICODE").write_text("UNICODE LICENSE V3\n", encoding="utf-8")
        (self.root / "src").mkdir()
        (self.root / "src/lib.rs").write_text("// Copyright A\n// credit\n\nfn main() {}", encoding="utf-8")
        notices = dict(lic.crate_notices(self.pkg))
        self.assertEqual(notices["src/lib.rs"], "// Copyright A\n// credit")
        self.assertIn("LICENSE-UNICODE", notices)

    def test_unreviewed_terms_or_sources(self):
        for change in ({"license": "MIT AND ISC"}, {"license_file": "exceptions"}, {"source": None}):
            with self.subTest(change=change), self.assertRaisesRegex(ValueError, "review license"):
                list(lic.crate_notices(self.pkg | change))


if __name__ == "__main__":
    unittest.main()
