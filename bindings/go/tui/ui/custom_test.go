package ui_test

import (
	"fmt"
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// dial is a custom widget painted from Go: Up and Down change it.
type dial struct {
	value  int
	events []ui.CustomEvent
}

func (d *dial) Paint(canvas *ui.Canvas) {
	filled := min(d.value, canvas.Columns)
	canvas.Text(0, 0, strings.Repeat("#", filled)+strings.Repeat("-", canvas.Columns-filled),
		ui.CanvasStyle{Foreground: ui.RGB(80, 200, 120)})
	canvas.Text(0, 1, fmt.Sprintf("value %d", d.value), ui.CanvasStyle{Bold: true})
}

func (d *dial) HandleEvent(event ui.CustomEvent) bool {
	d.events = append(d.events, event)
	switch {
	case event.Kind == "key" && event.Key == "up":
		d.value++
	case event.Kind == "key" && event.Key == "down":
		d.value--
	case event.Pressed():
		d.value = event.Column + 1
	default:
		return false
	}
	return true
}

type DialApp struct {
	ui.App
	dial   *dial
	inputs int
}

func (app *DialApp) Compose(c *ui.Composer) {
	widget := ui.NewCustomWidget("dial", 12, 2, app.dial, ui.ID("dial"))
	widget.CanFocus = true
	widget.Accessibility = map[string]string{"role": "slider", "label": "Dial"}
	c.Add(ui.NewLabel("Dial"))
	c.Add(widget)
	c.Add(ui.NewButton("Reset", ui.ID("reset")))
}

func (app *DialApp) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#dial", func(_ *ui.Context, _ *ui.CustomInput) { app.inputs++ }),
	}
}

func TestCustomWidgetsPaintAndHandleEvents(t *testing.T) {
	app := &DialApp{dial: &dial{value: 3}}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 20, 6)
	if text := pilot.ScreenText(); !strings.Contains(text, "###---------") || !strings.Contains(text, "value 3") {
		t.Fatalf("first paint:\n%s", text)
	}
	widget, err := ui.QueryOne[*ui.CustomWidget](&app.App, "#dial")
	if err != nil {
		t.Fatal(err)
	}
	widget.Focus()
	pilot.Pause()
	if len(app.dial.events) == 0 || app.dial.events[len(app.dial.events)-1].Kind != "focus" ||
		!app.dial.events[len(app.dial.events)-1].Focused {
		t.Fatalf("events %+v, want a focus event", app.dial.events)
	}
	inputs := app.inputs
	pilot.Press("up", "up")
	if app.dial.value != 5 || !strings.Contains(pilot.ScreenText(), "value 5") {
		t.Fatalf("value %d after two presses", app.dial.value)
	}
	if app.inputs != inputs+2 {
		t.Fatalf("%d CustomInput messages, want %d", app.inputs, inputs+2)
	}
	pilot.Press("tab", "up")
	if app.dial.value != 5 {
		t.Fatalf("a key reached the dial without focus: %d", app.dial.value)
	}
	last := app.dial.events[len(app.dial.events)-1]
	if last.Kind != "focus" || last.Focused {
		t.Fatalf("last event %+v, want a blur", last)
	}
	pilot.Click("#dial")
	// The dial stretches to the 20-column screen, so the click lands on
	// its middle column, 9, and focuses it again.
	if app.dial.value != 10 || !widget.HasFocus() {
		t.Fatalf("value %d (focus %v) after a click, want 10", app.dial.value, widget.HasFocus())
	}
}

func TestCustomWidgetsRejectInvalidTypeNames(t *testing.T) {
	defer func() {
		if recover() == nil {
			t.Fatal("NewCustomWidget accepted an invalid type name")
		}
	}()
	ui.NewCustomWidget("Bad Name", 1, 1, &dial{})
}
