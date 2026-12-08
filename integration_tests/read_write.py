# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

NUMS = list(range(10))

def check_generator_throw_regression():
    # This makes the eval loop call _Py_Instrument unnecessarily, but since
    # we don't support instrumentation it used to be an error until we
    # special-cased it. This is a regression test.
    def gen():
        yield from range(10)
    g = gen()
    next(g)
    try:
        g.throw(IOError)
    except IOError:
        pass


def reader(barrier):
    barrier.wait()
    return NUMS[0]


def writer(barrier):
    barrier.wait()
    NUMS[0] = 10


def main():
    check_generator_throw_regression()
    threads = []
    barrier = threading.Barrier(2)
    t = threading.Thread(target=writer, args=(barrier,))
    t.start()
    threads.append(t)
    t = threading.Thread(target=reader, args=(barrier,))
    t.start()
    threads.append(t)
    for t in threads:
        t.join()


if __name__ == "__main__":
    main()
