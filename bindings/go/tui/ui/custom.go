package ui

import (
	"fmt"
	"regexp"
)

var widgetTypePattern = regexp.MustCompile(`^[a-z][a-z0-9_-]{0,63}$`)

// Canvas collects the drawing commands of one paint of a CustomWidget.
// Coordinates start at the widget's top-left cell; later commands replace
// the cells they cover and anything outside Columns × Rows is clipped.
type Canvas struct {
	Columns, Rows int
	commands      []map[string]any
}

// CanvasStyle colors a drawing command. Colors are protocol codes; RGB
// builds one from red, green and blue.
type CanvasStyle struct {
	Foreground, Background uint32
	Bold                   bool
}

// RGB returns the protocol color code of an RGB color.
func RGB(red, green, blue uint8) uint32 {
	return 0x01000000 | uint32(red)<<16 | uint32(green)<<8 | uint32(blue)
}

func (s CanvasStyle) encode() map[string]any {
	style := map[string]any{}
	if s.Foreground != 0 {
		style["foreground"] = s.Foreground
	}
	if s.Background != 0 {
		style["background"] = s.Background
	}
	if s.Bold {
		style["bold"] = true
	}
	return style
}

// Command adds a raw drawing command with any protocol geometry. An empty
// marker keeps the protocol default.
func (c *Canvas) Command(geometry map[string]any, marker string, style CanvasStyle) *Canvas {
	entry := map[string]any{"geometry": geometry}
	if marker != "" {
		entry["marker"] = marker
	}
	if encoded := style.encode(); len(encoded) > 0 {
		entry["style"] = encoded
	}
	c.commands = append(c.commands, entry)
	return c
}

func at(x, y int) map[string]any { return map[string]any{"x": x, "y": y} }

// Text draws text starting at (x, y).
func (c *Canvas) Text(x, y int, text string, style CanvasStyle) *Canvas {
	return c.Command(map[string]any{"shape": "text", "at": at(x, y), "text": text}, "", style)
}

// Point draws one marker.
func (c *Canvas) Point(x, y int, marker string, style CanvasStyle) *Canvas {
	return c.Command(map[string]any{"shape": "point", "at": at(x, y)}, marker, style)
}

// Line draws a line of markers.
func (c *Canvas) Line(x0, y0, x1, y1 int, marker string, style CanvasStyle) *Canvas {
	return c.Command(map[string]any{"shape": "line", "from": at(x0, y0), "to": at(x1, y1)}, marker, style)
}

// Fill fills a rectangle with a marker.
func (c *Canvas) Fill(x, y, width, height int, marker string, style CanvasStyle) *Canvas {
	return c.Command(map[string]any{"shape": "fill", "at": at(x, y), "width": width, "height": height}, marker, style)
}

// CustomEvent is one input for a CustomWidget: a key while it has focus, a
// pointer report over it, a paste or a focus change. Kind is "key",
// "pointer", "paste" or "focus". Key is the protocol key ("up" or
// {"character": "x"}); Column and Row are relative to the widget.
type CustomEvent struct {
	Kind      string          `json:"kind"`
	Key       any             `json:"key,omitempty"`
	Modifiers map[string]bool `json:"modifiers,omitempty"`
	Repeat    bool            `json:"repeat,omitempty"`
	Column    int             `json:"column,omitempty"`
	Row       int             `json:"row,omitempty"`
	Pointer   any             `json:"pointer,omitempty"`
	Text      string          `json:"text,omitempty"`
	Focused   bool            `json:"focused,omitempty"`
}

// Character reports the typed character of a key event.
func (e CustomEvent) Character() (string, bool) {
	if key, ok := e.Key.(map[string]any); ok {
		character, ok := key["character"].(string)
		return character, ok
	}
	return "", false
}

// Pressed reports a left pointer press.
func (e CustomEvent) Pressed() bool {
	pointer, ok := e.Pointer.(map[string]any)
	return e.Kind == "pointer" && ok && pointer["down"] == "left"
}

// CustomPainter is the logic of a CustomWidget published from Go.
type CustomPainter interface {
	// Paint draws the widget onto a canvas of its size.
	Paint(canvas *Canvas)
	// HandleEvent reacts to an input and reports whether to repaint.
	HandleEvent(event CustomEvent) bool
}

// CustomInput is posted (and bubbles) for every input a CustomWidget gets.
type CustomInput struct {
	MessageBase
	Widget *CustomWidget
	Event  CustomEvent
}

// CustomWidget is a widget published from Go, painted with the scene
// protocol's drawing commands (a "custom" node). Its type name is matched
// by stylesheet type selectors in the runtime.
type CustomWidget struct {
	Widget
	typeName      string
	Columns, Rows int
	CanFocus      bool
	// Accessibility is placeholder metadata: "role", "label", "value".
	Accessibility map[string]string
	painter       CustomPainter
}

// NewCustomWidget returns a custom widget of the given type name and natural
// size. It panics unless typeName is lowercase letters, digits, '-' and
// '_', starting with a letter, and the size is at least one cell.
func NewCustomWidget(typeName string, columns, rows int, painter CustomPainter, options ...Option) *CustomWidget {
	if !widgetTypePattern.MatchString(typeName) {
		panic(fmt.Sprintf("ui: widget type %q must be lowercase letters, digits, '-' or '_', starting with a letter", typeName))
	}
	if columns <= 0 || rows <= 0 {
		panic("ui: a custom widget needs at least one column and one row")
	}
	c := &CustomWidget{typeName: typeName, Columns: columns, Rows: rows, painter: painter}
	c.init(c, options)
	return c
}

// TypeName reports the runtime type name.
func (c *CustomWidget) TypeName() string { return c.typeName }

// Painter reports the widget's painter.
func (c *CustomWidget) Painter() CustomPainter { return c.painter }

// Paint returns the drawing commands of one paint.
func (c *CustomWidget) Paint() []map[string]any {
	canvas := &Canvas{Columns: c.Columns, Rows: c.Rows}
	c.painter.Paint(canvas)
	if canvas.commands == nil {
		return []map[string]any{}
	}
	return canvas.commands
}

func (c *CustomWidget) nodeKind() string { return "custom" }

func (c *CustomWidget) nodeFields() map[string]any {
	fields := map[string]any{
		"widget": c.typeName, "columns": c.Columns, "rows": c.Rows,
		"commands": c.Paint(), "can_focus": c.CanFocus,
	}
	if len(c.Accessibility) > 0 {
		fields["accessibility"] = c.Accessibility
	}
	return fields
}

func (c *CustomWidget) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "custom_event" {
		return
	}
	raw, _ := outcome["event"].(map[string]any)
	event := CustomEvent{Modifiers: map[string]bool{}}
	event.Kind, _ = raw["kind"].(string)
	event.Key = raw["key"]
	event.Pointer = raw["pointer"]
	event.Repeat, _ = raw["repeat"].(bool)
	event.Text, _ = raw["text"].(string)
	event.Focused, _ = raw["focused"].(bool)
	if column, ok := raw["column"].(float64); ok {
		event.Column = int(column)
	}
	if row, ok := raw["row"].(float64); ok {
		event.Row = int(row)
	}
	if modifiers, ok := raw["modifiers"].(map[string]any); ok {
		for name, value := range modifiers {
			if on, _ := value.(bool); on {
				event.Modifiers[name] = true
			}
		}
	}
	if c.painter.HandleEvent(event) {
		c.Refresh()
	}
	c.post(&CustomInput{Widget: c, Event: event})
}
