# python-app-layer Specification

## Purpose
Give Python developers an idiomatic, typed application layer (apps, screens, widgets, reactive state, messages, bindings, CSS and timers) that drives the Termite scene protocol with minimal keyed updates.

## Requirements

### Requirement: Composed widget trees

The Python package SHALL provide `termite_tui.app` with `App`, `Screen`, `ModalScreen`, `Widget` and `ComposeResult`, and `termite_tui.widgets` with widgets that each render onto an existing scene-protocol node kind. `compose()` SHALL yield widgets, containers SHALL work as context managers inside `compose()`, widgets SHALL be addressed by string ids and classes, and the integer node keys SHALL be allocated internally and stay stable while a widget is mounted.

#### Scenario: Compose a tree into scene JSON

- GIVEN an app whose `compose()` yields a `Vertical` with a `Label` and a `Horizontal` holding two `Button`s, then a `Footer`
- WHEN the app starts headless
- THEN the submitted root is a `column` whose children are a `column`, a `row` with two `button` nodes, and a `footer`
- AND every node carries its string id, its classes and the names of its Python widget classes, with unique integer keys

#### Scenario: Keep keys across re-renders

- GIVEN a mounted button
- WHEN a class is added to it
- THEN the scene is resubmitted once and the button keeps its key

#### Scenario: Query widgets with simple selectors

- GIVEN a mounted tree
- WHEN the app queries `#id`, `.class`, a widget type name or class, a descendant or a child selector
- THEN it returns the matching widgets in tree order
- AND `query_one` raises `NoMatches` when nothing matches and `WrongType` for an unexpected type

### Requirement: Stylesheets for Python widgets

An app SHALL style its widgets with Termite stylesheet rules from `CSS`, `CSS_PATH` and each widget class's `DEFAULT_CSS`. A type selector that names a Python widget class SHALL match instances of that class and its subclasses, `add_class`, `remove_class` and `toggle_class` SHALL restyle a mounted widget, and a stylesheet error SHALL report its source, line and column.

#### Scenario: Style a widget by its Python class

- GIVEN `CSS = "Card Label { color: #ff0000; }"` and a `Card` widget that composes a `Label`
- WHEN the app draws
- THEN the label's cells are red

#### Scenario: Reload a watched stylesheet file

- GIVEN an app with `CSS_PATH` started with `watch_css=True`
- WHEN the file changes on disk
- THEN the app resends the stylesheet and the frame uses the new rules
- AND a broken edit keeps the previous rules and shows an error notification

### Requirement: Default tokens follow theme switches

An app without `THEME` SHALL register its default colour tokens as fallback tokens, so that a later theme switch replaces every one of them.

#### Scenario: Toggle dark without a theme

- GIVEN an app without `THEME` whose labels use `$panel`, `$boost`, `$surface` and `$accent`
- WHEN `toggle_dark` runs
- THEN `inspect_cell` reports the light palette's panel, boost, surface and accent colours and `theme_state` reports the light tokens
- AND toggling again restores the default dark colours

### Requirement: Reactive attributes

`reactive` and `var` attributes SHALL run `validate_<name>` before storing a value, then `watch_<name>` with the new value or the old and new values, and SHALL refresh `compute_<name>` values. `init` watchers SHALL run once at mount, and an unchanged value SHALL run no watcher.

#### Scenario: Validate and compute

- GIVEN a reactive with `validate_target` clamping to 30 and a computed `label`
- WHEN the app assigns 45
- THEN the stored value is 30, `watch_target` receives the old and new values and `watch_label` receives the new computed text

### Requirement: Minimal keyed updates

A change that only alters a mounted widget's text, border title, border subtitle or tooltip SHALL reach the runtime as one keyed `update` batch per loop step without resubmitting the scene. Other changes SHALL resubmit the keyed scene once per loop step, and `recompose=True` SHALL rebuild a widget's children while children with the same type and id keep their keys.

#### Scenario: Update a label without resubmitting

- GIVEN a mounted widget whose `render()` depends on a reactive and a mounted label
- WHEN the reactive changes twice and the label is updated before the next flush
- THEN the app sends exactly one `update` request with both keyed text changes and no `submit`

#### Scenario: Recompose with stable keys

- GIVEN a widget whose recomposing reactive lists the buttons `a` and `b`
- WHEN the reactive becomes `a` and `c`
- THEN the scene is resubmitted once, button `a` keeps its key and button `c` gets a new one

### Requirement: Typed widget messages

Every widget outcome the runtime reports SHALL be posted as a typed `Message` subclass named after its widget, such as `Button.Pressed`, `Input.Changed`, `Input.Submitted`, `Checkbox.Changed`, `ListView.Selected`, `DataTable.RowSelected`, `Tree.NodeSelected`, `TabbedContent.TabActivated` and `Chart.CursorMoved`, and its handler name SHALL be `on_<widget>_<message>` in snake case.

#### Scenario: Turn runtime outcomes into messages

- GIVEN a focused `Input`
- WHEN the user types two characters and presses Enter
- THEN the app receives two `Input.Changed` messages with the growing value and one `Input.Submitted`

### Requirement: Message bubbling

A message SHALL be handled by the posting widget, then each ancestor, the screen and the app, by `@on(MessageType, selector)` handlers whose selector matches the message's control and by its naming-convention handler. `stop()` SHALL end bubbling and `prevent_default()` SHALL suppress the posting widget's default reaction.

#### Scenario: Bubble with selectors

- GIVEN a toolbar container with a pressed-button handler, and app handlers for `#save`, `.primary` and `Toolbar > Button`
- WHEN the `#save` button is clicked
- THEN the toolbar handler runs, then the matching app handlers in definition order, then `on_button_pressed`
- AND when the toolbar handler calls `stop()` for another button, no app handler runs

#### Scenario: Prevent a default reaction

- GIVEN a button whose `action` deletes an item and an app handler that calls `prevent_default()`
- WHEN the button is pressed
- THEN the action does not run

### Requirement: Key bindings and actions

`BINDINGS` on the app, a screen or a widget SHALL be registered with the runtime in the matching scope and run `action_<name>` methods, shown bindings SHALL appear in the `Footer`, and `run_action` SHALL run action strings with an optional `app.` or `screen.` namespace and literal arguments. While a text control has focus, printable unmodified app and screen bindings SHALL let the control receive the key.

#### Scenario: Run an action from a key

- GIVEN `BINDINGS = [Binding("r", "set_color('red')", "Red")]`
- WHEN the user presses `r`
- THEN `action_set_color("red")` runs and the footer lists `r Red`

#### Scenario: Type a bound character into a field

- GIVEN an app that binds `q` to quit and a focused `Input`
- WHEN the user types `q`
- THEN the field receives the character and the app keeps running

### Requirement: Command palette

Apps SHALL offer a command palette that lists the shown, described bindings and further commands from `get_commands()`, searches them with the runtime's fuzzy command query, and runs the chosen command's action through `invoke_command`.

#### Scenario: Choose a command from the palette

- GIVEN a running app with described bindings
- WHEN the user presses Ctrl+P, types part of a command and presses Enter
- THEN the palette closes and the command's action runs

### Requirement: Screens, modals and timers

Apps SHALL push and pop screens on the runtime's screen stack, pass the popped result to the `push_screen` callback, draw a `ModalScreen` over the suspended screen, and call the callback with `None` when Escape dismisses a modal. `set_interval` and `set_timer` SHALL schedule callbacks on the session clock and support stop, pause and resume, and `notify()` SHALL show a managed notification.

#### Scenario: Return a modal result

- GIVEN a pushed modal screen with a callback
- WHEN its button dismisses it with `True`
- THEN the callback receives `True` and the runtime's screen stack holds only the base screen

#### Scenario: Fire timers with the headless clock

- GIVEN a widget with a 0.5 second interval and a limited 0.25 second interval of two calls
- WHEN a test advances the session clock
- THEN each callback runs once per elapsed interval, the limited timer stops after two calls, and a paused timer does not fire

### Requirement: Running and testing apps

`App.run(headless=False, size=None)` SHALL own the event loop until `exit(result)` and return the result, on a live terminal or headless. `App.headless(size)` SHALL mount the app for tests and yield a pilot whose inputs run the app's handlers. The application layer SHALL be typed, ship a `py.typed` marker in the wheel, and pass `mypy --strict`.

#### Scenario: Run the counter in a pseudo-terminal

- GIVEN `examples/python/app_counter.py` in a 40 by 12 pseudo-terminal
- WHEN the user presses `+` twice and then `q`
- THEN the label shows 1 and then 2, the second press repaints only the changed cell, and the process exits with status 0 and restores the terminal

#### Scenario: Match the hand-written to-do app

- GIVEN `examples/python/app_todo.py` and `examples/python/todo.py` at 64 by 18 cells
- WHEN both replay the same scripted input
- THEN every frame is identical cell for cell
- AND the frames match the Rust tutorial's stored snapshots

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

Message handlers, watchers, actions, `on_mount`, `on_unmount`, timer callbacks and screen callbacks SHALL be allowed to be `async def`. Each node (the app, every screen and every widget) SHALL have its own message pump that awaits the node's handlers one at a time in trigger order, holding back the node's later work and the remaining handlers of a bubbling message until an awaited handler returns. A handler's exception SHALL end the app and be re-raised from `run()`.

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

### Requirement: Concurrent message pumps

A node's held-back work SHALL include its later messages, actions, timer ticks and `call_later` callbacks, and an awaiting handler SHALL NOT hold back other nodes, input, timers or repaints. A timer that falls due while its node is busy SHALL run once when the node is free. Removing a widget SHALL cancel its running handler and drop its held-back work.

#### Scenario: One widget's awaiting handler does not hold back another

- GIVEN two widgets whose async message handlers log their start and end, the first awaiting an event the test controls, and interval timers on the app and both widgets
- WHEN the first widget receives notes 1 and 2, the second widget receives notes 1 and 2, a bound key is pressed and the clock advances by three intervals while the first handler waits
- THEN the second widget handles both notes in order and repaints a label, the key's action runs, the app's and the second widget's timers fire three times each, and the first widget has only started note 1
- AND after the event is set the first widget logs note 1 end, note 2 start, note 2 end and then one timer tick

#### Scenario: Unmounting cancels an awaiting handler

- GIVEN a widget whose async handler awaits and a second note queued for it
- WHEN the widget is removed
- THEN its handler sees `asyncio.CancelledError`, the queued note never runs, the pilot reaches idle and other widgets keep handling messages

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

### Requirement: Markdown viewer widget

`termite_tui.widgets.MarkdownViewer` SHALL render a `markdown_viewer` node that scrolls its document, SHALL list the document's headings as `(level, title)` pairs, SHALL bring a heading into view with `scroll_to_heading(index)`, and SHALL post `MarkdownViewer.LinkClicked` with the link target when a link is activated.

#### Scenario: Jump from a table of contents and follow a link

- GIVEN `examples/python/app_markdown_browser.py` at 90 by 18 cells on `tests/python/markdown_docs`
- WHEN the user opens `README.md`, selects `Usage` in the table of contents, returns to the top of the document and activates its first link
- THEN the document scrolls to `Usage`, then the worker loads `guides/setup.md`, and Back returns to `README.md`

### Requirement: Proof apps match scene-protocol versions

The application-layer counter and to-do list SHALL draw the same frames, symbols and styles, as their hand-written scene-protocol versions for the same input, and the stopwatch and Markdown browser examples SHALL match stored snapshots at fixed sizes.

#### Scenario: Replay the counter through both versions

- GIVEN `examples/python/app_counter.py` and `examples/python/counter_scene.py` at 40 by 6 cells
- WHEN the same script of `+` presses, Tab and button clicks is replayed through each
- THEN every frame is identical and both counts are 2

#### Scenario: Run a stopwatch on a controlled clock

- GIVEN `examples/python/app_stopwatch.py` at 64 by 24 cells with a fake clock
- WHEN the first stopwatch is started and the clock moves 3.25 seconds
- THEN its display reads `00:00:03.25` and the frame matches `stopwatch_running.snap`

### Requirement: Pilot condition waits

The async pilot SHALL offer `wait_until(predicate, timeout=...)`, which lets the app run until the predicate is true and raises `TimeoutError` after the timeout, re-raising any exception that ended the app, so tests can wait for asynchronous work without fixed sleeps, also while a handler deliberately waits.

#### Scenario: Wait for a worker without sleeping

- GIVEN a widget that starts a polling worker on mount
- WHEN the test calls `await pilot.wait_until(lambda: worker.is_running)`
- THEN it returns as soon as the worker runs, and removing the widget cancels the worker

#### Scenario: Wait for a cancelled thread worker

- GIVEN the progress example cancelling its thread worker
- WHEN the test waits until the screen shows `Cancelled` with a 30 second timeout
- THEN the wait returns once the cancellation is painted, with the bar between empty and full
