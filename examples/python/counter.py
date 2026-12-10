import sys
from termite_tui import EventKind, InputKind, Kind, Node, Session


def view(count):
    return [
        Node(1, Kind.COLUMN), Node(2, Kind.LABEL, 0, f"Count: {count}"),
        Node(3, Kind.ROW, 0), Node(4, Kind.BUTTON, 2, "[-]", 1),
        Node(5, Kind.BUTTON, 2, "[+]", 2),
    ]


def main():
    headless = "--headless" in sys.argv[1:]
    replay = iter((InputKind.TAB, InputKind.ENTER, InputKind.RESIZE, InputKind.BACK_TAB,
                   InputKind.ENTER, InputKind.BACK_TAB, InputKind.ESCAPE))
    with Session(headless=headless, columns=16, rows=3) as session:
        count = 0
        session.submit(view(count))
        while True:
            session.draw()
            if headless:
                print(session.snapshot().hex())
                session.inject(next(replay), 12, 3)
            event = session.poll(0 if headless else 250)
            while event.kind == EventKind.IDLE:
                event = session.poll(250)
            if headless:
                print(f"event {int(event.kind)} {event.action}")
            if event.kind == EventKind.QUIT:
                break
            if event.kind == EventKind.ACTION:
                count += {1: -1, 2: 1}.get(event.action, 0)
                session.submit(view(count))


if __name__ == "__main__":
    main()
