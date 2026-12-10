"""Reactive attributes of the Python application layer and the operations they send.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_reactive.py
"""

from __future__ import annotations

from typing import Any, Dict, List, Tuple

from termite_tui.app import App, ComposeResult, Widget, reactive, var
from termite_tui.widgets import Button, Input, Label, Vertical

POLLS = {"poll_widget", "poll_focus_events", "poll_navigation", "poll_runtime",
         "poll_interaction", "inject_interaction", "widget_state"}


def sent(app: App[Any]) -> List[Dict[str, Any]]:
    """The operations the app sent, without the per-step queue polling."""
    assert app.operation_log is not None
    return [op for op in app.operation_log if op["op"] not in POLLS]


class Thermostat(App[None]):
    ENABLE_COMMAND_PALETTE = False
    target = reactive(20)
    unit = reactive("C")
    calls = var(list)

    def compose(self) -> ComposeResult:
        yield Label("", id="reading")
        yield Label("", id="summary")

    def validate_target(self, value: int) -> int:
        return max(10, min(30, value))

    def compute_label(self) -> str:
        return f"{self.target}°{self.unit}"

    label = reactive("")

    def watch_target(self, old: int, new: int) -> None:
        self.calls.append(("target", old, new))
        self.query_one("#reading", Label).update(str(new))

    def watch_label(self, value: str) -> None:
        self.calls.append(("label", value))
        self.query_one("#summary", Label).update(value)


def test_watch_validate_and_compute() -> None:
    app = Thermostat()
    with app.headless(size=(20, 3)) as pilot:
        # init watchers ran once at mount with the initial values.
        assert app.calls == [("target", 20, 20), ("label", "20°C")], app.calls
        assert pilot.screen_text().split("\n")[:2] == ["20" + " " * 18, "20°C" + " " * 16]
        app.calls.clear()
        app.target = 45
        assert app.target == 30, "validate_target clamps the value"
        assert app.calls == [("target", 20, 30), ("label", "30°C")], app.calls
        app.calls.clear()
        app.target = 30
        assert app.calls == [], "an unchanged value runs no watcher"
        app.unit = "F"
        assert app.calls == [("label", "30°F")], app.calls
        try:
            app.label = "x"
        except AttributeError:
            pass
        else:
            raise AssertionError("a computed reactive is read-only")
        pilot.pause()
        assert pilot.screen_text().split("\n")[:2] == ["30" + " " * 18, "30°F" + " " * 16]


class Meter(Widget):
    """A widget whose own reactive repaints only its node."""

    level = reactive(0)

    def render(self) -> str:
        return "#" * self.level or "-"


class Panel(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("Level", id="title")
            yield Meter(id="meter")
            yield Input("keep me", id="field")


def test_a_reactive_change_sends_one_keyed_update() -> None:
    app = Panel()
    app.operation_log = []
    with app.headless(size=(20, 4)) as pilot:
        meter = app.query_one("#meter", Meter)
        app.operation_log.clear()
        meter.level = 3
        meter.level = 4
        app.query_one("#title", Label).update("Level 4")
        pilot.pause()
        operations = sent(app)
        # One update batch with both keyed text changes and no resubmission.
        assert operations == [{"op": "update", "changes": [
            {"property": "text", "key": meter.runtime_key, "value": "####"},
            {"property": "text", "key": app.query_one("#title").runtime_key, "value": "Level 4"},
        ]}], operations
        assert pilot.screen_text().split("\n")[1].startswith("####")
        app.operation_log.clear()
        pilot.pause()
        assert sent(app) == [], "nothing changed, nothing is sent"


class Items(Widget):
    names: reactive[Tuple[str, ...]] = reactive(("a", "b"), recompose=True)

    def compose(self) -> ComposeResult:
        for name in self.names:
            yield Button(name, id=f"item-{name}")


class Recomposed(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        yield Items(id="items")


def test_recompose_rebuilds_children_and_keeps_matching_keys() -> None:
    app = Recomposed()
    app.operation_log = []
    with app.headless(size=(20, 4)) as pilot:
        items = app.query_one("#items", Items)
        before = {button.id: button.runtime_key for button in items.query(Button)}
        old_a = items.query_one("#item-a")
        app.operation_log.clear()
        items.names = ("a", "c")
        pilot.pause()
        after = {button.id: button.runtime_key for button in items.query(Button)}
        assert list(after) == ["item-a", "item-c"], after
        assert after["item-a"] == before["item-a"], "a matching child keeps its runtime key"
        assert after["item-c"] not in before.values()
        assert items.query_one("#item-a") is not old_a and not old_a.is_mounted
        submits = [op for op in sent(app) if op["op"] == "submit"]
        assert len(submits) == 1, sent(app)
        assert pilot.screen_text().split("\n")[1].startswith("c"), pilot.screen_text()


def test_assigning_a_control_value_remounts_it() -> None:
    app = Panel()
    with app.headless(size=(20, 4)) as pilot:
        field = app.query_one("#field", Input)
        old = field.runtime_key
        field.focus()
        pilot.pause()
        pilot.type("!")
        assert field.value == "keep me!", field.value
        field.value = "fresh"
        pilot.pause()
        assert field.runtime_key != old
        assert pilot.call("widget_state", key=field.runtime_key)["value"] == "fresh"
        assert app.focused is field, "the remounted field keeps focus"


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app reactive tests passed")


if __name__ == "__main__":
    main()
