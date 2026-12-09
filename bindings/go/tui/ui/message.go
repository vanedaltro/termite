package ui

import (
	"context"
	"encoding/json"
	"fmt"
)

// Message is a typed notification that a widget posts to its ancestors.
// Define your own by embedding MessageBase in a struct and posting a
// pointer to it:
//
//	type Toggled struct {
//		ui.MessageBase
//		Task *Task
//	}
//	task.PostMessage(&Toggled{Task: task})
//
// A message is handled by the node that posted it, then bubbles through
// its containers to the screen and the app, unless a handler calls Stop or
// the message's Bubbles method returns false.
type Message interface {
	message() *MessageBase
	// Bubbles reports whether the message travels on to the ancestors.
	Bubbles() bool
}

// MessageBase carries the routing state every message shares. Embed it.
type MessageBase struct {
	control   Element
	stopped   bool
	prevented bool
}

func (m *MessageBase) message() *MessageBase { return m }

// Bubbles reports true: messages bubble unless a type overrides it.
func (m *MessageBase) Bubbles() bool { return true }

// Control is the widget the message is about; On selectors match it.
func (m *MessageBase) Control() Element { return m.control }

// Stop keeps the message from bubbling to further ancestors.
func (m *MessageBase) Stop() { m.stopped = true }

// PreventDefault skips the posting widget's default reaction, such as a
// Button running its Action.
func (m *MessageBase) PreventDefault() { m.prevented = true }

// IsStopped reports whether a handler called Stop.
func (m *MessageBase) IsStopped() bool { return m.stopped }

// IsPrevented reports whether a handler called PreventDefault.
func (m *MessageBase) IsPrevented() bool { return m.prevented }

// Context is what a handler receives. It is the app's lifetime context
// (cancelled when the app exits), so it can be handed to goroutines, and it
// names the app and the node whose handler runs.
type Context struct {
	context.Context
	App  *App
	Node DOMNode
}

// Handler is one registered message handler; build it with On.
type Handler struct {
	selector *selector
	accepts  func(Message) bool
	call     func(*Context, Message)
}

// On handles messages of type M whose Control matches selector ("#id",
// ".class", a widget type name, "A > B", "A B" or a comma list; "" matches
// any). M is a pointer type such as *ButtonPressed, usually inferred from
// fn:
//
//	ui.On("#save", func(ctx *ui.Context, m *ui.ButtonPressed) { ... })
//
// An invalid selector panics, like regexp.MustCompile.
func On[M Message](selector string, fn func(ctx *Context, msg M)) Handler {
	handler := Handler{
		accepts: func(message Message) bool { _, ok := message.(M); return ok },
		call:    func(ctx *Context, message Message) { fn(ctx, message.(M)) },
	}
	if selector != "" {
		parsed, err := parseSelector(selector)
		if err != nil {
			panic(err)
		}
		handler.selector = parsed
	}
	return handler
}

func (handler Handler) matches(message Message) bool {
	if !handler.accepts(message) {
		return false
	}
	if handler.selector == nil {
		return true
	}
	control := message.message().control
	return control != nil && handler.selector.match(control.widget())
}

// ─── Built-in messages ─────────────────────────────────────────────────────

// ButtonPressed reports a button activated by Enter, Space, a click or Press.
type ButtonPressed struct {
	MessageBase
	Button *Button
}

// InputChanged reports an edit of an Input, with its new value.
type InputChanged struct {
	MessageBase
	Input *Input
	Value string
}

// InputSubmitted reports Enter in an Input.
type InputSubmitted struct {
	MessageBase
	Input *Input
	Value string
}

// TextAreaChanged reports an edit of a TextArea; read its Text.
type TextAreaChanged struct {
	MessageBase
	TextArea *TextArea
}

// CheckboxChanged reports a toggled Checkbox.
type CheckboxChanged struct {
	MessageBase
	Checkbox *Checkbox
	Value    bool
}

// SwitchChanged reports a toggled Switch.
type SwitchChanged struct {
	MessageBase
	Switch *Switch
	Value  bool
}

// RadioSetChanged reports the newly pressed option of a RadioSet.
type RadioSetChanged struct {
	MessageBase
	RadioSet *RadioSet
	Index    int
	Pressed  string
}

// SelectChanged reports a Select choice; Index is -1 when it was cleared.
type SelectChanged struct {
	MessageBase
	Select *Select
	Index  int
	Value  any
}

// ListViewHighlighted reports the list cursor moving; Index is -1 for none.
type ListViewHighlighted struct {
	MessageBase
	ListView *ListView
	Item     *ListItem
	Index    int
}

// ListViewSelected reports Enter, Space or a click on a list item.
type ListViewSelected struct {
	MessageBase
	ListView *ListView
	Item     *ListItem
	Index    int
}

// RowHighlighted reports the DataTable cursor moving to a row.
type RowHighlighted struct {
	MessageBase
	DataTable *DataTable
	CursorRow int
	RowKey    string
}

// RowSelected reports Enter (or a click) on a DataTable row.
type RowSelected struct {
	MessageBase
	DataTable *DataTable
	CursorRow int
	RowKey    string
}

// CellSelected follows RowSelected with the chosen cell.
type CellSelected struct {
	MessageBase
	DataTable *DataTable
	Value     string
	RowKey    string
	ColumnKey string
}

// HeaderSelected reports a click on a DataTable column header.
type HeaderSelected struct {
	MessageBase
	DataTable *DataTable
	ColumnKey string
	Label     string
}

// NodeHighlighted reports the Tree cursor moving to a node.
type NodeHighlighted struct {
	MessageBase
	Tree *Tree
	Node *TreeNode
}

// NodeSelected reports Enter (or a click) on a Tree node.
type NodeSelected struct {
	MessageBase
	Tree *Tree
	Node *TreeNode
}

// NodeExpanded reports a Tree branch opening.
type NodeExpanded struct {
	MessageBase
	Tree *Tree
	Node *TreeNode
}

// NodeCollapsed reports a Tree branch closing.
type NodeCollapsed struct {
	MessageBase
	Tree *Tree
	Node *TreeNode
}

// ChartCursorMoved reports an interactive chart's crosshair; Cursor is the
// protocol's cursor object, or nil when it was cleared.
type ChartCursorMoved struct {
	MessageBase
	Chart  *Chart
	Cursor json.RawMessage
}

// ChartViewChanged reports a zoom or pan of an interactive chart.
type ChartViewChanged struct {
	MessageBase
	Chart  *Chart
	View   json.RawMessage
	Zoomed bool
}

// TabActivated reports a switch to another TabbedContent pane.
type TabActivated struct {
	MessageBase
	TabbedContent *TabbedContent
	Pane          *TabPane
}

// TabsActivated reports a newly selected Tabs label.
type TabsActivated struct {
	MessageBase
	Tabs  *Tabs
	Index int
	Label string
}

// SplitResized reports a dragged divider or a collapsed pane.
type SplitResized struct {
	MessageBase
	Split     *Split
	Sizes     []int
	Collapsed []bool
}

// LinkClicked reports a followed link in a MarkdownViewer.
type LinkClicked struct {
	MessageBase
	Viewer *MarkdownViewer
	Href   string
}

// KeyPressed reports a key that no binding, button or text control took. It
// goes to the focused widget, or the screen, and bubbles. Key is the
// Textual-style name ("x", "enter", "ctrl+s", "space"); Character is the
// printable character, or "".
type KeyPressed struct {
	MessageBase
	Key       string
	Character string
}

// Resize reports a new terminal size to the app; it does not bubble.
type Resize struct {
	MessageBase
	Size Size
}

// Bubbles reports false.
func (*Resize) Bubbles() bool { return false }

// Focused reports that the posting widget received keyboard focus.
type Focused struct{ MessageBase }

// Bubbles reports false.
func (*Focused) Bubbles() bool { return false }

// Blurred reports that the posting widget lost keyboard focus.
type Blurred struct{ MessageBase }

// Bubbles reports false.
func (*Blurred) Bubbles() bool { return false }

// WorkerStateChanged reports a worker's new state to its owner.
type WorkerStateChanged struct {
	MessageBase
	Worker *Worker
	State  WorkerState
}

// String describes the message for debugging, such as KeyPressed(ctrl+s).
func (m *KeyPressed) String() string { return fmt.Sprintf("KeyPressed(%s)", m.Key) }
