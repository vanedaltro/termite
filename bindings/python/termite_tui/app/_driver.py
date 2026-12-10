"""Event sources for the application loop.

An :class:`EventDriver` owns the session and hands the app one routed input
at a time. The synchronous loop (:meth:`App.run_sync`) blocks in
``poll(timeout)``. The asyncio loop (:meth:`App.run_async`) never blocks in
the library: it waits on the session's OS wait handle and sleeps until
:meth:`EventDriver.loop_timeout`, then calls ``poll(0)`` until idle. The
same drivers serve both loops, so widgets never see the difference.
"""

from __future__ import annotations

import json
import threading
import time
from abc import ABC, abstractmethod
from typing import Any, Dict, Optional, Protocol


class RuntimeSession(Protocol):
    """The part of :class:`termite_tui.Session` the app layer uses."""

    def runtime(self, request: str) -> str:
        """Run one document request (JSON) and return its JSON reply."""

    def draw(self) -> None:
        """Paint the current frame."""

    def close(self) -> None:
        """Close the session."""


class _Waker(Protocol):
    def wake(self) -> None: ...


class EventDriver(ABC):
    """Source of routed input for an :class:`~termite_tui.app.App`.

    ``poll(timeout)`` waits at most ``timeout`` seconds and returns the next
    routed ``poll_interaction`` reply, or ``None``. ``wake()`` makes a
    waiting ``poll`` return early; it may be called from any thread.
    """

    headless: bool = False

    def __init__(self, session: RuntimeSession) -> None:
        self.session = session
        self._waker: Optional[_Waker] = None
        self._closed = False

    def enable_wakeups(self) -> bool:
        """Obtain the session's thread-safe waker (owner thread); False without one."""
        if self._waker is None:
            factory = getattr(self.session, "waker", None)
            if factory is None:
                return False
            try:
                self._waker = factory()
            except RuntimeError:
                return False
        return True

    def wait_handle(self) -> Optional[int]:
        """The session's OS wait handle (fd or ``HANDLE``), or ``None`` without one."""
        query = getattr(self.session, "wait_handle", None)
        if query is None:
            return None
        try:
            return int(query())
        except RuntimeError:
            return None

    def next_deadline(self) -> Optional[float]:
        """Seconds until the session needs servicing on its own clock, or ``None``."""
        query = getattr(self.session, "next_deadline", None)
        if query is None:
            return 0.025
        try:
            value = query()
        except RuntimeError:
            return 0.025
        return None if value is None else float(value)

    def loop_timeout(self) -> Optional[float]:
        """How long the asyncio loop may wait before servicing without other wakeups."""
        return self.next_deadline()

    def _wake_session(self) -> None:
        waker = self._waker
        if waker is not None and not self._closed:
            try:
                waker.wake()
            except Exception:  # the session closed meanwhile
                pass

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request and decode its reply."""
        call = getattr(self.session, "call", None)
        if call is not None:
            # termite_tui.Session.call names the operation in its errors.
            return call(op, **fields)
        return json.loads(self.session.runtime(json.dumps({"op": op, **fields})))

    @abstractmethod
    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        """Wait up to ``timeout`` seconds for one routed input."""

    def wake(self) -> None:
        """Interrupt a waiting :meth:`poll` and make the wait handle ready; any thread."""
        self._wake_session()

    def draw(self) -> None:
        """Present the current frame (live terminals only)."""

    def close(self) -> None:
        """Close the session; the driver stops waiting for input."""
        self._closed = True
        self.session.close()


class TerminalDriver(EventDriver):
    """A live terminal: ``poll_interaction`` blocks in short slices so ``wake`` works."""

    SLICE = 0.025

    def __init__(self, session: RuntimeSession) -> None:
        super().__init__(session)
        self._woken = threading.Event()

    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        deadline = time.monotonic() + max(timeout, 0.0)
        while True:
            remaining = deadline - time.monotonic()
            millis = int(max(0.0, min(remaining, self.SLICE)) * 1000)
            routed = self.call("poll_interaction", timeout_ms=millis)
            if routed is not None:
                return routed  # type: ignore[no-any-return]
            if self._woken.is_set():
                self._woken.clear()
                return None
            if remaining <= 0:
                return None

    def wake(self) -> None:
        self._woken.set()
        self._wake_session()

    def draw(self) -> None:
        self.session.draw()


class HeadlessDriver(EventDriver):
    """A headless session whose virtual clock follows real time.

    ``App.run(headless=True)`` uses it: inputs come only from
    ``inject_interaction``, and each poll advances the session clock by the
    time that passed so timers fire as they would on a terminal.
    """

    headless = True

    def __init__(self, session: RuntimeSession) -> None:
        super().__init__(session)
        self._woken = threading.Event()
        self._clock = time.monotonic()

    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        routed = self.call("poll_interaction", timeout_ms=0)
        if routed is None and timeout > 0:
            if self._woken.wait(timeout):
                self._woken.clear()
        now = time.monotonic()
        millis = int((now - self._clock) * 1000)
        if millis > 0:
            self._clock += millis / 1000
            self.call("advance_clock", millis=millis)
        return routed  # type: ignore[no-any-return]

    def wake(self) -> None:
        self._woken.set()
        self._wake_session()


class ManualDriver(EventDriver):
    """A headless session driven by tests: no waiting, the clock moves only on request."""

    headless = True

    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        return self.call("poll_interaction", timeout_ms=0)  # type: ignore[no-any-return]

    def loop_timeout(self) -> Optional[float]:
        # The clock moves only when a test advances it, so its deadlines are
        # not a reason to wake up.
        return None
