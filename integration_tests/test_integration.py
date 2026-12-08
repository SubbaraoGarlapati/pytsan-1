# Copyright (c) Meta Platforms, Inc. and affiliates.

from __future__ import annotations

import importlib
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import pytsan


class IntegrationTest(unittest.TestCase):
    def test_reports_expected_races(self) -> None:
        case = os.environ.get("PYTSAN_CASE")
        if case is None:
            self.fail("PYTSAN_CASE must be set")
        resources = Path(__file__).parent
        check = resources / f"{case}.check"
        self.assertTrue(check.is_file(), f"Missing check file: {check}")
        # Import before enabling PyTSAN so cases can retain unpatched builtin aliases.
        module = importlib.import_module(f"{__package__}.{case}")
        minimum = getattr(module, "MIN_PYTHON", (3, 13))
        if sys.version_info[:2] < minimum:
            self.skipTest(f"requires Python {minimum[0]}.{minimum[1]}")

        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "pytsan.log"
            pytsan.enable(
                log=str(log), suppressions=str(resources / "suppressions.txt")
            )
            module.main()
            output = log.read_text()

        filecheck = resources / "FileCheck"
        result = subprocess.run(
            [
                str(filecheck) if filecheck.is_file() else "filecheck",
                str(check),
            ],
            input=output or "\n",  # LLVM FileCheck requires nonempty input.
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
