package tuitest

import (
	"encoding/json"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// AppPilot drives a ui app headless from a test, as Python's run_test
// does: every input runs the app's handlers before the call returns, and
// the session clock moves only through Advance. Failures fail the test.
//
//	pilot := tuitest.RunTest(t, NewCounter(), 40, 6)
//	pilot.Press("+")
//	pilot.Click("#dec")
//	pilot.AssertSnapshot("counter")
//
// The app exits when the test ends; RunTest's cleanup cancels and waits for
// its workers, so a test leaks no goroutines.
type AppPilot struct {
	t     testing.TB
	pilot *HeadlessPilot
	done  bool
}

// RunTest mounts root on a headless session of columns x rows and returns a
// pilot for it. Options such as ui.WithScreenReader apply to the session.
func RunTest(t testing.TB, root ui.AppElement, columns, rows int, options ...ui.RunOption) *AppPilot {
	t.Helper()
	pilot, err := StartHeadless(root, columns, rows, options...)
	if err != nil {
		t.Fatal(err)
	}
	p := &AppPilot{t: t, pilot: pilot}
	t.Cleanup(func() {
		if !p.done {
			if _, err := p.Close(); err != nil {
				t.Error(err)
			}
		}
	})
	return p
}

// App returns the app under test.
func (p *AppPilot) App() *ui.App { return p.pilot.App() }

// Headless returns the underlying HeadlessPilot, whose methods return
// errors instead of failing the test.
func (p *AppPilot) Headless() *HeadlessPilot { return p.pilot }

// Pilot returns the underlying deprecated ui.Pilot.
//
// Deprecated: Use [AppPilot.Headless]. Pilot will be removed in 0.7.
func (p *AppPilot) Pilot() *ui.Pilot { return p.pilot.legacy.(*ui.Pilot) }

func (p *AppPilot) check(err error) {
	p.t.Helper()
	if err != nil {
		p.t.Fatal(err)
	}
}

// Press presses keys by name ("q", "+", "enter", "ctrl+p").
func (p *AppPilot) Press(keys ...string) { p.t.Helper(); p.check(p.pilot.Press(keys...)) }

// Type presses each character of text.
func (p *AppPilot) Type(text string) { p.t.Helper(); p.check(p.pilot.Type(text)) }

// Paste pastes text into the focused control.
func (p *AppPilot) Paste(text string) { p.t.Helper(); p.check(p.pilot.Paste(text)) }

// Click clicks the middle of the first widget matching selector.
func (p *AppPilot) Click(selector string) { p.t.Helper(); p.check(p.pilot.Click(selector)) }

// ClickElement clicks the middle of a widget.
func (p *AppPilot) ClickElement(element ui.Element) {
	p.t.Helper()
	p.check(p.pilot.ClickElement(element))
}

// Send injects one protocol input and lets the app handle it.
func (p *AppPilot) Send(input map[string]any) bool {
	p.t.Helper()
	accepted, err := p.pilot.Send(input)
	p.check(err)
	return accepted
}

// Resize changes the screen size.
func (p *AppPilot) Resize(columns, rows int) { p.t.Helper(); p.check(p.pilot.Resize(columns, rows)) }

// Advance moves the session clock and runs the timers that fell due.
func (p *AppPilot) Advance(duration time.Duration) {
	p.t.Helper()
	p.check(p.pilot.Advance(duration))
}

// Pause handles everything queued: worker posts, messages and repaints.
func (p *AppPilot) Pause() { p.t.Helper(); p.check(p.pilot.Pause()) }

// WaitForWorkers waits (up to 10 s) until no worker runs.
func (p *AppPilot) WaitForWorkers() {
	p.t.Helper()
	p.check(p.pilot.WaitForWorkers(10 * time.Second))
}

// WaitFor handles queued work until cond holds, failing after 10 s.
func (p *AppPilot) WaitFor(cond func() bool) {
	p.t.Helper()
	p.check(p.pilot.WaitFor(10*time.Second, cond))
}

// Call sends one protocol request directly and returns its reply.
func (p *AppPilot) Call(op string, fields map[string]any) json.RawMessage {
	p.t.Helper()
	reply, err := p.pilot.Call(op, fields)
	p.check(err)
	return reply
}

// Snapshot returns the current frame as snapshot text.
func (p *AppPilot) Snapshot() string {
	p.t.Helper()
	text, err := p.pilot.SnapshotText()
	p.check(err)
	return text
}

// ScreenText returns the frame's symbols, one line per row.
func (p *AppPilot) ScreenText() string {
	p.t.Helper()
	return ScreenText(p.Snapshot())
}

// AssertSnapshot compares the frame with a stored snapshot (see
// termitetest.AssertSnapshot for the options).
func (p *AppPilot) AssertSnapshot(name string, options ...termitetest.Options) {
	p.t.Helper()
	termitetest.AssertSnapshot(p.t, p.App().Session().Session(), name, options...)
}

// Exited reports whether the app asked to exit.
func (p *AppPilot) Exited() bool { return p.pilot.Exited() }

// Close exits the app now and returns its Exit result and any failure;
// RunTest's cleanup does this when the test ends.
func (p *AppPilot) Close() (any, error) {
	p.done = true
	return p.pilot.Close()
}
