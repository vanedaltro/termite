# Design: the Go component layer

## Context

The Python application layer (`termite_tui.app`) is about 5,700 lines on
top of the scene protocol: widget classes render to nodes, a flush diffs
each widget's last node to send keyed `update` operations or resubmit a
screen, messages bubble through a handler chain, screens map onto
`push_screen` and `pop_screen`, and timers, bindings and actions are
registered with ids the app translates back. The Go `tui` package covers
none of this. The Go layer should mirror those semantics closely enough
that the same apps draw the same cells, while reading as Go.

## Goals / Non-goals

- Goals: widget types, components, reactive state with minimal keyed
  updates, typed bubbling messages with selectors, screens and modals,
  bindings and actions, timers, workers with cancellation, a test pilot,
  and frames identical to Python for the same script.
- Non-goals: `CSS_PATH` file watching (an app can read files in `CSS()`),
  async handlers (Go has goroutines; long work belongs in workers),
  attribute selectors on `On` (Python's `pane="#home"`), and changes to
  the `tui` package.

## Decisions

### A separate package, `tui/ui`

`tui` already exports `Label`, `Button` and friends as declarative node
builders, and its API stays. Widget types need different names in the
same namespace, so the component layer is its own package. It builds on
`tui.App` only for opening the session (`tui.Open`), the waker and
`Call`; it never starts `tui.App.Run`, so `Call` runs directly on the
calling goroutine.

### Embedding with a recorded outermost value

Widgets of your own embed a built-in widget pointer (`*ui.Button`,
`*ui.Horizontal`, `*ui.Widget`) and apps embed `ui.App`. The framework
needs the outermost value to find optional hooks (`Compose`, `Handlers`,
...) and for typed queries (`Query[*Task]`), but a promoted method only
sees the embedded value. Every element enters the tree through the
framework (`Composer.Add`, `Composer.With`, `Children`, `Mount`,
`PushScreen`), and each entry point records the interface value it
received as the widget's `self`. Built-in behaviour (node fields, outcome
handling, button activation) uses unexported interfaces that a user type
satisfies through promotion, so a `Task` that embeds `*ui.Button` renders
and reacts as a button.

Optional hooks are interfaces checked on `self`. App methods must not
collide with hook names: `App.Commands` would have satisfied
`CommandProvider` on every app through promotion, so the default palette
entries are an unexported method.

### Type names as classes

Python adds a widget's class names (most derived first, without `Widget`
or `_private` classes) as node classes and rewrites stylesheet type
selectors that name widget classes into class selectors. Go has no class
hierarchy, so built-in widgets register their Python name chain
(`Label` → `Label, Static`; `VerticalScroll` → `VerticalScroll, Vertical,
Container`) and a user type contributes its exported type name followed
by the chain of the element it embeds, found with reflection and cached
per type. The stylesheet rewrite turns identifiers that start with an
upper-case letter into class selectors: runtime kinds are lower-case, so
this matches Python's registry-based rewrite for every widget name without
needing the registry. Default CSS follows Python's order: the base rule,
then each used type's default rules in first-mount order, the app's CSS
and the stacked screens' CSS.

### The flush is a port of Python's

`mount` composes depth first and allocates keys in pre-order; `flush`
repeats stylesheet sync, `sendChanges`, completing mounts (reactive init
watchers, pending timers, `OnMount`, `AutoFocus`) and message draining
until nothing changes, then applies one pending focus request.
`sendChanges` compares each refreshed widget's shallow node with the one
last sent (field by field, through JSON encoding). Changes limited to
`text`, `border_title`, `border_subtitle` and `tooltip` on the active
screen become one `update` batch; anything else marks the screen dirty,
and a dirty screen is resubmitted (`submit`, `replace_screen` or
`push_screen` with its bindings). Stateful controls (`Input`, `TextArea`,
choices, `ListView`, `MarkdownViewer`) remount under a fresh key when Go
assigns their value, because the runtime keeps a mounted control's value
across keyed resubmissions. These rules are why the frames match Python's
byte for byte.

### One UI goroutine

All component state belongs to the goroutine that runs the loop (`Run`'s
caller, or the test goroutine driving a `Pilot`), so components need no
locks. Other goroutines use `App.Do` (queue and wake), `App.DoWait`,
`App.Exit`, `App.Fail`, `Worker.Post` and `PushScreenWait`, which are safe
from anywhere. A blocking call made on the UI goroutine would wait for
itself, so `DoWait` and `PushScreenWait` compare the caller's goroutine id
(parsed from `runtime.Stack`) with the UI goroutine's and return
`ErrOnUIGoroutine` instead of deadlocking.

### Workers are goroutines owned by a node

`RunWorker(fn, options...)` starts `fn(ctx, worker)` on a goroutine whose
context derives from the app's lifetime context. It is cancelled when its
owner unmounts, when an `Exclusive` worker of the same group starts, or
when the app exits. State changes reach the owner as
`WorkerStateChanged` messages through `App.Do`. `Run` cancels every worker
and waits for all of them before it returns, and `RunTest`'s cleanup does
the same, so tests leak no goroutines; a worker must return soon after its
context is cancelled.

### The test pilot drives the app synchronously

`ui.StartHeadless` opens a headless session with a manual clock and runs
the start-up on the caller's goroutine; each pilot input injects one
interaction and runs one loop pass before returning, like Python's
`App.headless()` pilot. Queued `App.Do` calls run in `Pause`, and
`WaitFor` and `WaitForWorkers` pause until a condition holds, with a
generous timeout instead of fixed sleeps. `tuitest.RunTest` wraps it with
`testing.TB` failures and cleanup.

### Parity through shared scripts

`tests/parity/<app>.json` lists a size and steps (`press`, `type`,
`paste`, `click`, `input`, `advance`). `tests/python/test_app_parity.py`
runs each Python app through the script and records every frame,
including styles, in `<app>.frames`; `tuitest.ScriptFrames` runs the Go
port through the same script and the example tests compare frame by
frame. The stopwatch reads time through a replaceable clock that the
`advance` steps move together with the session clock.

### RadioSet uses the runtime's set mode

A legacy radio choice must always have a committed item, so a `RadioSet`
with nothing pressed is rejected by the runtime (Python's `RadioSet()`
without a value fails the same way). The Go `RadioSet` uses
`radio_mode: "set"`: nothing is pressed until Space, Enter or a click
commits the cursor row, which matches Textual's `RadioSet`.

## Risks

- Reflection on embedded fields runs once per type and is cached.
- Parsing the goroutine id from a stack header is unusual; it is used only
  to refuse blocking calls on the UI goroutine.
- `Do` calls queued after `Exit` are dropped, as Python releases its
  pending thread calls at shutdown; `DoWait` reports `ErrNotRunning`.
