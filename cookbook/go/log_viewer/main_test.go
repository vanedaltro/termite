package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

func appendTo(t *testing.T, path, text string) {
	t.Helper()
	file, err := os.OpenFile(path, os.O_APPEND|os.O_WRONLY, 0o644)
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	if _, err := file.WriteString(text); err != nil {
		t.Fatal(err)
	}
}

func expectScreen(t *testing.T, pilot *tuitest.AppPilot, present []string, absent []string) {
	t.Helper()
	screen := pilot.ScreenText()
	for _, text := range present {
		if !strings.Contains(screen, text) {
			t.Fatalf("%q is not on the screen:\n%s", text, screen)
		}
	}
	for _, text := range absent {
		if strings.Contains(screen, text) {
			t.Fatalf("%q is on the screen:\n%s", text, screen)
		}
	}
}

func TestLevelsAreReadFromTheLine(t *testing.T) {
	for line, want := range map[string]int{
		"2024-05-01 DEBUG starting": 0, "no level here": 1,
		"WARNING: disk at 91%": 2, "FATAL out of memory": 3,
	} {
		if got := LevelOf(line); got != want {
			t.Errorf("LevelOf(%q) = %d, want %d", line, got, want)
		}
	}
}

// The viewer follows a file, filters it, pauses and handles truncation.
// The session clock only moves through Advance, so polling is deterministic.
func TestFollowsFiltersAndPausesAFile(t *testing.T) {
	path := filepath.Join(t.TempDir(), "app.log")
	if err := os.WriteFile(path, []byte("INFO boot complete\nWARN cache cold\nERROR db timeout\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	viewer := NewLogViewer(&FileSource{Path: path})
	pilot := tuitest.RunTest(t, viewer, 80, 20)
	// The existing contents show at once.
	expectScreen(t, pilot, []string{"boot complete", "db timeout", "3 of 3 lines shown, following"}, nil)

	// Appended lines arrive on the next poll; an unfinished line waits.
	appendTo(t, path, "INFO request served\nINFO half a li")
	pilot.Advance(PollInterval)
	expectScreen(t, pilot, []string{"request served"}, []string{"half a li"})
	appendTo(t, path, "ne\n")
	pilot.Advance(PollInterval)
	expectScreen(t, pilot, []string{"half a line"}, nil)

	// The filter box has focus: typing narrows the view.
	pilot.Type("TIMEOUT")
	expectScreen(t, pilot, []string{"db timeout", "1 of 5 lines shown"}, []string{"boot complete"})
	for range "TIMEOUT" {
		pilot.Press("backspace")
	}
	expectScreen(t, pilot, []string{"5 of 5 lines shown"}, nil)

	// Pick ERROR in the level drop-down with the keyboard.
	ui.MustQueryOne[*ui.Select](viewer, "#level").Focus()
	pilot.Pause()
	pilot.Press("enter", "down", "down", "down", "enter")
	if viewer.MinLevel != 3 {
		t.Fatalf("minimum level %d", viewer.MinLevel)
	}
	expectScreen(t, pilot, []string{"db timeout"}, []string{"cache cold"})

	// F2 pauses: new lines wait until following resumes.
	pilot.Press("f2")
	expectScreen(t, pilot, []string{"paused"}, nil)
	appendTo(t, path, "ERROR disk full\n")
	pilot.Advance(4 * PollInterval)
	expectScreen(t, pilot, nil, []string{"disk full"})
	pilot.Press("f2")
	expectScreen(t, pilot, []string{"disk full", "following"}, nil)

	// A truncated (rotated) file is read again from the top.
	if err := os.WriteFile(path, []byte("ERROR fresh file\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	pilot.Advance(PollInterval)
	expectScreen(t, pilot, []string{"fresh file"}, nil)

	// F3 clears the history; new lines keep coming.
	pilot.Press("f3")
	expectScreen(t, pilot, []string{"0 of 0 lines shown"}, []string{"fresh file"})
}

func TestDemoStreamWithoutAFile(t *testing.T) {
	viewer := NewLogViewer(&DemoSource{})
	pilot := tuitest.RunTest(t, viewer, 80, 20)
	// Step the clock one tick at a time: a single long advance runs an
	// interval timer once, not once per period that passed.
	for range 3 {
		pilot.Advance(PollInterval)
	}
	// One read at mount and one per tick, two lines each.
	if len(viewer.Lines) != 8 {
		t.Fatalf("%d lines", len(viewer.Lines))
	}
	expectScreen(t, pilot, []string{"demo stream", "00008"}, nil)
	pilot.Press("ctrl+q")
	if !pilot.Exited() {
		t.Fatal("ctrl+q did not quit")
	}
}
