package ui

import (
	"context"
	"encoding/json"
	"fmt"

	"github.com/vanedaltro/termite/bindings/go/tui/internal/pilot"
)

func init() {
	pilot.Start = func(root any, columns, rows int, options any) (any, *pilot.Pilot, error) {
		element, ok := root.(AppElement)
		if !ok {
			return nil, nil, fmt.Errorf("ui: %T is not an AppElement", root)
		}
		runOptions, _ := options.([]RunOption)
		app, core, err := startHeadless(element, columns, rows, runOptions)
		if err != nil {
			return nil, nil, err
		}
		return app, core, nil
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
