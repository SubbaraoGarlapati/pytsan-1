# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

SHARED = {"key": "value"}


def deleter(barrier):
    barrier.wait()
    del SHARED["key"]


def reader(barrier):
    barrier.wait()
    try:
        return SHARED["key"]
    except KeyError:
        return None


def main():
    barrier = threading.Barrier(2)
    threads = [
        threading.Thread(target=deleter, args=(barrier,)),
        threading.Thread(target=reader, args=(barrier,)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
