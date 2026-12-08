# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

STATE = 0


# The lock is a parameter, not a global: LOAD_GLOBAL of a module-level lock is
# itself an unsynchronized read of the globals dict.
def increment(barrier, lock):
    global STATE
    barrier.wait()
    with lock:
        STATE = STATE + 1


def main():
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
