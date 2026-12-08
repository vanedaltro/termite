"""The Termite Python (app layer) versions of the benchmark apps.

``python apps.py dashboard|log|counter``, with ``termite_tui`` importable and
``TERMITE_LIBRARY`` naming the C library (the runner sets both). Each app
follows the workload in docs/benchmarks.md: it draws once at start, then
draws again after every key the runner sends. ``q`` exits. The code mirrors
``../textual/apps.py`` line for line where the two APIs agree.
"""

import sys

from termite_tui.app import App, ComposeResult
from termite_tui.widgets import DataTable, Horizontal, Label, Log, Sparkline

TABLE_ROWS = 200
SPARK_SAMPLES = 60
LOG_LINES = 10_000


def log_line(index: int) -> str:
    return (f"{index:05} INFO worker-{index % 8} handled request "
            f"/api/items/{index % 500} in {index % 97} ms")


class Dashboard(App[None]):
    CSS = """
    #labels { layout: horizontal; height: 1; }
    #labels > * { width: 1fr; }
    #hosts { border: round #32476b; height: 22; }
    #load { border: round #32476b; height: 6; color: green; }
    """
    BINDINGS = [("q", "quit", "Quit"), ("n", "next", "Next")]

    def __init__(self) -> None:
        super().__init__()
        self.step = 0
        self.values = [row * 7 % 100 for row in range(TABLE_ROWS)]
        self.samples: list = []

    def compose(self) -> ComposeResult:
        with Horizontal(id="labels"):
            yield Label("Steps: 0", id="steps")
            yield Label("Last: 0", id="last")
            yield Label("Max: 0", id="max")
        table: DataTable = DataTable(id="hosts", show_cursor=False, height=20)
        table.border_title = "Hosts"
        table.add_column("ID", width=6, key="id")
        table.add_column("Host", width=10, key="host")
        table.add_column("Value", width=6, key="value")
        for row, value in enumerate(self.values):
            table.add_row(f"{row:04}", f"host-{row % 13}", str(value), key=str(row))
        yield table
        spark = Sparkline([], id="load", columns=118)
        spark.border_title = "Load"
        yield spark
        yield Label("n: next step  q: quit")

    def action_next(self) -> None:
        self.step += 1
        value = self.step * 37 % 100
        row = self.step % TABLE_ROWS
        self.values[row] = value
        self.samples.append(value)
        if len(self.samples) > SPARK_SAMPLES:
            self.samples.pop(0)
        self.query_one("#hosts", DataTable).update_cell(str(row), "value", str(value))
        self.query_one("#load", Sparkline).data = list(self.samples)
        self.query_one("#steps", Label).update(f"Steps: {self.step}")
        self.query_one("#last", Label).update(f"Last: {value}")
        self.query_one("#max", Label).update(f"Max: {max(self.samples)}")


class LogApp(App[None]):
    BINDINGS = [("q", "quit", "Quit"), ("j", "down", "Down")]

    def __init__(self) -> None:
        super().__init__()
        self.top = 0

    def compose(self) -> ComposeResult:
        log = Log(auto_scroll=False, rows=40, id="log")
        log.write_lines(log_line(index) for index in range(LOG_LINES))
        yield log

    def action_down(self) -> None:
        # The Python Log has no scroll method yet (docs/benchmarks.md lists
        # the gap), so this sends the protocol's scroll_log request.
        log = self.query_one("#log", Log)
        self.top = min(self.top + 1, LOG_LINES - 1)
        log._call("scroll_log", key=log._key, x=0, y=self.top)


class Counter(App[None]):
    BINDINGS = [("q", "quit", "Quit"), ("+", "add", "Add")]

    def __init__(self) -> None:
        super().__init__()
        self.count = 0

    def compose(self) -> ComposeResult:
        yield Label("Count: 0", id="value")
        yield Label("+: add  q: quit")

    def action_add(self) -> None:
        self.count += 1
        self.query_one("#value", Label).update(f"Count: {self.count}")


if __name__ == "__main__":
    APPS = {"dashboard": Dashboard, "log": LogApp, "counter": Counter}
    APPS[sys.argv[1] if len(sys.argv) > 1 else "dashboard"]().run()
