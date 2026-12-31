"""Tests of the prebuilt guard programs in bin.

A program that does not belong to the source next to it must not go unnoticed.
"""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import adapter
import programs

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(__file__).resolve().parent / "bin"
# The first bytes of a program for each system.
STARTS = {
    "aegis-guard-linux-x86_64": b"\x7fELF",
    "aegis-guard-linux-aarch64": b"\x7fELF",
    "aegis-guard-darwin-x86_64": b"\xcf\xfa\xed\xfe",
    "aegis-guard-darwin-aarch64": b"\xcf\xfa\xed\xfe",
    "aegis-guard-windows-x86_64.exe": b"MZ",
}
CRATES = ("aegis-guard", "aegis-cbf", "aegis-qp", "aegis-linalg")


class SourceDigest(unittest.TestCase):
    """The digest names the source that the programs were built from."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        for crate in CRATES:
            shutil.copytree(ROOT / "crates" / crate, self.root / "crates" / crate)
        self.before = programs.source_digest(self.root)

    def test_a_changed_or_new_source_file_changes_it(self):
        for name in ("aegis-guard/src/motion.rs", "aegis-qp/src/lib.rs", "aegis-cbf/Cargo.toml",
                     "aegis-guard/src/new.rs"):
            path = self.root / "crates" / name
            old = path.read_bytes() if path.exists() else None
            path.write_bytes((old or b"") + b"\n// changed\n")
            self.assertNotEqual(programs.source_digest(self.root), self.before, name)
            path.unlink() if old is None else path.write_bytes(old)
        self.assertEqual(programs.source_digest(self.root), self.before)

    def test_a_moved_line_between_files_changes_it(self):
        source = self.root / "crates/aegis-guard/src"
        first, second = source / "guard.rs", source / "json.rs"
        text = first.read_bytes()
        first.write_bytes(text[:-1])
        second.write_bytes(text[-1:] + second.read_bytes())
        self.assertNotEqual(programs.source_digest(self.root), self.before)

    def test_tests_and_line_ends_do_not_change_it(self):
        path = self.root / "crates/aegis-guard/src/guard.rs"
        path.write_bytes(path.read_bytes().replace(b"\n", b"\r\n"))
        (self.root / "crates/aegis-guard/tests/new.rs").write_text("// a test\n")
        self.assertEqual(programs.source_digest(self.root), self.before)


class PrebuiltPrograms(unittest.TestCase):
    def test_every_system_has_its_program(self):
        self.assertEqual(sorted(p.name for p in BIN.glob("aegis-guard-*")), sorted(STARTS))
        for name, start in STARTS.items():
            self.assertEqual((BIN / name).read_bytes()[:len(start)], start, name)
            if os.name != "nt":
                self.assertTrue(os.access(BIN / name, os.X_OK), name)

    def test_the_manifest_names_the_programs_and_their_source(self):
        manifest = json.loads((BIN / "manifest.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["source"], programs.source_digest(ROOT))
        sums = {name: hashlib.sha256((BIN / name).read_bytes()).hexdigest() for name in STARTS}
        self.assertEqual(manifest["programs"], sums)
        for name in STARTS:
            record = json.loads((BIN / "built" / f"{name}.json").read_text(encoding="utf-8"))
            built = (record["program"], record["source"], record["toolchain"])
            self.assertEqual(built, (sums[name], manifest["source"], manifest["toolchain"]), name)

    def test_a_new_manifest_does_not_hide_a_stale_program(self):
        """The source changes, nothing is built, and somebody writes a new manifest."""
        with tempfile.TemporaryDirectory() as folder:
            copy = Path(folder) / "bin"
            shutil.copytree(BIN, copy)
            with mock.patch.object(programs, "BIN", copy), \
                    mock.patch.object(programs, "source_digest", return_value="changed"):
                programs.write_manifest()
            manifest = json.loads((copy / "manifest.json").read_text(encoding="utf-8"))
        self.assertNotEqual(manifest["source"], "changed")

    def test_a_program_that_its_record_does_not_name_gets_no_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            copy = Path(folder) / "bin"
            shutil.copytree(BIN, copy)
            with open(copy / "aegis-guard-linux-x86_64", "ab") as program:
                program.write(b"other build")
            with mock.patch.object(programs, "BIN", copy), self.assertRaises(SystemExit):
                programs.write_manifest()

    def test_the_adapter_finds_the_program_of_this_system(self):
        with mock.patch.dict(os.environ):
            os.environ.pop("AEGIS_GUARD", None)
            program = Path(adapter._program())
        self.assertIn(program.name, STARTS)
        done = subprocess.run([str(program), "mower"], input=b"nonsense\n",
                              capture_output=True, timeout=30)
        self.assertEqual(json.loads(done.stdout), {"decision": "stop", "reason": "unreadable"})


if __name__ == "__main__":
    unittest.main()
