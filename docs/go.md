# Go applications

The Go module `github.com/vanedaltro/termite/bindings/go` has two layers:

- `termite` is the low-level binding. It mirrors the C ABI: `Open`,
  `Runtime` for scene-protocol requests, `Poll`, `Waker` and the snapshot
  calls. It stays supported and unchanged.
- `tui` is an idiomatic layer on top of it. Functional options open the
  session, a declarative builder describes the scene with string ids,
  `Run` owns the event loop until a `context.Context` ends, typed events
  arrive on a channel, and `Post` sends Go values to the app from any
  goroutine.

`tui` is pure Go over `termite.Session.Runtime`. It needs the same cgo
setup as the low-level binding (see the [installation guide](install.md#go))
and ABI 1.136, which added the wakeable event loop. With a release, the
installer command fetches the matching prebuilt library and prints that
setup ([prebuilt packages](install.md#go-module-and-installer)):

```sh
eval "$(go run github.com/vanedaltro/termite/bindings/go/cmd/termite-install@vVERSION)"
```

## A counter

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

## Options

| Option | Effect |
| --- | --- |
| `WithHeadless()` | An in-memory session; inputs come from `App.Inject` or `tuitest.Pilot` |
| `WithSize(columns, rows)` | Headless screen size (default 80x24) |
| `WithTransportOptions(document)` | Open with a versioned [transport options](transport-protocol.md) document (mouse, inline viewports, backends) |
| `WithStylesheet(css)`, `WithStylesheetFile(path)` | Append Termite stylesheet source; a parse error fails `Open` with its byte offset |
| `WithTitle(title)` | The title a `Header` shows |
| `WithTheme(name)` | Switch to a built-in or registered theme |
| `WithToken(name, 0xRRGGBB)` | Register or override a color token such as `$accent` |
| `WithBinding(key, action, label)` | A global key binding: `"q"`, `"+"`, `"enter"`, `"f2"`, `"ctrl+s"`. The action `"quit"` ends `Run`; others arrive as `Action{Name}`. Labels show in the `Footer` |
| `WithEventBuffer(n)` | Capacity of the events channel (default 256) |
| `WithManualClock()` | Keep a headless clock still while `Run` waits |

Without `WithTheme`, `Open` registers the same color tokens as the Python
layer (`$accent`, `$primary`, `$surface`, ...; see `tui.DefaultTokens`),
and `tui.BaseStylesheet` docks headers and footers.

## Building scenes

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

## Updates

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

## The event loop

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

## Goroutines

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

## Testing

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
the events each input produced; `ScreenText` returns the frame's text. The
counter example's test compares its frames with the Python counter's
snapshot files.

## Compared with the Python layer

The Python [application layer](python-apps.md) has widget classes,
reactive attributes, message bubbling and screens. The Go layer is
deliberately smaller: state lives in your own types, events arrive on one
channel, and the remaining protocol (screens, timers, workers, themes)
stays reachable through `Call`. Both draw identical frames for the same
scene.
