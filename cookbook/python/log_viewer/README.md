# Log viewer (Python)

Follows a log file like `tail -f`, with a filter box and a minimum-level
drop-down. Without a file it shows a built-in demo stream.

```sh
pipx run log_viewer.py /var/log/system.log
pipx run log_viewer.py            # the demo stream
```

`log_viewer.py` is a single file with [PEP 723](https://peps.python.org/pep-0723/)
inline metadata (`dependencies = ["termite-tui>=0.6"]`), so `pipx run`
(pipx 1.4 or later) installs [`termite-tui`](../../../docs/install.md#from-pypi)
into a cached environment and runs it. The wheel bundles the native library.
With `termite-tui` already installed, `python3 log_viewer.py` works too.

| Key | Action |
| --- | --- |
| typing | filters lines (substring, case-insensitive) |
| Tab, then Enter and arrows | picks the minimum level in the drop-down |
| F2 | pauses or resumes following |
| F3 | clears the view |
| Ctrl+Q, Escape | quits |

## How it works

- `FileSource.read()` returns the complete lines appended since the last
  read. It keeps an unfinished last line until its newline arrives and
  starts over when the file shrinks (truncation or rotation).
- `set_interval(POLL_SECONDS, self.poll)` reads the source on the session
  clock, so the loop never blocks and tests control time.
- New matching lines go to the `Log` widget with `write_lines`, which appends
  without resubmitting the screen. A filter change clears the `Log` and
  writes the matching history again.
- F2 pauses the timer. `resume()` continues the period it had left (the
  time spent paused does not count), and the viewer reads the file at once
  to catch up.

To read something other than a file (a socket, `journalctl -f`, a cloud
API), write a class with `name` and `read()` and pass it as the source. If
`read()` can block, start it in a `@work(thread=True)` worker and hand lines
back with `call_from_thread`; see the
[Python application guide](../../../docs/python-apps.md#async-handlers-and-workers).

## Test

`test_log_viewer.py` drives the app headless with
[`run_test`](../../../docs/python-apps.md#test-apps-with-run_test): it appends
to a temporary file, advances the session clock, types a filter, picks a
level with the keyboard and checks the screen. Run it from this directory
with `termite-tui` installed (`python3 -m pip install termite-tui pytest`):

```sh
python3 test_log_viewer.py      # or: pytest
```

In a Termite checkout, CI runs it against the library built from source
(see [the cookbook guide](../../../docs/cookbook.md#python-and-go-starters)):

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py --python-only
```
