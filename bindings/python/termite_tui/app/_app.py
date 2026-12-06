"""The application: screens, bindings, actions, timers and the event loop."""

from __future__ import annotations

import ast
import itertools
import os
import re
import sys
import time
from collections import deque
from contextlib import contextmanager
from pathlib import Path
from typing import (
    Any, Callable, ClassVar, Deque, Dict, Generic, Iterable, Iterator, List,
    NamedTuple, Optional, Sequence, Tuple, Type, TypeVar, Union, cast, overload,
)

from ._binding import Binding, key_name, make_bindings, parse_key
from ._css import rewrite_type_selectors
from ._driver import EventDriver, HeadlessDriver, ManualDriver, RuntimeSession, TerminalDriver
from ._message import Message, call_with_optional
from ._widget import (
    HIDDEN_CLASS, DOMNode, ModalScreen, MountError, Screen, W, Widget, _transfer_keys, compose,
    widget_type_names,
)

R = TypeVar("R")

#: Colors registered as stylesheet tokens when the app does not switch to a
#: theme, so ``$accent`` and friends work out of the box (Termite's dark palette).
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


class Size(NamedTuple):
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


class Timer:
    """A session-clock timer created by ``set_interval`` or ``set_timer``."""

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
        self._paused = True
        self._control("pause")

    def resume(self) -> None:
        self._paused = False
        self._control("resume")

    def reset(self) -> None:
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
        self._call_later: List[Tuple[Callable[..., Any], Tuple[Any, ...], Dict[str, Any]]] = []
        self._refresh_queue: Dict[int, Widget] = {}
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

    # Public state -------------------------------------------------------------------

    @property
    def screen(self) -> Screen:
        """The active screen."""
        return self._screen_stack[-1] if self._screen_stack else self._base_screen

    @property
    def screen_stack(self) -> Tuple[Screen, ...]:
        return tuple(self._screen_stack)

    @property
    def size(self) -> Size:
        return self._size

    @property
    def is_running(self) -> bool:
        return self._running

    @property
    def return_value(self) -> Optional[R]:
        return self._return_value

    @property
    def focused(self) -> Optional[Widget]:
        """The widget with keyboard focus, if any."""
        return self._widgets.get(self._focused_key) if self._focused_key is not None else None

    @property
    def title(self) -> str:
        return self._title

    @title.setter
    def title(self, value: str) -> None:
        self._title = value
        if self._running:
            self._call("set_title", title=value)

    @property
    def sub_title(self) -> str:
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
        self.screen.mount(*widgets, before=before, after=after)

    def on_mount(self) -> Any:
        """Called once the base screen is mounted."""

    def on_unmount(self) -> Any:
        """Called when the app shuts down."""

    # Running --------------------------------------------------------------------------

    def run(self, *, headless: bool = False,
            size: Optional[Tuple[int, int]] = None) -> Optional[R]:
        """Run the app until :meth:`exit` and return its result.

        On a terminal the app takes the full screen and restores it on exit.
        ``headless=True`` runs off-screen at ``size`` (default 80x24) with the
        session clock following real time, which suits scripted runs.
        """
        from .. import Session
        if headless:
            columns, rows = size or (80, 24)
            session = Session(headless=True, columns=columns, rows=rows)
            driver: EventDriver = HeadlessDriver(session)
        else:
            session = Session(options={
                "backend": "crossterm", "viewport": {"kind": "fullscreen"},
                "input": {"mouse": True, "paste": True}})
            driver = TerminalDriver(session)
        return self._run_with(driver)

    def _run_with(self, driver: EventDriver) -> Optional[R]:
        try:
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

    @contextmanager
    def headless(self, size: Tuple[int, int] = (80, 24)) -> Iterator["AppPilot"]:
        """Mount the app headless and yield a :class:`AppPilot` to drive it from tests.

        The session clock moves only through ``pilot.advance(ms)``, so timers
        are deterministic.
        """
        from .. import Session
        session = Session(headless=True, columns=size[0], rows=size[1])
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
        self._running = True
        self._exit = False
        inspected = self._call("inspect")
        self._size = Size(int(inspected["columns"]), int(inspected["rows"]))
        if self.THEME is not None:
            self._call("switch_theme", name=self.THEME)
        else:
            for name, color in DEFAULT_TOKENS.items():
                self._call("token", name=name, color=color)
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
            driver.close()

    def _driver_wake(self) -> None:
        if self._driver is not None:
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
                    self._handle_result(timer._fire())
        self._drain_messages()

    def _run_call_later(self) -> None:
        while self._call_later:
            pending, self._call_later = self._call_later, []
            for callback, args, kwargs in pending:
                self._handle_result(callback(*args, **kwargs))
            self._drain_messages()

    def _handle_result(self, result: Any) -> None:
        """Hook for handler return values; the asyncio driver schedules awaitables."""
        if hasattr(result, "__await__"):
            close = getattr(result, "close", None)
            if close is not None:
                close()
            raise TypeError("async handlers need the asyncio driver; "
                            "this app runs the synchronous loop")

    # Messages --------------------------------------------------------------------

    def _queue_message(self, message: Message, origin: DOMNode) -> None:
        if message._sender is None and isinstance(origin, Widget):
            message._sender = origin
        self._messages.append((message, origin))

    def _drain_messages(self) -> None:
        while self._messages:
            message, origin = self._messages.popleft()
            node: Optional[DOMNode] = origin
            while node is not None:
                node._handle_message(message)
                if message.is_stopped or not message.bubble:
                    break
                node = node._message_parent()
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
        for timer in list(self._timers.values()):
            if timer.owner is widget:
                timer._finish()
        widget._pending_timers.clear()
        was_mounted = widget._mounted
        widget._mounted = False
        widget._last_shallow = None
        if was_mounted:
            self._handle_result(widget.on_unmount())

    def _structure_changed(self, widget: Widget) -> None:
        try:
            screen = widget.screen
        except MountError:
            return
        screen._dirty = True

    def _queue_refresh(self, widget: Widget) -> None:
        self._refresh_queue[id(widget)] = widget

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
        self._handle_result(widget.on_mount())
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
        self._focus(widget)

    # Screens ----------------------------------------------------------------------

    def install_screen(self, screen: Screen, name: str) -> None:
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
                self._handle_result(method(*args))
                self._drain_messages()
                return
            if namespace is not None:
                break
            node = node._message_parent()
        raise ActionError(f"no action_{name}() for {action!r} on {target!r}")

    def run_action(self, action: str) -> None:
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
        self.exit()

    def action_bell(self) -> None:
        self._call("bell")

    def action_push_screen(self, screen: str) -> None:
        self.push_screen(screen)

    def action_pop_screen(self) -> None:
        self.pop_screen()

    def action_switch_screen(self, screen: str) -> None:
        self.switch_screen(screen)

    def action_toggle_dark(self) -> None:
        state = self._call("theme_state")
        self._call("switch_theme", name="light" if state.get("name") == "dark" else "dark")

    def action_notify(self, message: str, title: str = "", severity: str = "information") -> None:
        self.notify(message, title=title or None, severity=severity)

    def action_focus(self, widget_id: str) -> None:
        self.query_one(f"#{widget_id}").focus()

    def action_add_class(self, selector: str, name: str) -> None:
        for widget in self.query(selector):
            widget.add_class(name)

    def action_remove_class(self, selector: str, name: str) -> None:
        for widget in self.query(selector):
            widget.remove_class(name)

    def action_toggle_class(self, selector: str, name: str) -> None:
        for widget in self.query(selector):
            widget.toggle_class(name)

    def action_command_palette(self) -> None:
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
        self._call_later.append((callback, args, kwargs))
        self._driver_wake()
        return True

    def call_after_refresh(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> bool:
        return self.call_later(callback, *args, **kwargs)

    def call_from_thread(self, callback: Callable[..., Any], *args: Any, **kwargs: Any) -> None:
        """Run ``callback`` on the app's thread at the next loop step; safe from any thread."""
        self._call_later.append((callback, args, kwargs))
        self._driver_wake()

    def notify(self, message: str, *, title: Optional[str] = None,
               severity: str = "information", timeout: Optional[float] = None) -> None:
        """Show a toast in the lower-right corner (``severity``: information, warning, error)."""
        fields: Dict[str, Any] = {"body": message, "severity": severity}
        if title:
            fields["title"] = title
        if timeout is not None:
            fields["timeout_ms"] = max(1, int(timeout * 1000))
        self._call("notify", **fields)

    def bell(self) -> None:
        self._call("bell")


class AppPilot:
    """Drive a headless app from a test: each input runs the app's handlers."""

    def __init__(self, app: App[Any], session: RuntimeSession) -> None:
        from ..testing import Pilot

        outer = self

        class _Routed(Pilot):
            def send(self, interaction: Dict[str, Any]) -> Optional[Dict[str, Any]]:
                return outer.send(interaction)

        self.app = app
        self.session = session
        self._pilot: Pilot = _Routed(session=session)

    def call(self, op: str, **fields: Any) -> Any:
        """Send one document request directly (bypassing the app)."""
        return self._pilot.call(op, **fields)

    def send(self, interaction: Dict[str, Any]) -> Optional[Dict[str, Any]]:
        """Inject one input and let the app handle it."""
        if not self.call("inject_interaction", input=interaction)["accepted"]:
            return None
        return self.app._step(0.0)

    def press(self, *keys: str) -> List[Optional[Dict[str, Any]]]:
        """Press keys given as Textual-style names: ``"q"``, ``"enter"``, ``"ctrl+p"``."""
        routed = []
        for key in keys:
            shortcut = parse_key(key)
            routed.append(self.send({"kind": "key", "key": shortcut["key"], "phase": "press",
                                     "modifiers": shortcut.get("modifiers", {})}))
        return routed

    def type(self, text: str) -> None:
        for character in text:
            self.send({"kind": "key", "key": {"character": character}, "phase": "press",
                       "modifiers": {}})

    def paste(self, text: str) -> Optional[Dict[str, Any]]:
        return self.send({"kind": "paste", "text": text})

    def click(self, selector: Union[str, Widget]) -> None:
        """Click the middle of a widget given by app selector or instance."""
        widget = selector if isinstance(selector, Widget) else self.app.query_one(selector)
        if widget._key is None:
            raise LookupError(f"{widget!r} is not mounted")
        self._pilot.click_key(widget._key)

    def resize(self, columns: int, rows: int) -> Optional[Dict[str, Any]]:
        return self.send({"kind": "resize", "columns": columns, "rows": rows})

    def advance(self, seconds: float) -> None:
        """Move the session clock forward and run the timers that fell due."""
        self.call("advance_clock", millis=int(round(seconds * 1000)))
        self.app._process(None)

    def pause(self) -> None:
        """Handle everything that is queued without new input."""
        self.app._process(None)

    def snapshot_text(self) -> str:
        return self._pilot.snapshot_text()

    def screen_text(self) -> str:
        return self._pilot.screen_text()

    def assert_snapshot(self, name: str, *, directory: Optional[Union[str, Path]] = None,
                        update: Optional[str] = None) -> None:
        from ..testing import check_snapshot
        check_snapshot(self._pilot, name, directory=directory, update=update, _depth=2)
