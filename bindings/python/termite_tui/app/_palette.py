"""The command palette, backed by the runtime's command query operations."""

from __future__ import annotations

from typing import Any, ClassVar, Dict, Iterable, List, Optional

from ._widget import ModalScreen, Widget


class CommandPalette(ModalScreen):
    """Search the app's commands; choosing one dismisses with its action id.

    Each query goes through ``begin_command_query`` with fuzzy matching, the
    app publishes its :meth:`App.get_commands` entries with
    ``publish_commands``, and the chosen entry runs through
    ``invoke_command``.
    """

    MODAL_WIDTH: ClassVar[float] = 0.6
    MODAL_HEIGHT: ClassVar[float] = 0.6
    PROVIDER: ClassVar[str] = "app"
    DEFAULT_CSS = """
CommandPalette { background: $panel; padding: 0 1; }
CommandPalette #command-input { height: 1; }
"""

    def __init__(self) -> None:
        super().__init__(id="command-palette")
        self._matches: List[Dict[str, Any]] = []

    def compose(self) -> Iterable[Widget]:
        from ..widgets import Input, ListView
        yield Input(placeholder="Search for commands…", id="command-input")
        yield ListView(id="command-list", rows=8)

    def on_mount(self) -> None:
        self._search("")
        self.query_one("#command-input").focus()

    def _search(self, text: str) -> None:
        from ..widgets import ListItem, ListView
        app = self.app
        query = app._call("begin_command_query", text=text, mode="fuzzy")
        entries = []
        for command in app.get_commands():
            entries.append({"id": command.id, "label": command.label,
                            "description": command.description, "available": True,
                            "action": app._action_id(app, command.action)})
        app._call("publish_commands", ticket=query["ticket"], provider=self.PROVIDER,
                  entries=entries)
        self._matches = [match["entry"] for match in app._call("command_matches")
                         if match.get("provider") == self.PROVIDER]
        self.query_one("#command-list", ListView).set_items(
            ListItem(entry["label"], id=None, data=entry) for entry in self._matches)

    def _invoke(self, entry: Optional[Dict[str, Any]]) -> None:
        if entry is None:
            return
        event = self.app._call("invoke_command", provider=self.PROVIDER, id=entry["id"])
        action = event.get("action") if isinstance(event, dict) else None
        self.dismiss(int(action) if action is not None else None)

    def on_input_changed(self, message: Any) -> None:
        self._search(message.value)

    def on_input_submitted(self, message: Any) -> None:
        self._invoke(self._matches[0] if self._matches else None)

    def on_list_view_selected(self, message: Any) -> None:
        self._invoke(message.item.data)
