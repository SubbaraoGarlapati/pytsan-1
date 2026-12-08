# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

LIST = []


def worker(barrier, func):
    barrier.wait()
    func()


def reader():
    try:
        LIST[0]
    except IndexError:
        pass


def writer():
    LIST.append(1)


def list_pop():
    try:
        LIST.pop()
    except IndexError:
        pass


def list_clear():
    LIST.clear()


def list_append():
    LIST.append(1)


def list_insert():
    LIST.insert(0, 1)


def list_extend():
    LIST.extend([1, 2])


def list_remove():
    try:
        LIST.remove(1)
    except ValueError:
        pass


def list_reverse():
    LIST.reverse()


def list_sort():
    LIST.sort()


def list_getitem():
    try:
        LIST.__getitem__(0)
    except IndexError:
        pass


def list_reversed():
    LIST.__reversed__()


def list_sizeof():
    LIST.__sizeof__()


def list_copy():
    LIST.copy()


def list_index():
    try:
        LIST.index(1)
    except ValueError:
        pass


def list_count():
    LIST.count(1)


def runtest(*funcs):
    global LIST
    LIST = [1, 2, 3]
    threads = []
    barrier = threading.Barrier(len(funcs))
    for func in funcs:
        t = threading.Thread(target=worker, args=(barrier, func))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()


def main():
    writes = [
        list_pop, list_clear, list_append, list_insert,
        list_extend, list_remove, list_reverse, list_sort
    ]
    for f in writes:
        runtest(reader, f)
    reads = [
        list_getitem, list_reversed, list_sizeof,
        list_copy, list_index, list_count
    ]
    for f in reads:
        runtest(writer, f)


if __name__ == "__main__":
    main()
