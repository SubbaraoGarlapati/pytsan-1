# Copyright (c) Meta Platforms, Inc. and affiliates.

import dis
import threading


def slice_writer(barrier, shared, start, stop):
    barrier.wait()
    shared[start:stop] = ["updated"]


def reader(barrier, shared, _start, _stop):
    barrier.wait()
    return shared[0]


def main():
    opnames = {instruction.opname for instruction in dis.get_instructions(slice_writer)}
    assert "STORE_SLICE" in opnames

    barrier = threading.Barrier(2)
    shared = ["value", "survivor"]
    threads = [
        threading.Thread(target=slice_writer, args=(barrier, shared, 0, 1)),
        threading.Thread(target=reader, args=(barrier, shared, 0, 1)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
