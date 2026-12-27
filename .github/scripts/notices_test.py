#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import notices


class NoticesTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.crate = self.root / "one"
        self.crate.mkdir()
        self.supplied = self.root / "supplied"
        self.supplied.mkdir()
        for name, value in (("FALLBACK", self.supplied), ("TOOLS", self.root), ("library", lambda: "the library")):
            replaced = mock.patch.object(notices, name, value)
            replaced.start()
            self.addCleanup(replaced.stop)

    def run_main(self) -> int:
        package = {"name": "one", "version": "1.0.0", "license": "MIT", "manifest_path": str(self.crate / "Cargo.toml")}
        answers = [json.dumps({"packages": [package]}), "one v1.0.0\nbot-runner v0.1.0 (/here)\n"]
        done = [subprocess.CompletedProcess([], 0, stdout=answer) for answer in answers]
        output = self.root / "NOTICES.txt"
        with mock.patch.object(notices.subprocess, "run", side_effect=done), mock.patch.object(notices.sys, "argv", ["", str(output)]):
            return notices.main()

    def test_a_crate_with_its_license_is_named_with_its_text(self):
        (self.crate / "LICENSE-MIT").write_text("the text of one", encoding="utf-8")
        self.assertEqual(self.run_main(), 0)
        self.assertIn("the text of one", (self.root / "NOTICES.txt").read_text(encoding="utf-8"))

    def test_a_crate_without_a_license_is_refused(self):
        self.assertEqual(self.run_main(), 1)
        self.assertFalse((self.root / "NOTICES.txt").exists())

    def test_a_supplied_text_covers_the_crates_it_lists(self):
        folder = self.supplied / "project"
        folder.mkdir()
        (folder / "crates").write_text("one\n", encoding="utf-8")
        (folder / "LICENSE").write_text("the supplied text", encoding="utf-8")
        self.assertEqual(self.run_main(), 0)
        self.assertIn("the supplied text", (self.root / "NOTICES.txt").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
