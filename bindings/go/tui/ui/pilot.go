package ui

import (
	"context"
	"encoding/json"
	"fmt"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// Pilot drives a headless app from tests without a loop goroutine: every
// input runs the app's handlers on the calling goroutine before the method
// returns, and the session clock moves only through Advance, so timers are
// deterministic. tuitest.RunTest wraps it for Go tests. A Pilot is the UI
// goroutine of its app: call its methods from one goroutine.
type Pilot struct {
	app *App
}

// StartHeadless mounts root on a headless session of columns x rows with a
// manual clock and returns a Pilot. Close it to exit the app. Extra
// options such as WithScreenReader apply too.
func StartHeadless(root AppElement, columns, rows int, options ...RunOption) (*Pilot, error) {
	app, err := open(root, append([]RunOption{WithHeadless(columns, rows), WithManualClock()}, options...))
	if err != nil {
		return nil, err
	}
	if err := app.start(context.Background()); err != nil {
		_ = app.shutdown()
		return nil, err
	}
	return &Pilot{app: app}, nil
}

// App returns the app under test.
func (p *Pilot) App() *App { return p.app }

// Call sends one protocol request directly, bypassing the app.
func (p *Pilot) Call(op string, fields map[string]any) (json.RawMessage, error) {
	if p.app.closed {
		return nil, ErrNotRunning
	}
	return p.app.session.Call(op, fields)
}

// Send injects one input and lets the app handle it. It reports false when
// the session refused the input.
func (p *Pilot) Send(input map[string]any) (bool, error) {
	if p.app.closed {
		return false, ErrNotRunning
	}
	if err := p.app.session.Inject(input); err != nil {
		return false, nil
	}
	return true, p.step()
}

func (p *Pilot) step() error {
	p.app.markUIGoroutine()
	return p.app.step(0)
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
func (p *Pilot) Click(selectorText string) error {
	element, err := QueryOne[Element](p.app, selectorText)
	if err != nil {
		return err
	}
	return p.ClickElement(element)
}

// ClickElement clicks the middle of a mounted widget.
func (p *Pilot) ClickElement(element Element) error {
	w := element.widget()
	if w.key == 0 {
		return fmt.Errorf("ui: %v is not mounted", w)
	}
	column, row, err := p.point(w.key)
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
func (p *Pilot) Pause() error {
	if p.app.closed {
		return ErrNotRunning
	}
	p.app.markUIGoroutine()
	p.app.process(nil)
	return p.app.failed()
}

// WaitForWorkers waits until no worker runs, handling what they post, or
// until timeout.
func (p *Pilot) WaitForWorkers(timeout time.Duration) error {
	deadline := time.Now().Add(timeout)
	for {
		if err := p.Pause(); err != nil {
			return err
		}
		if len(p.app.workers.snapshot()) == 0 && !p.app.hasCalls() {
			return p.Pause()
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("ui: workers still running after %v", timeout)
		}
		time.Sleep(time.Millisecond)
	}
}

// WaitFor handles queued work until cond (checked on the UI goroutine)
// holds, or fails after timeout. Use it to wait for goroutines.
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
func (p *Pilot) Exited() bool { return p.app.exiting() }

// Close exits the app, cancels and waits for its workers and closes the
// session. It returns the Exit result and any failure.
func (p *Pilot) Close() (any, error) {
	if p.app.closed {
		return p.app.outcome()
	}
	p.app.markUIGoroutine()
	if err := p.app.shutdown(); err != nil {
		return nil, err
	}
	return p.app.outcome()
}
