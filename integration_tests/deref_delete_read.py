# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading


def make_accessors():
    shared = "initialized"

    def deleter(barrier):
        nonlocal shared
        barrier.wait()
        del shared

    def reader(barrier):
        barrier.wait()
        try:
            return shared
        except NameError:
            return None

    return deleter, reader


def main():
    deleter, reader = make_accessors()
    threads = []
    barrier = threading.Barrier(2)
    t = threading.Thread(target=deleter, args=(barrier,))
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
