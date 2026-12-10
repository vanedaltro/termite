"""Custom widgets published from Python: drawing commands and input events.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_custom_widgets.py
"""

from __future__ import annotations

from typing import Any, Dict, List, Optional, Tuple

from termite_tui.app import App, ComposeResult
from termite_tui.widgets import Button, Canvas, CustomEvent, CustomWidget, Label, encode_color


def middle(inspected: Dict[str, Any], key: Optional[int]) -> Tuple[int, int]:
    """The middle cell of a node's bounds in an ``inspect`` reply."""
    for entry in inspected["geometry"]:
        if entry["key"] == key:
            x, y, width, height = entry["bounds"]
            return x + (width - 1) // 2, y + (height - 1) // 2
    raise LookupError(f"node {key} is not laid out")


class Dial(CustomWidget):
    """A dial whose value Up, Down and pointer presses change."""

    can_focus = True
    SIZE = (12, 2)
    ACCESSIBILITY = {"role": "slider", "label": "Dial"}

    def __init__(self, value: int = 0, **kwargs: object) -> None:
        super().__init__(**kwargs)  # type: ignore[arg-type]
        self.value = value
        self.events: List[CustomEvent] = []

    def render(self, canvas: Canvas) -> None:
        filled = min(self.value, canvas.columns)
        canvas.text(0, 0, "#" * filled + "-" * (canvas.columns - filled), fg="#50c878")
        canvas.text(0, 1, f"value {self.value}", bold=True)

    def on_event(self, event: CustomEvent) -> Optional[bool]:
        self.events.append(event)
        if event.kind == "key" and event.key == "up":
            self.value += 1
            return True
        if event.kind == "key" and event.key == "down":
            self.value -= 1
            return True
        if event.pressed:
            self.value = event.column + 1
            return True
        return False


class GanttChart(CustomWidget):
    SIZE = (6, 1)

    def render(self, canvas: Canvas) -> None:
        canvas.fill(0, 0, 3, 1, "=").point(5, 0, "|")


class DialApp(App[None]):
    ENABLE_COMMAND_PALETTE = False
    CSS = "Dial:focus { background: #0000ff; }"

    def compose(self) -> ComposeResult:
        yield Label("Dial", id="title")
        yield Dial(3, id="dial")
        yield GanttChart(id="gantt")
        yield Button("Reset", id="reset")

    def on_button_pressed(self) -> None:
        dial = self.query_one("#dial", Dial)
        dial.value = 0
        dial.refresh()


def focused(widget: CustomWidget) -> bool:
    """Read focus through a call, so each check reads the current state."""
    return widget.has_focus


def test_canvas_commands_and_type_names() -> None:
    assert Dial.widget_type() == "dial"
    assert GanttChart.widget_type() == "gantt-chart"
    assert encode_color("#ff0000") == 0x01FF0000
    canvas = Canvas(4, 2)
    canvas.text(1, 0, "hi", fg="#010203").line(0, 1, 3, 1, "-")
    assert canvas.commands == [
        {"geometry": {"shape": "text", "at": {"x": 1, "y": 0}, "text": "hi"},
         "style": {"foreground": 0x01010203}},
        {"geometry": {"shape": "line", "from": {"x": 0, "y": 1}, "to": {"x": 3, "y": 1}},
         "marker": "-"},
    ]
    dial = Dial(2)
    fields = dial._node_fields()
    assert fields["widget"] == "dial" and fields["can_focus"] is True
    assert fields["columns"] == 12 and fields["rows"] == 2
    assert fields["accessibility"] == {"role": "slider", "label": "Dial"}


def test_custom_widgets_paint_and_handle_events() -> None:
    app = DialApp()
    with app.headless(size=(20, 6)) as pilot:
        dial = app.query_one("#dial", Dial)
        text = pilot.screen_text()
        assert "###---------" in text and "value 3" in text and "===  |" in text, text
        dial.focus()
        pilot.pause()
        assert dial.has_focus
        assert dial.events[-1].kind == "focus" and dial.events[-1].focused, dial.events
        seen = len(dial.events)

        pilot.press("up", "up")
        assert dial.value == 5 and "value 5" in pilot.screen_text()
        assert [event.key for event in dial.events[seen:]] == ["up", "up"]

        pilot.press("tab")
        blur = dial.events[-1]
        assert not focused(dial) and blur.kind == "focus" and not blur.focused, blur
        pilot.press("up")
        assert dial.value == 5, "keys reach the dial only while it has focus"

        pilot.click("#reset")
        assert not focused(dial) and dial.value == 0 and "value 0" in pilot.screen_text()

        # A press focuses the dial and arrives relative to its top-left cell.
        # The dial stretches to the 20-column screen, so its middle is
        # column 9 and the press lands on column 4.
        x, y = middle(pilot.call("inspect"), dial.runtime_key)
        pilot.send({"kind": "pointer", "column": x - 5, "row": y,
                    "pointer": {"down": "left"}, "modifiers": {}})
        assert focused(dial)
        assert dial.value == 5, dial.value
        assert "#####-------" in pilot.screen_text()


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python custom widget tests passed")


if __name__ == "__main__":
    main()
