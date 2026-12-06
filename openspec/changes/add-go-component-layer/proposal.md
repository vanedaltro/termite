# Add the Go component layer

## Why

The Go `tui` package (PR #41) is deliberately thinner than the Python
application layer. It has no widget types, reactive state, message
bubbling or screens: a Go program keeps its state in its own types, reacts
to one channel of events and reaches screens, timers, workers and
notifications through `App.Call`. The 0.4.0 release notes list this as a
known limitation. Go programs therefore write the bookkeeping the Python
layer does for them (key maps, keyed updates, screen names, action ids,
timer tickets), and the counter, to-do and stopwatch apps cannot be ported
without it.

## What Changes

- Add the package `github.com/vanedaltro/termite/bindings/go/tui/ui`, the
  Go counterpart of `termite_tui.app` and `termite_tui.widgets`:
  - Widget types with string ids and classes: `Static`, `Label`,
    `Button`, `Input`, `TextArea`, `Checkbox`, `Switch`, `RadioSet`,
    `Select`, `ListView`, `DataTable`, `Tree`, `Markdown`,
    `MarkdownViewer`, `Log`, `ProgressBar`, `Sparkline`, `Chart`,
    `BarChart`, `Histogram`, `Heatmap`, `BigText`, `Digits`, `Rule`,
    `Placeholder`, `LoadingIndicator`, `Header`, `Footer`, `Tabs`,
    `TabbedContent`, `TabPane`, `Split` and the containers `Container`,
    `Vertical`, `Horizontal`, `VerticalScroll`, `ScrollView`,
    `HorizontalScroll`, `Grid`, `Center` and `Middle`. Every node carries
    its widget type names as classes, so stylesheet type selectors such as
    `Stopwatch Button` match, as in Python.
  - Components: `type Component interface { Compose(*Composer) }`, with
    optional `OnMount`, `OnUnmount`, `Handlers`, `Bindings`, `Actions`,
    `CSS` and `DefaultCSS` hooks. Your own widgets embed a built-in widget
    pointer; apps embed `ui.App`.
  - Reactive state: generic `Reactive[T]` with `Get`, `Set`, `Update`,
    watchers, validation, computed values (`NewComputed`), `NewVar`, and
    the `Recompose`, `NoRepaint`, `NoInit` and `AlwaysUpdate` options. A
    change repaints only its owner: a label's new text is one keyed
    `update` operation; recomposition keeps the keys of matching children.
  - Typed messages that bubble from the posting widget through its
    containers to the screen and the app: `ButtonPressed`, `InputChanged`,
    `InputSubmitted`, `RowSelected`, `NodeSelected`, `ChartCursorMoved`,
    `KeyPressed` and one per widget outcome, plus your own types that
    embed `MessageBase`. `On[M]("#save", func(ctx, msg))` registers a
    handler with a selector; `Stop` and `PreventDefault` work as in
    Python.
  - Screens and modals: `PushScreen(screen, callback)`, `PopScreen(result)`,
    `SwitchScreen`, named screens, `Screen.Dismiss`, Escape on a modal, and
    `PushScreenWait(ctx, screen)` for workers.
  - Bindings and action strings with arguments (`"set(3)"`,
    `"app.notify('Saved')"`), the built-in app actions and the Ctrl+P
    command palette; `SetInterval` and `SetTimer` on the session clock;
    `Notify`; workers as goroutines with context cancellation that post
    back through `Worker.Post` and `App.Do`; `Exit(result)`.
  - `Run(ctx, app)` owns the loop on the calling goroutine and waits for
    every worker before it returns.
- Add `tuitest.RunTest(t, app, columns, rows)`: a pilot with `Press`,
  `Type`, `Paste`, `Click(selector)`, `Advance`, `Pause`,
  `WaitForWorkers`, `Snapshot` and `AssertSnapshot`, mirroring Python's
  `run_test`, plus `ScriptFrames` for scripts shared with Python.
- Port the Python counter, to-do and stopwatch apps to
  `bindings/go/examples/ui_counter`, `ui_todo` and `ui_stopwatch`. Shared
  JSON scripts in `tests/parity/` drive both languages, and every frame
  must match `tests/parity/<app>.frames`, which the Python test records.
- CI: `go vet` and `go test -race` already cover the new packages on Linux
  and macOS; Windows builds, vets and tests them; the Go `ui` counter runs
  in a PTY (`verify_transport.py --go-ui-app`) on Linux and macOS.

No runtime, protocol, C ABI, reply, fixture or existing frame changes. The
`tui`, `termite` and `termitetest` packages keep their API.

## Capabilities

### Modified Capabilities

- **go-app-layer** Adds the component layer, its test pilot and the
  Python parity examples.

## Impact

- New: `bindings/go/tui/ui/`, `bindings/go/tui/tuitest/app.go`,
  `bindings/go/tui/tuitest/script.go`, `bindings/go/examples/ui_counter/`,
  `bindings/go/examples/ui_todo/`, `bindings/go/examples/ui_stopwatch/`,
  `tests/parity/`, `tests/python/test_app_parity.py`.
- Changed: `tests/verify_transport.py` (`--go-ui-app`),
  `.github/workflows/foundation.yml`, `docs/go.md`,
  `docs/support-matrix.md`, `README.md`, `CHANGELOG.md`,
  `openspec/roadmap.md`.
