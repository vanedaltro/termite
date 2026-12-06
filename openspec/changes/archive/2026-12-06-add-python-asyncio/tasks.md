## 1. Loop and pump

- [x] 1.1 Add wakeups, the wait handle, deadlines and `loop_timeout()` to the event drivers. [_driver.py](../../../../bindings/python/termite_tui/app/_driver.py)
- [x] 1.2 Watch the wait handle with `add_reader` on Unix and a `WaitForSingleObject` helper thread on Windows, re-armed after each pass. [_readiness.py](../../../../bindings/python/termite_tui/app/_readiness.py)
- [x] 1.3 Add `run()` on asyncio, `run_async()`, `run_sync()`, the service pass, idle waiters and async shutdown. [_app.py](../../../../bindings/python/termite_tui/app/_app.py)
- [x] 1.4 Await `async def` handlers in order: the pending FIFO, resumable message delivery, held-back draining, repaint while awaiting, and errors that end the app and re-raise.
- [x] 1.5 Add blocking `call_from_thread()` over the session waker and `push_screen_wait()` with the in-handler guard.

## 2. Workers

- [x] 2.1 Add `Worker`, `WorkerState`, `Worker.StateChanged`, `Worker.Progress`, `WorkerManager`, `get_current_worker()` and the worker errors. [_worker.py](../../../../bindings/python/termite_tui/app/_worker.py)
- [x] 2.2 Add `@work` (typed with `ParamSpec` under `TYPE_CHECKING`) and `run_worker()` with `exclusive`, groups, `thread` and `exit_on_error`. [_widget.py](../../../../bindings/python/termite_tui/app/_widget.py)
- [x] 2.3 Cancel workers on unmount and on exit.

## 3. Testing, typing and examples

- [x] 3.1 Add `run_test()` and the async `Pilot`. [_pilot.py](../../../../bindings/python/termite_tui/app/_pilot.py)
- [x] 3.2 Type `termite_tui/__init__.py`, `testing.py`, `capture.py` and `authoring.py`; run `mypy --strict` over the whole package, the examples and the async tests. [mypy.ini](../../../../bindings/python/mypy.ini)
- [x] 3.3 Add `examples/python/app_weather.py` and `examples/python/app_progress.py`.
- [x] 3.4 Check the wheel's file list and run an async app from the installed wheel. [verify_python_wheel.sh](../../../../tests/verify_python_wheel.sh)

## 4. Verification

- [x] 4.1 Handler ordering, bubbling and `stop()` after `await`, async `on_mount`, actions and watchers, handler exceptions. [test_app_async.py](../../../../tests/python/test_app_async.py)
- [x] 4.2 Worker lifecycle, exclusive and group cancellation, unmount and exit cancellation, worker exceptions, thread workers waking an idle loop with both watchers.
- [x] 4.3 `push_screen_wait`, the run_test pilot, timers under the manual clock, `run()` and `run_async()` inside a running loop, and the two examples.
- [x] 4.4 Run the asyncio tests on the Windows CI job (Python 3.9 and 3.13) and the weather app in a PTY on Linux and macOS. [foundation.yml](../../../../.github/workflows/foundation.yml) · [verify_transport.py](../../../../tests/verify_transport.py)
- [x] 4.5 Document the loop, workers, `push_screen_wait` and `run_test`. [python-apps.md](../../../../docs/python-apps.md) · [async.md](../../../../docs/async.md)
