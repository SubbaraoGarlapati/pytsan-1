# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

COUNTER = 0


def global_writer(barrier, value):
    global COUNTER
    barrier.wait()
    COUNTER = value


def main():
    threads = []
    barrier = threading.Barrier(2)
    for i in range(barrier.parties):
        t = threading.Thread(target=global_writer, args=(barrier, i))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
