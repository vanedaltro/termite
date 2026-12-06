## ADDED Requirements

### Requirement: Asyncio event loop

`App.run()` SHALL run the app with asyncio, and `App.run_async()` SHALL run it on an already running loop without blocking other tasks. The loop SHALL wait on the session's OS wait handle (with `add_reader` on Unix and a helper thread waiting on the event `HANDLE` on Windows) and sleep until the session's next deadline instead of polling. `App.run_sync()` SHALL keep the synchronous loop.

#### Scenario: Run inside a running loop

- GIVEN a headless app whose async timer callback exits with a result
- AND another task that counts while the app runs
- WHEN a coroutine awaits `run_async(headless=True)`
- THEN it returns the exit result and the other task kept running

#### Scenario: Type into the weather app in a pseudo-terminal

- GIVEN `examples/python/app_weather.py` in a 70 by 12 pseudo-terminal with a one second simulated latency
- WHEN the user types `Lisbon` one key every 50 ms and then presses Ctrl+Q
- THEN the status shows the request for `Lisbon`, the Lisbon weather appears with between one and five cancelled earlier requests, and the process exits with status 0 and restores the terminal

### Requirement: Async handlers in message order

Message handlers, watchers, actions, `on_mount`, `on_unmount`, timer callbacks and screen callbacks SHALL be allowed to be `async def`. The app SHALL await them one at a time in the order they were triggered, holding back later messages and the remaining handlers of a bubbling message until an awaited handler returns. An exception raised by a handler SHALL end the app and be re-raised from `run()`.

#### Scenario: Two queued clicks with an async container handler

- GIVEN a container whose `on_button_pressed` awaits before returning and an app handler for the same message
- WHEN two buttons are clicked in one batch of input
- THEN the handlers run as container A start, container A end, app A, container B start, container B end, app B

#### Scenario: Stop bubbling after an await

- GIVEN the container handler calls `message.stop()` after its `await`
- WHEN a button is clicked
- THEN the app handler does not run

#### Scenario: Surface a handler exception

- GIVEN an async handler that raises `ValueError`
- WHEN it runs under `run()` or `run_test()`
- THEN the app exits with return code 1 and the `ValueError` is re-raised

### Requirement: Workers

`@work` and `run_worker()` SHALL start async workers as asyncio tasks and, with `thread=True`, thread workers. Each SHALL return a `Worker` whose state moves from pending to running and ends as success (with a result), error (with the exception) or cancelled, posting `Worker.StateChanged` to the node that started it for each change. `Worker.update()` SHALL post `Worker.Progress`, and a failing worker SHALL end the app unless `exit_on_error=False`.

#### Scenario: Follow a worker's lifecycle

- GIVEN an async worker that waits for an event and then updates a label
- WHEN it starts and the event is set
- THEN its state is running, then success with its result, the app received `StateChanged` for running and success, and the label shows the update

#### Scenario: Keep running after a tolerated failure

- GIVEN a worker started with `exit_on_error=False` that raises `KeyError`
- WHEN it finishes
- THEN its state is error, `worker.error` is the `KeyError`, `wait()` raises `WorkerFailed`, and the app keeps running

### Requirement: Worker cancellation

`Worker.cancel()` SHALL cancel a worker, `exclusive=True` SHALL cancel the node's other workers in the same group before starting, and workers SHALL be cancelled when their node unmounts and when the app exits.

#### Scenario: Replace a search with an exclusive worker

- GIVEN an exclusive async worker method in group `search`
- WHEN it is called three times in a row
- THEN the first two workers are cancelled, the third succeeds with its result, and waiting on a cancelled worker raises `WorkerCancelled`

#### Scenario: Cancel a widget's worker on unmount

- GIVEN a widget whose worker loops forever
- WHEN the widget is removed
- THEN its worker's state is cancelled

### Requirement: Thread workers return through the session waker

A thread worker's result, error and progress, and every `call_from_thread()` callback, SHALL run on the app's thread. `call_from_thread()` SHALL wake the session through its thread-safe waker, block until the callback has run and return its result, and SHALL raise `RuntimeError` when called on the app's thread.

#### Scenario: Wake an idle loop from a thread

- GIVEN a thread worker that waits until the app's loop is idle, then reports progress five times and updates a label through `call_from_thread`
- WHEN it runs with the `add_reader` watcher and again with the helper-thread watcher
- THEN the loop wakes through the wait handle, the label shows the result, five progress messages arrive in order, and the worker succeeds

### Requirement: Awaiting a screen result

`await App.push_screen_wait(screen)` SHALL push the screen and return the result it is dismissed with (`None` when Escape dismisses a modal). Awaiting it inside a handler that the message pump awaits SHALL raise `RuntimeError` instead of deadlocking.

#### Scenario: Confirm from a worker

- GIVEN a worker that awaits `push_screen_wait(Confirm())`
- WHEN the user clicks Yes
- THEN the worker receives `"yes"` and the modal is gone

### Requirement: Async test pilot

`async with App.run_test(size=(columns, rows)) as pilot` SHALL run the app's asyncio loop headless and yield a pilot whose `press`, `type`, `click`, `hover`, `paste`, `resize`, `pause`, `advance` and `wait_for_workers` return after the app has handled their effects. The session clock SHALL move only through `advance`, leaving the block SHALL exit the app and re-raise any exception a handler or worker raised, and the pilot SHALL work from plain asyncio without a test framework.

#### Scenario: Drive a counter and its timer

- GIVEN a counter app with a 0.5 second async interval
- WHEN the pilot presses `+` twice, clicks `#inc` and `#dec`, pauses 0.6 real seconds and advances the clock by 0.5 seconds three times
- THEN the count is 2, the timer did not fire during the real-time pause, and it fired three times after the advances

### Requirement: Typed package

The whole `termite_tui` package SHALL pass `mypy --strict` for Python 3.9, ship `py.typed` in the wheel, and type `@work` so that calling a decorated method returns a `Worker` of the method's result type.

#### Scenario: Check the installed wheel

- GIVEN the built wheel installed in a fresh environment
- WHEN the wheel check lists its files and runs an app with an async handler, an exclusive worker and `run_test`
- THEN `py.typed` and the asyncio modules are present and the app works
