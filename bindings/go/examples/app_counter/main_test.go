package main

import (
	"context"
	"path/filepath"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
)

// The Python counter's snapshots: the Go port must draw the same frames.
var pythonSnapshots = filepath.Join("..", "..", "..", "..", "tests", "python", "snapshots")

func open(t *testing.T) *Counter {
	t.Helper()
	app, err := tui.Open(append(Options(), tui.WithHeadless(), tui.WithSize(40, 6))...)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { app.Close() })
	if err := app.Mount(View(0)); err != nil {
		t.Fatal(err)
	}
	return &Counter{App: app}
}

func TestTheCounterDrawsThePythonFrames(t *testing.T) {
	counter := open(t)
	pilot := tuitest.New(t, counter.App)
	never := termitetest.Options{Dir: pythonSnapshots, Update: termitetest.Never}
	tuitest.AssertSnapshot(t, counter.App, "app_counter_start", never)
	for _, event := range pilot.Press("+", "+") {
		if err := counter.Handle(event); err != nil {
			t.Fatal(err)
		}
	}
	if counter.Count != 2 {
		t.Fatalf("count %d after two presses", counter.Count)
	}
	tuitest.AssertSnapshot(t, counter.App, "app_counter_two", never)
	events := pilot.Click("#dec")
	pressed := false
	for _, event := range events {
		if event == (tui.ButtonPressed{ID: "dec", Key: mustKey(t, counter.App, "dec")}) {
			pressed = true
		}
		if err := counter.Handle(event); err != nil {
			t.Fatal(err)
		}
	}
	if !pressed || counter.Count != 1 {
		t.Fatalf("click on #dec: events %#v, count %d", events, counter.Count)
	}
	if text := pilot.ScreenText(); text[:2] != "1 " {
		t.Fatalf("screen %q", text)
	}
	quit := pilot.Press("q")
	if len(quit) != 1 || quit[0] != (tui.Quit{}) {
		t.Fatalf("q delivered %#v", quit)
	}
}

func mustKey(t *testing.T, app *tui.App, id string) uint64 {
	t.Helper()
	key, ok := app.Key(id)
	if !ok {
		t.Fatalf("no key for %q", id)
	}
	return key
}

func TestTheHeadlessRunEndsOnQuit(t *testing.T) {
	if err := run(context.Background(), true); err != nil {
		t.Fatal(err)
	}
}
