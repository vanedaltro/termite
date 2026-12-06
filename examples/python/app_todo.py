"""The tutorial's to-do list on the idiomatic Python application layer.

The same app as `todo.py`, which drives the scene protocol by hand. Run it in
a terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/app_todo.py

Type a task and press Enter to add it, Tab to a task and press Enter to tick
it off, and Escape to exit. Both versions draw the same frames cell for cell.
"""

from __future__ import annotations

from termite_tui.app import App, ComposeResult, Message, on, reactive
from termite_tui.widgets import Button, Horizontal, Input, Label, Vertical


class Task(Button):
    """One task: pressing it ticks it off or back on."""

    done = reactive(False)

    class Toggled(Message):
        def __init__(self, task: Task) -> None:
            super().__init__()
            self.task = task

    def __init__(self, title: str) -> None:
        super().__init__("[ ] " + title, classes="task")
        self.title = title

    def watch_done(self, done: bool) -> None:
        self.label = ("[x] " if done else "[ ] ") + self.title
        self.set_class(done, "done")
        self.post_message(Task.Toggled(self))

    def on_button_pressed(self, message: Button.Pressed) -> None:
        message.stop()
        self.done = not self.done


class Todo(App[None]):
    CSS = """
Screen { background: #0a1020; padding: 1 2; }
#title { height: 1; color: #67e8c0; bold: true; }
#status { height: 1; color: #8298b8; margin-bottom: 1; }
#tasks { height: 1fr; padding: 0 1; border: round #3d5680; border-title-color: #8298b8; }
#tasks:focus-within { border: round #b7a4ff; border-title-color: #e6eefb; }
.task { height: 1; background: #0a1020; color: #e6eefb; }
.task:focus { background: #24406a; color: #67e8c0; }
.done { color: #5d7090; }
#form { height: 3; margin-top: 1; }
#new {
    width: 1fr; height: 3; padding: 0 1; background: #0a1020; color: #e6eefb;
    border: round #3d5680; placeholder-color: #5d7090;
}
#new:focus { border: round #ffc978; }
#clear {
    width: 16; height: 3; margin-left: 2; content-align: center middle;
    background: #0a1020; color: #b7a4ff; border: round #5b4f99;
}
#clear:focus { color: #ffc978; border: round #ffc978; }
"""
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        yield Label("Termite to-do", id="title")
        yield Label("", id="status")
        with Vertical(id="tasks") as tasks:
            tasks.border_title = " Tasks "
            for title in ("Buy milk", "Write the release notes", "Water the plants"):
                yield Task(title)
        with Horizontal(id="form"):
            yield Input(placeholder="What needs doing?", id="new")
            yield Button("Clear done", id="clear")

    def on_mount(self) -> None:
        self.update_status()
        self.query_one("#new").focus()

    def update_status(self) -> None:
        tasks = self.query(Task)
        done = sum(task.done for task in tasks)
        self.query_one("#status", Label).update(f"{done} of {len(tasks)} done")

    def on_task_toggled(self) -> None:
        self.update_status()

    @on(Input.Submitted, "#new")
    def add_task(self, message: Input.Submitted) -> None:
        if message.value.strip():
            self.query_one("#tasks").mount(Task(message.value.strip()))
            message.input.clear()
            message.input.focus()
            self.update_status()

    @on(Button.Pressed, "#clear")
    def clear_done(self) -> None:
        for task in self.query(Task):
            if task.done:
                task.remove()
        self.update_status()


if __name__ == "__main__":
    Todo().run()
