package ui_test

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Confirm is a modal dialog that dismisses with the pressed button's id.
type Confirm struct {
	*ui.ModalScreen
	question string
}

func NewConfirm(question string) *Confirm {
	modal := ui.NewModalScreen()
	modal.Width, modal.Height = 20, 5
	return &Confirm{ModalScreen: modal, question: question}
}

func (c *Confirm) Compose(b *ui.Composer) {
	b.Add(ui.NewLabel(c.question, ui.ID("question")))
	b.With(ui.NewHorizontal(), func() {
		b.Add(ui.NewButton("Yes", ui.ID("yes")), ui.NewButton("No", ui.ID("no")))
	})
}

func (c *Confirm) CSS() string { return "#question { color: $warning; }" }

func (c *Confirm) AutoFocus() string { return "#no" }

func (c *Confirm) Bindings() []ui.Binding {
	return []ui.Binding{ui.Bind("y", "dismiss('yes')", "Yes")}
}

func (c *Confirm) Handlers() []ui.Handler {
	return []ui.Handler{ui.On("Button", func(ctx *ui.Context, m *ui.ButtonPressed) {
		if err := c.Dismiss(m.Button.ID()); err != nil {
			ctx.App.Fail(err)
		}
	})}
}

type Editor struct {
	ui.App
	results []any
	waited  chan any
	errs    chan error
	counted int
}

func NewEditor() *Editor {
	app := &Editor{waited: make(chan any, 1), errs: make(chan error, 2)}
	app.DisableCommandPalette = true
	return app
}

func (app *Editor) Compose(c *ui.Composer) {
	c.Add(ui.NewLabel("document", ui.ID("doc")), ui.NewFooter())
}

func (app *Editor) Bindings() []ui.Binding {
	return []ui.Binding{
		ui.Bind("c", "count(2)", "Count"),
		ui.Bind("s", "push_screen('settings')", "Settings"),
		ui.Bind("n", "app.notify('Saved', 'Disk', 'warning')", "Notify"),
		{Key: "x", Action: "missing", Hidden: true},
	}
}

func (app *Editor) Actions() ui.Actions {
	return ui.Actions{"count": func(args ...any) { app.counted += args[0].(int) }}
}

func (app *Editor) Screens() map[string]func() ui.ScreenElement {
	return map[string]func() ui.ScreenElement{"settings": func() ui.ScreenElement {
		s := ui.NewScreen(ui.ID("settings"))
		s.Mount(ui.NewLabel("Settings page"))
		return s
	}}
}

func TestScreensPushPopAndReturnResults(t *testing.T) {
	app := NewEditor()
	pilot := tuitest.RunTest(t, app, 40, 10)
	push := func() {
		t.Helper()
		if err := app.PushScreen(NewConfirm("Really?"), func(result any) { app.results = append(app.results, result) }); err != nil {
			t.Fatal(err)
		}
		pilot.Pause()
	}
	push()
	if !app.Screen().IsModal() || !strings.Contains(pilot.ScreenText(), "Really?") {
		t.Fatalf("the modal is not shown:\n%s", pilot.ScreenText())
	}
	if focused := app.Focused(); focused == nil || focused.(*ui.Button).ID() != "no" {
		t.Fatalf("AutoFocus focused %v", focused)
	}
	pilot.Click("#yes")
	if len(app.results) != 1 || app.results[0] != "yes" || len(app.ScreenStack()) != 1 {
		t.Fatalf("results %v, stack %d", app.results, len(app.ScreenStack()))
	}
	push()
	pilot.Press("escape")
	if len(app.results) != 2 || app.results[1] != nil || len(app.ScreenStack()) != 1 {
		t.Fatalf("escape: results %v, stack %d", app.results, len(app.ScreenStack()))
	}
	if pilot.Exited() {
		t.Fatal("escape on a modal must not exit the app")
	}
	push()
	pilot.Press("y")
	if len(app.results) != 3 || app.results[2] != "yes" {
		t.Fatalf("the screen binding's dismiss('yes') gave %v", app.results)
	}
	if err := app.PopScreen(nil); err == nil {
		t.Fatal("the base screen cannot be popped")
	}
}

func TestBindingsRunActionsWithArguments(t *testing.T) {
	app := NewEditor()
	var log recorder
	pilot := tuitest.RunTest(t, app, 40, 10)
	log.attach(&app.App)
	if !strings.Contains(pilot.ScreenText(), "c Count") {
		t.Fatalf("the footer lacks the binding:\n%s", pilot.ScreenText())
	}
	pilot.Press("c", "c")
	if app.counted != 4 {
		t.Fatalf("count(2) twice gave %d", app.counted)
	}
	pilot.Press("n")
	notes := log.named("notify")
	if len(notes) != 1 || notes[0].Fields["body"] != "Saved" || notes[0].Fields["title"] != "Disk" || notes[0].Fields["severity"] != "warning" {
		t.Fatalf("notify %v", jsonText(notes))
	}
	pilot.Press("s")
	if app.Screen().ID() != "settings" || !strings.Contains(pilot.ScreenText(), "Settings page") {
		t.Fatalf("push_screen('settings') shows:\n%s", pilot.ScreenText())
	}
	if err := app.RunAction("pop_screen"); err != nil || len(app.ScreenStack()) != 1 {
		t.Fatalf("pop_screen: %v, stack %d", err, len(app.ScreenStack()))
	}
	if err := app.RunAction("nothing_here"); !errors.Is(err, ui.ErrUnknownAction) {
		t.Fatalf("unknown action: %v", err)
	}
	if _, err := tuitestClose(pilot); err != nil {
		t.Fatal(err)
	}
}

func tuitestClose(pilot *tuitest.AppPilot) (any, error) { return pilot.Close() }

func TestAnUnknownBoundActionFailsTheApp(t *testing.T) {
	app := NewEditor()
	pilot := tuitest.RunTest(t, app, 40, 10)
	if err := pilot.Headless().Press("x"); !errors.Is(err, ui.ErrUnknownAction) {
		t.Fatalf("pressing x: %v", err)
	}
	if _, err := pilot.Close(); !errors.Is(err, ui.ErrUnknownAction) {
		t.Fatalf("Close reported %v", err)
	}
}

func TestPushScreenWaitReturnsTheDismissResult(t *testing.T) {
	app := NewEditor()
	pilot := tuitest.RunTest(t, app, 40, 10)
	if _, err := app.PushScreenWait(context.Background(), NewConfirm("?")); !errors.Is(err, ui.ErrOnUIGoroutine) {
		t.Fatalf("on the UI goroutine: %v", err)
	}
	worker := app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
		result, err := app.PushScreenWait(ctx, NewConfirm("Save changes?"))
		if err != nil {
			return err
		}
		app.waited <- result
		return nil
	})
	pilot.WaitFor(func() bool { return app.Screen().IsModal() })
	pilot.Click("#no")
	select {
	case result := <-app.waited:
		if result != "no" {
			t.Fatalf("result %v", result)
		}
	case <-time.After(10 * time.Second):
		t.Fatal("PushScreenWait did not return")
	}
	if err := worker.Wait(); err != nil {
		t.Fatal(err)
	}
}

func TestPushScreenWaitEndsWhenTheAppExits(t *testing.T) {
	app := NewEditor()
	pilot := tuitest.RunTest(t, app, 40, 10)
	app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
		_, err := app.PushScreenWait(context.Background(), NewConfirm("Never answered"))
		app.errs <- err
		return nil
	})
	pilot.WaitFor(func() bool { return app.Screen().IsModal() })
	if _, err := pilot.Close(); err != nil {
		t.Fatal(err)
	}
	if err := <-app.errs; !errors.Is(err, ui.ErrNotRunning) {
		t.Fatalf("the waiting worker got %v", err)
	}
}
