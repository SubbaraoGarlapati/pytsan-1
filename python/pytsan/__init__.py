import threading

from . import _pytsan

# Manages the lifetime of per-thread state
_THREADS = threading.local()

enable = _pytsan.enable
__all__ = ["enable"]
