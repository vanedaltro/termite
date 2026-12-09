#!/usr/bin/env python3
"""Run the examples inside real terminal emulators and multiplexers.

    python3 tests/verify_real_terminals.py tmux   EXAMPLES_DIR
    python3 tests/verify_real_terminals.py screen EXAMPLES_DIR
    python3 tests/verify_real_terminals.py bridge COLUMNS ROWS -- COMMAND [ARGS...]

EXAMPLES_DIR holds the built `quickstart`, `gallery`, `image_viewer` and
`system_monitor` examples (`target/debug/examples`).

`tmux` runs each example in a detached tmux server, types with `send-keys`,
pastes with `paste-buffer -p` (a real bracketed paste, sent only because the
application asked tmux for it), clicks with SGR mouse reports, resizes the
window and reads the screen back with `capture-pane`. It also reads tmux's own
view of the terminal modes: the alternate screen, mouse tracking and the
window title, while running and after exit.

`screen` runs the quick start and the gallery in a detached GNU Screen session
and reads the screen with `hardcopy`.

`bridge` is the pseudo-terminal half of the xterm.js check
(tests/verify_xterm_js.cjs): it runs COMMAND in a PTY, copies the output to
standard output, and reads JSON lines from standard input:
`{"input": BASE64}` writes to the PTY, `{"resize": [COLUMNS, ROWS]}` resizes
it. It exits with the command's status once the command exits.

Every wait polls for a condition with a generous deadline; nothing waits a
fixed time for asynchronous work.
"""

import base64
import fcntl
import json
import os
import pty
import select
import shlex
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path

DEADLINE = 30.0
HALF_BLOCKS = set("▀▄")
QUADRANTS = set("▖▗▘▙▚▛▜▝▞▟▌▐")


def wait_until(condition, describe, timeout=DEADLINE):
    """Poll `condition` until it returns a truthy value or the deadline passes."""
    deadline = time.monotonic() + timeout
    while True:
        value = condition()
        if value:
            return value
        if time.monotonic() > deadline:
            raise AssertionError(f"timed out waiting for {describe()}")
        time.sleep(0.05)  # allow-sleep: the poll interval of a condition wait


class Tmux:
    """One private tmux server with one session running one command."""

    def __init__(self, command, columns, rows):
        self.socket = f"termite-{os.getpid()}-{int(time.monotonic() * 1000)}"
        self.run("-f", "/dev/null", "new-session", "-d", "-s", "main",
                 "-x", str(columns), "-y", str(rows), "sleep 600")
        for option in (("remain-on-exit", "on"), ("window-size", "manual"),
                       ("default-terminal", "tmux-256color"), ("set-clipboard", "off")):
            self.run("set-option", "-g", *option)
        self.run("set-window-option", "-g", "remain-on-exit", "on")
        environment = "TERM=tmux-256color LANG=C.UTF-8 LC_ALL=C.UTF-8"
        # The shell records the example's exit status in a file, so the check
        # does not depend on when tmux reaps the child and fills in
        # pane_dead_status (with tmux 3.4 on Ubuntu that sometimes never
        # happened within the deadline although the example had exited).
        self.directory = tempfile.TemporaryDirectory()
        self.status_file = Path(self.directory.name) / "status"
        script = f"{shlex.quote(str(command))}; echo $? > {shlex.quote(str(self.status_file))}"
        self.run("respawn-pane", "-k", "-t", "main",
                 f"env {environment} sh -c {shlex.quote(script)}")

    def run(self, *arguments, check=True):
        result = subprocess.run(["tmux", "-u", "-L", self.socket, *arguments],
                                capture_output=True, text=True, timeout=DEADLINE)
        if check and result.returncode != 0:
            raise AssertionError(f"tmux {' '.join(arguments)}: {result.stderr.strip()}")
        return result.stdout

    def screen(self):
        output = self.run("capture-pane", "-p", "-t", "main")
        return output.removesuffix("\n").split("\n")

    def text(self):
        return "\n".join(self.screen())

    def field(self, name):
        return self.run("display-message", "-p", "-t", "main", f"#{{{name}}}").strip()

    def wait_text(self, text):
        return wait_until(lambda: text in self.text(),
                          lambda: f"{text!r} in tmux:\n{self.text()}")

    def wait_gone(self, text):
        return wait_until(lambda: text not in self.text(),
                          lambda: f"{text!r} to disappear in tmux:\n{self.text()}")

    def keys(self, *keys):
        self.run("send-keys", "-t", "main", *keys)

    def literal(self, data):
        self.run("send-keys", "-t", "main", "-l", data)

    def paste(self, text):
        self.run("set-buffer", "-b", "termite", text)
        self.run("paste-buffer", "-p", "-d", "-b", "termite", "-t", "main")

    def click(self, column, row):
        """An SGR left click at a zero-based cell, as tmux forwards one."""
        self.literal(f"\x1b[<0;{column + 1};{row + 1}M")
        self.literal(f"\x1b[<0;{column + 1};{row + 1}m")

    def resize(self, columns, rows):
        self.run("resize-window", "-t", "main", "-x", str(columns), "-y", str(rows))

    def wait_exit(self):
        def status():
            try:
                return self.status_file.read_text().strip() or None
            except FileNotFoundError:
                return None

        code = wait_until(status, lambda: f"the example to exit:\n{self.text()}")
        assert code == "0", f"exit status {code!r}:\n{self.text()}"
        wait_until(lambda: self.field("pane_dead") == "1",
                   lambda: f"the tmux pane to close:\n{self.text()}")

    def close(self):
        self.run("kill-server", check=False)
        self.directory.cleanup()


def locate(screen, text):
    for row, line in enumerate(screen):
        column = line.find(text)
        if column >= 0:
            return column, row
    raise AssertionError(f"{text!r} not on screen:\n" + "\n".join(screen))


def last_row(screen):
    return max((row for row, line in enumerate(screen) if line.strip()), default=-1)


def tmux_quickstart(examples):
    tmux = Tmux(examples / "quickstart", 50, 10)
    try:
        tmux.wait_text("Count: 0")
        tmux.wait_text("[+]")
        assert tmux.field("alternate_on") == "1", "the quick start runs on the alternate screen"
        tmux.keys("Tab", "Enter")
        tmux.wait_text("Count: 1")
        tmux.keys("Tab", "Enter")
        tmux.wait_text("Count: 0")
        tmux.keys("C-c")
        tmux.wait_exit()
        assert tmux.field("alternate_on") == "0", "the alternate screen is left on exit"
    finally:
        tmux.close()
    print("tmux quickstart: rendered, focus and activation by keys, Ctrl+C exit, screen restored")


def tmux_gallery(examples):
    tmux = Tmux(examples / "gallery", 100, 30)
    try:
        tmux.wait_text("Termite Gallery")
        assert tmux.field("alternate_on") == "1"
        modes = {name: tmux.field(name) for name in
                 ("mouse_sgr_flag", "mouse_standard_flag", "mouse_button_flag", "mouse_any_flag")}
        assert modes["mouse_sgr_flag"] == "1", modes
        assert "1" in (modes["mouse_standard_flag"], modes["mouse_button_flag"], modes["mouse_any_flag"]), modes

        tmux.keys("Right")
        tmux.wait_text("Editable field")
        tmux.keys("Tab")
        tmux.paste("TMUX_PASTE")
        tmux.wait_text("TMUX_PASTE")
        tmux.keys("Enter")
        tmux.wait_text("Submitted TMUX_PASTE")

        column, row = locate(tmux.screen(), "Controls")
        tmux.click(column + 1, row)
        tmux.wait_text("Enable alerts")

        # The key footer is wider than 72 columns; after the resize it must be
        # redrawn clipped to the new width, with the page still shown.
        before = tmux.screen()
        footer = before[last_row(before)].strip()
        assert footer.startswith("Escape Exit") and len(footer) > 72, footer
        tmux.resize(72, 22)

        def relaid():
            screen = tmux.screen()
            rows = [line.rstrip() for line in screen if line.startswith("Escape Exit")]
            return (len(screen) == 22 and rows and len(rows[0]) <= 72
                    and footer.startswith(rows[0]) and "Enable alerts" in "\n".join(screen))

        wait_until(relaid, lambda: f"a 72x22 relayout:\n{tmux.text()}")

        tmux.keys("F4")
        tmux.wait_text("February 2024")
        tmux.keys("Escape")
        tmux.wait_exit()
        assert tmux.field("alternate_on") == "0"
        assert tmux.field("mouse_sgr_flag") == "0" and tmux.field("mouse_any_flag") == "0"
    finally:
        tmux.close()
    print("tmux gallery: alternate screen, mouse modes, bracketed paste, SGR click, resize relayout, "
          "F4, Escape exit and mode restoration")


def glyphs(text, alphabet):
    return sum(1 for character in text if character in alphabet)


def braille(text):
    return sum(1 for character in text if 0x2801 <= ord(character) <= 0x28FF)


def tmux_image_fallback(examples):
    tmux = Tmux(examples / "image_viewer", 60, 20)
    try:
        tmux.wait_text("· cells")
        wait_until(lambda: glyphs(tmux.text(), HALF_BLOCKS) > 100,
                   lambda: f"half-block image cells:\n{tmux.text()}")
        tmux.keys("c")
        tmux.wait_text("(quadrant)")
        wait_until(lambda: glyphs(tmux.text(), QUADRANTS) > 20,
                   lambda: f"quadrant image cells:\n{tmux.text()}")
        tmux.keys("c")
        tmux.wait_text("(braille)")
        wait_until(lambda: braille(tmux.text()) > 100, lambda: f"braille image cells:\n{tmux.text()}")
        tmux.keys("q")
        tmux.wait_exit()
    finally:
        tmux.close()
    print("tmux image fallback: detected cells inside tmux; half-block, quadrant and braille drawn")


def tmux_system_monitor(examples):
    tmux = Tmux(examples / "system_monitor", 120, 44)
    try:
        for text in ("termite sysmon", "Per-core load", "Processes"):
            tmux.wait_text(text)
        tmux.resize(72, 32)
        tmux.wait_gone("Per-core load")
        tmux.wait_text("Processes")
        tmux.keys("q")
        tmux.wait_exit()
    finally:
        tmux.close()
    print("tmux system monitor: wide layout, narrow relayout on resize, q exit")


class Screen:
    """One detached GNU Screen session running one command."""

    def __init__(self, command, directory):
        self.name = f"termite-{os.getpid()}-{int(time.monotonic() * 1000)}"
        self.directory = directory
        self.status = directory / "status"
        self.copy = directory / "hardcopy"
        # A private socket directory: the system one may be missing or have
        # permissions Screen refuses on a CI runner.
        sockets = directory / "sockets"
        sockets.mkdir(mode=0o700)
        self.environment = {**os.environ, "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8",
                            "SCREENDIR": str(sockets)}
        script = f"{command}; echo $? > {self.status}"
        subprocess.run(["screen", "-U", "-dmS", self.name, "-T", "xterm-256color",
                        "sh", "-c", script], check=True, timeout=DEADLINE, env=self.environment)

    def command(self, *arguments):
        subprocess.run(["screen", "-S", self.name, "-p", "0", "-X", *arguments],
                       capture_output=True, timeout=DEADLINE, env=self.environment)

    def text(self):
        self.copy.unlink(missing_ok=True)
        self.command("hardcopy", str(self.copy))
        try:
            return self.copy.read_text(encoding="utf-8", errors="replace")
        except FileNotFoundError:
            return ""

    def wait_text(self, text):
        return wait_until(lambda: text in self.text(),
                          lambda: f"{text!r} in screen:\n{self.text()}")

    def stuff(self, data):
        self.command("stuff", data)

    def wait_exit(self):
        wait_until(self.status.exists, lambda: f"the example to exit:\n{self.text()}")
        status = self.status.read_text().strip()
        assert status == "0", f"exit status {status}"

    def close(self):
        subprocess.run(["screen", "-S", self.name, "-X", "quit"], capture_output=True, env=self.environment)


def screen_checks(examples):
    with tempfile.TemporaryDirectory() as directory:
        session = Screen(examples / "quickstart", Path(directory))
        try:
            session.wait_text("Count: 0")
            session.stuff("\t\r")
            session.wait_text("Count: 1")
            session.stuff("\x03")
            session.wait_exit()
        finally:
            session.close()
    print("screen quickstart: rendered, Tab and Enter, Ctrl+C exit")
    with tempfile.TemporaryDirectory() as directory:
        session = Screen(examples / "gallery", Path(directory))
        try:
            session.wait_text("Content")
            session.stuff("\x1b[C")
            session.wait_text("Editable field")
            session.stuff("\x1bOS")
            session.wait_text("February 2024")
            session.stuff("\x1b")
            session.wait_exit()
        finally:
            session.close()
    print("screen gallery: rendered, arrow and F4 navigation, Escape exit")


def bridge(columns, rows, command):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
    before = termios.tcgetattr(slave)
    environment = {**os.environ, "TERM": "xterm-256color", "COLORTERM": "truecolor"}
    for name in ("TMUX", "STY", "TERM_PROGRAM", "KITTY_WINDOW_ID", "TERMITE_IMAGE_PROTOCOL"):
        environment.pop(name, None)
    process = subprocess.Popen(command, stdin=slave, stdout=slave, start_new_session=True,
                               env=environment)
    out = sys.stdout.buffer
    stdin = sys.stdin.buffer.fileno()
    pending = b""
    open_input = True
    while True:
        watched = [master] + ([stdin] if open_input else [])
        ready = select.select(watched, [], [], 0.05)[0]
        if master in ready:
            try:
                data = os.read(master, 65536)
            except OSError:
                data = b""
            if data:
                out.write(data)
                out.flush()
        if stdin in ready:
            chunk = os.read(stdin, 65536)
            if not chunk:
                open_input = False
            pending += chunk
            while b"\n" in pending:
                line, pending = pending.split(b"\n", 1)
                message = json.loads(line)
                if "input" in message:
                    os.write(master, base64.b64decode(message["input"]))
                if "resize" in message:
                    new_columns, new_rows = message["resize"]
                    fcntl.ioctl(slave, termios.TIOCSWINSZ,
                                struct.pack("HHHH", new_rows, new_columns, 0, 0))
                    os.killpg(process.pid, signal.SIGWINCH)
        if process.poll() is not None and master not in ready:
            break
    restored = termios.tcgetattr(slave) == before
    os.close(master)
    os.close(slave)
    if not restored:
        print("bridge: terminal attributes were not restored", file=sys.stderr)
        return 3
    return process.returncode


def main():
    if len(sys.argv) >= 2 and sys.argv[1] == "bridge":
        separator = sys.argv.index("--")
        columns, rows = int(sys.argv[2]), int(sys.argv[3])
        sys.exit(bridge(columns, rows, sys.argv[separator + 1:]))
    if len(sys.argv) != 3 or sys.argv[1] not in ("tmux", "screen"):
        sys.exit(__doc__)
    examples = Path(sys.argv[2]).resolve()
    if sys.argv[1] == "tmux":
        assert shutil.which("tmux"), "tmux is not installed"
        print(subprocess.run(["tmux", "-V"], capture_output=True, text=True).stdout.strip())
        tmux_quickstart(examples)
        tmux_gallery(examples)
        tmux_image_fallback(examples)
        tmux_system_monitor(examples)
    else:
        assert shutil.which("screen"), "GNU Screen is not installed"
        screen_checks(examples)


if __name__ == "__main__":
    main()
