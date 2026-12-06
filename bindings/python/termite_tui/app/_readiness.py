"""Waiting on a session's OS wait handle from an asyncio loop.

The handle is level-triggered: it stays ready until the owner's idle polls
re-arm it. A :class:`Readiness` watcher therefore reports readiness once,
then stays quiet until :meth:`Readiness.arm` is called after the app has
serviced the session.

- On Unix the handle is a pipe's read end, watched with ``loop.add_reader``
  (or, for loops without ``add_reader``, ``select`` in a helper thread).
- On Windows the handle is a manual-reset event ``HANDLE``. The default
  ``ProactorEventLoop`` cannot watch it, so a helper thread waits with
  ``WaitForSingleObject`` and calls ``loop.call_soon_threadsafe``.
"""

from __future__ import annotations

import asyncio
import sys
import threading
from typing import Any, Callable, Optional

_SLICE = 0.1


class Readiness:
    """Report a ready wait handle to ``on_ready`` on the loop, once per :meth:`arm`."""

    def arm(self) -> None:
        """Watch the handle again (call after the idle polls)."""

    def close(self) -> None:
        """Stop watching; call before the session closes."""


class _Reader(Readiness):
    def __init__(self, loop: asyncio.AbstractEventLoop, fd: int,
                 on_ready: Callable[[], None]) -> None:
        self._loop = loop
        self._fd = fd
        self._on_ready = on_ready
        self._watching = False

    def _fired(self) -> None:
        if self._watching:
            self._loop.remove_reader(self._fd)
            self._watching = False
        self._on_ready()

    def arm(self) -> None:
        if not self._watching:
            self._loop.add_reader(self._fd, self._fired)
            self._watching = True

    def close(self) -> None:
        if self._watching:
            self._loop.remove_reader(self._fd)
            self._watching = False


class _ThreadWaiter(Readiness):
    """Wait for the handle in a helper thread (Windows, or loops without ``add_reader``)."""

    def __init__(self, loop: asyncio.AbstractEventLoop, handle: int,
                 on_ready: Callable[[], None], wait: Callable[[int, float], bool]) -> None:
        self._loop = loop
        self._handle = handle
        self._on_ready = on_ready
        self._wait = wait
        self._armed = threading.Event()
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._main, name="termite-asyncio-wait",
                                        daemon=True)
        self._thread.start()

    def _main(self) -> None:
        while not self._stop.is_set():
            if not self._armed.wait(_SLICE):
                continue
            if self._stop.is_set():
                break
            if self._wait(self._handle, _SLICE):
                self._armed.clear()
                try:
                    self._loop.call_soon_threadsafe(self._notify)
                except RuntimeError:  # the loop closed
                    break

    def _notify(self) -> None:
        if not self._stop.is_set():
            self._on_ready()

    def arm(self) -> None:
        self._armed.set()

    def close(self) -> None:
        self._stop.set()
        self._armed.set()
        self._thread.join(timeout=2)


def _select_ready(fd: int, timeout: float) -> bool:
    import select
    readable, _, _ = select.select([fd], [], [], timeout)
    return bool(readable)


_kernel32: Any = None


def _windows_ready(handle: int, timeout: float) -> bool:
    global _kernel32
    import ctypes
    if _kernel32 is None:
        kernel32 = ctypes.WinDLL("kernel32")  # type: ignore[attr-defined]
        kernel32.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
        kernel32.WaitForSingleObject.restype = ctypes.c_uint32
        _kernel32 = kernel32
    return int(_kernel32.WaitForSingleObject(handle, int(timeout * 1000))) == 0


def watch(loop: asyncio.AbstractEventLoop, handle: Optional[int],
          on_ready: Callable[[], None], *, thread: Optional[bool] = None) -> Readiness:
    """Watch ``handle`` on ``loop``; ``None`` (no handle) gives a watcher that never fires.

    ``thread=True`` uses the helper-thread waiter on Unix too; Windows always
    uses it, because its event ``HANDLE`` is not a socket that a selector
    could watch. Unix otherwise uses ``add_reader`` when the loop has it.
    """
    if handle is None:
        return Readiness()
    windows = sys.platform == "win32"
    if windows:
        thread = True
    if not thread:
        reader = _Reader(loop, handle, on_ready)
        try:
            reader.arm()
        except NotImplementedError:
            pass
        else:
            return reader
    return _ThreadWaiter(loop, handle, on_ready, _windows_ready if windows else _select_ready)
