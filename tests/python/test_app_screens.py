"""Bindings, actions, screens, modals, timers and notifications in the Python app layer.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_screens.py
"""

from __future__ import annotations

from typing import Any, List, Optional

from termite_tui.app import ActionError, App, Binding, ComposeResult, ModalScreen, Screen, Widget
from termite_tui.widgets import Button, Footer, Input, Label


class Shortcuts(App[str]):
    ENABLE_COMMAND_PALETTE = True
    BINDINGS = [
        ("q", "quit", "Quit"),
        Binding("r", "set_color('red')", "Red"),
        Binding("ctrl+b", "app.bell_count", "Bell", show=False),
        Binding("f2,g", "focus('name')", "Name"),
    ]

    def __init__(self) -> None:
        super().__init__()
        self.color = "none"
        self.bells = 0

    def compose(self) -> ComposeResult:
        yield Label("", id="color")
        yield Input(id="name")
        yield Button("OK", id="ok")
        yield Footer()

    def action_set_color(self, color: str) -> None:
        self.color = color

    def action_bell_count(self) -> None:
        self.bells += 1


def test_bindings_run_actions_and_fill_the_footer() -> None:
    app = Shortcuts()
    with app.headless(size=(50, 5)) as pilot:
        footer = pilot.screen_text().split("\n")[-1]
        assert footer.split() == ["q", "Quit", "r", "Red", "F2", "Name", "g", "Name"], footer
        pilot.press("r")
        assert app.color == "red"
        pilot.press("ctrl+b")
        assert app.bells == 1, "show=False bindings still dispatch"
        app.run_action("set_color('blue')")
        assert app.color == "blue"
        try:
            app.run_action("missing")
        except ActionError:
            pass
        else:
            raise AssertionError("an unknown action must raise")
        pilot.press("f2")
        assert app.focused is app.query_one("#name")
        # Printable app bindings step aside while a text field has focus.
        pilot.type("rq")
        assert app.query_one("#name", Input).value == "rq" and app.color == "blue"
        assert not app._exit
        assert "Quit" not in pilot.screen_text().split("\n")[-1]
        app.query_one("#ok").focus()
        assert "Quit" in pilot.screen_text().split("\n")[-1]
        pilot.press("q")
        assert app._exit


def test_the_command_palette_lists_and_runs_app_commands() -> None:
    app = Shortcuts()
    with app.headless(size=(50, 12)) as pilot:
        pilot.press("ctrl+p")
        assert type(app.screen).__name__ == "CommandPalette"
        screen = pilot.screen_text()
        for label in ("Quit", "Red", "Name"):
            assert label in screen, screen
        assert "Bell" not in screen, "show=False bindings are kept out of the palette list"
        pilot.type("red")
        pilot.press("enter")
        assert app.color == "red" and len(app.screen_stack) == 1, (app.color, app.screen_stack)


class Settings(Screen):
    BINDINGS = [("s", "save", "Save")]

    def compose(self) -> ComposeResult:
        yield Label("Settings")
        yield Button("Done", id="done")

    def action_save(self) -> None:
        self.dismiss("saved")

    def on_button_pressed(self) -> None:
        self.dismiss("done")


class Ask(ModalScreen):
    MODAL_WIDTH = 20
    MODAL_HEIGHT = 3

    def compose(self) -> ComposeResult:
        yield Label("Delete it?")
        yield Button("Yes", id="yes")

    def on_button_pressed(self) -> None:
        self.dismiss(True)


class Navigator(App[None]):
    ENABLE_COMMAND_PALETTE = False
    SCREENS = {"settings": Settings}

    def __init__(self) -> None:
        super().__init__()
        self.results: List[Any] = []
        self.unmounted: List[str] = []

    def compose(self) -> ComposeResult:
        yield Label("Home", id="home")

    def remember(self, result: Any) -> None:
        self.results.append(result)


def test_screens_return_results_through_callbacks() -> None:
    app = Navigator()
    with app.headless(size=(30, 6)) as pilot:
        app.push_screen("settings", app.remember)
        assert pilot.screen_text().startswith("Settings")
        assert pilot.call("screen_stack") == ["root", app.screen._runtime_name]
        pilot.press("s")
        assert app.results == ["saved"] and pilot.screen_text().startswith("Home")
        app.push_screen("settings", app.remember)
        pilot.click("#done")
        assert app.results == ["saved", "done"]
        assert pilot.call("screen_stack") == ["root"]
        # Escape on a pushed screen goes back.
        app.push_screen(Settings(), app.remember)
        pilot.press("escape")
        assert app.results == ["saved", "done", None] and len(app.screen_stack) == 1


def test_modal_results_and_escape() -> None:
    app = Navigator()
    with app.headless(size=(30, 7)) as pilot:
        app.push_screen(Ask(), app.remember)
        screen = pilot.screen_text().split("\n")
        assert screen[0].startswith("Home"), "the modal draws over the suspended screen"
        assert screen[2][5:15] == "Delete it?", screen
        pilot.click("#yes")
        assert app.results == [True]
        app.push_screen(Ask(), app.remember)
        pilot.press("escape")
        assert app.results == [True, None], "Escape dismisses a modal with None"
        assert len(app.screen_stack) == 1 and pilot.call("screen_stack") == ["root"]
        assert "Delete" not in pilot.screen_text()


class Ticker(Widget):
    def __init__(self) -> None:
        super().__init__(id="ticker")
        self.ticks = 0

    def render(self) -> str:
        return f"ticks {self.ticks}"

    def on_mount(self) -> None:
        self.timer = self.set_interval(0.5, self.tick)

    def tick(self) -> None:
        self.ticks += 1
        self.refresh()


class Clocked(App[str]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.fired: List[str] = []

    def compose(self) -> ComposeResult:
        yield Ticker()

    def on_mount(self) -> None:
        self.set_timer(1.25, lambda: self.fired.append("once"))
        self.limited = self.set_interval(0.25, lambda: self.fired.append("limited"), repeat=2)
        self.call_later(self.fired.append, "later")


def test_timers_follow_the_session_clock() -> None:
    app = Clocked()
    with app.headless(size=(20, 3)) as pilot:
        ticker = app.query_one("#ticker", Ticker)
        pilot.pause()
        assert app.fired == ["later"] and ticker.ticks == 0
        pilot.advance(0.25)
        pilot.advance(0.25)
        assert ticker.ticks == 1 and app.fired == ["later", "limited", "limited"], app.fired
        assert not app.limited.active
        pilot.advance(0.5)
        assert pilot.screen_text().startswith("ticks 2")
        ticker.timer.pause()
        pilot.advance(1.0)
        assert ticker.ticks == 2 and app.fired[-1] == "once", (ticker.ticks, app.fired)
        ticker.timer.resume()
        pilot.advance(0.5)
        assert ticker.ticks == 3
        ticker.timer.stop()
        pilot.advance(2.0)
        assert ticker.ticks == 3 and app.fired.count("once") == 1


def test_notify_and_exit_from_a_headless_run() -> None:
    class Quick(App[str]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Label("quick")

        def on_mount(self) -> None:
            self.notify("Saved", title="Done", severity="warning", timeout=3)
            self.state = self._call("notifications")
            self.set_timer(0.05, lambda: self.exit("finished", return_code=3))

    app = Quick()
    result: Optional[str] = app.run(headless=True, size=(30, 6))
    assert result == "finished" and app.return_code == 3, (result, app.return_code)
    notifications = app.state
    assert [(n["title"], n["severity"]) for n in notifications] == [("Done", "warning")]
    assert not app.is_running


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app screen tests passed")


if __name__ == "__main__":
    main()
