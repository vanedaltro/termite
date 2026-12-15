# python-go-cookbook-starters Specification

## Purpose
Give Python and Go developers runnable starter apps (`pipx run` files and `go run` modules) for common terminal programs, each tested headlessly in CI against the library built from the checkout.

## Requirements

### Requirement: Python cookbook starters run with pipx
The repository SHALL provide Python cookbook starters for a log viewer, a form wizard and a monitoring dashboard, each a single file built on `termite_tui.app` whose PEP 723 inline script metadata declares `requires-python = ">=3.11"` and a dependency on `termite-tui>=0.7`, so that `pipx run <file>.py` installs and runs it. Each starter SHALL have a README that explains how to run it, its keys and how it works.

#### Scenario: The metadata lets pipx install the starter
- GIVEN any Python cookbook starter file
- WHEN its `# /// script` block is parsed as TOML
- THEN it SHALL require Python 3.9 or later and depend on `termite-tui` version 0.6 or later

#### Scenario: Every starter ships a README and a test
- GIVEN a directory under `cookbook/python/`
- WHEN the cookbook verifier checks it
- THEN the directory SHALL contain `<name>.py`, `test_<name>.py` and `README.md`, or the check SHALL fail

### Requirement: Go cookbook starters run with go run
The repository SHALL provide Go cookbook starters for the same three apps, each its own module with a `main` package built on the `ui` layer, a `main_test.go` and a README. Each `go.mod` SHALL require `github.com/vanedaltro/termite/bindings/go` and replace it with the checkout's `bindings/go`, and each README SHALL show how to drop the replacement and fetch the published module with `go get`.

#### Scenario: A starter builds against the checkout
- GIVEN a Go cookbook module and a C library built from the checkout
- WHEN `go vet ./...` and `go test ./...` run in its directory with cgo pointed at that library
- THEN both SHALL succeed without fetching the bindings module from the network

#### Scenario: The module points at the checkout
- GIVEN a Go cookbook module's `go.mod`
- WHEN the cookbook verifier checks it
- THEN it SHALL find a `require` of the bindings module and a `replace` of it with `../../../bindings/go`, or the check SHALL fail

### Requirement: Headless starter tests
Each starter's test SHALL drive the app headless through the language's pilot (`run_test` in Python, `tuitest.RunTest` in Go) by typing, pressing keys, clicking widgets and advancing the session clock, and SHALL NOT wait with fixed sleeps.

#### Scenario: The log viewer follows, filters and pauses a file
- GIVEN the log viewer started on a temporary file with three lines
- WHEN the test appends lines (one of them unfinished), advances the clock by one poll period, types a filter, chooses the ERROR level with the keyboard, presses F2, appends a line, advances the clock, presses F2 again and truncates the file
- THEN the screen SHALL show the complete new lines but not the unfinished one, only matching lines while filtered, no new line while paused, the waiting line after resuming, and the new contents after truncation

#### Scenario: The form wizard validates each step and returns the answers
- GIVEN the form wizard on its first step
- WHEN the test presses Next with empty fields, fills an invalid and then a valid email address, enters five seats on the Free plan, switches to the Team plan, ticks the newsletter box, goes back and forth and submits
- THEN the wizard SHALL stay on a step and focus the first field to fix while it is invalid, keep typed values when going back, show the answers on the review step and exit with them

#### Scenario: The dashboard samples, pauses and alerts once per crossing
- GIVEN the dashboard with a scripted metrics source whose error rates are 1, 7.5, 8, 2 and 6 percent
- WHEN the test advances the clock by one sample period four times
- THEN the dashboard SHALL raise exactly two alerts, for 7.5 and 6 percent, and show the scripted gauges and service status

#### Scenario: Pausing the dashboard stops sampling
- GIVEN a running dashboard after its first sample
- WHEN the test presses P, advances the clock by three periods and presses P again
- THEN no sample SHALL be taken while paused and exactly one SHALL be taken on resuming

### Requirement: Starters are checked in CI against the local library
CI SHALL run every Python and Go starter test against the C library built from the same commit, not a published package, on Linux and macOS (with the Go race detector) and on Windows (Python 3.9 and 3.13, Go with MinGW-w64 cgo). The Python starters and their tests SHALL pass `mypy --strict`.

#### Scenario: A layer change that breaks a starter fails CI
- GIVEN a change to `termite_tui.app` or the Go `ui` layer that breaks a starter
- WHEN the conformance workflow runs the cookbook verifier
- THEN the job SHALL fail on that starter's test

#### Scenario: The Python starters are type-checked
- GIVEN the mypy configuration of the Python binding
- WHEN `mypy --config-file bindings/python/mypy.ini` runs
- THEN it SHALL check the Python starters and their tests in strict mode
