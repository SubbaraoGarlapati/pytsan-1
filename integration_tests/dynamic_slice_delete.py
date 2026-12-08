# Copyright (c) Meta Platforms, Inc. and affiliates.

import dis
import threading


def slice_deleter(barrier, shared, start, stop):
    barrier.wait()
    del shared[start:stop]


def reader(barrier, shared, _start, _stop):
    barrier.wait()
    return shared[0]


def main():
    opnames = {instruction.opname for instruction in dis.get_instructions(slice_deleter)}
    assert "BUILD_SLICE" in opnames
    assert "DELETE_SUBSCR" in opnames
    assert "STORE_SLICE" not in opnames

    barrier = threading.Barrier(2)
    shared = ["value", "survivor"]
    threads = [
        threading.Thread(target=slice_deleter, args=(barrier, shared, 0, 1)),
        threading.Thread(target=reader, args=(barrier, shared, 0, 1)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
