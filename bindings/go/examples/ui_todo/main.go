// Command ui_todo is the tutorial's to-do list on the ui component layer, a
// port of examples/python/app_todo.py that draws the same frames.
//
// Type a task and press Enter to add it, Tab to a task and press Enter to
// tick it off, and Escape to exit.
//
//	go run ./examples/ui_todo
//	go run ./examples/ui_todo --headless  # scripted, prints the final frame
package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	"strings"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Task is one task: a button that ticks itself off or back on.
type Task struct {
	*ui.Button
	Title string
	Done  *ui.Reactive[bool]
}

// Toggled tells the app that a task changed.
type Toggled struct {
	ui.MessageBase
	Task *Task
}

// NewTask returns an open task.
func NewTask(title string) *Task {
	t := &Task{Button: ui.NewButton("[ ] "+title, ui.Classes("task")), Title: title}
	t.Done = ui.NewReactive(t, false).Watch(func(_, done bool) {
		mark := "[ ] "
		if done {
			mark = "[x] "
		}
		t.SetLabel(mark + t.Title)
		t.SetClass(done, "done")
		t.PostMessage(&Toggled{Task: t})
	})
	return t
}

// Handlers toggles the task when its button is pressed; Stop keeps the
// press from bubbling to the app.
func (t *Task) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("", func(_ *ui.Context, m *ui.ButtonPressed) {
			m.Stop()
			t.Done.Set(!t.Done.Get())
		}),
	}
}

// Todo is the app.
type Todo struct{ ui.App }

// NewTodo returns the app without the command palette, like the Python one.
func NewTodo() *Todo {
	app := &Todo{}
	app.DisableCommandPalette = true
	return app
}

// CSS styles the list like the Rust tutorial.
func (app *Todo) CSS() string {
	return `
Screen { background: #0a1020; padding: 1 2; }
#title { height: 1; color: #67e8c0; bold: true; }
#status { height: 1; color: #8298b8; margin-bottom: 1; }
#tasks { height: 1fr; padding: 0 1; border: round #3d5680; border-title-color: #8298b8; }
#tasks:focus-within { border: round #b7a4ff; border-title-color: #e6eefb; }
.task { height: 1; background: #0a1020; color: #e6eefb; }
.task:focus { background: #24406a; color: #67e8c0; }
.done { color: #5d7090; }
#form { height: 3; margin-top: 1; }
#new {
    width: 1fr; height: 3; padding: 0 1; background: #0a1020; color: #e6eefb;
    border: round #3d5680; placeholder-color: #5d7090;
}
#new:focus { border: round #ffc978; }
#clear {
    width: 16; height: 3; margin-left: 2; content-align: center middle;
    background: #0a1020; color: #b7a4ff; border: round #5b4f99;
}
#clear:focus { color: #ffc978; border: round #ffc978; }
`
}

// Compose builds the title, the status line, the tasks and the form.
func (app *Todo) Compose(c *ui.Composer) {
	c.Add(ui.NewLabel("Termite to-do", ui.ID("title")))
	c.Add(ui.NewLabel("", ui.ID("status")))
	c.With(ui.NewVertical(ui.ID("tasks"), ui.BorderTitle(" Tasks ")), func() {
		for _, title := range []string{"Buy milk", "Write the release notes", "Water the plants"} {
			c.Add(NewTask(title))
		}
	})
	c.With(ui.NewHorizontal(ui.ID("form")), func() {
		c.Add(ui.NewInput("", "What needs doing?", ui.ID("new")))
		c.Add(ui.NewButton("Clear done", ui.ID("clear")))
	})
}

// OnMount shows the status and focuses the field.
func (app *Todo) OnMount() {
	app.updateStatus()
	ui.MustQueryOne[*ui.Input](app, "#new").Focus()
}

func (app *Todo) updateStatus() {
	tasks := ui.Query[*Task](app, "")
	done := 0
	for _, task := range tasks {
		if task.Done.Get() {
			done++
		}
	}
	ui.MustQueryOne[*ui.Label](app, "#status").Update(fmt.Sprintf("%d of %d done", done, len(tasks)))
}

// Handlers adds tasks, clears finished ones and keeps the status current.
func (app *Todo) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("", func(_ *ui.Context, _ *Toggled) { app.updateStatus() }),
		ui.On("#new", func(_ *ui.Context, m *ui.InputSubmitted) {
			if title := strings.TrimSpace(m.Value); title != "" {
				ui.MustQueryOne[*ui.Vertical](app, "#tasks").Mount(NewTask(title))
				m.Input.Clear()
				m.Input.Focus()
				app.updateStatus()
			}
		}),
		ui.On("#clear", func(_ *ui.Context, _ *ui.ButtonPressed) {
			for _, task := range ui.Query[*Task](app, "") {
				if task.Done.Get() {
					task.Remove()
				}
			}
			app.updateStatus()
		}),
	}
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	app := NewTodo()
	if len(os.Args) == 2 && os.Args[1] == "--headless" {
		if err := headless(app); err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		return
	}
	if _, err := ui.Run(ctx, app); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// headless adds a task and ticks off the first one, then prints the frame.
func headless(app *Todo) error {
	pilot, err := tuitest.StartHeadless(app, 64, 18)
	if err != nil {
		return err
	}
	defer pilot.Close()
	if err := pilot.Paste("Book the dentist"); err != nil {
		return err
	}
	if err := pilot.Press("enter", "tab", "tab", "enter"); err != nil {
		return err
	}
	text, err := pilot.SnapshotText()
	if err != nil {
		return err
	}
	fmt.Print(text)
	return nil
}
