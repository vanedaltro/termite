# go-app-layer Specification

## Purpose
Define the idiomatic Go layer, the `tui` package, built in pure Go on the
JSON scene runtime: functional options, a node builder, a context-aware
event loop with typed events, goroutine-safe posting and updates, and a
test pilot.

## Requirements

### Requirement: Functional options for opening apps

The Go module SHALL provide the package `tui` whose `Open(options ...Option)` opens a session configured by functional options (`WithHeadless`, `WithSize`, `WithStylesheet`, `WithBinding`, `WithToken`, `WithTheme` and others). An invalid option or stylesheet SHALL fail `Open` and leave no session open. Without a theme, `Open` SHALL register the Python layer's default color tokens and dock `header` and `footer` nodes. The low-level `termite` and `termitetest` packages SHALL keep their API.

#### Scenario: Configure a session with options

- GIVEN `Open(WithHeadless(), WithSize(12, 3), WithStylesheet("#v { color: $accent; }"), WithToken("accent", 0x123456), WithBinding("x", "explode", "Boom"))`
- WHEN a column with a label `v` and a footer is mounted
- THEN the label's cells use the color `0x123456` and the bottom row shows `x Boom`

#### Scenario: Reject invalid options

- GIVEN a zero size, an unknown key modifier, an empty action, a negative event buffer, an out-of-range token color, a stylesheet with an unknown variable or a missing stylesheet file
- WHEN `Open` runs
- THEN it returns an error naming the problem

### Requirement: Declarative nodes with string ids

The package SHALL provide builders for scene-protocol nodes (such as `Label`, `Button`, `Row`, `Column`, `Input`, `Table`, `Chart` and `Custom`) whose chainable methods (`ID`, `Class`, `Set`, ...) return modified copies. Nodes SHALL be addressed by string ids. The app SHALL allocate integer keys internally, reject duplicate or malformed ids, and keep a node's key across mounts: by id, or by tree position for a node without one.

#### Scenario: Encode a tree

- GIVEN a column with a classed label `value`, a row of buttons `dec` and `inc` (the second disabled), a password input with a placeholder, an empty row and a footer
- WHEN `tui.JSON` encodes it
- THEN the keys are allocated in tree order from 1, each button's `action` equals its key, the input carries `mode: "field"` and its `options`, and the empty row has an empty `children` array

#### Scenario: Keep keys across mounts

- GIVEN a mounted input `field` whose text the user edited
- WHEN a new tree that inserts a label before it is mounted
- THEN `field` keeps its key and the runtime keeps the edited text

### Requirement: Run with context cancellation and an event channel

`App.Run(ctx)` SHALL own the event loop until the context is cancelled (returning `ctx.Err()`), the app quits (returning nil after delivering `Quit`) or a call fails. It SHALL deliver typed events (such as `ButtonPressed`, `InputChanged`, `KeyPressed`, `Action`, `Resize`, `Posted` and `Quit`) carrying their node's string id on `App.Events()`, and close the channel on return. Cancellation SHALL wake the blocking poll, and `Close` SHALL stop a running loop and leave no goroutine behind.

#### Scenario: Deliver typed events

- GIVEN a running app with a button `go`, an input `name`, a checkbox `agree`, a table `rows` and a `+` binding for `increment`
- WHEN Enter, `+`, Tab, `x`, Enter, Tab, Space, Tab, Down, a resize and Escape are injected
- THEN the channel delivers `ButtonPressed{ID: "go"}`, `Action{Name: "increment"}`, `KeyPressed` events with their targets, `InputChanged{Value: "x"}`, `InputSubmitted{Value: "x"}`, a checked `Toggled`, a `TableRowSelected` for row 1, `Resize{20, 5}` and `Quit`
- AND `Run` returns nil and the channel closes

#### Scenario: Cancel without leaking goroutines

- GIVEN an app whose `Run` blocks in a one-second poll
- WHEN its context is cancelled
- THEN `Run` returns `context.Canceled` in well under the poll timeout
- AND after `Close` the number of goroutines returns to its value before `Open`

### Requirement: Goroutine-safe posting and updates

`App.Post(msg)` SHALL be safe from any goroutine and deliver the same Go value as `Posted`, in per-goroutine order, through the native post queue. `Wake` and `Quit` SHALL be safe from any goroutine. While `Run` is active, every other `App` method called from another goroutine SHALL run on the loop goroutine and wake the loop, so it completes without waiting for the poll timeout. Messages posted through the low-level `termite.Waker` SHALL arrive with their tag and payload.

#### Scenario: Post from many goroutines

- GIVEN a running app
- WHEN eight goroutines post 250 values each
- THEN all 2,000 values arrive as `Posted` with each goroutine's values in order

#### Scenario: Update from another goroutine while Run polls

- GIVEN `Run` blocked in a poll of up to one second
- WHEN another goroutine calls `SetText`
- THEN the call returns within half a second and the frame shows the text

### Requirement: Keyed update helpers

The app SHALL change mounted nodes by id without resubmitting the scene: `Update` with `SetText`, `SetTooltip` and `SetBorderTitle` changes as one `update` request, `AppendPoints` through `append_chart_points` with a dataset index or name, `SetBigText` through `set_big_text`, plus `Focus`, `Value` and `Call` for any other operation. An unknown id SHALL return `ErrUnknownID`.

#### Scenario: Stream points into a chart

- GIVEN a live chart `cpu` with a capacity of three points
- WHEN three points and then a fourth are appended
- THEN the frame draws the line through the first three and the chart state reports three retained points

### Requirement: Go test helpers and examples

The `tuitest` package SHALL drive a headless app without `Run` through a `Pilot` (`Press`, `Type`, `Click`, `Resize`, `Advance`, `ScreenText`) that returns the events each input produced, and SHALL compare frames through `termitetest` with `AssertSnapshot`. The `app_counter` example SHALL draw the same frames as the Python `app_counter.py`, and the `live_chart` example SHALL stream samples posted by a producer goroutine into a live chart.

#### Scenario: The Go counter matches the Python counter

- GIVEN the `app_counter` example at 40x6
- WHEN it starts, `+` is pressed twice and `#dec` is clicked
- THEN its frames match `tests/python/snapshots/app_counter_start.snap` and `app_counter_two.snap` byte for byte, the click delivers `ButtonPressed{ID: "dec"}` and `q` delivers `Quit`

#### Scenario: Drive the counter in a terminal

- GIVEN the built `app_counter` example in a PTY
- WHEN `+`, `+` and `q` are typed
- THEN the second press repaints only the label, the program exits with status 0 and the terminal modes are restored

### Requirement: Default tokens follow theme switches

When an app opens without `WithTheme`, the Go layer SHALL register `tui.DefaultTokens` as fallback tokens, so a later theme switch replaces each of them, while colours given with `WithToken` SHALL remain explicit tokens that every theme keeps.

#### Scenario: Switch to light after opening without a theme

- GIVEN an app opened without `WithTheme`, with `WithToken("accent", 0x123456)` and labels coloured `$panel` and `$accent`
- WHEN the app calls `switch_theme` with `light`
- THEN the panel label uses the light palette's panel colour and the accent label keeps `0x123456`
