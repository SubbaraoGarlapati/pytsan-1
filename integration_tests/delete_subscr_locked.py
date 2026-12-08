# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading


def dict_deleter(barrier, lock, shared):
    barrier.wait()
    with lock:
        del shared["key"]


def dict_reader(barrier, lock, shared):
    barrier.wait()
    with lock:
        try:
            return shared["key"]
        except KeyError:
            return None


def list_deleter(barrier, lock, shared):
    barrier.wait()
    with lock:
        del shared[0]


def list_reader(barrier, lock, shared):
    barrier.wait()
    with lock:
        try:
            return shared[0]
        except IndexError:
            return None


def run_pair(left, right, shared):
    barrier = threading.Barrier(2)
    lock = threading.Lock()
    threads = [
        threading.Thread(target=left, args=(barrier, lock, shared)),
        threading.Thread(target=right, args=(barrier, lock, shared)),
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()


def main():
    run_pair(dict_deleter, dict_reader, {"key": "value"})
    run_pair(list_deleter, list_reader, ["value"])


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
