# termite-tui

Python binding for [Termite](https://github.com/vanedaltro/termite), a terminal
UI runtime written in Rust. Build interactive dashboards, forms, editors and
data browsers from Python; layout, styling, input and rendering run in the
native runtime.

```sh
pip install termite-tui
```

Wheels bundle the native library and are published for Linux x86_64
(manylinux) and macOS arm64. The package needs Python 3.9 or later and has no
Python dependencies.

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

## The native library

`termite_tui` loads `libtermite_ffi` from its own package directory. Set
`TERMITE_LIBRARY` to the path of another build to use that one instead, for
example a debug build from a source checkout. A session's `abi_version`
property reports the packed C ABI version of the loaded library (major in
the high 16 bits, minor in the low 16 bits).

A session must be used from the OS thread that opened it.

## Links

- [Examples](https://github.com/vanedaltro/termite/tree/main/examples/python)
- [Installation guide](https://github.com/vanedaltro/termite/blob/main/docs/install.md#python)
- [Changelog](https://github.com/vanedaltro/termite/blob/main/CHANGELOG.md)

Termite is licensed under either the MIT license or the Apache License 2.0, at
your option.
