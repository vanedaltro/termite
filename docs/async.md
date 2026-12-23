# Async runtimes and the embeddable event loop

A Termite session belongs to the thread that opened it, and its usual loop
is `draw`, then `poll` with a timeout. ABI 1.136 adds what other threads
and other event loops need to drive that session without busy waiting:

- a **waker** that any thread can use to end a blocking poll early and to
  **post** a tagged message to the owner thread;
- **`next_deadline`**, how long a loop may sleep before the session needs
  servicing;
- an opt-in **wait handle**, a file descriptor on Unix or an event `HANDLE`
  on Windows, that an external loop can wait on next to its own sources;
- in Rust, an executor-agnostic **`next_event` future** and **event
  stream**, and a **`tokio` feature** with an `AsyncSession`.

Nothing changes until an application asks for a waker, a wait handle or the
event future. Existing loops keep their exact behavior.

## Thread safety

| Call | Threads |
| --- | --- |
| `Waker::wake`, `Waker::post`; `termite_wake`, `termite_post`; Python `Waker.wake/post`; Go `Waker.Wake/Post`; Lua `termite.wake/post` | Any thread, at any time, also while the owner blocks in a poll |
| `termite_event_loop_features` | Any thread |
| Everything else: `Session::waker`, `poll_posted`, `next_deadline`, `wait_handle`, `next_event`; `termite_waker`, `termite_wait_handle`, `termite_next_deadline_ms`, the `post`, `poll_posted`, `wake` and `next_deadline` operations | The session's owner thread only (other threads get `TERMITE_WRONG_THREAD`) |

Obtain the waker on the owner thread, then hand it (or its id) to other
threads. After the session closes, wakes and posts fail: Rust reports
`PostError::Closed`, C reports `TERMITE_INVALID_HANDLE`.

## Wakes and posted messages

`wake()` makes the next (or the current, blocked) poll return idle at once.
Wakes coalesce until an idle poll observes one. `post(tag, payload)` queues
a message with an opaque 64-bit tag and an optional UTF-8 payload (often
JSON) of at most 1 MiB, and wakes the session. The owner reads messages with
`poll_posted`, once each and in the order each thread posted them. The
queue holds 65,536 unread messages; a full queue reports `PostError::Full`
or `TERMITE_QUEUE_FULL`. A worker thread that finishes also ends a blocking
poll, so its result reaches `poll_runtime` without waiting for the timeout.

```rust
use std::{thread, time::Duration};
use termite::{Event, Node, Session, Size, Theme};

let mut session = Session::headless(Size::new(40, 3), Theme::default())?;
session.submit(Node::label(1, "Fetching"))?;
let waker = session.waker();
thread::spawn(move || {
    let body = String::from("{\"rows\": 3}");
    waker.post(1, Some(body)).ok(); // from the background thread
});
loop {
    // Returns as soon as the post arrives, not after 30 seconds.
    let routed = session.poll_interaction(Duration::from_secs(30))?;
    if routed.map(|routed| routed.outcome) == Some(Event::Quit) {
        break;
    }
    while let Some(message) = session.poll_posted()? {
        session.update(&[/* apply message.payload */])?;
    }
    session.draw()?;
}
```

## Deadlines

`next_deadline()` is zero while input, a posted message, a wake or a runtime
result is pending. Otherwise it is the time until the earliest scheduled
timer, the next animation frame (16 ms after the last drawn frame while a
transition, stylesheet transition, scroll or widget animation runs), a toast
expiry, a tooltip reveal or, for a live terminal, a clock or loading
indicator repaint. `None` means only outside events can produce work. A
finished animation asks for one final frame and then stops.

Headless sessions run on a manual clock, so their deadline says how far
`advance_clock` must move; real time passing does not make it due. The C
call `termite_next_deadline_ms` and the `next_deadline` operation round up
to whole milliseconds, so a loop that sleeps that long finds the deadline
due, and report -1 or `null` for none.

## The wait handle

`wait_handle()` returns an OS handle that is ready while the session has
work: terminal input, a posted message, a wake, a finished worker, injected
headless input or a due deadline. It is level-triggered and spurious
readiness is allowed, so the contract is:

1. Wait on the handle (with `select`, `poll`, epoll, kqueue, asyncio's
   `add_reader`, `WaitForMultipleObjects`, ...), using `next_deadline` as the
   timeout.
2. When it is ready, or the timeout passes, call the non-blocking polls
   until each reports nothing: `poll_posted` until it returns nothing,
   `poll` or `poll_interaction` with a zero timeout until idle, and
   `poll_runtime` until it returns nothing. Draw.
3. The idle polls re-arm the handle; go back to 1.

On Unix the handle is the read end of a nonblocking, close-on-exec pipe; on
Windows it is a manual-reset event. The session owns it: never read, reset
or close it, and stop waiting on it once the session closes. A live session
starts one helper thread (`termite-wait`) the first time the handle or the
event future is used. It waits on the terminal input (`select` on Unix, the
console input handle on Windows), the resize signal and the armed deadline,
signals the handle once and then waits for the owner to re-arm it. The
owner thread keeps reading the terminal.

A Python asyncio loop on Unix, using only the low-level session:

```python
import asyncio
from termite_tui import Session

async def main():
    session = Session()                      # a live terminal
    waker = session.waker()                  # for worker threads and tasks
    loop = asyncio.get_running_loop()
    ready = asyncio.Event()
    loop.add_reader(session.wait_handle(), ready.set)
    try:
        while True:
            deadline = session.next_deadline()
            try:
                await asyncio.wait_for(ready.wait(), deadline)
            except asyncio.TimeoutError:
                pass
            ready.clear()
            while (message := session.poll_posted()) is not None:
                ...                          # apply message.tag / message.json()
            while (event := session.poll(0)).kind != 0:
                ...                          # handle input; kind 4 is quit
            session.runtime('{"op":"poll_runtime"}')
            session.draw()
    finally:
        loop.remove_reader(session.wait_handle())
        session.close()
```

On Windows, wait on the `HANDLE` with `WaitForSingleObject` in a thread (or
`loop.run_in_executor`) instead of `add_reader`.

The Python application layer does exactly this for you: `App.run()` is
`asyncio.run(app.run_async())`, which watches the handle with `add_reader`
on Unix and with a `WaitForSingleObject` helper thread on Windows, sleeps
until `next_deadline`, runs `async def` handlers in a message pump per
widget (next section), and runs `@work` workers as tasks or threads whose
`call_from_thread` wakes the session through its waker. See
[async handlers and workers](python-apps.md#async-handlers-and-workers).

## Concurrent handlers in the Python app layer

The app, each screen and each widget has its own message pump, as in
Textual. When a handler returns an awaitable, the app starts it as an
asyncio task in the pump of the node the handler belongs to and goes on
with its loop. While the task awaits:

- the same node's later work waits in its pump, in arrival order: its
  messages (including the rest of the message being handled, so bubbling
  to the parent and `message.stop()` after an `await` work as before),
  actions, timer ticks and `call_later` callbacks;
- work the running handler queues for its own node (an async watcher of
  an attribute it changed) runs right after it, before older queued
  work, as Textual's `call_next` does;
- every other node keeps going: input is read, key bindings and other
  widgets' handlers run, timers fire and the interface repaints.

A message that bubbles from a free widget to a busy ancestor is handled by
the widget at once and waits only at the ancestor. A timer that falls due
while its node is busy runs once when the node is free, however many ticks
passed. Removing a widget cancels its running handler (the coroutine sees
`asyncio.CancelledError`) and drops what its pump still held; its
`on_unmount` runs outside any pump. When the app exits, every running
handler is cancelled and the `on_unmount` handlers are awaited.

So per-node ordering holds and global ordering does not: two widgets'
handlers interleave at their `await` points. This replaced a model where
one awaiting handler held back the whole app. Every existing test and
example passed unchanged under the new model, so there is no opt-in
serial mode. Long work still belongs in a `@work` worker, which holds
back no pump at all, and `push_screen_wait()` still has to be awaited from
a worker, because the handler awaiting it would hold back its own node.

A pilot's `press`, `click`, `pause` and `advance` wait until every pump is
idle. To test a handler that awaits something the test controls, inject
the input with `pilot.call("inject_interaction", ...)`, move the clock
with `pilot.call("advance_clock", ...)`, and wait for the effect with
`await pilot.wait_until(predicate, timeout=10)`, as the
[pump tests](../tests/python/test_app_async.py) do.

## Rust: `next_event` and streams

`Session::next_event()` is a future that resolves to the next
`SessionEvent`:

| Variant | Meaning |
| --- | --- |
| `Input(RoutedInput)` | Terminal or injected input with its routing and semantic outcome |
| `Posted(PostedMessage)` | A message from `Waker::post` |
| `Runtime(RuntimeEvent)` | A timer tick, finished worker or completed scroll |
| `Woken` | `Waker::wake` was called |
| `Frame` | An animation step, toast expiry or tooltip reveal is due: draw |

It works with any executor: posts and finished workers wake the task
directly, and a live session's helper thread wakes it for terminal input and
deadlines. Input, posts and runtime events take turns, so a flood of posts
cannot starve input. Dropping a pending `next_event` loses nothing, so it
composes with `select!` and timeouts. `Session::poll_next_event(cx)` is the
same step for hand-written futures.

`Session::events()` borrows the session as an event stream. With the
`futures` feature it implements `futures_core::Stream`; `Events::session()`
reaches the session between items, for example to draw. The stream ends when
the session closes.

### The `tokio` feature

```toml
termite-tui = { version = "1.0", features = ["tokio"] }
```

`AsyncSession` wraps a session, enables its waker and dereferences to the
session. `spawn` and `spawn_blocking` run work on the Tokio runtime with a
cloned waker for posting results back. The session itself is not `Send`, so
the UI loop runs in the main task (`#[tokio::main]`, `block_on` or a
`LocalSet`):

```rust
use std::time::Duration;
use termite::{AsyncSession, Error, Event, Session, SessionEvent, Theme};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let mut ui = AsyncSession::new(Session::live(Theme::default())?);
    ui.spawn(|waker| async move {
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await; // a request
            if waker.post(1, Some("{\"latency_ms\":42}".into())).is_err() {
                break; // the session closed
            }
        }
    });
    loop {
        ui.draw()?;
        match ui.next_event().await? {
            SessionEvent::Input(input) if input.outcome == Event::Quit => break,
            SessionEvent::Posted(message) => { /* update the view */ }
            _ => {}
        }
    }
    ui.into_inner().close()
}
```

The [`async_dashboard` example](../crates/termite/examples/async_dashboard.rs)
measures real network requests. It starts a tiny HTTP/1.1 JSON server on
`127.0.0.1` (an ephemeral port, `tokio::net::TcpListener`) that answers
for three services with varying latency, and three Tokio tasks fetch from
it over TCP with a minimal hand-written client on `tokio::net::TcpStream`,
time each round trip and stream the results into a live chart. Run it
with `just async-dashboard` or
`cargo run -p termite-tui --features tokio --example async_dashboard`.
`--url http://host[:port]/path` skips the local server and makes the
three tasks fetch that URL instead, for example a health endpoint of your
own service. Only plain `http://` works: the client has no TLS, so
`https://` URLs are refused, and it understands `Content-Length`, chunked
and close-delimited bodies. `--headless N` prints the frame after N
responses. The example's own tests run the server and the client over
loopback: `cargo test -p termite-tui --features tokio --example async_dashboard`.

Neither feature enters the default, alloc-only or WebAssembly profiles. On
WebAssembly the `tokio` feature compiles to nothing, and the future and
stream work with headless sessions.

## C, C++, Python, Go and Lua

```c
TermiteWaker waker;
termite_waker(session, &waker);             /* owner thread */
/* any thread: */
termite_post(waker, 7, (const uint8_t *)"{\"ok\":1}", 8);
termite_wake(waker);
/* owner thread: termite_runtime(session, "{\"op\":\"poll_posted\"}", ...) */
```

The [C test](../tests/c/wake_poll.c) wakes a blocking `termite_poll` from a
POSIX or Win32 thread and reads 200 posted messages back in order. C++ has
`termite::Waker` (`Session::waker()`, `wake()`, `post()`) and
`Session::wait_handle()` and `next_deadline()`.

Python's `Session.waker()` returns a thread-safe `Waker` with `wake()`,
`post(tag, payload)` and `post_json(tag, value)`; ctypes releases the GIL, so
a `threading.Thread` can wake a `poll` that is blocked in the library.
`Session.wake()` and `Session.post()` use the same waker once `waker()` ran
on the owner thread. `Session.poll_posted()` returns a `Posted(tag,
payload)`, `Session.wait_handle()` the descriptor or `HANDLE`, and
`Session.next_deadline()` seconds as a float or `None`.

```python
import threading
from termite_tui import Session

with Session(headless=True, columns=40, rows=3) as session:
    waker = session.waker()
    threading.Thread(target=lambda: waker.post_json(1, {"rows": 3})).start()
    session.poll(30_000)                     # returns when the post arrives
    if (message := session.poll_posted()) is not None:
        print(message.json())                # {'rows': 3}
```

Go's `Session.Waker()` returns a `*Waker` whose `Wake` and `Post` are safe
from any goroutine while another goroutine blocks in `Poll`;
`PollPosted`, `WaitHandle` and `NextDeadline` complete the set. The
idiomatic [`tui` package](go.md) builds on them: `App.Run(ctx)` owns the
loop until its context is cancelled, typed events arrive on a channel,
`App.Post(value)` delivers any Go value from any goroutine, and other
goroutines' calls are queued for the loop goroutine and wake it. The
[`ui` component layer](go.md#timers-workers-and-goroutines) runs workers as
goroutines whose context is cancelled with their owner, and `App.Do`,
`Worker.Post` and `PushScreenWait` reach the UI goroutine through the same
waker. Lua offers
`session:waker()` (an integer id), `termite.wake(id)` and
`termite.post(id, tag[, payload])` for other Lua states, and
`session:wake()`, `session:post()`, `session:wait_handle()` and
`session:next_deadline()` (milliseconds or `nil`).

## Verification

- [Event-loop tests](../crates/termite/tests/event_loop.rs): eight threads
  posting 32,000 messages with no loss, duplication or reordering per
  sender; interrupted headless polls; worker wakes; deadlines for timers,
  transitions and toasts; Unix `poll(2)` and Windows `WaitForSingleObject`
  readiness; `next_event` with a minimal executor and fairness.
- [Tokio tests](../crates/termite/tests/tokio_events.rs) on multi-thread and
  current-thread runtimes.
- The `wakeable_live_poll_pty` probe in a POSIX PTY and a Windows
  pseudoconsole: wakes, posts and resizes end a live blocking poll, and the
  handle follows posts and a live timer.
- The [event-loop fixture](../tests/fixtures/event-loop.ndjson) through all
  six APIs, plus the C, Python and Go thread tests and the async dashboard
  PTY check.
- The async dashboard's tests: its HTTP server and client over loopback
  (JSON bodies, 404s, concurrent requests), a headless run that charts
  real responses, a refused `--url` connection, URL parsing and
  `Content-Length`, chunked and close-delimited response decoding.
- The Go [`tui` tests](../bindings/go/tui/app_test.go) under the race
  detector: context cancellation without goroutine leaks, posts from eight
  goroutines, and calls from other goroutines that wake a blocking `Run`.
- The [Python asyncio app tests](../tests/python/test_app_async.py) on
  Linux, macOS and Windows (Python 3.11 and 3.13): handler ordering,
  concurrent per-widget pumps (one widget's awaiting handler does not hold
  back another widget, a key binding or timers; per-widget order and
  coalesced timer ticks; cancellation on unmount), worker lifecycle,
  cancellation and exclusivity, thread workers that wake an idle loop
  through the handle (also with the Windows helper-thread waiter on
  Unix), `push_screen_wait`, pilots and timers; and the
  [weather app PTY check](../tests/verify_transport.py) (`--python-weather`).
