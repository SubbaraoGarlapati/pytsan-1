# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

CACHE = "initialized"


def deleter(barrier):
    global CACHE
    barrier.wait()
    del CACHE


def reader(barrier):
    barrier.wait()
    try:
        return CACHE
    except NameError:
        return None


def main():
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
