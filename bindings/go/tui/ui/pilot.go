package ui

import (
	"context"
	"encoding/json"
	"fmt"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/internal/pilot"
)

func init() {
	pilot.Start = func(root any, columns, rows int, options any) (any, *pilot.Pilot, any, error) {
		element, ok := root.(AppElement)
		if !ok {
			return nil, nil, nil, fmt.Errorf("ui: %T is not an AppElement", root)
		}
		runOptions, _ := options.([]RunOption)
		app, core, err := startHeadless(element, columns, rows, runOptions)
		if err != nil {
			return nil, nil, nil, err
		}
		return app, core, &Pilot{app: app, core: core}, nil
	}
}

// startHeadless mounts root on a headless session of columns x rows with a
// manual clock and returns the app and its pilot.
func startHeadless(root AppElement, columns, rows int, options []RunOption) (*App, *pilot.Pilot, error) {
	app, err := open(root, append([]RunOption{WithHeadless(columns, rows), WithManualClock()}, options...))
	if err != nil {
		return nil, nil, err
	}
	if err := app.start(context.Background()); err != nil {
		_ = app.shutdown()
		return nil, nil, err
	}
	return app, pilot.New(pilotApp{app}), nil
}

// pilotApp is the pilot's view of an App.
type pilotApp struct{ app *App }

func (d pilotApp) Call(op string, fields map[string]any) (json.RawMessage, error) {
	if d.app.closed {
		return nil, ErrNotRunning
	}
	return d.app.session.Call(op, fields)
}

func (d pilotApp) Inject(input map[string]any) error {
	if d.app.closed {
		return ErrNotRunning
	}
	return d.app.session.Inject(input)
}

func (d pilotApp) Step() error {
	d.app.markUIGoroutine()
	return d.app.step(0)
}

func (d pilotApp) Pause() error {
	if d.app.closed {
		return ErrNotRunning
	}
	d.app.markUIGoroutine()
	d.app.process(nil)
	return d.app.failed()
}

func (d pilotApp) Busy() bool { return len(d.app.workers.snapshot()) > 0 || d.app.hasCalls() }

func (d pilotApp) Exited() bool { return d.app.exiting() }

func (d pilotApp) Closed() bool { return d.app.closed }

func (d pilotApp) Close() (any, error) {
	if d.app.closed {
		return d.app.outcome()
	}
	d.app.markUIGoroutine()
	if err := d.app.shutdown(); err != nil {
		return nil, err
	}
	return d.app.outcome()
}

func (d pilotApp) FindKey(selectorText string) (uint64, error) {
	element, err := QueryOne[Element](d.app, selectorText)
	if err != nil {
		return 0, err
	}
	return mountedKey(element)
}

func mountedKey(element Element) (uint64, error) {
	w := element.widget()
	if w.key == 0 {
		return 0, fmt.Errorf("ui: %v is not mounted", w)
	}
	return w.key, nil
}

// Pilot drives a headless app from tests without a loop goroutine.
//
// Deprecated: Use tuitest.StartHeadless, which returns a
// tuitest.HeadlessPilot with the same methods. Pilot will be removed in
// 0.7.
type Pilot struct {
	app  *App
	core *pilot.Pilot
}

// StartHeadless mounts root on a headless session of columns x rows with a
// manual clock and returns a Pilot.
//
// Deprecated: Use tuitest.StartHeadless. StartHeadless will be removed in
// 0.7.
func StartHeadless(root AppElement, columns, rows int, options ...RunOption) (*Pilot, error) {
	app, core, err := startHeadless(root, columns, rows, options)
	if err != nil {
		return nil, err
	}
	return &Pilot{app: app, core: core}, nil
}

// App returns the app under test.
func (p *Pilot) App() *App { return p.app }

// Call sends one protocol request directly, bypassing the app.
func (p *Pilot) Call(op string, fields map[string]any) (json.RawMessage, error) {
	return p.core.Call(op, fields)
}

// Send injects one input and lets the app handle it. It reports false when
// the session refused the input.
func (p *Pilot) Send(input map[string]any) (bool, error) { return p.core.Send(input) }

// Press presses keys by name ("q", "+", "enter", "ctrl+p").
func (p *Pilot) Press(keys ...string) error { return p.core.Press(keys...) }

// Type presses each character of text.
func (p *Pilot) Type(text string) error { return p.core.Type(text) }

// Paste pastes text into the focused control.
func (p *Pilot) Paste(text string) error { return p.core.Paste(text) }

// Resize changes the screen size.
func (p *Pilot) Resize(columns, rows int) error { return p.core.Resize(columns, rows) }

// Click clicks the middle of the first widget on the active screen that
// matches selector.
func (p *Pilot) Click(selectorText string) error { return p.core.Click(selectorText) }

// ClickElement clicks the middle of a mounted widget.
func (p *Pilot) ClickElement(element Element) error {
	key, err := mountedKey(element)
	if err != nil {
		return err
	}
	return p.core.ClickKey(key)
}

// Advance moves the session clock forward and runs the timers that fell due.
func (p *Pilot) Advance(duration time.Duration) error { return p.core.Advance(duration) }

// Pause handles everything queued without new input.
func (p *Pilot) Pause() error { return p.core.Pause() }

// WaitForWorkers waits until no worker runs, handling what they post, or
// until timeout.
func (p *Pilot) WaitForWorkers(timeout time.Duration) error { return p.core.WaitForWorkers(timeout) }

// WaitFor handles queued work until cond holds, or fails after timeout.
func (p *Pilot) WaitFor(timeout time.Duration, cond func() bool) error {
	return p.core.WaitFor(timeout, cond)
}

// SnapshotText returns the current frame as snapshot text.
func (p *Pilot) SnapshotText() (string, error) { return p.core.SnapshotText() }

// Exited reports whether the app asked to exit.
func (p *Pilot) Exited() bool { return p.core.Exited() }

// Close exits the app, cancels and waits for its workers and closes the
// session. It returns the Exit result and any failure.
func (p *Pilot) Close() (any, error) { return p.core.Close() }
