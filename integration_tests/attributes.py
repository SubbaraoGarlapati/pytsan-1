import os
import threading
from collections.abc import Callable
from pathlib import Path
from types import ModuleType
from typing import Any

import pytsan


_GETATTR = getattr
_SETATTR = setattr
_DELATTR = delattr
_HASATTR = hasattr


class Shared:
    pass


class Slotted:
    __slots__ = ("value", "increment", "deleted")


def read_value(obj: Any) -> None:
    _ = obj.value


def write_value(obj: Any) -> None:
    obj.value = 1


def write_again(obj: Any) -> None:
    obj.value = 2


def increment(obj: Any) -> None:
    obj.increment += 1


def read_deleted(obj: Any) -> None:
    try:
        _ = obj.deleted
    except AttributeError:
        pass


def delete_value(obj: Any) -> None:
    del obj.deleted


def getattr_reader(obj: Any) -> None:
    _ = getattr(obj, "builtin_value")


def setattr_writer(obj: Any) -> None:
    setattr(obj, "builtin_value", 1)


def alias_reader(obj: Any, name: str) -> None:
    _ = _GETATTR(*(obj, name, None))


def alias_writer(obj: Any, name: str) -> None:
    _SETATTR(obj, name, 1)


def hasattr_reader(obj: Any) -> None:
    _ = _HASATTR(obj, "deleted")


def delattr_writer(obj: Any) -> None:
    _DELATTR(obj, "deleted")


def runtest(obj: Any, *funcs: Callable[[Any], None]) -> None:
    barrier = threading.Barrier(len(funcs))
    errors: list[Exception] = []
    error_lock = threading.Lock()

    def worker(func: Callable[[Any], None]) -> None:
        try:
            barrier.wait(timeout=20)
            func(obj)
        except Exception as error:
            with error_lock:
                errors.append(error)

    threads = [threading.Thread(target=worker, args=(func,)) for func in funcs]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(timeout=30)
        if thread.is_alive():
            raise AssertionError("attribute test worker did not terminate")
    if errors:
        raise errors[0]


def builtin_races() -> None:
    obj: Any = Shared()
    obj.builtin_value = 0
    obj.deleted = 0
    runtest(obj, getattr_reader, setattr_writer)
    for name in ("value", 'quoted"\\\n\x00', "surrogate\ud800", "", "café🙂"):
        _SETATTR(obj, name, 0)
        runtest(
            obj,
            lambda obj, name=name: alias_reader(obj, name),
            lambda obj, name=name: alias_writer(obj, name),
        )
    runtest(obj, hasattr_reader, delattr_writer)


def main() -> None:
    case = os.environ.get("PYTSAN_ATTRIBUTE_CASE", "instance")
    if case == "builtins":
        builtin_races()
        return
    if case == "instance":
        obj: Any = Shared()
    elif case == "slots":
        obj = Slotted()
    elif case == "module":
        obj = ModuleType("attribute_test_module")
    elif case == "class":
        obj = type("AttributeClass", (), {})
    else:
        raise ValueError(f"Unknown attribute case: {case}")
    for name in ("value", "increment", "deleted"):
        setattr(obj, name, 0)
    runtest(obj, read_value, write_value)
    runtest(obj, write_value, write_again)
    runtest(obj, read_deleted, delete_value)
    runtest(obj, increment, increment)


if __name__ == "__main__":
    pytsan.enable(suppressions=str(Path(__file__).with_name("suppressions.txt")))
    main()
