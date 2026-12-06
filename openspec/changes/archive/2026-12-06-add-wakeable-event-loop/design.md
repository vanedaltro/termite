# Design: wakeable event loop

## One shared state per session

`Session` owns a `LoopState` holding an `Arc<Shared>`: a mutex over the posted
queue, the wake flag, a "worker finished" flag, the closed flag, the pending
async task's `std::task::Waker` and the watcher arming, plus a condition
variable and three lazily created OS notifiers. A `Waker` is a clone of that
`Arc`, so it is `Send + Sync`, cheap to clone and outlives the session safely:
closing or dropping the session marks the state closed and later wakes and
posts are rejected.

One mutex orders all posts, so messages from one thread keep its posting
order and nothing is lost or duplicated. Every post and wake notifies, under
the lock, each waiter that exists: the async task, the readiness handle, the
interrupt notifier of a blocking live poll and the condition variable of a
blocking headless poll.

## Interrupting a blocking poll

Blocking polls only listen once the application enabled wakeups
(`waker()`, `post`, `wake`, `wait_handle` or `next_event`). Before that the
old code paths run unchanged, which keeps existing behavior and timing.

- Headless: the sleep becomes a condition-variable wait that ends on a wake,
  post or worker result.
- Live: Crossterm's own poll cannot be interrupted, so the session runs
  Crossterm's non-blocking poll first (it may hold buffered events) and then
  waits on the terminal input, the interrupt notifier and a process-wide
  resize pipe. The notifier is drained before the flags are checked, so a
  wake that lands after the check still ends the wait. Unix uses `select`,
  because macOS `poll` rejects terminal devices; descriptors beyond
  `FD_SETSIZE` fall back to `poll`. Windows uses `WaitForMultipleObjects` on
  the console input handle and an event; resizes arrive as console records.
- Resize on Unix: a `SIGWINCH` action registered through
  `signal-hook-registry` (the registry Crossterm itself uses, so handlers
  chain) writes one byte to the resize pipe. The action only calls `write`.

A poll that returns idle consumes a pending wake. Pending posts keep ending
polls until `poll_posted` drains them.

## Readiness handle

The handle is level-triggered emulation over an edge source. While work is
pending the notifier stays signalled; each idle poll (`poll`,
`poll_interaction`, `poll_posted`, `poll_runtime` returning nothing) drains
it and re-arms: if anything is still pending (a post, a wake, a worker result,
queued headless input, a filtered input that was not idleness, a due
deadline) it signals again, otherwise it arms the watcher.

Live sessions need something to watch the terminal while the owner thread is
inside another event loop. A helper thread (`termite-wait`, started once per
session on first use) waits on the terminal input, the resize pipe, a control
notifier and the armed deadline. When one fires it signals readiness once and
disarms until the owner re-arms. A generation counter discards a stale
deadline, and the control notifier is drained before the arming is read so a
re-arm is never missed. The watcher only polls the terminal; the owner keeps
reading it through Crossterm. A suspended terminal watches deadlines only.

Epoll or kqueue descriptors would avoid the thread on Unix but not on
Windows, and they would fork the design per platform. The thread is created
only on request and idles in a condition variable while disarmed.

## Deadlines

`next_deadline` folds the earliest scheduled timer, the next animation frame
(transition, stylesheet, scroll or widget motion: 16 ms after the last
painted motion frame), the next toast expiry and tooltip reveal, and for live
sessions the clock, loading indicator and inspector refresh waits. Finished
transitions are settled first so a completed animation asks for one final
frame instead of a frame every interval. Headless sessions report deadlines
on their manual clock: deterministic for replay and meaningful as "advance
this much".

## Async without an executor dependency

`Session::poll_next_event(cx)` is the building block: a non-blocking pass over
the sources (wake, then posts, input and runtime in a rotating order so a
flood of posts cannot starve input, then a due frame), the task registration,
a second pass to close the race with a concurrent post, then arming the
watcher. `next_event()` and `Events` wrap it, so any executor works; the
`futures` feature only adds the `Stream` impl. `AsyncSession` (feature
`tokio`) owns the session, enables its waker and spawns tasks with a cloned
waker. The session stays `!Send`, so the UI loop runs in the main task
(`#[tokio::main]`, `block_on` or a `LocalSet`). Dropping a pending
`next_event` loses nothing, so it composes with `select!` and timeouts.

## C ABI and bindings

The session registry is thread-local, so a cross-thread call cannot reach a
session through its handle. `termite_waker` (owner thread) stores a clone of
the session's `Waker` in a global map under a waker id (the session handle)
and the any-thread `termite_wake` and `termite_post` look it up; closing the
session removes it, after which the id reports `TERMITE_INVALID_HANDLE`. An
id instead of a pointer keeps a late wake memory-safe. `termite_wait_handle`
returns the descriptor or `HANDLE` as `intptr_t`; `termite_next_deadline_ms`
rounds up so a loop that sleeps that long finds the deadline due, and writes
-1 when nothing is scheduled. The 63-bit capability mask is full and adding a
feature name would change the `feature_capabilities` replies, so the new
calls report themselves through `termite_event_loop_features` and the ABI
version instead.

Python wraps the calls with ctypes, which releases the GIL so another thread
can wake a blocked `poll`. Go's `Waker` bypasses the session's request
channel because the owner goroutine may be blocked in `Poll`.
