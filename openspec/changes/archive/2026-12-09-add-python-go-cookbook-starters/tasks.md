## 1. Python starters

- [x] 1.1 Add the log viewer: `FileSource` (partial lines, truncation), a demo source, a filter `Input`, a level `Select`, F2 pause and F3 clear on a session-clock timer, with a README and `run_test` tests. [App](../../../../cookbook/python/log_viewer/log_viewer.py) · [Test](../../../../cookbook/python/log_viewer/test_log_viewer.py)
- [x] 1.2 Add the form wizard: three steps hidden with `display`, validation that focuses the field to fix, an integer seats field, Ctrl+N and Ctrl+B, the answers returned by `exit()` and printed as JSON, with a README and tests. [App](../../../../cookbook/python/form_wizard/form_wizard.py) · [Test](../../../../cookbook/python/form_wizard/test_form_wizard.py)
- [x] 1.3 Add the monitoring dashboard: a `Metrics` protocol with a seeded `DemoMetrics`, gauges, sparklines, a keyed `DataTable`, a notification once per error-rate crossing and P to pause, with a README and tests. [App](../../../../cookbook/python/dashboard/dashboard.py) · [Test](../../../../cookbook/python/dashboard/test_dashboard.py)
- [x] 1.4 Give each file PEP 723 metadata (`requires-python = ">=3.9"`, `dependencies = ["termite-tui>=0.5"]`) and add the starters and tests to `bindings/python/mypy.ini`. [mypy.ini](../../../../bindings/python/mypy.ini)

## 2. Go starters

- [x] 2.1 Add the log viewer module with the same behaviour, a `Source` interface and `tuitest.RunTest` tests. [App](../../../../cookbook/go/log_viewer/main.go) · [Test](../../../../cookbook/go/log_viewer/main_test.go)
- [x] 2.2 Add the form wizard module; `ui.Run` returns the `Answers`, which `main` prints as JSON. [App](../../../../cookbook/go/form_wizard/main.go) · [Test](../../../../cookbook/go/form_wizard/main_test.go)
- [x] 2.3 Add the monitoring dashboard module with a `Metrics` interface and `Alerts`. [App](../../../../cookbook/go/dashboard/main.go) · [Test](../../../../cookbook/go/dashboard/main_test.go)
- [x] 2.4 Give each module a `go.mod` that requires the bindings module and replaces it with the checkout, and a README with the `go mod edit -dropreplace`, installer and `go get` steps for a copy.

## 3. Verification and CI

- [x] 3.1 Add `tests/verify_cookbook_bindings.py` (layout, PEP 723 metadata, `go.mod`, Python tests with the local library, `go vet` and `go test`) and `just cookbook-bindings`. [Verifier](../../../../tests/verify_cookbook_bindings.py)
- [x] 3.2 Run it in the Linux and macOS matrix with `--race` and in the Windows job with Python 3.9 and 3.13 and MinGW-w64 cgo. [Workflow](../../../../.github/workflows/foundation.yml)
- [x] 3.3 Vet the Go starters for Windows and Linux in `just preflight go-vet`. [Preflight](../../../../tests/preflight.sh)
- [x] 3.4 Run the verifier, `mypy --strict` and the Go tests with the race detector locally on macOS arm64.

## 4. Documentation

- [x] 4.1 Add `docs/cookbook.md` with the Python and Go section, the `cookbook/python` and `cookbook/go` indexes, and the site guide entry. [Guide](../../../../docs/cookbook.md)
- [x] 4.2 Link the cookbook from the README, and record it in the CHANGELOG and the roadmap's Milestone 11 section.
