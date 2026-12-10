package ui

import (
	"encoding/json"
	"fmt"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

func init() {
	registerBuiltin((*Container)(nil), "Container")
	registerBuiltin((*Vertical)(nil), "Vertical", "Container")
	registerBuiltin((*Horizontal)(nil), "Horizontal", "Container")
	registerBuiltin((*VerticalScroll)(nil), "VerticalScroll", "Vertical", "Container")
	registerBuiltin((*ScrollView)(nil), "ScrollView", "VerticalScroll", "Vertical", "Container")
	registerBuiltin((*HorizontalScroll)(nil), "HorizontalScroll", "Horizontal", "Container")
	registerBuiltin((*Grid)(nil), "Grid", "Container")
	registerBuiltin((*Center)(nil), "Center", "Container")
	registerBuiltin((*Middle)(nil), "Middle", "Container")
	registerBuiltin((*TabPane)(nil), "TabPane", "Container")
	registerBuiltin((*Split)(nil), "Split")
	registerBuiltin((*TabbedContent)(nil), "TabbedContent")
	registerBuiltin((*Tabs)(nil), "Tabs")
	registerBuiltin((*Chart)(nil), "Chart")
	registerBuiltin((*BarChart)(nil), "BarChart")
	registerBuiltin((*Histogram)(nil), "Histogram")
	registerBuiltin((*Heatmap)(nil), "Heatmap")
	registerBuiltin((*BigText)(nil), "BigText")
	builtinCSS["VerticalScroll"] = "VerticalScroll { overflow-y: auto; height: 1fr; }"
	builtinCSS["ScrollView"] = "ScrollView { overflow-y: auto; height: 1fr; }"
	builtinCSS["HorizontalScroll"] = "HorizontalScroll { overflow-x: auto; }"
	builtinCSS["Grid"] = "Grid { layout: grid; grid-size: 2; }"
	builtinCSS["Center"] = "Center { align: center top; }"
	builtinCSS["Middle"] = "Middle { align: left middle; }"
}

// ─── Containers ────────────────────────────────────────────────────────────

// Container lays its children out top to bottom (a column node), or left
// to right for the row-based containers.
type Container struct {
	Widget
	row bool
}

func (c *Container) nodeKind() string {
	if c.row {
		return "row"
	}
	return "column"
}

// NewContainer returns a vertical container.
func NewContainer(options ...Option) *Container {
	c := &Container{}
	c.init(c, options)
	return c
}

// Vertical stacks its children top to bottom.
type Vertical struct{ Container }

// NewVertical returns a column; pass children with Children or Compose.
func NewVertical(options ...Option) *Vertical {
	v := &Vertical{}
	v.init(v, options)
	return v
}

// Horizontal places its children side by side.
type Horizontal struct{ Container }

// NewHorizontal returns a row.
func NewHorizontal(options ...Option) *Horizontal {
	h := &Horizontal{Container{row: true}}
	h.init(h, options)
	return h
}

// VerticalScroll is a column that scrolls when its children overflow.
type VerticalScroll struct{ Container }

// NewVerticalScroll returns a scrolling column.
func NewVerticalScroll(options ...Option) *VerticalScroll {
	v := &VerticalScroll{}
	v.init(v, options)
	return v
}

// ScrollView is a scrolling column, the same as VerticalScroll. Textual's
// ScrollView is a different widget (a scrollable canvas for line-based
// rendering), so the name misleads porters.
//
// Deprecated: Use [VerticalScroll]. ScrollView will be removed in 0.7.
type ScrollView struct{ Container }

// NewScrollView returns a scrolling column.
//
// Deprecated: Use [NewVerticalScroll]. NewScrollView will be removed in
// 0.7.
func NewScrollView(options ...Option) *ScrollView {
	s := &ScrollView{}
	s.init(s, options)
	return s
}

// HorizontalScroll is a row that scrolls when its children overflow.
type HorizontalScroll struct{ Container }

// NewHorizontalScroll returns a scrolling row.
func NewHorizontalScroll(options ...Option) *HorizontalScroll {
	h := &HorizontalScroll{Container{row: true}}
	h.init(h, options)
	return h
}

// Grid is a stylesheet grid: set grid-size, grid-columns and grid-gutter.
type Grid struct{ Container }

// NewGrid returns a two-column grid.
func NewGrid(options ...Option) *Grid {
	g := &Grid{}
	g.init(g, options)
	return g
}

// Center centres its children horizontally.
type Center struct{ Container }

// NewCenter returns a centring container.
func NewCenter(options ...Option) *Center {
	c := &Center{}
	c.init(c, options)
	return c
}

// Middle centres its children vertically.
type Middle struct{ Container }

// NewMiddle returns a vertically centring container.
func NewMiddle(options ...Option) *Middle {
	m := &Middle{}
	m.init(m, options)
	return m
}

// ─── Split ─────────────────────────────────────────────────────────────────

// PaneSize is a Split pane's initial size: Cells, or else a Fraction.
type PaneSize struct {
	Cells    int
	Fraction float64
}

// Split shows its children as resizable panes. Dragging a divider or
// collapsing a pane posts SplitResized.
type Split struct {
	Widget
	// Orientation is "horizontal" (side by side) or "vertical".
	Orientation string
	Sizes       []PaneSize
	Collapsible bool
	Step        int
}

// NewSplit returns side-by-side panes.
func NewSplit(options ...Option) *Split {
	s := &Split{Orientation: "horizontal", Step: 1}
	s.init(s, options)
	return s
}

func (s *Split) nodeKind() string { return "split" }
func (s *Split) nodeFields() map[string]any {
	return map[string]any{"orientation": s.Orientation, "step": s.Step}
}

func (s *Split) attachChildren(node map[string]any) {
	panes := make([]map[string]any, len(s.children))
	for index, child := range s.children {
		pane := map[string]any{"node": child.build()}
		if index < len(s.Sizes) {
			if size := s.Sizes[index]; size.Cells > 0 {
				pane["size"] = map[string]any{"cells": size.Cells}
			} else if size.Fraction > 0 {
				pane["size"] = map[string]any{"fraction": size.Fraction}
			}
		}
		if s.Collapsible {
			pane["collapsible"] = true
		}
		panes[index] = pane
	}
	node["panes"] = panes
}

func (s *Split) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "split_resized" {
		return
	}
	var resized struct {
		Sizes     []int  `json:"sizes"`
		Collapsed []bool `json:"collapsed"`
	}
	if data, err := json.Marshal(outcome); err == nil && json.Unmarshal(data, &resized) == nil {
		s.post(&SplitResized{Split: s, Sizes: resized.Sizes, Collapsed: resized.Collapsed})
	}
}

// ─── Tabs ──────────────────────────────────────────────────────────────────

// TabPane is one page of a TabbedContent.
type TabPane struct {
	Container
	Title string
}

// NewTabPane returns a page titled title.
func NewTabPane(title string, options ...Option) *TabPane {
	p := &TabPane{Title: title}
	p.init(p, options)
	return p
}

// TabbedContent shows TabPane children behind a row of tabs. Other
// children are wrapped in panes titled from titles, in order. Switching
// pages posts TabActivated.
type TabbedContent struct {
	Widget
	titles []string
	active string
}

// NewTabbedContent returns tabs whose plain children take titles in order.
func NewTabbedContent(titles []string, options ...Option) *TabbedContent {
	t := &TabbedContent{titles: append([]string(nil), titles...)}
	t.init(t, options)
	return t
}

func (t *TabbedContent) wrapChild(child *Widget) *Widget {
	if _, ok := child.self.(*TabPane); ok {
		return child
	}
	index := len(t.children)
	title := fmt.Sprintf("Tab %d", index+1)
	if index < len(t.titles) {
		title = t.titles[index]
	}
	pane := NewTabPane(title)
	pane.Widget.addChild(child)
	return &pane.Widget
}

// Active reports the id of the visible pane ("" for the first).
func (t *TabbedContent) Active() string { return t.active }

// SetActive shows the pane with this id.
func (t *TabbedContent) SetActive(paneID string) error {
	pane := t.pane(paneID)
	if pane == nil {
		return fmt.Errorf("ui: no pane with id %q", paneID)
	}
	t.active = paneID
	if t.mounted && pane.key != 0 {
		t.call("set_pane", map[string]any{"key": t.key, "pane": pane.key})
		t.lastShallow = t.shallowNode()
	}
	return nil
}

func (t *TabbedContent) pane(id string) *TabPane {
	for _, child := range t.children {
		if pane, ok := child.self.(*TabPane); ok && pane.id == id {
			return pane
		}
	}
	return nil
}

// ActivePane returns the visible pane.
func (t *TabbedContent) ActivePane() *TabPane {
	for _, child := range t.children {
		if pane, ok := child.self.(*TabPane); ok && (t.active == "" || pane.id == t.active) {
			return pane
		}
	}
	return nil
}

func (t *TabbedContent) nodeKind() string { return "panes" }
func (t *TabbedContent) nodeFields() map[string]any {
	fields := map[string]any{"mode": "tabs"}
	if pane := t.ActivePane(); pane != nil && pane.key != 0 {
		fields["active"] = pane.key
	}
	return fields
}

func (t *TabbedContent) attachChildren(node map[string]any) {
	items := make([]map[string]any, len(t.children))
	for index, child := range t.children {
		title := ""
		if pane, ok := child.self.(*TabPane); ok {
			title = pane.Title
		}
		items[index] = map[string]any{"label": title, "node": child.build()}
	}
	node["items"] = items
}

func (t *TabbedContent) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "pane_changed" {
		return
	}
	var found *TabPane
	key := uint64(toInt(outcome["pane"]))
	for _, child := range t.children {
		if pane, ok := child.self.(*TabPane); ok && child.key == key {
			found = pane
		}
	}
	t.active = ""
	if found != nil {
		t.active = found.id
	}
	t.lastShallow = t.shallowNode()
	t.post(&TabActivated{TabbedContent: t, Pane: found})
}

// Tabs is a row of tab labels without pages; selecting one posts TabsActivated.
type Tabs struct {
	Widget
	Labels   []string
	active   int
	pageKeys []uint64
}

// NewTabs returns tab labels with the first active.
func NewTabs(labels []string, options ...Option) *Tabs {
	t := &Tabs{Labels: append([]string(nil), labels...)}
	t.init(t, options)
	return t
}

// Active reports the selected index.
func (t *Tabs) Active() int { return t.active }

// SetActive selects a tab (before it mounts, or call Refresh).
func (t *Tabs) SetActive(index int) { t.active = index }

func (t *Tabs) nodeKind() string { return "panes" }
func (t *Tabs) nodeFields() map[string]any {
	for len(t.pageKeys) < len(t.Labels) && t.app != nil {
		t.pageKeys = append(t.pageKeys, t.app.allocateKey())
	}
	items := make([]map[string]any, 0, len(t.Labels))
	for index, label := range t.Labels {
		if index >= len(t.pageKeys) {
			break
		}
		items = append(items, map[string]any{"label": label,
			"node": map[string]any{"kind": "label", "key": t.pageKeys[index], "text": ""}})
	}
	fields := map[string]any{"mode": "tabs", "items": items}
	if t.active >= 0 && t.active < len(t.pageKeys) {
		fields["active"] = t.pageKeys[t.active]
	}
	return fields
}

func (t *Tabs) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "pane_changed" {
		return
	}
	key := uint64(toInt(outcome["pane"]))
	for index, page := range t.pageKeys {
		if page == key && index < len(t.Labels) {
			t.active = index
			t.lastShallow = t.shallowNode()
			t.post(&TabsActivated{Tabs: t, Index: index, Label: t.Labels[index]})
		}
	}
}

// ─── Charts ────────────────────────────────────────────────────────────────

// Point is one chart point.
type Point = tui.Point

// Dataset is one chart series. Extra holds further dataset fields
// (styles, ...) verbatim.
type Dataset struct {
	Name   string
	Kind   string // "line" (default), "scatter", ...
	Points []Point
	Extra  map[string]any
}

func (d Dataset) encode() map[string]any {
	entry := map[string]any{}
	for name, value := range d.Extra {
		entry[name] = value
	}
	if d.Name != "" {
		entry["name"] = d.Name
	}
	kind := d.Kind
	if kind == "" {
		kind = "line"
	}
	entry["kind"] = kind
	points := d.Points
	if points == nil {
		points = []Point{}
	}
	entry["points"] = append([]Point(nil), points...)
	return entry
}

// Chart is a line or scatter chart. Options holds further presentation
// fields (x, y, legend, annotations, live, ...); the runtime needs x and y
// bounds ({"min": ..., "max": ...}) unless the chart is live. Interactive adds the
// crosshair, zoom and pan, which post ChartCursorMoved and ChartViewChanged.
type Chart struct {
	Widget
	datasets    []Dataset
	Rows        int
	Interactive bool
	// InteractiveOptions configures the interaction ({} by default).
	InteractiveOptions map[string]any
	Options            map[string]any
}

// NewChart returns a chart of 10 rows.
func NewChart(datasets []Dataset, options ...Option) *Chart {
	c := &Chart{datasets: append([]Dataset(nil), datasets...), Rows: 10}
	c.init(c, options)
	return c
}

// Datasets reports the series.
func (c *Chart) Datasets() []Dataset { return append([]Dataset(nil), c.datasets...) }

// SetDatasets replaces the series.
func (c *Chart) SetDatasets(datasets []Dataset) {
	c.datasets = append([]Dataset(nil), datasets...)
	c.Refresh()
}

// Append pushes points onto a series, given by index or name, with the
// runtime's append_chart_points operation (no resubmission).
func (c *Chart) Append(dataset any, points ...Point) error {
	target := -1
	switch value := dataset.(type) {
	case int:
		target = value
	case string:
		for index, entry := range c.datasets {
			if entry.Name == value {
				target = index
			}
		}
	}
	if target < 0 || target >= len(c.datasets) {
		return fmt.Errorf("ui: no dataset %v", dataset)
	}
	c.datasets[target].Points = append(c.datasets[target].Points, points...)
	if !c.mounted {
		return nil
	}
	if points == nil {
		points = []Point{}
	}
	if _, err := c.app.Call("append_chart_points", map[string]any{"key": c.key, "dataset": dataset, "points": points}); err != nil {
		return err
	}
	c.lastShallow = c.shallowNode()
	return nil
}

func (c *Chart) nodeKind() string { return "chart" }

func (c *Chart) nodeFields() map[string]any {
	datasets := make([]map[string]any, len(c.datasets))
	for index, dataset := range c.datasets {
		datasets[index] = dataset.encode()
	}
	presentation := map[string]any{"rows": c.Rows, "datasets": datasets}
	for name, value := range c.Options {
		presentation[name] = value
	}
	fields := map[string]any{"presentation": presentation}
	if c.Interactive {
		interactive := map[string]any{}
		for name, value := range c.InteractiveOptions {
			interactive[name] = value
		}
		fields["interactive"] = interactive
	}
	return fields
}

func (c *Chart) onOutcome(outcome map[string]any) {
	switch outcome["kind"] {
	case "chart_cursor":
		var cursor json.RawMessage
		if value, ok := outcome["cursor"]; ok && value != nil {
			cursor, _ = json.Marshal(value)
		}
		c.post(&ChartCursorMoved{Chart: c, Cursor: cursor})
	case "chart_view":
		view, _ := json.Marshal(outcome["view"])
		zoomed, _ := outcome["zoomed"].(bool)
		c.post(&ChartViewChanged{Chart: c, View: view, Zoomed: zoomed})
	}
}

// BarChart shows grouped, stacked or percent bars over categories. Each
// series is a protocol series object ({"name": ..., "values": [...]}).
type BarChart struct {
	Widget
	Series     []map[string]any
	Categories []string
	Rows       int
	Options    map[string]any
}

// NewBarChart returns a bar chart of 10 rows.
func NewBarChart(series []map[string]any, categories []string, options ...Option) *BarChart {
	b := &BarChart{Series: series, Categories: categories, Rows: 10}
	b.init(b, options)
	return b
}

func (b *BarChart) nodeKind() string { return "bar_chart" }
func (b *BarChart) nodeFields() map[string]any {
	categories := b.Categories
	if categories == nil {
		categories = []string{}
	}
	series := b.Series
	if series == nil {
		series = []map[string]any{}
	}
	fields := map[string]any{"rows": b.Rows, "categories": categories, "series": series}
	for name, value := range b.Options {
		fields[name] = value
	}
	return fields
}

// Histogram shows the distribution of raw samples.
type Histogram struct {
	Widget
	Samples []float64
	Rows    int
	Options map[string]any
}

// NewHistogram returns a histogram of 10 rows.
func NewHistogram(samples []float64, options ...Option) *Histogram {
	h := &Histogram{Samples: samples, Rows: 10}
	h.init(h, options)
	return h
}

func (h *Histogram) nodeKind() string { return "histogram" }
func (h *Histogram) nodeFields() map[string]any {
	samples := h.Samples
	if samples == nil {
		samples = []float64{}
	}
	fields := map[string]any{"rows": h.Rows, "samples": samples}
	for name, value := range h.Options {
		fields[name] = value
	}
	return fields
}

// Heatmap shades rows of values by magnitude.
type Heatmap struct {
	Widget
	Values  [][]float64
	Options map[string]any
}

// NewHeatmap returns a heatmap.
func NewHeatmap(values [][]float64, options ...Option) *Heatmap {
	h := &Heatmap{Values: values}
	h.init(h, options)
	return h
}

func (h *Heatmap) nodeKind() string { return "heatmap" }
func (h *Heatmap) nodeFields() map[string]any {
	values := h.Values
	if values == nil {
		values = [][]float64{}
	}
	fields := map[string]any{"values": values}
	for name, value := range h.Options {
		fields[name] = value
	}
	return fields
}

// BigText draws large block-character text. Update changes it with the
// runtime's set_big_text operation rather than a resubmission.
type BigText struct {
	Widget
	text  string
	Font  string
	Align string
}

// NewBigText returns large text.
func NewBigText(text string, options ...Option) *BigText {
	b := &BigText{text: text}
	b.init(b, options)
	return b
}

// Text reports the shown text.
func (b *BigText) Text() string { return b.text }

// Update shows new text.
func (b *BigText) Update(text string) {
	b.text = text
	if b.mounted {
		b.call("set_big_text", map[string]any{"key": b.key, "text": text})
		b.lastShallow = b.shallowNode()
	}
}

func (b *BigText) nodeKind() string { return "big_text" }
func (b *BigText) nodeFields() map[string]any {
	fields := map[string]any{"text": b.text}
	if b.Font != "" {
		fields["font"] = b.Font
	}
	if b.Align != "" {
		fields["align"] = b.Align
	}
	return fields
}
