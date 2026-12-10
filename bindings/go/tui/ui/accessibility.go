package ui

import (
	"encoding/json"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// ─── Widget options and setters ────────────────────────────────────────────

func mustAccessible(a tui.Accessibility) tui.Accessibility {
	if err := a.Check(); err != nil {
		panic("ui: " + err.Error())
	}
	return a
}

// AccessibleName sets the name a screen reader announces instead of the
// widget's label, such as "Play" for a "▶" button. Rendering is unchanged.
func AccessibleName(name string) Option {
	return func(w *Widget) { w.accessible.Name = name }
}

// AccessibleDescription sets extra text a screen reader reads after the name.
func AccessibleDescription(description string) Option {
	return func(w *Widget) { w.accessible.Description = description }
}

// Role replaces the widget's built-in WAI-ARIA role, such as "img" or
// "status" (see tui.Roles()). It panics on an unknown role.
func Role(role string) Option {
	mustAccessible(tui.Accessibility{Role: role})
	return func(w *Widget) { w.accessible.Role = role }
}

// Live makes a screen reader announce changes of the widget's text or
// value: tui.Polite, tui.Assertive, or tui.LiveOff for a built-in live
// region such as a Log. It panics on another value.
func Live(live tui.Politeness) Option {
	mustAccessible(tui.Accessibility{Live: live})
	return func(w *Widget) { w.accessible.Live = live }
}

// AccessibleHidden leaves a decorative widget and its children out of the
// accessibility tree.
func AccessibleHidden() Option {
	return func(w *Widget) { w.accessible.Hidden = true }
}

// Accessible sets every accessibility override at once, including the
// value text, role description and relationships (LabelledBy, DescribedBy
// and Controls name widgets by id on the same screen; ids that match no
// mounted widget are left out). It panics on an unknown role or live value.
func Accessible(a tui.Accessibility) Option {
	mustAccessible(a)
	return func(w *Widget) { w.accessible = a }
}

// Accessible reports the widget's accessibility overrides.
func (w *Widget) Accessible() tui.Accessibility { return w.accessible }

// SetAccessible replaces every accessibility override; it panics on an
// unknown role or live value.
func (w *Widget) SetAccessible(a tui.Accessibility) {
	if mustAccessible(a) != w.accessible {
		w.accessible = a
		w.Refresh()
	}
}

// AccessibleName reports the name set with AccessibleName, or "".
func (w *Widget) AccessibleName() string { return w.accessible.Name }

// SetAccessibleName changes the name a screen reader announces.
func (w *Widget) SetAccessibleName(name string) {
	a := w.accessible
	a.Name = name
	w.SetAccessible(a)
}

// AccessibleDescription reports the description set for screen readers.
func (w *Widget) AccessibleDescription() string { return w.accessible.Description }

// SetAccessibleDescription changes the description a screen reader reads.
func (w *Widget) SetAccessibleDescription(description string) {
	a := w.accessible
	a.Description = description
	w.SetAccessible(a)
}

// Role reports the role set with Role, or "" for the built-in one.
func (w *Widget) Role() string { return w.accessible.Role }

// SetRole changes the widget's role ("" restores the built-in one); it
// panics on an unknown role.
func (w *Widget) SetRole(role string) {
	a := w.accessible
	a.Role = role
	w.SetAccessible(a)
}

// Live reports the live-region politeness set with Live, or "".
func (w *Widget) Live() tui.Politeness { return w.accessible.Live }

// SetLive changes the live-region politeness; it panics on an unknown value.
func (w *Widget) SetLive(live tui.Politeness) {
	a := w.accessible
	a.Live = live
	w.SetAccessible(a)
}

// AccessibleHidden reports whether the widget is left out of the
// accessibility tree.
func (w *Widget) AccessibleHidden() bool { return w.accessible.Hidden }

// SetAccessibleHidden leaves the widget out of the accessibility tree, or
// brings it back.
func (w *Widget) SetAccessibleHidden(hidden bool) {
	a := w.accessible
	a.Hidden = hidden
	w.SetAccessible(a)
}

// accessibleField is the node's "accessible" object, with relationship ids
// resolved against the widgets on the same screen.
func (w *Widget) accessibleField() map[string]any {
	if w.accessible.IsZero() {
		return nil
	}
	return w.accessible.Field(func(id string) (uint64, bool) {
		screen := w.Screen()
		if screen == nil {
			return 0, false
		}
		var key uint64
		screen.widget().walk(func(other *Widget) bool {
			if other.id == id && other.key != 0 {
				key = other.key
				return false
			}
			return true
		})
		return key, key != 0
	})
}

// ─── App ───────────────────────────────────────────────────────────────────

// AnnounceOption tunes an announcement, such as Assertive.
type AnnounceOption func(*announceConfig)

type announceConfig struct {
	politeness tui.Politeness
}

// Assertive makes an announcement interrupt the screen reader, for errors.
func Assertive() AnnounceOption {
	return func(c *announceConfig) { c.politeness = tui.Assertive }
}

// Announce queues text for screen readers without showing anything
// (ABI 1.140). It is polite unless Assertive is given. The screen-reader
// mode writes it as a line ("Alert: " before an assertive one) and the
// browser mirror sends it to a live region.
func (a *App) Announce(text string, options ...AnnounceOption) {
	config := announceConfig{politeness: tui.Polite}
	for _, option := range options {
		option(&config)
	}
	a.mustCall("announce", map[string]any{"text": text, "politeness": string(config.politeness)})
}

func (a *App) enabled(op string) bool {
	if a.session == nil || a.closed {
		return false
	}
	var reply struct {
		Enabled bool `json:"enabled"`
	}
	if json.Unmarshal(a.mustCall(op, nil), &reply) != nil {
		return false
	}
	return reply.Enabled
}

// ReducedMotion reports whether transitions, animated scrolling and
// blinking are off (WithReducedMotion, SetReducedMotion, the screen-reader
// mode, or the host preferences). Read it to stop decorative animations of
// your own.
func (a *App) ReducedMotion() bool { return a.enabled("reduced_motion") }

// SetReducedMotion turns reduced motion on or off while the app runs.
func (a *App) SetReducedMotion(enabled bool) {
	a.mustCall("reduced_motion", map[string]any{"enabled": enabled})
}

// ScreenReader reports whether the app runs in the terminal screen-reader
// mode (WithScreenReader).
func (a *App) ScreenReader() bool { return a.enabled("screen_reader") }

// WithScreenReader runs the app in the terminal screen-reader mode
// (ABI 1.146; see tui.WithScreenReader): a plain transcript instead of
// painted cells, with reduced motion on.
func WithScreenReader() RunOption {
	return func(c *runConfig) error { c.tui = append(c.tui, tui.WithScreenReader()); return nil }
}

// WithReducedMotion starts the app with reduced motion on.
func WithReducedMotion() RunOption {
	return func(c *runConfig) error { c.tui = append(c.tui, tui.WithReducedMotion()); return nil }
}

// WithHostPreferences also follows the user's TERMITE_SCREEN_READER and
// TERMITE_ACCESSIBILITY settings; without it the environment is never read.
func WithHostPreferences() RunOption {
	return func(c *runConfig) error { c.tui = append(c.tui, tui.WithHostPreferences()); return nil }
}

// ─── Pilot ─────────────────────────────────────────────────────────────────

// AccessibilityTree returns the active screen's accessibility tree without
// cell bounds.
func (p *Pilot) AccessibilityTree() (tui.AccessibilityTree, error) {
	return p.app.session.AccessibilityTree(false)
}

// AccessibilityText returns the linear rendering a screen reader hears.
func (p *Pilot) AccessibilityText() (string, error) {
	return p.app.session.AccessibilityText(0)
}

// AccessibilityEvents returns the tree changes and announcements since the
// previous call; the first call starts the comparison.
func (p *Pilot) AccessibilityEvents() (tui.AccessibilityEvents, error) {
	return p.app.session.AccessibilityEvents()
}

// Accessible returns the accessibility node of the first widget matching
// selector.
func (p *Pilot) Accessible(selectorText string) (tui.AccessibleNode, error) {
	element, err := QueryOne[Element](p.app, selectorText)
	if err != nil {
		return tui.AccessibleNode{}, err
	}
	return p.AccessibleElement(element)
}

// AccessibleElement returns the accessibility node of a mounted widget.
func (p *Pilot) AccessibleElement(element Element) (tui.AccessibleNode, error) {
	key := element.widget().key
	if key == 0 {
		return tui.AccessibleNode{}, ErrNoMatches
	}
	var tree tui.AccessibilityTree
	reply, err := p.Call("accessibility_tree", map[string]any{"root": key})
	if err != nil {
		return tui.AccessibleNode{}, err
	}
	if err := json.Unmarshal(reply, &tree); err != nil {
		return tui.AccessibleNode{}, err
	}
	if len(tree.Nodes) == 0 {
		return tui.AccessibleNode{}, ErrNoMatches
	}
	return tree.Nodes[0], nil
}

// ScreenReaderTranscript returns the lines the screen-reader mode wrote
// since the previous call (WithScreenReader).
func (p *Pilot) ScreenReaderTranscript() ([]tui.TranscriptLine, error) {
	return p.app.session.ScreenReaderTranscript()
}
