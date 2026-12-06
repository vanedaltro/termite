"""The `app_counter.py` counter written by hand against the scene protocol.

No application layer: integer keys and action numbers, one stylesheet, two
key bindings and a polling loop that resubmits a label's text through the
keyed `update` request. It draws the same frames as `app_counter.py` cell
for cell, which `tests/python/test_app_snapshots.py` checks. Run it in a
terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/counter_scene.py

Press `+` or click the buttons to count, and `q` or Escape to quit.
"""

import json

from termite_tui import Session

VALUE, DEC, INC, QUIT, ADD = 3, 5, 6, 100, 101


class Counter:
    def __init__(self, session):
        self.session = session
        self.count = 0

    def call(self, op, **fields):
        """Send one document request and decode its reply."""
        return json.loads(self.session.runtime(json.dumps({"op": op, **fields})))

    def start(self):
        for key, action, label in (("q", QUIT, "Quit"), ("+", ADD, "Add")):
            self.call("register_binding", scope="global", binding={
                "shortcut": {"key": {"character": key}}, "action": action, "label": label})
        self.call("stylesheet", css="#bar { dock: bottom; }\n#value { color: #61d6cf; }")
        self.call("submit", root={"kind": "column", "key": 1, "children": [
            {"kind": "column", "key": 2, "children": [
                {"kind": "label", "key": VALUE, "id": "value", "text": "0"},
                {"kind": "row", "key": 4, "children": [
                    {"kind": "button", "key": DEC, "text": "-", "action": DEC},
                    {"kind": "button", "key": INC, "text": "+", "action": INC},
                ]},
            ]},
            {"kind": "footer", "key": 7, "id": "bar"},
        ]})

    def step(self, timeout_ms):
        """Handle one input. Returns False once the user asks to exit."""
        routed = self.call("poll_interaction", timeout_ms=timeout_ms)
        outcome = routed["outcome"] if routed else {}
        action = outcome.get("action") if outcome.get("kind") == "action" else None
        if outcome.get("kind") == "quit" or action == QUIT:
            return False
        if action in (DEC, INC, ADD):
            self.count += -1 if action == DEC else 1
            self.call("update", changes=[
                {"property": "text", "key": VALUE, "value": str(self.count)}])
        return True


def main():
    options = {"backend": "crossterm", "viewport": {"kind": "fullscreen"},
               "input": {"mouse": True}}
    with Session(options=options) as session:
        app = Counter(session)
        app.start()
        while True:
            app.call("draw")
            if not app.step(250):
                break


if __name__ == "__main__":
    main()
