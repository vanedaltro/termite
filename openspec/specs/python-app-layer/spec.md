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
