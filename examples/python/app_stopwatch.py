"""Stopwatches on the idiomatic Python application layer.

A Termite take on the stopwatch app from Textual's tutorial, written fresh
for `termite_tui.app`. Each stopwatch has Start, Stop and Reset buttons and a
large time display that a `set_interval` timer refreshes while it runs. Run it
in a terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/app_stopwatch.py

Press `a` to add a stopwatch, `r` to remove the last one, `d` to toggle dark
mode and `q` to quit. Tab moves between the buttons.
"""

from __future__ import annotations

import time
from typing import Callable

from termite_tui.app import App, ComposeResult, Timer, reactive
from termite_tui.widgets import Button, Digits, Footer, Header, Horizontal, VerticalScroll

#: Where the stopwatches read the time; tests replace it with a fake clock.
clock: Callable[[], float] = time.monotonic


class TimeDisplay(Digits):
    """Elapsed time as large digits, refreshed by a timer while running."""

    elapsed = reactive(0.0)

    def __init__(self) -> None:
        super().__init__("00:00:00.00")
        self.total = 0.0
        self.started_at = 0.0

    def on_mount(self) -> None:
        self.ticker: Timer = self.set_interval(1 / 20, self.tick, pause=True)

    def tick(self) -> None:
        self.elapsed = self.total + clock() - self.started_at

    def watch_elapsed(self, elapsed: float) -> None:
        minutes, seconds = divmod(elapsed, 60)
        hours, minutes = divmod(int(minutes), 60)
        self.update(f"{hours:02d}:{minutes:02d}:{seconds:05.2f}")

    def start(self) -> None:
        self.started_at = clock()
        self.ticker.resume()

    def stop(self) -> None:
        self.ticker.pause()
        self.total += clock() - self.started_at
        self.elapsed = self.total

    def reset(self) -> None:
        self.total = 0.0
        self.started_at = clock()
        self.elapsed = 0.0


class Stopwatch(Horizontal):
    """Start, Stop and Reset buttons beside a time display."""

    def compose(self) -> ComposeResult:
        yield Button("Start", classes="start")
        yield Button("Stop", classes="stop")
        yield Button("Reset", classes="reset")
        yield TimeDisplay()

    def on_button_pressed(self, message: Button.Pressed) -> None:
        display = self.query_one(TimeDisplay)
        if message.button.has_class("start"):
            display.start()
            self.add_class("started")
        elif message.button.has_class("stop"):
            display.stop()
            self.remove_class("started")
        else:
            display.reset()


class StopwatchApp(App[None]):
    TITLE = "Stopwatches"
    THEME = "dark"
    CSS = """
    #timers { height: 1fr; }
    Stopwatch {
        height: 5; margin: 1 1 0 1; padding: 0 1;
        background: $boost; border: round $panel;
    }
    Stopwatch.started { border: round $success; }
    Stopwatch Button { width: 9; height: 3; margin-top: 1; content-align: center middle; }
    Stopwatch Button:focus { color: $accent; }
    .start { color: $success; }
    .stop { color: $error; display: none; }
    .reset { margin-left: 1; }
    Stopwatch.started .start { display: none; }
    Stopwatch.started .stop { display: block; }
    Stopwatch.started .reset { visibility: hidden; }
    TimeDisplay { width: 1fr; height: 3; content-align: center middle; }
    Stopwatch.started TimeDisplay { color: $success; bold: true; }
    """
    BINDINGS = [
        ("d", "toggle_dark", "Toggle dark mode"),
        ("a", "add_stopwatch", "Add"),
        ("r", "remove_stopwatch", "Remove"),
        ("q", "quit", "Quit"),
    ]

    def compose(self) -> ComposeResult:
        yield Header()
        with VerticalScroll(id="timers"):
            yield Stopwatch()
            yield Stopwatch()
            yield Stopwatch()
        yield Footer()

    def action_add_stopwatch(self) -> None:
        self.query_one("#timers").mount(Stopwatch())

    def action_remove_stopwatch(self) -> None:
        stopwatches = self.query(Stopwatch)
        if stopwatches:
            stopwatches[-1].remove()


if __name__ == "__main__":
    StopwatchApp().run()
