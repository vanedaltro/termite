package main

import (
	"path/filepath"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/internal/parity"
	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

var root = filepath.Join("..", "..", "..", "..")

// The Go port draws every frame of the shared script exactly as the Python
// to-do app does (tests/python/test_app_parity.py records them).
func TestTheTodoListDrawsThePythonFrames(t *testing.T) {
	script, err := parity.LoadScript(filepath.Join(root, "tests", "parity", "todo.json"))
	if err != nil {
		t.Fatal(err)
	}
	frames := parity.ScriptFrames(t, NewTodo(), script, nil)
	parity.AssertFrames(t, filepath.Join(root, "tests", "parity", "todo.frames"), frames)
}

// The first steps also match the Rust tutorial's snapshot files.
func TestTheTodoListMatchesTheRustTutorial(t *testing.T) {
	app := NewTodo()
	pilot := tuitest.RunTest(t, app, 64, 18)
	pilot.AssertSnapshot("todo_start", termitetest.Options{
		Dir: filepath.Join(root, "tests", "python", "snapshots"), Update: termitetest.Never})
	pilot.Paste("Book the dentist")
	pilot.Press("enter")
	rust := termitetest.Options{Dir: filepath.Join(root, "crates", "termite", "tests", "snapshots"), Update: termitetest.Never}
	pilot.AssertSnapshot("tutorial_4_added", rust)
	pilot.Press("tab", "tab", "enter", "tab", "tab", "enter", "tab", "tab")
	pilot.AssertSnapshot("tutorial_4_scripted", rust)
	var titles []string
	var done []bool
	for _, task := range ui.Query[*Task](app, "") {
		titles = append(titles, task.Title)
		done = append(done, task.Done.Get())
	}
	if len(titles) != 4 || titles[3] != "Book the dentist" || !done[0] || done[1] || !done[2] || done[3] {
		t.Fatalf("tasks %v done %v", titles, done)
	}
	pilot.Press("escape")
	if !pilot.Exited() {
		t.Fatal("escape did not exit")
	}
}
