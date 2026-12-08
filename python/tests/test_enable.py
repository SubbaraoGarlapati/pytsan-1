# Copyright (c) Meta Platforms, Inc. and affiliates.

from __future__ import annotations

import sys
import sysconfig
import threading
import unittest

import pytsan


@unittest.skipUnless(
    sys.version_info >= (3, 14)
    and bool(sysconfig.get_config_var("Py_GIL_DISABLED")),
    "requires Python 3.14+ free-threaded build",
)
class EnableTest(unittest.TestCase):
    def test_enable_after_thread_start(self) -> None:
        started = threading.Event()
        stop = threading.Event()

        def worker() -> None:
            started.set()
            stop.wait()

        thread = threading.Thread(target=worker)
        thread.start()
        started.wait()
        try:
            with self.assertRaisesRegex(
                RuntimeError,
                "^pytsan must be enabled before starting additional threads$",
            ):
                pytsan.enable()
        finally:
            stop.set()
            thread.join()
