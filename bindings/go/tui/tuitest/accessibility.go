package tuitest

import (
	"testing"

	"github.com/vanedaltro/termite/bindings/go/termitetest"
	"github.com/vanedaltro/termite/bindings/go/tui"
)

// AccessibilityText returns the linear rendering a screen reader hears.
func (pilot *Pilot) AccessibilityText() string {
	pilot.t.Helper()
	text, err := pilot.app.AccessibilityText(0)
	if err != nil {
		pilot.t.Fatal(err)
	}
	return text
}

// AccessibilityTree returns the accessibility tree without cell bounds.
func (pilot *Pilot) AccessibilityTree() tui.AccessibilityTree {
	pilot.t.Helper()
	tree, err := pilot.app.AccessibilityTree(false)
	if err != nil {
		pilot.t.Fatal(err)
	}
	return tree
}

// Accessible returns the accessibility node of the node with this id.
func (pilot *Pilot) Accessible(id string) tui.AccessibleNode {
	pilot.t.Helper()
	node, err := pilot.app.Accessible(id)
	if err != nil {
		pilot.t.Fatal(err)
	}
	return node
}

// ScreenReaderTranscript returns the lines the screen-reader mode wrote
// since the previous call (tui.WithScreenReader).
func (pilot *Pilot) ScreenReaderTranscript() []tui.TranscriptLine {
	pilot.t.Helper()
	lines, err := pilot.app.ScreenReaderTranscript()
	if err != nil {
		pilot.t.Fatal(err)
	}
	return lines
}

// AssertAccessibilitySnapshot compares the screen-reader text and the
// accessibility tree with NAME.a11y.txt and NAME.a11y.json (see
// termitetest.CheckAccessibility).
func (pilot *Pilot) AssertAccessibilitySnapshot(name string, options ...termitetest.Options) {
	pilot.t.Helper()
	termitetest.AssertAccessibilitySnapshot(pilot.t, pilot.app.Session(), name, options...)
}

// AssertAccessibilitySnapshot fails the test when what assistive
// technology sees of app differs from the stored snapshot name.
func AssertAccessibilitySnapshot(t testing.TB, app *tui.App, name string, options ...termitetest.Options) {
	t.Helper()
	termitetest.AssertAccessibilitySnapshot(t, app.Session(), name, options...)
}

// AccessibilityText returns the linear rendering a screen reader hears.
func (p *AppPilot) AccessibilityText() string {
	p.t.Helper()
	text, err := p.pilot.AccessibilityText()
	p.check(err)
	return text
}

// AccessibilityTree returns the active screen's accessibility tree without
// cell bounds.
func (p *AppPilot) AccessibilityTree() tui.AccessibilityTree {
	p.t.Helper()
	tree, err := p.pilot.AccessibilityTree()
	p.check(err)
	return tree
}

// AccessibilityEvents returns the tree changes and announcements since the
// previous call; the first call starts the comparison.
func (p *AppPilot) AccessibilityEvents() tui.AccessibilityEvents {
	p.t.Helper()
	events, err := p.pilot.AccessibilityEvents()
	p.check(err)
	return events
}

// Accessible returns the accessibility node of the first widget matching
// selector.
func (p *AppPilot) Accessible(selector string) tui.AccessibleNode {
	p.t.Helper()
	node, err := p.pilot.Accessible(selector)
	p.check(err)
	return node
}

// ScreenReaderTranscript returns the lines the screen-reader mode wrote
// since the previous call (RunTest with ui.WithScreenReader).
func (p *AppPilot) ScreenReaderTranscript() []tui.TranscriptLine {
	p.t.Helper()
	lines, err := p.pilot.ScreenReaderTranscript()
	p.check(err)
	return lines
}

// AssertAccessibilitySnapshot compares the screen-reader text and the
// accessibility tree with NAME.a11y.txt and NAME.a11y.json.
func (p *AppPilot) AssertAccessibilitySnapshot(name string, options ...termitetest.Options) {
	p.t.Helper()
	termitetest.AssertAccessibilitySnapshot(p.t, p.App().Session().Session(), name, options...)
}
