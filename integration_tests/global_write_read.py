# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

CACHE = None


def initializer(barrier):
    global CACHE
    barrier.wait()
    CACHE = "initialized"


def reader(barrier):
    barrier.wait()
    return CACHE


def main():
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
