package main

import (
	"encoding/json"
	"path/filepath"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/internal/parity"
	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

var root = filepath.Join("..", "..", "..", "..")

// fakeClock moves with the session clock, as the Python test's clock does.
func fakeClock(t *testing.T) func(time.Duration) {
	now := 1000.0
	saved := Clock
	Clock = func() float64 { return now }
	t.Cleanup(func() { Clock = saved })
	return func(d time.Duration) { now += d.Seconds() }
}

// The Go port draws every frame of the shared script exactly as the Python
// stopwatch does (tests/python/test_app_parity.py records them).
func TestTheStopwatchDrawsThePythonFrames(t *testing.T) {
	advance := fakeClock(t)
	script, err := parity.LoadScript(filepath.Join(root, "tests", "parity", "stopwatch.json"))
	if err != nil {
		t.Fatal(err)
	}
	frames := parity.ScriptFrames(t, NewStopwatchApp(), script, advance)
	parity.AssertFrames(t, filepath.Join(root, "tests", "parity", "stopwatch.frames"), frames)
}

func TestTheStopwatchMatchesThePythonSnapshots(t *testing.T) {
	advance := fakeClock(t)
	app := NewStopwatchApp()
	pilot := tuitest.RunTest(t, app, 64, 24)
	never := termitetest.Options{Dir: filepath.Join(root, "tests", "python", "snapshots"), Update: termitetest.Never}
	stopwatches := ui.Query[*Stopwatch](app, "")
	if len(stopwatches) != 3 {
		t.Fatalf("%d stopwatches", len(stopwatches))
	}
	pilot.AssertSnapshot("stopwatch_start", never)
	pilot.Click(".start")
	if !stopwatches[0].HasClass("started") || stopwatches[1].HasClass("started") {
		t.Fatal("the first stopwatch did not start alone")
	}
	step := func(d time.Duration) { advance(d); pilot.Advance(d) }
	step(3250 * time.Millisecond)
	display := ui.MustQueryOne[*TimeDisplay](stopwatches[0], "TimeDisplay")
	if display.Value() != "00:00:03.25" {
		t.Fatalf("display %q", display.Value())
	}
	pilot.AssertSnapshot("stopwatch_running", never)
	pilot.Click(".stop")
	step(10 * time.Second)
	if display.Value() != "00:00:03.25" || stopwatches[0].HasClass("started") {
		t.Fatalf("a stopped stopwatch moved: %q", display.Value())
	}
	pilot.Click(".start")
	step(3725500 * time.Millisecond)
	if display.Value() != "01:02:08.75" {
		t.Fatalf("display %q", display.Value())
	}
	pilot.Click(".stop")
	pilot.Click(".reset")
	if display.Value() != "00:00:00.00" {
		t.Fatalf("display %q after reset", display.Value())
	}
	pilot.Press("a")
	if n := len(ui.Query[*Stopwatch](app, "")); n != 4 {
		t.Fatalf("%d stopwatches after a", n)
	}
	pilot.Press("r", "r")
	if n := len(ui.Query[*Stopwatch](app, "")); n != 2 {
		t.Fatalf("%d stopwatches after r r", n)
	}
	theme := func() string {
		var state struct {
			Name string `json:"name"`
		}
		if err := json.Unmarshal(pilot.Call("theme_state", nil), &state); err != nil {
			t.Fatal(err)
		}
		return state.Name
	}
	if theme() == "light" {
		t.Fatal("the app starts light")
	}
	pilot.Press("d")
	if theme() != "light" {
		t.Fatal("d did not switch to light")
	}
	pilot.AssertSnapshot("stopwatch_light", never)
	pilot.Press("q")
	if !pilot.Exited() {
		t.Fatal("q did not exit")
	}
}
