"""The asynchronous test pilot that :meth:`App.run_test` yields."""

from __future__ import annotations

import asyncio
from pathlib import Path
from typing import TYPE_CHECKING, Any, Callable, Dict, Generic, List, Optional, Tuple, TypeVar, Union

from ._binding import parse_key
from ._widget import Widget

if TYPE_CHECKING:
    from ._app import App
    from .. import Session
    from ..testing import ComposePhase, UpdateMode

A = TypeVar("A", bound="App[Any]")


class Pilot(Generic[A]):
    """Drive an app that runs headless on the asyncio loop, from an async test.

    Every input is injected into the session, then the pilot waits until the
    app's loop has handled it and everything it caused: handlers (also
    ``async def`` ones), messages, actions and repaints. Workers keep
    running in the background; ``await pilot.wait_for_workers()`` waits for
    them. It wraps :class:`termite_tui.testing.SessionPilot`, so snapshots
    match the files Rust and the other bindings write.
    """

    def __init__(self, app: A, session: "Session", task: "asyncio.Future[Any]") -> None:
        from ..testing import SessionPilot
        self._app = app
        self.session = session
        self._task = task
        self._pilot = SessionPilot(session=session)

    @property
    def app(self) -> A:
        """The app under test."""
        return self._app

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request directly (bypassing the app)."""
        return self._pilot.call(op, **fields)

    async def _settle(self) -> None:
        if not self._task.done():
            await self._app._until_idle()
        if self._task.done() and not self._task.cancelled():
            error = self._task.exception()
            if error is not None:
                raise error

    async def send(self, interaction: Dict[str, Any]) -> bool:
        """Inject one input and wait until the app has handled it; False if it was refused."""
        accepted = bool(self.call("inject_interaction", input=interaction)["accepted"])
        await self._settle()
        return accepted

    async def press(self, *keys: str) -> None:
        """Press keys given as Textual-style names: ``"q"``, ``"+"``, ``"enter"``, ``"ctrl+p"``."""
        for key in keys:
            shortcut = parse_key(key)
            await self.send({"kind": "key", "key": shortcut["key"], "phase": "press",
                             "modifiers": shortcut.get("modifiers", {})})

    async def type(self, text: str) -> None:
        """Type ``text`` one grapheme cluster at a time: a one-character
        cluster as its key, a longer one (an emoji sequence, a letter with
        combining marks) as one ``text`` input."""
        from ..testing import _typed_inputs
        for interaction in _typed_inputs(text):
            await self.send(interaction)

    async def paste(self, text: str) -> None:
        """Paste ``text`` as one bracketed paste."""
        await self.send({"kind": "paste", "text": text})

    async def text(self, text: str) -> bool:
        """Send committed text that no single key carries (an emoji, an input-method commit)."""
        return await self.send({"kind": "text", "text": text})

    async def compose(self, phase: "ComposePhase", text: str = "",
                      caret: Optional[int] = None) -> bool:
        """Send one input-method composition step, as a browser or GUI host would.

        ``phase`` is ``"start"``, ``"update"`` (``text`` is the preedit),
        ``"commit"`` (``text`` is inserted as one edit) or ``"cancel"``.
        ``caret`` is a character index into ``text`` (the end when omitted);
        it is sent as the protocol's UTF-8 byte offset. The focused ``Input``
        or ``TextArea`` shows the preedit without changing its value until
        the commit. Needs ABI 1.141 (feature ``input_composition``).
        """
        from ..testing import compose_input
        return await self.send(compose_input(phase, text, caret))

    def _point(self, target: Union[str, Widget, None],
               offset: Tuple[int, int]) -> Tuple[int, int]:
        if target is None:
            return offset
        widget = target if isinstance(target, Widget) else self._app.query_one(target)
        if widget._key is None:
            raise LookupError(f"{widget!r} is not mounted")
        if offset != (0, 0):
            for entry in self.call("inspect")["geometry"]:
                if entry["key"] == widget._key:
                    x, y = entry["bounds"][0], entry["bounds"][1]
                    return x + offset[0], y + offset[1]
            raise LookupError(f"{widget!r} is not visible")
        return self._pilot.click_point(widget._key)

    async def click(self, target: Union[str, Widget, None] = None,
                    offset: Tuple[int, int] = (0, 0)) -> None:
        """Click a widget (an app selector such as ``"#inc"``, or an instance).

        Without ``offset`` the middle of the widget is clicked; with it, the
        cell ``offset`` from its top-left corner. With no target, ``offset``
        is a screen cell.
        """
        column, row = self._point(target, offset)
        for pointer in ({"down": "left"}, {"up": "left"}):
            await self.send({"kind": "pointer", "column": column, "row": row,
                             "pointer": pointer})

    async def hover(self, target: Union[str, Widget, None] = None,
                    offset: Tuple[int, int] = (0, 0)) -> None:
        """Move the pointer over a widget."""
        column, row = self._point(target, offset)
        await self.send({"kind": "pointer", "column": column, "row": row, "pointer": "move"})

    async def resize(self, columns: int, rows: int) -> None:
        """Resize the headless terminal to ``columns`` by ``rows``."""
        await self.send({"kind": "resize", "columns": columns, "rows": rows})

    async def resize_terminal(self, columns: int, rows: int) -> None:
        """Textual's name for :meth:`resize`."""
        await self.resize(columns, rows)

    async def pause(self, delay: Optional[float] = None) -> None:
        """Let the app handle everything queued, after waiting ``delay`` real seconds if given."""
        if delay:
            await asyncio.sleep(delay)
        else:
            await asyncio.sleep(0)
        await self._settle()

    async def advance(self, seconds: float) -> None:
        """Move the session clock forward and let the timers that fell due run."""
        self.call("advance_clock", millis=int(round(seconds * 1000)))
        await self._settle()

    async def wait_until(self, predicate: Callable[[], bool], *, timeout: float = 10.0,
                         interval: float = 0.005) -> None:
        """Let the app run until ``predicate()`` is true; raise ``TimeoutError`` after ``timeout``.

        Use it instead of fixed sleeps when a test waits for asynchronous
        work, and where the other methods would wait too long: they wait
        until every handler has finished, so with a handler that awaits
        something the test controls, inject input with
        ``pilot.call("inject_interaction", ...)`` (or move the clock with
        ``pilot.call("advance_clock", ...)``) and wait for its effect here.
        """
        loop = asyncio.get_running_loop()
        deadline = loop.time() + timeout
        while True:
            if self._task.done():
                await self._settle()
            if predicate():
                return
            if loop.time() >= deadline:
                raise TimeoutError(f"the condition was not met within {timeout} seconds")
            self._app._kick()
            await asyncio.sleep(interval)

    async def wait_for_workers(self) -> None:
        """Wait until every running worker has finished, then let the app handle the results."""
        while any(worker.is_started for worker in self._app.workers):
            await self._app.workers.wait_for_complete()
            await self._settle()
        await self._settle()

    async def exit(self, result: Any = None) -> None:
        """Exit the app with ``result`` and wait for it to shut down."""
        self._app.exit(result)
        if not self._task.done():
            await asyncio.wait({self._task})

    def snapshot_text(self) -> str:
        """The current frame as snapshot text, with styles (see ``termite_tui.testing``)."""
        return self._pilot.snapshot_text()

    def screen_text(self) -> str:
        """The current frame's symbols, one line per row."""
        return self._pilot.screen_text()

    def assert_snapshot(self, name: str, *, directory: Optional[Union[str, Path]] = None,
                        update: Optional["UpdateMode"] = None) -> None:
        """Compare the current frame with the stored snapshot ``name`` (see the testing guide)."""
        from ..testing import check_snapshot
        check_snapshot(self._pilot, name, directory=directory, update=update, _depth=2)

    # Accessibility ------------------------------------------------------------------

    def accessibility_tree(self, *, root: Optional[int] = None,
                           bounds: bool = False) -> Dict[str, Any]:
        """The accessibility tree of the active screen, without cell bounds by default."""
        return self._pilot.accessibility_tree(root=root, bounds=bounds)

    def accessibility_text(self, *, width: Optional[int] = None) -> str:
        """The linear rendering a screen reader hears."""
        return self._pilot.accessibility_text(width=width)

    def accessibility_events(self) -> Dict[str, Any]:
        """Tree changes and announcements since the previous call (the first starts them)."""
        return self._pilot.accessibility_events()

    def accessible(self, target: Union[str, Widget]) -> Dict[str, Any]:
        """The accessibility node of a widget (an app selector or an instance)."""
        from ._app import _mounted_key
        return self._pilot.accessible(_mounted_key(self._app, target))

    def screen_reader_transcript(self) -> List[Dict[str, str]]:
        """The screen-reader lines since the previous call (``run_test(screen_reader=True)``)."""
        return self._pilot.screen_reader_transcript()

    def assert_accessibility_snapshot(self, name: str, *,
                                      directory: Optional[Union[str, Path]] = None,
                                      tree: bool = True,
                                      update: Optional["UpdateMode"] = None) -> None:
        """Compare the screen-reader text and tree with ``NAME.a11y.txt`` and ``.a11y.json``."""
        from ..testing import check_accessibility_snapshot
        check_accessibility_snapshot(self._pilot, name, directory=directory, tree=tree,
                                     update=update, _depth=2)
