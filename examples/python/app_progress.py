"""A thread worker that reports progress to the asyncio application layer.

Pressing Start runs a CPU-bound job in a thread worker. The thread reports
each step with ``worker.update()`` (posted back to the app's thread through
the session's thread-safe waker), which moves the progress bar, and checks
``worker.is_cancelled`` so Cancel stops it early. Run it in a terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/app_progress.py

Press Start (Enter), Cancel to stop a running job, and Ctrl+Q to exit.
``TERMITE_PROGRESS_STEP`` sets the seconds each of the 40 steps takes (default 0.05).
"""

from __future__ import annotations

import hashlib
import os
import time

from termite_tui.app import (
    App, Binding, ComposeResult, Worker, WorkerState, get_current_worker, on, work,
)
from termite_tui.widgets import Button, Footer, Horizontal, Label, ProgressBar, Vertical

STEPS = 40
STEP = float(os.environ.get("TERMITE_PROGRESS_STEP", "0.05"))


class ProgressApp(App[None]):
    TITLE = "Progress"
    CSS = "#result { color: $accent; }"
    BINDINGS = [Binding("ctrl+q", "quit", "Quit")]

    def compose(self) -> ComposeResult:
        with Vertical():
            yield ProgressBar(total=STEPS, show_eta=False, id="bar")
            yield Label("Press Start to hash 40 blocks in a thread", id="result")
            with Horizontal():
                yield Button("Start", id="start")
                yield Button("Cancel", id="cancel")
        yield Footer()

    @on(Button.Pressed, "#start")
    def start(self) -> None:
        self.query_one("#bar", ProgressBar).update(progress=0)
        self.query_one("#result", Label).update("Working...")
        self.crunch()

    @on(Button.Pressed, "#cancel")
    def cancel(self) -> None:
        self.workers.cancel_group(self, "crunch")

    @work(thread=True, exclusive=True, group="crunch")
    def crunch(self) -> str:
        """Runs in a thread: it must not touch widgets except through call_from_thread."""
        worker = get_current_worker()
        digest = hashlib.sha256()
        for step in range(STEPS):
            if worker.is_cancelled:
                break
            time.sleep(STEP)  # stands in for real work
            digest.update(step.to_bytes(4, "little") * 4096)
            worker.update(completed=step + 1, total=STEPS)
        return digest.hexdigest()[:16]

    def on_worker_progress(self, message: Worker.Progress) -> None:
        self.query_one("#bar", ProgressBar).update(progress=message.completed)

    def on_worker_state_changed(self, message: Worker.StateChanged) -> None:
        result = self.query_one("#result", Label)
        if message.state is WorkerState.SUCCESS:
            result.update(f"Done: {message.worker.result}")
        elif message.state is WorkerState.CANCELLED:
            result.update("Cancelled")


if __name__ == "__main__":
    ProgressApp().run()
