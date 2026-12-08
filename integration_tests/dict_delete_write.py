# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

SHARED = {"key": "value"}


def deleter(barrier):
    barrier.wait()
    del SHARED["key"]


def writer(barrier):
    barrier.wait()
    SHARED["key"] = "new value"


def main():
    barrier = threading.Barrier(2)
    threads = [
        threading.Thread(target=deleter, args=(barrier,)),
        threading.Thread(target=writer, args=(barrier,)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
