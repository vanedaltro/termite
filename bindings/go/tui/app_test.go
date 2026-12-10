package tui_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"runtime"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
)

func open(t *testing.T, options ...tui.Option) *tui.App {
	t.Helper()
	app, err := tui.Open(append([]tui.Option{tui.WithHeadless(), tui.WithSize(30, 6)}, options...)...)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { app.Close() })
	return app
}

// running starts Run in a goroutine and returns its result channel.
func running(t *testing.T, app *tui.App, ctx context.Context) <-chan error {
	t.Helper()
	done := make(chan error, 1)
	go func() { done <- app.Run(ctx) }()
	return done
}

// waitRunning waits until Run owns the event loop (Step reports ErrRunning)
// instead of sleeping for a fixed time, which a loaded runner can outlast.
func waitRunning(t *testing.T, app *tui.App) {
	t.Helper()
	deadline := time.Now().Add(10 * time.Second)
	for {
		_, err := app.Step(0)
		if errors.Is(err, tui.ErrRunning) {
			return
		}
		if err != nil {
			t.Fatalf("Step before Run started: %v", err)
		}
		if time.Now().After(deadline) {
			t.Fatal("Run did not start within 10 s")
		}
		time.Sleep(5 * time.Millisecond)
	}
}

// next reads one event or fails after a timeout.
func next(t *testing.T, app *tui.App) tui.Event {
	t.Helper()
	select {
	case event, ok := <-app.Events():
		if !ok {
			t.Fatal("the events channel closed")
		}
		return event
	case <-time.After(10 * time.Second):
		t.Fatal("no event within 10 s")
	}
	return nil
}

func key(t *testing.T, name string) map[string]any {
	t.Helper()
	input, err := tuitest.KeyInput(name)
	if err != nil {
		t.Fatal(err)
	}
	return input
}

func TestOptionsAreValidated(t *testing.T) {
	for _, item := range []struct {
		option tui.Option
		want   string
	}{
		{tui.WithSize(0, 3), "must be positive"},
		{tui.WithSize(-1, 3), "must be positive"},
		{tui.WithSize(70000, 3), "larger than 65535x65535"},
		{tui.WithBinding("hyper+x", "go", ""), "unknown modifier"},
		{tui.WithBinding("x", "", ""), "needs an action"},
		{tui.WithEventBuffer(-1), "negative"},
		{tui.WithToken("accent", 0x1000000), "not 0xRRGGBB"},
		{tui.WithStylesheet("#value { color: $nope; }"), "stylesheet error at byte"},
		{tui.WithStylesheetFile("does/not/exist.tcss"), "exist.tcss"},
	} {
		app, err := tui.Open(tui.WithHeadless(), item.option)
		if err == nil {
			app.Close()
			t.Errorf("want %q, opened", item.want)
		} else if !strings.Contains(err.Error(), item.want) {
			t.Errorf("want %q, got %v", item.want, err)
		}
	}
}

func cellForeground(t *testing.T, app *tui.App, column, row int) uint32 {
	t.Helper()
	reply, err := app.Call("inspect_cell", map[string]any{"column": column, "row": row})
	if err != nil {
		t.Fatal(err)
	}
	var cell struct {
		Foreground uint32 `json:"foreground"`
	}
	if err := json.Unmarshal(reply, &cell); err != nil {
		t.Fatal(err)
	}
	return cell.Foreground
}

func TestOptionsConfigureTheSession(t *testing.T) {
	app := open(t, tui.WithSize(12, 3), tui.WithStylesheet("#v { color: $accent; }"),
		tui.WithToken("accent", 0x123456), tui.WithTitle("Demo"),
		tui.WithBinding("x", "explode", "Boom"))
	if err := app.Mount(tui.Column(tui.Label("hi").ID("v"), tui.Footer())); err != nil {
		t.Fatal(err)
	}
	text := tuitest.New(t, app).ScreenText()
	if text != "hi          \n            \nx Boom      " {
		t.Fatalf("screen %q", text)
	}
	if color := cellForeground(t, app, 0, 0); color != 0x01123456 {
		t.Fatalf("$accent resolved to %#x", color)
	}
	if err := app.Mount(tui.Column(tui.Header(), tui.Label("hi").ID("v"))); err != nil {
		t.Fatal(err)
	}
	if text := tuitest.New(t, app).ScreenText(); !strings.Contains(strings.Split(text, "\n")[0], "Demo") {
		t.Fatalf("the header lacks the title: %q", text)
	}
	if err := app.SetStylesheet("#v { color: $nope; }"); err == nil {
		t.Fatal("a bad stylesheet must fail")
	}
}

func TestKeysStayStableAcrossMounts(t *testing.T) {
	app := open(t)
	if err := app.Mount(tui.Column(tui.Label("a").ID("a"), tui.Input("typed").ID("field"))); err != nil {
		t.Fatal(err)
	}
	field, _ := app.Key("field")
	if err := app.Focus("field"); err != nil {
		t.Fatal(err)
	}
	pilot := tuitest.New(t, app)
	pilot.Type("!")
	// Insert a node before the field: its id keeps the key, so the runtime
	// keeps the field's edited value.
	if err := app.Mount(tui.Column(tui.Label("new"), tui.Label("a").ID("a"), tui.Input("typed").ID("field"))); err != nil {
		t.Fatal(err)
	}
	if again, _ := app.Key("field"); again != field {
		t.Fatalf("the field moved from key %d to %d", field, again)
	}
	if value, err := app.Value("field"); err != nil || value != "typed!" {
		t.Fatalf("value %q %v", value, err)
	}
	if err := app.SetText("missing", "x"); !errors.Is(err, tui.ErrUnknownID) {
		t.Fatalf("unknown id: %v", err)
	}
}

func TestTheEventChannelDeliversTypedEvents(t *testing.T) {
	app := open(t, tui.WithBinding("+", "increment", "Add"), tui.WithManualClock())
	err := app.Mount(tui.Column(
		tui.Button("Go").ID("go"),
		tui.Input("").ID("name"),
		tui.Checkbox("Agree", false).ID("agree"),
		tui.Table([]tui.TableColumn{{Header: "N"}}, [][]string{{"a"}, {"b"}}).ID("rows"),
	))
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := running(t, app, ctx)
	goKey, _ := app.Key("go")
	nameKey, _ := app.Key("name")

	send := func(input map[string]any) {
		t.Helper()
		if err := app.Inject(input); err != nil {
			t.Fatal(err)
		}
	}
	send(key(t, "enter"))
	if event := next(t, app); event != (tui.ButtonPressed{ID: "go", Key: goKey}) {
		t.Fatalf("enter on the button: %#v", event)
	}
	send(key(t, "+"))
	if event := next(t, app); event != (tui.Action{Name: "increment"}) {
		t.Fatalf("binding: %#v", event)
	}
	send(key(t, "tab"))
	if event := next(t, app); event != (tui.KeyPressed{Key: "tab", Target: "go"}) {
		t.Fatalf("tab: %#v", event)
	}
	send(key(t, "x"))
	if event := next(t, app); event != (tui.KeyPressed{Key: "x", Target: "name"}) {
		t.Fatalf("typing: %#v", event)
	}
	if event := next(t, app); event != (tui.InputChanged{ID: "name", Key: nameKey, Value: "x"}) {
		t.Fatalf("changed: %#v", event)
	}
	send(key(t, "enter"))
	next(t, app) // the key itself
	if event := next(t, app); event != (tui.InputSubmitted{ID: "name", Key: nameKey, Value: "x"}) {
		t.Fatalf("submitted: %#v", event)
	}
	send(key(t, "tab"))
	next(t, app)
	send(key(t, "space"))
	next(t, app)
	toggled, ok := next(t, app).(tui.Toggled)
	if !ok || toggled.ID != "agree" || !toggled.Checked() {
		t.Fatalf("checkbox: %#v", toggled)
	}
	send(key(t, "tab"))
	next(t, app)
	send(key(t, "down"))
	var row tui.TableRowSelected
	for row.ID == "" {
		if event, ok := next(t, app).(tui.TableRowSelected); ok {
			row = event
		}
	}
	if row.Row != 1 || row.Activated {
		t.Fatalf("table: %#v", row)
	}
	send(map[string]any{"kind": "resize", "columns": 20, "rows": 5})
	if event := next(t, app); event != (tui.Resize{Columns: 20, Rows: 5}) {
		t.Fatalf("resize: %#v", event)
	}
	send(key(t, "escape"))
	if event := next(t, app); event != (tui.Quit{}) {
		t.Fatalf("escape: %#v", event)
	}
	if err := <-done; err != nil {
		t.Fatalf("Run after quit: %v", err)
	}
	if _, open := <-app.Events(); open {
		t.Fatal("the events channel must close after Run")
	}
	if err := app.Run(ctx); !errors.Is(err, tui.ErrAlreadyRan) {
		t.Fatalf("second Run: %v", err)
	}
}

// settledGoroutines waits for the goroutine count to fall to at most want.
func settledGoroutines(want int) int {
	deadline := time.Now().Add(5 * time.Second)
	for {
		count := runtime.NumGoroutine()
		if count <= want || time.Now().After(deadline) {
			return count
		}
		time.Sleep(10 * time.Millisecond)
	}
}

func TestCancellingTheContextStopsRunWithoutLeaks(t *testing.T) {
	before := runtime.NumGoroutine()
	for round := 0; round < 3; round++ {
		app, err := tui.Open(tui.WithHeadless(), tui.WithSize(10, 2))
		if err != nil {
			t.Fatal(err)
		}
		ctx, cancel := context.WithCancel(context.Background())
		done := make(chan error, 1)
		go func() { done <- app.Run(ctx) }()
		if err := app.Mount(tui.Label("live")); err != nil { // served by the loop
			t.Fatal(err)
		}
		waitRunning(t, app)
		started := time.Now()
		cancel()
		select {
		case err := <-done:
			if !errors.Is(err, context.Canceled) {
				t.Fatalf("Run returned %v", err)
			}
		case <-time.After(5 * time.Second):
			t.Fatal("Run ignored the cancellation")
		}
		// The cancellation wakes the blocking poll instead of waiting it out.
		if elapsed := time.Since(started); elapsed > 900*time.Millisecond {
			t.Fatalf("cancellation took %v", elapsed)
		}
		for range app.Events() {
		}
		if err := app.Close(); err != nil {
			t.Fatal(err)
		}
		if err := app.Mount(tui.Label("x")); !errors.Is(err, tui.ErrClosed) {
			t.Fatalf("after close: %v", err)
		}
		if err := app.Post(1); !errors.Is(err, tui.ErrClosed) {
			t.Fatalf("post after close: %v", err)
		}
	}
	if after := settledGoroutines(before); after > before {
		buffer := make([]byte, 1<<16)
		t.Fatalf("goroutines: %d before, %d after\n%s", before, after, buffer[:runtime.Stack(buffer, true)])
	}
}

func TestCloseStopsARunningLoop(t *testing.T) {
	before := runtime.NumGoroutine()
	app, err := tui.Open(tui.WithHeadless())
	if err != nil {
		t.Fatal(err)
	}
	done := make(chan error, 1)
	go func() { done <- app.Run(context.Background()) }()
	waitRunning(t, app)
	if err := app.Close(); err != nil {
		t.Fatal(err)
	}
	if err := <-done; err != nil {
		t.Fatalf("Run after Close: %v", err)
	}
	if after := settledGoroutines(before); after > before {
		t.Fatalf("goroutines: %d before, %d after", before, after)
	}
}

type tick struct {
	sender, sequence int
}

func TestPostFromManyGoroutines(t *testing.T) {
	app := open(t)
	if err := app.Mount(tui.Label("posts")); err != nil {
		t.Fatal(err)
	}
	// Low-level session calls wait for Run's poll, so take the raw waker first.
	waker, err := app.Session().Waker()
	if err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := running(t, app, ctx)
	const senders, messages = 8, 250
	var group sync.WaitGroup
	for sender := 0; sender < senders; sender++ {
		group.Add(1)
		go func(sender int) {
			defer group.Done()
			for sequence := 0; sequence < messages; sequence++ {
				if err := app.Post(tick{sender, sequence}); err != nil {
					t.Error(err)
					return
				}
				if sequence%50 == 0 {
					if err := app.Wake(); err != nil {
						t.Error(err)
					}
				}
			}
		}(sender)
	}
	expected := make([]int, senders)
	for received := 0; received < senders*messages; received++ {
		posted, ok := next(t, app).(tui.Posted)
		if !ok {
			t.Fatalf("message %d is not Posted", received)
		}
		value, ok := posted.Value.(tick)
		if !ok || value.sequence != expected[value.sender] {
			t.Fatalf("message %d: %#v, want sequence %v", received, posted, expected)
		}
		expected[value.sender]++
	}
	group.Wait()
	// A raw post through the low-level waker keeps its tag and payload.
	if err := waker.Post(7, []byte("raw")); err != nil {
		t.Fatal(err)
	}
	raw, ok := next(t, app).(tui.Posted)
	if !ok || raw.Tag != 7 || raw.Payload == nil || *raw.Payload != "raw" || raw.Value != nil {
		t.Fatalf("raw post: %#v", raw)
	}
	app.Quit()
	if event := next(t, app); event != (tui.Quit{}) {
		t.Fatalf("Quit delivered %#v", event)
	}
	if err := <-done; err != nil {
		t.Fatal(err)
	}
}

func TestCallsFromOtherGoroutinesWakeTheLoop(t *testing.T) {
	app := open(t, tui.WithSize(12, 2))
	if err := app.Mount(tui.Column(tui.Label("0").ID("n"),
		tui.BigText("1").ID("big"))); err != nil {
		t.Fatal(err)
	}
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	done := running(t, app, ctx)
	waitRunning(t, app) // Step reports ErrRunning while Run owns the loop
	// Run now blocks in a poll of up to one second; the call wakes it.
	time.Sleep(50 * time.Millisecond)
	started := time.Now()
	if err := app.SetText("n", "woken"); err != nil {
		t.Fatal(err)
	}
	if elapsed := time.Since(started); elapsed > 500*time.Millisecond {
		t.Fatalf("an update waited %v for the loop's poll", elapsed)
	}
	var group sync.WaitGroup
	started = time.Now()
	for worker := 0; worker < 4; worker++ {
		group.Add(1)
		go func(worker int) {
			defer group.Done()
			for step := 0; step < 10; step++ {
				if err := app.SetText("n", fmt.Sprint(worker*100+step)); err != nil {
					t.Error(err)
				}
			}
		}(worker)
	}
	group.Wait()
	// Forty updates while Run blocks in one-second polls: each wakes the loop.
	if elapsed := time.Since(started); elapsed > 3*time.Second {
		t.Fatalf("updates took %v", elapsed)
	}
	if err := app.SetText("n", "done"); err != nil {
		t.Fatal(err)
	}
	if err := app.SetBigText("big", "2"); err != nil {
		t.Fatal(err)
	}
	text, err := app.SnapshotText()
	if err != nil || !strings.Contains(text, "|done        |") {
		t.Fatalf("frame %q %v", text, err)
	}
	cancel()
	if err := <-done; !errors.Is(err, context.Canceled) {
		t.Fatal(err)
	}
}

func TestChartsAppendPoints(t *testing.T) {
	app := open(t, tui.WithSize(14, 7))
	chart := tui.Chart([]tui.Dataset{{Name: "cpu"}}, tui.ChartOptions{
		Rows: 6, XMin: tui.Float(0), XMax: tui.Float(10), YMin: tui.Float(0), YMax: tui.Float(4),
		Capacity: 3, Follow: true, TimeLabels: "elapsed",
		Extra: map[string]any{"legend": nil, "y": map[string]any{"min": 0, "max": 4, "ticks": []string{"0", "4"}}},
	}).ID("cpu")
	if err := app.Mount(tui.Column(chart)); err != nil {
		t.Fatal(err)
	}
	if err := app.AppendPoints("cpu", "cpu", tui.Point{X: 0, Y: 0}, tui.Point{X: 5, Y: 4}, tui.Point{X: 10, Y: 0}); err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(tuitest.New(t, app).ScreenText(), "\n")
	want := []string{"4│     ··     ", " │   ··  ··   ", " │ ··      ·· ", "0│·          ·"}
	for index, line := range want {
		if lines[index] != line {
			t.Fatalf("row %d: %q, want %q\n%s", index, lines[index], line, strings.Join(lines, "\n"))
		}
	}
	if err := app.AppendPoints("cpu", 0, tui.Point{X: 15, Y: 4}); err != nil {
		t.Fatal(err)
	}
	key, _ := app.Key("cpu")
	reply, err := app.Call("widget_state", map[string]any{"key": key})
	if err != nil || !strings.Contains(string(reply), `"points":3`) {
		t.Fatalf("state %s %v", reply, err)
	}
	if err := app.AppendPoints("cpu", 1.5); err == nil {
		t.Fatal("a float dataset selector must fail")
	}
}

func TestDefaultTokensAndRolesReturnCopies(t *testing.T) {
	tokens := tui.DefaultTokens()
	panel := tokens["panel"]
	tokens["panel"] = 0
	delete(tokens, "accent")
	if again := tui.DefaultTokens(); again["panel"] != panel || again["accent"] == 0 {
		t.Fatalf("changing a returned map changed the defaults: %v", again)
	}
	roles := tui.Roles()
	first := roles[0]
	roles[0] = "bogus"
	if tui.Roles()[0] != first || tui.CheckRole("bogus") == nil {
		t.Fatal("changing the returned roles changed the accepted roles")
	}
}

func TestSwitchingThemeReplacesEveryDefaultToken(t *testing.T) {
	app := open(t, tui.WithSize(12, 2),
		tui.WithStylesheet("#p { color: $panel; }\n#a { color: $accent; }"),
		tui.WithToken("accent", 0x123456))
	if err := app.Mount(tui.Column(tui.Label("panel").ID("p"), tui.Label("accent").ID("a"))); err != nil {
		t.Fatal(err)
	}
	pilot := tuitest.New(t, app)
	pilot.ScreenText()
	if got := cellForeground(t, app, 0, 0); got != 0x01000000|tui.DefaultTokens()["panel"] {
		t.Fatalf("panel before switching: %#x", got)
	}
	if _, err := app.Call("switch_theme", map[string]any{"name": "light"}); err != nil {
		t.Fatal(err)
	}
	pilot.ScreenText()
	// DefaultTokens are fallbacks, so the light palette replaces them;
	// a WithToken color is an explicit override and stays.
	if got := cellForeground(t, app, 0, 0); got != 0x01E5EBF3 {
		t.Fatalf("panel after switching to light: %#x", got)
	}
	if got := cellForeground(t, app, 0, 1); got != 0x01123456 {
		t.Fatalf("explicit accent after switching: %#x", got)
	}
}
