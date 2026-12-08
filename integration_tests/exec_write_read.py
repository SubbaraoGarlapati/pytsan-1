# Copyright (c) Meta Platforms, Inc. and affiliates.

import builtins
import threading

NAMESPACE = {"SHARED": 0, "__builtins__": builtins, "__name__": __name__}

WRITE = compile("SHARED = 1", "<exec_writer>", "exec")
READ = compile("SHARED", "<exec_reader>", "exec")


def exec_writer(barrier):
    barrier.wait()
    exec(WRITE, NAMESPACE)


def exec_reader(barrier):
    barrier.wait()
    exec(READ, NAMESPACE)


def main():
    threads = []
    barrier = threading.Barrier(2)
    t = threading.Thread(target=exec_writer, args=(barrier,))
    t.start()
    threads.append(t)
    t = threading.Thread(target=exec_reader, args=(barrier,))
    t.start()
    threads.append(t)
    for t in threads:
        t.join()


MIN_PYTHON = (3, 14)


if __name__ == "__main__":
    main()
