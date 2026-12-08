# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

DICT = {}


def worker(barrier, func):
    barrier.wait()
    func()


def reader():
    try:
        DICT["bar"]
    except KeyError:
        pass


def writer():
    DICT["bar"] = 1


def dict_pop():
    DICT.pop("foo")


def dict_popitem():
    DICT.popitem()


def dict_clear():
    DICT.clear()


def dict_update():
    DICT.update({"foo": "bar"})


def dict_setdefault():
    DICT.setdefault("foo", "bar")


def dict_get():
    try:
        DICT.get("foo")
    except KeyError:
        pass


def dict_copy():
    DICT.copy()


def dict_keys():
    DICT.keys()


def dict_items():
    DICT.items()


def dict_values():
    DICT.values()


def dict_contains():
    DICT.__contains__("foo")


def dict_getitem():
    try:
        DICT.__getitem__("foo")
    except KeyError:
        pass


def dict_sizeof():
    DICT.__sizeof__()


def dict_reversed():
    DICT.__reversed__()


def runtest(*funcs):
    global DICT
    DICT = {
        "foo": 1,
        "bar": 1,
    }
    threads = []
    barrier = threading.Barrier(len(funcs))
    for func in funcs:
        t = threading.Thread(target=worker, args=(barrier, func))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()


def main():
    writes = [dict_pop, dict_popitem, dict_clear, dict_update, dict_setdefault]
    for f in writes:
        runtest(reader, f)
    reads = [
        dict_get, dict_copy, dict_keys, dict_items, dict_values,
        dict_contains, dict_getitem, dict_sizeof, dict_reversed
    ]
    for f in reads:
        runtest(writer, f)


if __name__ == "__main__":
    main()
