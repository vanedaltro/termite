package main

import (
	"context"
	"path/filepath"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/internal/parity"
	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

var (
	parityDir       = filepath.Join("..", "..", "..", "..", "tests", "parity")
	pythonSnapshots = filepath.Join("..", "..", "..", "..", "tests", "python", "snapshots")
)

// The Go port draws every frame of the shared script exactly as the Python
// counter does (tests/python/test_app_parity.py records them).
func TestTheCounterDrawsThePythonFrames(t *testing.T) {
	script, err := parity.LoadScript(filepath.Join(parityDir, "counter.json"))
	if err != nil {
		t.Fatal(err)
	}
	counter := NewCounter()
	frames := parity.ScriptFrames(t, counter, script, nil)
	parity.AssertFrames(t, filepath.Join(parityDir, "counter.frames"), frames)
	if got := counter.Count.Get(); got != 1 {
		t.Fatalf("count %d after the script", got)
	}
}

func TestTheCounterMatchesThePythonSnapshots(t *testing.T) {
	counter := NewCounter()
	pilot := tuitest.RunTest(t, counter, 40, 6)
	never := termitetest.Options{Dir: pythonSnapshots, Update: termitetest.Never}
	pilot.AssertSnapshot("app_counter_start", never)
	pilot.Press("+", "+")
	if counter.Count.Get() != 2 {
		t.Fatalf("count %d after two presses", counter.Count.Get())
	}
	pilot.AssertSnapshot("app_counter_two", never)
	pilot.Click("#dec")
	if counter.Count.Get() != 1 || pilot.ScreenText()[:2] != "1 " {
		t.Fatalf("count %d, screen %q", counter.Count.Get(), pilot.ScreenText())
	}
	pilot.Press("q")
	if !pilot.Exited() {
		t.Fatal("q did not exit")
	}
	result, err := pilot.Close()
	if result != nil || err != nil {
		t.Fatalf("result %v, error %v", result, err)
	}
}

func TestTheHeadlessRunPrintsTheCount(t *testing.T) {
	if err := run(context.Background(), true); err != nil {
		t.Fatal(err)
	}
}

var _ ui.AppElement = (*Counter)(nil)
