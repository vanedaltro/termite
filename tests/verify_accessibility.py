"""Check the accessibility examples through staged C, C++, Python, Go and Lua consumers.

Each example names two icon-only buttons ("▶" and "★") for screen readers.
With --headless it prints the replies of the accessibility queries, an
announcement and the screen-reader transcript, which must be the same in
every language. Live in a pseudo-terminal, it paints the screen as usual
unless the user opts in with TERMITE_SCREEN_READER=1 (the examples sample
the environment only because their open options ask for it); then it writes
the transcript, and pressing Enter on a button writes its announcement.

  python3 tests/verify_accessibility.py STAGE LUA

STAGE holds c-accessibility, cpp-accessibility, accessibility.py,
go-accessibility and accessibility.lua, as tests/verify-consumers.sh stages
them.
"""

from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from verify_screen_reader import ALTERNATE_SCREEN, CURSOR_POSITION, PRIVATE_MODE, SGR, Terminal

EXPECTED = [
    {"text": "Screen: Player\nbutton Play\nbutton Add to favourites\n"
             "Focus: button Play, 1 of 2 controls\n"},
    {"active": "2", "focus": 2, "nodes": [
        {"depth": 1, "id": "3", "key": 3, "name": "Add to favourites", "parent": "screen",
         "role": "button", "states": {"focusable": True}}]},
    {"announcements": [], "events": []},
    None,
    {"announcements": [{"politeness": "polite", "text": "Added to favourites", "time_ms": 0}],
     "events": [{"id": "3", "kind": "focus", "name": "Add to favourites", "role": "button"}]},
    {"enabled": False},
    None,
    {"lines": [
        {"kind": "screen", "text": "Screen: Player"},
        {"kind": "outline", "text": "button Play"},
        {"kind": "outline", "text": "button Add to favourites"},
        {"kind": "focus", "text": "Focus: button Add to favourites, 2 of 2 controls"}]},
]

OUTLINE = ["Screen: Player", "button Play", "button Add to favourites",
           "Focus: button Play, 1 of 2 controls"]
# Keys and the transcript lines each must add, in order.
SCRIPT = [
    (b"\r", ["Playing"]),
    (b"\t", ["button Add to favourites, 2 of 2 controls"]),
    (b"\r", ["Added to favourites"]),
]


def environment(**extra):
    # Keep the library location; drop every preference the examples read.
    values = {key: value for key, value in os.environ.items()
              if not key.startswith("TERMITE_") or key == "TERMITE_LIBRARY"}
    values["TERM"] = "xterm-256color"
    values.update(extra)
    return values


def transcript(output):
    """The written lines without the input-mode switches."""
    text = PRIVATE_MODE.sub(b"", output).decode("utf-8", "replace")
    return [line for line in text.split("\r\n") if line]


@contextmanager
def stopped_on_failure(terminal):
    """Kill the program when a check fails before it exits."""
    try:
        yield
    except BaseException:
        if terminal.process.poll() is None:
            terminal.process.kill()
            terminal.process.wait()
        raise


def verify_headless(name, command, stage):
    result = subprocess.run([*command, "--headless"], cwd=stage, env=environment(),
                            capture_output=True, text=True, timeout=30, check=True)
    lines = result.stdout.splitlines()
    replies = [json.loads(line) for line in lines]
    assert replies == EXPECTED, (name, lines)
    return lines


def verify_live(name, command, stage):
    painted = Terminal(command, environment(TERMITE_ACCESSIBILITY="reduced-motion"), rows=8,
                       columns=40)
    with stopped_on_failure(painted):
        painted.wait_for(lambda output: "★".encode() in output, "painted icons")
        painted.finish(b"\x1b")
    assert ALTERNATE_SCREEN.search(painted.output), (name, painted.output[-300:])
    assert b"Screen: Player" not in painted.output, name

    reader = Terminal(command, environment(TERMITE_SCREEN_READER="1"), rows=8, columns=40)
    with stopped_on_failure(reader):
        reader.wait_for(lambda output: len(transcript(output)) >= len(OUTLINE), "outline")
        expected = list(OUTLINE)
        for key, lines in SCRIPT:
            reader.send(key)
            expected += lines
            reader.wait_for(lambda output: len(transcript(output)) >= len(expected),
                            f"lines after {key!r}")
        reader.finish(b"\x1b")
    output = reader.output
    assert transcript(output) == expected, (name, transcript(output))
    for pattern in (ALTERNATE_SCREEN, CURSOR_POSITION, SGR):
        assert not pattern.search(output), (name, pattern.pattern, output[-300:])
    assert "▶".encode() not in output and "★".encode() not in output, name


def main():
    stage = Path(sys.argv[1]).resolve()
    lua = sys.argv[2]
    commands = {
        "C": [str(stage / "c-accessibility")],
        "C++": [str(stage / "cpp-accessibility")],
        "Python": [sys.executable, str(stage / "accessibility.py")],
        "Go": [str(stage / "go-accessibility")],
        "Lua": [lua, str(stage / "accessibility.lua")],
    }
    outputs = {name: verify_headless(name, command, stage) for name, command in commands.items()}
    assert len({tuple(lines) for lines in outputs.values()}) == 1, outputs
    print("C, C++, Python, Go and Lua: named icon buttons, announcements and the "
          "screen-reader transcript reply identically")
    for name, command in commands.items():
        verify_live(name, command, stage)
        print(f"{name}: icons painted by default; with TERMITE_SCREEN_READER=1 the transcript "
              "names them and announces each press")


if __name__ == "__main__":
    if re.match(r"win", sys.platform):
        raise SystemExit("verify_accessibility.py needs a Unix pseudo-terminal")
    main()
