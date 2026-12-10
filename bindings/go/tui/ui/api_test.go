package ui_test

import (
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Scroller holds the widgets whose scroll and cursor methods the tests
// call: a log, a table and a scrolling column taller than its viewport.
type Scroller struct {
	ui.App
	log    *ui.Log
	table  *ui.DataTable
	scroll *ui.VerticalScroll
	events []string
}

func NewScroller() *Scroller {
	app := &Scroller{}
	app.DisableCommandPalette = true
	app.log = ui.NewLog(ui.ID("log"))
	app.log.Rows = 3
	for line := 1; line <= 10; line++ {
		app.log.WriteLines(fmt.Sprintf("line %d", line))
	}
	app.table = ui.NewDataTable(ui.ID("table"))
	app.table.Height = 5
	if err := app.table.AddColumns("Name"); err != nil {
		panic(err)
	}
	for _, name := range []string{"cherry", "apple", "banana"} {
		if _, err := app.table.AddRowKeyed(name, name); err != nil {
			panic(err)
		}
	}
	app.scroll = ui.NewVerticalScroll(ui.ID("scroll"))
	return app
}

func (app *Scroller) CSS() string { return "#scroll { height: 3; }" }

func (app *Scroller) Compose(c *ui.Composer) {
	c.Add(app.log, app.table)
	c.With(app.scroll, func() {
		for item := 1; item <= 8; item++ {
			c.Add(ui.NewLabel(fmt.Sprintf("item %d", item), ui.ID(fmt.Sprintf("item%d", item))))
		}
	})
}

func (app *Scroller) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#table", func(_ *ui.Context, m *ui.RowHighlighted) { app.events = append(app.events, "row "+m.RowKey) }),
	}
}

func scrollY(t *testing.T, pilot *tuitest.AppPilot, key uint64) int {
	t.Helper()
	var state struct {
		Y int `json:"y"`
	}
	if err := json.Unmarshal(pilot.Call("scroll_state", map[string]any{"key": key}), &state); err != nil {
		t.Fatal(err)
	}
	return state.Y
}

func TestLogScrollMethodsMoveTheViewport(t *testing.T) {
	app := NewScroller()
	pilot := tuitest.RunTest(t, app, 40, 20)
	if x, y := app.log.ScrollOffset(); x != 0 || y != 7 {
		t.Fatalf("a following log starts at its tail, got %d,%d", x, y)
	}
	app.log.ScrollHome()
	pilot.Pause()
	if _, y := app.log.ScrollOffset(); y != 0 {
		t.Fatalf("ScrollHome left the log at line %d", y)
	}
	app.log.ScrollTo(0, 4)
	pilot.Pause()
	if _, y := app.log.ScrollOffset(); y != 4 {
		t.Fatalf("ScrollTo(0, 4) left the log at line %d", y)
	}
	app.log.ScrollEnd()
	pilot.Pause()
	if _, y := app.log.ScrollOffset(); y != 7 {
		t.Fatalf("ScrollEnd left the log at line %d", y)
	}
}

func TestWidgetScrollMethodsMoveAScrollingContainer(t *testing.T) {
	app := NewScroller()
	pilot := tuitest.RunTest(t, app, 40, 20)
	key := app.scroll.Key()
	if y := scrollY(t, pilot, key); y != 0 {
		t.Fatalf("the column starts at %d", y)
	}
	app.scroll.ScrollEnd()
	pilot.Pause()
	if y := scrollY(t, pilot, key); y != 5 {
		t.Fatalf("ScrollEnd moved to %d, want 5", y)
	}
	app.scroll.ScrollHome()
	pilot.Pause()
	if y := scrollY(t, pilot, key); y != 0 {
		t.Fatalf("ScrollHome moved to %d", y)
	}
	app.scroll.ScrollTo(0, 2)
	pilot.Pause()
	if y := scrollY(t, pilot, key); y != 2 {
		t.Fatalf("ScrollTo(0, 2) moved to %d", y)
	}
	ui.MustQueryOne[*ui.Label](app, "#item8").ScrollVisible()
	pilot.Pause()
	if y := scrollY(t, pilot, key); y != 5 {
		t.Fatalf("ScrollVisible on the last item moved to %d, want 5", y)
	}
}

func TestDataTableMoveCursorAndSort(t *testing.T) {
	app := NewScroller()
	pilot := tuitest.RunTest(t, app, 40, 20)
	if err := app.table.MoveCursor("banana", ""); err != nil {
		t.Fatal(err)
	}
	pilot.Pause()
	if want := []string{"row banana"}; !reflect.DeepEqual(app.events, want) {
		t.Fatalf("events %v, want %v", app.events, want)
	}
	if err := app.table.MoveCursor("durian", ""); err == nil {
		t.Fatal("an unknown row key must fail")
	}
	if err := app.table.Sort([]string{"Name"}, false); err != nil {
		t.Fatal(err)
	}
	pilot.Pause()
	if got, want := app.table.Rows(), []string{"apple", "banana", "cherry"}; !reflect.DeepEqual(got, want) {
		t.Fatalf("sorted rows %v, want %v", got, want)
	}
	screen := pilot.ScreenText()
	if apple, cherry := strings.Index(screen, "apple"), strings.Index(screen, "cherry"); apple < 0 || cherry < apple {
		t.Fatalf("the table does not draw the sorted order:\n%s", screen)
	}
	if err := app.table.Sort([]string{"Name"}, true); err != nil {
		t.Fatal(err)
	}
	if got, want := app.table.Rows(), []string{"cherry", "banana", "apple"}; !reflect.DeepEqual(got, want) {
		t.Fatalf("reversed rows %v, want %v", got, want)
	}
	if err := app.table.Sort([]string{"Size"}, false); err == nil {
		t.Fatal("an unknown column key must fail")
	}
}

// Notifier sends notifications with the typed options.
type Notifier struct{ ui.App }

func (app *Notifier) Compose(c *ui.Composer) {
	c.Add(ui.NewButton("Go", ui.ID("go"), ui.Variant(ui.ButtonPrimary)), ui.NewButton("Plain", ui.ID("plain"), ui.Variant(ui.ButtonDefault)))
}

func TestTypedNotifyAnnounceAndVariantOptions(t *testing.T) {
	app := &Notifier{}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 50, 8)
	if !ui.MustQueryOne[*ui.Button](app, "#go").HasClass("-primary") {
		t.Fatal("Variant(ButtonPrimary) must add the -primary class")
	}
	if classes := ui.MustQueryOne[*ui.Button](app, "#plain").Classes(); len(classes) != 0 {
		t.Fatalf("Variant(ButtonDefault) added %v", classes)
	}
	app.Notify("Disk full", ui.NotifyTitle("Storage"), ui.WithSeverity(ui.SeverityError))
	pilot.Pause()
	if screen := pilot.ScreenText(); !strings.Contains(screen, "Disk full") || !strings.Contains(screen, "Storage") {
		t.Fatalf("the notification is missing:\n%s", screen)
	}
	app.Announce("Saved", ui.Assertive())
	pilot.Pause()
}
