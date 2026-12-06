# Design: asyncio for the Python app layer

## The loop

```
run_async()
  start: mount, on_mount (awaited)            readiness watcher
  loop:                                         Unix:    loop.add_reader(fd)
    service:                                    Windows: thread, WaitForSingleObject
      poll_posted until null                       -> call_soon_threadsafe
      poll(0) until idle, each input:
        dispatch, drain runtime, settle
    draw
    resolve idle waiters (tests)
    re-arm the watcher
    wait: wakeup event or next_deadline
```

The handle is level-triggered and stays ready until the idle polls re-arm
it, so the watcher reports readiness once and stays quiet until the loop
calls `arm()` after servicing. On Unix the reader removes itself when it
fires; the Windows thread waits for an `armed` event before it waits on the
handle again. A single `asyncio.Event` (`_wakeup`) collects handle
readiness and "kicks" from the app's own thread (a queued message,
refresh, `call_later`, `exit`), so code running in tasks (workers, test
pilots) gets its changes painted without a handle round trip.

Timeouts come from the driver: a live terminal and a real-time headless
session sleep until `next_deadline`; the manual-clock driver used by
`run_test` returns no timeout, because only `pilot.advance()` moves its
clock. With `watch_css` the wait is capped at 0.25 s to poll the files.

## The message pump

The synchronous dispatch code is unchanged except for one hook:
`_handle_result(value)`. In the asyncio loop an awaitable result is
appended to a FIFO (`_pending`) instead of raising. Message delivery became
an iterator of handlers (`_message_handlers` per node, chained up the
bubbling path); after each handler, if the FIFO is not empty, delivery
stops and a `_Resume(message, iterator)` is queued behind the awaitable.
While the FIFO is non-empty or a handler is being awaited, message
draining is held back.

`_settle()` takes items from the FIFO one at a time. Items queued while an
item runs go in front of the remaining ones, so an async watcher triggered
by an async action runs before the next message, right after that action
(as Textual's `call_next`). An awaitable runs as a task created under a
context variable that marks "inside a handler"; while it is pending the
loop waits on the task or a kick, and flushes and draws on kicks, so the
interface updates while a handler awaits. Exceptions are recorded, the app
exits with return code 1, and `run()`/`run_test()` re-raise after shutdown.

## Workers

A `Worker` is created by `run_worker()` (and `@work`, which wraps the
method in a function that calls it). Async workers are tasks created inside
a copied context that sets `get_current_worker()` and clears the "inside a
handler" flag. Thread workers run in daemon threads; their result, error
and progress reach the app's thread through `_post_from_thread`, which
queues a callback and wakes the session through its waker. Every state
transition happens on the app's thread and posts `Worker.StateChanged` to
the node that started the worker; finishing sets an `asyncio.Event` for
`wait()`. `cancel()` sets the state at once, cancels the task, and makes a
thread worker's late result and progress be ignored. `_unmount` cancels a
widget's workers and shutdown cancels all of them.

`call_from_thread()` queues a `_ThreadCall` with a `threading.Event`,
wakes the session and blocks until the app has run the callback (awaiting
it when it returns a coroutine). Calls still queued at shutdown fail with
`RuntimeError`. While the loop awaits a handler it is not watching the
handle (re-arming would spin on pending input), so thread calls also kick
the loop with `call_soon_threadsafe` then.

## `push_screen_wait`

It pushes the screen with a callback that resolves a future. Awaiting it
inside a handler would deadlock: the pump waits for that handler, so the
modal's button messages are never delivered. The "inside a handler"
context variable detects this and raises a `RuntimeError` that points to
`@work`.

## Testing

`run_test()` opens a manual-clock headless session, starts
`_run_async_with()` as a task and yields a `Pilot`. Each pilot input is
injected straight into the session and then awaits an idle future: the
loop resolves idle futures after a pass that ends with nothing queued and
no pending kick. `thread_waiter=True` forces the helper-thread watcher, so
the Windows code path also runs on Unix CI.

## Alternatives considered

- Running each handler as an independent task (no ordering) breaks the
  message order that synchronous handlers have and Textual guarantees.
- Delivering thread results with `loop.call_soon_threadsafe` only would
  bypass the session's waker; using the waker keeps one wake path for the
  synchronous and asyncio loops and exercises the wait handle.
- `ParamSpec` from `typing` needs Python 3.10; `@work`'s signatures import
  it from `typing_extensions` only under `TYPE_CHECKING`, so there is no
  runtime dependency.
