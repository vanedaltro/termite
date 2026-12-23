# go-app-layer Specification

## Purpose
Define the idiomatic Go layer, the `tui` package, built in pure Go on the
JSON scene runtime: functional options, a node builder, a context-aware
event loop with typed events, goroutine-safe posting and updates, and a
test pilot; and the `ui` component layer on top of it, the Go counterpart of
the Python application layer, with widgets, reactive state, messages,
screens, timers, workers and a test pilot.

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

When an app opens without `WithTheme`, the Go layer SHALL register the tokens that `tui.DefaultTokens()` returns as fallback tokens, so a later theme switch replaces each of them, while colours given with `WithToken` SHALL remain explicit tokens that every theme keeps. `tui.DefaultTokens()` and `tui.Roles()` SHALL return a new copy on each call, so no package can change another app's defaults.

#### Scenario: Switch to light after opening without a theme

- GIVEN an app opened without `WithTheme`, with `WithToken("accent", 0x123456)` and labels coloured `$panel` and `$accent`
- WHEN the app calls `switch_theme` with `light`
- THEN the panel label uses the light palette's panel colour and the accent label keeps `0x123456`

#### Scenario: Changing a returned copy changes nothing

- GIVEN the map that `tui.DefaultTokens()` returned, with its `panel` entry changed and its `accent` entry deleted
- WHEN `tui.DefaultTokens()` is called again
- THEN it SHALL return the original `panel` and `accent` colours

### Requirement: Go widget types and components

The Go module SHALL provide the package `ui` (`bindings/go/tui/ui`) with a widget type for each widget of the Python layer, each with a string id and classes. A component SHALL implement `Compose(*Composer)` and MAY implement `OnMount`, `OnUnmount`, `Handlers`, `Bindings`, `Actions`, `CSS` and `DefaultCSS`. A widget type of the program's own SHALL embed a built-in widget and behave as it. The `tui`, `termite` and `termitetest` packages SHALL keep their API.

#### Scenario: Compose and query widgets

- GIVEN an app that composes a vertical container with two buttons and a label, one button with the id `save` and the class `primary`
- WHEN it runs headless
- THEN `Query[*ui.Button](app, "")` returns both buttons, `QueryOne[*ui.Label](app, "#save")` fails with `ErrWrongType`, `QueryOne` of a missing id fails with `ErrNoMatches`, and `Vertical Button` matches both buttons

### Requirement: Widget type names as stylesheet classes

Every node SHALL carry its widget type names as classes: the program's own exported type name, then the Python names of the built-in widget it embeds. Stylesheet type selectors that name widget types (identifiers starting with an upper-case letter) SHALL be rewritten into class selectors before the stylesheet reaches the runtime, leaving declarations, comments and strings unchanged.

#### Scenario: Style a type of the program's own

- GIVEN a `Stopwatch` type that embeds `*ui.Horizontal` and an app stylesheet with `Stopwatch.started TimeDisplay { color: $success; }`
- WHEN the stylesheet reaches the runtime
- THEN the rule reads `.Stopwatch.started .TimeDisplay` and the stopwatch's node carries the classes `Stopwatch`, `Horizontal` and `Container`

### Requirement: Generic reactive values

The package SHALL provide `Reactive[T]` values owned by an app or widget, with `Get`, `Set`, watchers that receive the old and new value, and validation, and read-only `Computed[T]` values (`Get` and `Watch`, no `Set`). Both SHALL satisfy `ReadOnly[T]`. A change SHALL run the watchers only when the value changed (unless `AlwaysUpdate`) and the owner is mounted, then refresh the owner's computed values. Watchers SHALL run once with the initial value when the owner mounts unless `NoInit` is given.

#### Scenario: Validate, watch and compute

- GIVEN a reactive target of 20 clamped to 10–30 and a computed label from the target and a unit
- WHEN the app mounts and the target is set to 45, then 30, and the unit to `F`
- THEN the init watchers run with `20 → 20` and `20°C`, the target becomes 30 with watchers `20 → 30` and `30°C`, setting 30 again runs nothing, the unit change runs only the label watcher with `30°F`, and the computed value has no `Set` method

### Requirement: Minimal keyed updates

A reactive change SHALL repaint only its owner. Changes to a node's text, border titles or tooltip on the active screen SHALL reach the runtime as one batched keyed `update` operation; other changes SHALL resubmit the owner's screen. `Recompose` SHALL rebuild the owner's children from `Compose`, keeping the keys of children that match by type and id. Assigning a stateful control's value SHALL remount it under a new key and keep its focus.

#### Scenario: Send one keyed update

- GIVEN a mounted widget whose `Render` text follows a reactive level, and a label beside it
- WHEN the level is set twice and the label's text once before the next pass
- THEN the app sends exactly one `update` operation with the two keyed `text` changes and no `submit`
- AND a pass without changes sends nothing

#### Scenario: Recompose and keep matching keys

- GIVEN a widget composing buttons `item-a` and `item-b` from a recomposing reactive list
- WHEN the list becomes `a`, `c`
- THEN `item-a` keeps its key, `item-c` gets a new one, the old `item-a` is unmounted and exactly one `submit` is sent

### Requirement: Typed messages that bubble

Widgets SHALL post a typed message for each outcome (such as `ButtonPressed`, `InputSubmitted`, `RowSelected`, `NodeSelected`, `ChartCursorMoved` and `KeyPressed`), and programs MAY define their own by embedding `MessageBase`. A message SHALL be handled by the posting node, then by each ancestor up to the screen and the app, unless a handler calls `Stop` or the type does not bubble. `On[M](selector, fn)` SHALL register a handler whose selector matches the message's control.

#### Scenario: Bubble through selectors

- GIVEN a container with a button `save` of class `primary` and app handlers for `#save`, `.primary`, `Button` and `#label, #nothing`
- WHEN the button is clicked
- THEN the container's handler runs first, then the app's `#save`, `.primary` and `Button` handlers in order, and the `#label` handler does not run
- AND when the container's handler calls `Stop`, no app handler runs

### Requirement: Default reactions and PreventDefault

After a message has bubbled, the widget that posted it SHALL run its default reaction, such as a button running its action string, unless a handler called `PreventDefault`.

#### Scenario: Prevent a button's action

- GIVEN a button whose action is `app.quit` and an app handler that calls `PreventDefault`
- WHEN the button is pressed
- THEN the app keeps running
- AND without `PreventDefault` the press ends the app

### Requirement: Screens and modals

The app SHALL push and pop screens and modals: `PushScreen` with a result callback, `PopScreen`, `SwitchScreen`, named screens, `Screen.Dismiss`, and Escape dismissing a modal with a nil result. `PushScreenWait(ctx, screen)` SHALL return the dismiss result to another goroutine, return `ErrNotRunning` when the app exits first, and return `ErrOnUIGoroutine` on the UI goroutine instead of deadlocking.

#### Scenario: Return a modal result to a worker

- GIVEN a worker that calls `PushScreenWait` with a confirmation dialog
- WHEN the dialog is shown and its `no` button is clicked
- THEN `PushScreenWait` returns `"no"` and the worker finishes
- AND the same call on the UI goroutine returns `ErrOnUIGoroutine`

### Requirement: Bindings and actions

Bindings of the app, the active screen and focused widgets SHALL run action strings with literal arguments, looked up through the node chain and then the built-in app actions (such as `quit`, `push_screen`, `notify` and `toggle_dark`). An unknown bound action SHALL end the app with `ErrUnknownAction`.

#### Scenario: Run a bound action with arguments

- GIVEN app bindings `c` for `count(2)`, `n` for `app.notify('Saved', 'Disk', 'warning')` and `x` for an unknown action
- WHEN `c` is pressed twice and `n` once
- THEN the counter is 4 and one `notify` operation carries the body `Saved`, the title `Disk` and the severity `warning`
- AND pressing `x` ends the app with `ErrUnknownAction`

### Requirement: Session-clock timers

`SetInterval` and `SetTimer` SHALL run their callback on the session clock, honour `Repeat`, `Pause`, `Resume` and `Stop`, and stop when the widget that made them unmounts.

#### Scenario: Run timers on the session clock

- GIVEN a 100 ms interval, a three-call 50 ms interval, a 250 ms timer and a 100 ms interval on a child label
- WHEN the clock advances 300 ms in 50 ms steps, the first interval pauses, resumes, the child is removed and the interval stops
- THEN the intervals fire three times each, the timer once, a paused or stopped interval does not fire and the removed child's interval stops

### Requirement: Goroutine workers and the run loop

`RunWorker` SHALL run a goroutine whose context is cancelled when its owner unmounts, when an exclusive worker of its group starts, or when the app exits, and report its states to the owner. `App.Do`, `App.Exit` and `Worker.Post` SHALL be safe from any goroutine. `Run(ctx, app)` SHALL return the `Exit` result, `ctx.Err()` or the first failure, after every worker has returned.

#### Scenario: Cancel workers and leak no goroutines

- GIVEN a worker owned by a label, an app worker in group `load` and an exclusive worker of the same group
- WHEN the label is removed
- THEN the label's worker and the first group worker are cancelled and the exclusive worker succeeds
- AND after `Run` returns the `Exit` result, the worker it was running has returned and the goroutine count is back to its value before `Run`

### Requirement: Go test pilot

`tuitest.RunTest(t, app, columns, rows)` SHALL mount an app headless with a manual clock and return a pilot whose `Press`, `Type`, `Paste`, `Click(selector)`, `Advance`, `Pause`, `WaitForWorkers`, `Snapshot` and `AssertSnapshot` run the app's handlers before returning. Its cleanup SHALL exit the app and wait for the app's workers. `tuitest.StartHeadless(app, columns, rows)` SHALL return the same pilot as a `HeadlessPilot` whose methods return errors.

#### Scenario: Drive an app from a test

- GIVEN the `ui_counter` example under `RunTest` at 40x6
- WHEN `+` is pressed twice and `#dec` is clicked
- THEN the frames match the Python counter's `app_counter_start` and `app_counter_two` snapshots, the count is 1, and `q` ends the app with a nil result

#### Scenario: A headless pilot outside a test

- GIVEN an app started with `tuitest.StartHeadless` at 30x4
- WHEN its button is clicked twice and `q` is pressed
- THEN the app has counted two presses, it has exited, and a call after `Close` SHALL return `ui.ErrNotRunning`

### Requirement: Frames identical to the Python apps

The examples `ui_counter`, `ui_todo` and `ui_stopwatch` SHALL port the Python `app_counter.py`, `app_todo.py` and `app_stopwatch.py`. For each script in `tests/parity/`, every frame the Go port draws SHALL equal the frame the Python app draws, styles included, and the `ui` counter SHALL run in a terminal.

#### Scenario: Draw the Python frames

- GIVEN `tests/parity/todo.json`, which pastes a task, adds it, ticks two tasks off, clears them, types and adds another, and exits
- WHEN the Python test records the frames and the Go port replays the script
- THEN all 19 frames are identical
- AND the Go to-do list also matches the Rust tutorial's `tutorial_4_added` and `tutorial_4_scripted` snapshots

#### Scenario: Run in a terminal

- GIVEN the built `ui_counter` example in a pseudo-terminal
- WHEN `+`, `+` and `q` are typed
- THEN the count shows 2, the second press writes fewer than 200 bytes, and the program exits 0 with the terminal modes restored

### Requirement: Go status codes and kinds are typed

The `termite` package SHALL name every C status code as a typed `Error` constant that `errors.Is` matches, and SHALL type node, input and event kinds as `NodeKind`, `InputKind` and `EventKind`, each with a `String` method. `Session.Poll` SHALL take a `time.Duration`, rounded up to whole milliseconds. A missing library capability or an ABI major other than 1 SHALL be `ErrUnsupported`.

#### Scenario: Compare a status by name

- GIVEN an open headless session
- WHEN it submits an empty tree, and draws after `Close`
- THEN the errors SHALL match `termite.ErrInvalidArgument` and `termite.ErrClosed` with `errors.Is`

### Requirement: Go layers check the ABI floor

`tui.Open` SHALL fail with a `*tui.ABIMismatchError`, which unwraps to `termite.ErrUnsupported`, before it opens a session when the library's ABI major is not 1 or its minor is below `tui.MinABIMinor`.

#### Scenario: An old library

- GIVEN a library that reports ABI 1.147 while `tui.MinABIMinor` is 148
- WHEN the ABI check runs
- THEN it SHALL report an `*ABIMismatchError` with major 1 and minor 147 that matches `termite.ErrUnsupported`
