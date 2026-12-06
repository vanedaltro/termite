# Add an idiomatic Go application layer

## Why

The Go binding exposes the C ABI almost one to one. A Go program builds
scene JSON with integer keys, polls `poll_interaction` and `poll_widget`
in its own loop, maps action numbers back to meaning and keeps every
session call on the goroutine that owns the loop
(`bindings/go/examples/counter`). Milestone 8 of the roadmap asks for "a
lighter idiomatic layer with functional options, `context.Context`
cancellation, channels for events and goroutine-safe message posting".
The wakeable event loop (ABI 1.136, already merged) supplies the missing
primitive: other goroutines can wake a blocking poll and post messages
to it.

## What Changes

- Add the package `github.com/vanedaltro/termite/bindings/go/tui`:
  - `Open(options ...Option)` with functional options: `WithHeadless`,
    `WithSize`, `WithTransportOptions`, `WithStylesheet`,
    `WithStylesheetFile`, `WithTitle`, `WithTheme`, `WithToken`,
    `WithBinding`, `WithEventBuffer` and `WithManualClock`. Without a
    theme it registers the same default color tokens as the Python layer,
    so `$accent` works, and a base stylesheet docks headers and footers.
  - A declarative node builder with string ids and classes: `Label`,
    `Static`, `Button`, `Row`, `Column`, `Input`, `TextArea`, `Checkbox`,
    `Header`, `Footer`, `Rule`, `BigText`, `ProgressBar`, `Sparkline`,
    `Table`, `Chart` and `Custom`, refined with chainable copy-returning
    methods. Integer keys are allocated internally and stay stable across
    mounts: by id, or by tree position for nodes without one.
  - `App.Run(ctx)` owns the event loop until the context is cancelled,
    the app quits or a call fails, and delivers typed events on
    `App.Events()`: `ButtonPressed`, `InputChanged`, `InputSubmitted`,
    `Toggled`, `TableRowSelected`, `ChartCursorMoved`, `WidgetEvent`,
    `KeyPressed`, `Action`, `Resize`, `Posted`, `RuntimeEvent` and `Quit`.
  - Goroutine safety: `Post(msg)` delivers any Go value as `Posted`
    through `termite_post`, `Wake()` and `Quit()` use `termite_wake`, and
    every other method called while `Run` is active is handed to the loop
    goroutine, which the call wakes.
  - Keyed update helpers (`Update`, `SetText`, `SetTooltip`,
    `SetBorderTitle`, `AppendPoints`, `SetBigText`, `Focus`, `Value`) and
    `Call` for any other protocol operation.
  - `Step(timeout)` drives an app without `Run`.
- Add `bindings/go/tui/tuitest`: a `Pilot` (`Press`, `Type`, `Click`,
  `Resize`, `Advance`, `ScreenText`) and `AssertSnapshot`, built on the
  existing `termitetest` package.
- Add the examples `bindings/go/examples/app_counter`, which draws the
  Python `app_counter.py` frames byte for byte, and
  `bindings/go/examples/live_chart`, fed by a producer goroutine.
- Run `go vet ./...` and `go test -race ./...` in
  `tests/verify-snapshot-bindings.sh`, drive the Go counter in a PTY on
  Linux and macOS (`tests/verify_transport.py --go-app`), and build, test
  and run the new examples on Windows.

No runtime, protocol, C ABI, reply, fixture or existing frame changes. The
low-level `termite` and `termitetest` packages keep their API.

## Capabilities

### New Capabilities

- **go-app-layer** The idiomatic Go application layer.

## Impact

- New: `bindings/go/tui/`, `bindings/go/tui/tuitest/`,
  `bindings/go/examples/app_counter/`, `bindings/go/examples/live_chart/`,
  `docs/go.md`.
- Changed: `tests/verify-snapshot-bindings.sh`, `tests/verify_transport.py`
  (`--go-app`), `.github/workflows/foundation.yml`, `README.md`,
  `CHANGELOG.md`, `docs/support-matrix.md`, `docs/async.md`.
