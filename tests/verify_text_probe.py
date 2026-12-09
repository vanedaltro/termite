"""Run the text_probe example in a pseudo-terminal and play the terminal.

The script answers the width probe with scripted replies (class widths,
DEC mode 2027 and XTVERSION), lets one probe time out, and checks the
example's `text_width_state` reply, the frame it draws afterwards (cursor
re-synchronisation after uncertain clusters, also inside a hyperlink) and
that mode 2027 is switched off again on close.

  python3 tests/verify_text_probe.py target/debug/examples/text_probe
"""

import fcntl
import json
import os
import pty
import struct
import subprocess
import sys
import termios
import time

PROBED = 12
DEADLINE = 20


def spawn(binary, *arguments):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 16, 60, 0, 0))
    environment = {key: value for key, value in os.environ.items()
                   if key not in ("TERMITE_TEXT_WIDTH", "TERM_PROGRAM", "VTE_VERSION", "WT_SESSION")}
    environment["TERM"] = "xterm-256color"
    process = subprocess.Popen([binary, "--json", *arguments], stdin=slave, stdout=slave,
                               stderr=slave, env=environment, close_fds=True)
    os.close(slave)
    return master, process


class Terminal:
    """The master side: everything the program wrote, read on demand."""

    def __init__(self, master, process):
        self.master = master
        self.process = process
        self.output = b""

    def read_until(self, marker, start=0):
        deadline = time.monotonic() + DEADLINE
        while marker not in self.output[start:]:
            if time.monotonic() > deadline:
                raise AssertionError(f"no {marker!r} in {self.output[-400:]!r}")
            self.read_some()
        return self.output.index(marker, start) + len(marker)

    def read_some(self):
        try:
            chunk = os.read(self.master, 65536)
        except OSError:
            chunk = b""
        if not chunk:
            if self.process.poll() is not None:
                raise AssertionError(f"exited {self.process.returncode}: {self.output[-400:]!r}")
            return
        self.output += chunk

    def finish(self):
        deadline = time.monotonic() + DEADLINE
        while self.process.poll() is None:
            if time.monotonic() > deadline:
                self.process.kill()
                raise AssertionError(f"still running: {self.output[-400:]!r}")
            try:
                chunk = os.read(self.master, 65536)
                self.output += chunk
            except OSError:
                break
        # Drain what is left after exit.
        while True:
            try:
                chunk = os.read(self.master, 65536)
            except OSError:
                break
            if not chunk:
                break
            self.output += chunk
        os.close(self.master)
        assert self.process.wait() == 0, self.output[-400:]
        text = self.output.decode("utf-8", "replace")
        # The reply is printed after the alternate screen is left.
        return json.loads(text[text.rindex("\x1b[?1049l") + len("\x1b[?1049l"):].strip())

    def reply(self, data):
        os.write(self.master, data)


def scripted():
    master, process = spawn(sys.argv[1])
    terminal = Terminal(master, process)
    end = terminal.read_until(b"\x1b[5n")
    request = terminal.output[:end].decode("utf-8", "replace")
    assert "\x1b[?2027$p\x1b[?2027h\x1b[?2027$p" in request, request
    assert request.count("\x1b[6n") == PROBED, request
    replies = b"\x1b[?2027;2$y\x1b[?2027;1$y"
    for index in range(PROBED):
        # emoji_vs16 and the ambiguous class one cell, the rest two.
        replies += b"\x1b[1;%dR" % (2 if index in (0, 11) else 3)
    terminal.reply(replies + b"\x1bP>|kitty(0.40.1)\x1b\\\x1b[0n")
    state = terminal.finish()
    after = terminal.output[end:].decode("utf-8", "replace")

    assert state["fallback"] == "modern", state
    assert state["base"] == "grapheme", state
    assert state["terminal"]["xtversion"] == "kitty(0.40.1)", state
    assert state["terminal"]["term"] == "xterm-256color", state
    probe = state["probe"]
    assert probe["ran"] and not probe["timed_out"] and probe["missing"] == [], probe
    assert probe["mode_2027_before"] == "reset" and probe["mode_2027"] == "set", probe
    assert probe["mode_2027_enabled"], probe
    assert probe["widths"]["emoji_vs16"] == 1 and probe["widths"]["flag"] == 2, probe
    assert state["overrides"]["emoji_vs16"] == 1 and state["resync"], state
    # The sample frame: ❤️ is one cell now, written with ECH, the cluster and CHA.
    assert "\x1b[1X❤️\x1b[3G" in after, after
    # The link row's emoji is re-synchronised by the hyperlink writer too.
    link = after.index("\x1b]8;;https://example.com/termite\x1b\\")
    assert "\x1b[1X\u2764\ufe0f\x1b[" in after[link:], after[link:]
    # Mode 2027 is switched off before the alternate screen is left.
    assert after.index("\x1b[?2027l") < after.rindex("\x1b[?1049l"), after
    print("text_probe: scripted replies, re-synchronised frame and mode 2027 restore verified")


def silent():
    master, process = spawn(sys.argv[1], "--timeout", "150")
    terminal = Terminal(master, process)
    end = terminal.read_until(b"\x1b[5n")
    started = time.monotonic()
    state = terminal.finish()
    after = terminal.output[end:].decode("utf-8", "replace")
    probe = state["probe"]
    assert probe["ran"] and probe["timed_out"], probe
    assert len(probe["missing"]) == PROBED and probe["widths"] == {}, probe
    assert probe["mode_2027"] == "unknown" and not probe["mode_2027_enabled"], probe
    assert state["fallback"] == "unknown" and state["base"] == "unicode", state
    assert state["overrides"]["emoji_zwj"] == "codepoints", state
    # The unconfirmed mode 2027 request is undone right after the probe.
    assert after.index("\x1b[?2027l") < after.index("\x1b[?1049l"), after
    assert time.monotonic() - started < DEADLINE
    print("text_probe: a silent terminal times out once and keeps the fallback row")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__.strip())
    scripted()
    silent()
