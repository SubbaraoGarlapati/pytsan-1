# Copyright (c) Meta Platforms, Inc. and affiliates.

import dis
import threading


def slice_reader(barrier, shared, start):
    barrier.wait()
    return shared[start:]


def writer(barrier, shared, _start):
    barrier.wait()
    shared[0] = "updated"


def main():
    opnames = {instruction.opname for instruction in dis.get_instructions(slice_reader)}
    assert "BINARY_SLICE" in opnames

    barrier = threading.Barrier(2)
    shared = ["value"]
    threads = [
        threading.Thread(target=slice_reader, args=(barrier, shared, 0)),
        threading.Thread(target=writer, args=(barrier, shared, 0)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
