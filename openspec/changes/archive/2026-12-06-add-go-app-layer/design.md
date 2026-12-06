# Design: idiomatic Go application layer

## Context

`termite.Session` serializes every ABI call through a dedicated OS thread
and a mutex. A blocking `Poll` therefore holds the session for its whole
timeout, and any other goroutine that calls the session waits. ABI 1.136
added `termite_waker`, `termite_wake` and `termite_post`, which are safe
from any thread and end a blocking poll early. The Python layer (stage 1
of Milestone 8) defines the shape of an application layer on the scene
protocol; the Go layer follows it where Go idioms allow and stays much
smaller.

## Goals / Non-goals

- Goals: options, a declarative builder with string ids, a channel of
  typed events, `context.Context` cancellation, goroutine-safe posting and
  updates, test helpers, and frames identical to the Python layer.
- Non-goals: a widget class hierarchy, reactive attributes, message
  bubbling or screens. Go programs keep state in their own types and
  react to events in a `for range app.Events()` loop; the scene protocol's
  remaining operations stay reachable through `App.Call`.

## Decisions

### One loop goroutine owns the session

`Run` installs a loop and blocks in `poll_interaction` for at most the
next deadline (capped at one second). Other goroutines never call the
session while the loop runs: `App.do` queues a closure on the loop's
buffered request channel and then calls `termite_wake`. The order matters:
queue first, wake second, so a wake that lands before the loop polls stays
pending and the next poll returns at once. The loop serves queued requests
before every poll and while it waits to deliver an event, so a consumer
that calls `SetText` from inside its `range app.Events()` body cannot
deadlock against a full channel.

Without a loop, calls run on the caller's goroutine. A read lock on
`App.direct` covers such a call, and `Run` takes the write lock while it
installs the loop, so `Run` never starts a blocking poll underneath an
in-flight direct call (which would otherwise wait out the poll). If a
loop ends while a request is queued, the caller runs the closure itself;
a closure that the loop already ran reports through its buffered result
channel before the loop's done channel closes, so no request runs twice.

Alternatives considered: calling the session directly from every
goroutine and waking the loop first. The session mutex is not fair, so a
woken loop can re-enter its poll before the caller acquires the mutex,
and the caller waits a full poll.

### Posting Go values

`Post(msg any)` stores the value in a `sync.Map` under a fresh tag (from
2^56 upward) and posts the tag with no payload. The loop drains
`poll_posted` after each poll and delivers `Posted{Value: msg}`. Per
goroutine ordering comes from the native queue. Messages posted through
the low-level `termite.Waker` keep their own tag and payload and arrive
with a nil `Value`, so both APIs can feed the same app.

### Cancellation and shutdown

`context.AfterFunc(ctx, wake)` interrupts the poll on cancellation, so
`Run` returns `ctx.Err()` promptly instead of after its poll timeout.
`Quit()` sets a flag and wakes; the loop then delivers `Quit` and returns
nil. Escape/Ctrl+C (`quit` outcomes) and a binding whose action is
`"quit"` do the same. `Run` closes the events channel on return, and
`Close` stops a running loop (draining events so it cannot block) before
closing the session, which ends the session's owner goroutine. No
goroutine outlives `Close`; the tests check `runtime.NumGoroutine`.

### Keys and ids

`resolve` walks the builder tree and allocates keys from a map of
identities: `#id` for nodes with an id, otherwise the parent identity plus
child index and kind. Remounting the same structure reuses keys, so the
runtime keeps editor text, focus and scroll state. Buttons carry their own
key as their action, so a routed `action` outcome maps back to the
button's id. Bindings use action values from 2^40 upward, like the Python
layer.

### Events

Events come from three sources per loop step, in this order: the routed
input (`Resize`, then `Action`/`ButtonPressed`/`Quit`, or `KeyPressed` for
an unconsumed key press), `poll_widget` outcomes (`edit`, `chosen`,
`table_selected`, `chart_cursor`, otherwise `WidgetEvent`), posted
messages, then `poll_runtime` results. Draining every queue keeps the
wait handle and `next_deadline` from reporting stale work.

### Headless clocks

A headless `Run` advances the session clock by the real time that passed
(like the Python `HeadlessDriver`), so timers fire. `WithManualClock`
keeps it still for deterministic tests; `tuitest.Pilot` never runs the
loop and moves the clock only through `Advance`.

### Portability

The layer uses only `termite_wake`/`termite_post`, never the OS wait
handle, so it behaves the same on Unix and Windows. CI runs the tests on
Linux and macOS under the race detector and on Windows with MinGW-w64 cgo.

## Risks / Trade-offs

- Low-level `Session` calls made while `Run` is active wait for the
  current poll (up to one second). `App.Session()` documents this; the
  `App` methods and `Call` avoid it.
- `Post` keeps values in memory until the loop reads them; a full native
  queue (65,536 messages) returns an error and drops the stored value.
