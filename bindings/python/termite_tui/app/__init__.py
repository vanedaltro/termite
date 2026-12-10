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

.. deprecated:: 0.6
   ``EventDriver``, ``TerminalDriver``, ``HeadlessDriver``, ``ManualDriver``,
   ``RuntimeSession`` and ``rewrite_type_selectors``: no public API takes a
   driver; :meth:`App.run`, :meth:`App.run_test` and :meth:`App.headless`
   choose one.
"""

from typing import TYPE_CHECKING as _TYPE_CHECKING, Any as _Any
import warnings as _warnings

from ._accessibility import ROLES, Accessible, AccessibleOptions
from ._app import (
    DEFAULT_TOKENS, ActionError, App, AppPilot, Blur, Command, Focus, Key, Resize, Severity, Size,
    StylesheetError, Timer,
)
from ._binding import Binding, BindingType, parse_key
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

# Deprecated since 0.6 and removed in 0.7: no public API takes a driver, and
# the selector rewrite is an implementation detail.
_DEPRECATED = {
    "EventDriver": "_driver", "HeadlessDriver": "_driver", "ManualDriver": "_driver",
    "RuntimeSession": "_driver", "TerminalDriver": "_driver", "rewrite_type_selectors": "_css",
}

if _TYPE_CHECKING:
    from ._css import rewrite_type_selectors as rewrite_type_selectors
    from ._driver import (
        EventDriver as EventDriver, HeadlessDriver as HeadlessDriver,
        ManualDriver as ManualDriver, RuntimeSession as RuntimeSession,
        TerminalDriver as TerminalDriver,
    )
else:
    def __getattr__(name: str) -> _Any:
        module = _DEPRECATED.get(name)
        if module is None:
            raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
        replacement = ("App.run, App.run_test or App.headless open and drive the session"
                       if module == "_driver" else "there is no public replacement")
        _warnings.warn(f"termite_tui.app.{name} is deprecated since 0.6 and will be removed in "
                      f"0.7; {replacement}", DeprecationWarning, stacklevel=2)
        import importlib
        return getattr(importlib.import_module(f"{__name__}.{module}"), name)


__all__ = [
    "Accessible", "AccessibleOptions", "ActionError", "App", "AppPilot", "Binding", "BindingType",
    "Blur", "Command", "ComposeResult", "DEFAULT_TOKENS", "DOMNode", "Focus", "Key", "Message",
    "ModalScreen", "MountError", "NoActiveWorker", "NoMatches", "Pilot", "ROLES", "Resize",
    "Screen", "Severity", "Size", "StylesheetError", "Timer", "Widget", "Worker",
    "WorkerCancelled", "WorkerDeclarationError", "WorkerError", "WorkerFailed", "WorkerManager",
    "WorkerState", "WrongType", "get_current_worker", "match_selector", "on", "parse_key",
    "reactive", "var", "work",
]
