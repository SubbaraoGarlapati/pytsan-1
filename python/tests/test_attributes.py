# Copyright (c) Meta Platforms, Inc. and affiliates.

from __future__ import annotations

import builtins
import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path
from types import ModuleType
from typing import Any, Callable

import pytsan


_GETATTR = getattr
_SETATTR = setattr
_DELATTR = delattr
_HASATTR = hasattr
_CASES = ("negative", "semantics")


class Plain:
    def method(self) -> int:
        return 1


class Slotted:
    __slots__ = ("value", "increment", "deleted", "other")


def write_value(obj: Any) -> None:
    obj.value = 1


def read_other(obj: Any) -> None:
    _ = obj.other


def _concurrently(*actions: Callable[[], None]) -> None:
    barrier = threading.Barrier(len(actions))
    errors: list[Exception] = []
    error_lock = threading.Lock()

    def worker(action: Callable[[], None]) -> None:
        try:
            barrier.wait(timeout=20)
            action()
        except Exception as error:
            with error_lock:
                errors.append(error)

    threads = [threading.Thread(target=worker, args=(action,)) for action in actions]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(timeout=30)
        if thread.is_alive():
            raise AssertionError("attribute test worker did not terminate")
    if errors:
        raise errors[0]


def _records(path: Path, obj: object) -> list[tuple[str, str]]:
    records = []
    for block in path.read_text().split("===================="):
        lines = block.strip().splitlines()
        if not lines or f" race on {id(obj):#x} (" not in lines[0]:
            continue
        for line in lines[1:]:
            if line.startswith("Attribute: "):
                records.append((json.loads(line.removeprefix("Attribute: ")), block))
    return records


@unittest.skipUnless(sys.version_info[:2] == (3, 14), "requires Python 3.14")
class AttributeTest(unittest.TestCase):
    def test_attributes(self) -> None:
        case = os.environ.get("PYTSAN_ATTRIBUTE_CASE")
        if case is None:
            for case in _CASES:
                with self.subTest(case=case):
                    result = subprocess.run(
                        [sys.executable, str(Path(__file__).resolve())],
                        env={**os.environ, "PYTSAN_ATTRIBUTE_CASE": case},
                        capture_output=True,
                        text=True,
                        timeout=90,
                        check=False,
                    )
                    self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            return
        self.assertIn(case, _CASES)
        obj = Plain()
        for name in ("value", "increment", "deleted", "other"):
            setattr(obj, name, 0)
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "attributes.log"
            if case == "negative":
                self._negative(obj, log)
            else:
                self._semantics(obj, log)

    def _negative(self, obj: Any, log: Path) -> None:
        other = Plain()
        other.value = 0
        separate = Plain()
        separate.value = 0
        separate.other = 0
        items: list[int] = []
        lock = threading.Lock()
        read_only_objects = (
            obj,
            Slotted(),
            ModuleType("attribute_test_module"),
            type("AttributeClass", (), {}),
        )
        for read_only in read_only_objects:
            read_only.other = 0
        pytsan.enable(log=str(log))

        def locked_increment() -> None:
            with lock:
                obj.increment += 1

        def separate_field() -> None:
            separate.other = 1

        _concurrently(lambda: write_value(obj), lambda: write_value(other))
        for read_only in read_only_objects:
            _concurrently(
                lambda read_only=read_only: read_other(read_only),
                lambda read_only=read_only: read_other(read_only),
            )
            self.assertEqual(_records(log, read_only), [])
        _concurrently(lambda: write_value(separate), separate_field)
        _concurrently(locked_increment, locked_increment)
        _concurrently(lambda: items.append(1), lambda: items.append(2))
        self.assertEqual(_records(log, obj), [])
        self.assertEqual(_records(log, other), [])
        self.assertEqual(_records(log, separate), [])
        self.assertEqual(_records(log, items), [])

    def _semantics(self, obj: Any, log: Path) -> None:
        calls: list[str] = []

        class Descriptor:
            @property
            def value(self) -> int:
                calls.append("get")
                return 3

            @value.setter
            def value(self, value: int) -> None:
                calls.append("set")

            @value.deleter
            def value(self) -> None:
                calls.append("delete")

            def __getattr__(self, name: str) -> object:
                calls.append("missing")
                raise AttributeError(name)

        descriptor = Descriptor()
        invalid_calls = (
            lambda: _GETATTR(),
            lambda: _GETATTR(obj, 1),
            lambda: _GETATTR(obj, name="value"),
            lambda: _SETATTR(obj, "value"),
            lambda: _DELATTR(obj, 1),
            lambda: _HASATTR(obj),
        )

        def errors() -> list[tuple[type[Exception], str]]:
            result = []
            for action in invalid_calls:
                try:
                    action()
                except Exception as error:
                    result.append((type(error), str(error)))
            return result

        expected_errors = errors()
        functions = (_GETATTR, _HASATTR, _SETATTR, _DELATTR)
        hashes = {function: hash(function) for function in functions}
        pytsan.enable(log=str(log))
        for function in functions:
            self.assertEqual(hash(function), hashes[function])
            self.assertIs(function, getattr(builtins, function.__name__))
        self.assertEqual(errors(), expected_errors)
        self.assertEqual(obj.method(), 1)
        self.assertEqual(descriptor.value, 3)
        descriptor.value = 4
        del descriptor.value
        self.assertEqual(getattr(descriptor, "absent", 9), 9)
        self.assertFalse(hasattr(descriptor, "absent"))
        self.assertEqual(calls, ["get", "set", "delete", "missing", "missing"])
        with self.assertRaises(AttributeError):
            _ = descriptor.absent
        with self.assertRaises(AttributeError):
            del obj.absent
        with self.assertRaises(AttributeError):
            obj.method.__name__ = "invalid"


if __name__ == "__main__":
    unittest.main()
