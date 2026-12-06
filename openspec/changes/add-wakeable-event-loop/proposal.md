# Add a wakeable event loop, thread-safe posting and a tokio feature

## Why

Milestone 8 puts Termite under asyncio, Tokio and goroutines. Today a
session can only be driven by a thread that blocks in `poll` with a fixed
timeout: no other thread can end that wait, results from background work
have no way back into the loop except owner-thread polling, and an external
event loop has nothing to wait on and no idea how long it may sleep. The
asyncio driver of the Python application layer, a Tokio dashboard and Go
channels all need the same three primitives from the core and the C ABI: a
cross-thread wakeup, a thread-safe message post, and an OS readiness handle
with a deadline.

## What Changes

- Add `Session::waker()` returning a `Waker` (`Send + Sync`, cheap to clone)
  whose `wake()` ends a blocking `poll` or `poll_interaction` early and whose
  `post(tag, payload)` queues an application message (an opaque `u64` tag and
  optional UTF-8 text) from any thread. Messages from one thread arrive in its
  posting order; the queue holds 65,536 messages of up to 1 MiB each. The
  owner reads them with `Session::poll_posted()`. A finished worker thread
  also ends a blocking poll once wakeups are enabled.
- Add `Session::next_deadline()`: zero while input, a post, a wake or a
  runtime result is pending, otherwise the time until the next timer,
  animation frame (16 ms while motion runs), toast expiry, tooltip reveal or
  live clock repaint. Headless sessions count on their manual clock.
- Add `Session::wait_handle()`, an opt-in OS readiness handle: a self-pipe
  file descriptor on Unix, a manual-reset event `HANDLE` on Windows. It is
  level-triggered (ready while work is pending, re-armed by the idle polls,
  spurious readiness allowed). Live sessions start one helper thread that
  watches the terminal input (`select`, or the console input handle), the
  resize signal and the armed deadline.
- Add the executor-agnostic `Session::next_event()` future and
  `Session::events()` (a `futures_core::Stream` with the new `futures`
  feature) yielding `SessionEvent::{Input, Posted, Runtime, Woken, Frame}`,
  and a `tokio` feature with `AsyncSession` (`spawn`, `spawn_blocking`,
  `waker`, `next_event`, `events`) and the `async_dashboard` example. Both
  features are optional and stay out of the default, alloc-only and
  WebAssembly profiles.
- Scene protocol: `post`, `poll_posted`, `wake` and `next_deadline`
  operations, with a shared `event-loop` replay fixture.
- C ABI 1.NEXT (additive): `termite_waker`, `termite_wake`, `termite_post`
  (any thread), `termite_wait_handle`, `termite_next_deadline_ms` (owner
  thread), `termite_event_loop_features` and the `TERMITE_QUEUE_FULL` status.
  C++ (`termite::Waker`), Python (`Session.waker/wake/post/poll_posted/
  wait_handle/next_deadline`, `Waker`, `Posted`), Go (`Waker`, `PollPosted`,
  `WaitHandle`, `NextDeadline`) and Lua (`session:waker()`, `termite.wake`,
  `termite.post`, ...) wrap them.

Nothing changes until an application asks for a waker, a wait handle or the
event future: existing fixtures replay byte-identically, existing screenshots
are unchanged and the default dependency graph only gains
`signal-hook-registry`, which Crossterm already pulled in on Unix.

## Impact

- Specs: `terminal-runtime`, `language-bindings`.
- Code: `crates/termite/src/event_loop.rs`, `crates/termite/src/tokio_session.rs`,
  hooks in `lib.rs`, `terminal.rs`, `scheduler.rs`, `routing.rs`,
  `document.rs`; `crates/termite-ffi`; `bindings/{cpp,python,go,lua}`.
- Docs: `docs/async.md`, dashboard protocol, support matrix, README, changelog.
