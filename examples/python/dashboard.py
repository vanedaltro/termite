"""Replay newline-delimited dashboard documents from standard input."""

import json
import sys

from termite_tui import Session


if __name__ == "__main__":
    settings = {"headless": True, "columns": 18, "rows": 6}
    if len(sys.argv) > 1:
        document = json.loads(sys.argv[1])
        if document["version"] != 1:
            raise ValueError("unsupported session options version")
        settings = {"options": document["options"]}
    with Session(**settings) as session:
        for command in sys.stdin:
            print(session.runtime(command))
