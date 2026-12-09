# Add Python and Go cookbook starters

## Why

Milestone 11's cookbook asks for starter templates people can copy to begin
a real app: `cargo generate`, `pipx run` and `go run` starters for common
programs such as a log viewer, a form wizard and a monitoring dashboard.
Termite's Python and Go examples show single features (a counter, a to-do
list, a stopwatch), and the guides describe the application layers, but
nothing yet shows a complete app with a file source, validation or live
metrics that a newcomer can run with one command and then edit. Starters
that are not tested rot as the layers change, so each must have a test that
CI runs against the library built from the checkout, not against whatever
was last published to PyPI.

## What Changes

- Add three Python starters under `cookbook/python/<name>/`, each a single
  file `<name>.py` on `termite_tui.app` with PEP 723 inline metadata
  (`requires-python = ">=3.9"`, `dependencies = ["termite-tui>=0.5"]`) so
  `pipx run <name>.py` works, plus a README and a `test_<name>.py` that
  drives it headless with `run_test`:
  - `log_viewer`: follows a file (or a demo stream) on a session-clock
    timer, with a filter `Input`, a minimum-level `Select`, pause and clear.
  - `form_wizard`: three steps hidden with `display`, per-step validation
    that focuses the first field to fix, and the answers returned by
    `exit()` and printed as JSON.
  - `dashboard`: progress-bar, digit and sparkline gauges, a keyed service
    `DataTable`, a pluggable metrics source and a notification once per
    error-rate threshold crossing.
- Add the same three apps in Go under `cookbook/go/<name>/`, each its own
  module (`main.go`, `main_test.go` with `tuitest.RunTest`, README) whose
  `go.mod` requires `github.com/vanedaltro/termite/bindings/go` and replaces
  it with `../../../bindings/go`; the READMEs show `go mod edit
  -dropreplace`, the installer and `go get` for a copy outside the
  repository.
- Add `tests/verify_cookbook_bindings.py` and `just cookbook-bindings`: they
  check each starter's layout, metadata and `go.mod`, run the Python tests
  with `TERMITE_LIBRARY` and `PYTHONPATH=bindings/python`, and run `go vet`
  and `go test` (with `-race` on request) with cgo pointed at the built
  library.
- Run it in the Linux and macOS CI matrix (Go under the race detector) and
  in the Windows job (Python 3.9 and 3.13, Go with MinGW-w64 cgo); add the
  Python starters to the `mypy --strict` configuration and the Go modules
  to the preflight's cross-platform `go vet`.
- Add `docs/cookbook.md` with a "Python and Go starters" section, a site
  guide entry, a README link, a CHANGELOG entry and the roadmap's
  Milestone 11 bullet.

No library, ABI, protocol or binding behaviour changes.

## Impact

- New: `cookbook/python/`, `cookbook/go/`, `tests/verify_cookbook_bindings.py`,
  `docs/cookbook.md`.
- Changed: `.github/workflows/foundation.yml`, `justfile`,
  `bindings/python/mypy.ini`, `tests/preflight.sh`, `site/build.py`,
  `README.md`, `CHANGELOG.md`, `openspec/roadmap.md`.
- The Rust (`cargo generate`) starters are a separate change.
