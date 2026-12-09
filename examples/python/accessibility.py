"""Icon-only buttons named for screen readers (ABI 1.140 and 1.146).

The buttons draw "▶" and "★"; their accessible names say what they do. Run
it in a terminal and press Enter on a button to hear an announcement, or opt
in to the screen-reader transcript with TERMITE_SCREEN_READER=1. --headless
prints the accessibility replies the consumer checks compare. The
application layer writes the same with
``Button("▶", accessible_name="Play")`` and ``App.announce``.
"""

import json
import sys

from termite_tui import EventKind, Session


def request(op, **fields):
    return json.dumps({"op": op, **fields}, ensure_ascii=False)


def button(key, text, action, **accessible):
    return {"kind": "button", "key": key, "text": text, "action": action,
            "accessible": accessible}


def mount(session):
    session.runtime(request("set_title", title="Player"))
    session.runtime(request("submit", root={"kind": "column", "key": 1, "children": [
        button(2, "▶", 1, name="Play", description="Starts the current track"),
        button(3, "★", 2, name="Add to favourites"),
        {"kind": "label", "key": 4, "text": "Ready", "accessible": {"live": "polite"}},
    ]}))


def headless(session):
    mount(session)
    print(session.runtime(request("accessibility_text")))
    print(session.runtime(request("accessibility_tree", root=3, bounds=False)))
    print(session.runtime(request("accessibility_events")))
    session.runtime(request("inject_interaction",
                            input={"kind": "key", "key": "tab", "phase": "press"}))
    session.runtime(request("poll_interaction", timeout_ms=0))
    print(session.runtime(request("announce", text="Added to favourites", politeness="polite")))
    print(session.runtime(request("accessibility_events")))
    print(session.runtime(request("reduced_motion")))
    print(session.runtime(request("screen_reader", enabled=True)))
    print(session.runtime(request("screen_reader_transcript")))


def live(session):
    mount(session)
    while True:
        session.draw()
        event = session.poll(250)
        if event.kind == EventKind.QUIT:
            break
        if event.kind == EventKind.ACTION:
            session.announce("Playing" if event.action == 1 else "Added to favourites")


def main():
    if "--headless" in sys.argv[1:]:
        with Session(headless=True, columns=40, rows=6) as session:
            headless(session)
        return
    # The environment (TERMITE_SCREEN_READER, TERMITE_ACCESSIBILITY) is read
    # only because the options ask for it.
    with Session(options={"backend": "crossterm", "viewport": {"kind": "fullscreen"},
                          "accessibility": {"environment": True}}) as session:
        live(session)


if __name__ == "__main__":
    main()
