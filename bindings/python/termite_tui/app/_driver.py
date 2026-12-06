"""Event sources for the application loop.

An :class:`EventDriver` owns the session and hands the app one routed input
at a time. The synchronous drivers here block in ``poll_interaction``; an
asyncio driver can implement the same two methods by waiting on the
runtime's wake handle instead, without changing widgets or the app.
"""

from __future__ import annotations

import json
import threading
import time
from abc import ABC, abstractmethod
from typing import Any, Dict, Optional, Protocol


class RuntimeSession(Protocol):
    """The part of :class:`termite_tui.Session` the app layer uses."""

    def runtime(self, request: str) -> str: ...

    def draw(self) -> None: ...

    def close(self) -> None: ...


class EventDriver(ABC):
    """Source of routed input for an :class:`~termite_tui.app.App`.

    ``poll(timeout)`` waits at most ``timeout`` seconds and returns the next
    routed ``poll_interaction`` reply, or ``None``. ``wake()`` makes a
    waiting ``poll`` return early; it may be called from any thread.
    """

    headless: bool = False

    def __init__(self, session: RuntimeSession) -> None:
        self.session = session

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request and decode its reply."""
        return json.loads(self.session.runtime(json.dumps({"op": op, **fields})))

    @abstractmethod
    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        """Wait up to ``timeout`` seconds for one routed input."""

    def wake(self) -> None:
        """Interrupt a waiting :meth:`poll`."""

    def draw(self) -> None:
        """Present the current frame (live terminals only)."""

    def close(self) -> None:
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


class ManualDriver(EventDriver):
    """A headless session driven by tests: no waiting, the clock moves only on request."""

    headless = True

    def poll(self, timeout: float) -> Optional[Dict[str, Any]]:
        return self.call("poll_interaction", timeout_ms=0)  # type: ignore[no-any-return]
