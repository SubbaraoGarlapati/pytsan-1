# PyTSAN

PyTSAN is a tool for identifying potential concurrency bugs in pure Python
programs.

## Motivation

With the advent of free-threading, we anticipate that Python programmers will
increasingly want good tools, which Python currently lacks, for verifying the
correctness of multi-threaded programs. While this hasn't been a problem in the
past, especially when compared with other programming languages, we suspect
that this is a consequence of Python's implementation of threads. Historically,
Python threads could not concurrently access Python objects, so
programmers reached for them less frequently. And even when they did, the GIL
masked concurrency bugs. We expect this dynamic to shift over the next few
years. Python programmers will write significantly more multi-threaded code to
take advantage of free-threading. Consequently, concurrency bugs will become
more of an issue as 1) there is more multi-threaded code and 2) the GIL is not
around to hide most of the bugs.

Here are a few examples of concurrency bugs in real-world Python code that we
aim to catch with PyTSAN:

* [Race in linecache in CPython](https://github.com/python/cpython/issues/133253)
* [Race in the OSS regex module](https://github.com/mrabarnett/mrab-regex/issues/471)
* [Work to fix thread-safety issues in PyYAML](https://github.com/Quansight-Labs/pyyaml-ft/commits/main/?after=4adc09948140c4f9ddc971a9d930f74e53a2a7e9+34)

## Usage

PyTSAN is a dynamic race-detector; it can only detect bugs by observing a
running Python program. It's worth noting that PyTSAN can be used (and is useful)
for both the default (with GIL) build as well as the free-threaded (no GIL)
builds of Python. The issues that it uncovers apply to both builds, though
they may be more likely to be observable in the free-threaded build due to the
absence of the GIL. To use PyTSAN, import it, enable it, and then execute
the code you want to check using multiple threads:

```py
import pytsan

pytsan.enable()

# Code to test follows...
```

Options can also be passed through `PYTSAN_OPTIONS`. For example, `%pid` in a
log file path is replaced with the current process ID:

```sh
PYTSAN_OPTIONS='log=/tmp/pytsan-%pid.log' python program.py
```

PyTSAN will report the stack of the current Python thread when it detects a
potential bug. For example, you'll see something like the following when you
run `integration_tests/read_write.py` with PyTSAN enabled:

```
read-write race on 140254016943808 detected:
Current Python stack:
file '/data/users/mpage/fb.pytsan/pytsan/integration_tests/read_write.py', line 13, code writer
file '/home/mpage/.pyenv/versions/3.13.11/lib/python3.13/threading.py', line 995, code run
file '/home/mpage/.pyenv/versions/3.13.11/lib/python3.13/threading.py', line 1044, code _bootstrap_inner
file '/home/mpage/.pyenv/versions/3.13.11/lib/python3.13/threading.py', line 1015, code _bootstrap
```

## How it Works

PyTSAN issues a warning when it detects concurrent accesses to container
objects (e.g. dicts, lists, class instances) that are unprotected by a lock and
at least one of the accesses is a write. Under the hood, PyTSAN uses hooks and
an alternate interpreter loop to observe container accesses and locking
operations.  It implements the algorithm described in [FastTrack: Efficient and
Precise Dynamic Race
Detection](https://users.soe.ucsc.edu/~cormac/papers/pldi09.pdf) to identify
races.

## License

PyTSAN is MIT licensed, as found in the LICENSE file.

Code in `c_src/interp/` that is derived from CPython is licensed under the
Python Software Foundation License Version 2, as found in
`c_src/interp/LICENSE-CPython`.
