package tui

import (
	"encoding/json"
	"fmt"
	"regexp"
	"strconv"
	"strings"
)

// Node is one declarative scene-protocol node. Build nodes with the helper
// functions (Label, Button, Row, Column, Table, Chart, ...) and refine them
// with the chainable methods, which return a modified copy:
//
//	tui.Column(
//		tui.Label("0").ID("value"),
//		tui.Row(tui.Button("-").ID("dec"), tui.Button("+").ID("inc")),
//	)
//
// Nodes are identified by string ids. The integer keys the protocol needs
// are allocated by the App when it mounts a tree and stay stable across
// re-mounts: a node with an id keeps the key of that id, and a node without
// one keeps the key of its position in the tree.
type Node struct {
	kind     string
	id       string
	classes  []string
	fields   map[string]any
	children []Node
	// hasChildren marks containers, whose children are encoded even when empty.
	hasChildren bool
	// button nodes carry their own key as their action.
	selfAction bool
}

// Custom returns a node of any scene-protocol kind; add its fields with Set.
// It is the escape hatch for kinds without a dedicated helper.
func Custom(kind string) Node { return Node{kind: kind} }

// Kind reports the node's protocol kind.
func (node Node) Kind() string { return node.kind }

// GetID reports the node's string id, or "" when it has none. (ID is the
// chainable setter.)
func (node Node) GetID() string { return node.id }

// IDValue reports the node's string id.
//
// Deprecated: Use [Node.GetID]. IDValue will be removed in 0.7.
func (node Node) IDValue() string { return node.GetID() }

// Children reports the node's children.
func (node Node) Children() []Node { return append([]Node(nil), node.children...) }

func (node Node) clone() Node {
	copied := node
	copied.classes = append([]string(nil), node.classes...)
	copied.children = append([]Node(nil), node.children...)
	if node.fields != nil {
		copied.fields = make(map[string]any, len(node.fields))
		for name, value := range node.fields {
			copied.fields[name] = value
		}
	}
	return copied
}

// ID gives the node a string id, used by stylesheets ("#value"), events,
// updates and tests. Ids must be unique within a mounted tree.
func (node Node) ID(id string) Node {
	copied := node.clone()
	copied.id = id
	return copied
}

// Class adds stylesheet classes (".warning").
func (node Node) Class(classes ...string) Node {
	copied := node.clone()
	for _, class := range classes {
		copied.classes = append(copied.classes, strings.Fields(class)...)
	}
	return copied
}

// Set sets a raw protocol field, for options without a dedicated method.
// The names "kind", "key", "id", "classes" and "children" are reserved.
func (node Node) Set(name string, value any) Node {
	copied := node.clone()
	if copied.fields == nil {
		copied.fields = map[string]any{}
	}
	copied.fields[name] = value
	return copied
}

// Disabled marks a control as disabled.
func (node Node) Disabled() Node { return node.Set("disabled", true) }

// Tooltip sets the node's hover tooltip.
func (node Node) Tooltip(text string) Node { return node.Set("tooltip", text) }

// BorderTitle sets the caption drawn in the node's top border.
func (node Node) BorderTitle(text string) Node { return node.Set("border_title", text) }

// Append returns a copy of a container with more children.
func (node Node) Append(children ...Node) Node {
	copied := node.clone()
	copied.children = append(copied.children, children...)
	copied.hasChildren = true
	return copied
}

// Placeholder sets an input's placeholder text.
func (node Node) Placeholder(text string) Node { return node.option("placeholder", text) }

// Password masks an input's characters.
func (node Node) Password() Node { return node.option("mask", "•") }

func (node Node) option(name string, value any) Node {
	options := map[string]any{}
	if existing, ok := node.fields["options"].(map[string]any); ok {
		for key, item := range existing {
			options[key] = item
		}
	}
	options[name] = value
	return node.Set("options", options)
}

// Label is a line of text (a "label" node).
func Label(text string) Node { return Custom("label").Set("text", text) }

// Static is an alias of Label, matching the Python layer's naming.
func Static(text string) Node { return Label(text) }

// Button is a push button. Activating it delivers ButtonPressed.
func Button(text string) Node {
	node := Custom("button").Set("text", text)
	node.selfAction = true
	return node
}

// Row lays its children out left to right.
func Row(children ...Node) Node { return Custom("row").Append(children...) }

// Column lays its children out top to bottom.
func Column(children ...Node) Node { return Custom("column").Append(children...) }

// Input is a one-line text field. Edits deliver InputChanged and Enter
// delivers InputSubmitted.
func Input(value string) Node {
	return Custom("editor").Set("mode", "field").Set("value", value)
}

// TextArea is a multi-line editor of the given height.
func TextArea(text string, rows int) Node {
	return Custom("editor").Set("mode", "document").Set("value", text).Set("rows", rows)
}

// Checkbox is a labelled check box. Toggling it delivers Toggled.
func Checkbox(label string, checked bool) Node {
	selected := []int{}
	if checked {
		selected = []int{1}
	}
	return Custom("choice").Set("control", "checkbox").
		Set("items", []map[string]any{{"key": 1, "label": label}}).Set("selected", selected)
}

// Header shows the app title across the top; the base stylesheet docks it.
func Header() Node { return Custom("header") }

// Footer shows the active key bindings across the bottom; the base
// stylesheet docks it.
func Footer() Node { return Custom("footer") }

// Rule is a horizontal line.
func Rule() Node { return Custom("rule").Set("orientation", "horizontal") }

// BigText draws large block-character text (a "big_text" node).
func BigText(text string) Node { return Custom("big_text").Set("text", text) }

// ProgressBar shows progress out of total.
func ProgressBar(progress, total float64) Node {
	return Custom("progress_bar").Set("progress", progress).Set("total", total)
}

// Sparkline is a one-row chart of recent values.
func Sparkline(samples []int, columns int) Node {
	if samples == nil {
		samples = []int{}
	}
	if columns <= 0 {
		columns = len(samples)
		if columns == 0 {
			columns = 1
		}
	}
	return Custom("sparkline").Set("samples", samples).Set("columns", columns)
}

// TableColumn is one table column: a header and an optional width (0 = auto).
type TableColumn struct {
	Header string
	Width  int
}

// Table is a data table of string cells. Selecting a row delivers
// TableRowSelected with the row's index.
func Table(columns []TableColumn, rows [][]string) Node {
	encodedColumns := make([]map[string]any, len(columns))
	for index, column := range columns {
		entry := map[string]any{"key": index + 1, "header": column.Header}
		if column.Width > 0 {
			entry["width"] = column.Width
		}
		encodedColumns[index] = entry
	}
	encodedRows := make([]map[string]any, len(rows))
	for index, row := range rows {
		cells := make(map[string]string, len(columns))
		for column := range columns {
			text := ""
			if column < len(row) {
				text = row[column]
			}
			cells[strconv.Itoa(column+1)] = text
		}
		encodedRows[index] = map[string]any{"key": index + 1, "cells": cells}
	}
	return Custom("table").Set("columns", encodedColumns).Set("rows", encodedRows)
}

// Point is one chart point.
type Point struct {
	X float64 `json:"x"`
	Y float64 `json:"y"`
}

// Dataset is one chart series.
type Dataset struct {
	Name   string
	Kind   string // "line" (default), "scatter", ...
	Points []Point
}

// ChartOptions are the common chart presentation settings. Extra holds
// further presentation fields ("annotations", "legend", ...) verbatim.
type ChartOptions struct {
	Rows                   int
	XMin, XMax, YMin, YMax *float64
	// Live keeps at most Capacity points per dataset and, with Follow,
	// slides the X axis to the newest point (append with App.AppendPoints).
	Capacity int
	Follow   bool
	// TimeLabels is "", "clock", "clock_minutes" or "elapsed".
	TimeLabels  string
	Interactive bool
	Extra       map[string]any
}

// Float returns a pointer to v, for the optional ChartOptions bounds.
func Float(v float64) *float64 { return &v }

// Chart is a line or scatter chart (a "chart" node with a presentation).
func Chart(datasets []Dataset, options ChartOptions) Node {
	rows := options.Rows
	if rows <= 0 {
		rows = 10
	}
	encoded := make([]map[string]any, len(datasets))
	for index, dataset := range datasets {
		kind := dataset.Kind
		if kind == "" {
			kind = "line"
		}
		points := dataset.Points
		if points == nil {
			points = []Point{}
		}
		entry := map[string]any{"kind": kind, "points": points}
		if dataset.Name != "" {
			entry["name"] = dataset.Name
		}
		encoded[index] = entry
	}
	presentation := map[string]any{"rows": rows, "datasets": encoded}
	axis := func(low, high *float64) map[string]any {
		bounds := map[string]any{}
		if low != nil {
			bounds["min"] = *low
		}
		if high != nil {
			bounds["max"] = *high
		}
		return bounds
	}
	if x := axis(options.XMin, options.XMax); len(x) > 0 {
		presentation["x"] = x
	}
	if y := axis(options.YMin, options.YMax); len(y) > 0 {
		presentation["y"] = y
	}
	if options.Capacity > 0 || options.Follow || options.TimeLabels != "" {
		live := map[string]any{}
		if options.Capacity > 0 {
			live["capacity"] = options.Capacity
		}
		if options.Follow {
			live["follow"] = true
		}
		if options.TimeLabels != "" {
			live["time_labels"] = options.TimeLabels
		}
		presentation["live"] = live
	}
	for name, value := range options.Extra {
		presentation[name] = value
	}
	node := Custom("chart").Set("presentation", presentation)
	if options.Interactive {
		node = node.Set("interactive", map[string]any{})
	}
	return node
}

var identifier = regexp.MustCompile(`^[A-Za-z_][A-Za-z0-9_-]*$`)

// mounted records what the App needs to translate events for one key.
type mounted struct {
	id   string
	kind string
}

// keyAllocator hands out integer keys that stay stable across mounts.
type keyAllocator struct {
	byIdentity map[string]uint64
	next       uint64
}

func newKeyAllocator() *keyAllocator {
	return &keyAllocator{byIdentity: map[string]uint64{}, next: 1}
}

func (allocator *keyAllocator) key(identity string) uint64 {
	if key, ok := allocator.byIdentity[identity]; ok {
		return key
	}
	key := allocator.next
	allocator.next++
	allocator.byIdentity[identity] = key
	return key
}

// encoded is a Node resolved to its protocol form.
type encoded map[string]any

// resolve assigns keys and builds the protocol tree, recording every node.
func (allocator *keyAllocator) resolve(root Node) (encoded, map[uint64]mounted, map[string]uint64, error) {
	nodes := map[uint64]mounted{}
	ids := map[string]uint64{}
	var walk func(node Node, identity string) (encoded, error)
	walk = func(node Node, identity string) (encoded, error) {
		if node.kind == "" {
			return nil, fmt.Errorf("tui: a node at %s has no kind", identity)
		}
		if node.id != "" {
			if !identifier.MatchString(node.id) {
				return nil, fmt.Errorf("tui: id %q must start with a letter or '_' and contain only letters, digits, '-' and '_'", node.id)
			}
			if _, taken := ids[node.id]; taken {
				return nil, fmt.Errorf("tui: id %q is used twice", node.id)
			}
			identity = "#" + node.id
		}
		key := allocator.key(identity)
		if node.id != "" {
			ids[node.id] = key
		}
		nodes[key] = mounted{id: node.id, kind: node.kind}
		out := encoded{}
		for name, value := range node.fields {
			out[name] = value
		}
		out["kind"] = node.kind
		out["key"] = key
		if node.id != "" {
			out["id"] = node.id
		}
		if len(node.classes) > 0 {
			out["classes"] = node.classes
		}
		if node.selfAction {
			out["action"] = key
		}
		if node.hasChildren {
			children := make([]encoded, 0, len(node.children))
			for index, child := range node.children {
				built, err := walk(child, identity+"/"+strconv.Itoa(index)+":"+child.kind)
				if err != nil {
					return nil, err
				}
				children = append(children, built)
			}
			out["children"] = children
		}
		return out, nil
	}
	tree, err := walk(root, "root:"+root.kind)
	if err == nil {
		resolveAccessible(tree, ids)
	}
	return tree, nodes, ids, err
}

// JSON encodes a node tree as the App would mount it on a fresh session,
// with keys allocated in tree order. It is useful for tests and debugging.
func JSON(root Node) ([]byte, error) {
	tree, _, _, err := newKeyAllocator().resolve(root)
	if err != nil {
		return nil, err
	}
	return json.Marshal(tree)
}
