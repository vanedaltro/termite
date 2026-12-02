"""Register a separately built grammar module and replay runtime requests.

The line protocol matches syntax_grammar.c.
"""

import ctypes
import sys

from termite_tui import Session, TermiteError

if __name__ == "__main__":
    # The module stays loaded until the session closes.
    entry = getattr(ctypes.CDLL(sys.argv[1]), sys.argv[2])
    with Session(headless=True, columns=20, rows=2) as session:
        for line in sys.stdin:
            line = line.rstrip("\n")
            try:
                if line.startswith("register "):
                    session.register_syntax_grammar(line[9:], entry)
                    print('{"status":0}')
                else:
                    print(session.runtime(line))
            except TermiteError as error:
                print(f'{{"status":{error.status}}}')
