// Package pilot holds the synchronous headless pilot that drives a ui app
// from tests. tuitest.StartHeadless and the deprecated ui.StartHeadless
// both wrap it, so the two stay identical until ui.Pilot is removed.
package pilot

import (
	"encoding/json"
	"fmt"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// App is what the pilot needs from a ui app; package ui implements it.
// Every method runs on the calling goroutine, which becomes the app's UI
// goroutine.
type App interface {
	// Call sends one protocol request directly, bypassing the app.
	Call(op string, fields map[string]any) (json.RawMessage, error)
	// Inject injects one input without handling it.
	Inject(input map[string]any) error
	// Step handles one injected input and everything queued.
	Step() error
	// Pause handles everything queued without new input.
	Pause() error
	// Busy reports a running worker or a queued App.Do call.
	Busy() bool
	// Exited reports whether the app asked to exit.
	Exited() bool
	// Close exits the app and returns its Exit result.
	Close() (any, error)
	// Closed reports a closed app; Call and Inject then fail.
	Closed() bool
	// FindKey returns the runtime key of the first mounted widget on the
	// active screen that matches selector.
	FindKey(selector string) (uint64, error)
}

// Start opens a headless app with a manual clock; package ui sets it.
// root is a ui.AppElement and options a []ui.RunOption. It returns the
// *ui.App, the pilot and the deprecated *ui.Pilot of the same app.
var Start func(root any, columns, rows int, options any) (app any, pilot *Pilot, legacy any, err error)

// Pilot drives a headless app: every input runs the app's handlers before
// the method returns, and the session clock moves only through Advance.
type Pilot struct {
	app App
}

// New returns a pilot for app.
func New(app App) *Pilot { return &Pilot{app: app} }

// Call sends one protocol request directly, bypassing the app.
func (p *Pilot) Call(op string, fields map[string]any) (json.RawMessage, error) {
	return p.app.Call(op, fields)
}

// Send injects one input and lets the app handle it. It reports false when
// the session refused the input.
func (p *Pilot) Send(input map[string]any) (bool, error) {
	if p.app.Closed() {
		return false, p.app.Inject(input)
	}
	if err := p.app.Inject(input); err != nil {
		return false, nil
	}
	return true, p.app.Step()
}

// Press presses keys by name ("q", "+", "enter", "ctrl+p").
func (p *Pilot) Press(keys ...string) error {
	for _, key := range keys {
		shortcut, err := tui.ParseKey(key)
		if err != nil {
			return err
		}
		modifiers := shortcut["modifiers"]
		if modifiers == nil {
			modifiers = map[string]any{}
		}
		if _, err := p.Send(map[string]any{"kind": "key", "key": shortcut["key"], "phase": "press", "modifiers": modifiers}); err != nil {
			return err
		}
	}
	return nil
}

// Type presses each character of text.
func (p *Pilot) Type(text string) error {
	for _, character := range text {
		if _, err := p.Send(map[string]any{"kind": "key", "key": map[string]any{"character": string(character)},
			"phase": "press", "modifiers": map[string]any{}}); err != nil {
			return err
		}
	}
	return nil
}

// Paste pastes text into the focused control.
func (p *Pilot) Paste(text string) error {
	_, err := p.Send(map[string]any{"kind": "paste", "text": text})
	return err
}

// Resize changes the screen size.
func (p *Pilot) Resize(columns, rows int) error {
	_, err := p.Send(map[string]any{"kind": "resize", "columns": columns, "rows": rows})
	return err
}

// Click clicks the middle of the first widget on the active screen that
// matches selector.
func (p *Pilot) Click(selector string) error {
	key, err := p.app.FindKey(selector)
	if err != nil {
		return err
	}
	return p.ClickKey(key)
}

// ClickKey clicks the middle of the mounted node with this runtime key.
func (p *Pilot) ClickKey(key uint64) error {
	column, row, err := p.point(key)
	if err != nil {
		return err
	}
	for _, pointer := range []map[string]any{{"down": "left"}, {"up": "left"}} {
		if _, err := p.Send(map[string]any{"kind": "pointer", "column": column, "row": row, "pointer": pointer}); err != nil {
			return err
		}
	}
	return nil
}

func (p *Pilot) point(key uint64) (int, int, error) {
	reply, err := p.Call("inspect", nil)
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
		if entry.Key != key {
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
	return 0, 0, fmt.Errorf("ui: node %d is not visible", key)
}

// Advance moves the session clock forward and runs the timers that fell due.
func (p *Pilot) Advance(duration time.Duration) error {
	if _, err := p.Call("advance_clock", map[string]any{"millis": (duration + time.Millisecond/2) / time.Millisecond}); err != nil {
		return err
	}
	return p.Pause()
}

// Pause handles everything queued without new input: App.Do calls from
// workers, messages, timers that fell due and repaints.
func (p *Pilot) Pause() error { return p.app.Pause() }

// WaitForWorkers waits until no worker runs, handling what they post, or
// until timeout.
func (p *Pilot) WaitForWorkers(timeout time.Duration) error {
	deadline := time.Now().Add(timeout)
	for {
		if err := p.Pause(); err != nil {
			return err
		}
		if !p.app.Busy() {
			return p.Pause()
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("ui: workers still running after %v", timeout)
		}
		time.Sleep(time.Millisecond)
	}
}

// WaitFor handles queued work until cond (checked on the UI goroutine)
// holds, or fails after timeout.
func (p *Pilot) WaitFor(timeout time.Duration, cond func() bool) error {
	deadline := time.Now().Add(timeout)
	for {
		if err := p.Pause(); err != nil {
			return err
		}
		if cond() {
			return nil
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("ui: condition not met within %v", timeout)
		}
		time.Sleep(time.Millisecond)
	}
}

// SnapshotText returns the current frame as snapshot text.
func (p *Pilot) SnapshotText() (string, error) {
	reply, err := p.Call("snapshot_text", nil)
	if err != nil {
		return "", err
	}
	var snapshot struct {
		Text string `json:"text"`
	}
	err = json.Unmarshal(reply, &snapshot)
	return snapshot.Text, err
}

// Exited reports whether the app asked to exit.
func (p *Pilot) Exited() bool { return p.app.Exited() }

// Close exits the app, cancels and waits for its workers and closes the
// session. It returns the Exit result and any failure.
func (p *Pilot) Close() (any, error) { return p.app.Close() }
