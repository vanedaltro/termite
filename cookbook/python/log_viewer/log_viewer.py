# /// script
# requires-python = ">=3.9"
# dependencies = ["termite-tui>=0.5"]
# ///
"""A log viewer that follows a file, like ``tail -f`` with a filter box.

Run it with pipx, which reads the dependency list above and installs
``termite-tui`` into a throwaway environment:

    pipx run log_viewer.py /var/log/system.log
    pipx run log_viewer.py            # no file: a built-in demo stream

Type in the filter box to keep only the lines that contain the text, pick a
minimum level in the drop-down, press F2 to pause or resume following and F3
to clear the view. Ctrl+Q or Escape quits.

The file is read on a session-clock timer: every ``POLL_SECONDS`` the viewer
reads whatever was appended since the last read, so it never blocks and the
headless test can move time forward deterministically.
"""

from __future__ import annotations

import itertools
import re
import sys
from collections import deque
from pathlib import Path
from typing import Deque, Iterator, List, Optional

from termite_tui.app import App, Binding, ComposeResult, Timer, on
from termite_tui.widgets import Footer, Header, Horizontal, Input, Label, Log, Select

# How often the source is checked for new lines, in seconds.
POLL_SECONDS = 0.5
# How many lines the viewer keeps in memory; older ones are dropped.
HISTORY = 10_000

# Levels in increasing severity. A line's level is the first of these words
# it contains; lines without one count as INFO.
LEVELS = ["DEBUG", "INFO", "WARN", "ERROR"]
LEVEL_PATTERN = re.compile(r"\b(DEBUG|INFO|WARN(?:ING)?|ERROR|CRITICAL|FATAL)\b")


def level_of(line: str) -> int:
    """Return the index in LEVELS of the line's severity."""
    match = LEVEL_PATTERN.search(line)
    if match is None:
        return LEVELS.index("INFO")
    word = match.group(1)
    if word.startswith("WARN"):
        return LEVELS.index("WARN")
    if word in ("CRITICAL", "FATAL"):
        return LEVELS.index("ERROR")
    return LEVELS.index(word)


class FileSource:
    """Reads the lines appended to a file since the previous read.

    The file is reopened on every read, so log rotation (the file being
    replaced) and truncation (the file shrinking) both restart from the top
    of the new contents instead of failing.
    """

    def __init__(self, path: Path) -> None:
        self.path = path
        self.offset = 0
        self.partial = ""

    @property
    def name(self) -> str:
        return str(self.path)

    def read(self) -> List[str]:
        try:
            size = self.path.stat().st_size
        except OSError:
            return []  # not created yet, or being rotated: try again next tick
        if size < self.offset:
            self.offset, self.partial = 0, ""
        with self.path.open("rb") as handle:
            handle.seek(self.offset)
            data = handle.read()
        self.offset += len(data)
        # Keep an unfinished last line until its newline arrives.
        lines = (self.partial + data.decode("utf-8", errors="replace")).split("\n")
        self.partial = lines.pop()
        return [line.rstrip("\r") for line in lines]


class DemoSource:
    """A made-up service log, two lines per read, for trying the viewer out."""

    MESSAGES = [
        "INFO  http  GET /api/orders 200 12ms",
        "DEBUG cache hit orders:page=1",
        "INFO  http  POST /api/orders 201 48ms",
        "WARN  db    slow query (412ms): SELECT * FROM orders",
        "INFO  auth  user 1042 signed in",
        "ERROR http  GET /api/invoices 500 upstream timed out",
        "DEBUG queue depth 3",
        "INFO  jobs  nightly-report finished in 2.4s",
    ]

    def __init__(self) -> None:
        self.messages: Iterator[str] = itertools.cycle(self.MESSAGES)
        self.count = 0

    @property
    def name(self) -> str:
        return "demo stream"

    def read(self) -> List[str]:
        lines = []
        for _ in range(2):
            self.count += 1
            lines.append(f"{self.count:05d} {next(self.messages)}")
        return lines


class LogViewer(App[None]):
    TITLE = "Log viewer"
    CSS = """
    #controls { height: 3; }
    #filter { width: 1fr; height: 3; border: round $panel; }
    #filter:focus { border: round $accent; }
    #level { width: 18; }
    #log { height: 1fr; border: round $panel; }
    #status { height: 1; color: $muted; }
    """
    BINDINGS = [
        Binding("f2", "toggle_follow", "Pause"),
        Binding("f3", "clear", "Clear"),
        Binding("ctrl+q", "quit", "Quit"),
    ]

    def __init__(self, path: Optional[Path] = None) -> None:
        super().__init__()
        self.source = FileSource(path) if path is not None else DemoSource()
        self.sub_title = self.source.name
        # Every line read so far (up to HISTORY); the Log shows the matching ones.
        self.lines: Deque[str] = deque(maxlen=HISTORY)
        self.text_filter = ""
        self.min_level = 0
        self.shown = 0
        self.following = True
        self.timer: Optional[Timer] = None

    def compose(self) -> ComposeResult:
        yield Header()
        with Horizontal(id="controls"):
            yield Input(placeholder="Filter (substring, case-insensitive)", id="filter")
            yield Select([(level, index) for index, level in enumerate(LEVELS)],
                         prompt="Level", value=0, id="level")
        yield Log(id="log", max_lines=HISTORY)
        yield Label("", id="status")
        yield Footer()

    def on_mount(self) -> None:
        self.poll()  # show what the file already holds right away
        self.timer = self.set_interval(POLL_SECONDS, self.poll)
        self.query_one("#filter", Input).focus()

    # Reading ---------------------------------------------------------------

    def poll(self) -> None:
        """Read new lines from the source and append the matching ones."""
        new = self.source.read()
        if not new:
            return
        self.lines.extend(new)
        matching = [line for line in new if self.matches(line)]
        if matching:
            self.query_one("#log", Log).write_lines(matching)
            self.shown += len(matching)
        self.update_status()

    def matches(self, line: str) -> bool:
        if level_of(line) < self.min_level:
            return False
        return self.text_filter in line.lower()

    def refilter(self) -> None:
        """Redraw the log from the history after the filter changed."""
        log = self.query_one("#log", Log)
        log.clear()
        matching = [line for line in self.lines if self.matches(line)]
        log.write_lines(matching)
        self.shown = len(matching)
        self.update_status()

    def update_status(self) -> None:
        state = "following" if self.following else "paused (F2 resumes)"
        self.query_one("#status", Label).update(
            f"{self.shown} of {len(self.lines)} lines shown, {state}")

    # Controls --------------------------------------------------------------

    @on(Input.Changed, "#filter")
    def filter_changed(self, message: Input.Changed) -> None:
        self.text_filter = message.value.strip().lower()
        self.refilter()

    @on(Select.Changed, "#level")
    def level_changed(self, message: Select.Changed) -> None:
        # Clearing the drop-down (Select.BLANK) shows every level again.
        self.min_level = message.value if isinstance(message.value, int) else 0
        self.refilter()

    def action_toggle_follow(self) -> None:
        """Stop or restart reading; lines written meanwhile arrive on resume."""
        assert self.timer is not None
        self.following = not self.following
        if self.following:
            # Start a fresh polling period (a paused timer keeps its old
            # deadline) and catch up on what was written meanwhile right away.
            self.timer.resume()
            self.timer.reset()
            self.poll()
        else:
            self.timer.pause()
        self.update_status()

    def action_clear(self) -> None:
        """Forget the lines read so far; new lines keep arriving."""
        self.lines.clear()
        self.refilter()


if __name__ == "__main__":
    LogViewer(Path(sys.argv[1]) if len(sys.argv) > 1 else None).run()
