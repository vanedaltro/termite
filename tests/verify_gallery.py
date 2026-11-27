"""Check content replay parity and navigate the live gallery in a PTY."""

import fcntl
import os
from pathlib import Path
import pty
import struct
import subprocess
import sys
import termios
import time

from verify_foundation import wait_for
from verify_workspace import verify_replay


def verify_capability():
    from termite_tui import CAP_CONTENT_DOCUMENT, Session, _load

    api = _load()
    assert api.termite_abi_version() >> 16 == 1
    assert api.termite_abi_version() & 0xFFFF >= 3
    with Session(headless=True, columns=18, rows=6) as session:
        assert session.capabilities & CAP_CONTENT_DOCUMENT
        assert session.capabilities & 0b11 == 0b11


def verify_live(stage):
    master, slave = pty.openpty()
    before = termios.tcgetattr(slave)
    process = None
    try:
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 16, 60, 0, 0))
        process = subprocess.Popen(
            [stage / "rust-gallery", "--hyperlinks"], cwd=stage, stdin=slave, stdout=slave,
            stderr=subprocess.PIPE, start_new_session=True,
        )
        terminal = bytearray()
        deadline = time.monotonic() + 12

        def rendered(text):
            wait_for(master, terminal, text, deadline)

        rendered(b"Termite Gallery")
        rendered(b"\x1b]8;;https://github.com/vanedaltro/termite\x1b\\")
        for mode in (1000, 1004, 1006, 2004):
            assert f"\x1b[?{mode}h".encode() in terminal

        os.write(master, b"\x1b[C")
        rendered(b"Editable field")
        os.write(master, b"\t\x1b[200~GALLERY_PASTE\x1b[201~")
        rendered(b"GALLERY_PASTE")
        os.write(master, b"\r")
        rendered(b"Submitted GALLERY_PASTE")

        os.write(master, b"\x1bOS")
        rendered(b"February 2024")
        rendered(b"Series and samples")
        os.write(master, b"\x1b")
        rendered(b"\x1b[?1049l")
        assert process.wait(timeout=5) == 0
        for mode in (1000, 1004, 1006, 2004):
            assert f"\x1b[?{mode}l".encode() in terminal
        assert termios.tcgetattr(slave) == before
    finally:
        if process is not None:
            if process.poll() is None:
                process.kill()
                process.wait()
            process.stderr.close()
        os.close(master)
        os.close(slave)


if __name__ == "__main__":
    staged = Path(sys.argv[1]).resolve()
    verify_replay(staged, sys.argv[2], "gallery-content")
    verify_capability()
    verify_live(staged)
    print("Live gallery: field paste and submission, visualization navigation, and terminal restoration verified")
