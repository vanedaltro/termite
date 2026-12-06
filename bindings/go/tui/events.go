package tui

import (
	"encoding/json"
	"fmt"
	"strings"
)

// Event is a typed occurrence delivered by App.Events and App.Step. Use a
// type switch:
//
//	switch event := event.(type) {
//	case tui.ButtonPressed:
//		...
//	case tui.Posted:
//		...
//	}
type Event interface{ event() }

// ButtonPressed reports an activated button (Enter, Space or a click).
type ButtonPressed struct {
	ID  string // the button's id, or "" when it has none
	Key uint64
}

// InputChanged reports an edit of an Input or TextArea, with its new value.
type InputChanged struct {
	ID    string
	Key   uint64
	Value string
}

// InputSubmitted reports Enter in an Input.
type InputSubmitted struct {
	ID    string
	Key   uint64
	Value string
}

// Toggled reports a Checkbox (or other choice control) selection change.
// Selected holds the selected item keys; a Checkbox is checked when it is
// non-empty.
type Toggled struct {
	ID       string
	Key      uint64
	Selected []uint64
}

// Checked reports whether a checkbox is now checked.
func (event Toggled) Checked() bool { return len(event.Selected) > 0 }

// TableRowSelected reports a highlighted (Activated false) or chosen
// (Activated true) table row, as a zero-based Row index.
type TableRowSelected struct {
	ID        string
	Key       uint64
	Row       int
	Column    int
	Activated bool
}

// ChartCursorMoved reports an interactive chart's crosshair; Cursor is the
// protocol's cursor object, or nil when it was cleared.
type ChartCursorMoved struct {
	ID     string
	Key    uint64
	Cursor json.RawMessage
}

// WidgetEvent is any other widget outcome from poll_widget, verbatim.
type WidgetEvent struct {
	ID      string
	Key     uint64
	Kind    string
	Outcome json.RawMessage
}

// Modifiers are the modifier keys held during a key press.
type Modifiers struct {
	Shift, Control, Alt, Super bool
}

// KeyPressed reports a key press that no binding or button consumed. Key
// is the character ("x") or the key name ("enter", "f2", "page_down").
type KeyPressed struct {
	Key       string
	Modifiers Modifiers
	// Target is the id of the focused node that received the key, if any.
	Target string
}

// String formats the key like the names WithBinding accepts ("ctrl+s").
func (event KeyPressed) String() string {
	var parts []string
	if event.Modifiers.Control {
		parts = append(parts, "ctrl")
	}
	if event.Modifiers.Alt {
		parts = append(parts, "alt")
	}
	if event.Modifiers.Shift {
		parts = append(parts, "shift")
	}
	if event.Modifiers.Super {
		parts = append(parts, "super")
	}
	return strings.Join(append(parts, event.Key), "+")
}

// Action reports a key binding's action name (see WithBinding). An action
// value that no binding or button owns, such as one set with Node.Set,
// arrives with an empty Name and its Code.
type Action struct {
	Name string
	Code uint64
}

// Resize reports a new terminal size.
type Resize struct {
	Columns, Rows int
}

// Posted delivers a message sent with App.Post. Value is the posted Go
// value, unchanged. A message posted through the low-level termite.Waker
// arrives with its Tag and raw Payload and a nil Value.
type Posted struct {
	Value   any
	Tag     uint64
	Payload *string
}

// RuntimeEvent is a timer, worker or scroll completion from poll_runtime.
type RuntimeEvent struct {
	Raw json.RawMessage
}

// Quit reports that the app is ending: Escape or Ctrl+C, the "quit"
// binding action, or App.Quit. It is the last event Run delivers.
type Quit struct{}

func (ButtonPressed) event()    {}
func (InputChanged) event()     {}
func (InputSubmitted) event()   {}
func (Toggled) event()          {}
func (TableRowSelected) event() {}
func (ChartCursorMoved) event() {}
func (WidgetEvent) event()      {}
func (KeyPressed) event()       {}
func (Action) event()           {}
func (Resize) event()           {}
func (Posted) event()           {}
func (RuntimeEvent) event()     {}
func (Quit) event()             {}

// routed is a poll_interaction reply.
type routed struct {
	Input struct {
		Kind      string          `json:"kind"`
		Key       json.RawMessage `json:"key"`
		Phase     string          `json:"phase"`
		Columns   int             `json:"columns"`
		Rows      int             `json:"rows"`
		Modifiers struct {
			Shift    bool `json:"shift"`
			Control  bool `json:"control"`
			Alt      bool `json:"alt"`
			SuperKey bool `json:"super_key"`
		} `json:"modifiers"`
	} `json:"input"`
	Target  *uint64 `json:"target"`
	Outcome struct {
		Kind   string `json:"kind"`
		Action uint64 `json:"action"`
	} `json:"outcome"`
}

// keyName decodes a protocol key: "enter", {"character":"x"} or {"function":2}.
func keyName(raw json.RawMessage) string {
	var named string
	if json.Unmarshal(raw, &named) == nil {
		return named
	}
	var symbol struct {
		Character *string `json:"character"`
		Function  *int    `json:"function"`
	}
	if json.Unmarshal(raw, &symbol) == nil {
		if symbol.Character != nil {
			return *symbol.Character
		}
		if symbol.Function != nil {
			return fmt.Sprintf("f%d", *symbol.Function)
		}
	}
	return string(raw)
}
