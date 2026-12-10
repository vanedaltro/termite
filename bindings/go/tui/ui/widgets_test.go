package ui_test

import (
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Form holds the controls whose runtime outcomes become typed messages.
type Form struct {
	ui.App
	log []string
}

func NewForm() *Form {
	app := &Form{}
	app.DisableCommandPalette = true
	return app
}

func (app *Form) Compose(c *ui.Composer) {
	c.With(ui.NewVertical(ui.ID("body")), func() {
		c.Add(ui.NewInput("", "Name", ui.ID("name")))
		c.Add(ui.NewCheckbox("Bold", false, ui.ID("bold")))
		c.Add(ui.NewSwitch(false, ui.ID("dark")))
		c.Add(ui.NewListViewOf([]string{"one", "two"}, ui.ID("list")))
		c.Add(ui.NewTextArea("", ui.ID("notes")))
		c.Add(ui.NewRadioSet([]string{"small", "large"}, ui.ID("size")))
	})
}

func (app *Form) add(format string, args ...any) {
	app.log = append(app.log, fmt.Sprintf(format, args...))
}

func (app *Form) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#name", func(_ *ui.Context, m *ui.InputChanged) { app.add("changed %s", m.Value) }),
		ui.On("Input", func(_ *ui.Context, m *ui.InputSubmitted) { app.add("submitted %s", m.Value) }),
		ui.On("#bold", func(_ *ui.Context, m *ui.CheckboxChanged) { app.add("checkbox %v", m.Value) }),
		ui.On("", func(_ *ui.Context, m *ui.SwitchChanged) { app.add("switch %v", m.Value) }),
		ui.On("", func(_ *ui.Context, m *ui.ListViewHighlighted) { app.add("highlighted %d", m.Index) }),
		ui.On("", func(_ *ui.Context, m *ui.ListViewSelected) { app.add("selected %s", m.Item.Label) }),
		ui.On("#size", func(_ *ui.Context, m *ui.RadioSetChanged) { app.add("radio %d %s", m.Index, m.Pressed) }),
		ui.On("", func(_ *ui.Context, m *ui.TextAreaChanged) { app.add("text %q", m.TextArea.Text()) }),
		ui.On("", func(_ *ui.Context, m *ui.Focused) { app.add("focus %s", m.Control().(interface{ ID() string }).ID()) }),
	}
}

func TestControlOutcomesBecomeTypedMessages(t *testing.T) {
	app := NewForm()
	pilot := tuitest.RunTest(t, app, 40, 20)
	expect := func(want ...string) {
		t.Helper()
		if !reflect.DeepEqual(app.log, want) {
			t.Fatalf("log %q, want %q", app.log, want)
		}
		app.log = nil
	}
	focus := func(selector string) {
		t.Helper()
		ui.MustQueryOne[ui.Element](app, selector).(interface{ Focus() }).Focus()
		pilot.Pause()
		app.log = nil
	}
	focus("#name")
	pilot.Type("hi")
	pilot.Press("enter")
	expect("changed h", "changed hi", "submitted hi")
	focus("#bold")
	pilot.Press("enter")
	expect("checkbox true")
	if !ui.MustQueryOne[*ui.Checkbox](app, "#bold").Value() {
		t.Fatal("the checkbox is not checked")
	}
	focus("#dark")
	pilot.Press("enter")
	expect("switch true")
	focus("#list")
	pilot.Press("down", "enter")
	expect("highlighted 1", "selected two")
	focus("#notes")
	pilot.Type("ok")
	expect(`text "o"`, `text "ok"`)
	focus("#size")
	pilot.Press("down", "enter")
	expect("radio 1 large")
	ui.MustQueryOne[*ui.Checkbox](app, "#bold").SetValue(false)
	pilot.Pause()
	expect("checkbox false")
}

// Sizes is a radio set of three sizes that records every change.
type Sizes struct {
	ui.App
	log []string
}

func (app *Sizes) Compose(c *ui.Composer) {
	c.Add(ui.NewRadioSet([]string{"small", "medium", "large"}, ui.ID("size")))
}

func (app *Sizes) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#size", func(_ *ui.Context, m *ui.RadioSetChanged) {
			app.log = append(app.log, fmt.Sprintf("%d %s", m.Index, m.Pressed))
		}),
	}
}

func TestRadioSetShowsEveryOptionAndPressesOne(t *testing.T) {
	app := &Sizes{}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 20, 5)
	sizes := ui.MustQueryOne[*ui.RadioSet](app, "#size")
	screen := pilot.ScreenText()
	for _, label := range []string{"small", "medium", "large"} {
		if !strings.Contains(screen, "( ) "+label) {
			t.Fatalf("%q is not shown:\n%s", label, screen)
		}
	}
	sizes.Focus()
	pilot.Pause()
	pilot.Press("down")
	if len(app.log) != 0 || sizes.PressedIndex() != -1 {
		t.Fatalf("an arrow key pressed an option: %q", app.log)
	}
	pilot.Press("enter")
	if !reflect.DeepEqual(app.log, []string{"1 medium"}) || !strings.Contains(pilot.ScreenText(), "(*) medium") {
		t.Fatalf("log %q, screen:\n%s", app.log, pilot.ScreenText())
	}
	row := -1
	for index, line := range strings.Split(pilot.ScreenText(), "\n") {
		if strings.Contains(line, "large") {
			row = index
			break
		}
	}
	for _, pointer := range []map[string]any{{"down": "left"}, {"up": "left"}} {
		pilot.Send(map[string]any{"kind": "pointer", "column": 1, "row": row, "pointer": pointer})
	}
	pilot.Pause()
	if !reflect.DeepEqual(app.log, []string{"1 medium", "2 large"}) || sizes.PressedLabel() != "large" {
		t.Fatalf("log %q after clicking large", app.log)
	}
}

// Gallery mounts the data, chart and layout widgets.
type Gallery struct {
	ui.App
	log   []string
	table *ui.DataTable
	tree  *ui.Tree
	logw  *ui.Log
	chart *ui.Chart
}

func NewGallery() *Gallery {
	app := &Gallery{}
	app.DisableCommandPalette = true
	app.table = ui.NewDataTable(ui.ID("table"))
	app.table.Height = 4
	if err := app.table.AddColumns("Name", "Size"); err != nil {
		panic(err)
	}
	app.table.AddRow("alpha", 1)
	app.table.AddRow("beta", 22)
	app.tree = ui.NewTree("root", nil, ui.ID("tree"))
	app.tree.Rows = 4
	docs := app.tree.Root().Add("docs", nil)
	docs.AddLeaf("readme.md", "R")
	app.tree.Root().AddLeaf("main.go", nil)
	app.logw = ui.NewLog(ui.ID("log"))
	app.logw.Rows = 3
	app.logw.WriteLines("first line")
	app.chart = ui.NewChart([]ui.Dataset{{Name: "cpu", Points: []ui.Point{{X: 0, Y: 1}, {X: 1, Y: 3}}}}, ui.ID("chart"))
	app.chart.Rows = 5
	app.chart.Options = map[string]any{"x": map[string]any{"min": 0, "max": 4}, "y": map[string]any{"min": 0, "max": 4}}
	return app
}

func (app *Gallery) Compose(c *ui.Composer) {
	c.Add(ui.NewHeader(), app.table, app.tree, app.logw)
	c.With(ui.NewHorizontal(ui.ID("row")), func() {
		c.Add(ui.NewDigits("12:34", ui.ID("digits")), ui.NewBigText("Hi", ui.ID("big")))
	})
	progress := ui.NewProgressBar(10, ui.ID("progress"))
	c.Add(progress, ui.NewSparkline([]float64{1, 4, 2, 8}, ui.ID("spark")), app.chart)
	c.Add(ui.NewMarkdown("# Title", ui.ID("md")), ui.NewRule(), ui.NewPlaceholder("Soon"))
	c.With(ui.NewTabbedContent([]string{"First", "Second"}, ui.ID("tabs")), func() {
		c.Add(ui.NewLabel("page one"), ui.NewLabel("page two"))
	})
	c.Add(ui.NewTabs([]string{"A", "B"}, ui.ID("labels")))
	c.With(ui.NewSplit(ui.ID("split")), func() {
		c.Add(ui.NewLabel("left"), ui.NewLabel("right"))
	})
	c.Add(ui.NewRadioSet([]string{"x", "y"}, ui.ID("radio")))
	c.Add(ui.NewSelect([]ui.SelectOption{{Label: "red", Value: 1}, {Label: "blue", Value: 2}}, ui.ID("select")))
	c.Add(ui.NewBarChart([]map[string]any{{"name": "s", "values": []float64{1, 2}}}, []string{"a", "b"}))
	c.Add(ui.NewHistogram([]float64{1, 2, 2, 3}), ui.NewHeatmap([][]float64{{1, 2}, {3, 4}}))
	c.Add(ui.NewLoadingIndicator(), ui.NewFooter())
	c.With(ui.NewGrid(), func() { c.Add(ui.NewLabel("g1"), ui.NewLabel("g2")) })
	c.With(ui.NewVerticalScroll(), func() { c.Add(ui.NewStatic("scrolled")) })
}

func (app *Gallery) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#table", func(_ *ui.Context, m *ui.RowHighlighted) { app.log = append(app.log, "row "+m.RowKey) }),
		ui.On("", func(_ *ui.Context, m *ui.RowSelected) { app.log = append(app.log, "chose "+m.RowKey) }),
		ui.On("", func(_ *ui.Context, m *ui.CellSelected) { app.log = append(app.log, "cell "+m.Value) }),
		ui.On("Tree", func(_ *ui.Context, m *ui.NodeHighlighted) { app.log = append(app.log, "node "+m.Node.Label) }),
		ui.On("", func(_ *ui.Context, m *ui.NodeExpanded) { app.log = append(app.log, "open "+m.Node.Label) }),
	}
}

func TestDataChartAndLayoutWidgetsRender(t *testing.T) {
	app := NewGallery()
	pilot := tuitest.RunTest(t, app, 60, 80)
	text := pilot.ScreenText()
	for _, want := range []string{"alpha", "beta", "root", "docs", "first line", "Title", "First", "page one", "left", "right", "scrolled"} {
		if !strings.Contains(text, want) {
			t.Fatalf("the screen lacks %q:\n%s", want, text)
		}
	}
	app.logw.WriteLines("second line")
	app.logw.Write("partial")
	app.logw.Write(" done\n")
	if err := app.chart.Append("cpu", ui.Point{X: 2, Y: 2}); err != nil {
		t.Fatal(err)
	}
	ui.MustQueryOne[*ui.Digits](app, "#digits").Update("56:78")
	ui.MustQueryOne[*ui.BigText](app, "#big").Update("Yo")
	ui.MustQueryOne[*ui.ProgressBar](app, "#progress").Advance(5)
	ui.MustQueryOne[*ui.Sparkline](app, "#spark").SetData([]float64{3, 3})
	ui.MustQueryOne[*ui.Markdown](app, "#md").Update("# Changed")
	if err := app.table.UpdateCell(app.table.Rows()[0], "Size", 7); err != nil {
		t.Fatal(err)
	}
	pilot.Pause()
	text = pilot.ScreenText()
	for _, want := range []string{"second line", "partial done", "Changed"} {
		if !strings.Contains(text, want) {
			t.Fatalf("the screen lacks %q:\n%s", want, text)
		}
	}
	if app.logw.LineCount() != 3 {
		t.Fatalf("%d log lines", app.logw.LineCount())
	}
	app.table.Focus()
	pilot.Pause()
	pilot.Press("down", "enter")
	app.tree.Focus()
	pilot.Pause()
	pilot.Press("down", "right")
	want := []string{"row " + app.table.Rows()[1], "chose " + app.table.Rows()[1], "cell beta", "node docs", "open docs"}
	if !reflect.DeepEqual(app.log, want) {
		t.Fatalf("log %q, want %q", app.log, want)
	}
	tabs := ui.MustQueryOne[*ui.TabbedContent](app, "#tabs")
	panes := ui.Query[*ui.TabPane](tabs, "")
	if len(panes) != 2 || panes[1].Title != "Second" {
		t.Fatalf("panes %v", panes)
	}
}
