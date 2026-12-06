## 1. Core event loop

- [x] 1.1 Add the shared loop state, `Waker` (wake, post), `poll_posted` and the closed-session rejection. [Event loop](../../../../crates/termite/src/event_loop.rs)
- [x] 1.2 Make blocking headless and live polls interruptible once wakeups are enabled, with the Unix resize pipe and the Windows console wait. [Terminal](../../../../crates/termite/src/terminal.rs) · [Session](../../../../crates/termite/src/lib.rs)
- [x] 1.3 Wake the loop when a worker thread finishes. [Scheduler](../../../../crates/termite/src/scheduler.rs)
- [x] 1.4 Add `next_deadline` over timers, animation frames, toasts, tooltips and live refreshes. [Event loop](../../../../crates/termite/src/event_loop.rs)
- [x] 1.5 Add the level-triggered readiness handle (self-pipe, Windows event) and the live watcher thread. [Event loop](../../../../crates/termite/src/event_loop.rs)

## 2. Async

- [x] 2.1 Add `poll_next_event`, `next_event`, `Events` and `SessionEvent`, and the `futures` feature's `Stream`. [Event loop](../../../../crates/termite/src/event_loop.rs)
- [x] 2.2 Add the `tokio` feature with `AsyncSession` and task spawning. [Tokio session](../../../../crates/termite/src/tokio_session.rs)
- [x] 2.3 Add the `async_dashboard` example with simulated network fetches and a live chart. [Example](../../../../crates/termite/examples/async_dashboard.rs)

## 3. Protocol and bindings

- [x] 3.1 Add the `post`, `poll_posted`, `wake` and `next_deadline` operations. [Document](../../../../crates/termite/src/document.rs)
- [x] 3.2 Add the ABI 1.136 calls, the queue-full status and the feature query, and update the C header. [FFI](../../../../crates/termite-ffi/src/lib.rs) · [Header](../../../../crates/termite-ffi/include/termite.h)
- [x] 3.3 Wrap the calls in C++, Python, Go and Lua. [C++](../../../../bindings/cpp/termite.hpp) · [Python](../../../../bindings/python/termite_tui/__init__.py) · [Go](../../../../bindings/go/eventloop.go) · [Lua](../../../../bindings/lua/termite.c)

## 4. Verification

- [x] 4.1 Rust tests: multi-thread post stress, interrupted polls, worker wakes, deadlines, Unix and Windows readiness, `next_event` and fairness. [Event loop tests](../../../../crates/termite/tests/event_loop.rs)
- [x] 4.2 Tokio stream tests with spawned and blocking tasks on both runtime flavors. [Tokio tests](../../../../crates/termite/tests/tokio_events.rs)
- [x] 4.3 FFI tests and a C test that wakes a blocking `termite_poll` from a POSIX or Win32 thread. [FFI](../../../../crates/termite-ffi/src/lib.rs) · [C test](../../../../tests/c/wake_poll.c)
- [x] 4.4 Python and Go tests that wake and post from threads and goroutines. [Python](../../../../tests/python/test_event_loop.py) · [Go](../../../../bindings/go/termitetest/event_loop_test.go)
- [x] 4.5 Shared `event-loop` replay fixture. [Fixture](../../../../tests/fixtures/event-loop.ndjson)
- [x] 4.6 PTY probe for live wakes, posts, resizes and the readiness handle (also in the Windows pseudoconsole), and a PTY check of the async dashboard. [Probe](../../../../crates/termite/src/terminal.rs) · [Transport](../../../../tests/verify_transport.py)

## 5. Documentation

- [x] 5.1 Write the async and event-loop guide and document the protocol operations and ABI calls. [Guide](../../../../docs/async.md) · [Protocol](../../../../docs/dashboard-protocol.md)
- [x] 5.2 Update the support matrix, README, changelog and CI. [Support matrix](../../../../docs/support-matrix.md)
