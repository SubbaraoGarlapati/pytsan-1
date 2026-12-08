# Copyright (c) Meta Platforms, Inc. and affiliates.

import threading

from . import _pytsan

# Manages the lifetime of per-thread state
_THREADS = threading.local()


def _reject_subinterpreters(*args, **kwargs):
    raise RuntimeError("PyTSAN does not yet support subinterpreters")


def enable(*args, **kwargs):
    # Subinterpreters don't currently work with PyO3, and even when they do
    # we'll probably need to do some extra work to support them in PyTSAN.
    try:
        import _interpreters
    except ImportError:
        pass
    else:
        if len(_interpreters.list_all()) > 1:
            _reject_subinterpreters()
        _interpreters.create = _reject_subinterpreters
    # _testcapi has its own way of starting subinterpreters.
    try:
        import _testcapi
    except ImportError:
        pass
    else:
        _testcapi.run_in_subinterp = _reject_subinterpreters
    _pytsan.enable(*args, **kwargs)


enable.__doc__ = _pytsan.enable.__doc__

__all__ = ["enable"]
