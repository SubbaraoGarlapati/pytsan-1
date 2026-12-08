# Copyright (c) Meta Platforms, Inc. and affiliates.

from __future__ import annotations

import gc
import os
import queue
import re
import sys
import tempfile
import threading
import unittest
from collections.abc import Callable
from pathlib import Path

import pytsan


class LockPublicationPayload:
    def __init__(self) -> None:
        self.value = 0
        self.unprotected = 0


class LockAcquireOrderTest(unittest.TestCase):
    def _run_workers(
        self, target: Callable[[], None], *, count: int, timeout: int
    ) -> None:
        errors = queue.SimpleQueue()

        def run() -> None:
            try:
                target()
            except BaseException as error:
                errors.put(error)

        workers = [threading.Thread(target=run, daemon=True) for _ in range(count)]
        for worker in workers:
            worker.start()
        for worker in workers:
            worker.join(timeout=timeout)
        timed_out = any(worker.is_alive() for worker in workers)
        failures = []
        while True:
            try:
                failures.append(errors.get_nowait())
            except queue.Empty:
                break
        if timed_out:
            failures.append(AssertionError("PyTSan test worker did not terminate"))
        if failures:
            raise BaseExceptionGroup("PyTSan test workers failed", failures)

    def _run_locked_counter(self, lock, payload: LockPublicationPayload) -> None:
        barrier = threading.Barrier(2)

        def increment() -> None:
            barrier.wait(timeout=10)
            for _ in range(500):
                with lock:
                    payload.value += 1

        self._run_workers(increment, count=2, timeout=30)
        with lock:
            self.assertEqual(1000, payload.value)

    def _run_unprotected_control(self, payload: LockPublicationPayload) -> None:
        barrier = threading.Barrier(2)

        def increment() -> None:
            barrier.wait(timeout=10)
            payload.unprotected += 1

        self._run_workers(increment, count=2, timeout=10)

    def _check_acquire_results(self, lock, recursive: bool) -> None:
        results = []

        def unsuccessful_acquire() -> None:
            results.append(lock.acquire(blocking=False))
            results.append(lock.acquire(timeout=0))

        with lock:
            self._run_workers(unsuccessful_acquire, count=1, timeout=10)
            self.assertEqual([False, False], results)
            self.assertIs(recursive, lock.acquire(blocking=False))
            if recursive:
                lock.release()
        with self.assertRaises(ValueError):
            lock.acquire(blocking=False, timeout=0)
        with self.assertRaises(TypeError):
            lock.acquire(unexpected=True)
        self.assertIs(True, lock.__enter__())
        self.assertIsNone(lock.__exit__(None, None, None))
        self.assertIs(True, lock.acquire(timeout=0))
        self.assertIsNone(lock.release())
        if not recursive:
            self.assertIs(True, lock.acquire_lock(blocking=False))
            self.assertIsNone(lock.release_lock())

    def test_worker_exceptions_reach_test_thread(self) -> None:
        def fail() -> None:
            if not threading.current_thread().daemon:
                raise AssertionError("test worker must be a daemon")
            raise SystemExit("worker failure")

        with self.assertRaises(BaseExceptionGroup) as raised:
            self._run_workers(fail, count=2, timeout=10)
        self.assertEqual(
            [SystemExit, SystemExit], [type(error) for error in raised.exception.exceptions]
        )

    @unittest.skipUnless(
        sys.version_info[:2] == (3, 14), "requires Python 3.14 attribute-level race reporting"
    )
    def test_contended_acquire_publishes_payload(self) -> None:
        cases = [
            (threading.Lock(), False, LockPublicationPayload()),
            (threading.RLock(), True, LockPublicationPayload()),
        ]
        control = LockPublicationPayload()
        log = Path(tempfile.mkdtemp(prefix="pytsan-lock-order-")) / "races.log"
        self.assertEqual("0", os.environ.get("PYTHON_TLBC"))
        self.assertTrue(gc.isenabled())
        self.assertEqual(1, threading.active_count())
        gil_enabled = sys._is_gil_enabled()
        pytsan.enable(log=str(log))
        self.assertIs(gil_enabled, sys._is_gil_enabled())
        print(f"GIL enabled after instrumentation: {sys._is_gil_enabled()}; GC enabled: {gc.isenabled()}")
        try:
            for lock, recursive, payload in cases:
                print(f"{type(lock).__name__} payload: {id(payload):#x}")
                self._run_locked_counter(lock, payload)
                self._check_acquire_results(lock, recursive)
            self._run_unprotected_control(control)
        finally:
            output = log.read_text()
            print(f"Unfiltered PyTSan log: {log}")
            print(output)
        payload_races = re.findall(
            r'WARNING: PyTSAN: [^\n]*\(LockPublicationPayload\):\nAttribute: "value"',
            output,
        )
        control_races = re.findall(
            r'WARNING: PyTSAN: [^\n]*\(LockPublicationPayload\):\nAttribute: "unprotected"',
            output,
        )
        self.assertTrue(control_races, "native detector positive control did not fire")
        self.assertEqual([], payload_races)
