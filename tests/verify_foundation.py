"""Verify a staged foundation build without importing source-tree bindings."""

import ctypes as ct
import errno
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import subprocess
import sys
import termios
import threading
import time


def expected_frame(width, count, increment_focused):
    cells = [(b" ", 0, False)] * (width * 3)
    for offset, text, focused in (
        (0, f"Count: {count}", False),
        (width, "[-]", not increment_focused),
        (width + width // 2, "[+]", increment_focused),
    ):
        for index, letter in enumerate(text):
            cells[offset + index] = (letter.encode(), 2 if focused else 1, focused)
    raw = bytearray(struct.pack("<HH", width, 3))
    for symbol, foreground, bold in cells:
        raw.extend(struct.pack("<HIIBI", 1, foreground, 0, bold, len(symbol)))
        raw.extend(symbol)
    return raw.hex()


def verify_headless(commands, directory):
    expected = [expected_frame(16, 0, False)]
    for kind, action, width, count, focused in (
        (1, 0, 16, 0, True),
        (3, 2, 16, 1, True),
        (2, 0, 12, 1, True),
        (1, 0, 12, 1, False),
        (3, 1, 12, 0, False),
        (1, 0, 12, 0, True),
    ):
        expected.extend((f"event {kind} {action}", expected_frame(width, count, focused)))
    expected.append("event 4 0")
    for name, command in commands.items():
        result = subprocess.run([*command, "--headless"], check=True, cwd=directory,
                                capture_output=True, text=True, timeout=15)
        actual = result.stdout.splitlines()
        assert len(actual) == len(expected), (name, len(actual), len(expected))
        for line, (observed, wanted) in enumerate(zip(actual, expected), 1):
            assert observed == wanted, (name, line)
        print(f"{name}: events and styled frames match")


def wait_for(fd, transcript, marker, deadline):
    while marker not in re.sub(rb"\x1b(?:\[[0-9;]*m|\(B)", b"", transcript):
        wait = deadline - time.monotonic()
        if wait <= 0 or not select.select([fd], [], [], wait)[0]:
            raise AssertionError(f"missing terminal output {marker!r}: {transcript[-300:]!r}")
        try:
            chunk = os.read(fd, 65536)
        except OSError as error:
            if error.errno != errno.EIO:
                raise
            chunk = b""
        if not chunk:
            raise AssertionError(f"terminal closed before {marker!r}")
        transcript.extend(chunk)


def verify_live(command, directory, quit_key):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 20, 0, 0))
        process = subprocess.Popen(command, cwd=directory, stdin=slave,
                                   stdout=slave, stderr=slave)
        transcript = bytearray()
        deadline = time.monotonic() + 10
        wait_for(master, transcript, b"Count: 0", deadline)
        assert b"\x1b[?1049h" in transcript
        during = termios.tcgetattr(slave)
        assert not during[3] & (termios.ICANON | termios.ECHO)
        input_started = time.monotonic()
        os.write(master, b"\t\r")
        wait_for(master, transcript, b"\x1b[1;8H1", deadline)
        latency_ms = (time.monotonic() - input_started) * 1000
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 6, 16, 0, 0))
        os.kill(process.pid, signal.SIGWINCH)
        wait_for(master, transcript, b"\x1b[2;9H[+]", deadline)
        os.write(master, quit_key)
        wait_for(master, transcript, b"\x1b[?1049l", deadline)
        assert process.wait(timeout=5) == 0
        assert b"\x1b[?25h" in transcript
        assert termios.tcgetattr(slave) == before
        return latency_ms
    finally:
        if process is not None and process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)
        os.close(slave)


def verify_terminal_probe(stage, name, report):
    master, slave = pty.openpty()
    try:
        before = termios.tcgetattr(slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 8, 26, 0, 0))
        subprocess.run([stage / "startup-probe", "--ignored", "--exact",
                        f"terminal::tests::{name}"],
                       cwd=stage, stdin=slave, stdout=slave, stderr=slave,
                       check=True, timeout=10)
        after = termios.tcgetattr(slave)
        # Darwin can set PENDIN while switching back to canonical processing.
        pending = getattr(termios, "PENDIN", 0)
        before[3] &= ~pending
        after[3] &= ~pending
        assert after == before, (before, after)
        transcript = bytearray()
        wait_for(master, transcript, b"1 passed; 0 failed", time.monotonic() + 2)
        print(report)
    finally:
        os.close(master)
        os.close(slave)


def verify_abi(legacy=False):
    from termite_tui import _Event, _Node, _load

    api = _load()
    handle = ct.c_uint64()
    version = api.termite_abi_version()
    assert version >> 16 == 1
    if legacy:
        assert version > 1 << 16, "ABI 1.0 clients must load a newer library"
    assert api.termite_open(1, 16, 3, ct.byref(handle)) == 0
    try:
        valid = (_Node * 1)(_Node(key=1, parent=0xFFFFFFFF, kind=3,
                                  text=b"value", length=5))
        assert api.termite_submit(handle, valid, 1) == 0
        assert api.termite_draw(handle) == 0
        length = ct.c_size_t()
        assert api.termite_snapshot(handle, None, 0, ct.byref(length)) == 0
        untouched = (ct.c_uint8 * 1)(0xFF)
        assert api.termite_snapshot(handle, untouched, 1, ct.byref(length)) == 4
        assert bytes(untouched) == b"\xff" and length.value > 1
        invalid = (_Node * 1)(_Node(key=1, parent=0xFFFFFFFF, kind=3,
                                    text=b"\xff", length=1))
        assert api.termite_submit(handle, invalid, 1) == 9
        assert api.termite_poll(handle, 0, None) == 1
        assert api.termite_poll(handle, 0, ct.byref(_Event())) == 0

        result = []
        thread = threading.Thread(target=lambda: result.append(api.termite_draw(handle)))
        thread.start()
        thread.join()
        assert result == [3]
        assert api.termite_draw(handle) == 0
    finally:
        assert api.termite_close(handle) == 0
    assert api.termite_close(handle) == 2
    assert api.termite_draw(handle) == 2
    print("C ABI: lengths, ownership, UTF-8, and released handles verified")


def main():
    stage = Path(sys.argv[1]).resolve()
    lua = sys.argv[2]
    legacy = sys.argv[3:] == ["--legacy"]
    commands = {
        "C": [stage / "c-counter"],
        "C++": [stage / "cpp-counter"],
        "Python": [sys.executable, stage / "counter.py"],
        "Go": [stage / "go-counter"],
        "Lua": [lua, stage / "counter.lua"],
    }
    if not legacy:
        commands = {"Rust": [stage / "rust-counter"], **commands}
    verify_headless(commands, stage)
    verify_abi(legacy)
    if not legacy:
        verify_terminal_probe(stage, "startup_rollback_pty",
                              "Rust: injected startup failure restored terminal modes")
        verify_terminal_probe(stage, "scoped_suspension_pty",
                              "Rust: scoped suspension restored modes after a panic and retained terminal ownership")
        verify_terminal_probe(stage, "wakeable_live_poll_pty",
                              "Rust: wakes, posts and resizes ended blocking live polls; the wait handle followed posts and timers")
    for name, command in commands.items():
        samples = [verify_live(command, stage, key) for key in (b"\x1b", b"\x03")]
        print(f"{name}: live terminal modes restored after Escape and Ctrl+C"
              f" (input-to-frame smoke samples {samples[0]:.2f} ms, {samples[1]:.2f} ms)")
    if not legacy:
        # The live-only README quick starts draw the same counter.
        quickstarts = {
            "Rust": [stage / "rust-quickstart"],
            "C": [stage / "c-quickstart"],
            "C++": [stage / "cpp-quickstart"],
            "Python": [sys.executable, stage / "quickstart.py"],
            "Go": [stage / "go-quickstart"],
            "Lua": [lua, stage / "quickstart.lua"],
        }
        for name, command in quickstarts.items():
            for key in (b"\x1b", b"\x03"):
                verify_live(command, stage, key)
            print(f"{name} quick start: counted, redrew on resize, and restored the terminal")


if __name__ == "__main__":
    main()
