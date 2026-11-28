"""Replay newline-delimited dashboard documents from standard input."""

import json
import sys

from termite_tui import Session, Style, authoring


def compose(session):
    styled = authoring.label(3, 'TUI "界"', Style(foreground=2, bold=True))
    table = {"kind": "table", "key": 4, "columns": [
        {"key": 1, "header": "Value", "width": 8},
    ], "rows": [authoring.table_row(10, {1: r"a\b"})], "options": {"height": 2}}
    root = authoring.column(1, authoring.row(2, styled), table)
    session.runtime(json.dumps({"op": "submit", "root": root}))


if __name__ == "__main__":
    settings = {"headless": True, "columns": 18, "rows": 6}
    composing = len(sys.argv) > 1 and sys.argv[1] == "--compose"
    if len(sys.argv) > 1 and not composing:
        document = json.loads(sys.argv[1])
        if document["version"] != 1:
            raise ValueError("unsupported session options version")
        settings = {"options": document["options"]}
    with Session(**settings) as session:
        if composing:
            compose(session)
        for command in sys.stdin:
            print(session.runtime(command))
