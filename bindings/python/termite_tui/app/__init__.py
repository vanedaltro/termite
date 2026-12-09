"""An idiomatic application layer over the scene protocol.

Build an interface from :class:`Widget` classes in :meth:`App.compose`,
update it through :class:`reactive` attributes, and react to typed
:class:`Message` classes with :func:`on` handlers::

    from termite_tui.app import App, ComposeResult, on, reactive
    from termite_tui.widgets import Button, Label

    class Counter(App):
        count = reactive(0)

        def compose(self) -> ComposeResult:
            yield Label("0", id="value")
            yield Button("+", id="inc")

        def watch_count(self, value: int) -> None:
            self.query_one("#value", Label).update(str(value))

        @on(Button.Pressed, "#inc")
        def increment(self) -> None:
            self.count += 1

``App.run()`` drives the app with asyncio: handlers, watchers, actions and
``on_mount`` may be ``async def``, :func:`work` starts background workers,
and ``async with app.run_test() as pilot`` tests the app.

Everything is pure Python on top of :meth:`termite_tui.Session.runtime`;
the low-level session API stays available underneath.
"""

from ._accessibility import ROLES, Accessible, AccessibleOptions
from ._app import (
    DEFAULT_TOKENS, ActionError, App, AppPilot, Blur, Command, Focus, Key, Resize, Size,
    StylesheetError, Timer,
)
from ._binding import Binding, BindingType, parse_key
from ._css import rewrite_type_selectors
from ._driver import EventDriver, HeadlessDriver, ManualDriver, RuntimeSession, TerminalDriver
from ._message import Message, on
from ._pilot import Pilot
from ._reactive import reactive, var
from ._widget import (
    ComposeResult, DOMNode, ModalScreen, MountError, NoMatches, Screen, Widget, WrongType,
    match_selector,
)
from ._worker import (
    NoActiveWorker, Worker, WorkerCancelled, WorkerDeclarationError, WorkerError, WorkerFailed,
    WorkerManager, WorkerState, get_current_worker, work,
)

__all__ = [
    "Accessible", "AccessibleOptions", "ActionError", "App", "AppPilot", "Binding", "BindingType", "Blur", "Command",
    "ComposeResult", "DEFAULT_TOKENS", "DOMNode", "EventDriver", "Focus", "HeadlessDriver",
    "Key", "ManualDriver", "Message", "ModalScreen", "MountError", "NoActiveWorker",
    "NoMatches", "Pilot", "ROLES", "Resize", "RuntimeSession", "Screen", "Size", "StylesheetError",
    "TerminalDriver", "Timer", "Widget", "Worker", "WorkerCancelled", "WorkerDeclarationError",
    "WorkerError", "WorkerFailed", "WorkerManager", "WorkerState", "WrongType",
    "get_current_worker", "match_selector", "on", "parse_key", "reactive",
    "rewrite_type_selectors", "var", "work",
]
