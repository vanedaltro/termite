"""Run the screen-reader mode in a pseudo-terminal and check the transcript.

The screen_reader example is driven in the fullscreen, inline and fixed
viewports, with the mode forced on and through TERMITE_SCREEN_READER and
TERMITE_ACCESSIBILITY. Every run must write exactly the expected lines for
the screen outline, focus moves, a changed checkbox, notifications and the
three review keys, with the cursor after the last line, and nothing else
but the input-mode switches: no alternate screen, no cursor positioning, no
SGR colour or blink, no hidden cursor. The widget gallery is then tabbed
through every control and pane in the mode, and its whole byte stream must
hold no alternate-screen, cursor-position or SGR sequence and no
box-drawing, block element or braille character.

  python3 tests/verify_screen_reader.py target/debug/examples/screen_reader \\
      target/debug/examples/gallery
"""

import fcntl
import os
import pty
import re
import struct
import subprocess
import sys
import termios
import time

DEADLINE = 20

# The settings screen of the screen_reader example.
OUTLINE = [
    "Screen: Settings",
    "checkbox Reduce motion, not checked",
    "combobox Theme, dark, collapsed",
    "button Save",
    "Focus: checkbox Reduce motion, not checked, 1 of 3 controls",
]
CHECKED_OUTLINE = [
    "Screen: Settings",
    "checkbox Reduce motion, checked",
    "combobox Theme, dark, collapsed",
    "button Save",
    "Focus: checkbox Reduce motion, checked, 1 of 3 controls",
]

# Keys and the transcript lines each must add, in order.
SCRIPT = [
    (b"\t", ["combobox Theme, dark, collapsed, 2 of 3 controls"]),
    (b"\t", ["button Save, 3 of 3 controls"]),
    (b"\r", ["Information: Settings. Saved"]),
    (b"\x1bOQ", ["Alert: Error: Disk full"]),
    (b"\x1b[Z", ["combobox Theme, dark, collapsed, 2 of 3 controls"]),
    (b"\x1b[Z", ["checkbox Reduce motion, not checked, 1 of 3 controls"]),
    (b" ", ["checked"]),
    # Ctrl+Alt+R, Ctrl+Alt+S and Ctrl+Alt+N: Escape before the control byte.
    (b"\x1b\x12", ["checkbox Reduce motion, checked, 1 of 3 controls. Turns off animation"]),
    (b"\x1b\x13", CHECKED_OUTLINE),
    (b"\x1b\x0e", ["Information: Settings. Saved", "Alert: Error: Disk full"]),
]

# Private mode switches (mouse, paste, focus reports, cursor visibility).
PRIVATE_MODE = re.compile(rb"\x1b\[\?[0-9;]*[hl]")
ALTERNATE_SCREEN = re.compile(rb"\x1b\[\?(1049|1047|47)h")
CURSOR_POSITION = re.compile(rb"\x1b\[[0-9;]*[HfGd`]")
SGR = re.compile(rb"\x1b\[[0-9;:]*m")
HIDDEN_CURSOR = b"\x1b[?25l"


def environment(**extra):
    values = {key: value for key, value in os.environ.items()
              if not key.startswith("TERMITE_")}
    values["TERM"] = "xterm-256color"
    values.update(extra)
    return values


class Terminal:
    """The master side of a pseudo-terminal running one program."""

    def __init__(self, command, env, rows=16, columns=60):
        self.master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
        self.before = termios.tcgetattr(slave)
        self.slave = slave
        self.process = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave,
                                        env=env, close_fds=True, start_new_session=True)
        self.output = b""

    def read_some(self, wait=0.2):
        import select

        if select.select([self.master], [], [], wait)[0]:
            try:
                chunk = os.read(self.master, 65536)
            except OSError:
                chunk = b""
            self.output += chunk
            return bool(chunk)
        return False

    def wait_for(self, predicate, what):
        deadline = time.monotonic() + DEADLINE
        while not predicate(self.output):
            if time.monotonic() > deadline:
                raise AssertionError(f"no {what} in {self.output[-600:]!r}")
            if self.process.poll() is not None and not self.read_some(0):
                raise AssertionError(
                    f"exited {self.process.returncode} before {what}: {self.output[-600:]!r}")
            self.read_some()

    def send(self, data):
        os.write(self.master, data)

    def finish(self, quit_key):
        self.send(quit_key)
        deadline = time.monotonic() + DEADLINE
        while self.process.poll() is None:
            if time.monotonic() > deadline:
                self.process.kill()
                raise AssertionError(f"still running: {self.output[-600:]!r}")
            self.read_some(0.05)
        while self.read_some(0.05):
            pass
        assert self.process.returncode == 0, (self.process.returncode, self.output[-600:])
        assert termios.tcgetattr(self.slave) == self.before, "terminal modes not restored"
        os.close(self.master)
        os.close(self.slave)


def transcript(output):
    """The written text with the private mode switches removed."""
    return PRIVATE_MODE.sub(b"", output).decode("utf-8")


def assert_plain(output, what):
    assert not ALTERNATE_SCREEN.search(output), (what, "alternate screen")
    assert not CURSOR_POSITION.search(output), (what, CURSOR_POSITION.search(output))
    assert not SGR.search(output), (what, SGR.search(output))
    assert HIDDEN_CURSOR not in output, (what, "hidden cursor")
    text = transcript(output)
    decoration = [character for character in text
                  if 0x2500 <= ord(character) <= 0x259F or 0x2800 <= ord(character) <= 0x28FF]
    assert not decoration, (what, decoration[:10])
    return text


def verify_settings(binary, arguments, env, what):
    terminal = Terminal([binary, *arguments], env)
    expected = list(OUTLINE)

    def written(count):
        return lambda output: transcript(output).count("\r\n") >= count

    terminal.wait_for(written(len(expected)), f"{what}: the outline")
    for key, lines in SCRIPT:
        terminal.send(key)
        expected.extend(lines)
        terminal.wait_for(written(len(expected)), f"{what}: {lines[-1]!r}")
    terminal.finish(b"q")
    text = assert_plain(terminal.output, what)
    # Exactly the expected lines, each ending with CR LF, so the cursor
    # rests after the last one.
    assert text == "".join(f"{line}\r\n" for line in expected), (what, text)
    print(f"{what}: {len(expected)} transcript lines, cursor after the last line")


def verify_painted_without_environment(binary):
    """--env without the variables paints cells as before."""
    terminal = Terminal([binary, "fullscreen", "--env"], environment())
    terminal.wait_for(lambda output: b"Reduce motion" in output, "painted checkbox")
    terminal.finish(b"q")
    assert ALTERNATE_SCREEN.search(terminal.output), "the default mode uses the alternate screen"
    assert b"Screen: Settings" not in terminal.output
    print("without the environment the example paints cells on the alternate screen")


def verify_gallery(binary):
    terminal = Terminal([binary, "--screen-reader"], environment(), rows=24, columns=80)

    def settle(key, what):
        """Send `key`, then the replay review key, and wait for its reply: the
        keys are handled in order, so the key's own lines are written by then."""
        marker = "No announcements\r\n"
        count = transcript(terminal.output).count(marker)
        terminal.send(key + b"\x1b\x0e")
        terminal.wait_for(lambda output: transcript(output).count(marker) > count, what)

    terminal.wait_for(lambda output: b"Screen: Termite Gallery" in output, "gallery outline")
    terminal.wait_for(lambda output: b"\r\nFocus: " in output, "gallery focus line")
    # F1-F5 switch panes; Tab then moves through the controls of each.
    for pane in (b"\x1bOP", b"\x1bOQ", b"\x1bOR", b"\x1bOS", b"\x1b[15~"):
        settle(pane, f"pane switch {pane!r}")
        for _ in range(12):
            settle(b"\t", "Tab")
    focus_lines = transcript(terminal.output).count("\r\n")
    for review in (b"\x1b\x12", b"\x1b\x13"):
        settle(review, f"review {review!r}")
    assert transcript(terminal.output).count("Screen: Termite Gallery") == 2
    assert transcript(terminal.output).count("\r\n") > focus_lines + 2
    terminal.finish(b"\x1b")
    text = assert_plain(terminal.output, "gallery")
    assert text.endswith("\r\n"), text[-200:]
    print(f"gallery: {text.count(chr(10))} plain transcript lines over five panes, "
          "no alternate screen, positioning, SGR or decoration")


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__.strip())
    example, gallery = (os.path.abspath(path) for path in sys.argv[1:])
    for viewport in ("fullscreen", "inline", "fixed"):
        verify_settings(example, [viewport], environment(), f"{viewport} viewport")
    verify_settings(example, ["fullscreen", "--env"], environment(TERMITE_SCREEN_READER="1"),
                    "TERMITE_SCREEN_READER=1")
    verify_settings(example, ["inline", "--env"],
                    environment(TERMITE_ACCESSIBILITY="reduced-motion,screen-reader"),
                    "TERMITE_ACCESSIBILITY=screen-reader")
    verify_painted_without_environment(example)
    verify_gallery(gallery)


if __name__ == "__main__":
    main()
