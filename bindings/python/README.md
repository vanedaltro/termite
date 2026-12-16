# termite-tui

Python binding for [Termite](https://github.com/vanedaltro/termite), a terminal
UI runtime written in Rust. Build interactive dashboards, forms, editors and
data browsers from Python; layout, styling, input and rendering run in the
native runtime.

```sh
pip install termite-tui
```

Wheels bundle the native library and are published for Linux x86_64 and
arm64 (manylinux_2_28 and musllinux_1_2), macOS 11 or later on Apple silicon
and Intel (universal2), and Windows x86_64 and arm64. The package needs
Python 3.11 or later and has no Python dependencies.

## Quick start

```python
from termite_tui import EventKind, Kind, Node, Session


def view(count):
    return [
        Node(1, Kind.COLUMN), Node(2, Kind.LABEL, 0, f"Count: {count}"),
        Node(3, Kind.ROW, 0), Node(4, Kind.BUTTON, 2, "[-]", 1),
        Node(5, Kind.BUTTON, 2, "[+]", 2),
    ]


with Session() as session:
    count = 0
    session.submit(view(count))
    while True:
        session.draw()
        event = session.poll(250)
        if event.kind == EventKind.QUIT:
            break
        if event.kind == EventKind.ACTION:
            count += {1: -1, 2: 1}.get(event.action, 0)
            session.submit(view(count))
```

Tab moves focus, Enter presses a button, and Escape exits.

`session.call("query", selector=".error")` sends any operation of the
[scene protocol](https://github.com/vanedaltro/termite/blob/main/docs/dashboard-protocol.md)
and returns the decoded reply. A failed call raises `TermiteError` with the
C ABI `status` (a `Status` value) and, from `call`, the `op` it ran. From
ABI 1.150 the library explains the failure: `message` says why, and
`details` holds its `status`, stable `kind`, `op` and `message`. A
missing feature raises `UnsupportedError`, which is a `TermiteError`. The
public names of each module are listed in its `__all__`; the others are
private.

## Testing your app

`termite_tui.testing` drives a headless session and compares its frames with
stored snapshot files, under pytest or in a plain script:

```python
from termite_tui.testing import SessionPilot, assert_snapshot

def test_greeting():
    with SessionPilot(columns=20, rows=3) as pilot:
        pilot.call("submit", root={"kind": "label", "key": 1, "text": "Hello"})
        pilot.press("tab")
        assert_snapshot(pilot, "greeting")
```

The first run records `snapshots/greeting.snap` next to the test file. A
changed frame fails with a cell diff and writes a side-by-side HTML report;
set `TERMITE_UPDATE_SNAPSHOTS=1` to accept it. See the
[testing guide](https://github.com/vanedaltro/termite/blob/main/docs/testing.md).

## The native library

`termite_tui` loads the bundled library from its own package directory:
`libtermite_ffi.so` on Linux, `libtermite_ffi.dylib` on macOS and
`termite_ffi.dll` on Windows. Set
`TERMITE_LIBRARY` to the path of another build to use that one instead, for
example a debug build from a source checkout. `termite_tui.abi_version()`
reports the packed C ABI version of the loaded library (major in the high 16
bits, minor in the low 16 bits) and `termite_tui.capabilities()` its `CAP_*`
bits, before any session is open; a session has the same two properties.

A session must be used from the OS thread that opened it.

## Links

- [Examples](https://github.com/vanedaltro/termite/tree/main/examples/python)
- [Installation guide](https://github.com/vanedaltro/termite/blob/main/docs/install.md#python)
- [Testing guide](https://github.com/vanedaltro/termite/blob/main/docs/testing.md)
- [Changelog](https://github.com/vanedaltro/termite/blob/main/CHANGELOG.md)

Termite is licensed under either the MIT license or the Apache License 2.0, at
your option.
