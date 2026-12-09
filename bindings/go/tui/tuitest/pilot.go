// Package tuitest drives headless tui apps from Go tests and compares their
// frames with snapshot files through the termitetest package.
//
//	app, _ := tui.Open(tui.WithHeadless(), tui.WithSize(40, 6))
//	defer app.Close()
//	pilot := tuitest.New(t, app)
//	events := pilot.Press("+")
//	pilot.Click("#dec")
//	tuitest.AssertSnapshot(t, app, "counter")
//
// A Pilot injects one input at a time and runs App.Step, so it must not be
// used while App.Run owns the loop.
package tuitest

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui"
)

// Pilot sends input to a headless app and returns the events it produced.
type Pilot struct {
	t   testing.TB
	app *tui.App
}

// New returns a pilot for a headless app; it fails the test otherwise.
func New(t testing.TB, app *tui.App) *Pilot {
	t.Helper()
	if !app.Headless() {
		t.Fatal("tuitest: the app must be opened with tui.WithHeadless()")
	}
	return &Pilot{t: t, app: app}
}

// Send injects one protocol input and returns the events it produced.
func (pilot *Pilot) Send(input map[string]any) []tui.Event {
	pilot.t.Helper()
	if err := pilot.app.Inject(input); err != nil {
		pilot.t.Fatal(err)
	}
	return pilot.Pause()
}

// Pause handles everything already queued (posted messages, timers) and
// returns the events.
func (pilot *Pilot) Pause() []tui.Event {
	pilot.t.Helper()
	events, err := pilot.app.Step(0)
	if err != nil {
		pilot.t.Fatal(err)
	}
	return events
}

// Press presses keys given by name ("q", "+", "enter", "ctrl+s") and
// returns all resulting events in order.
func (pilot *Pilot) Press(keys ...string) []tui.Event {
	pilot.t.Helper()
	var events []tui.Event
	for _, key := range keys {
		input, err := KeyInput(key)
		if err != nil {
			pilot.t.Fatal(err)
		}
		events = append(events, pilot.Send(input)...)
	}
	return events
}

// Type presses each character of text.
func (pilot *Pilot) Type(text string) []tui.Event {
	pilot.t.Helper()
	var events []tui.Event
	for _, character := range text {
		events = append(events, pilot.Send(map[string]any{"kind": "key",
			"key": map[string]any{"character": string(character)}, "phase": "press"})...)
	}
	return events
}

// Text sends committed text that no single key carries, such as an emoji
// or an input-method commit, as one input.
func (pilot *Pilot) Text(text string) []tui.Event {
	pilot.t.Helper()
	return pilot.Send(tui.Text(text))
}

// Compose sends one input-method composition step to the focused Input or
// TextArea; caret is a byte offset into text, or negative for the end.
func (pilot *Pilot) Compose(phase tui.ComposePhase, text string, caret int) []tui.Event {
	pilot.t.Helper()
	return pilot.Send(tui.Compose(phase, text, caret))
}

// Resize changes the headless screen size.
func (pilot *Pilot) Resize(columns, rows int) []tui.Event {
	pilot.t.Helper()
	return pilot.Send(map[string]any{"kind": "resize", "columns": columns, "rows": rows})
}

// Advance moves the session clock forward and handles the timers that fell due.
func (pilot *Pilot) Advance(duration time.Duration) []tui.Event {
	pilot.t.Helper()
	if _, err := pilot.app.Call("advance_clock", map[string]any{"millis": duration.Milliseconds()}); err != nil {
		pilot.t.Fatal(err)
	}
	return pilot.Pause()
}

// Click presses and releases the left button in the middle of the first
// node matching a stylesheet selector, such as "#save".
func (pilot *Pilot) Click(selector string) []tui.Event {
	pilot.t.Helper()
	column, row, err := pilot.point(selector)
	if err != nil {
		pilot.t.Fatal(err)
	}
	var events []tui.Event
	for _, pointer := range []map[string]any{{"down": "left"}, {"up": "left"}} {
		events = append(events, pilot.Send(map[string]any{"kind": "pointer", "column": column,
			"row": row, "pointer": pointer})...)
	}
	return events
}

func (pilot *Pilot) point(selector string) (int, int, error) {
	reply, err := pilot.app.Call("query", map[string]any{"selector": selector})
	if err != nil {
		return 0, 0, err
	}
	var matched struct {
		Keys []uint64 `json:"keys"`
	}
	if err := json.Unmarshal(reply, &matched); err != nil {
		return 0, 0, err
	}
	if len(matched.Keys) == 0 {
		return 0, 0, fmt.Errorf("tuitest: no node matches %q", selector)
	}
	reply, err = pilot.app.Call("inspect", nil)
	if err != nil {
		return 0, 0, err
	}
	var inspected struct {
		Columns  int `json:"columns"`
		Rows     int `json:"rows"`
		Geometry []struct {
			Key    uint64 `json:"key"`
			Bounds [4]int `json:"bounds"`
			Clip   [4]int `json:"clip"`
		} `json:"geometry"`
	}
	if err := json.Unmarshal(reply, &inspected); err != nil {
		return 0, 0, err
	}
	for _, entry := range inspected.Geometry {
		if entry.Key != matched.Keys[0] {
			continue
		}
		left, top := max(entry.Bounds[0], entry.Clip[0]), max(entry.Bounds[1], entry.Clip[1])
		right := min(entry.Bounds[0]+entry.Bounds[2], entry.Clip[0]+entry.Clip[2])
		bottom := min(entry.Bounds[1]+entry.Bounds[3], entry.Clip[1]+entry.Clip[3])
		if right > left && bottom > top {
			column, row := left+(right-left-1)/2, top+(bottom-top-1)/2
			if column >= 0 && column < inspected.Columns && row >= 0 && row < inspected.Rows {
				return column, row, nil
			}
		}
	}
	return 0, 0, fmt.Errorf("tuitest: %q is not visible", selector)
}

// ScreenText returns the frame's symbols, one line per row, without styles.
func (pilot *Pilot) ScreenText() string {
	pilot.t.Helper()
	snapshot, err := pilot.app.SnapshotText()
	if err != nil {
		pilot.t.Fatal(err)
	}
	return ScreenText(snapshot)
}

// ScreenText extracts the text rows of snapshot text.
func ScreenText(snapshot string) string {
	lines := strings.Split(snapshot, "\n")
	var columns, rows int
	if len(lines) == 0 {
		return ""
	}
	if _, err := fmt.Sscanf(lines[0], "termite snapshot v1 %dx%d", &columns, &rows); err != nil {
		return ""
	}
	var out []string
	for index := 2; index < 2+rows && index < len(lines); index++ {
		line := lines[index]
		if len(line) >= 2 {
			line = line[len("|") : len(line)-len("|")]
		}
		out = append(out, line)
	}
	return strings.Join(out, "\n")
}

// KeyInput builds the protocol input for a key name, as Pilot.Press sends it.
func KeyInput(name string) (map[string]any, error) {
	shortcut, err := tui.ParseKey(name)
	if err != nil {
		return nil, err
	}
	input := map[string]any{"kind": "key", "key": shortcut["key"], "phase": "press"}
	if modifiers, ok := shortcut["modifiers"]; ok {
		input["modifiers"] = modifiers
	}
	return input, nil
}

// AssertSnapshot fails the test when the app's current frame differs from
// the stored snapshot name (see termitetest.AssertSnapshot for options).
func AssertSnapshot(t testing.TB, app *tui.App, name string, options ...termitetest.Options) {
	t.Helper()
	termitetest.AssertSnapshot(t, app.Session(), name, options...)
}
