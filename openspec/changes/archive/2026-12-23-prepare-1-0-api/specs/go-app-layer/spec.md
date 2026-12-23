## MODIFIED Requirements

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

### Requirement: Generic reactive values

The package SHALL provide `Reactive[T]` values owned by an app or widget, with `Get`, `Set`, watchers that receive the old and new value, and validation, and read-only `Computed[T]` values with `Get` and `Watch` but no `Set`. Both SHALL satisfy `ReadOnly[T]`. A change SHALL run the watchers only when the value changed (unless `AlwaysUpdate`) and the owner is mounted, then refresh the owner's computed values. Watchers SHALL run once with the initial value when the owner mounts unless `NoInit` is given.

#### Scenario: Validate, watch and compute

- GIVEN a reactive target of 20 clamped to 10–30 and a computed label from the target and a unit
- WHEN the app mounts and the target is set to 45, then 30, and the unit to `F`
- THEN the init watchers run with `20 → 20` and `20°C`, the target becomes 30 with watchers `20 → 30` and `30°C`, setting 30 again runs nothing, the unit change runs only the label watcher with `30°F`, and the computed value has no `Set` method

### Requirement: Go test pilot

`tuitest.RunTest(t, app, columns, rows)` SHALL mount an app headless with a manual clock and return a pilot whose `Press`, `Type`, `Paste`, `Click(selector)`, `Advance`, `Pause`, `WaitForWorkers`, `Snapshot` and `AssertSnapshot` run the app's handlers before returning. Its cleanup SHALL exit the app and wait for the app's workers. `tuitest.StartHeadless(app, columns, rows)` SHALL return the same pilot as a `HeadlessPilot` whose methods return errors. Until 0.7, the deprecated `ui.StartHeadless` and `ui.Pilot` SHALL forward to the same implementation.

#### Scenario: Drive an app from a test

- GIVEN the `ui_counter` example under `RunTest` at 40x6
- WHEN `+` is pressed twice and `#dec` is clicked
- THEN the frames match the Python counter's `app_counter_start` and `app_counter_two` snapshots, the count is 1, and `q` ends the app with a nil result

#### Scenario: A headless pilot outside a test

- GIVEN an app started with `tuitest.StartHeadless` at 30x4
- WHEN its button is clicked twice and `q` is pressed
- THEN the app has counted two presses, it has exited, and a call after `Close` SHALL return `ui.ErrNotRunning`

## ADDED Requirements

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
