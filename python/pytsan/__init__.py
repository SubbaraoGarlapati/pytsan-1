import sys
import threading

from . import _pytsan

# Manages the lifetime of per-thread state
_THREADS = threading.local()


def enable(*args, **kwargs):
    # Subinterpreters don't currently work with PyO3, and even when they do
    # we'll probably need to do some extra work to support them in PyTSAN.
    if sys.modules.get("_intrepreters") is not None:
        raise RuntimeError("PyTSAN does not yet support subinterpreters")
    sys.modules["_interpreters"] = None
    # _testcapi has its own way of starting subinterpreters.
    try:
        import _testcapi
    except ImportError:
        pass
    else:

        def run_in_subinterp(*args, **kwargs):
            raise RuntimeError("PyTSAN does not yet support subinterpreters")

        _testcapi.run_in_subinterp = run_in_subinterp
    _pytsan.enable(*args, **kwargs)


enable.__doc__ = _pytsan.enable.__doc__

__all__ = ["enable"]
