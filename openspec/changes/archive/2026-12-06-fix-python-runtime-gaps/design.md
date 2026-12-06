# Design: runtime gaps after Milestone 8

## Per-node message pumps (Python)

Before, the app kept one FIFO of awaitables. `_settle` awaited them one at
a time, and while it did, the loop neither read input nor fired timers, and
`_drain_messages` held every message back.

Now a `Pump` (in `_pump.py`) belongs to one node and holds:

```
Pump(node)
  task     the running handler task, or None
  resume   the Delivery whose remaining handlers wait for `task`
  next     work the running handler queued for its own node (runs first)
  queue    work from outside, in arrival order
```

The app keeps only pumps that are busy (`_pumps`, by `id(node)`), so idle
nodes cost nothing. Work enters a pump in three ways:

- `_handle_result(result, node)`: an awaitable from a handler, watcher,
  `on_mount` or callback. A free pump starts it as a task; a busy pump
  queues it (in `next` when the caller is the pump's own task, so an async
  watcher runs right after the handler that changed the attribute, like
  Textual's `call_next`).
- `_pump_call(node, callback)`: actions, timer ticks and `call_later`. The
  callback runs at once on a free node, or later on a busy one. Timer
  ticks carry the timer as a key, so a busy node holds at most one tick of
  each timer.
- `_advance(delivery)`: a message walks from its origin up the ancestors
  (`Delivery` tracks the node and its remaining handler iterator). Before
  entering a busy node it parks in that node's queue. A handler that
  returns an awaitable starts the node's task with the delivery as
  `resume`, so the rest of the message (the node's other handlers, then
  the parent, then the default action) continues when it finishes.

A task's done callback only records the pump in `_ready` and kicks the
loop; `_settle` continues it on the loop pass (`_continue_pump`: the
`resume` delivery, then `next`, then `queue`), so handler bodies and
exceptions run in the same place as before. A failed task ends the app
through `_fail`, as before; a cancelled one drops its `resume`.

Unmounting a node pops and discards its pump: the running task is
cancelled and queued coroutines are closed. `on_unmount` runs detached
(outside any pump) at runtime and is awaited at shutdown, where every
pump is cancelled first.

`_until_idle` (used by the pilot and `run_test` startup) resolves only
when no pump is busy and no detached task runs, so the pilot's methods
still return after every handler finished; `Pilot.wait_until` is the way
to look at an app while a handler deliberately waits.

Synchronous handlers never make a pump busy, so `run_sync()` and the
synchronous `headless()` pilot behave as before.

Compatibility: every existing Python test (ordering of two queued clicks
under an awaiting container, `stop()` after an `await`, async actions
followed by their watcher and the next key, `call_later` behind async
message handlers, workers, screens, snapshots) passes unchanged, so the
new model is the default and no serial mode is kept.

## Fallback tokens (Rust)

`Styles` resolved tokens as palette tokens overlaid by explicit session
tokens. The app layers' defaults were explicit tokens, so a palette switch
could never replace them. `Styles` gains `fallback_tokens`, and
`refresh_tokens` now layers fallback, then palette, then explicit tokens
before deriving shades and paint roles. Without a palette the resolved map
is identical to registering the same colours explicitly, so frames of apps
that never switch are unchanged. The protocol carries the layer as an
optional `fallback` boolean on `token`; serde's default keeps old requests
valid and the field is omitted by clients that do not need it.

## Real network in the Tokio example

The example stays a single file with no new crates beyond Tokio's `net`
feature. The server reads a request head (at most 8 KiB), routes
`/service/<name>?request=<n>`, sleeps the service's deterministic jitter
for request `n` and answers with `Content-Length` and `Connection: close`.
The client connects with `TcpStream::connect` (which resolves host names),
sends `GET` with `Connection: close`, reads to end of stream (at most
1 MiB, with a five second timeout) and decodes `Content-Length`, chunked
and close-delimited bodies. It uses `readable`/`try_read` and
`writable`/`try_write` so Tokio's `io-util` feature (and the `bytes`
crate) is not needed. `--url` parses `http://host[:port][/path]` and
refuses `https://`, since there is no TLS. `test = true` on the example
makes `cargo test --features tokio --example async_dashboard` run its unit
tests, which CI runs on Linux, macOS and Windows.

## Flaky-test audit

Every fixed sleep in `tests/python`, `bindings/go`, `crates/*/tests`,
`tests/*.py`, `tests/*.cjs` and `tests/c` was classified:

- waits for asynchronous work, then asserts: replaced with a condition
  wait (Python progress cancellation and worker start; Go tests that slept
  until `Run` started, which raced with `Step` and `Close`; the
  WebAssembly heartbeat counted in a fixed 1.6 s window; the PTY style
  transition sampled at fixed times inside an 800 ms window);
- makes a producer start after a consumer blocks, where the order does not
  change the result, or makes real time pass before checking that a
  deadline expired, or is the interval of a polling loop with a deadline:
  kept.
