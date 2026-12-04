"""The tutorial's to-do list in Python, on Termite's document protocol.

Run it in a terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/todo.py

Type a task and press Enter to add it, Tab to a task and press Enter to tick
it off, and Escape to exit. `--headless` replays a fixed session off-screen
and prints the resulting list.
"""

import json
import sys

from termite_tui import Session

CSS = """
#app { background: #0a1020; padding: 1 2; }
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

CLEAR = 6
TASK = 100  # task i uses TASK + i as its node key and its action
FIELD = 10_000  # the input field's first key; each added task moves it on


class Todo:
    def __init__(self, session):
        self.session = session
        self.tasks = [{"title": title, "done": False}
                      for title in ("Buy milk", "Write the release notes", "Water the plants")]
        self.field = FIELD

    def call(self, op, **fields):
        """Send one document request and decode its reply."""
        return json.loads(self.session.runtime(json.dumps({"op": op, **fields})))

    def view(self):
        done = sum(task["done"] for task in self.tasks)
        tasks = [{
            "kind": "button", "key": TASK + index, "action": TASK + index,
            "text": ("[x] " if task["done"] else "[ ] ") + task["title"],
            "classes": ["task", "done"] if task["done"] else ["task"],
        } for index, task in enumerate(self.tasks)]
        return {"kind": "column", "key": 1, "id": "app", "children": [
            {"kind": "label", "key": 2, "id": "title", "text": "Termite to-do"},
            {"kind": "label", "key": 3, "id": "status",
             "text": f"{done} of {len(self.tasks)} done"},
            {"kind": "column", "key": 4, "id": "tasks", "border_title": " Tasks ",
             "children": tasks},
            {"kind": "row", "key": 5, "id": "form", "children": [
                {"kind": "editor", "mode": "field", "key": self.field, "id": "new",
                 "options": {"placeholder": "What needs doing?"}},
                {"kind": "button", "key": CLEAR, "id": "clear", "text": "Clear done",
                 "action": CLEAR},
            ]},
        ]}

    def start(self):
        self.call("stylesheet", css=CSS)
        self.call("submit", root=self.view())
        self.call("focus", key=self.field)

    def step(self, timeout_ms):
        """Handle one input. Returns False once the user asks to exit."""
        changed = added = False
        routed = self.call("poll_interaction", timeout_ms=timeout_ms)
        outcome = routed["outcome"] if routed else {}
        if outcome.get("kind") == "quit":
            return False
        if outcome.get("kind") == "action":
            action = outcome["action"]
            if action == CLEAR:
                self.tasks = [task for task in self.tasks if not task["done"]]
                changed = True
            elif 0 <= action - TASK < len(self.tasks):
                task = self.tasks[action - TASK]
                task["done"] = not task["done"]
                changed = True
        while (event := self.call("poll_widget")) is not None:
            edit = event["outcome"].get("event")
            if isinstance(edit, dict) and edit.get("submitted", "").strip():
                self.tasks.append({"title": edit["submitted"].strip(), "done": False})
                self.field += 1  # a new key mounts a new, empty field
                changed = added = True
        if changed:
            self.call("submit", root=self.view())
            if added or self.call("draw")["focus"] is None:
                self.call("focus", key=self.field)
        return True


def key(name):
    return {"kind": "key", "key": name, "phase": "press"}


def replay(app):
    """The same scripted session as the Rust example's `--svg` export."""
    script = [{"kind": "paste", "text": "Book the dentist"}, key("enter"),
              key("tab"), key("tab"), key("enter"),
              key("tab"), key("tab"), key("enter"),
              key("tab"), key("tab")]
    for interaction in script:
        app.call("inject_interaction", input=interaction)
        app.step(0)
    for task in app.tasks:
        print(("[x] " if task["done"] else "[ ] ") + task["title"])


def main():
    headless = "--headless" in sys.argv[1:]
    settings = {"headless": True, "columns": 64, "rows": 18} if headless else {
        "options": {"backend": "crossterm", "viewport": {"kind": "fullscreen"},
                    "input": {"mouse": True, "paste": True}}}
    with Session(**settings) as session:
        app = Todo(session)
        app.start()
        if headless:
            replay(app)
            return
        while True:
            app.call("draw")
            if not app.step(50):
                break


if __name__ == "__main__":
    main()
