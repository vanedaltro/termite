# Python applications

`termite_tui.app` and `termite_tui.widgets` are an idiomatic application
layer for Python, in the style of Textual. You subclass `App`, yield widgets
from `compose()`, style them with Termite stylesheets, react to typed
messages and call `run()`. The layer is pure Python on top of
`Session.runtime()` and the [scene protocol](dashboard-protocol.md), so it
draws exactly what the runtime draws for every other language. The
low-level `Session` API is unchanged and remains available.

This first stage runs a synchronous event loop. An asyncio loop, `@work`
workers, `run_test()` and `await push_screen_wait()` are planned for the
next stage of [Milestone 8](../openspec/roadmap.md).

## A first app

```python
from termite_tui.app import App, ComposeResult, on, reactive
from termite_tui.widgets import Button, Footer, Horizontal, Label, Vertical


class Counter(App):
    CSS = "#value { color: $accent; }"
    BINDINGS = [("q", "quit", "Quit"), ("+", "increment", "Add")]
    count = reactive(0)

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Label("0", id="value")
            with Horizontal():
                yield Button("-", id="dec")
                yield Button("+", id="inc")
        yield Footer()

    def watch_count(self, value: int) -> None:
        self.query_one("#value", Label).update(str(value))

    @on(Button.Pressed, "#inc")
    def action_increment(self) -> None:
        self.count += 1

    @on(Button.Pressed, "#dec")
    def decrement(self) -> None:
        self.count -= 1


if __name__ == "__main__":
    Counter().run()
```

This is [`examples/python/app_counter.py`](../examples/python/app_counter.py).
Run it from the repository root after building the library:

```sh
cargo build --locked -p termite-tui-ffi
TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
    python3 examples/python/app_counter.py
```

An installed wheel (`pip install termite-tui`) bundles the library, so the
environment variables are not needed. The package supports Python 3.9 and
later and ships a `py.typed` marker; the layer passes `mypy --strict`.

`App.run(headless=False, size=None)` takes over the terminal (fullscreen,
with mouse and paste reporting), runs until `exit(result)` and returns
`result`. `run(headless=True, size=(80, 24))` runs off-screen with the
session clock following real time, which suits scripted runs. Ctrl+C
quits, and Escape quits on the base screen and goes back on a pushed one.

## Compose widgets

`compose()` yields widgets. Containers are context managers, so widgets
yielded inside `with Vertical():` become its children. Containers also
take children as arguments: `Horizontal(Button("A"), Button("B"))`.

Widgets take `id`, `classes` (space-separated) and `name` arguments. Ids
and classes are strings; the integer node keys the runtime uses are
allocated internally and stay the same while a widget is mounted, so
re-rendering keeps focus, cursors, scroll offsets and field contents.

Write your own widget by subclassing `Widget` and composing others, or by
implementing `render()` to return a line of text:

```python
class Status(Widget):
    level = reactive(0)

    def render(self) -> str:
        return "#" * self.level
```

Add and remove widgets while the app runs with `mount()`, `remove()` and
`remove_children()`. Find them with `query()` and `query_one()`, which take
`#id`, `.class`, a widget type name or class, compounds such as
`Button#save.primary`, descendant (`#form Button`) and child
(`Toolbar > Button`) selectors, and comma-separated lists.
`query_one(selector, Label)` also checks the type; it raises `NoMatches` or
`WrongType`.

### Widgets and their scene nodes

| Widget | Scene node | Messages |
| --- | --- | --- |
| `Label`, `Static` | `label` | |
| `Button` | `button` | `Button.Pressed` |
| `Input` | `editor` in `field` mode | `Input.Changed`, `Input.Submitted` |
| `TextArea` (`Editor`) | `editor` in `document` mode | `TextArea.Changed` |
| `Checkbox`, `Switch` | `choice` (`checkbox`, `switch`) | `Checkbox.Changed`, `Switch.Changed` |
| `RadioSet` | `choice` (`radio`) | `RadioSet.Changed` |
| `Select` | `choice` (`select`) | `Select.Changed` |
| `ListView` | `choice` (`list`) | `ListView.Highlighted`, `ListView.Selected` |
| `DataTable` | `table` | `DataTable.RowHighlighted`, `RowSelected`, `CellSelected`, `HeaderSelected` |
| `Tree` | `tree` | `Tree.NodeHighlighted`, `NodeSelected`, `NodeExpanded`, `NodeCollapsed` |
| `Markdown` | `markdown` | |
| `Log` | `log` | |
| `ProgressBar` | `progress_bar` | |
| `Sparkline` | `sparkline` | |
| `Chart` | `chart` with a presentation | `Chart.CursorMoved`, `Chart.ViewChanged` (with `interactive=True`) |
| `BarChart`, `Histogram`, `Heatmap` | `bar_chart`, `histogram`, `heatmap` | |
| `BigText`, `Digits` | `big_text`, `digits` | |
| `Rule`, `Placeholder`, `LoadingIndicator` | `rule`, `placeholder`, `loading_indicator` | |
| `Header`, `Footer` | `header`, `footer` (docked top and bottom) | |
| `TabbedContent` with `TabPane`, `Tabs` | `panes` in `tabs` mode | `TabbedContent.TabActivated`, `Tabs.TabActivated` |
| `Split` | `split` | `Split.Resized` |
| `Container`, `Vertical` | `column` | |
| `Horizontal` | `row` | |
| `Grid`, `VerticalScroll`, `ScrollView`, `HorizontalScroll`, `Center`, `Middle` | `column` or `row` with default CSS | |

Assigning a value to a mounted control (`input.value = ""`,
`checkbox.value = True`, `list_view.set_items(...)`) remounts that one
control, because the runtime keeps a mounted control's own value across
re-renders; focus moves back to it.

## Style with CSS

`CSS` holds Termite stylesheet rules and `CSS_PATH` names one or more files,
relative to the module that defines the app. Each widget class can carry
`DEFAULT_CSS`; screens can carry `CSS`. Rules come in that order, so the
app's rules override the defaults at equal specificity. The
[stylesheet reference](dashboard-protocol.md#send-a-request) lists the
properties, selectors, nesting and `$variables`.

Type selectors may name Python widget classes, including your own:
`Input { width: 1fr; }` or `TodoItem:focus { ... }`. Every node carries the
names of its widget classes as stylesheet classes and the app rewrites such
type selectors into class selectors. Lowercase names keep their runtime
meaning (`editor`, `choice`, ...).

`add_class()`, `remove_class()`, `toggle_class()` and `set_class()` restyle
a mounted widget, and `widget.display = False` hides it with
`display: none` while keeping its state.

Without a `THEME`, the app registers the dark palette's `$accent`,
`$primary`, `$secondary`, `$foreground`, `$background`, `$surface`,
`$panel`, `$boost`, `$success`, `$warning`, `$error` and `$muted` colors as
stylesheet tokens. Set `THEME = "dark"` or `"light"` to use a full theme.

A stylesheet error raises `StylesheetError` at startup with the source
(`App.CSS`, a file, or `Widget.DEFAULT_CSS`), line and column. Start the
app with `App(watch_css=True)` to reload `CSS_PATH` files when they change;
a broken edit keeps the previous rules and shows an error notification.

## Reactive attributes

`reactive(default)` declares an attribute that updates the interface.
Assigning it:

1. calls `validate_<name>(value)` and stores its result;
2. if the value changed, calls `watch_<name>(new)` or `watch_<name>(old, new)`;
3. recomputes `compute_<name>()` values of the same object and calls their
   watchers when they change;
4. repaints the widget, or rebuilds its children from `compose()` with
   `reactive(..., recompose=True)`.

`var(default)` behaves the same but never repaints. A callable default is a
factory (`reactive(list)`). Watchers run once at mount with the initial value
unless `init=False`.

Repaints are minimal. When a change only alters a label's or button's text,
or a border title, border subtitle or tooltip, the app sends one keyed
`update` request for everything that changed in that loop step. Other
changes resubmit the keyed scene once. `Log.write_line`, `BigText.update`,
`Digits.update`, `Chart.append` and `TabbedContent.active` use their own
protocol requests. Recomposition hands the new children the keys of old
children with the same type and id, so their runtime state survives.

## Messages

Each widget outcome arrives as a typed message posted by the widget. A
message is handled by the widget, then each container above it, the screen
and the app. Handle it with a method named after the widget and message,
or with `@on`:

```python
def on_input_submitted(self, message: Input.Submitted) -> None:
    ...

@on(Button.Pressed, "#save")
def save(self) -> None:
    ...

@on(TabbedContent.TabActivated, pane="#settings")
def show_settings(self) -> None:
    ...
```

The `@on` selector matches the message's `control` (the posting widget);
keyword selectors match other widget attributes of the message. Handlers
may take the message or no argument. `message.stop()` ends the bubbling, and
`message.prevent_default()` skips the widget's own reaction (a `Button`
with `action="app.quit"` runs its action unless a handler prevents it).

Define your own messages by subclassing `Message`, usually inside the
widget that posts them: `TodoItem.Toggled` is handled by
`on_todo_item_toggled`. Post them with `self.post_message(...)`.

`on_mount()` runs once a widget is in the runtime's tree and
`on_unmount()` when it leaves. `on_key` receives `Key` messages for key
presses that no binding consumed, `on_focus` and `on_blur` follow keyboard
focus, and the app's `on_resize` receives the new size. `App.focused` is the
focused widget.

## Bindings and actions

`BINDINGS` on the app, a screen or a widget map keys to actions:

```python
BINDINGS = [
    ("q", "quit", "Quit"),
    Binding("ctrl+s", "save", "Save"),
    Binding("r", "set_color('red')", "Red", show=False),
    Binding("f1,question_mark", "app.push_screen('help')", "Help"),
]
```

An action string names an `action_<name>` method with optional literal
arguments and an optional `app.`, `screen.` or `focused.` namespace;
without one it runs on the node that declared the binding or its nearest
ancestor that has the method. `run_action("name")` runs one from code.
Built-in app actions include `quit`, `bell`, `push_screen`, `pop_screen`,
`switch_screen`, `toggle_dark`, `notify`, `focus`, `add_class`,
`remove_class`, `toggle_class` and `command_palette`.

Bindings with a description appear in the `Footer` unless `show=False`.
While an `Input` or `TextArea` has focus, printable app and screen bindings
such as `q` let the field receive the character.

Ctrl+P opens the command palette. It searches the shown bindings and the
commands your app returns from `get_commands()` with the runtime's fuzzy
matcher and runs the chosen command. Set `ENABLE_COMMAND_PALETTE = False` to
turn it off or `COMMAND_PALETTE_BINDING` to move it.

## Screens

```python
class Confirm(ModalScreen):
    MODAL_WIDTH = 30          # cells, or a float fraction of the terminal
    MODAL_HEIGHT = 5

    def compose(self) -> ComposeResult:
        yield Label("Delete the file?")
        yield Button("Delete", id="yes")

    def on_button_pressed(self) -> None:
        self.dismiss(True)


self.push_screen(Confirm(), lambda confirmed: ...)
```

`push_screen(screen, callback=None)` shows a screen above the current one;
`pop_screen(result)` or `screen.dismiss(result)` returns to the previous
screen and passes `result` to the callback. A `ModalScreen` draws over the
suspended screen, and Escape dismisses it with `None`. Register screens by
name in `SCREENS = {"settings": Settings}` or with `install_screen()`.
Screen `BINDINGS` apply while the screen is active.

## Timers and notifications

`set_interval(seconds, callback, repeat=0)` and `set_timer(seconds, callback)`
schedule callbacks on the session clock and return a `Timer` with `stop()`,
`pause()`, `resume()` and `reset()`. A widget's timers stop when it
unmounts. `call_later(callback, *args)` runs a callback after the current
message, and `call_from_thread` does the same from another thread.
`notify(message, title=None, severity="information", timeout=None)` shows a
toast; severity is `information`, `warning` or `error`.

## Test apps headless

`App.headless(size)` mounts the app on a headless session and yields a
pilot. Each input runs the app's handlers before returning, and the clock
moves only when the test advances it:

```python
from termite_tui.testing import assert_snapshot

def test_counter():
    app = Counter()
    with app.headless(size=(40, 6)) as pilot:
        pilot.press("+", "+")
        assert app.count == 2
        pilot.click("#dec")
        pilot.advance(1.5)          # seconds on the session clock
        assert_snapshot(pilot, "counter")
```

The pilot also has `type`, `paste`, `resize`, `pause` (handle queued work),
`screen_text`, `snapshot_text` and `call` for raw document requests.
`assert_snapshot` stores the same `.snap` files as Rust and Go; see the
[testing guide](testing.md). Set `app.operation_log = []` before starting
to record every request the app sends.

## How it maps onto the runtime

| Application layer | Scene protocol |
| --- | --- |
| `compose()` and widget classes | `submit` of a keyed tree; later `submit` (active screen) or `replace_screen` |
| Reactive text changes | `update` with `text`, `border_title`, `border_subtitle` or `tooltip` |
| `CSS`, `CSS_PATH`, `DEFAULT_CSS` | `stylesheet`; `token` or `switch_theme` |
| Messages | `poll_interaction`, `poll_widget`, `poll_focus_events` |
| `BINDINGS` | `register_binding`, `set_binding_availability` |
| Command palette | `begin_command_query`, `publish_commands`, `command_matches`, `invoke_command` |
| Screens | `push_screen`, `pop_screen`, `screen_stack`, `poll_navigation` |
| Timers | `timer`, `control_timer`, `cancel_task`, `poll_runtime` |
| `notify()` | `notify` |

The loop asks an `EventDriver` for input: `poll(timeout)` returns one routed
input or `None`, and `wake()` interrupts a wait from any thread.
`TerminalDriver`, `HeadlessDriver` and `ManualDriver` cover terminals,
headless runs and tests; the asyncio stage adds a driver without changing
widgets.

## Compared with the scene protocol

[`examples/python/todo.py`](../examples/python/todo.py) builds the
tutorial's to-do list by hand: integer keys, action numbers, a polling loop
and full resubmissions. [`examples/python/app_todo.py`](../examples/python/app_todo.py)
is the same app on the application layer: a `Task` button with a `done`
reactive and a custom `Toggled` message, `@on` handlers and `mount()` and
`remove()`. Both draw the same frames cell for cell, and match the Rust
tutorial's snapshots, which
[`tests/python/test_app_snapshots.py`](../tests/python/test_app_snapshots.py)
checks.
