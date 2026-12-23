# Cookbook

The cookbook holds starter apps: small, complete programs you copy and make
your own. The Rust starters are
[cargo-generate](https://github.com/cargo-generate/cargo-generate)
templates that become standalone crates depending on `termite-tui` 1.0,
with a README, headless snapshot tests and a CI workflow for Linux, macOS
and Windows. The [Python and Go starters](#python-and-go-starters) are
single files for `pipx run` and small modules for `go run`, each with a
README and a headless test that CI runs against the library built from the
checkout.

- [Start a project](#start-a-project)
- [The starters](#the-starters)
- [How every starter is built](#how-every-starter-is-built)
- [Testing a starter](#testing-a-starter)
- [How the cookbook is checked](#how-the-cookbook-is-checked)
- [Python and Go starters](#python-and-go-starters)

## Start a project

Install cargo-generate once, then name the starter's directory and your
project:

```sh
cargo install cargo-generate
cargo generate --git https://github.com/vanedaltro/termite cookbook/rust/log-viewer --name my-log-viewer
cd my-log-viewer
cargo run -- --demo
cargo test
```

The new crate has the project name you chose for its package and binary.
Its library keeps the starter's name (`log_viewer` here), so the sources
need no template placeholders and read like ordinary Rust.

## The starters

| Starter | Directory | What it shows |
| --- | --- | --- |
| Log viewer | [`cookbook/rust/log-viewer`](../cookbook/rust/log-viewer) | Following a growing file like `tail -f` (truncation and rotation included), a level gutter, a minimum level, a text filter, search with highlighted matches and next/previous jumps, polling on the event loop's timeout |
| Form wizard | [`cookbook/rust/form-wizard`](../cookbook/rust/form-wizard) | A multi-step form with text, choice and check-box fields, a progress line, validation on Next with errors under their fields, rules that depend on other fields, Back that keeps what was typed, a summary, keyboard focus order and clickable buttons |
| File manager | [`cookbook/rust/file-manager`](../cookbook/rust/file-manager) | Two directory panes, a preview of the selection (text, binary or directory), copying between panes, new directories, and a confirmation before anything is replaced or deleted, where only `y` goes ahead |
| Chat client | [`cookbook/rust/chat-client`](../cookbook/rust/chat-client) | Rooms with unread counts, wrapped messages, a composer and slash commands, over a line protocol to an echo server on the loopback interface; network lines reach the UI through the terminal's `Waker` without blocking it |
| Monitoring dashboard | [`cookbook/rust/monitoring-dashboard`](../cookbook/rust/monitoring-dashboard) | `LineGauge`, `Sparkline` and `ChartPresentation` widgets and a sortable health table, fed by a pluggable `Source` (a deterministic simulation by default) and sampled once a second |
| Git client | [`cookbook/rust/git-client`](../cookbook/rust/git-client) | Status, log and colored diffs read through the `git` command line, strictly read-only (`status`, `log`, `diff`, `show` with optional locks off), with parsers kept apart from the process calls |

To start another one, replace `log-viewer` in the command above with its
directory name. The chat client needs no network: its server runs in the
same process on `127.0.0.1`. The git client needs `git` on the `PATH`.

## How every starter is built

The starters use [immediate mode](immediate-mode.md) and share one shape,
so what you learn in one carries over to the others:

- `src/lib.rs` holds the whole application. An `App` struct keeps all
  state; `App::update` applies one `ImmediateEvent` and returns whether to
  continue or quit, and `App::draw` paints the whole screen from the state
  with layouts, Termite's widgets and direct buffer writes. Neither touches
  the terminal.
- `run` in the same file is the event loop: draw, wait for the next event
  with `ImmediateTerminal::poll_event(timeout)`, apply it. A wait that times out is
  passed to `update` as `None`, which is when the log viewer polls its file
  and the dashboard takes a sample.
- `src/main.rs` parses the command line, opens a live terminal, calls
  `run` and closes the terminal before reporting an error.

Work that happens elsewhere, such as the chat client's network reader,
reports back through the terminal's `Waker` (see
[Async and event loops](async.md)), so the loop never blocks on it.

## Testing a starter

`tests/app.rs` in each starter opens a headless terminal, queues scripted
input with `ImmediateTerminal::inject`, runs every queued event through
`App::update` exactly as the event loop does, draws, and compares the frame
with `tests/snapshots` (see [Testing your app](testing.md) for the snapshot
format and update rules):

```sh
cargo test                               # scripted sessions and snapshots
TERMITE_UPDATE_SNAPSHOTS=1 cargo test    # accept changed snapshots
```

The tests never wait a fixed time. The file manager and the git client
build scratch directories and repositories with fixed contents (the git
client also fixes names and dates and ignores your git configuration, so
commit hashes match everywhere); the log viewer appends to its file and
polls explicitly; the chat client posts the server's replies itself and
waits for the real loopback server with a deadline; the dashboard's
simulation depends only on the sample number.

Each starter's `.github/workflows/ci.yml` runs `cargo fmt --check`,
`cargo clippy -D warnings` and `cargo test` on Linux, macOS and Windows.
With `CI` set, a missing or different snapshot fails, so commit the
snapshot files.

## How the cookbook is checked

[`tests/verify_cookbook.py`](../tests/verify_cookbook.py) does in this
repository what `cargo generate` does, without needing cargo-generate: it
copies each starter to a temporary directory outside the repository,
expands the placeholders, points `termite-tui` at this checkout and runs
the format check, Clippy with warnings denied and the tests with `CI` set.
It also checks that every starter has a README, a CI workflow and
snapshots, and that this page lists every starter. Run it with
`just cookbook`; the `cookbook` CI job runs it on every pull request.
`python3 tests/verify_cookbook.py --only chat-client` checks one starter,
and `--record` records changed snapshots back into the starters for review.

## Python and Go starters

The Python starters are single files under
[`cookbook/python`](../cookbook/python/README.md), built on the
[`termite_tui.app` layer](python-apps.md). The Go starters are small modules
under [`cookbook/go`](../cookbook/go/README.md), built on the
[`ui` component layer](go.md). Both languages have the same three apps, with
the same keys and behaviour:

| Starter | Shows | Python | Go |
| --- | --- | --- | --- |
| Log viewer | Following a file on a session-clock timer, `Log` appends, a filter `Input`, a level `Select`, pausing a timer | [`log_viewer.py`](../cookbook/python/log_viewer/README.md) | [`log_viewer`](../cookbook/go/log_viewer/README.md) |
| Form wizard | Steps hidden with `display`, per-step validation that focuses the field to fix, an integer `Input`, `exit(result)` | [`form_wizard.py`](../cookbook/python/form_wizard/README.md) | [`form_wizard`](../cookbook/go/form_wizard/README.md) |
| Monitoring dashboard | `ProgressBar`, `Digits` and `Sparkline` gauges, a keyed `DataTable`, a pluggable metrics source, notifications on threshold crossings | [`dashboard.py`](../cookbook/python/dashboard/README.md) | [`dashboard`](../cookbook/go/dashboard/README.md) |

### Run a Python starter

Each file carries [PEP 723](https://peps.python.org/pep-0723/) inline
metadata that names its requirements:

```python
# /// script
# requires-python = ">=3.11"
# dependencies = ["termite-tui>=1.0"]
# ///
```

so [pipx](https://pipx.pypa.io/) 1.4 or later installs `termite-tui` into a
cached environment and runs the file. The wheel bundles the native library
([install guide](install.md#from-pypi)).

```sh
pipx run log_viewer.py /var/log/system.log
pipx run form_wizard.py
pipx run dashboard.py
```

Copy the file and edit it; the metadata block travels with it. To run the
starter's test, install `termite-tui` (and pytest if you like) and run
`python3 test_<name>.py` or `pytest` next to it.

### Run a Go starter

Each Go starter is its own module. Its `go.mod` requires
`github.com/vanedaltro/termite/bindings/go` and replaces it with the
bindings in this checkout, which is how CI builds it. In a copy of your
own, drop the replacement, install the C library and fetch the module
([install guide](install.md#go-module-and-installer)):

```sh
cp -r cookbook/go/log_viewer my-viewer && cd my-viewer
go mod edit -module example.com/my-viewer \
    -dropreplace github.com/vanedaltro/termite/bindings/go
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@v1.0.0)"
go get github.com/vanedaltro/termite/bindings/go@v1.0.0
go run .
go test ./...
```

Inside a checkout, run one from its directory with the cgo flags of the
[installation guide](install.md#go) pointing at a library built with
`cargo build --locked -p termite-tui-ffi`.

### How the starters are tested

Every starter has a headless test: `test_<name>.py` drives the Python app
through [`run_test`](python-apps.md#test-apps-with-run_test), and
`main_test.go` drives the Go app through
[`tuitest.RunTest`](go.md#testing). They type, press keys, click widgets and
move the session clock with `advance`, so the timers that poll a file or
take a sample run deterministically, without fixed sleeps.

[`tests/verify_cookbook_bindings.py`](../tests/verify_cookbook_bindings.py)
(`just cookbook-bindings`) checks the layout of every starter, that each
Python file's metadata asks for `termite-tui>=1.0` and Python 3.11, and that
each `go.mod` points at the checkout. It then runs every Python test with
`TERMITE_LIBRARY` and `PYTHONPATH=bindings/python`, so it exercises the
library built from source rather than a wheel from PyPI, and runs `go vet`
and `go test` for every Go module. CI runs it on Linux and macOS (Go tests
under the race detector) and on Windows. The Python starters are also part
of the `mypy --strict` check.

```sh
cargo build --locked -p termite-tui-ffi
python3 tests/verify_cookbook_bindings.py           # --python-only, --go-only, --race
```
