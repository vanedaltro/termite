"""Typed messages, ``@on`` selectors and bubbling in the Python application layer.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_messages.py
"""

from __future__ import annotations

from typing import Any, List, Tuple

from termite_tui.app import App, ComposeResult, Key, Message, Screen, Widget, on
from termite_tui.widgets import (
    Button, Checkbox, DataTable, Horizontal, Input, Label, ListView, RadioSet, TabbedContent,
    TabPane, Tree, Vertical,
)


def test_handler_names_follow_the_widget_and_message() -> None:
    assert Button.Pressed.handler_name == "on_button_pressed"
    assert DataTable.RowSelected.handler_name == "on_data_table_row_selected"
    assert Tree.NodeSelected.handler_name == "on_tree_node_selected"
    assert Input.Submitted.handler_name == "on_input_submitted"
    assert TabbedContent.TabActivated.handler_name == "on_tabbed_content_tab_activated"

    class Local(Widget):
        class Done(Message):
            pass

    assert Local.Done.handler_name == "on_local_done"


class Toolbar(Horizontal):
    """A container that handles some button presses on the way up."""

    def __init__(self, log: List[Tuple[str, str]], **kwargs: Any) -> None:
        super().__init__(**kwargs)
        self.log = log

    def compose(self) -> ComposeResult:
        yield Button("Save", id="save", classes="primary")
        yield Button("Load", id="load")
        yield Button("Stop", id="stop")

    def on_button_pressed(self, message: Button.Pressed) -> None:
        self.log.append(("toolbar", message.button.id or ""))
        if message.button.id == "stop":
            message.stop()


class Editor(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.log: List[Tuple[str, str]] = []

    def compose(self) -> ComposeResult:
        with Vertical(id="body"):
            yield Toolbar(self.log, id="toolbar")
            yield Input(id="name")
            yield Checkbox("Bold", id="bold")
            yield ListView("one", "two", id="list")

    @on(Button.Pressed, "#save")
    def save(self, message: Button.Pressed) -> None:
        self.log.append(("save", message.control.id if message.control else ""))

    @on(Button.Pressed, ".primary")
    def primary(self) -> None:
        self.log.append(("primary", ""))

    @on(Button.Pressed, "Toolbar > Button")
    def any_toolbar_button(self, message: Button.Pressed) -> None:
        self.log.append(("toolbar-button", message.button.id or ""))

    def on_button_pressed(self, message: Button.Pressed) -> None:
        self.log.append(("app", message.button.id or ""))

    @on(Input.Changed)
    def changed(self, message: Input.Changed) -> None:
        self.log.append(("changed", message.value))

    def on_input_submitted(self, message: Input.Submitted) -> None:
        self.log.append(("submitted", message.value))

    def on_checkbox_changed(self, message: Checkbox.Changed) -> None:
        self.log.append(("checkbox", str(message.value)))

    def on_list_view_selected(self, message: ListView.Selected) -> None:
        self.log.append(("selected", message.item.label))

    def on_key(self, message: Key) -> None:
        if message.key == "f5":
            self.log.append(("key", message.key))


def test_messages_bubble_through_matching_handlers() -> None:
    app = Editor()
    with app.headless(size=(40, 8)) as pilot:
        pilot.click("#save")
        assert app.log == [("toolbar", "save"), ("save", "save"), ("primary", ""),
                           ("toolbar-button", "save"), ("app", "save")], app.log
        app.log.clear()
        pilot.click("#load")
        assert app.log == [("toolbar", "load"), ("toolbar-button", "load"),
                           ("app", "load")], app.log
        app.log.clear()
        pilot.click("#stop")
        assert app.log == [("toolbar", "stop")], "stop() ends the bubbling at the toolbar"


def test_runtime_outcomes_become_typed_messages() -> None:
    app = Editor()
    with app.headless(size=(40, 8)) as pilot:
        app.query_one("#name").focus()
        pilot.pause()
        pilot.type("hi")
        pilot.press("enter")
        assert app.log == [("changed", "h"), ("changed", "hi"), ("submitted", "hi")], app.log
        app.log.clear()
        app.query_one("#bold").focus()
        pilot.pause()
        pilot.press("enter")
        assert app.log == [("checkbox", "True")] and app.query_one("#bold", Checkbox).value
        app.log.clear()
        app.query_one("#list").focus()
        pilot.pause()
        pilot.press("down", "enter")
        assert app.log == [("selected", "two")], app.log
        app.log.clear()
        pilot.press("f5")
        assert app.log == [("key", "f5")], app.log


class Confirm(Button):
    """A button whose default reaction runs unless a handler prevents it."""

    def __init__(self, **kwargs: Any) -> None:
        super().__init__("Delete", action="app.delete", **kwargs)


class Guarded(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.deleted = 0
        self.locked = True

    def compose(self) -> ComposeResult:
        yield Confirm(id="delete")

    def action_delete(self) -> None:
        self.deleted += 1

    def on_button_pressed(self, message: Button.Pressed) -> None:
        if self.locked:
            message.prevent_default()


def test_prevent_default_skips_the_widget_reaction() -> None:
    app = Guarded()
    with app.headless(size=(20, 3)) as pilot:
        pilot.click("#delete")
        assert app.deleted == 0, "the handler prevented the button's action"
        app.locked = False
        pilot.click("#delete")
        assert app.deleted == 1


class Picker(Screen):
    class Picked(Message):
        def __init__(self, value: str) -> None:
            super().__init__()
            self.value = value

    def compose(self) -> ComposeResult:
        with TabbedContent(id="tabs"):
            with TabPane("Home", id="home"):
                yield Label("home")
            with TabPane("About", id="about"):
                yield Label("about")

    @on(TabbedContent.TabActivated, pane="#about")
    def about(self) -> None:
        self.post_message(Picker.Picked("about"))


class Picking(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.picked: List[str] = []

    def on_mount(self) -> None:
        self.push_screen(Picker())

    def on_picker_picked(self, message: Picker.Picked) -> None:
        self.picked.append(message.value)


def test_custom_messages_and_attribute_selectors() -> None:
    app = Picking()
    with app.headless(size=(30, 4)) as pilot:
        tabs = app.query_one("#tabs", TabbedContent)
        tabs.focus()
        pilot.pause()
        pilot.press("right")
        assert tabs.active == "about" and app.picked == ["about"], (tabs.active, app.picked)
        pilot.press("left")
        assert app.picked == ["about"], "the home pane does not match pane='#about'"


class Sizes(App[None]):
    """A radio set of three sizes that records every change."""

    def __init__(self) -> None:
        super().__init__()
        self.log: List[Tuple[int, str]] = []

    def compose(self) -> ComposeResult:
        yield RadioSet("small", "medium", "large", id="size")

    def on_radio_set_changed(self, message: RadioSet.Changed) -> None:
        self.log.append((message.index, message.pressed))


def row_of(screen: str, text: str) -> Tuple[int, int]:
    """The ``(column, row)`` of the first cell of ``text`` on the screen."""
    for row, line in enumerate(screen.split("\n")):
        if text in line:
            return line.index(text), row
    raise AssertionError(f"{text!r} is not on the screen:\n{screen}")


def test_radio_set_shows_every_option_and_presses_one() -> None:
    app = Sizes()
    with app.headless(size=(20, 5)) as pilot:
        sizes = app.query_one("#size", RadioSet)
        screen = pilot.screen_text()
        # Every option has its own row and nothing is pressed yet.
        for label in ("small", "medium", "large"):
            assert f"( ) {label}" in screen, screen
        assert sizes.pressed_index == -1 and sizes.pressed_label is None
        sizes.focus()
        pilot.pause()
        # The arrow keys move the cursor without pressing; Enter presses.
        pilot.press("down")
        assert app.log == [] and sizes.pressed_index == -1, app.log
        pilot.press("enter")
        assert app.log == [(1, "medium")] and sizes.pressed_label == "medium", app.log
        screen = pilot.screen_text()
        assert "(*) medium" in screen and "( ) small" in screen and "( ) large" in screen, screen
        # A click presses the clicked option.
        column, row = row_of(screen, "large")
        pilot._pilot.click_at(column, row)
        pilot.pause()
        assert app.log == [(1, "medium"), (2, "large")], app.log
        assert sizes.pressed_index == 2 and "(*) large" in pilot.screen_text()
        # Pressing the pressed option again changes nothing.
        pilot._pilot.click_at(column, row)
        pilot.pause()
        assert app.log == [(1, "medium"), (2, "large")], app.log


def test_radio_set_starts_with_the_given_value() -> None:
    class Preset(App[None]):
        def compose(self) -> ComposeResult:
            yield RadioSet("a", "b", value=1, id="choice")

    app = Preset()
    with app.headless(size=(12, 3)) as pilot:
        screen = pilot.screen_text()
        assert "( ) a" in screen and "(*) b" in screen, screen
        assert app.query_one("#choice", RadioSet).pressed_label == "b"


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app message tests passed")


if __name__ == "__main__":
    main()
