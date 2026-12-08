# Copyright (c) Meta Platforms, Inc. and affiliates.

import dis
import threading


def slice_reader(barrier, lock, shared, start, stop):
    barrier.wait()
    with lock:
        return shared[start:stop]


def slice_writer(barrier, lock, shared, start, stop):
    barrier.wait()
    with lock:
        shared[start:stop] = ["updated"]


def main():
    reader_opnames = {
        instruction.opname for instruction in dis.get_instructions(slice_reader)
    }
    writer_opnames = {
        instruction.opname for instruction in dis.get_instructions(slice_writer)
    }
    assert "BINARY_SLICE" in reader_opnames
    assert "STORE_SLICE" in writer_opnames

    barrier = threading.Barrier(2)
    lock = threading.Lock()
    shared = ["value", "survivor"]
    threads = [
        threading.Thread(target=slice_reader, args=(barrier, lock, shared, 0, 1)),
        threading.Thread(target=slice_writer, args=(barrier, lock, shared, 0, 1)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
