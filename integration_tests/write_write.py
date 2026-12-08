# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

NUMS = list(range(10))


def writer(barrier, i):
    barrier.wait()
    NUMS[0] = i


def main():
    threads = []
    barrier = threading.Barrier(2)
    for i in range(barrier.parties):
        t = threading.Thread(target=writer, args=(barrier,i))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()


if __name__ == "__main__":
    main()
