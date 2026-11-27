"""Replay newline-delimited dashboard documents from standard input."""

import sys

from termite_tui import Session


if __name__ == "__main__":
    with Session(headless=True, columns=18, rows=6) as session:
        for command in sys.stdin:
            print(session.runtime(command))
