"""The application: screens, bindings, actions, timers and the event loop."""

from __future__ import annotations

import ast
import asyncio
import contextvars
import inspect
import itertools
import os
import re
import sys
import threading
import time
from collections import deque
from contextlib import asynccontextmanager, contextmanager
from pathlib import Path
from typing import (
    Any, AsyncIterator, Awaitable, Callable, ClassVar, Deque, Dict, Generic, Iterable,
    Iterator, List, Literal, NamedTuple, Optional, Sequence, Set, Tuple, Type, TypeVar, Union,
    cast, overload, TYPE_CHECKING,
)

from ._binding import Binding, key_name, make_bindings, parse_key
from ._css import rewrite_type_selectors
from ._driver import EventDriver, HeadlessDriver, ManualDriver, RuntimeSession, TerminalDriver
from ._message import Message, call_with_optional
from ._pump import Await, Call, Delivery, Pump
from ._readiness import Readiness, watch
from ._widget import (
    HIDDEN_CLASS, DOMNode, ModalScreen, MountError, Screen, W, Widget, _transfer_keys, compose,
    widget_type_names,
)
from ._worker import WorkerManager

if TYPE_CHECKING:
    from .. import SessionOptions
    from ..testing import ComposePhase, UpdateMode
    from ._pilot import Pilot


R = TypeVar("R")
AppT = TypeVar("AppT", bound="App[Any]")

#: Colors registered as fallback stylesheet tokens when the app does not switch
#: to a theme, so ``$accent`` and friends work out of the box (Termite's dark
#: palette). A theme selected later replaces all of them.
DEFAULT_TOKENS: Dict[str, int] = {
    "accent": 0x0161D6CF, "primary": 0x0181B6FF, "secondary": 0x0193A7CC,
    "foreground": 0x01E6EDF5, "background": 0x01151A22, "surface": 0x01202834,
    "panel": 0x01283547, "boost": 0x0136465C, "success": 0x0181D697,
    "warning": 0x01F2C36E, "error": 0x01FF8F92, "muted": 0x019AA8B8,
}
BASE_CSS = f".{HIDDEN_CLASS} {{ display: none; }}\n"
_UPDATABLE = frozenset({"text", "border_title", "border_subtitle", "tooltip"})
_ACTION = re.compile(r"\s*(?:(\w+)\.)?(\w+)\s*(?:\((.*)\))?\s*\Z", re.S)
_ACTION_BASE = 1 << 40
#: Every optional input report, as headless sessions without options enable them.
_ALL_INPUT = {"mouse": True, "paste": True, "focus": True, "key_phases": True}

#: True inside an ``async def`` handler that the app's message pump awaits;
#: :meth:`App.push_screen_wait` refuses to run there, as it would deadlock.
_IN_HANDLER: contextvars.ContextVar[bool] = contextvars.ContextVar(
    "termite_in_handler", default=False)


class _ThreadCall:
    """A callback from another thread, run on the app's thread."""

    def __init__(self, callback: Callable[..., Any], args: Tuple[Any, ...],
                 kwargs: Dict[str, Any], blocking: bool) -> None:
        self.callback = callback
        self.args = args
        self.kwargs = kwargs
        self.done: Optional[threading.Event] = threading.Event() if blocking else None
        self.result: Any = None
        self.error: Optional[BaseException] = None

    def finish(self, result: Any = None, error: Optional[BaseException] = None) -> None:
        self.result, self.error = result, error
        if self.done is not None:
            self.done.set()


class Size(NamedTuple):
    """A size in terminal cells."""

    width: int
    height: int


class ActionError(LookupError):
    """An action names no ``action_*`` method."""


class StylesheetError(ValueError):
    """The runtime rejected the app's stylesheet.

    ``source`` names where the rule came from (``App.CSS``, a ``CSS_PATH``
    file or a widget's ``DEFAULT_CSS``); ``line`` and ``column`` count from 1
    within that source.
    """

    def __init__(self, message: str, source: str, line: int, column: int) -> None:
        super().__init__(f"{message} in {source}, line {line}, column {column}")
        self.source = source
        self.line = line
        self.column = column


class Key(Message, bubble=True):
    """A key press that no binding or control consumed, posted to the focused widget."""

    handler_name = "on_key"

    def __init__(self, key: str, character: Optional[str]) -> None:
        super().__init__()
        self.key = key
        self.character = character

    @property
    def is_printable(self) -> bool:
        """Whether the key produced a printable character."""
        return self.character is not None and self.character.isprintable()


class Resize(Message, bubble=False):
    """The terminal changed size."""

    handler_name = "on_resize"

    def __init__(self, size: Size) -> None:
        super().__init__()
        self.size = size


class Focus(Message, bubble=False):
    """The widget received keyboard focus."""

    handler_name = "on_focus"


class Blur(Message, bubble=False):
    """The widget lost keyboard focus."""

    handler_name = "on_blur"


class Command(NamedTuple):
    """One command palette entry: ``action`` runs when it is chosen."""

    id: str
    label: str
    description: str
    action: str


#: The ``severity`` of :meth:`App.notify`.
Severity = Literal["information", "warning", "error"]


class Timer:
    """A session-clock timer created by ``set_interval`` or ``set_timer``.

    Create timers only through those methods; the constructor is internal.
    """

    def __init__(self, owner: Widget, interval: float, callback: Optional[Callable[..., Any]], *,
                 repeat: Optional[int], repeating: bool, pause: bool,
                 name: Optional[str]) -> None:
        if interval < 0:
            raise ValueError("timer interval must not be negative")
        self.owner = owner
        self.interval = interval
        self.callback = callback
        self.repeat = repeat
        self.repeating = repeating
        self.name = name
        self.count = 0
        self._paused = pause
        self._ticket: Optional[int] = None
        self._action: Optional[int] = None
        self._stopped = False

    @property
    def active(self) -> bool:
        """Whether the timer can still fire: false once it was stopped or ran out of repeats."""
        return not self._stopped

    def _schedule(self) -> None:
        app = self.owner._app
        if app is not None and app._running and self.owner.is_mounted:
            app._start_timer(self)
        else:
            self.owner._pending_timers.append(self)

    def _fire(self) -> Any:
        self.count += 1
        if not self.repeating or (self.repeat is not None and self.count >= self.repeat):
            self._finish()
        if self.callback is not None:
            return call_with_optional(self.callback)
        return None

    def _finish(self) -> None:
        self._stopped = True
        app = self.owner._app
        if app is not None and self._action is not None:
            app._timers.pop(self._action, None)

    def stop(self) -> None:
        """Cancel the timer."""
        if self._stopped:
            return
        app = self.owner._app
        if app is not None and self._ticket is not None and app._running:
            app._call("cancel_task", ticket=self._ticket)
        if self in self.owner._pending_timers:
            self.owner._pending_timers.remove(self)
        self._finish()

    def _control(self, control: str) -> None:
        app = self.owner._app
        if app is not None and self._ticket is not None and app._running and not self._stopped:
            app._call("control_timer", ticket=self._ticket, control=control)

    def pause(self) -> None:
        """Hold the timer: a scheduled event waits until :meth:`resume`."""
        self._paused = True
        self._control("pause")

    def resume(self) -> None:
        """Let a paused timer run again, continuing the time it had left.

        The time spent paused does not count, so a long pause does not make
        the timer fire at once on resume, like Textual's ``Timer.resume``. A
        timer that was created paused starts its first delay now.
        """
        self._paused = False
        self._control("continue")

    def reset(self) -> None:
        """Start the initial delay again, zero :attr:`count` and restore the repeat limit."""
        self.count = 0
        self._control("reset")


class _AppScreen(Screen):
    """The base screen, composed from ``App.compose``."""

    def __init__(self, app: "App[Any]") -> None:
        super().__init__(id=None)
        self._owner = app

    def compose(self) -> Iterable[Widget]:
        return self._owner.compose()

    def _type_classes(self) -> List[str]:
        return ["Screen"]


class App(DOMNode, Generic[R]):
    """A Termite application.

    Subclass it, implement :meth:`compose`, and call :meth:`run`::

        class Hello(App):
            def compose(self):
                yield Label("Hello")

        Hello().run()

    ``CSS`` and ``CSS_PATH`` hold Termite stylesheet rules (``CSS_PATH`` is
    relative to the module that defines the app). ``BINDINGS`` map keys to
    ``action_*`` methods and appear in the :class:`Footer` and the command
    palette. ``TITLE`` and ``SUB_TITLE`` fill the :class:`Header`.
    """

    CSS: ClassVar[str] = ""
    CSS_PATH: ClassVar[Union[str, "os.PathLike[str]", Sequence[Union[str, "os.PathLike[str]"]],
                             None]] = None
    TITLE: ClassVar[Optional[str]] = None
    SUB_TITLE: ClassVar[str] = ""
    THEME: ClassVar[Optional[str]] = None
    SCREENS: ClassVar[Dict[str, Callable[[], Screen]]] = {}
    ENABLE_COMMAND_PALETTE: ClassVar[bool] = True
    COMMAND_PALETTE_BINDING: ClassVar[str] = "ctrl+p"

    def __init__(self, *, watch_css: bool = False) -> None:
        super().__init__()
        self.watch_css = watch_css
        self._title = self.TITLE if self.TITLE is not None else type(self).__name__
        self._sub_title = self.SUB_TITLE
        self._driver: Optional[EventDriver] = None
        self._running = False
        self._keys = itertools.count(1)
        self._action_counter = itertools.count(_ACTION_BASE)
        self._widgets: Dict[int, Widget] = {}
        self._base_screen = _AppScreen(self)
        self._base_screen._app = self
        self._screen_stack: List[Screen] = []
        self._installed: Dict[str, Screen] = {}
        self._actions: Dict[int, Tuple[DOMNode, str]] = {}
        self._action_ids: Dict[Tuple[int, str], int] = {}
        self._messages: Deque[Tuple[Message, DOMNode]] = deque()
        self._call_later: List[Tuple[DOMNode, Callable[..., Any], Tuple[Any, ...],
                                     Dict[str, Any]]] = []
        self._refresh_queue: Dict[int, Widget] = {}
        # Widget operations waiting until pending changes reach the runtime.
        self._after_flush: List[Callable[[], None]] = []
        self._pending_mounts: List[Widget] = []
        self._timers: Dict[int, Timer] = {}
        self._focus_request: Optional[Tuple[Optional[Widget]]] = None
        self._focused_key: Optional[int] = None
        self._printable: List[Tuple[Any, Dict[str, Any], Optional[Screen]]] = []
        self._text_focus = False
        self._stylesheet: Optional[str] = None
        self._css_files: Dict[Path, Tuple[float, str]] = {}
        self._css_next_check = float("-inf")
        self._css_version = 0
        self._stylesheet_identity: Optional[Tuple[Any, ...]] = None
        self._stylesheet_text: Optional[str] = None
        self._stylesheet_parts: List[Tuple[str, int, str]] = []
        self._used_types: Dict[Type[Widget], None] = {}
        self._exit = False
        self._return_value: Optional[R] = None
        self.return_code = 0
        self._size = Size(80, 24)
        self.operation_log: Optional[List[Dict[str, Any]]] = None
        #: The app's background workers (see :func:`work` and :meth:`run_worker`).
        self.workers = WorkerManager()
        self._loop: Optional[asyncio.AbstractEventLoop] = None
        self._ui_thread: Optional[int] = None
        self._wakeup: Optional[asyncio.Event] = None
        #: Message pumps of nodes with a running or held-back handler (by ``id(node)``).
        self._pumps: Dict[int, Pump] = {}
        #: Pumps whose handler task finished; the loop continues them.
        self._ready: Deque[Pump] = deque()
        #: Handlers that belong to no pump: ``on_unmount`` and thread-call results.
        self._detached: Set["asyncio.Future[Any]"] = set()
        #: ``on_unmount`` handlers collected while the app shuts down.
        self._final: Optional[List[Awaitable[Any]]] = None
        self._thread_calls: Deque[_ThreadCall] = deque()
        self._thread_lock = threading.Lock()
        self._idle_waiters: List["asyncio.Future[None]"] = []
        self._error: Optional[BaseException] = None
        self._handle_watched = False
        self._reduced_motion: Optional[bool] = None

    # Public state -------------------------------------------------------------------

    @property
    def screen(self) -> Screen:
        """The active screen."""
        return self._screen_stack[-1] if self._screen_stack else self._base_screen

    @property
    def screen_stack(self) -> Tuple[Screen, ...]:
        """The screens on the stack, the base screen first and the active one last."""
        return tuple(self._screen_stack)

    @property
    def size(self) -> Size:
        """The terminal size the app last laid out for."""
        return self._size

    @property
    def is_running(self) -> bool:
        """Whether the app is running (between start-up and exit)."""
        return self._running

    @property
    def return_value(self) -> Optional[R]:
        """The ``result`` passed to :meth:`exit`, or ``None``."""
        return self._return_value

    @property
    def focused(self) -> Optional[Widget]:
        """The widget with keyboard focus, if any."""
        return self._widgets.get(self._focused_key) if self._focused_key is not None else None

    @property
    def title(self) -> str:
        """The title shown in the :class:`~termite_tui.widgets.Header`; setting it updates a running app."""
        return self._title

    @title.setter
    def title(self, value: str) -> None:
        self._title = value
        if self._running:
            self._call("set_title", title=value)

    @property
    def sub_title(self) -> str:
        """The subtitle shown after the title; setting it updates a running app."""
        return self._sub_title

    @sub_title.setter
    def sub_title(self, value: str) -> None:
        self._sub_title = value
        if self._running:
            self._call("set_subtitle", subtitle=value)

    def _app_or_none(self) -> Optional["App[Any]"]:
        return self

    def _reactive_ready(self) -> bool:
        return self._running

    def _reactive_repaint(self, layout: bool) -> None:
        pass

    # Composition, queries and mounting ---------------------------------------------

    def compose(self) -> Iterable[Widget]:
        """Yield the widgets of the base screen."""
        return ()

    @overload
    def query(self, selector: Type[W]) -> List[W]: ...

    @overload
    def query(self, selector: Optional[str] = None) -> List[Widget]: ...

    def query(self, selector: Union[str, Type[W], None] = None) -> List[Any]:
        """Widgets on the active screen matching ``selector``."""
        return cast(Any, self.screen).query(selector)  # type: ignore[no-any-return]

    @overload
    def query_one(self, selector: Type[W]) -> W: ...

    @overload
    def query_one(self, selector: str) -> Widget: ...

    @overload
    def query_one(self, selector: str, expect_type: Type[W]) -> W: ...

    def query_one(self, selector: Union[str, Type[W]],
                  expect_type: Optional[Type[W]] = None) -> Any:
        """The first widget on the active screen matching ``selector``."""
        return cast(Any, self.screen).query_one(selector, expect_type)

    def mount(self, *widgets: Widget, before: Optional[Union[int, Widget]] = None,
              after: Optional[Union[int, Widget]] = None) -> None:
        """Mount widgets on the active screen; ``before`` or ``after`` places them by index or widget."""
        self.screen.mount(*widgets, before=before, after=after)

    def on_mount(self) -> Any:
        """Called once the base screen is mounted."""

    def on_unmount(self) -> Any:
        """Called when the app shuts down."""

    # Running --------------------------------------------------------------------------

    def run(self, *, headless: bool = False, size: Optional[Tuple[int, int]] = None,
            screen_reader: bool = False, host_preferences: bool = False) -> Optional[R]:
        """Run the app until :meth:`exit` and return its result.

        This is ``asyncio.run(self.run_async(...))``: handlers may be
        ``async def`` and workers run on the loop. On a terminal the app
        takes the full screen and restores it on exit. ``headless=True``
        runs off-screen at ``size`` (default 80x24) with the session clock
        following real time, which suits scripted runs. An exception that a
        handler or worker raised ends the app and is re-raised here once the
        terminal is restored.

        ``screen_reader=True`` writes a plain transcript for screen readers
        instead of painting the screen (ABI 1.146): the screen outline, one
        line per focus move or change and one per announcement, with
        reduced motion on. ``host_preferences=True`` also follows the
        user's ``TERMITE_SCREEN_READER`` and ``TERMITE_ACCESSIBILITY``
        settings (``screen-reader``, ``reduced-motion``); the environment is
        never read otherwise.
        """
        return asyncio.run(self.run_async(headless=headless, size=size,
                                          screen_reader=screen_reader,
                                          host_preferences=host_preferences))

    def _make_driver(self, headless: bool, size: Optional[Tuple[int, int]],
                     screen_reader: bool = False,
                     host_preferences: bool = False) -> EventDriver:
        session = _open_session(headless, size, screen_reader, host_preferences)
        return HeadlessDriver(session) if headless else TerminalDriver(session)

    async def run_async(self, *, headless: bool = False,
                        size: Optional[Tuple[int, int]] = None, screen_reader: bool = False,
                        host_preferences: bool = False) -> Optional[R]:
        """Run the app on the running asyncio loop until :meth:`exit`.

        The loop waits on the session's OS wait handle (``add_reader`` on
        Unix, a helper thread on Windows) and sleeps until the session's
        next deadline, so it never polls in slices and other tasks keep
        running. The arguments are those of :meth:`run`.
        """
        return await self._run_async_with(
            self._make_driver(headless, size, screen_reader, host_preferences))

    def run_sync(self, *, headless: bool = False, size: Optional[Tuple[int, int]] = None,
                 screen_reader: bool = False, host_preferences: bool = False) -> Optional[R]:
        """Run the app with the synchronous loop (no asyncio, so no async handlers or workers)."""
        return self._run_with(self._make_driver(headless, size, screen_reader, host_preferences))

    def _run_with(self, driver: EventDriver) -> Optional[R]:
        try:
            driver.enable_wakeups()
            self._start(driver)
            while not self._exiting():
                self._flush()
                driver.draw()
                if self._exiting():
                    break
                self._step(0.0 if self._call_later or self._messages else 0.05)
        finally:
            self._shutdown()
        return self._return_value

    # The asyncio loop -----------------------------------------------------------------

    async def _run_async_with(self, driver: EventDriver, *,
                              thread_waiter: Optional[bool] = None) -> Optional[R]:
        loop = asyncio.get_running_loop()
        readiness: Optional[Readiness] = None
        try:
            self._enter_async(loop, driver)
            self._start(driver)
            handle = driver.wait_handle()
            self._handle_watched = handle is not None
            readiness = watch(loop, handle, self._on_ready, thread=thread_waiter)
            await self._settle()
            while not self._exit:
                await self._service()
                if self._exiting():
                    break
                driver.draw()
                assert self._wakeup is not None
                if not self._wakeup.is_set() and self._is_idle():
                    self._resolve_idle()
                readiness.arm()
                await self._wait(self._loop_timeout(driver))
        finally:
            if readiness is not None:
                readiness.close()
            try:
                await self._shutdown_async(driver)
            finally:
                self._leave_async()
        if self._error is not None:
            error, self._error = self._error, None
            raise error
        return self._return_value

    def _enter_async(self, loop: asyncio.AbstractEventLoop, driver: EventDriver) -> None:
        if self._running:
            raise RuntimeError("the app is already running")
        self._loop = loop
        self._ui_thread = threading.get_ident()
        self._wakeup = asyncio.Event()
        self._pumps = {}
        self._ready = deque()
        self._error = None
        driver.enable_wakeups()

    def _leave_async(self) -> None:
        self._resolve_idle()
        self._loop = None
        self._wakeup = None
        self._pumps = {}
        self._ready = deque()

    def _loop_timeout(self, driver: EventDriver) -> Optional[float]:
        timeout = driver.loop_timeout()
        if self.watch_css and self._css_files:
            timeout = 0.25 if timeout is None else min(timeout, 0.25)
        return timeout

    def _on_ready(self) -> None:
        if self._wakeup is not None:
            self._wakeup.set()

    def _kick(self) -> None:
        """Make the asyncio loop run a pass soon (app thread only)."""
        if self._wakeup is not None:
            self._wakeup.set()

    async def _wait(self, timeout: Optional[float]) -> None:
        assert self._wakeup is not None
        if self._wakeup.is_set():
            return
        try:
            await asyncio.wait_for(self._wakeup.wait(), timeout)
        except asyncio.TimeoutError:
            pass

    async def _service(self) -> None:
        """One pass: posted messages, then every queued input, then runtime events."""
        assert self._driver is not None and self._wakeup is not None
        self._wakeup.clear()
        while self._call("poll_posted") is not None:
            pass  # the app layer only wakes the session; it posts nothing of its own
        while not self._exit:
            routed = self._driver.poll(0.0)
            self._process(routed)
            await self._settle()
            if routed is None:
                break

    def _resolve_idle(self) -> None:
        waiters, self._idle_waiters = self._idle_waiters, []
        for waiter in waiters:
            if not waiter.done():
                waiter.set_result(None)

    async def _until_idle(self) -> None:
        """Wait until the loop has handled everything queued so far (tests)."""
        loop = self._loop
        if loop is None or not self._running:
            return
        waiter: "asyncio.Future[None]" = loop.create_future()
        self._idle_waiters.append(waiter)
        self._kick()
        await waiter

    def _is_idle(self) -> bool:
        """No handler is running or held back, so tests may look at the result."""
        return not (self._pumps or self._ready or self._detached or self._messages)

    async def _settle(self) -> None:
        """Handle queued messages, finished handlers and ``call_later`` callbacks, then flush.

        Handlers that return an awaitable run as tasks in their node's pump;
        the loop goes on with other work and continues the pump when the task
        finishes (see :mod:`._pump`).
        """
        while not self._exit:
            if self._ready:
                self._continue_pump(self._ready.popleft())
                continue
            if self._messages:
                self._drain_messages()
                continue
            if self._call_later and self._running:
                self._run_call_later()
                continue
            if self._running:
                self._flush()
            if not (self._ready or self._messages or (self._call_later and self._running)):
                return

    # Message pumps --------------------------------------------------------------

    def _pump(self, node: DOMNode) -> Pump:
        pump = self._pumps.get(id(node))
        if pump is None:
            pump = self._pumps[id(node)] = Pump(node)
        return pump

    def _busy(self, node: DOMNode) -> bool:
        pump = self._pumps.get(id(node))
        return pump is not None and pump.busy

    def _own_pump(self, pump: Pump) -> bool:
        """Whether the running code is ``pump``'s own handler task."""
        if pump.task is None:
            return False
        try:
            return asyncio.current_task() is pump.task
        except RuntimeError:  # no running loop
            return False

    def _hold(self, pump: Pump, item: Any) -> None:
        """Queue ``item`` behind ``pump``'s work (in front, from the pump's own handler)."""
        (pump.next if self._own_pump(pump) else pump.queue).append(item)

    def _pump_call(self, node: DOMNode, callback: Callable[..., Any], *args: Any,
                   key: Any = None, **kwargs: Any) -> None:
        """Call ``callback`` in ``node``'s pump: now if it is free, else after its queued work."""
        if self._busy(node):
            pump = self._pump(node)
            if key is None or not pump.holds(key):
                self._hold(pump, Call(callback, args, kwargs, key))
            return
        self._handle_result(callback(*args, **kwargs), node)

    def _start_handler(self, pump: Pump, awaitable: Awaitable[Any],
                       resume: Optional[Delivery]) -> None:
        assert self._loop is not None
        token = _IN_HANDLER.set(True)
        try:
            task = asyncio.ensure_future(awaitable)
        finally:
            _IN_HANDLER.reset(token)
        pump.task = task
        pump.resume = resume

        def finished(done: "asyncio.Future[Any]") -> None:
            if pump.task is done and self._pumps.get(id(pump.node)) is pump:
                self._ready.append(pump)
                self._kick()

        task.add_done_callback(finished)

    def _continue_pump(self, pump: Pump) -> None:
        """A pump's handler finished: continue its message, then its queued work."""
        task, resume = pump.task, pump.resume
        pump.task = pump.resume = None
        if task is not None and task.done():
            if task.cancelled():
                resume = None
            else:
                error = task.exception()
                if error is not None:
                    self._fail(error)
                    return
        if resume is not None:
            self._advance(resume)
        self._run_pump(pump)

    def _run_pump(self, pump: Pump) -> None:
        """Run ``pump``'s queued work until a handler awaits or nothing is left."""
        while pump.task is None and not self._exit:
            if pump.next:
                item = pump.next.popleft()
            elif pump.queue:
                item = pump.queue.popleft()
            else:
                break
            if isinstance(item, Delivery):
                self._advance(item)
            elif isinstance(item, Await):
                self._start_handler(pump, item.awaitable, item.resume)
            elif isinstance(item, Call):
                result = item.callback(*item.args, **item.kwargs)
                if inspect.isawaitable(result):
                    self._start_handler(pump, result, None)
            else:
                self._start_handler(pump, item, None)
        if not pump.busy and self._pumps.get(id(pump.node)) is pump:
            del self._pumps[id(pump.node)]

    def _cancel_pump(self, node: DOMNode) -> None:
        """Cancel ``node``'s running handler and drop its queued work (it unmounted)."""
        pump = self._pumps.pop(id(node), None)
        if pump is not None:
            pump.discard()

    def _cancel_pumps(self) -> None:
        pumps, self._pumps = list(self._pumps.values()), {}
        self._ready.clear()
        for pump in pumps:
            pump.discard()

    def _run_detached(self, result: Any) -> None:
        """Run an awaitable outside every pump (``on_unmount``, thread-call results)."""
        if not inspect.isawaitable(result):
            return
        if self._final is not None:
            self._final.append(result)
            return
        if self._loop is None:
            self._handle_result(result)  # raises: async handlers need the loop
            return
        task = asyncio.ensure_future(result)
        self._detached.add(task)

        def finished(done: "asyncio.Future[Any]") -> None:
            self._detached.discard(done)
            if not done.cancelled() and done.exception() is not None:
                self._fail(cast(BaseException, done.exception()))
            self._kick()

        task.add_done_callback(finished)

    def _fail(self, error: BaseException) -> None:
        """End the app because a handler or worker raised; :meth:`run` re-raises ``error``."""
        if self._error is None:
            self._error = error
        self._return_value = None
        self.return_code = 1
        self._exit = True
        self._kick()

    async def _shutdown_async(self, driver: EventDriver) -> None:
        self.workers.cancel_all()
        self._cancel_pumps()
        if self._driver is None:
            self._release_thread_calls()
            driver.close()
            return
        try:
            if self._running:
                self._final = []
                for screen in reversed(self._screen_stack):
                    self._unmount(screen)
                self._run_detached(self.on_unmount())
                final, self._final = self._final, None
                for item in final:
                    try:
                        await item
                    except Exception as error:
                        if self._error is None:
                            self._error = error
            detached, self._detached = list(self._detached), set()
            for task in detached:
                task.cancel()
        finally:
            self._final = None
            self._running = False
            self._driver = None
            self._screen_stack = []
            self._after_flush = []
            self._release_thread_calls()
            driver.close()

    def _event_loop(self) -> Optional[asyncio.AbstractEventLoop]:
        return self._loop

    def _on_ui_thread(self) -> bool:
        return self._ui_thread is None or threading.get_ident() == self._ui_thread

    @asynccontextmanager
    async def run_test(self: AppT, *, size: Tuple[int, int] = (80, 24),
                       thread_waiter: Optional[bool] = None,
                       screen_reader: bool = False) -> AsyncIterator["Pilot[AppT]"]:
        """Run the app headless on the current asyncio loop and yield a :class:`Pilot`.

        ``async with app.run_test(size=(80, 24)) as pilot:`` then ``await
        pilot.press("+")``, ``await pilot.click("#inc")`` and ``await
        pilot.pause()``. The app runs its real asyncio loop in a task; the
        session clock moves only through ``await pilot.advance(seconds)``,
        so timers are deterministic. Leaving the block exits the app and
        re-raises any exception a handler or worker raised.
        ``thread_waiter=True`` waits on the session handle in a helper
        thread, as Windows does, on any platform. ``screen_reader=True``
        runs the app in the screen-reader mode, so
        ``pilot.screen_reader_transcript()`` returns what a reader hears.
        """
        from ._pilot import Pilot
        session = _open_session(True, size, screen_reader, False)
        driver = ManualDriver(session)
        started: "asyncio.Future[None]" = asyncio.get_running_loop().create_future()
        self._idle_waiters.append(started)
        task = asyncio.ensure_future(self._run_async_with(driver, thread_waiter=thread_waiter))
        first: Set["asyncio.Future[Any]"] = {task, started}
        await asyncio.wait(first, return_when=asyncio.FIRST_COMPLETED)
        if task.done():
            task.result()
        try:
            yield Pilot(self, session, task)
        finally:
            if not task.done():
                if not self._exit:
                    self.exit()
                self._kick()
            await task

    async def push_screen_wait(self, screen: Union[Screen, str]) -> Any:
        """Push ``screen``, wait until it is dismissed and return its result.

        Await it from a worker (``@work``) or another task, not from an
        ``async def`` handler: the message pump waits for that handler, so
        the screen could never be dismissed.
        """
        if _IN_HANDLER.get():
            raise RuntimeError("push_screen_wait() must be awaited from a worker (@work) or "
                               "another task: the message pump waits for this handler, so the "
                               "screen could never be dismissed")
        loop = asyncio.get_running_loop()
        future: "asyncio.Future[Any]" = loop.create_future()

        def dismissed(result: Any) -> None:
            if not future.done():
                future.set_result(result)

        self.push_screen(screen, dismissed)
        return await future

    @contextmanager
    def headless(self, size: Tuple[int, int] = (80, 24), *,
                 screen_reader: bool = False) -> Iterator["AppPilot"]:
        """Mount the app headless and yield a :class:`AppPilot` to drive it from tests.

        The session clock moves only through ``pilot.advance(seconds)``, so
        timers are deterministic. ``screen_reader=True`` runs it in the
        screen-reader mode.
        """
        session = _open_session(True, size, screen_reader, False)
        driver = ManualDriver(session)
        try:
            self._start(driver)
            yield AppPilot(self, session)
        finally:
            self._shutdown()

    def _exiting(self) -> bool:
        return self._exit

    def exit(self, result: Optional[R] = None, return_code: int = 0) -> None:
        """Stop the app; :meth:`run` returns ``result``."""
        self._return_value = result
        self.return_code = return_code
        self._exit = True
        self._driver_wake()

    def _start(self, driver: EventDriver) -> None:
        if self._running:
            raise RuntimeError("the app is already running")
        self._driver = driver
        self._ui_thread = threading.get_ident()
        self._running = True
        self._exit = False
        inspected = self._call("inspect")
        self._size = Size(int(inspected["columns"]), int(inspected["rows"]))
        if self._reduced_motion is not None:
            self._call("reduced_motion", enabled=self._reduced_motion)
        if self.THEME is not None:
            self._call("switch_theme", name=self.THEME)
        else:
            # Fallback tokens sit below any palette, so a later theme switch
            # (toggle_dark) replaces every one of them.
            for name, color in DEFAULT_TOKENS.items():
                self._call("token", name=name, color=color, fallback=True)
        self._call("set_title", title=self._title)
        if self._sub_title:
            self._call("set_subtitle", subtitle=self._sub_title)
        base = self._base_screen
        base._runtime_name = "root"
        self._screen_stack = [base]
        self._mount(base, None)
        base._dirty = True
        self._register_bindings(self, "global")
        if self.ENABLE_COMMAND_PALETTE:
            self._call("set_command_providers", providers=["app"])
            self._call("register_binding", scope="global", binding={
                "shortcut": parse_key(self.COMMAND_PALETTE_BINDING),
                "action": self._action_id(self, "command_palette"), "label": ""})
        self._flush()
        self._init_reactives()
        self._handle_result(self.on_mount())
        self._flush()

    def _shutdown(self) -> None:
        self.workers.cancel_all()
        driver = self._driver
        if driver is None:
            return
        try:
            if self._running:
                for screen in reversed(self._screen_stack):
                    self._unmount(screen)
                self._handle_result(self.on_unmount())
        finally:
            self._running = False
            self._driver = None
            self._screen_stack = []
            self._after_flush = []
            self._release_thread_calls()
            driver.close()

    def _driver_wake(self) -> None:
        if self._wakeup is not None and self._on_ui_thread():
            self._wakeup.set()
        elif self._driver is not None:
            self._driver.wake()

    def _call(self, op: str, **fields: Any) -> Any:
        driver = self._driver
        if driver is None:
            raise RuntimeError("the app is not running")
        if self.operation_log is not None:
            self.operation_log.append({"op": op, **fields})
        return driver.call(op, **fields)

    # The loop -----------------------------------------------------------------------

    def _step(self, timeout: float) -> Optional[Dict[str, Any]]:
        """Wait for one input, then handle everything the runtime queued."""
        assert self._driver is not None
        routed = self._driver.poll(timeout)
        self._process(routed)
        return routed

    def _process(self, routed: Optional[Dict[str, Any]]) -> None:
        """Dispatch one routed input and drain the runtime's event queues."""
        self._run_thread_calls()
        if routed is not None:
            self._process_routed(routed)
        self._drain_runtime()
        self._run_call_later()
        self._check_css_files()
        self._flush()

    def _process_routed(self, routed: Dict[str, Any]) -> None:
        interaction = routed.get("input") or {}
        outcome = routed.get("outcome") or {}
        kind = outcome.get("kind")
        if interaction.get("kind") == "resize":
            self._size = Size(int(interaction["columns"]), int(interaction["rows"]))
            self._queue_message(Resize(self._size), self)
        if kind == "action":
            self._dispatch_action_id(int(outcome["action"]))
        elif kind == "quit":
            escape = interaction.get("kind") == "key" and interaction.get("key") == "escape"
            if escape and len(self._screen_stack) > 1:
                self.pop_screen()
            else:
                self.exit()
        elif interaction.get("kind") == "key" and interaction.get("phase", "press") != "release":
            name, character = key_name(interaction)
            target = self._widgets.get(routed.get("target") or -1)
            self._queue_message(Key(name, character), target or self.screen)

    def _drain_runtime(self) -> None:
        while True:
            event = self._call("poll_widget")
            if event is None:
                break
            widget = self._widgets.get(int(event["key"]))
            if widget is not None and widget.is_mounted:
                widget._on_widget_outcome(event["outcome"])
                self._drain_messages()
        transitions = self._call("poll_focus_events")
        while transitions is not None:
            for entry in transitions:
                component = int(entry["component"]["key"])
                widget = self._widgets.get(component)
                if entry["kind"] == "focus":
                    self._focused_key = component
                    if widget is not None:
                        self._queue_message(Focus(), widget)
                elif entry["kind"] == "blur":
                    if self._focused_key == component:
                        self._focused_key = None
                    if widget is not None:
                        self._queue_message(Blur(), widget)
            transitions = self._call("poll_focus_events")
        self._sync_text_focus()
        navigated = False
        while self._call("poll_navigation") is not None:
            navigated = True
        if navigated:
            self._reconcile_screens()
        while True:
            event = self._call("poll_runtime")
            if event is None:
                break
            if event.get("kind") == "timer":
                timer = self._timers.get(int(event["action"]))
                if timer is not None and not timer._stopped:
                    self._pump_call(timer.owner, timer._fire, key=timer)
        self._drain_messages()

    def _run_call_later(self) -> None:
        while self._call_later:
            pending, self._call_later = self._call_later, []
            for owner, callback, args, kwargs in pending:
                self._pump_call(owner, callback, *args, **kwargs)
            self._drain_messages()

    def _handle_result(self, result: Any, node: Optional[DOMNode] = None) -> None:
        """Run an awaitable handler result in ``node``'s message pump (the app's by default).

        The pump awaits its node's handlers one at a time, in order, and holds
        back that node's further work until they finish; other nodes go on.
        """
        if not inspect.isawaitable(result):
            return
        if self._loop is None:
            close = getattr(result, "close", None)
            if close is not None:
                close()
            raise TypeError("async handlers need the asyncio loop: start the app with run(), "
                            "run_async() or run_test(), not run_sync() or headless()")
        pump = self._pump(self if node is None else node)
        if pump.busy:
            self._hold(pump, result)
        else:
            self._start_handler(pump, result, None)
        self._kick()

    # Messages --------------------------------------------------------------------

    def _queue_message(self, message: Message, origin: DOMNode) -> None:
        if message._sender is None and isinstance(origin, Widget):
            message._sender = origin
        self._messages.append((message, origin))
        self._kick()

    def _drain_messages(self) -> None:
        while self._messages:
            message, origin = self._messages.popleft()
            self._advance(Delivery(message, origin))

    def _advance(self, delivery: Delivery) -> None:
        """Deliver a message from its current node upwards until a handler awaits.

        A node whose pump is busy holds the message back until its earlier
        work is done; an awaited handler parks the rest of the message (its
        node's remaining handlers, then the ancestors) until it finishes.
        """
        message = delivery.message
        while True:
            node = delivery.node
            if node is None:
                break
            if delivery.handlers is None:
                if not delivery.entered and self._busy(node):
                    delivery.entered = True
                    self._pump(node).queue.append(delivery)
                    return
                delivery.handlers = node._message_handlers(message)
            for handler in delivery.handlers:
                result = call_with_optional(handler, message)
                if inspect.isawaitable(result):
                    if self._loop is None:
                        self._handle_result(result)  # raises: async handlers need the loop
                    pump = self._pump(node)
                    if pump.task is None:
                        self._start_handler(pump, result, delivery)
                    else:  # a handler of this message started another task here
                        pump.next.appendleft(Await(result, delivery))
                    self._kick()
                    return
            if message.is_stopped or not message.bubble:
                break
            delivery.node = node._message_parent()
            delivery.handlers = None
            delivery.entered = False
        control = message.control
        if not message.is_prevented and control is not None:
            control._message_default(message)

    # Rendering -----------------------------------------------------------------

    def _next_key(self) -> int:
        return next(self._keys)

    def _mount(self, widget: Widget, parent: Optional[Widget]) -> None:
        """Compose ``widget`` and its descendants and queue them for the runtime."""
        widget._parent = parent if parent is not None else widget._parent
        widget._app = self
        if widget._key is None:
            widget._key = self._next_key()
        if not widget._composed:
            widget._composed = True
            composed = compose(widget)
            previous = widget._previous
            if previous is not None:
                _transfer_keys(list(previous._children), composed)
                widget._previous = None
            for child in composed:
                widget._add_child(child)
        for child in widget._children:
            self._mount(child, widget)
        self._widgets[widget._key] = widget
        for cls in type(widget).__mro__:
            if isinstance(cls, type) and issubclass(cls, Widget):
                self._used_types.setdefault(cls, None)
        self._pending_mounts.append(widget)

    def _unmount(self, widget: Widget) -> None:
        """Forget ``widget`` and its descendants and run their ``on_unmount``."""
        for child in list(widget._children):
            self._unmount(child)
        if widget._key is not None and self._widgets.get(widget._key) is widget:
            del self._widgets[widget._key]
        if widget in self._pending_mounts:
            self._pending_mounts.remove(widget)
        self._refresh_queue.pop(id(widget), None)
        self.workers.cancel_node(widget)
        self._cancel_pump(widget)
        for timer in list(self._timers.values()):
            if timer.owner is widget:
                timer._finish()
        widget._pending_timers.clear()
        was_mounted = widget._mounted
        widget._mounted = False
        widget._last_shallow = None
        if was_mounted:
            self._run_detached(widget.on_unmount())

    def _structure_changed(self, widget: Widget) -> None:
        try:
            screen = widget.screen
        except MountError:
            return
        screen._dirty = True
        self._kick()

    def _queue_refresh(self, widget: Widget) -> None:
        self._refresh_queue[id(widget)] = widget
        self._kick()

    def _flush(self) -> None:
        """Send pending changes, then complete mounts, until nothing changes."""
        if not self._running:
            return
        for _ in range(64):
            self._sync_stylesheet()
            changed = self._send_changes()
            if self._pending_mounts:
                mounts, self._pending_mounts = self._pending_mounts, []
                for widget in mounts:
                    self._complete_mount(widget)
                changed = True
            if self._messages:
                self._drain_messages()
                changed = True
            if not changed:
                break
        while self._after_flush:
            waiting, self._after_flush = self._after_flush, []
            for action in waiting:
                action()
        if self._focus_request is not None:
            (target,), self._focus_request = self._focus_request, None
            if target is None:
                pass
            elif target.is_mounted and target._key is not None and target.screen is self.screen:
                self._call("focus", key=target._key)
                self._drain_runtime()

    def _send_changes(self) -> bool:
        updates: List[Tuple[Screen, Dict[str, Any]]] = []
        queued, self._refresh_queue = list(self._refresh_queue.values()), {}
        for widget in queued:
            if not widget.is_mounted or widget._last_shallow is None:
                continue
            try:
                screen = widget.screen
            except MountError:
                continue
            if screen._dirty:
                continue
            new, old = widget._shallow_node(), widget._last_shallow
            if new == old:
                continue
            changed = {name for name in set(old) | set(new) if old.get(name) != new.get(name)}
            if changed <= _UPDATABLE and screen is self.screen and \
                    ("text" not in changed or new["kind"] in ("label", "button")):
                for name in sorted(changed):
                    updates.append((screen, {"property": name, "key": widget._key,
                                             "value": new.get(name)}))
                widget._last_shallow = dict(new)
            else:
                screen._dirty = True
        sent = False
        # Bottom to top, so screens pushed in one go reach the runtime in order.
        for screen in list(self._screen_stack):
            if not screen._dirty:
                continue
            screen._dirty = False
            root = screen._build()
            sent = True
            if screen._runtime_name is None:
                screen._runtime_name = f"{type(screen).__name__.lower()}-{screen._key}"
                kind: Any = "screen"
                if isinstance(screen, ModalScreen):
                    kind = {"modal": {"bounds": screen.modal_bounds(*self._size)}}
                self._call("push_screen", name=screen._runtime_name, screen=kind, root=root)
                self._register_bindings(screen, "screen")
            elif screen is self.screen:
                self._call("submit", root=root)
            else:
                self._call("replace_screen", name=screen._runtime_name, root=root)
        changes = [change for screen, change in updates if not screen._dirty]
        if changes:
            self._call("update", changes=changes)
            sent = True
        return sent

    def _complete_mount(self, widget: Widget) -> None:
        if widget._mounted or widget._app is not self:
            return
        widget._mounted = True
        if widget.BINDINGS and not isinstance(widget, Screen):
            self._register_bindings(widget, {"component": widget._key})
        widget._init_reactives()
        for timer in list(widget._pending_timers):
            widget._pending_timers.remove(timer)
            self._start_timer(timer)
        widget._on_mounted()
        self._handle_result(widget.on_mount(), widget)
        if isinstance(widget, Screen) and widget.AUTO_FOCUS:
            matches = widget.query(widget.AUTO_FOCUS)
            if matches:
                matches[0].focus()

    def _sync_stylesheet(self) -> None:
        css = self._stylesheet_source()
        if css == self._stylesheet:
            return
        reply = self._call("stylesheet", css=css)
        diagnostic = reply.get("diagnostic") if isinstance(reply, dict) else None
        previous, self._stylesheet = self._stylesheet, css
        if diagnostic is not None:
            error = self._stylesheet_error(diagnostic["message"], int(diagnostic["offset"]), css)
            if previous is None:
                raise error
            self.notify(str(error), title="Stylesheet error", severity="error")

    def _css_paths(self) -> List[Path]:
        value = self.CSS_PATH
        if value is None:
            return []
        values = [value] if isinstance(value, (str, os.PathLike)) else list(value)
        defining = sys.modules.get(type(self).__module__)
        filename = getattr(defining, "__file__", None)
        base = Path(str(filename)).resolve().parent if filename else Path.cwd()
        return [base / Path(item) for item in values]

    def _css_file(self, path: Path) -> str:
        cached = self._css_files.get(path)
        if cached is None:
            cached = (path.stat().st_mtime, path.read_text(encoding="utf-8"))
            self._css_files[path] = cached
        return cached[1]

    def _stylesheet_source(self) -> str:
        identity = (len(self._used_types), tuple(type(screen) for screen in self._screen_stack),
                    self._css_version)
        if identity == self._stylesheet_identity and self._stylesheet_text is not None:
            return self._stylesheet_text
        parts: List[Tuple[str, str]] = [("the app layer", BASE_CSS)]
        for cls in self._css_order():
            if "DEFAULT_CSS" in vars(cls) and cls.DEFAULT_CSS:
                parts.append((f"{cls.__name__}.DEFAULT_CSS", cls.DEFAULT_CSS))
        for path in self._css_paths():
            parts.append((str(path), self._css_file(path)))
        if self.CSS:
            parts.append((f"{type(self).__name__}.CSS", self.CSS))
        seen = set()
        for screen in self._screen_stack:
            cls = type(screen)
            if cls not in seen and "CSS" in vars(cls) and cls.CSS:
                seen.add(cls)
                parts.append((f"{cls.__name__}.CSS", cls.CSS))
        names = widget_type_names()
        chunks: List[str] = []
        self._stylesheet_parts = []
        offset = 0
        for label, text in parts:
            rewritten = rewrite_type_selectors(text, names)
            self._stylesheet_parts.append((label, offset, rewritten))
            chunks.append(rewritten)
            offset += len(rewritten) + 1
        self._stylesheet_identity = identity
        self._stylesheet_text = "\n".join(chunks)
        return self._stylesheet_text

    def _stylesheet_error(self, message: str, offset: int, css: str) -> StylesheetError:
        """Locate a diagnostic byte offset in the source that produced it."""
        position = len(css.encode("utf-8")[:offset].decode("utf-8", "ignore"))
        label, start, text = "the stylesheet", 0, css
        for part in self._stylesheet_parts:
            if part[1] <= position:
                label, start, text = part
        local = position - start
        line = text.count("\n", 0, local) + 1
        column = local - (text.rfind("\n", 0, local) + 1) + 1
        return StylesheetError(message, label, line, column)

    def _css_order(self) -> List[Type[Widget]]:
        """Used widget classes, base classes before subclasses."""
        ordered: List[Type[Widget]] = []
        for cls in self._used_types:
            for base in reversed(cls.__mro__):
                if isinstance(base, type) and issubclass(base, Widget) and base not in ordered:
                    ordered.append(base)
        return ordered

    def _check_css_files(self) -> None:
        """Reload changed ``CSS_PATH`` files when ``watch_css`` is set."""
        if not self.watch_css or not self._css_files:
            return
        now = time.monotonic()
        if now < self._css_next_check:
            return
        self._css_next_check = now + 0.25
        for path, (mtime, _) in list(self._css_files.items()):
            try:
                current = path.stat().st_mtime
            except OSError:
                continue
            if current != mtime:
                del self._css_files[path]
                self._css_version += 1

    # Focus ----------------------------------------------------------------------------

    def _focus(self, widget: Optional[Widget]) -> None:
        self._focus_request = (widget,)
        if self._running and widget is not None and widget.is_mounted \
                and not self._pending_mounts and not self.screen._dirty:
            self._flush()

    def set_focus(self, widget: Optional[Widget]) -> None:
        """Give keyboard focus to ``widget``, or clear focus with ``None``."""
        self._focus(widget)

    # Screens ----------------------------------------------------------------------

    def install_screen(self, screen: Screen, name: str) -> None:
        """Register ``screen`` under ``name`` for :meth:`push_screen` and the screen actions."""
        self._installed[name] = screen

    def _resolve_screen(self, screen: Union[Screen, str]) -> Screen:
        if isinstance(screen, Screen):
            return screen
        if screen in self._installed:
            return self._installed[screen]
        factory = self.SCREENS.get(screen)
        if factory is None:
            raise KeyError(f"no screen named {screen!r}")
        made = factory()
        self._installed[screen] = made
        return made

    def push_screen(self, screen: Union[Screen, str],
                    callback: Optional[Callable[[Any], Any]] = None) -> None:
        """Show ``screen`` above the current one.

        ``callback`` receives the result passed to :meth:`pop_screen` or
        :meth:`Screen.dismiss` (``None`` when Escape dismisses a modal).
        """
        target = self._resolve_screen(screen)
        if target in self._screen_stack:
            raise MountError(f"{target!r} is already on the screen stack")
        target._callback = callback
        target._runtime_name = None
        target._app = self
        target._parent = None
        self._screen_stack.append(target)
        self._mount(target, None)
        target._dirty = True
        if self._running:
            self._flush()

    def pop_screen(self, result: Any = None) -> None:
        """Remove the active screen and hand ``result`` to its callback."""
        if len(self._screen_stack) <= 1:
            raise MountError("the base screen cannot be popped")
        screen = self._screen_stack[-1]
        if screen._runtime_name is not None:
            self._call("pop_screen")
        self._finish_pop(screen, result)

    def _finish_pop(self, screen: Screen, result: Any) -> None:
        self._screen_stack.remove(screen)
        self._unmount(screen)
        screen._composed = False
        screen._children = []
        screen._key = None
        screen._runtime_name = None
        callback, screen._callback = screen._callback, None
        self._drain_runtime()
        if callback is not None:
            self._handle_result(call_with_optional(callback, result))
        self._flush()

    def switch_screen(self, screen: Union[Screen, str]) -> None:
        """Replace the active pushed screen with ``screen``."""
        if len(self._screen_stack) > 1:
            self.pop_screen()
        self.push_screen(screen)

    def _reconcile_screens(self) -> None:
        names = self._call("screen_stack")
        while len(self._screen_stack) > max(1, len(names)):
            top = self._screen_stack[-1]
            if top._runtime_name in names:
                break
            self._finish_pop(top, None)

    # Bindings and actions ----------------------------------------------------------

    def _action_id(self, owner: DOMNode, action: str) -> int:
        identity = (id(owner), action)
        found = self._action_ids.get(identity)
        if found is None:
            found = next(self._action_counter)
            self._action_ids[identity] = found
            self._actions[found] = (owner, action)
        return found

    def _bindings_of(self, owner: DOMNode) -> List[Binding]:
        merged: Dict[str, Binding] = {}
        for cls in reversed(type(owner).__mro__):
            for binding in make_bindings(vars(cls).get("BINDINGS", ())):
                for key in binding.keys():
                    merged[key] = binding
        return list(merged.values())

    def _register_bindings(self, owner: DOMNode, scope: Any) -> None:
        registered = set()
        for binding in self._bindings_of(owner):
            action = self._action_id(owner, binding.action)
            for key in binding.keys():
                if key in registered:
                    continue
                registered.add(key)
                entry: Dict[str, Any] = {
                    "shortcut": parse_key(key), "action": action,
                    "label": binding.description if binding.show else "",
                }
                if binding.priority:
                    entry["priority"] = 1
                if binding.id is not None:
                    entry["id"] = binding.id
                fields: Dict[str, Any] = {"scope": scope, "binding": entry}
                if binding.key_display is not None:
                    fields["presentation"] = {"display": binding.key_display}
                self._call("register_binding", **fields)
                shortcut = entry["shortcut"]
                if scope in ("global", "screen") and "modifiers" not in shortcut \
                        and isinstance(shortcut["key"], dict) and "character" in shortcut["key"]:
                    owner_screen = owner if isinstance(owner, Screen) else None
                    self._printable.append((scope, shortcut, owner_screen))
                    if self._text_focus:
                        self._call("set_binding_availability", scope=scope, shortcut=shortcut,
                                   availability="hidden")

    def _sync_text_focus(self) -> None:
        """Let a focused text control receive printable keys bound by the app or screen.

        The runtime dispatches a binding before the focused control sees the
        key, so while an ``Input`` or ``TextArea`` has focus the app hides its
        printable, unmodified app and screen bindings, as Textual does.
        """
        focused = self.focused
        text_focus = focused is not None and getattr(focused, "_consumes_text", False)
        if text_focus == self._text_focus:
            return
        self._text_focus = text_focus
        availability = "hidden" if text_focus else "enabled"
        active = self.screen
        self._printable = [entry for entry in self._printable
                           if entry[2] is None or entry[2] in self._screen_stack]
        for scope, shortcut, owner_screen in self._printable:
            if owner_screen is None or owner_screen is active:
                self._call("set_binding_availability", scope=scope, shortcut=shortcut,
                           availability=availability)

    def _dispatch_action_id(self, action: int) -> None:
        found = self._actions.get(action)
        if found is not None:
            owner, text = found
            self._run_action(text, owner)
            return
        widget = self._widgets.get(action)
        if widget is not None and widget.is_mounted:
            widget._on_activate()
            self._drain_messages()

    def _run_action(self, action: str, default: DOMNode) -> None:
        match = _ACTION.match(action)
        if match is None:
            raise ActionError(f"invalid action {action!r}")
        namespace, name, arguments = match.groups()
        args: Tuple[Any, ...] = ()
        if arguments and arguments.strip():
            args = tuple(ast.literal_eval(f"({arguments},)"))
        target: Optional[DOMNode]
        if namespace == "app":
            target = self
        elif namespace == "screen":
            target = self.screen
        elif namespace == "focused":
            target = self.focused or self.screen
        elif namespace is None:
            target = default
        else:
            raise ActionError(f"unknown action namespace {namespace!r} in {action!r}")
        node: Optional[DOMNode] = target
        while node is not None:
            method = getattr(node, f"action_{name}", None)
            if method is not None:
                self._pump_call(node, method, *args)
                self._drain_messages()
                return
            if namespace is not None:
                break
            node = node._message_parent()
        raise ActionError(f"no action_{name}() for {action!r} on {target!r}")

    def run_action(self, action: str) -> None:
        """Run an action string such as ``"app.quit"`` or ``"toggle_class('#panel', 'open')"``."""
        self._run_action(action, self)

    def get_commands(self) -> Iterable[Command]:
        """The command palette entries: every shown, described binding, then Quit.

        Override it to offer more commands; each :class:`Command` names an
        action string that runs when the entry is chosen.
        """
        seen = set()
        owners: List[DOMNode] = [self, self.screen]
        for owner in owners:
            for binding in self._bindings_of(owner):
                if binding.description and binding.show and binding.action not in seen:
                    seen.add(binding.action)
                    prefix = "screen." if owner is not self else "app."
                    action = binding.action if "." in binding.action else prefix + binding.action
                    yield Command(binding.action, binding.description,
                                  f"{binding.key} key", action)
        if "quit" not in seen:
            yield Command("quit", "Quit", "Quit the application", "app.quit")

    # Built-in actions ----------------------------------------------------------------

    def action_quit(self) -> None:
        """The ``quit`` action: exit the app."""
        self.exit()

    def action_bell(self) -> None:
        """The ``bell`` action: ring the terminal bell."""
        self._call("bell")

    def action_push_screen(self, screen: str) -> None:
        """The ``push_screen`` action: push the installed or registered screen ``screen``."""
        self.push_screen(screen)

    def action_pop_screen(self) -> None:
        """The ``pop_screen`` action: pop the active screen."""
        self.pop_screen()

    def action_switch_screen(self, screen: str) -> None:
        """The ``switch_screen`` action: replace the active screen with ``screen``."""
        self.switch_screen(screen)

    def action_toggle_dark(self) -> None:
        """The ``toggle_dark`` action: switch between the light and dark themes."""
        # Without a THEME the app paints with the dark palette's tokens, so an
        # unnamed theme counts as dark and the first toggle goes light.
        state = self._call("theme_state")
        self._call("switch_theme", name="dark" if state.get("name") == "light" else "light")

    def action_notify(self, message: str, title: str = "", severity: str = "information") -> None:
        """The ``notify`` action: show a toast (see :meth:`notify`)."""
        self.notify(message, title=title or None, severity=cast(Severity, severity))

    def action_focus(self, widget_id: str) -> None:
        """The ``focus`` action: focus the widget with id ``widget_id``."""
        self.query_one(f"#{widget_id}").focus()

    def action_add_class(self, selector: str, name: str) -> None:
        """The ``add_class`` action: add class ``name`` to every widget matching ``selector``."""
        for widget in self.query(selector):
            widget.add_class(name)

    def action_remove_class(self, selector: str, name: str) -> None:
        """The ``remove_class`` action: remove class ``name`` from every widget matching ``selector``."""
        for widget in self.query(selector):
            widget.remove_class(name)

    def action_toggle_class(self, selector: str, name: str) -> None:
        """The ``toggle_class`` action: toggle class ``name`` on every widget matching ``selector``."""
        for widget in self.query(selector):
            widget.toggle_class(name)

    def action_command_palette(self) -> None:
        """The ``command_palette`` action: open the command palette (see :meth:`get_commands`)."""
        from ._palette import CommandPalette
        if isinstance(self.screen, CommandPalette):
            return
        self.push_screen(CommandPalette(), self._command_chosen)

    def _command_chosen(self, action: Optional[int]) -> None:
        if action is not None:
            self._dispatch_action_id(action)

    # Timers and notifications ---------------------------------------------------------

    def _start_timer(self, timer: Timer) -> None:
        owner = timer.owner
        assert owner._key is not None
        action = next(self._action_counter)
        timer._action = action
        millis = max(0, int(round(timer.interval * 1000)))
        fields: Dict[str, Any] = {"owner": owner._key, "delay_ms": millis, "action": action,
                                  "paused": timer._paused}
        if timer.repeating:
            fields["repeat_ms"] = max(1, millis)
            if timer.repeat is not None:
                fields["ticks"] = timer.repeat
        if timer.name is not None:
            fields["name"] = timer.name
        timer._ticket = int(self._call("timer", **fields)["ticket"])
        self._timers[action] = timer

    def set_interval(self, interval: float, callback: Optional[Callable[..., Any]] = None, *,
                     repeat: int = 0, pause: bool = False, name: Optional[str] = None) -> Timer:
        """Call ``callback`` every ``interval`` seconds while the app runs."""
        return self._base_screen.set_interval(interval, callback, repeat=repeat, pause=pause,
                                              name=name)

    def set_timer(self, delay: float, callback: Optional[Callable[..., Any]] = None, *,
                  pause: bool = False, name: Optional[str] = None) -> Timer:
        """Call ``callback`` once after ``delay`` seconds."""
        return self._base_screen.set_timer(delay, callback, pause=pause, name=name)

    def call_later(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> bool:
        """Run ``callback`` after the app's current work, in the app's message pump."""
        return self._schedule_call_later(self, callback, args, kwargs)

    def _schedule_call_later(self, owner: DOMNode, callback: Callable[..., Any],
                             args: Tuple[Any, ...], kwargs: Dict[str, Any]) -> bool:
        self._call_later.append((owner, callback, args, kwargs))
        self._driver_wake()
        return True

    def call_after_refresh(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> bool:
        """Run ``callback`` after the current work; the same as :meth:`call_later`."""
        return self.call_later(callback, *args, **kwargs)

    def call_from_thread(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> Any:
        """Run ``callback`` on the app's thread and return its result; call it from another thread.

        It blocks the calling thread until the app has run the callback (and
        awaited it, if it is a coroutine function), then returns the result
        or raises its exception. It wakes the session through its
        thread-safe waker, so the loop runs the callback at once.
        """
        if self._on_ui_thread():
            raise RuntimeError("call_from_thread() must be called from another thread; "
                               "use call_later() on the app's thread")
        call = self._enqueue_thread_call(callback, args, kwargs, blocking=True)
        assert call.done is not None
        call.done.wait()
        if call.error is not None:
            raise call.error
        return call.result

    def _post_from_thread(self, callback: Callable[..., Any], *args: Any) -> None:
        """Queue ``callback`` for the app's thread without waiting (any thread)."""
        if self._on_ui_thread() and self._running:
            self._handle_result(callback(*args))
            return
        self._enqueue_thread_call(callback, args, {}, blocking=False)

    def _enqueue_thread_call(self, callback: Callable[..., Any], args: Tuple[Any, ...],
                             kwargs: Dict[str, Any], *, blocking: bool) -> _ThreadCall:
        call = _ThreadCall(callback, args, kwargs, blocking)
        with self._thread_lock:
            if not self._running:
                call.finish(error=RuntimeError("the app is not running"))
                return call
            self._thread_calls.append(call)
        # The session's waker makes its wait handle ready, which wakes an idle
        # loop. Without a watched handle, wake the asyncio loop directly too.
        driver = self._driver
        if driver is not None:
            driver.wake()
        loop = self._loop
        if loop is not None and not self._handle_watched:
            try:
                loop.call_soon_threadsafe(self._on_ready)
            except RuntimeError:  # the loop closed
                pass
        return call

    def _run_thread_calls(self) -> None:
        """Run callbacks queued by other threads (app thread)."""
        while True:
            with self._thread_lock:
                if not self._thread_calls:
                    return
                call = self._thread_calls.popleft()
            try:
                result = call.callback(*call.args, **call.kwargs)
            except Exception as error:
                if call.done is None:
                    raise
                call.finish(error=error)
                continue
            if inspect.isawaitable(result) and self._loop is not None:
                self._run_detached(self._finish_thread_call(call, result))
            else:
                call.finish(result)

    @staticmethod
    async def _finish_thread_call(call: _ThreadCall, awaitable: Awaitable[Any]) -> None:
        try:
            result = await awaitable
        except Exception as error:
            if call.done is None:
                raise
            call.finish(error=error)
        else:
            call.finish(result)

    def _release_thread_calls(self) -> None:
        with self._thread_lock:
            calls, self._thread_calls = list(self._thread_calls), deque()
        for call in calls:
            call.finish(error=RuntimeError("the app exited before running the callback"))

    def notify(self, message: str, *, title: Optional[str] = None,
               severity: Severity = "information", timeout: Optional[float] = None) -> None:
        """Show a toast in the lower-right corner (``severity``: information, warning, error)."""
        fields: Dict[str, Any] = {"body": message, "severity": severity}
        if title:
            fields["title"] = title
        if timeout is not None:
            fields["timeout_ms"] = max(1, int(timeout * 1000))
        self._call("notify", **fields)

    def bell(self) -> None:
        """Ring the terminal bell."""
        self._call("bell")

    # Accessibility ----------------------------------------------------------------------

    def announce(self, text: str, *, assertive: bool = False) -> None:
        """Queue ``text`` for screen readers without showing anything (ABI 1.140).

        Polite announcements wait until the reader is idle; ``assertive=True``
        interrupts it, for errors. The screen-reader mode writes them as
        lines (``Alert:`` before an assertive one) and the browser mirror
        sends them to its live regions.
        """
        if not text:
            raise ValueError("an announcement needs text")
        self._call("announce", text=text,
                   politeness="assertive" if assertive else "polite")

    @property
    def reduced_motion(self) -> bool:
        """Whether transitions, animated scrolling and blinking are turned off.

        Set it to turn reduced motion on or off (also before :meth:`run`).
        The screen-reader mode keeps it on. Read it to stop decorative
        animations of your own. ``run(host_preferences=True)`` turns it on
        when ``TERMITE_ACCESSIBILITY`` lists ``reduced-motion``.
        """
        if self._driver is None:
            return bool(self._reduced_motion)
        return bool(self._call("reduced_motion")["enabled"])

    @reduced_motion.setter
    def reduced_motion(self, value: bool) -> None:
        self._reduced_motion = bool(value)
        if self._driver is not None:
            self._call("reduced_motion", enabled=self._reduced_motion)
            self._kick()

    @property
    def screen_reader(self) -> bool:
        """Whether the app runs in the terminal screen-reader mode (see :meth:`run`)."""
        if self._driver is None:
            return False
        return bool(self._call("screen_reader")["enabled"])


def _open_session(headless: bool, size: Optional[Tuple[int, int]], screen_reader: bool,
                  host_preferences: bool) -> Any:
    """Open the app's session, with accessibility options only when asked for."""
    from .. import Session
    accessibility: Dict[str, bool] = {}
    if screen_reader:
        accessibility["screen_reader"] = True
    if host_preferences:
        accessibility["environment"] = True
    if headless:
        columns, rows = size or (80, 24)
        if not accessibility:
            return Session(headless=True, columns=columns, rows=rows)
        return Session(options={
            "backend": "memory", "viewport": {"kind": "headless", "columns": columns, "rows": rows},
            "input": _ALL_INPUT, "accessibility": accessibility})
    options: SessionOptions = {"backend": "crossterm", "viewport": {"kind": "fullscreen"},
                               "input": {"mouse": True, "paste": True}}
    if accessibility:
        options["accessibility"] = accessibility
    return Session(options=options)


class AppPilot:
    """Drive a headless app from a synchronous test: each input runs the app's handlers.

    :meth:`App.headless` yields it. It has the method set of the asynchronous
    :class:`~termite_tui.app.Pilot` that :meth:`App.run_test` yields, without
    ``await``; the input methods return the routed replies.
    """

    def __init__(self, app: App[Any], session: RuntimeSession) -> None:
        from ..testing import SessionPilot

        outer = self

        class _Routed(SessionPilot):
            def send(self, interaction: Dict[str, Any]) -> Optional[Dict[str, Any]]:
                return outer.send(interaction)

        self._app = app
        self.session = session
        self._pilot: SessionPilot = _Routed(session=session)

    @property
    def app(self) -> App[Any]:
        """The app under test."""
        return self._app

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request directly (bypassing the app)."""
        return self._pilot.call(op, **fields)

    def send(self, interaction: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        """Inject one input and let the app handle it; ``None`` if it was refused."""
        if not self.call("inject_interaction", input=interaction)["accepted"]:
            return None
        return self._app._step(0.0)

    def press(self, *keys: str) -> List[Optional[Dict[str, Any]]]:
        """Press keys given as Textual-style names: ``"q"``, ``"enter"``, ``"ctrl+p"``."""
        routed = []
        for key in keys:
            shortcut = parse_key(key)
            routed.append(self.send({"kind": "key", "key": shortcut["key"], "phase": "press",
                                     "modifiers": shortcut.get("modifiers", {})}))
        return routed

    def type(self, text: str) -> None:
        """Type ``text`` one grapheme cluster at a time: a one-character
        cluster as its key, a longer one (an emoji sequence, a letter with
        combining marks) as one ``text`` input."""
        from ..testing import _typed_inputs
        for interaction in _typed_inputs(text):
            self.send(interaction)

    def paste(self, text: str) -> Optional[Dict[str, Any]]:
        """Paste ``text`` as one bracketed paste."""
        return self.send({"kind": "paste", "text": text})

    def text(self, text: str) -> Optional[Dict[str, Any]]:
        """Send committed text that no single key carries (an emoji, an input-method commit)."""
        return self.send({"kind": "text", "text": text})

    def compose(self, phase: "ComposePhase", text: str = "", caret: Optional[int] = None,
                ) -> Optional[Dict[str, Any]]:
        """Send one input-method composition step (see ``termite_tui.testing.SessionPilot.compose``)."""
        from ..testing import compose_input
        return self.send(compose_input(phase, text, caret))

    def _point(self, target: Union[str, Widget, None],
               offset: Tuple[int, int]) -> Tuple[int, int]:
        if target is None:
            return offset
        key = _mounted_key(self._app, target)
        if offset != (0, 0):
            for entry in self.call("inspect")["geometry"]:
                if entry["key"] == key:
                    x, y = entry["bounds"][0], entry["bounds"][1]
                    return x + offset[0], y + offset[1]
            raise LookupError(f"{target!r} is not visible")
        return self._pilot.click_point(key)

    def click(self, target: Union[str, Widget, None] = None,
              offset: Tuple[int, int] = (0, 0)) -> None:
        """Click a widget (an app selector such as ``"#inc"``, or an instance).

        Without ``offset`` the middle of the widget is clicked; with it, the
        cell ``offset`` from its top-left corner. With no target, ``offset``
        is a screen cell.
        """
        column, row = self._point(target, offset)
        for pointer in ({"down": "left"}, {"up": "left"}):
            self.send({"kind": "pointer", "column": column, "row": row, "pointer": pointer})

    def hover(self, target: Union[str, Widget, None] = None,
              offset: Tuple[int, int] = (0, 0)) -> None:
        """Move the pointer over a widget (see :meth:`click` for the arguments)."""
        column, row = self._point(target, offset)
        self.send({"kind": "pointer", "column": column, "row": row, "pointer": "move"})

    def resize(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        """Resize the headless terminal to ``columns`` by ``rows``."""
        return self.send({"kind": "resize", "columns": columns, "rows": rows})

    def resize_terminal(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        """Textual's name for :meth:`resize`."""
        return self.resize(columns, rows)

    def advance(self, seconds: float) -> None:
        """Move the session clock forward and run the timers that fell due."""
        self.call("advance_clock", millis=int(round(seconds * 1000)))
        self._app._process(None)

    def pause(self, delay: Optional[float] = None) -> None:
        """Handle everything that is queued, after waiting ``delay`` real seconds if given."""
        if delay:
            time.sleep(delay)
        self._app._process(None)

    def wait_until(self, predicate: Callable[[], bool], *, timeout: float = 10.0,
                   interval: float = 0.005) -> None:
        """Let the app run until ``predicate()`` is true; raise ``TimeoutError`` after ``timeout``.

        Use it instead of fixed sleeps when a test waits for work on other
        threads, such as ``thread=True`` workers.
        """
        deadline = time.monotonic() + timeout
        while True:
            self._app._process(None)
            if predicate():
                return
            if time.monotonic() >= deadline:
                raise TimeoutError(f"the condition was not met within {timeout} seconds")
            time.sleep(interval)

    def wait_for_workers(self, *, timeout: float = 10.0) -> None:
        """Wait until every running worker has finished, then let the app handle the results."""
        self.wait_until(lambda: not any(worker.is_started for worker in self._app.workers),
                        timeout=timeout)
        self._app._process(None)

    def exit(self, result: Any = None) -> None:
        """Exit the app with ``result``; :meth:`App.headless` shuts it down when the block ends."""
        self._app.exit(result)
        self._app._process(None)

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
        """The accessibility tree of the active screen (see ``termite_tui.testing``)."""
        return self._pilot.accessibility_tree(root=root, bounds=bounds)

    def accessibility_text(self, *, width: Optional[int] = None) -> str:
        """The linear rendering a screen reader hears."""
        return self._pilot.accessibility_text(width=width)

    def accessibility_events(self) -> Dict[str, Any]:
        """Tree changes and announcements since the previous call (the first starts them)."""
        return self._pilot.accessibility_events()

    def accessible(self, target: Union[str, Widget]) -> Dict[str, Any]:
        """The accessibility node of a widget (app selector or instance)."""
        return self._pilot.accessible(_mounted_key(self._app, target))

    def screen_reader_transcript(self) -> List[Dict[str, str]]:
        """The screen-reader lines since the previous call (``headless(screen_reader=True)``)."""
        return self._pilot.screen_reader_transcript()

    def assert_accessibility_snapshot(self, name: str, *,
                                      directory: Optional[Union[str, Path]] = None,
                                      tree: bool = True,
                                      update: Optional["UpdateMode"] = None) -> None:
        """Compare the screen-reader text and tree with ``NAME.a11y.txt`` and ``.a11y.json``."""
        from ..testing import check_accessibility_snapshot
        check_accessibility_snapshot(self._pilot, name, directory=directory, tree=tree,
                                     update=update, _depth=2)


def _mounted_key(app: App[Any], selector: Union[str, Widget]) -> int:
    widget = selector if isinstance(selector, Widget) else app.query_one(selector)
    if widget._key is None or not widget.is_mounted:
        raise LookupError(f"{widget!r} is not mounted")
    return widget._key
