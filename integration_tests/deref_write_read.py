# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading


def make_accessors():
    shared = None

    def initializer(barrier):
        nonlocal shared
        barrier.wait()
        shared = "initialized"

    def reader(barrier):
        barrier.wait()
        return shared

    return initializer, reader


def main():
    initializer, reader = make_accessors()
    threads = []
    barrier = threading.Barrier(2)
    t = threading.Thread(target=initializer, args=(barrier,))
    t.start()
    threads.append(t)
    t = threading.Thread(target=reader, args=(barrier,))
    t.start()
    threads.append(t)
    for t in threads:
        t.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
