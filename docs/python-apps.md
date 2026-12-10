# Python applications

`termite_tui.app` and `termite_tui.widgets` are an idiomatic application
layer for Python, in the style of Textual. You subclass `App`, yield widgets
from `compose()`, style them with Termite stylesheets, react to typed
messages and call `run()`. The layer is pure Python on top of
`Session.runtime()` and the [scene protocol](dashboard-protocol.md), so it
draws exactly what the runtime draws for every other language. The
low-level `Session` API is unchanged and remains available.

`run()` drives the app with asyncio: handlers, watchers, actions and
`on_mount` may be `async def`, [`@work` workers](#async-handlers-and-workers)
run tasks and threads in the background, and
[`async with app.run_test()`](#test-apps-with-run_test) tests the app.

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

`run()` is `asyncio.run(app.run_async())`. Inside a program that already
runs an asyncio loop, `await app.run_async()` instead; other tasks keep
running while the app waits. `run_sync()` keeps the synchronous loop for
programs that avoid asyncio (async handlers and async workers then raise a
`TypeError`). If a handler or worker raises, the app exits, restores the
terminal and `run()` re-raises the exception with its traceback;
`app.return_code` is 1.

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
| `RadioSet` | `choice` (radio, set mode) | `RadioSet.Changed` |
| `Select` | `choice` (`select`) | `Select.Changed` |
| `ListView` | `choice` (`list`) | `ListView.Highlighted`, `ListView.Selected` |
| `DataTable` | `table` | `DataTable.RowHighlighted`, `RowSelected`, `CellSelected`, `HeaderSelected` |
| `Tree` | `tree` | `Tree.NodeHighlighted`, `NodeSelected`, `NodeExpanded`, `NodeCollapsed` |
| `Markdown` | `markdown` | |
| `MarkdownViewer` | `markdown_viewer` | `MarkdownViewer.LinkClicked` |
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
| `Grid`, `VerticalScroll`, `HorizontalScroll`, `Center`, `Middle` | `column` or `row` with default CSS | |

`ScrollView` is deprecated since 0.6 and is removed in 0.7. Use
`VerticalScroll`, which it only renamed. Importing it raises a
`DeprecationWarning`.

### Scrolling, cursors and runtime keys

A scrolling container (`VerticalScroll`, `HorizontalScroll` or any widget
whose CSS sets `overflow`) has Textual's scroll methods: `scroll_to(x, y)`,
`scroll_relative(x, y)`, `scroll_home()`, `scroll_end()` and the
`scroll_offset` property. Any widget has `scroll_visible(top=False)`, which
scrolls the containers around it until it shows. Unlike Textual, scrolling
is immediate unless you pass `animate=True` (with an optional `duration` in
seconds on the session clock). A `Log` has the same methods. Scrolling it
back to the last line resumes following the tail. `DataTable` adds
`move_cursor(row=, column=)` with indexes and
`sort(*columns, key=None, reverse=False)`.

`widget.runtime_key` is the integer key of a mounted widget's runtime node
(`None` before it mounts). It lets a test send its own document requests
about a widget, such as `pilot.call("widget_state", key=log.runtime_key)`.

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
fallback stylesheet tokens (`DEFAULT_TOKENS`). A fallback sits below any
palette, so `action_toggle_dark` (or any later theme switch) replaces
every one of them. Set `THEME = "dark"` or `"light"` to start with a full
theme, which also sets the screen background and widget styles.

A stylesheet error raises `StylesheetError` at startup with the source
(`App.CSS`, a file, or `Widget.DEFAULT_CSS`), line and column. Start the
app with `App(watch_css=True)` to reload `CSS_PATH` files when they change;
a broken edit keeps the previous rules and shows an error notification.

## Custom widgets

Subclass `termite_tui.widgets.CustomWidget` to draw a widget of your own
with drawing commands and handle its input, for example to publish it as
a package. `render(canvas)` paints a `Canvas` of the widget's `SIZE`, and
`on_event(event)` receives keys while it has focus, pointer reports over
it (relative to its top-left cell), pastes and focus changes; return
`True` to repaint. `can_focus = True` puts it in the Tab order.

```python
class Dial(CustomWidget):
    can_focus = True
    SIZE = (12, 2)

    def render(self, canvas: Canvas) -> None:
        canvas.text(0, 0, f"value {self.value}", fg="#50c878", bold=True)

    def on_event(self, event: CustomEvent) -> bool:
        if event.kind == "key" and event.key == "up":
            self.value += 1
            return True
        return False
```

The widget is a scene-protocol `custom` node. The
[writing widgets guide](writing-widgets.md) covers the node, the Rust
contract and the cargo-generate template.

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

`Input` and `TextArea` accept input-method composition: the uncommitted
preedit shows at the caret, underlined and styled by the `preedit` part,
and `value` (or `text`) changes only when it is committed, with one
`Changed` message. Their `preedit` property returns the open composition
as `(text, caret)` with a character-index caret, or None. In tests,
`await pilot.compose("update", "かん")` and `await pilot.compose("commit",
"漢")` drive a composition and `await pilot.text("👍🏽")` sends committed
text; the [text-handling guide](text-handling.md#input-methods) covers
input methods per transport.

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

`await self.push_screen_wait(screen)` pushes a screen and returns the
result it is dismissed with. Await it from a worker, because the message
pump waits for the handler that is running, so a handler that awaited the
screen could never see the click that dismisses it; calling it from a
handler raises a `RuntimeError` that says so:

```python
@on(Button.Pressed, "#delete")
def delete(self) -> None:
    self.confirm_delete()

@work
async def confirm_delete(self) -> None:
    if await self.push_screen_wait(Confirm()):
        self.notify("Deleted")
```

## Timers and notifications

`set_interval(seconds, callback, repeat=0)` and `set_timer(seconds, callback)`
schedule callbacks on the session clock and return a `Timer` with `stop()`,
`pause()`, `resume()` and `reset()`. As in Textual, `resume()` continues
the time the timer had left when it was paused (the runtime's `continue`
control, ABI 1.148), so a long pause does not make it fire at once. A
widget's timers stop when it unmounts. The asyncio loop sleeps until the session's next deadline (the
earliest timer, animation frame or toast expiry) instead of polling, and
timer callbacks may be `async def`. `call_later(callback, *args)` runs a
callback after the current message.
`notify(message, title=None, severity="information", timeout=None)` shows a
toast; severity is `information`, `warning` or `error` (the `Severity` type).

Parameters with a fixed set of string values are typed with `Literal`
aliases that `mypy --strict` checks: `termite_tui.app.Severity`,
`termite_tui.widgets.ButtonVariant`, `InputType` and `Orientation`, and
`termite_tui.testing.UpdateMode` and `ComposePhase`. Other documented
string parameters may be narrowed the same way in a later minor release.

## Accessibility

Name what a screen reader cannot read from the screen, such as an
icon-only button, and mark text that changes on its own as live:

```python
yield Button("▶", id="play", accessible_name="Play",
             accessible_description="Starts the current track")
yield Static("Ready", id="status", live="polite")
yield Static("────", accessible_hidden=True)
```

Every widget takes `accessible_name`, `accessible_description`, `role` (a
WAI-ARIA 1.2 role such as `"img"` or `"status"`), `live` (`"polite"`,
`"assertive"` or `"off"`) and `accessible_hidden`, as keywords and as
properties that update the mounted tree. `Widget.accessible` holds the
whole `termite_tui.app.Accessible` override, including `value_text`,
`role_description` and relationships to other widgets (`labelled_by`,
`described_by`, `controls`). Rendering never changes. `App.announce(text,
assertive=False)` queues a message for screen readers.

`app.run(screen_reader=True)` writes a plain transcript that terminal
screen readers follow instead of painting the screen.
`app.reduced_motion = True` turns transitions, animated scrolling and
blinking off (also before `run`); read it to stop animations of your own.
The app reads the user's `TERMITE_SCREEN_READER` and
`TERMITE_ACCESSIBILITY` settings only with `run(host_preferences=True)`.
The [accessibility guide](accessibility.md) explains each mode, and
[accessibility snapshots](testing.md#accessibility-snapshots) test them.

## Async handlers and workers

Message handlers, `watch_*` methods, actions, `on_mount`, `on_unmount`,
timer callbacks and screen callbacks may be `async def`. As in Textual,
every node (the app, each screen and each widget) has its own message
pump. A pump awaits its node's handlers one at a time, in order: the
node's next message, action, timer tick or `call_later` callback waits
until an awaited handler returns, and so do the remaining handlers of the
same message as it bubbles, so `message.stop()` after an `await` still
ends the bubbling. Other nodes do not wait: while one widget's handler
awaits, input, key bindings, other widgets' handlers, timers and repaints
keep flowing. An async watcher runs right after the handler that changed
the attribute, as Textual's `call_next` does. A timer whose node is busy
runs once when the node is free, however many ticks fell due. Removing a
widget cancels its running handler and drops its queued messages. The
[event-loop guide](async.md#concurrent-handlers-in-the-python-app-layer)
describes the model in detail. Long work still belongs in `@work`: it
does not hold back the node that started it.

Workers run work in the background. Decorate a method with `@work`;
calling it starts the work and returns a `Worker`:

```python
from termite_tui.app import App, Worker, WorkerState, work


class Weather(App):
    @on(Input.Changed, "#city")
    def city_changed(self, message: Input.Changed) -> None:
        self.lookup(message.value)            # returns a Worker at once

    @work(exclusive=True, group="weather")
    async def lookup(self, city: str) -> str:
        await asyncio.sleep(0.6)              # a request
        self.query_one("#weather", Label).update(f"{city}: sunny")
        return city

    def on_worker_state_changed(self, message: Worker.StateChanged) -> None:
        if message.state is WorkerState.CANCELLED:
            ...
```

- `async def` methods run as asyncio tasks on the app's loop and may touch
  widgets directly. Plain methods need `@work(thread=True)` and run in a
  thread.
- `exclusive=True` cancels the node's other workers in the same `group`
  first, so a new search replaces the one in flight.
  `workers.cancel_group(node, group)`, `workers.cancel_node(node)` and
  `worker.cancel()` cancel explicitly. A worker belongs to the node that
  started it: it is cancelled when that widget unmounts, and every worker
  is cancelled when the app exits.
- `Worker.state` moves from `PENDING` to `RUNNING` and ends as `SUCCESS`
  (`worker.result`), `ERROR` (`worker.error`) or `CANCELLED`; each change
  posts `Worker.StateChanged` to the node, handled by
  `on_worker_state_changed`. `await worker.wait()` returns the result or
  raises `WorkerCancelled` or `WorkerFailed`.
- `worker.update(completed, total)` and `worker.advance(n)` report progress
  as `Worker.Progress` messages (`on_worker_progress`), from a task or a
  thread.
- A worker that raises ends the app with that exception unless it was
  started with `exit_on_error=False`.
- `self.run_worker(coroutine_or_function, thread=..., exclusive=...,
  group=...)` starts a worker without the decorator, and
  `get_current_worker()` returns the running worker, for example to check
  `is_cancelled` in a thread.

A thread must not touch widgets. `app.call_from_thread(callback, *args)`
runs `callback` on the app's thread and returns its result (awaiting it if
it is a coroutine), blocking the thread until then. It wakes the session
through its thread-safe waker, which makes the session's wait handle ready,
so the loop runs the callback at once:

```python
@work(thread=True)
def crunch(self) -> str:
    worker = get_current_worker()
    for step in range(40):
        if worker.is_cancelled:
            break
        heavy_step(step)
        worker.update(completed=step + 1, total=40)
    self.call_from_thread(self.query_one("#status", Label).update, "done")
    return "ok"
```

[`examples/python/app_weather.py`](../examples/python/app_weather.py)
cancels stale lookups as you type, and
[`examples/python/app_progress.py`](../examples/python/app_progress.py)
drives a progress bar from a thread worker with a Cancel button.

### How the asyncio loop waits

`run_async()` asks the session for its OS wait handle (see the
[event-loop guide](async.md#the-wait-handle)). On Unix it watches the
descriptor with `loop.add_reader`; on Windows, where the default
`ProactorEventLoop` cannot watch an event `HANDLE`, a helper thread waits
with `WaitForSingleObject` and hands readiness to the loop with
`call_soon_threadsafe`. The loop then reads every queued input with
non-blocking polls, runs the handlers, repaints, re-arms the handle and
sleeps until the next wakeup or the session's `next_deadline`, so an idle
app does not poll. The driver that owns the session is the same for the
synchronous and the asyncio loop, so widgets never see the difference.

## Test apps with `run_test`

`async with app.run_test(size=(80, 24)) as pilot` runs the app's real
asyncio loop headless in a task and yields a `Pilot`. Each pilot input
waits until the app has handled it and everything it caused, including
`async def` handlers; the session clock moves only through
`pilot.advance(seconds)`, so timers are deterministic. Leaving the block
exits the app and re-raises any exception a handler or worker raised:

```python
import asyncio

async def test_counter() -> None:
    app = Counter()
    async with app.run_test(size=(40, 6)) as pilot:
        await pilot.press("+", "+")
        await pilot.click("#inc")
        await pilot.pause()            # handle what is queued
        await pilot.advance(1.5)       # seconds on the session clock
        await pilot.wait_for_workers()
        assert pilot.app.count == 3
        pilot.assert_snapshot("counter")

asyncio.run(test_counter())
```

The pilot also has `type`, `paste`, `text`, `compose`, `hover`, `resize`, `exit(result)`,
`screen_text`, `snapshot_text` and `call`; `click(selector, offset=(x, y))`
clicks a cell relative to a widget. `await pilot.wait_until(predicate,
timeout=10)` lets the app run until a condition holds, for asynchronous
work the other methods would wait for too long: they wait until every
handler has finished, so to test a handler that awaits something the test
controls, inject input with `pilot.call("inject_interaction", ...)` or
move the clock with `pilot.call("advance_clock", ...)` and wait for the
effect with `wait_until`. Use it instead of fixed sleeps. One
`advance(seconds)` longer than several periods of an interval runs its
callback once, because missed ticks are coalesced; advance one period at a
time to see each tick (the [testing guide](testing.md#drive-the-app-with-a-pilot)
has the details). It needs no test framework: run the
coroutine with `asyncio.run`, or mark it `@pytest.mark.asyncio` when
pytest-asyncio is installed. `run_test(thread_waiter=True)` waits on the
session handle in a helper thread, as Windows does, on any platform.
`run_test(screen_reader=True)` (and `headless(screen_reader=True)`) runs
the app in the screen-reader mode; the pilots' `screen_reader_transcript`,
`accessibility_text`, `accessibility_tree`, `accessible(selector)` and
`assert_accessibility_snapshot` check what assistive technology gets
([accessibility snapshots](testing.md#accessibility-snapshots)).

## Test apps synchronously

`App.headless(size)` mounts the app on a headless session and yields a
synchronous pilot (`with`, no `await`) for apps without async handlers or
workers. Each input runs the app's handlers before returning, and the clock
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

This pilot (`AppPilot`) has the same methods as the asynchronous one,
without `await`: `type`, `paste`, `text`, `compose`, `click`, `hover`,
`resize` (or `resize_terminal`), `advance`, `pause` (handle queued work),
`wait_until`, `wait_for_workers`, `exit`, `screen_text`, `snapshot_text`,
the accessibility checks and `call` for raw document requests. Its input
methods return the routed replies. `assert_snapshot` stores the same
`.snap` files as Rust and Go; see the [testing guide](testing.md). Set
`app.operation_log = []` before starting to record every request the app
sends.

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

Internally, the loop asks a driver for input: it returns one routed input
at a time, and a wake from any thread interrupts its wait and makes the
wait handle ready. One driver each covers terminals, headless runs and
tests, for both the synchronous loop and the asyncio loop. `App.run`,
`App.run_test` and `App.headless` choose the driver. The driver classes
(`EventDriver`, `TerminalDriver`, `HeadlessDriver`, `ManualDriver`), the
`RuntimeSession` protocol and `rewrite_type_selectors` were exported from
`termite_tui.app` until 0.5. Since 0.6 importing them raises a
`DeprecationWarning`, and 0.7 removes them.

| Async layer | Event loop API |
| --- | --- |
| `run_async()` waiting | `Session.wait_handle()` with `add_reader` or a `WaitForSingleObject` thread, `Session.next_deadline()` |
| `call_from_thread`, thread workers | `Session.waker()` and `Waker.wake()` from the thread |
| Async workers | asyncio tasks; results and `Worker.StateChanged` through the message pump |

## Example apps

Three apps from Textual's tutorial and gallery, written fresh for this layer
(no Textual code was copied), show how familiar programs read in Termite:

- [`app_stopwatch.py`](../examples/python/app_stopwatch.py) is the tutorial's
  stopwatch app. Each `Stopwatch` has Start, Stop and Reset buttons and a
  `TimeDisplay` (a `Digits` subclass) that a paused `set_interval` timer
  refreshes while it runs. `a` adds a stopwatch, `r` removes the last one,
  `d` runs the built-in `toggle_dark` action, and the `started` class swaps
  the buttons with CSS alone.
- [`app_todo.py`](../examples/python/app_todo.py) is the tutorial's to-do
  list: a `Task` button with a `done` reactive and a custom `Toggled`
  message, `@on` handlers, and `mount()` and `remove()`.
- [`app_markdown_browser.py`](../examples/python/app_markdown_browser.py)
  combines a lazily filled directory `Tree`, a `MarkdownViewer` and a
  table of contents in a `ListView`. Files load in an exclusive async worker
  that reads them in a thread, links to other Markdown files are followed,
  `b` goes back, and `t` and `f` hide the contents and the files.

`MarkdownViewer` scrolls a document, follows links with Left, Right and
Enter (posting `MarkdownViewer.LinkClicked`), lists `headings` and jumps to
one with `scroll_to_heading(index)`. The stopwatches read the time from a
module-level `clock` (`time.monotonic`), which the tests replace with a fake
clock that they move together with the session clock.

### Line counts

The table compares each app with the closest Textual example in the
[Textual 8.2.8 sources](https://github.com/Textualize/textual/tree/v8.2.8),
the release the [support matrix](support-matrix.md) is pinned to. Lines
were counted from the files themselves: *total* is `wc -l`, and *code*
leaves out blank lines, comment-only lines and docstrings, found with
Python's `ast` module. Termite's files carry inline `CSS` and a usage
docstring, so the Textual stylesheets are counted next to their apps.

| App | Termite file | Total | Code | Textual file(s) | Total | Code |
| --- | --- | ---: | ---: | --- | ---: | ---: |
| Stopwatch | `app_stopwatch.py` | 130 | 88 | `docs/examples/tutorial/stopwatch.py` + `stopwatch.tcss` | 109 + 52 | 70 + 39 |
| To-do list | `app_todo.py` | 107 | 67 | `docs/examples/themes/todo_app.py` | 96 | 78 |
| Markdown browser | `app_markdown_browser.py` | 140 | 96 | `examples/markdown.py`; `examples/code_browser.py` + `code_browser.tcss` | 78; 88 + 31 | 51; 56 + 24 |

The apps match in function, not line for line:

- Textual's stopwatch keeps its stylesheet in a `.tcss` file; Termite's
  inlines it. Both have three stopwatches, add, remove and dark-mode
  bindings, and a timer-driven display.
- Textual 8.2.8 publishes no to-do tutorial. `todo_app.py`, an example for
  its theme guide, is the closest: a `SelectionList` of tasks with overdue
  and completed counts. Termite's to-do list adds tasks from an input and
  clears finished ones instead.
- Textual's `markdown.py` is a `MarkdownViewer` with a table of contents and
  link history, and `code_browser.py` pairs a `DirectoryTree` with a code
  view. Termite's browser does both jobs in one app, so it is compared with
  each.

## Differences from Textual

The application layer follows Textual's names, but a few things work
differently on purpose. Each difference is listed here, so a port from
Textual does not discover them one at a time.

| Topic | Textual | Termite |
| --- | --- | --- |
| Rendering | Widgets render Rich renderables in Python | Each widget maps onto a scene-protocol node that the Rust runtime lays out and paints |
| `query()` | Returns a `DOMQuery` | Returns a `list`. A future `DOMQuery` would subclass `list` |
| `ScrollView` | A base class for widgets that scroll content they draw themselves | Deprecated alias of `VerticalScroll`, removed in 0.7 |
| Scrolling | `scroll_to` and the other scroll methods animate by default | Scrolling is immediate. Pass `animate=True` to animate it on the session clock |
| Time in tests | Timers follow the real clock while a test runs | The session clock moves only through `pilot.advance(seconds)`, so timers are deterministic |
| Timers | `Timer` objects run on asyncio | Timers run on the session clock; missed ticks of an interval coalesce into one |
| Synchronous tests | Not available | `App.headless()` yields an `AppPilot` with the async pilot's methods |
| Reactive attributes | `reactive` with `layout`, `repaint`, `init`, `always_update`, `recompose` | The same, and `var`. Assigning a mounted control's value remounts that control |
| Key names | Textual's names | The same names, sent as protocol key symbols. A name Termite does not know raises `ValueError` |
| String parameters | Plain `str` | `Literal` aliases where the values are fixed (`Severity`, `ButtonVariant` and others) |

## Compared with the scene protocol

The application layer only sends scene-protocol requests, so an app written
on it can be written by hand as well, and both versions draw the same
cells.
[`examples/python/counter_scene.py`](../examples/python/counter_scene.py)
is the counter above with integer keys, two `register_binding` requests, a
polling loop and keyed `update` requests.
[`examples/python/todo.py`](../examples/python/todo.py) builds the
tutorial's to-do list the same way, with action numbers and full
resubmissions, and [`app_todo.py`](../examples/python/app_todo.py) is the
same app on the application layer.

[`tests/python/test_app_snapshots.py`](../tests/python/test_app_snapshots.py)
replays one script of key presses and clicks through each pair and compares
every frame, symbols and styles, cell for cell. The to-do list also matches
the Rust tutorial's snapshot files. The stopwatch and the Markdown browser
are checked against stored snapshots at fixed sizes (64 by 24 and 90 by 18
cells): starting and stopping a stopwatch on a controlled clock, adding and
removing stopwatches and switching to the light theme; expanding a folder,
opening a file, jumping to a heading, following a link and going back.
