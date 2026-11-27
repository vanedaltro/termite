"""Replay the same dashboard through staged Rust, C, C++, Python, Go and Lua consumers."""

import ctypes as ct
import fcntl
import json
import os
from pathlib import Path
import pty
import signal
import struct
import subprocess
import sys
import termios
import time

from verify_foundation import wait_for


def frame_bytes(columns, rows, spans):
    cells = [(b" ", 0, False)] * (columns * rows)
    for x, y, text, foreground, bold in spans:
        for offset, character in enumerate(text):
            cells[y * columns + x + offset] = (character.encode(), foreground, bold)
    frame = bytearray(struct.pack("<HH", columns, rows))
    for symbol, fg, bold in cells:
        frame.extend(struct.pack("<HIIBI", 1, fg, 0, bold, len(symbol)))
        frame.extend(symbol)
    return frame.hex()


def check_frame(reply, columns, rows, accent, activity, footer_row):
    theme = "Theme" if columns == 18 else "Them"
    theme_text = 1 if columns == 18 else 2
    spans = [
        (0, 0, "Termite", 1, True),
        (columns - len(theme), 0, theme, accent, True),
        (0, footer_row, "ready", theme_text, False),
        (3, 1, "OK", 2, False),
    ]
    for row, label in enumerate(activity, 1):
        spans.insert(0, (0, row, label, theme_text if label == "Gone" else 1, False))
    assert reply["snapshot"] == frame_bytes(columns, rows, spans)
    assert reply["focus"] == 12
    positions = {entry["key"]: entry for entry in reply["geometry"]}
    heading_width = 12 if columns == 18 else 9
    assert positions[2]["bounds"] == [0, footer_row, columns, 1]
    assert positions[5]["bounds"] == [0, 0, heading_width, 1]
    assert positions[6]["clip"] == [3, 1, 2, 1]
    assert reply["geometry"][-1]["key"] == 6
    return positions


def verify_contract(replies):
    def worker(ticket, generation, **outcome):
        return dict(kind="worker", ticket=ticket, owner=7, generation=generation, outcome=outcome)

    assert len(replies) == 39
    mounts = replies[3]["lifecycle"]
    assert [change["component"]["key"] for change in mounts] == [1, 2, 3, 4, 5, 12, 7, 8, 9, 10, 11, 13, 6]
    assert all(change["event"] == "mounted" for change in mounts)
    assert replies[4] == {"keys": [9, 10, 11, 13]}
    check_frame(replies[5], 18, 6, 0x100 | 196, ["seed", "load", "more", "tail"], 5)
    assert replies[6:9] == [{"ticket": 1}, {"ticket": 2}, {"ticket": 3}]
    assert replies[9] == worker(2, 7, kind="cancelled")
    assert replies[10] == {"accepted": False}
    assert replies[12] == dict(kind="timer", ticket=1, owner=7, generation=7, action=42)
    assert replies[13] == {"keys": [9], "invalidation": "paint"}
    assert replies[14] == {"accepted": True}
    assert replies[15] == worker(3, 7, kind="failed", message="test failure")
    assert replies[16:18] == [{"ticket": 4}, {"accepted": True}]
    assert replies[18] == worker(4, 7, kind="completed", value=42)
    assert replies[20] == {"kind": "resized", "columns": 14, "rows": 4}
    assert replies[22] == {"kind": "action", "action": 17}
    assert replies[25] == {"diagnostic": {"offset": 8, "message": "invalid style declaration"}}
    first = check_frame(replies[26], 14, 4, 0x100 | 46, ["tick1", "load"], 3)
    assert first[8]["bounds"] == [0, 1, 12, 7]
    assert first[8]["clip"] == [0, 1, 9, 2]
    assert replies[27] == {"keys": [7], "invalidation": "layout"}
    assert replies[29] == {"kind": "targeted", "key": 6}
    scrolled = check_frame(replies[30], 14, 4, 0x100 | 46, ["load", "more"], 3)
    assert scrolled[8]["bounds"] == [0, 0, 12, 7] and 9 not in scrolled
    assert replies[31] == {"ticket": 5}
    changes = replies[32]["lifecycle"]
    assert [(change["event"], change["component"]["key"]) for change in changes] == [
        ("unmounted", key) for key in [13, 11, 10, 9, 8, 7]
    ] + [("mounted", 7)]
    assert changes[-1]["component"] == {"key": 7, "kind": "label", "generation": 14, "parent": 4}
    assert replies[33] == {"accepted": False}
    assert replies[35] == worker(5, 7, kind="cancelled")
    assert replies[36] is None
    assert replies[37] == {"keys": []}
    check_frame(replies[38], 14, 4, 0x100 | 46, ["Gone"], 3)


def verify_wire_errors():
    from termite_tui import _load

    api = _load()
    version = api.termite_abi_version()
    assert version >> 16 == 1 and version & 0xffff >= 1
    assert api.termite_capabilities() & 1
    handle = ct.c_uint64()
    assert api.termite_open(1, 18, 6, ct.byref(handle)) == 0
    try:
        length = ct.c_size_t()
        assert api.termite_runtime(handle, b"\xff", 1) == 9
        assert api.termite_runtime(handle, b"{", 1) == 1
        command = b'{"op":"query","selector":"*"}'
        assert api.termite_runtime(handle, command, len(command)) == 0
        assert api.termite_runtime_reply(handle, None, 0, ct.byref(length)) == 0
        untouched = (ct.c_uint8 * 1)(0xFF)
        assert api.termite_runtime_reply(handle, untouched, 1, ct.byref(length)) == 4
        assert bytes(untouched) == b"\xff" and length.value > 1
        assert api.termite_runtime(handle, b"{", 1) == 1
        assert api.termite_runtime_reply(handle, None, 0, ct.byref(length)) == 0
        assert length.value == 0
    finally:
        assert api.termite_close(handle) == 0
    assert api.termite_runtime(handle, command, len(command)) == 2


def verify_live_dashboard(stage):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 9, 42, 0, 0))
        process = subprocess.Popen([stage / "rust-live-dashboard"], cwd=stage, stdin=slave,
                                   stdout=slave, stderr=slave)
        transcript = bytearray()
        deadline = time.monotonic() + 10
        wait_for(master, transcript, b"Activity ready", deadline)
        wait_for(master, transcript, b"\x1b[3;9H42", deadline)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 7, 36, 0, 0))
        os.kill(process.pid, signal.SIGWINCH)
        wait_for(master, transcript, b"\x1b[7;1HEsc to close", deadline)
        os.write(master, b"\x1b")
        wait_for(master, transcript, b"\x1b[?1049l", deadline)
        assert process.wait(timeout=5) == 0
        assert termios.tcgetattr(slave) == before
        print("Native dashboard: worker update, resize, and live restoration verified")
    finally:
        if process is not None and process.poll() is None:
            process.kill()
            process.wait()
        os.close(master)
        os.close(slave)


def main():
    stage = Path(sys.argv[1]).resolve()
    lua = sys.argv[2]
    workload = (Path(__file__).parent / "fixtures" / "dashboard.ndjson").read_text()
    commands = {
        "Rust": [stage / "rust-dashboard"],
        "C": [stage / "c-dashboard"],
        "C++": [stage / "cpp-dashboard"],
        "Python": [sys.executable, stage / "dashboard.py"],
        "Go": [stage / "go-dashboard"],
        "Lua": [lua, stage / "dashboard.lua"],
    }
    reference = None
    for name, command in commands.items():
        run = subprocess.run(command, input=workload, cwd=stage, timeout=15,
                             capture_output=True, text=True)
        assert run.returncode == 0, (name, run.stderr)
        replies = [json.loads(line) for line in run.stdout.splitlines()]
        verify_contract(replies)
        if reference is None:
            reference = replies
        else:
            assert replies == reference, (name, "responses differ from native Rust")
        print(f"{name}: dashboard actions, state, geometry and styled cells match")
    verify_wire_errors()
    verify_live_dashboard(stage)
    print("Dashboard ABI: version, capability, lengths, UTF-8 and failed replies verified")


if __name__ == "__main__":
    main()
