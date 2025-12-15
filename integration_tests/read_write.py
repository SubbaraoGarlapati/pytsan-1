import threading

NUMS = list(range(10))


def reader(barrier):
    barrier.wait()
    return NUMS[0]


def writer(barrier):
    barrier.wait()
    NUMS[0] = 10


def main():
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
