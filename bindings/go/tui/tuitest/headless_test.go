package tuitest_test

import (
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Clicker counts presses of its button.
type Clicker struct {
	ui.App
	Count *ui.Reactive[int]
}

func NewClicker() *Clicker {
	app := &Clicker{}
	app.DisableCommandPalette = true
	app.Count = ui.NewReactive(app, 0)
	return app
}

func (app *Clicker) Compose(c *ui.Composer) {
	c.Add(ui.NewButton("Add", ui.ID("add"), ui.AccessibleName("Add one")))
}

func (app *Clicker) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#add", func(_ *ui.Context, _ *ui.ButtonPressed) { app.Count.Update(func(n int) int { return n + 1 }) }),
	}
}

func (app *Clicker) Bindings() []ui.Binding { return []ui.Binding{ui.Bind("q", "app.quit", "Quit")} }

func TestStartHeadlessDrivesAUIApp(t *testing.T) {
	app := NewClicker()
	pilot, err := tuitest.StartHeadless(app, 30, 4)
	if err != nil {
		t.Fatal(err)
	}
	if pilot.App() != &app.App {
		t.Fatal("App returns the app under test")
	}
	if err := pilot.Click("#add"); err != nil {
		t.Fatal(err)
	}
	if err := pilot.ClickElement(ui.MustQueryOne[*ui.Button](app, "#add")); err != nil {
		t.Fatal(err)
	}
	if app.Count.Get() != 2 {
		t.Fatalf("count %d after two clicks", app.Count.Get())
	}
	text, err := pilot.SnapshotText()
	if err != nil || !strings.Contains(text, "Add") {
		t.Fatalf("snapshot %q, %v", text, err)
	}
	node, err := pilot.Accessible("#add")
	if err != nil || node.Name != "Add one" {
		t.Fatalf("accessible node %+v, %v", node, err)
	}
	if err := pilot.Press("q"); err != nil {
		t.Fatal(err)
	}
	if !pilot.Exited() {
		t.Fatal("q must exit the app")
	}
	if _, err := pilot.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := pilot.Call("inspect", nil); err != ui.ErrNotRunning {
		t.Fatalf("a call after Close reported %v", err)
	}
}

// The deprecated ui.StartHeadless and AppPilot.Pilot forward to the same
// pilot until they are removed in 0.7.
func TestDeprecatedPilotsStillWork(t *testing.T) {
	app := NewClicker()
	//lint:ignore SA1019 the deprecated forward is under test.
	legacy, err := ui.StartHeadless(app, 30, 4)
	if err != nil {
		t.Fatal(err)
	}
	if err := legacy.Click("#add"); err != nil {
		t.Fatal(err)
	}
	if _, err := legacy.Close(); err != nil || app.Count.Get() != 1 {
		t.Fatalf("count %d, close %v", app.Count.Get(), err)
	}

	other := NewClicker()
	pilot := tuitest.RunTest(t, other, 30, 4)
	if err := pilot.Headless().Click("#add"); err != nil {
		t.Fatal(err)
	}
	if err := pilot.Pilot().Click("#add"); err != nil {
		t.Fatal(err)
	}
	if other.Count.Get() != 2 {
		t.Fatalf("count %d after a click through each accessor", other.Count.Get())
	}
}
