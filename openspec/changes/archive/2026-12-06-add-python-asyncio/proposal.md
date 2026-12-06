# Add asyncio, workers and async app testing to the Python app layer

## Why

The first stage of Milestone 8 gave Python a Textual-style application
layer with a synchronous loop. The roadmap's async track asks for the rest:
an asyncio-native loop, `async def` handlers, `@work` workers with
cancellation, thread workers and progress, `await push_screen_wait()`, and
`App.run_test()` returning a pilot so handlers and workers can be tested
with `await pilot.click("#save")`. The wakeable event loop (ABI 1.136)
already exposes what this needs: a thread-safe waker, `next_deadline` and
an OS wait handle (a pipe on Unix, an event `HANDLE` on Windows).

## What Changes

- `App.run()` becomes `asyncio.run(app.run_async())`. `run_async()` runs on
  the current loop: it watches the session's wait handle with
  `loop.add_reader` on Unix and with a `WaitForSingleObject` helper thread
  on Windows (the default `ProactorEventLoop` has no `add_reader`), sleeps
  until `next_deadline`, and drains input, posted messages and runtime
  events with non-blocking polls. `run_sync()` keeps the synchronous loop.
- Handlers, watchers, actions, `on_mount`, `on_unmount`, timer and screen
  callbacks may be `async def`. The message pump awaits them one at a time
  in order, holding back later messages and the remaining handlers of the
  bubbling message, and repaints while a handler awaits. An exception in a
  handler or worker ends the app and is re-raised from `run()`.
- Workers: `@work` and `run_worker()` start async workers (asyncio tasks)
  and thread workers (`thread=True`). A `Worker` has `state`, `result`,
  `error`, `cancel()`, `wait()` and progress (`update()`, `advance()`), and
  posts `Worker.StateChanged` and `Worker.Progress`. `exclusive=True`
  cancels the node's workers in the same group; workers are cancelled when
  their node unmounts and when the app exits. `get_current_worker()` and
  `app.workers` (cancel by group or node, wait for completion).
- `call_from_thread()` runs a callback on the app's thread and returns its
  result, waking the session through its waker; thread workers report
  through the same path.
- `await push_screen_wait(screen)` returns the dismissed screen's result.
- `async with app.run_test(size=(80, 24)) as pilot` runs the real loop
  headless with a manual clock; the pilot's `press`, `type`, `click`,
  `hover`, `paste`, `resize`, `pause`, `advance`, `wait_for_workers` and
  `exit` wait until the app has handled their effects.
- `mypy --strict` covers the whole `termite_tui` package, the asyncio
  examples and their tests; the wheel check lists `py.typed` and the async
  modules and runs an async app from the installed wheel.
- Examples `app_weather.py` (an exclusive async worker cancelled as you
  type) and `app_progress.py` (a thread worker with progress), a PTY check
  of the weather app, and the asyncio tests on the Windows CI job.

No runtime, protocol, C ABI, reply, fixture or frame changes. The
low-level `Session` API is unchanged; `App.headless()` keeps its synchronous
pilot. `call_from_thread()` now blocks until the callback has run and
raises when called on the app's own thread (it queued silently before).

## Capabilities

### Modified Capabilities

- **python-app-layer** Adds the asyncio loop, async handlers, workers,
  `push_screen_wait` and the async test pilot.

## Impact

- New: `bindings/python/termite_tui/app/_worker.py`, `_pilot.py`,
  `_readiness.py`; `examples/python/app_weather.py`, `app_progress.py`;
  `tests/python/test_app_async.py`.
- Changed: `bindings/python/termite_tui/app/_app.py`, `_driver.py`,
  `_widget.py`, `__init__.py`; type annotations in
  `bindings/python/termite_tui/__init__.py`, `testing.py`, `capture.py`
  and `authoring.py`; `bindings/python/mypy.ini`;
  `tests/verify_transport.py` (`--python-weather`),
  `tests/verify_python_wheel.sh`, the CI workflow; `docs/python-apps.md`,
  `docs/async.md`, `docs/support-matrix.md`, `README.md`, `CHANGELOG.md`,
  `site/build.py`.
