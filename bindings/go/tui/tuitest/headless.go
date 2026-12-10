package tuitest

import (
	"encoding/json"
	"fmt"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
	"github.com/vanedaltro/termite/bindings/go/tui/internal/pilot"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// HeadlessPilot drives a ui app headless without a loop goroutine: every
// input runs the app's handlers on the calling goroutine before the method
// returns, and the session clock moves only through Advance, so timers are
// deterministic. Its methods return errors; RunTest wraps it for Go tests
// and fails the test instead. A HeadlessPilot is the UI goroutine of its
// app: call its methods from one goroutine.
type HeadlessPilot struct {
	app    *ui.App
	core   *pilot.Pilot
	legacy any
}

// StartHeadless mounts root on a headless session of columns x rows with a
// manual clock and returns a pilot. Close it to exit the app. Extra
// options such as ui.WithScreenReader apply too.
func StartHeadless(root ui.AppElement, columns, rows int, options ...ui.RunOption) (*HeadlessPilot, error) {
	app, core, legacy, err := pilot.Start(root, columns, rows, options)
	if err != nil {
		return nil, err
	}
	return &HeadlessPilot{app: app.(*ui.App), core: core, legacy: legacy}, nil
}

// App returns the app under test.
func (p *HeadlessPilot) App() *ui.App { return p.app }

// Call sends one protocol request directly, bypassing the app.
func (p *HeadlessPilot) Call(op string, fields map[string]any) (json.RawMessage, error) {
	return p.core.Call(op, fields)
}

// Send injects one input and lets the app handle it. It reports false when
// the session refused the input.
func (p *HeadlessPilot) Send(input map[string]any) (bool, error) { return p.core.Send(input) }

// Press presses keys by name ("q", "+", "enter", "ctrl+p").
func (p *HeadlessPilot) Press(keys ...string) error { return p.core.Press(keys...) }

// Type presses each character of text.
func (p *HeadlessPilot) Type(text string) error { return p.core.Type(text) }

// Paste pastes text into the focused control.
func (p *HeadlessPilot) Paste(text string) error { return p.core.Paste(text) }

// Resize changes the screen size.
func (p *HeadlessPilot) Resize(columns, rows int) error { return p.core.Resize(columns, rows) }

// Click clicks the middle of the first widget on the active screen that
// matches selector.
func (p *HeadlessPilot) Click(selector string) error { return p.core.Click(selector) }

// ClickElement clicks the middle of a mounted widget.
func (p *HeadlessPilot) ClickElement(element ui.Element) error {
	keyed, ok := element.(interface{ Key() uint64 })
	if !ok || keyed.Key() == 0 {
		return fmt.Errorf("ui: %v is not mounted", element)
	}
	return p.core.ClickKey(keyed.Key())
}

// Advance moves the session clock forward and runs the timers that fell due.
func (p *HeadlessPilot) Advance(duration time.Duration) error { return p.core.Advance(duration) }

// Pause handles everything queued without new input: App.Do calls from
// workers, messages, timers that fell due and repaints.
func (p *HeadlessPilot) Pause() error { return p.core.Pause() }

// WaitForWorkers waits until no worker runs, handling what they post, or
// until timeout.
func (p *HeadlessPilot) WaitForWorkers(timeout time.Duration) error {
	return p.core.WaitForWorkers(timeout)
}

// WaitFor handles queued work until cond (checked on the UI goroutine)
// holds, or fails after timeout. Use it to wait for goroutines.
func (p *HeadlessPilot) WaitFor(timeout time.Duration, cond func() bool) error {
	return p.core.WaitFor(timeout, cond)
}

// SnapshotText returns the current frame as snapshot text.
func (p *HeadlessPilot) SnapshotText() (string, error) { return p.core.SnapshotText() }

// Exited reports whether the app asked to exit.
func (p *HeadlessPilot) Exited() bool { return p.core.Exited() }

// Close exits the app, cancels and waits for its workers and closes the
// session. It returns the Exit result and any failure.
func (p *HeadlessPilot) Close() (any, error) { return p.core.Close() }

// AccessibilityTree returns the active screen's accessibility tree without
// cell bounds.
func (p *HeadlessPilot) AccessibilityTree() (tui.AccessibilityTree, error) {
	return p.app.Session().AccessibilityTree(false)
}

// AccessibilityText returns the linear rendering a screen reader hears.
func (p *HeadlessPilot) AccessibilityText() (string, error) {
	return p.app.Session().AccessibilityText(0)
}

// AccessibilityEvents returns the tree changes and announcements since the
// previous call; the first call starts the comparison.
func (p *HeadlessPilot) AccessibilityEvents() (tui.AccessibilityEvents, error) {
	return p.app.Session().AccessibilityEvents()
}

// Accessible returns the accessibility node of the first widget matching
// selector.
func (p *HeadlessPilot) Accessible(selector string) (tui.AccessibleNode, error) {
	element, err := ui.QueryOne[ui.Element](p.app, selector)
	if err != nil {
		return tui.AccessibleNode{}, err
	}
	return p.AccessibleElement(element)
}

// AccessibleElement returns the accessibility node of a mounted widget.
func (p *HeadlessPilot) AccessibleElement(element ui.Element) (tui.AccessibleNode, error) {
	keyed, ok := element.(interface{ Key() uint64 })
	if !ok || keyed.Key() == 0 {
		return tui.AccessibleNode{}, ui.ErrNoMatches
	}
	var tree tui.AccessibilityTree
	reply, err := p.Call("accessibility_tree", map[string]any{"root": keyed.Key()})
	if err != nil {
		return tui.AccessibleNode{}, err
	}
	if err := json.Unmarshal(reply, &tree); err != nil {
		return tui.AccessibleNode{}, err
	}
	if len(tree.Nodes) == 0 {
		return tui.AccessibleNode{}, ui.ErrNoMatches
	}
	return tree.Nodes[0], nil
}

// ScreenReaderTranscript returns the lines the screen-reader mode wrote
// since the previous call (StartHeadless with ui.WithScreenReader).
func (p *HeadlessPilot) ScreenReaderTranscript() ([]tui.TranscriptLine, error) {
	return p.app.Session().ScreenReaderTranscript()
}
