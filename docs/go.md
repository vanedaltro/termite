# Go applications

The Go module `github.com/vanedaltro/termite/bindings/go` has three layers:

- `ui` (`bindings/go/tui/ui`) is the component layer, the Go counterpart
  of the Python [application layer](python-apps.md): widget types with
  string ids and classes, components that compose them, reactive state,
  typed messages that bubble, screens and modals, bindings and actions,
  session-clock timers, goroutine workers and a test pilot. Start here.
- `tui` is the lighter layer underneath: functional options, a
  declarative node builder, `Run(ctx)` with typed events on a channel and
  goroutine-safe `Post`. [Reference below](#the-tui-package).
- `termite` is the low-level binding. It mirrors the C ABI: `Open` (or
  `OpenHeadless` and `OpenLive`), `Runtime` for scene-protocol requests,
  `Poll(timeout time.Duration)`, `Waker` and the snapshot calls
  (`Snapshot`, `SnapshotAttributed`). Node, input and event kinds are typed
  (`NodeKind`, `InputKind`, `EventKind`, each with `String()`), and every
  C status code has a named `Error` constant (`ErrInvalidArgument` to
  `ErrQueueFull`), so callers test with `errors.Is(err,
  termite.ErrUnsupported)`. A missing library feature or an ABI major
  other than 1 is `ErrUnsupported`. From ABI 1.150 a failed call that the
  library explains returns a `*termite.ErrorDetail` with the stable `Kind`
  and `Op` and a `Message`; it wraps the `Error` code, so `errors.Is` and
  `errors.As` still find it. The text of `Error()` is not part of the
  compatibility promise.

Both upper layers are pure Go over `termite.Session.Runtime`. They need the
same cgo setup as the low-level binding (see the
[installation guide](install.md#go)), Go 1.24 or later and ABI 1.148
(`tui.MinABIMinor`). `tui.Open` and `ui.Run` check the loaded library
first and fail with a `*tui.ABIMismatchError`, which matches
`termite.ErrUnsupported`, instead of failing mid-run. A build with cgo
disabled stops with a compiler error that names `CGO_ENABLED=1`. With a
release, the installer command fetches the matching prebuilt library and
prints that setup
([prebuilt packages](install.md#go-module-and-installer)):

```sh
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@vVERSION)"
```

## A counter

[`examples/ui_counter`](../bindings/go/examples/ui_counter/main.go) ports
the Python [`app_counter.py`](../examples/python/app_counter.py) and draws
the same frames:

```go
type Counter struct {
	ui.App
	Count *ui.Reactive[int]
}

func NewCounter() *Counter {
	c := &Counter{}
	c.Count = ui.NewReactive(c, 0).Watch(func(_, value int) {
		ui.MustQueryOne[*ui.Label](c, "#value").Update(strconv.Itoa(value))
	})
	return c
}

func (c *Counter) CSS() string { return "#value { color: $accent; }" }

func (c *Counter) Bindings() []ui.Binding {
	return []ui.Binding{ui.Bind("q", "quit", "Quit"), ui.Bind("+", "increment", "Add")}
}

func (c *Counter) Compose(b *ui.Composer) {
	b.With(ui.NewVertical(), func() {
		b.Add(ui.NewLabel("0", ui.ID("value")))
		b.With(ui.NewHorizontal(), func() {
			b.Add(ui.NewButton("-", ui.ID("dec")), ui.NewButton("+", ui.ID("inc")))
		})
	})
	b.Add(ui.NewFooter())
}

func (c *Counter) Actions() ui.Actions {
	return ui.Actions{"increment": func(...any) { c.Count.Update(func(n int) int { return n + 1 }) }}
}

func (c *Counter) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#inc", func(_ *ui.Context, _ *ui.ButtonPressed) { c.Count.Update(func(n int) int { return n + 1 }) }),
		ui.On("#dec", func(_ *ui.Context, _ *ui.ButtonPressed) { c.Count.Update(func(n int) int { return n - 1 }) }),
	}
}

func main() {
	if _, err := ui.Run(context.Background(), NewCounter()); err != nil {
		log.Fatal(err)
	}
}
```

Run the examples from `bindings/go` with the cgo flags of the
[installation guide](install.md#go):

```sh
go run ./examples/ui_counter      # q quits; --headless prints a scripted frame
go run ./examples/ui_todo         # type a task, Enter adds it, Escape exits
go run ./examples/ui_stopwatch    # a adds, r removes, d toggles dark mode, q quits
```

## Apps, components and widgets

An app is a struct that embeds `ui.App` (as a value). `ui.Run(ctx, app)`
opens a full-screen terminal with mouse and paste input, mounts the app
and runs its loop on the calling goroutine. The exported `App` fields
configure it first: `Title` (the type name by default, as in Python),
`SubTitle`, `Theme`, `DisableCommandPalette` and `CommandPaletteKey`.

The app and every component of your own may implement these optional
methods, which the layer finds on the outermost value:

| Method | Python | Purpose |
| --- | --- | --- |
| `Compose(c *ui.Composer)` | `compose()` | Yield child widgets: `c.Add(...)`, and `c.With(container, func() { ... })` for nesting |
| `OnMount()`, `OnUnmount()` | `on_mount`, `on_unmount` | Lifecycle hooks |
| `Handlers() []ui.Handler` | `@on(...)` | Message handlers built with `ui.On` |
| `Bindings() []ui.Binding` | `BINDINGS` | Keys and the actions they run |
| `Actions() ui.Actions` | `action_*` methods | Action names mapped to `func(args ...any)` |
| `CSS() string` | `CSS` | App and screen stylesheet rules |
| `DefaultCSS() string` | `DEFAULT_CSS` | A widget type's default rules |
| `Render() string` | `render()` | The text of a childless widget |
| `AutoFocus() string` | `AUTO_FOCUS` | The selector a screen focuses when it mounts |
| `Screens() map[string]func() ui.ScreenElement` | `SCREENS` | Named screens |

A widget of your own embeds a built-in widget pointer and is that widget
plus its own state; one that only composes others embeds `*ui.Widget`:

```go
type Task struct {
	*ui.Button
	Title string
	Done  *ui.Reactive[bool]
}

t := &Task{Button: ui.NewButton("[ ] "+title, ui.Classes("task")), Title: title}
```

Constructors take the main values and options: `ui.ID`, `ui.Classes`,
`ui.Name`, `ui.Disabled`, `ui.BorderTitle`, `ui.BorderSubtitle`,
`ui.Tooltip` and `ui.Children(...)`. Widget-specific settings are exported
fields (`Input.Placeholder`, `Log.Rows`, `DataTable.Height`, ...); set them
before the widget mounts or call `Refresh` after.

| Widget | Scene node | Messages |
| --- | --- | --- |
| `Label`, `Static` | `label` | |
| `Button` | `button` | `ButtonPressed`; then its `Action`, unless prevented |
| `Input` | `editor` (field) | `InputChanged`, `InputSubmitted` |
| `TextArea` | `editor` (document) | `TextAreaChanged` |
| `Checkbox`, `Switch` | `choice` | `CheckboxChanged`, `SwitchChanged` |
| `RadioSet` | `choice` (radio, set mode) | `RadioSetChanged` |
| `Select` | `choice` (select) | `SelectChanged` |
| `ListView` | `choice` (list) | `ListViewHighlighted`, `ListViewSelected` |
| `DataTable` | `table` | `RowHighlighted`, `RowSelected`, `CellSelected`, `HeaderSelected` |
| `Tree` | `tree` | `NodeHighlighted`, `NodeSelected`, `NodeExpanded`, `NodeCollapsed` |
| `Markdown`, `MarkdownViewer` | `markdown`, `markdown_viewer` | `LinkClicked` |
| `Log` | `log` (appends without resubmitting) | |
| `ProgressBar`, `Sparkline`, `Digits`, `BigText` | `progress_bar`, `sparkline`, `digits`, `big_text` | |
| `Chart`, `BarChart`, `Histogram`, `Heatmap` | `chart`, `bar_chart`, `histogram`, `heatmap` | `ChartCursorMoved`, `ChartViewChanged` |
| `TabbedContent`, `TabPane`, `Tabs` | `panes` (tabs) | `TabActivated`, `TabsActivated` |
| `Split` | `split` | `SplitResized` |
| `Header`, `Footer`, `Rule`, `Placeholder`, `LoadingIndicator` | chrome | |
| `Container`, `Vertical`, `Horizontal`, `VerticalScroll`, `HorizontalScroll`, `Grid`, `Center`, `Middle` | `column` or `row` | |

`ScrollView` is deprecated since 0.6 and is removed in 0.7: it is the same
as `VerticalScroll`, while Textual's `ScrollView` is a different widget.
Use `VerticalScroll`.

Scrolling and cursors have methods too. On a scrolling container,
`ScrollTo(x, y)`, `ScrollHome()` and `ScrollEnd()` move the viewport, and
`ScrollVisible()` on any widget scrolls its enclosing regions until it is
in view. A `Log` has the same `ScrollTo`, `ScrollHome` and `ScrollEnd`,
plus `ScrollOffset()`. `DataTable.MoveCursor(rowKey, columnKey)` moves the
cursor (an empty key keeps that coordinate), and
`DataTable.Sort(columnKeys, reverse)` orders the rows by the text of
those columns. `Widget.Key()` is the runtime key for raw `App.Call`
requests.

`App.Notify(message, options...)` shows a toast. Its options are
`ui.NotifyTitle`, `ui.NotifyTimeout` and
`ui.WithSeverity(ui.SeverityWarning)` (`SeverityInformation`, the default,
`SeverityWarning` or `SeverityError`). `ui.Variant(ui.ButtonPrimary)`
styles a button through the class `-primary`; the constants are
`ButtonDefault`, `ButtonPrimary`, `ButtonSuccess`, `ButtonWarning` and
`ButtonError`.

Queries take a type parameter: `ui.Query[*Task](app, "")` lists every
task on the active screen, `ui.QueryOne[*ui.Label](node, "#status")`
returns the first match or wraps `ErrNoMatches` or `ErrWrongType`, and
`MustQueryOne` panics instead. Selectors are `#id`, `.class`, a type name,
`A B`, `A > B` and comma lists. `Mount`, `MountAt`, `Remove` and
`RemoveChildren` change the tree; `AddClass`, `RemoveClass`, `ToggleClass`,
`SetDisplay`, `SetDisabled`, `SetBorderTitle` and `Focus` change a widget.

### Custom widgets

`ui.NewCustomWidget(typeName, columns, rows, painter)` mounts a widget you
draw yourself: `painter` implements `Paint(*ui.Canvas)` with `Text`,
`Point`, `Line`, `Fill` and raw `Command` drawing calls, and
`HandleEvent(ui.CustomEvent) bool`, which gets keys while the widget has
focus, pointer reports relative to it, pastes and focus changes, and
returns whether to repaint. Set `CanFocus` to put it in the Tab order.
Every input also posts a bubbling `ui.CustomInput` message. See
[writing widgets](writing-widgets.md).

## Styling

Every node carries its widget type names as classes: your type's name,
then the Python names of the built-in widget it embeds (`Task`, `Button`;
`Stopwatch`, `Horizontal`, `Container`). Type selectors that name widget
types start with an upper-case letter, and the layer rewrites them into
class selectors before the stylesheet reaches the runtime, so
`Stopwatch.started TimeDisplay { ... }` works as in Python. Lower-case
names stay runtime kind selectors (`button`, `editor`). The stylesheet is
the base rule, each used type's `DefaultCSS`, the app's `CSS` and the
stacked screens' `CSS`. Without a `Theme` the app registers the dark
palette's tokens (`$accent`, `$surface`, ...), like the Python layer.

## Reactive state

`ui.NewReactive(owner, initial)` returns a `*Reactive[T]` owned by an app
or a widget:

```go
target := ui.NewReactive(app, 20).
	Validate(func(v int) int { return max(10, min(30, v)) }).
	Watch(func(old, new int) { ui.MustQueryOne[*ui.Label](app, "#reading").Update(fmt.Sprint(new)) })
label := ui.NewComputed(app, func() string { return fmt.Sprintf("%d°%s", target.Get(), unit.Get()) })
```

`NewComputed` returns a `*Computed[T]`, which has `Get` and `Watch` but no
`Set`, so writing to a computed value does not compile. Both
`*Reactive[T]` and `*Computed[T]` satisfy `ui.ReadOnly[T]`.

`Set` validates the value; when it changed and the owner is mounted, the
watchers run with the old and new values, the owner's computed values are
refreshed, and the owner repaints. Watchers also run once with the
initial value at mount, unless `ui.NoInit()` is given. A repaint sends only
what changed: new text, border titles or tooltips on the active screen go
out as one keyed `update` operation per pass, and other changes resubmit
the screen with stable keys. `ui.Recompose()` rebuilds the owner's
children from `Compose` and keeps the keys of children that match by type
and id. `NewVar` never repaints, `ui.AlwaysUpdate()` runs on equal values,
and `NewReactiveFunc` takes an equality function for slices and maps.
Assigning a control's value from Go (`Input.SetValue`, `Checkbox.SetValue`,
`ListView.SetItems`, ...) remounts it under a new key so the runtime shows
the new value; focus stays with it.

## Messages

Widgets post typed messages, and handlers run on the posting widget, then
on each container up to the screen and the app:

```go
func (app *Todo) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#new", func(ctx *ui.Context, m *ui.InputSubmitted) { ... }),
		ui.On("Task", func(ctx *ui.Context, m *ui.ButtonPressed) { ... }),
		ui.On("", func(ctx *ui.Context, m *Toggled) { app.updateStatus() }),
	}
}
```

`ui.On` infers the message type from the function. The selector matches
the message's `Control()`, the widget it is about (your outer type when a
`Task` embeds `*ui.Button`), and `""` matches every message of the type.
`m.Stop()` ends the bubbling and `m.PreventDefault()` skips the posting
widget's default reaction, such as a button's `Action`. A message type of
your own embeds `ui.MessageBase` and is posted as a pointer with
`node.PostMessage(&Toggled{...})`; a `Bubbles() bool` method returning
false keeps it at the node that posted it. Unbound keys arrive as
`KeyPressed{Key, Character}` at the focused widget. The `ctx` is the app's
lifetime `context.Context` and names the app and the handling node.
`Listen(handlers...)` adds handlers to a node at run time.

## Bindings and actions

`Bindings` returns `ui.Binding` values (`ui.Bind(key, action,
description)`, or the struct with `Hidden`, `Priority`, `KeyDisplay` and
`ID`). Keys are names such as `q`, `+`, `enter`, `f2` or `ctrl+s`, and a
comma lists alternatives. App and screen bindings show in the `Footer`
with their description; printable ones step aside while an `Input` or
`TextArea` has focus. Widget bindings apply while the widget has focus.

An action is a string such as `increment`, `set(3)` or
`app.notify('Saved', 'Disk')`, with string, number, boolean and `None`
arguments. It is looked up from the binding's owner (or `app.`, `screen.`
or `focused.`) through each ancestor's `Actions()`, then the app's built-in
actions: `quit`, `bell`, `push_screen(name)`, `pop_screen`,
`switch_screen(name)`, `toggle_dark`, `notify(message, title, severity)`,
`focus(id)`, `add_class(selector, name)`, `remove_class`, `toggle_class`
and `command_palette`; screens add `dismiss(result)`. `RunAction` runs one
from code. Ctrl+P opens the command palette, which lists the described
bindings of the app and the active screen (or a `Commands()` method's
entries) and runs the chosen one.

## Screens and modals

```go
type Confirm struct{ *ui.ModalScreen }

func (c *Confirm) Compose(b *ui.Composer) { ... }

app.PushScreen(&Confirm{ui.NewModalScreen()}, func(result any) { ... })
screen.Dismiss("yes")                  // or app.PopScreen("yes")
```

The app's own `Compose` fills the base screen. `PushScreen` shows a
screen above the current one and its callback receives the result of
`Dismiss` or `PopScreen`; Escape dismisses a modal with `nil`.
`ModalScreen` is centred and sized by `Width` and `Height` in cells, or
`WidthFraction` and `HeightFraction` (0.6 and 0.5 by default). A screen's
`CSS` applies while it is on the stack and its `Bindings` while it is
active. `InstallScreen`, `Screens()`, `PushNamedScreen` and
`SwitchScreen` handle named screens.

`app.PushScreenWait(ctx, screen)` pushes a screen and blocks until it is
dismissed, returning the result. Call it from a worker: on the UI
goroutine it returns `ErrOnUIGoroutine` instead of waiting for itself.

## Accessibility

Name what a screen reader cannot read from the screen, such as an
icon-only button, and mark text that changes on its own as live:

```go
c.Add(
	ui.NewButton("▶", ui.ID("play"), ui.AccessibleName("Play"),
		ui.AccessibleDescription("Starts the current track")),
	ui.NewStatic("Ready", ui.ID("status"), ui.Live(tui.Polite)),
	ui.NewRule(ui.AccessibleHidden()),
)
```

The options are `ui.AccessibleName`, `ui.AccessibleDescription`, `ui.Role`
(a WAI-ARIA 1.2 role such as `"img"`; `tui.Roles()` lists them), `ui.Live`
and `ui.AccessibleHidden`, with getters and setters on every widget (`SetAccessibleName`, `SetRole`,
...); `ui.Accessible(tui.Accessibility{...})` sets the whole override,
including relationships to other widgets by id. An unknown role or live
value panics. Rendering never changes. `App.Announce(text)` queues a
message for screen readers, `ui.Assertive()` makes it interrupt.

`ui.Run(ctx, app, ui.WithScreenReader())` writes a plain transcript that
terminal screen readers follow instead of painting the screen.
`ui.WithReducedMotion()` and `App.SetReducedMotion` turn transitions,
animated scrolling and blinking off, and `App.ReducedMotion()` reads the
flag. The app reads the user's `TERMITE_SCREEN_READER` and
`TERMITE_ACCESSIBILITY` settings only with `ui.WithHostPreferences()`. The
`tui` package has the same as `tui.WithScreenReader()`,
`tui.WithReducedMotion()`, `tui.WithHostPreferences()`,
`Node.AccessibleName` and `Node.Accessible`, and typed queries
(`App.AccessibilityTree`, `AccessibilityText`, `AccessibilityEvents`,
`Accessible(id)`, `ScreenReaderTranscript`). See the
[accessibility guide](accessibility.md) and
[accessibility snapshots](testing.md#accessibility-snapshots).

## Timers, workers and goroutines

`SetInterval(d, fn, options...)` and `SetTimer(d, fn)` on a widget or the
app run on the session clock, so tests advance them deterministically.
The returned `*Timer` has `Pause`, `Resume`, `Reset` and `Stop`; options
are `ui.Paused()`, `ui.Repeat(n)` and `ui.TimerName(name)`. `Resume`
continues the time the timer had left when it was paused (the runtime's
`continue` control, ABI 1.148), so a long pause does not make it fire at
once. A widget's timers stop when it unmounts. In tests, one
`pilot.Advance(d)` longer than several periods of an interval runs its
callback once, because missed ticks are coalesced; advance one period at
a time to see each tick (the [testing guide](testing.md#drive-the-app-with-a-pilot)
has the details).

All component state belongs to the UI goroutine, the one that called
`Run`, and every handler, watcher, action, timer callback and hook runs
there, so components need no locks. Work that waits belongs in a worker:

```go
app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
	report, err := fetch(ctx, city)
	if err != nil {
		return err
	}
	return w.Post(&Loaded{Report: report})
}, ui.WorkerGroup("weather"), ui.Exclusive())
```

A worker is a goroutine whose context is cancelled when its owner
unmounts, when an `Exclusive` worker of its group starts, or when the app
exits. Its owner receives `WorkerStateChanged` messages; `ExitOnError`
ends the app with the worker's error. Other goroutines reach the
interface through `Worker.Post`, `App.Do(fn)` (queue `fn` for the UI
goroutine), `App.DoWait(fn)`, `App.Exit(result)`, `App.Fail(err)` and
`PushScreenWait`. `Run` returns the `Exit` result, `ctx.Err()` when its
context ends, or the first failure, after cancelling and waiting for every
worker, so a worker must return soon after its context is cancelled.

`ui.WithHeadless(columns, rows)` runs without a terminal (the session
clock follows real time unless `ui.WithManualClock()` is given), and
`ui.WithTransportOptions(document)` opens another
[transport](transport-protocol.md). `App.Call(op, fields)` sends any other
scene-protocol request, and `App.Session()` returns the `tui.App`
underneath.

## Testing

`tuitest.RunTest(t, app, columns, rows)` mounts an app headless with a
manual clock and returns a pilot, as Python's `run_test` does. Each call
runs the app's handlers before it returns:

```go
func TestCounter(t *testing.T) {
	counter := NewCounter()
	pilot := tuitest.RunTest(t, counter, 40, 6)
	pilot.Press("+", "+")
	pilot.AssertSnapshot("app_counter_two")
	pilot.Click("#dec")
	if counter.Count.Get() != 1 {
		t.Fatal(counter.Count.Get())
	}
}
```

The pilot has `Press`, `Type`, `Paste`, `Click(selector)`, `Send`,
`Resize`, `Advance(duration)`, `Pause` (run queued `Do` calls, messages
and timers), `WaitFor(cond)`, `WaitForWorkers`, `Snapshot`, `ScreenText`,
`AssertSnapshot` (on [`termitetest`](testing.md)) and `Call`, and the
accessibility helpers `AccessibilityTree`, `AccessibilityText`,
`AccessibilityEvents`, `Accessible(selector)`, `ScreenReaderTranscript` and
`AssertAccessibilitySnapshot`. Run options such as `ui.WithScreenReader()`
follow the size. Its cleanup
exits the app and waits for its workers, so a test leaks no goroutines.
`App.LogOperations` records the protocol requests a change sends.

`tuitest.StartHeadless(app, columns, rows)` returns the same pilot as a
`*tuitest.HeadlessPilot` whose methods return errors instead of failing a
test, for programs and benchmarks; `AppPilot.Headless()` returns the one
under a `RunTest` pilot. `ui.StartHeadless`, `ui.Pilot` and
`AppPilot.Pilot()` are deprecated since 0.6 and are removed in 0.7; they
forward to the same implementation.

`tests/parity/*.json` scripts drive the Python apps and their Go ports
alike: `tests/python/test_app_parity.py` records every frame, styles
included, in `tests/parity/<app>.frames`, and the Go example tests replay
the scripts with the module's internal `parity` helpers and compare frame
by frame. The counter, to-do and stopwatch ports draw all 12, 19 and 18
frames identically.

## Compared with the Python layer

| Python (`termite_tui.app`) | Go (`ui`) |
| --- | --- |
| `class Counter(App)` | `type Counter struct{ ui.App }` |
| `yield Label("0", id="value")`, `with Vertical():` | `c.Add(ui.NewLabel("0", ui.ID("value")))`, `c.With(ui.NewVertical(), func() { ... })` |
| `count = reactive(0)`, `watch_count` | `ui.NewReactive(c, 0).Watch(...)` |
| `validate_x`, `compute_x`, `var` | `Validate`, `ui.NewComputed`, `ui.NewVar` |
| `@on(Button.Pressed, "#inc")` | `ui.On("#inc", func(ctx *ui.Context, m *ui.ButtonPressed) { ... })` |
| `message.stop()`, `prevent_default()` | `m.Stop()`, `m.PreventDefault()` |
| `BINDINGS`, `action_increment` | `Bindings()`, `Actions()` |
| `push_screen(s, callback)`, `await push_screen_wait(s)` | `PushScreen(s, callback)`, `PushScreenWait(ctx, s)` from a worker |
| `set_interval`, `set_timer` | `SetInterval`, `SetTimer` |
| `@work`, `run_worker` | `RunWorker(func(ctx, w) error)` |
| `call_from_thread` | `DoWait` (and `Do` without waiting) |
| `self.exit(result)` | `Exit(result)` |
| `async with app.run_test() as pilot` | `pilot := tuitest.RunTest(t, app, columns, rows)` |

Differences: handlers are plain functions rather than `async def`
(goroutines and workers replace them), `On` has no attribute selectors,
and `CSS_PATH` file watching is left to the app (read files in `CSS()`).

## The tui package

The rest of this guide describes `tui`, the lighter layer the `ui` package
builds on. It suits programs that keep their state in their own types and
react to one channel of events.

### A tui counter

[`examples/app_counter`](../bindings/go/examples/app_counter/main.go)
mirrors the Python [`app_counter.py`](../examples/python/app_counter.py)
and draws the same frames byte for byte:

```go
func Options() []tui.Option {
	return []tui.Option{
		tui.WithTitle("Counter"),
		tui.WithStylesheet("#value { color: $accent; }"),
		tui.WithBinding("q", "quit", "Quit"),
		tui.WithBinding("+", "increment", "Add"),
	}
}

func View(count int) tui.Node {
	return tui.Column(
		tui.Column(
			tui.Label(strconv.Itoa(count)).ID("value"),
			tui.Row(tui.Button("-").ID("dec"), tui.Button("+").ID("inc")),
		),
		tui.Footer(),
	)
}

func (counter *Counter) Handle(event tui.Event) error {
	switch event := event.(type) {
	case tui.Action: // the "+" binding
		if event.Name == "increment" {
			counter.Count++
		}
	case tui.ButtonPressed:
		if event.ID == "inc" {
			counter.Count++
		} else if event.ID == "dec" {
			counter.Count--
		}
	default:
		return nil
	}
	return counter.App.SetText("value", strconv.Itoa(counter.Count))
}
```

`main` opens the app, mounts the view, runs the loop on a goroutine and
ranges over the events:

```go
app, err := tui.Open(Options()...)
if err != nil {
	return err
}
defer app.Close()
counter := &Counter{App: app}
if err := app.Mount(View(0)); err != nil {
	return err
}
done := make(chan error, 1)
go func() { done <- app.Run(ctx) }()
for event := range app.Events() {
	if err := counter.Handle(event); err != nil {
		return err
	}
}
return <-done
```

Run it from `bindings/go` with the same cgo flags as the other examples:

```sh
go run ./examples/app_counter             # q quits
go run ./examples/app_counter --headless  # scripted; prints the last frame
```

### Options

| Option | Effect |
| --- | --- |
| `WithHeadless()` | An in-memory session; inputs come from `App.Inject` or `tuitest.Pilot` |
| `WithSize(columns, rows)` | Headless screen size as two `int`s, 1 to 65535 each (default 80x24) |
| `WithTransportOptions(document)` | Open with a versioned [transport options](transport-protocol.md) document (mouse, inline viewports, backends) |
| `WithStylesheet(css)`, `WithStylesheetFile(path)` | Append Termite stylesheet source; a parse error fails `Open` with its byte offset |
| `WithTitle(title)` | The title a `Header` shows |
| `WithTheme(name)` | Switch to a built-in or registered theme |
| `WithToken(name, 0xRRGGBB)` | Register or override a color token such as `$accent` |
| `WithBinding(key, action, label)` | A global key binding: `"q"`, `"+"`, `"enter"`, `"f2"`, `"ctrl+s"`. The action `"quit"` ends `Run`; others arrive as `Action{Name}`. Labels show in the `Footer` |
| `WithEventBuffer(n)` | Capacity of the events channel (default 256) |
| `WithManualClock()` | Keep a headless clock still while `Run` waits |

Without `WithTheme`, `Open` registers the same color tokens as the Python
layer (`$accent`, `$primary`, `$surface`, ...; `tui.DefaultTokens()`
returns a copy), and `tui.BaseStylesheet` docks headers and footers. The default tokens are
fallbacks (ABI 1.137): switching to a theme later, for example with
`app.Call("switch_theme", map[string]any{"name": "light"})`, replaces all
of them, while `WithToken` colors are explicit overrides that every theme
keeps.

### Building scenes

Builders return a `tui.Node`; chainable methods return a modified copy, so
a node can be reused as a template:

| Builder | Node |
| --- | --- |
| `Label(text)`, `Static(text)` | A line of text |
| `Button(text)` | A push button; activation delivers `ButtonPressed` |
| `Row(children...)`, `Column(children...)` | Containers |
| `Input(value)`, `TextArea(text, rows)` | Editors; edits deliver `InputChanged`, Enter `InputSubmitted` |
| `Checkbox(label, checked)` | A check box; toggling delivers `Toggled` |
| `Table(columns, rows)` | A data table of strings; the cursor delivers `TableRowSelected` |
| `Chart(datasets, ChartOptions)` | A line or scatter chart, optionally live (`Capacity`, `Follow`, `TimeLabels`) and interactive |
| `Sparkline`, `ProgressBar`, `BigText`, `Rule`, `Header`, `Footer` | Content and chrome |
| `Custom(kind)` | Any other [scene-protocol](dashboard-protocol.md) kind; add fields with `Set` |

Methods: `ID`, `Class`, `Set(field, value)`, `Disabled`, `Tooltip`,
`BorderTitle`, `Append`, `Placeholder` and `Password`. `tui.JSON(node)`
shows the protocol tree a node mounts as.

Nodes are identified by string ids. The integer keys the protocol needs
are allocated by the app: a node with an id keeps the key of that id across
`Mount` calls, and a node without one keeps the key of its tree position.
Remounting a changed tree therefore keeps the runtime state of nodes that
stay, such as an editor's text and the focus.

### Updates

`Mount` resubmits the whole scene. For small changes, update nodes by id:

```go
app.Update(tui.SetText("status", "ready"), tui.SetTooltip("save", "Ctrl+S"))
app.SetText("value", "42")                      // one keyed update
app.AppendPoints("cpu", "load", tui.Point{X: t, Y: v}) // append_chart_points
app.SetBigText("clock", "12:30")
app.Focus("name")
value, _ := app.Value("name")                   // an editor's text
reply, _ := app.Call("notify", map[string]any{"message": "Saved"})
```

`Call` sends any other protocol operation and returns its raw JSON reply.

### The event loop

`Run(ctx)` polls for input, translates it into typed events and delivers
them on `Events()`. It returns:

- `nil` after delivering `Quit`, when Escape or Ctrl+C is pressed, a
  `"quit"` binding fires, or any goroutine calls `app.Quit()`;
- `ctx.Err()` when the context is cancelled. The cancellation wakes the
  blocking poll, so `Run` returns at once;
- an error when a call fails.

`Run` closes the events channel when it returns and may be called once per
app. `Close` stops a running loop and releases the session; no goroutine
outlives it.

| Event | When |
| --- | --- |
| `ButtonPressed{ID}` | A button was activated with Enter, Space or a click |
| `InputChanged{ID, Value}`, `InputSubmitted{ID, Value}` | An editor changed, or Enter was pressed in a field |
| `Toggled{ID, Selected}` | A choice control changed; `Checked()` for check boxes |
| `TableRowSelected{ID, Row, Column, Activated}` | A table cursor moved (or a row was chosen) |
| `ChartCursorMoved{ID, Cursor}` | An interactive chart's crosshair moved |
| `KeyPressed{Key, Modifiers, Target}` | A key press that no binding or button consumed |
| `Action{Name}` | A key binding fired |
| `Resize{Columns, Rows}` | The terminal was resized |
| `Posted{Value}` | A value sent with `App.Post` |
| `RuntimeEvent{Raw}` | A timer, worker or scroll completion from `poll_runtime` |
| `WidgetEvent{ID, Kind, Outcome}` | Any other widget outcome, verbatim |
| `Quit{}` | The app is ending; the last event |

### Goroutines

Every `App` method is safe for concurrent use:

- `Post(msg)` hands any Go value to the loop through `termite_post`; it
  never waits for the loop and arrives as `Posted{Value: msg}`, in order
  per goroutine. Values posted through the low-level `termite.Waker`
  arrive with their `Tag` and `Payload`.
- `Wake()` and `Quit()` use `termite_wake` and are safe at any time.
- Any other call made while `Run` is active is queued for the loop
  goroutine, which the call wakes, so `SetText` from a worker goroutine
  completes without waiting for the poll timeout. Calling the app from
  inside the `range app.Events()` body is fine too: the loop serves calls
  while it waits for the consumer.

The low-level `app.Session()` calls do wait for the loop's current poll
(up to one second); prefer the `App` methods and `Call` while `Run` is
active.

[`examples/live_chart`](../bindings/go/examples/live_chart/main.go) streams
samples from a producer goroutine:

```go
go func() {
	for range ticker.C {
		app.Post(Sample{Seconds: elapsed(), Load: measure()})
	}
}()
for event := range app.Events() {
	if posted, ok := event.(tui.Posted); ok {
		sample := posted.Value.(Sample)
		app.AppendPoints("load", "load", tui.Point{X: sample.Seconds, Y: sample.Load})
	}
}
```

### Testing

`tui/tuitest` drives a headless app without `Run` and compares frames with
snapshot files through [`termitetest`](testing.md):

```go
func TestCounter(t *testing.T) {
	app, _ := tui.Open(append(Options(), tui.WithHeadless(), tui.WithSize(40, 6))...)
	defer app.Close()
	counter := &Counter{App: app}
	app.Mount(View(0))
	pilot := tuitest.New(t, app)
	for _, event := range pilot.Press("+", "+") {
		counter.Handle(event)
	}
	tuitest.AssertSnapshot(t, app, "counter_two")
	pilot.Click("#dec")
}
```

`Press`, `Type`, `Click(selector)`, `Resize` and `Advance(duration)` return
the events each input produced; `ScreenText` returns the frame's text.
`Text(text)` sends committed text that no single key carries and
`Compose(phase, text, caret)` one input-method composition step
(`tui.ComposeStart`, `ComposeUpdate`, `ComposeCommit`, `ComposeCancel`;
`caret` is a byte offset, negative for the end). The focused `Input` or
`TextArea` shows the preedit until the commit, which arrives as one
`InputChanged`; `App.Preedit(id)` reads the open composition. Outside
tests, `app.Inject(tui.Compose(...))` and `app.Inject(tui.Text(...))`
send the same inputs, for example from a GUI host's input method. The
counter example's test compares its frames with the Python counter's
snapshot files.
