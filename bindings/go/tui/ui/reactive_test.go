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

// polls are the per-step queue reads, left out of operation checks.
var polls = map[string]bool{"poll_widget": true, "poll_focus_events": true, "poll_navigation": true,
	"poll_runtime": true, "poll_interaction": true, "inject_interaction": true, "widget_state": true}

type operation struct {
	Op     string
	Fields map[string]any
}

// recorder logs the operations an app sends, without the polls.
type recorder struct{ ops []operation }

func (r *recorder) attach(app *ui.App) {
	app.LogOperations(func(op string, fields map[string]any) {
		if !polls[op] {
			r.ops = append(r.ops, operation{op, fields})
		}
	})
}

func (r *recorder) named(op string) []operation {
	var found []operation
	for _, item := range r.ops {
		if item.Op == op {
			found = append(found, item)
		}
	}
	return found
}

func lines(t *testing.T, pilot *tuitest.AppPilot, count int) []string {
	t.Helper()
	return strings.Split(pilot.ScreenText(), "\n")[:count]
}

// Thermostat mirrors tests/python/test_app_reactive.py.
type Thermostat struct {
	ui.App
	Target *ui.Reactive[int]
	Unit   *ui.Reactive[string]
	Label  *ui.Computed[string]
	calls  []string
}

func NewThermostat() *Thermostat {
	app := &Thermostat{}
	app.DisableCommandPalette = true
	app.Target = ui.NewReactive(app, 20).Validate(func(v int) int { return max(10, min(30, v)) }).
		Watch(func(old, new int) {
			app.calls = append(app.calls, fmt.Sprintf("target %d %d", old, new))
			ui.MustQueryOne[*ui.Label](app, "#reading").Update(fmt.Sprint(new))
		})
	app.Unit = ui.NewReactive(app, "C")
	app.Label = ui.NewComputed(app, func() string { return fmt.Sprintf("%d°%s", app.Target.Get(), app.Unit.Get()) }).
		Watch(func(_, value string) {
			app.calls = append(app.calls, "label "+value)
			ui.MustQueryOne[*ui.Label](app, "#summary").Update(value)
		})
	return app
}

func (app *Thermostat) Compose(c *ui.Composer) {
	c.Add(ui.NewLabel("", ui.ID("reading")), ui.NewLabel("", ui.ID("summary")))
}

func TestWatchValidateAndCompute(t *testing.T) {
	app := NewThermostat()
	pilot := tuitest.RunTest(t, app, 20, 3)
	if want := []string{"target 20 20", "label 20°C"}; !reflect.DeepEqual(app.calls, want) {
		t.Fatalf("init watchers %v, want %v", app.calls, want)
	}
	if got := lines(t, pilot, 2); got[0] != "20"+strings.Repeat(" ", 18) || got[1] != "20°C"+strings.Repeat(" ", 16) {
		t.Fatalf("screen %q", got)
	}
	app.calls = nil
	app.Target.Set(45)
	if app.Target.Get() != 30 {
		t.Fatalf("validation kept %d", app.Target.Get())
	}
	if want := []string{"target 20 30", "label 30°C"}; !reflect.DeepEqual(app.calls, want) {
		t.Fatalf("watchers %v, want %v", app.calls, want)
	}
	app.calls = nil
	app.Target.Set(30)
	if len(app.calls) != 0 {
		t.Fatalf("an unchanged value ran %v", app.calls)
	}
	app.Unit.Set("F")
	if want := []string{"label 30°F"}; !reflect.DeepEqual(app.calls, want) {
		t.Fatalf("watchers %v, want %v", app.calls, want)
	}
	// A computed value is read-only at compile time: it has no Set.
	if _, ok := reflect.TypeOf(app.Label).MethodByName("Set"); ok {
		t.Fatal("a computed value must not have a Set method")
	}
	readers := []ui.ReadOnly[string]{app.Label, app.Unit}
	if readers[0].Get() != "30°F" || readers[1].Get() != "F" {
		t.Fatalf("read-only values %q %q", readers[0].Get(), readers[1].Get())
	}
	pilot.Pause()
	if got := lines(t, pilot, 2); got[0] != "30"+strings.Repeat(" ", 18) || got[1] != "30°F"+strings.Repeat(" ", 16) {
		t.Fatalf("screen %q", got)
	}
}

// Meter is a widget whose own reactive repaints only its node.
type Meter struct {
	*ui.Widget
	Level *ui.Reactive[int]
}

func NewMeter(options ...ui.Option) *Meter {
	m := &Meter{Widget: ui.NewWidget(options...)}
	m.Level = ui.NewReactive(m, 0)
	return m
}

func (m *Meter) Render() string {
	if m.Level.Get() == 0 {
		return "-"
	}
	return strings.Repeat("#", m.Level.Get())
}

type Panel struct{ ui.App }

func NewPanel() *Panel {
	app := &Panel{}
	app.DisableCommandPalette = true
	return app
}

func (app *Panel) Compose(c *ui.Composer) {
	c.With(ui.NewVertical(), func() {
		c.Add(ui.NewLabel("Level", ui.ID("title")), NewMeter(ui.ID("meter")), ui.NewInput("keep me", "", ui.ID("field")))
	})
}

func TestAReactiveChangeSendsOneKeyedUpdate(t *testing.T) {
	app := NewPanel()
	pilot := tuitest.RunTest(t, app, 20, 4)
	var log recorder
	log.attach(&app.App)
	meter := ui.MustQueryOne[*Meter](app, "#meter")
	title := ui.MustQueryOne[*ui.Label](app, "#title")
	meter.Level.Set(3)
	meter.Level.Set(4)
	title.Update("Level 4")
	pilot.Pause()
	want := []operation{{"update", map[string]any{"changes": []map[string]any{
		{"property": "text", "key": meter.Key(), "value": "####"},
		{"property": "text", "key": title.Key(), "value": "Level 4"},
	}}}}
	if jsonText(log.ops) != jsonText(want) {
		t.Fatalf("operations %v, want %v", jsonText(log.ops), jsonText(want))
	}
	if !strings.HasPrefix(lines(t, pilot, 2)[1], "####") {
		t.Fatalf("screen %q", pilot.ScreenText())
	}
	log.ops = nil
	pilot.Pause()
	if len(log.ops) != 0 {
		t.Fatalf("nothing changed but %v was sent", jsonText(log.ops))
	}
}

func jsonText(value any) string {
	data, _ := json.Marshal(value)
	return string(data)
}

// Items recomposes its buttons from Names.
type Items struct {
	*ui.Widget
	Names *ui.Reactive[[]string]
}

func NewItems() *Items {
	items := &Items{Widget: ui.NewWidget(ui.ID("items"))}
	items.Names = ui.NewReactiveFunc(items, []string{"a", "b"}, func(a, b []string) bool { return reflect.DeepEqual(a, b) }, ui.Recompose())
	return items
}

func (items *Items) Compose(c *ui.Composer) {
	for _, name := range items.Names.Get() {
		c.Add(ui.NewButton(name, ui.ID("item-"+name)))
	}
}

type Recomposed struct{ ui.App }

func (app *Recomposed) Compose(c *ui.Composer) { c.Add(NewItems()) }

func TestRecomposeRebuildsChildrenAndKeepsMatchingKeys(t *testing.T) {
	app := &Recomposed{}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 20, 4)
	items := ui.MustQueryOne[*Items](app, "#items")
	before := map[string]uint64{}
	for _, button := range ui.Query[*ui.Button](items, "") {
		before[button.ID()] = button.Key()
	}
	oldA := ui.MustQueryOne[*ui.Button](items, "#item-a")
	var log recorder
	log.attach(&app.App)
	items.Names.Set([]string{"a", "c"})
	pilot.Pause()
	var ids []string
	after := map[string]uint64{}
	for _, button := range ui.Query[*ui.Button](items, "") {
		ids = append(ids, button.ID())
		after[button.ID()] = button.Key()
	}
	if !reflect.DeepEqual(ids, []string{"item-a", "item-c"}) {
		t.Fatalf("children %v", ids)
	}
	if after["item-a"] != before["item-a"] {
		t.Fatal("a matching child must keep its key")
	}
	for _, key := range before {
		if after["item-c"] == key {
			t.Fatal("a new child must get a new key")
		}
	}
	if ui.MustQueryOne[*ui.Button](items, "#item-a") == oldA || oldA.IsMounted() {
		t.Fatal("the old child must be replaced and unmounted")
	}
	if submits := log.named("submit"); len(submits) != 1 {
		t.Fatalf("submits %v", jsonText(log.ops))
	}
	if !strings.HasPrefix(lines(t, pilot, 2)[1], "c") {
		t.Fatalf("screen %q", pilot.ScreenText())
	}
}

func TestAssigningAControlValueRemountsIt(t *testing.T) {
	app := NewPanel()
	pilot := tuitest.RunTest(t, app, 20, 4)
	field := ui.MustQueryOne[*ui.Input](app, "#field")
	old := field.Key()
	field.Focus()
	pilot.Pause()
	pilot.Type("!")
	if field.Value() != "keep me!" {
		t.Fatalf("value %q", field.Value())
	}
	field.SetValue("fresh")
	pilot.Pause()
	if field.Key() == old {
		t.Fatal("the field must remount under a new key")
	}
	var state struct {
		Value string `json:"value"`
	}
	if err := json.Unmarshal(pilot.Call("widget_state", map[string]any{"key": field.Key()}), &state); err != nil || state.Value != "fresh" {
		t.Fatalf("runtime value %q (%v)", state.Value, err)
	}
	if app.Focused() != field {
		t.Fatal("the remounted field keeps focus")
	}
}
