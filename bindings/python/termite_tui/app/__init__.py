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

Everything is pure Python on top of :meth:`termite_tui.Session.runtime`;
the low-level session API stays available underneath.
"""

from ._app import (
    DEFAULT_TOKENS, ActionError, App, AppPilot, Blur, Command, Focus, Key, Resize, Size,
    StylesheetError, Timer,
)
from ._binding import Binding, BindingType, parse_key
from ._css import rewrite_type_selectors
from ._driver import EventDriver, HeadlessDriver, ManualDriver, RuntimeSession, TerminalDriver
from ._message import Message, on
from ._reactive import reactive, var
from ._widget import (
    ComposeResult, DOMNode, ModalScreen, MountError, NoMatches, Screen, Widget, WrongType,
    match_selector,
)

__all__ = [
    "ActionError", "App", "AppPilot", "Binding", "BindingType", "Blur", "Command",
    "ComposeResult", "DEFAULT_TOKENS", "DOMNode", "EventDriver", "Focus", "HeadlessDriver",
    "Key", "ManualDriver", "Message", "ModalScreen", "MountError", "NoMatches", "Resize",
    "RuntimeSession", "Screen", "Size", "StylesheetError", "TerminalDriver", "Timer", "Widget",
    "WrongType", "match_selector", "on", "parse_key", "reactive", "rewrite_type_selectors",
    "var",
]
