package tui

import (
	"encoding/json"
	"fmt"
)

// Roles returns the WAI-ARIA 1.2 role names an Accessibility override
// accepts (ABI 1.140), as a new slice on each call.
func Roles() []string { return append([]string(nil), roles...) }

var roles = []string{
	"application", "dialog", "alertdialog", "region", "group", "banner", "contentinfo",
	"heading", "text", "paragraph", "button", "checkbox", "switch", "radio", "radiogroup",
	"combobox", "listbox", "option", "list", "listitem", "tree", "treeitem", "table", "grid",
	"row", "columnheader", "rowheader", "cell", "gridcell", "tablist", "tab", "tabpanel",
	"textbox", "searchbox", "document", "log", "status", "alert", "timer", "progressbar",
	"meter", "slider", "img", "figure", "separator", "scrollbar", "toolbar", "menu", "menuitem",
	"tooltip", "none",
}

var knownRoles = func() map[string]bool {
	known := make(map[string]bool, len(roles))
	for _, role := range roles {
		known[role] = true
	}
	return known
}()

// CheckRole reports an error unless role is empty or one of Roles().
func CheckRole(role string) error {
	if role != "" && !knownRoles[role] {
		return fmt.Errorf("tui: unknown accessibility role %q; use a WAI-ARIA 1.2 role such as \"button\", \"img\" or \"status\"", role)
	}
	return nil
}

// Politeness is how urgently assistive technology reads an announcement
// or a live region's change.
type Politeness string

// The politeness values of announcements and live regions.
const (
	// LiveOff turns a built-in live region (a log, a loading indicator) off.
	LiveOff Politeness = "off"
	// Polite waits until the screen reader is idle.
	Polite Politeness = "polite"
	// Assertive interrupts the screen reader, for errors.
	Assertive Politeness = "assertive"
)

// CheckLive reports an error unless live is empty, LiveOff, Polite or Assertive.
func CheckLive(live Politeness) error {
	switch live {
	case "", LiveOff, Polite, Assertive:
		return nil
	}
	return fmt.Errorf("tui: live must be \"off\", \"polite\" or \"assertive\", not %q", string(live))
}

// Accessibility overrides how assistive technology sees a node, on top of
// the built-in mapping (ABI 1.140). Empty fields keep what the runtime
// derives, such as a button's label or a checkbox's state; rendering never
// changes. LabelledBy, DescribedBy and Controls name other nodes by id.
type Accessibility struct {
	// Name replaces the label, such as "Play" for a "▶" button.
	Name string
	// Description is read after the name.
	Description string
	// Role is a WAI-ARIA 1.2 role name (see Roles()), such as "img".
	Role string
	// Live announces changes of the node's name or value.
	Live Politeness
	// Hidden removes a decorative node and its children from the tree.
	Hidden bool
	// ValueText replaces the value a reader announces ("42%").
	ValueText string
	// RoleDescription refines the role ("chart").
	RoleDescription string
	// LabelledBy, DescribedBy and Controls are ids of other mounted nodes.
	LabelledBy, DescribedBy, Controls string
}

// Check reports an unknown role or live value.
func (a Accessibility) Check() error {
	if err := CheckRole(a.Role); err != nil {
		return err
	}
	return CheckLive(a.Live)
}

// IsZero reports whether a overrides nothing.
func (a Accessibility) IsZero() bool { return a == Accessibility{} }

// Field returns the scene-protocol "accessible" object, resolving the
// relationship ids with keyOf (ids it does not know are left out), or nil
// when nothing is overridden.
func (a Accessibility) Field(keyOf func(id string) (uint64, bool)) map[string]any {
	field := map[string]any{}
	for name, value := range map[string]string{
		"name": a.Name, "description": a.Description, "role": a.Role, "live": string(a.Live),
		"value_text": a.ValueText, "role_description": a.RoleDescription,
	} {
		if value != "" {
			field[name] = value
		}
	}
	for name, id := range map[string]string{
		"labelled_by": a.LabelledBy, "described_by": a.DescribedBy, "controls": a.Controls,
	} {
		if id == "" || keyOf == nil {
			continue
		}
		if key, ok := keyOf(id); ok {
			field[name] = key
		}
	}
	if a.Hidden {
		field["hidden"] = true
	}
	if len(field) == 0 {
		return nil
	}
	return field
}

// Accessible sets the node's accessibility overrides. Relationship ids are
// resolved when the tree is mounted; it panics on an unknown role or live
// value, as such a scene would be refused.
func (node Node) Accessible(a Accessibility) Node {
	if err := a.Check(); err != nil {
		panic(err.Error())
	}
	if a.IsZero() {
		copied := node.clone()
		delete(copied.fields, "accessible")
		return copied
	}
	return node.Set("accessible", a)
}

// AccessibleName names a node for screen readers, such as an icon button.
func (node Node) AccessibleName(name string) Node {
	a, _ := node.fields["accessible"].(Accessibility)
	a.Name = name
	return node.Accessible(a)
}

// resolveAccessible turns Accessibility values in a resolved tree into
// protocol objects once every id has its key.
func resolveAccessible(tree encoded, ids map[string]uint64) {
	if a, ok := tree["accessible"].(Accessibility); ok {
		field := a.Field(func(id string) (uint64, bool) {
			key, ok := ids[id]
			return key, ok
		})
		if field == nil {
			delete(tree, "accessible")
		} else {
			tree["accessible"] = field
		}
	}
	if children, ok := tree["children"].([]encoded); ok {
		for _, child := range children {
			resolveAccessible(child, ids)
		}
	}
}

// AccessibleValue is a node's value: text, or a number in a range.
type AccessibleValue struct {
	Text string   `json:"text,omitempty"`
	Now  *float64 `json:"now,omitempty"`
	Min  *float64 `json:"min,omitempty"`
	Max  *float64 `json:"max,omitempty"`
}

// AccessibleNode is one node of the accessibility tree. Fields that do not
// apply are empty; Key is 0 for the screen root.
type AccessibleNode struct {
	ID              string              `json:"id"`
	Key             uint64              `json:"key,omitempty"`
	Role            string              `json:"role"`
	Name            string              `json:"name,omitempty"`
	Description     string              `json:"description,omitempty"`
	RoleDescription string              `json:"role_description,omitempty"`
	Value           *AccessibleValue    `json:"value,omitempty"`
	States          map[string]any      `json:"states,omitempty"`
	Level           int                 `json:"level,omitempty"`
	Position        []int               `json:"position,omitempty"`
	Orientation     string              `json:"orientation,omitempty"`
	Live            Politeness          `json:"live,omitempty"`
	Relations       map[string][]string `json:"relations,omitempty"`
	Bounds          []int               `json:"bounds,omitempty"`
	Parent          *string             `json:"parent"`
	Depth           int                 `json:"depth"`
}

// State reports a true state flag such as "focused" or "disabled".
func (node AccessibleNode) State(name string) bool {
	value, _ := node.States[name].(bool)
	return value
}

// AccessibilityTree is the active screen's accessibility tree, depth first
// with the screen root first. Focus is the focused component's key (0 for
// none) and Active the id of the node that has focus.
type AccessibilityTree struct {
	Focus  uint64           `json:"focus"`
	Active string           `json:"active"`
	Nodes  []AccessibleNode `json:"nodes"`
}

// Node returns the node with this tree id ("screen", "7", "7:2").
func (tree AccessibilityTree) Node(id string) (AccessibleNode, bool) {
	for _, node := range tree.Nodes {
		if node.ID == id {
			return node, true
		}
	}
	return AccessibleNode{}, false
}

// AccessibilityEvent is one tree change: Kind is "focus" (Role and Name),
// "name" or "value" (From and To), or "state" (State and Value).
type AccessibilityEvent struct {
	Kind  string `json:"kind"`
	ID    string `json:"id"`
	Role  string `json:"role,omitempty"`
	Name  string `json:"name,omitempty"`
	From  any    `json:"from,omitempty"`
	To    any    `json:"to,omitempty"`
	State string `json:"state,omitempty"`
	Value any    `json:"value,omitempty"`
}

// Announcement is a message for assistive technology: one from Announce, a
// notification, a validation failure or a live region.
type Announcement struct {
	Text       string     `json:"text"`
	Politeness Politeness `json:"politeness"`
	TimeMS     int64      `json:"time_ms"`
}

// AccessibilityEvents are the tree changes and announcements since the
// previous call.
type AccessibilityEvents struct {
	Events        []AccessibilityEvent `json:"events"`
	Announcements []Announcement       `json:"announcements"`
}

// TranscriptLine is one line the screen-reader mode wrote. Kind is
// "screen", "outline", "focus", "change", "announcement", "alert",
// "review" or "output".
type TranscriptLine struct {
	Kind string `json:"kind"`
	Text string `json:"text"`
}

func (app *App) query(op string, fields map[string]any, reply any) error {
	raw, err := app.Call(op, fields)
	if err != nil {
		return err
	}
	return json.Unmarshal(raw, reply)
}

// Announce queues text for screen readers without showing anything
// (ABI 1.140). Polite waits until the reader is idle; Assertive interrupts
// it. The screen-reader mode writes it as a line ("Alert: " before an
// assertive one) and the browser mirror sends it to a live region.
func (app *App) Announce(text string, politeness Politeness) error {
	if text == "" {
		return fmt.Errorf("tui: an announcement needs text")
	}
	if politeness == "" {
		politeness = Polite
	}
	if politeness != Polite && politeness != Assertive {
		return fmt.Errorf("tui: an announcement is Polite or Assertive, not %q", string(politeness))
	}
	_, err := app.Call("announce", map[string]any{"text": text, "politeness": string(politeness)})
	return err
}

// AccessibilityTree returns the active screen's accessibility tree; bounds
// false leaves out the cell bounds.
func (app *App) AccessibilityTree(bounds bool) (AccessibilityTree, error) {
	var tree AccessibilityTree
	fields := map[string]any{}
	if !bounds {
		fields["bounds"] = false
	}
	err := app.query("accessibility_tree", fields, &tree)
	return tree, err
}

// Accessible returns the accessibility node of the node with this id.
func (app *App) Accessible(id string) (AccessibleNode, error) {
	var tree AccessibilityTree
	err := app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		raw, err := app.call("accessibility_tree", map[string]any{"root": key})
		if err != nil {
			return err
		}
		return json.Unmarshal(raw, &tree)
	})
	if err != nil {
		return AccessibleNode{}, err
	}
	if len(tree.Nodes) == 0 {
		return AccessibleNode{}, fmt.Errorf("tui: %q is not in the accessibility tree", id)
	}
	return tree.Nodes[0], nil
}

// AccessibilityText returns the linear rendering a screen reader hears,
// wrapped at width columns when width is positive.
func (app *App) AccessibilityText(width int) (string, error) {
	fields := map[string]any{}
	if width > 0 {
		fields["width"] = width
	}
	var reply struct {
		Text string `json:"text"`
	}
	err := app.query("accessibility_text", fields, &reply)
	return reply.Text, err
}

// AccessibilityEvents returns the tree changes and announcements since the
// previous call; the first call starts the comparison.
func (app *App) AccessibilityEvents() (AccessibilityEvents, error) {
	var events AccessibilityEvents
	err := app.query("accessibility_events", nil, &events)
	return events, err
}

// ReducedMotion reports whether transitions, animated scrolling and
// blinking are off. The screen-reader mode keeps it on.
func (app *App) ReducedMotion() (bool, error) {
	var reply struct {
		Enabled bool `json:"enabled"`
	}
	err := app.query("reduced_motion", nil, &reply)
	return reply.Enabled, err
}

// SetReducedMotion turns reduced motion on or off.
func (app *App) SetReducedMotion(enabled bool) error {
	_, err := app.Call("reduced_motion", map[string]any{"enabled": enabled})
	return err
}

// ScreenReader reports whether the session writes a screen-reader
// transcript (see WithScreenReader).
func (app *App) ScreenReader() (bool, error) {
	var reply struct {
		Enabled bool `json:"enabled"`
	}
	err := app.query("screen_reader", nil, &reply)
	return reply.Enabled, err
}

// ScreenReaderTranscript returns the lines the screen-reader mode wrote
// since the previous call.
func (app *App) ScreenReaderTranscript() ([]TranscriptLine, error) {
	var reply struct {
		Lines []TranscriptLine `json:"lines"`
	}
	err := app.query("screen_reader_transcript", nil, &reply)
	return reply.Lines, err
}
