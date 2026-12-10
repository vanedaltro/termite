package ui

import (
	"encoding/json"
	"fmt"
	"math"
	"sort"
	"strconv"
	"strings"
)

func init() {
	registerBuiltin((*Header)(nil), "Header")
	registerBuiltin((*Footer)(nil), "Footer")
	registerBuiltin((*Rule)(nil), "Rule")
	registerBuiltin((*Placeholder)(nil), "Placeholder")
	registerBuiltin((*Digits)(nil), "Digits")
	registerBuiltin((*LoadingIndicator)(nil), "LoadingIndicator")
	registerBuiltin((*Markdown)(nil), "Markdown")
	registerBuiltin((*MarkdownViewer)(nil), "MarkdownViewer")
	registerBuiltin((*Log)(nil), "Log")
	registerBuiltin((*ProgressBar)(nil), "ProgressBar")
	registerBuiltin((*Sparkline)(nil), "Sparkline")
	registerBuiltin((*DataTable)(nil), "DataTable")
	registerBuiltin((*Tree)(nil), "Tree")
	builtinCSS["Header"] = "Header { dock: top; }"
	builtinCSS["Footer"] = "Footer { dock: bottom; }"
	builtinCSS["MarkdownViewer"] = "MarkdownViewer { height: 1fr; }"
}

// Header shows the app title and subtitle across the top.
type Header struct {
	Widget
	ShowClock bool
}

// NewHeader returns a header.
func NewHeader(options ...Option) *Header {
	h := &Header{}
	h.init(h, options)
	return h
}

func (h *Header) nodeKind() string { return "header" }
func (h *Header) nodeFields() map[string]any {
	if h.ShowClock {
		return map[string]any{"clock": map[string]any{}}
	}
	return nil
}

// Footer shows the active key bindings across the bottom.
type Footer struct{ Widget }

// NewFooter returns a footer.
func NewFooter(options ...Option) *Footer {
	f := &Footer{}
	f.init(f, options)
	return f
}

func (f *Footer) nodeKind() string { return "footer" }

// Rule is a horizontal or vertical line.
type Rule struct {
	Widget
	// Orientation is "horizontal" or "vertical"; LineStyle is "solid",
	// "dashed", "double", ...
	Orientation string
	LineStyle   string
}

// NewRule returns a horizontal solid line.
func NewRule(options ...Option) *Rule {
	r := &Rule{Orientation: "horizontal", LineStyle: "solid"}
	r.init(r, options)
	return r
}

func (r *Rule) nodeKind() string { return "rule" }
func (r *Rule) nodeFields() map[string]any {
	fields := map[string]any{"orientation": r.Orientation}
	if r.LineStyle != "" && r.LineStyle != "solid" {
		fields["stroke"] = r.LineStyle
	}
	return fields
}

// Placeholder is a labelled box for laying out an interface.
type Placeholder struct {
	Widget
	Label string
}

// NewPlaceholder returns a placeholder box.
func NewPlaceholder(label string, options ...Option) *Placeholder {
	p := &Placeholder{Label: label}
	p.init(p, options)
	return p
}

func (p *Placeholder) nodeKind() string           { return "placeholder" }
func (p *Placeholder) nodeFields() map[string]any { return map[string]any{"text": p.Label} }

// Digits draws large digits with box characters. Update changes them in
// place with the runtime's set_digits operation.
type Digits struct {
	Widget
	value string
}

// NewDigits returns large digits.
func NewDigits(value string, options ...Option) *Digits {
	d := &Digits{value: value}
	d.init(d, options)
	return d
}

// Value reports the shown text.
func (d *Digits) Value() string { return d.value }

// Update shows new digits.
func (d *Digits) Update(value string) {
	d.value = value
	if d.mounted {
		d.call("set_digits", map[string]any{"key": d.key, "text": value})
		d.lastShallow = d.shallowNode()
	}
}

func (d *Digits) nodeKind() string           { return "digits" }
func (d *Digits) nodeFields() map[string]any { return map[string]any{"text": d.value} }

// LoadingIndicator is an animated busy indicator.
type LoadingIndicator struct{ Widget }

// NewLoadingIndicator returns a busy indicator.
func NewLoadingIndicator(options ...Option) *LoadingIndicator {
	l := &LoadingIndicator{}
	l.init(l, options)
	return l
}

func (l *LoadingIndicator) nodeKind() string { return "loading_indicator" }

// Markdown renders Markdown source; Update replaces it.
type Markdown struct {
	Widget
	source string
}

// NewMarkdown returns rendered Markdown.
func NewMarkdown(source string, options ...Option) *Markdown {
	m := &Markdown{source: source}
	m.init(m, options)
	return m
}

// Source reports the Markdown source.
func (m *Markdown) Source() string { return m.source }

// Update shows new source.
func (m *Markdown) Update(source string) {
	m.source = source
	m.Refresh()
}

func (m *Markdown) nodeKind() string           { return "markdown" }
func (m *Markdown) nodeFields() map[string]any { return map[string]any{"source": m.source} }

// MarkdownViewer is a scrolling, focusable Markdown document. Following a
// link posts LinkClicked.
type MarkdownViewer struct {
	Widget
	source string
	Rows   int
}

// NewMarkdownViewer returns a document viewer.
func NewMarkdownViewer(source string, options ...Option) *MarkdownViewer {
	m := &MarkdownViewer{source: source, Rows: 1000}
	m.init(m, options)
	return m
}

// Source reports the Markdown source.
func (m *MarkdownViewer) Source() string { return m.source }

// Update shows a new document from its top (the viewer remounts).
func (m *MarkdownViewer) Update(source string) {
	m.source = source
	m.remount()
}

// Heading is one Markdown heading.
type Heading struct {
	Level int    `json:"level"`
	Title string `json:"title"`
}

// Headings lists the document's headings (needs a running app).
func (m *MarkdownViewer) Headings() []Heading {
	var found []Heading
	if reply := m.call("markdown_headings", map[string]any{"source": m.source}); reply != nil {
		_ = json.Unmarshal(reply, &found)
	}
	return found
}

// ScrollToHeading scrolls so the zero-based heading is at the top.
func (m *MarkdownViewer) ScrollToHeading(index int) {
	if m.mounted {
		m.call("jump_markdown", map[string]any{"key": m.key, "heading": index})
	}
}

func (m *MarkdownViewer) nodeKind() string { return "markdown_viewer" }
func (m *MarkdownViewer) nodeFields() map[string]any {
	return map[string]any{"source": m.source, "rows": m.Rows}
}

func (m *MarkdownViewer) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "text_activated" {
		return
	}
	if target, ok := outcome["target"].(map[string]any); ok {
		if link, ok := target["link"].(string); ok {
			m.post(&LinkClicked{Viewer: m, Href: link})
		}
	}
}

// Log is an append-only log. Writes after mount go straight to the runtime
// with append_log_lines and never resubmit the scene.
type Log struct {
	Widget
	MaxLines   int
	AutoScroll bool
	Rows       int
	buffer     []string
	partial    string
	lines      int
}

// NewLog returns a log of 10 rows that follows its tail.
func NewLog(options ...Option) *Log {
	l := &Log{AutoScroll: true, Rows: 10}
	l.init(l, options)
	return l
}

// LineCount reports how many lines were written.
func (l *Log) LineCount() int { return l.lines }

// Write writes text; complete lines show at once, a trailing partial line waits.
func (l *Log) Write(text string) {
	lines := strings.Split(l.partial+text, "\n")
	l.partial = lines[len(lines)-1]
	if len(lines) > 1 {
		l.WriteLines(lines[:len(lines)-1]...)
	}
}

// WriteLines writes whole lines.
func (l *Log) WriteLines(lines ...string) {
	l.lines += len(lines)
	if l.mounted {
		l.call("append_log_lines", map[string]any{"key": l.key, "lines": lines, "scroll_end": l.AutoScroll})
	} else {
		l.buffer = append(l.buffer, lines...)
	}
}

// Clear empties the log.
func (l *Log) Clear() {
	l.buffer, l.partial, l.lines = nil, "", 0
	if l.mounted {
		l.call("clear_log", map[string]any{"key": l.key})
	}
}

// ScrollOffset reports the log's horizontal and vertical scroll offsets
// (0, 0 before mount).
func (l *Log) ScrollOffset() (x, y int) {
	if l.app == nil || l.key == 0 {
		return 0, 0
	}
	var state struct {
		Scroll [2]int `json:"scroll"`
	}
	if json.Unmarshal(l.call("widget_state", map[string]any{"key": l.key}), &state) != nil {
		return 0, 0
	}
	return state.Scroll[0], state.Scroll[1]
}

// ScrollTo moves the log's viewport to column x and line y, within its
// limits. Returning to the last line resumes following the tail when
// AutoScroll is on. It does nothing before mount.
func (l *Log) ScrollTo(x, y int) {
	l.later("scroll_log", map[string]any{"x": clampU16(x), "y": max(0, y)})
}

// ScrollHome scrolls to the first line, keeping the horizontal offset.
func (l *Log) ScrollHome() {
	x, _ := l.ScrollOffset()
	l.ScrollTo(x, 0)
}

// ScrollEnd scrolls to the last line, keeping the horizontal offset; with
// AutoScroll on, the log follows its tail again.
func (l *Log) ScrollEnd() {
	x, _ := l.ScrollOffset()
	l.ScrollTo(x, math.MaxInt32)
}

func (l *Log) onMounted() {
	if len(l.buffer) > 0 {
		buffered := l.buffer
		l.buffer = nil
		l.call("append_log_lines", map[string]any{"key": l.key, "lines": buffered, "scroll_end": l.AutoScroll})
	}
}

func (l *Log) nodeKind() string { return "log" }
func (l *Log) nodeFields() map[string]any {
	fields := map[string]any{"rows": l.Rows, "follow_tail": l.AutoScroll}
	if l.MaxLines > 0 {
		fields["max_lines"] = l.MaxLines
	}
	return fields
}

// ProgressBar shows progress with a percentage and an ETA.
type ProgressBar struct {
	Widget
	// Total is the amount of work; 0 means unknown.
	Total          float64
	progress       float64
	ShowBar        bool
	ShowPercentage bool
	ShowETA        bool
}

// NewProgressBar returns a bar for total units of work (0 for unknown).
func NewProgressBar(total float64, options ...Option) *ProgressBar {
	p := &ProgressBar{Total: total, ShowBar: true, ShowPercentage: true, ShowETA: true}
	p.init(p, options)
	return p
}

// Progress reports the work done.
func (p *ProgressBar) Progress() float64 { return p.progress }

// Advance adds work done.
func (p *ProgressBar) Advance(amount float64) { p.SetProgress(p.progress + amount) }

// SetProgress sets the work done.
func (p *ProgressBar) SetProgress(progress float64) {
	p.progress = progress
	p.Refresh()
}

// SetTotal changes the amount of work.
func (p *ProgressBar) SetTotal(total float64) {
	p.Total = total
	p.Refresh()
}

func (p *ProgressBar) nodeKind() string { return "progress_bar" }
func (p *ProgressBar) nodeFields() map[string]any {
	fields := map[string]any{"progress": p.progress}
	if p.Total > 0 {
		fields["total"] = p.Total
	}
	if !p.ShowBar {
		fields["show_bar"] = false
	}
	if !p.ShowPercentage {
		fields["show_percentage"] = false
	}
	if !p.ShowETA {
		fields["show_eta"] = false
	}
	return fields
}

// Sparkline is a one-row chart of recent values.
type Sparkline struct {
	Widget
	data    []float64
	Columns int
}

// NewSparkline returns a sparkline of data.
func NewSparkline(data []float64, options ...Option) *Sparkline {
	s := &Sparkline{data: append([]float64(nil), data...)}
	s.init(s, options)
	return s
}

// Data reports the values.
func (s *Sparkline) Data() []float64 { return append([]float64(nil), s.data...) }

// SetData replaces the values.
func (s *Sparkline) SetData(data []float64) {
	s.data = append([]float64(nil), data...)
	s.Refresh()
}

func (s *Sparkline) nodeKind() string { return "sparkline" }
func (s *Sparkline) nodeFields() map[string]any {
	samples := make([]int, len(s.data))
	for index, value := range s.data {
		samples[index] = int(math.RoundToEven(value))
	}
	columns := s.Columns
	if columns <= 0 {
		columns = max(1, len(s.data))
	}
	return map[string]any{"samples": samples, "columns": columns}
}

// ─── DataTable ─────────────────────────────────────────────────────────────

type tableColumn struct {
	id          int
	name, label string
	width       int
}

type tableRow struct {
	id    int
	name  string
	cells []string
}

// DataTable shows rows and columns with a cursor. Column and row keys are
// strings. Moving the cursor posts RowHighlighted; Enter posts RowSelected
// and CellSelected; a header click posts HeaderSelected.
type DataTable struct {
	Widget
	columns    []tableColumn
	rows       []tableRow
	ids        int
	ShowHeader bool
	ShowCursor bool
	// Height fixes the table's height in rows (0 for automatic).
	Height int
}

// NewDataTable returns an empty table.
func NewDataTable(options ...Option) *DataTable {
	t := &DataTable{ShowHeader: true, ShowCursor: true}
	t.init(t, options)
	return t
}

func (t *DataTable) nextID() int {
	t.ids++
	return t.ids
}

// RowCount reports the number of rows.
func (t *DataTable) RowCount() int { return len(t.rows) }

// Columns reports the column keys.
func (t *DataTable) Columns() []string {
	keys := make([]string, len(t.columns))
	for index, column := range t.columns {
		keys[index] = column.name
	}
	return keys
}

// Rows reports the row keys.
func (t *DataTable) Rows() []string {
	keys := make([]string, len(t.rows))
	for index, row := range t.rows {
		keys[index] = row.name
	}
	return keys
}

// AddColumn adds a column keyed by its label and returns the key.
func (t *DataTable) AddColumn(label string) (string, error) { return t.AddColumnKeyed(label, label, 0) }

// AddColumnKeyed adds a column with its own key and width (0 for automatic).
func (t *DataTable) AddColumnKeyed(label, key string, width int) (string, error) {
	for _, column := range t.columns {
		if column.name == key {
			return "", fmt.Errorf("ui: duplicate column key %q", key)
		}
	}
	t.columns = append(t.columns, tableColumn{id: t.nextID(), name: key, label: label, width: width})
	t.Refresh()
	return key, nil
}

// AddColumns adds columns keyed by their labels.
func (t *DataTable) AddColumns(labels ...string) error {
	for _, label := range labels {
		if _, err := t.AddColumn(label); err != nil {
			return err
		}
	}
	return nil
}

// AddRow adds a row of cells (formatted with fmt.Sprint) and returns its key.
func (t *DataTable) AddRow(cells ...any) string {
	name, _ := t.AddRowKeyed(fmt.Sprintf("row-%d-%d", len(t.rows), t.ids+1), cells...)
	return name
}

// AddRowKeyed adds a row with its own key.
func (t *DataTable) AddRowKeyed(key string, cells ...any) (string, error) {
	for _, row := range t.rows {
		if row.name == key {
			return "", fmt.Errorf("ui: duplicate row key %q", key)
		}
	}
	text := make([]string, len(cells))
	for index, cell := range cells {
		text[index] = fmt.Sprint(cell)
	}
	t.rows = append(t.rows, tableRow{id: t.nextID(), name: key, cells: text})
	t.Refresh()
	return key, nil
}

// RemoveRow removes a row by key.
func (t *DataTable) RemoveRow(key string) {
	kept := t.rows[:0:0]
	for _, row := range t.rows {
		if row.name != key {
			kept = append(kept, row)
		}
	}
	t.rows = kept
	t.Refresh()
}

// Clear removes every row, and every column too when columns is true.
func (t *DataTable) Clear(columns bool) {
	t.rows = nil
	if columns {
		t.columns = nil
	}
	t.Refresh()
}

func (t *DataTable) row(key string) (*tableRow, error) {
	for index := range t.rows {
		if t.rows[index].name == key {
			return &t.rows[index], nil
		}
	}
	return nil, fmt.Errorf("ui: no row %q", key)
}

func (t *DataTable) columnIndex(key string) (int, error) {
	for index, column := range t.columns {
		if column.name == key {
			return index, nil
		}
	}
	return 0, fmt.Errorf("ui: no column %q", key)
}

// Row returns a row's cells.
func (t *DataTable) Row(key string) ([]string, error) {
	row, err := t.row(key)
	if err != nil {
		return nil, err
	}
	return append([]string(nil), row.cells...), nil
}

// Cell returns one cell.
func (t *DataTable) Cell(rowKey, columnKey string) (string, error) {
	row, err := t.row(rowKey)
	if err != nil {
		return "", err
	}
	index, err := t.columnIndex(columnKey)
	if err != nil {
		return "", err
	}
	if index < len(row.cells) {
		return row.cells[index], nil
	}
	return "", nil
}

// UpdateCell changes one cell.
func (t *DataTable) UpdateCell(rowKey, columnKey string, value any) error {
	row, err := t.row(rowKey)
	if err != nil {
		return err
	}
	index, err := t.columnIndex(columnKey)
	if err != nil {
		return err
	}
	for len(row.cells) <= index {
		row.cells = append(row.cells, "")
	}
	row.cells[index] = fmt.Sprint(value)
	t.Refresh()
	return nil
}

// MoveCursor moves the cursor to the cell at rowKey and columnKey; an empty
// key keeps that coordinate. The table scrolls the cell into view and
// posts RowHighlighted when the highlighted row changes. It reports an
// error for an unknown key and does nothing before mount.
func (t *DataTable) MoveCursor(rowKey, columnKey string) error {
	fields := map[string]any{}
	if rowKey != "" {
		row, err := t.row(rowKey)
		if err != nil {
			return err
		}
		fields["row"] = row.id
	}
	if columnKey != "" {
		index, err := t.columnIndex(columnKey)
		if err != nil {
			return err
		}
		fields["column"] = t.columns[index].id
	}
	t.later("move_table_cursor", fields)
	return nil
}

// Sort orders the rows by the text of the given columns, the first column
// first, in lexicographic order (descending when reverse is true). Rows
// with equal values keep their order, and the cursor stays on its row.
func (t *DataTable) Sort(columnKeys []string, reverse bool) error {
	indexes := make([]int, len(columnKeys))
	for position, key := range columnKeys {
		index, err := t.columnIndex(key)
		if err != nil {
			return err
		}
		indexes[position] = index
	}
	cell := func(row tableRow, index int) string {
		if index < len(row.cells) {
			return row.cells[index]
		}
		return ""
	}
	sort.SliceStable(t.rows, func(a, b int) bool {
		for _, index := range indexes {
			left, right := cell(t.rows[a], index), cell(t.rows[b], index)
			if left != right {
				return (left < right) != reverse
			}
		}
		return false
	})
	t.Refresh()
	return nil
}

func (t *DataTable) nodeKind() string { return "table" }

func (t *DataTable) nodeFields() map[string]any {
	columns := make([]map[string]any, len(t.columns))
	for index, column := range t.columns {
		entry := map[string]any{"key": column.id, "header": column.label}
		if column.width > 0 {
			entry["width"] = column.width
		}
		columns[index] = entry
	}
	rows := make([]map[string]any, len(t.rows))
	for index, row := range t.rows {
		cells := map[string]string{}
		for position, column := range t.columns {
			text := ""
			if position < len(row.cells) {
				text = row.cells[position]
			}
			cells[strconv.Itoa(column.id)] = text
		}
		rows[index] = map[string]any{"key": row.id, "cells": cells}
	}
	fields := map[string]any{"columns": columns, "rows": rows}
	options := map[string]any{}
	if !t.ShowHeader {
		options["header"] = false
	}
	if t.Height > 0 {
		options["height"] = t.Height
	}
	if len(options) > 0 {
		fields["options"] = options
	}
	if !t.ShowCursor {
		fields["show_cursor"] = false
	}
	return fields
}

func (t *DataTable) onOutcome(outcome map[string]any) {
	switch outcome["kind"] {
	case "table_selected":
		position, _ := outcome["position"].(map[string]any)
		rowID, columnID := toInt(position["row"]), toInt(position["column"])
		index := -1
		for position, row := range t.rows {
			if row.id == rowID {
				index = position
			}
		}
		if index < 0 {
			return
		}
		row := t.rows[index]
		if activated, _ := outcome["activated"].(bool); activated {
			t.post(&RowSelected{DataTable: t, CursorRow: index, RowKey: row.name})
			for _, column := range t.columns {
				if column.id == columnID {
					value, _ := t.Cell(row.name, column.name)
					t.post(&CellSelected{DataTable: t, Value: value, RowKey: row.name, ColumnKey: column.name})
				}
			}
		} else {
			t.post(&RowHighlighted{DataTable: t, CursorRow: index, RowKey: row.name})
		}
	case "table_header_selected":
		columnID := toInt(outcome["column"])
		for _, column := range t.columns {
			if column.id == columnID {
				t.post(&HeaderSelected{DataTable: t, ColumnKey: column.name, Label: column.label})
			}
		}
	}
}

// ─── Tree ──────────────────────────────────────────────────────────────────

// TreeNode is a node of a Tree, with a label, optional data and children.
type TreeNode struct {
	Label       string
	Data        any
	tree        *Tree
	children    []*TreeNode
	parent      *TreeNode
	expand      bool
	allowExpand bool
	id          int
}

func newTreeNode(tree *Tree, label string, data any, expand, allowExpand bool) *TreeNode {
	tree.nodeIDs++
	node := &TreeNode{Label: label, Data: data, tree: tree, expand: expand, allowExpand: allowExpand, id: tree.nodeIDs}
	tree.nodes[node.id] = node
	return node
}

// Add adds a branch and returns it.
func (n *TreeNode) Add(label string, data any) *TreeNode {
	child := newTreeNode(n.tree, label, data, false, true)
	child.parent = n
	n.children = append(n.children, child)
	n.tree.Refresh()
	return child
}

// AddLeaf adds a node that cannot expand.
func (n *TreeNode) AddLeaf(label string, data any) *TreeNode {
	child := n.Add(label, data)
	child.allowExpand = false
	return child
}

// Expand opens the branch (before it mounts, or call Refresh).
func (n *TreeNode) Expand() *TreeNode {
	n.expand = true
	return n
}

// RemoveChildren removes the branch's children.
func (n *TreeNode) RemoveChildren() {
	n.children = nil
	n.tree.Refresh()
}

// Children reports the node's children.
func (n *TreeNode) Children() []*TreeNode { return append([]*TreeNode(nil), n.children...) }

// Parent reports the parent node, or nil for the root.
func (n *TreeNode) Parent() *TreeNode { return n.parent }

// IsExpanded reports whether the branch is open.
func (n *TreeNode) IsExpanded() bool { return n.expand }

// ID reports the node's id within its tree.
func (n *TreeNode) ID() int { return n.id }

func (n *TreeNode) entry() map[string]any {
	entry := map[string]any{"key": n.id, "label": n.Label}
	if len(n.children) > 0 || n.allowExpand {
		branch := make([]map[string]any, len(n.children))
		for index, child := range n.children {
			branch[index] = child.entry()
		}
		entry["children"] = map[string]any{"branch": branch}
	}
	return entry
}

// Tree is an expandable tree with a root TreeNode. The cursor posts
// NodeHighlighted, Enter NodeSelected, and expanding or collapsing a branch
// NodeExpanded or NodeCollapsed.
type Tree struct {
	Widget
	nodeIDs    int
	nodes      map[int]*TreeNode
	root       *TreeNode
	Rows       int
	ShowRoot   bool
	cursorNode *TreeNode
}

// NewTree returns a tree whose expanded root is labelled label.
func NewTree(label string, data any, options ...Option) *Tree {
	t := &Tree{nodes: map[int]*TreeNode{}, Rows: 10, ShowRoot: true}
	t.root = newTreeNode(t, label, data, true, true)
	t.init(t, options)
	return t
}

// Root returns the root node.
func (t *Tree) Root() *TreeNode { return t.root }

// CursorNode returns the node under the cursor, or nil.
func (t *Tree) CursorNode() *TreeNode { return t.cursorNode }

// NodeByID returns a node by its id.
func (t *Tree) NodeByID(id int) *TreeNode { return t.nodes[id] }

func (t *Tree) nodeKind() string { return "tree" }

func (t *Tree) nodeFields() map[string]any {
	var entries []map[string]any
	if t.ShowRoot {
		entries = []map[string]any{t.root.entry()}
	} else {
		entries = make([]map[string]any, 0, len(t.root.children))
		for _, child := range t.root.children {
			entries = append(entries, child.entry())
		}
	}
	expanded := []int{}
	for id := 1; id <= t.nodeIDs; id++ {
		if node, ok := t.nodes[id]; ok && node.expand {
			expanded = append(expanded, id)
		}
	}
	return map[string]any{"rows": t.Rows, "entries": entries, "expanded": expanded}
}

func (t *Tree) onOutcome(outcome map[string]any) {
	node, ok := t.nodes[toInt(outcome["item"])]
	if !ok {
		return
	}
	switch outcome["kind"] {
	case "cursor":
		t.cursorNode = node
		t.post(&NodeHighlighted{Tree: t, Node: node})
	case "activated":
		t.cursorNode = node
		t.post(&NodeSelected{Tree: t, Node: node})
	case "tree_expanded":
		node.expand, _ = outcome["expanded"].(bool)
		t.lastShallow = t.shallowNode()
		if node.expand {
			t.post(&NodeExpanded{Tree: t, Node: node})
		} else {
			t.post(&NodeCollapsed{Tree: t, Node: node})
		}
	}
}
