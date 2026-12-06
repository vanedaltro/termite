"""Drive the live terminal on Windows through a pseudoconsole (ConPTY).

Usage: python tests/verify_windows_console.py TARGET_DIR [LIB_TESTS]

TARGET_DIR is the Cargo profile directory (for example target/debug) holding
the `transport` example and the C and C++ counters built against
termite_ffi.dll as `c-counter.exe` and `cpp-counter.exe` (and `go-counter.exe`
when present). LIB_TESTS is the
termite-tui library test binary; when given, its ignored terminal probes run
in a pseudoconsole too.

This is the Windows counterpart of the PTY checks in verify_transport.py and
verify_foundation.py, which need POSIX terminals. It needs pywinpty and
pyte. The pseudoconsole re-renders the application's output and repaints only
what changed, so the checks read the screen through a terminal emulator
(pyte) and the events the example reports on stderr rather than exact escape
sequences.
"""

import os
from pathlib import Path
import re
import sys
import tempfile
import threading
import time

import pyte
from winpty import PtyProcess

ROOT = Path(__file__).resolve().parent.parent
CONTROL = re.compile(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\-_])")


class Console:
    """A process in a pseudoconsole with a transcript of what it shows."""

    def __init__(self, command, columns, rows, env=None):
        self.process = PtyProcess.spawn(command, cwd=str(ROOT), dimensions=(rows, columns), env=env)
        self.raw = []
        self.screen = pyte.Screen(columns, rows)
        self.stream = pyte.Stream(self.screen)
        self.lock = threading.Lock()
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _read(self):
        while True:
            try:
                chunk = self.process.read(65536)
            except (EOFError, OSError):
                return
            if chunk:
                with self.lock:
                    self.raw.append(chunk)
                    self.stream.feed(chunk)

    def output(self):
        with self.lock:
            return "".join(self.raw)

    def display(self):
        with self.lock:
            return "\n".join(line.rstrip() for line in self.screen.display)

    def text(self):
        """Everything shown so far, including text since scrolled away."""
        return CONTROL.sub("", self.output())

    def wait_text(self, *markers, timeout=15):
        """Wait until the screen shows any of `markers`, or one was printed."""
        deadline = time.monotonic() + timeout
        while not any(marker in self.display() or marker in self.text() for marker in markers):
            if time.monotonic() > deadline:
                raise AssertionError(f"missing console text {markers!r}:\n{self.display()}\n"
                                     f"{self.output()[-600:]!r}")
            time.sleep(0.05)

    def wait_screen(self, *markers, timeout=15):
        """Wait until the current screen shows any of `markers`."""
        deadline = time.monotonic() + timeout
        while not any(marker in self.display() for marker in markers):
            if time.monotonic() > deadline:
                raise AssertionError(f"screen does not show {markers!r}:\n{self.display()}")
            time.sleep(0.05)

    def send(self, text):
        self.process.write(text)

    def resize(self, columns, rows):
        with self.lock:
            self.screen.resize(rows, columns)
        self.process.setwinsize(rows, columns)

    def wait_exit(self, timeout=15):
        deadline = time.monotonic() + timeout
        while self.process.isalive():
            if time.monotonic() > deadline:
                self.process.terminate(force=True)
                raise AssertionError(f"process did not exit: {self.output()[-600:]!r}")
            time.sleep(0.05)
        return self.process.exitstatus

    def close(self):
        if self.process.isalive():
            self.process.terminate(force=True)


def wait_file(path, marker, timeout=15):
    deadline = time.monotonic() + timeout
    while True:
        text = path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""
        if marker in text:
            return text
        if time.monotonic() > deadline:
            raise AssertionError(f"missing report {marker!r} in {path.name}: {text[-600:]!r}")
        time.sleep(0.05)


def reported(command, log):
    """Run `command` under cmd.exe with stderr redirected to `log`.

    The command line goes into a batch file, because the pseudoconsole spawn
    quotes its arguments again and cmd.exe would misread nested quotes.
    """
    script = log.with_suffix(".cmd")
    quoted = " ".join(f'"{part}"' for part in command)
    script.write_text(f'@{quoted} 2>"{log}"\r\nexit /b %ERRORLEVEL%\r\n', encoding="utf-8")
    return ["cmd.exe", "/d", "/c", str(script)]


def verify_transport(binary, viewport, work):
    log = work / f"transport-{viewport}.log"
    console = Console(reported([binary, viewport], log), 40, 12)
    try:
        console.wait_text("Termite view")
        if viewport == "fullscreen":
            wait_file(log, '"area":{"x":0,"y":0,"width":40,"height":12}')
        elif viewport == "fixed":
            wait_file(log, '"area":{"x":4,"y":2,"width":12,"height":3}')
        else:
            wait_file(log, '"width":40,"height":3}')
        # Keys arrive through the console input buffer.
        console.send("w")
        wait_file(log, "Character('w')")
        if viewport == "inline":
            console.send("l")
            console.wait_text("inserted")
        else:
            console.wait_screen("界X")
        # A pseudoconsole resize is a console buffer event, not SIGWINCH.
        console.resize(30, 10)
        expected = {
            "fullscreen": "Resized(Size { columns: 30, rows: 10 })",
            # The fixed area still fits, so only the event itself is certain.
            "fixed": "Resized(",
            "inline": "Resized(Size { columns: 30, rows: 3 })",
        }[viewport]
        wait_file(log, expected)
        console.send("\x1b")
        status = console.wait_exit()
        trace = log.read_text(encoding="utf-8", errors="replace")
        assert status == 0, (viewport, status, trace[-600:])
        assert "outcome: Quit" in trace, trace[-600:]
        print(f"transport {viewport}: drew, read keys, resized to 30x10 and quit")
    finally:
        console.close()


def verify_mouse(binary, work):
    """Click the button through the pseudoconsole.

    Mouse capture uses the console's mouse input mode on Windows; the
    pseudoconsole turns the host's SGR mouse reports into console input.
    """
    log = work / "transport-mouse.log"
    console = Console(reported([binary, "fullscreen"], log), 40, 12)
    try:
        console.wait_text("Termite view")
        wait_file(log, '"area"')
        console.send("\x1b[<0;2;1M\x1b[<0;2;1m")
        trace = wait_file(log, "outcome: Action(1)")
        assert trace.count("outcome: Action(1)") == 1, trace[-600:]
        print("transport mouse: a click on the button reported Action(1) once")
        console.send("\x1b")
        assert console.wait_exit() == 0
    finally:
        console.close()


def verify_counter(name, command, env=None):
    console = Console(command, 30, 8, env=env)
    try:
        console.wait_screen("Count: 0")
        # Tab focuses a button and Enter presses it.
        console.send("\t\r")
        console.wait_screen("Count: 1", "Count: -1")
        console.send("\x1b")
        status = console.wait_exit()
        assert status == 0, (name, status, console.output()[-600:])
        print(f"{name} counter: live terminal drew, pressed a button and quit")
    finally:
        console.close()


def verify_probe(binary, name):
    console = Console([str(binary), "--ignored", "--exact", f"terminal::tests::{name}",
                       "--test-threads=1"], 40, 12)
    try:
        status = console.wait_exit(timeout=30)
        if status != 0:
            # The pseudoconsole can deliver the panic report after the exit.
            try:
                console.wait_text("test result", timeout=5)
            except AssertionError:
                pass
            raise AssertionError((name, status, console.text()[-1500:]))
        console.wait_text("1 passed; 0 failed", timeout=5)
        print(f"terminal probe {name}: passed in a pseudoconsole")
    finally:
        console.close()


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__.strip())
    target = Path(sys.argv[1]).resolve()
    transport = str(target / "examples" / "transport.exe")
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as directory:
        work = Path(directory)
        for viewport in ("fullscreen", "fixed", "inline"):
            verify_transport(transport, viewport, work)
        verify_mouse(transport, work)
    verify_counter("C", [str(target / "c-counter.exe")])
    verify_counter("C++", [str(target / "cpp-counter.exe")])
    if (target / "go-counter.exe").is_file():
        verify_counter("Go", [str(target / "go-counter.exe")])
    env = dict(os.environ, TERMITE_LIBRARY=str(target / "termite_ffi.dll"),
               PYTHONPATH=str(ROOT / "bindings" / "python"))
    verify_counter("Python", [sys.executable, str(ROOT / "examples" / "python" / "counter.py")], env=env)
    if len(sys.argv) == 3:
        for name in ("startup_rollback_pty", "scoped_suspension_pty", "wakeable_live_poll_pty"):
            verify_probe(Path(sys.argv[2]).resolve(), name)


if __name__ == "__main__":
    main()
