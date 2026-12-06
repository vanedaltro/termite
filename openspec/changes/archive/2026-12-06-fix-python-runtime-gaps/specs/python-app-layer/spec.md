## MODIFIED Requirements

### Requirement: Async handlers in message order

Message handlers, watchers, actions, `on_mount`, `on_unmount`, timer callbacks and screen callbacks SHALL be allowed to be `async def`. Each node (the app, every screen and every widget) SHALL have its own message pump that awaits the node's handlers one at a time in the order they were triggered, holding back the node's later messages, actions, timer ticks and `call_later` callbacks and the remaining handlers of a bubbling message until an awaited handler returns. An awaiting handler SHALL NOT hold back other nodes, input, timers or repaints. A timer that falls due while its node is busy SHALL run once when the node is free. Removing a widget SHALL cancel its running handler and drop its held-back work. An exception raised by a handler SHALL end the app and be re-raised from `run()`.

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

#### Scenario: One widget's awaiting handler does not hold back another

- GIVEN two widgets whose async message handlers log their start and end, the first awaiting an event the test controls, and interval timers on the app and both widgets
- WHEN the first widget receives notes 1 and 2, the second widget receives notes 1 and 2, a bound key is pressed and the clock advances by three intervals while the first handler waits
- THEN the second widget handles both notes in order and repaints a label, the key's action runs, the app's and the second widget's timers fire three times each, and the first widget has only started note 1
- AND after the event is set the first widget logs note 1 end, note 2 start, note 2 end and then one timer tick

#### Scenario: Unmounting cancels an awaiting handler

- GIVEN a widget whose async handler awaits and a second note queued for it
- WHEN the widget is removed
- THEN its handler sees `asyncio.CancelledError`, the queued note never runs, the pilot reaches idle and other widgets keep handling messages

### Requirement: Stylesheets for Python widgets

An app SHALL style its widgets with Termite stylesheet rules from `CSS`, `CSS_PATH` and each widget class's `DEFAULT_CSS`. A type selector that names a Python widget class SHALL match instances of that class and its subclasses, `add_class`, `remove_class` and `toggle_class` SHALL restyle a mounted widget, and a stylesheet error SHALL report its source, line and column. An app without `THEME` SHALL register its default colour tokens as fallback tokens, so that a later theme switch replaces every one of them.

#### Scenario: Style a widget by its Python class

- GIVEN `CSS = "Card Label { color: #ff0000; }"` and a `Card` widget that composes a `Label`
- WHEN the app draws
- THEN the label's cells are red

#### Scenario: Reload a watched stylesheet file

- GIVEN an app with `CSS_PATH` started with `watch_css=True`
- WHEN the file changes on disk
- THEN the app resends the stylesheet and the frame uses the new rules
- AND a broken edit keeps the previous rules and shows an error notification

#### Scenario: Toggle dark without a theme

- GIVEN an app without `THEME` whose labels use `$panel`, `$boost`, `$surface` and `$accent`
- WHEN `toggle_dark` runs
- THEN `inspect_cell` reports the light palette's panel, boost, surface and accent colours and `theme_state` reports the light tokens
- AND toggling again restores the default dark colours

## ADDED Requirements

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
