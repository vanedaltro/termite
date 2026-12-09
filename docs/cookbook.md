# Cookbook

Starter apps to copy and adapt. Each one is a small, complete program with a
README and a headless test that CI runs against the library built from the
checkout.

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
# requires-python = ">=3.9"
# dependencies = ["termite-tui>=0.5"]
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
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@v0.5.0)"
go get github.com/vanedaltro/termite/bindings/go@v0.5.0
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
Python file's metadata asks for `termite-tui>=0.5` and Python 3.9, and that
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
