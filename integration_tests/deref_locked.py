# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading


def make_incrementer():
    shared = 0

    def increment(barrier, lock):
        nonlocal shared
        barrier.wait()
        with lock:
            shared = shared + 1

    return increment


def main():
    increment = make_incrementer()
    threads = []
    barrier = threading.Barrier(2)
    lock = threading.Lock()
    for _ in range(barrier.parties):
        t = threading.Thread(target=increment, args=(barrier, lock))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
