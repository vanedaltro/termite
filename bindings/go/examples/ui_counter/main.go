// Command ui_counter is the counter on the ui component layer. It is a
// port of examples/python/app_counter.py and draws the same frames.
//
//	go run ./examples/ui_counter             # in a terminal; q quits
//	go run ./examples/ui_counter --headless  # scripted, prints the final frame
package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	"strconv"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Counter is the app: a reactive count, a label and two buttons.
type Counter struct {
	ui.App
	Count *ui.Reactive[int]
}

// NewCounter returns the app; its title is the type name, as in Python.
func NewCounter() *Counter {
	c := &Counter{}
	c.Count = ui.NewReactive(c, 0).Watch(func(_, value int) {
		ui.MustQueryOne[*ui.Label](c, "#value").Update(strconv.Itoa(value))
	})
	return c
}

// CSS uses Termite stylesheet syntax.
func (c *Counter) CSS() string { return "#value { color: $accent; }" }

// Bindings maps q to the built-in quit action and + to increment.
func (c *Counter) Bindings() []ui.Binding {
	return []ui.Binding{ui.Bind("q", "quit", "Quit"), ui.Bind("+", "increment", "Add")}
}

// Compose builds the screen.
func (c *Counter) Compose(b *ui.Composer) {
	b.With(ui.NewVertical(), func() {
		b.Add(ui.NewLabel("0", ui.ID("value")))
		b.With(ui.NewHorizontal(), func() {
			b.Add(ui.NewButton("-", ui.ID("dec")), ui.NewButton("+", ui.ID("inc")))
		})
	})
	b.Add(ui.NewFooter())
}

// Actions provides the increment action the + binding runs.
func (c *Counter) Actions() ui.Actions {
	return ui.Actions{"increment": func(...any) { c.Count.Update(func(n int) int { return n + 1 }) }}
}

// Handlers reacts to the buttons.
func (c *Counter) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("#inc", func(_ *ui.Context, _ *ui.ButtonPressed) { c.Count.Update(func(n int) int { return n + 1 }) }),
		ui.On("#dec", func(_ *ui.Context, _ *ui.ButtonPressed) { c.Count.Update(func(n int) int { return n - 1 }) }),
	}
}

func run(ctx context.Context, headless bool) error {
	counter := NewCounter()
	if !headless {
		_, err := ui.Run(ctx, counter)
		return err
	}
	// Press "+" twice and "q" through a headless pilot.
	pilot, err := tuitest.StartHeadless(counter, 40, 6)
	if err != nil {
		return err
	}
	if err := pilot.Press("+", "+", "q"); err != nil {
		return err
	}
	text, err := pilot.SnapshotText()
	if err != nil {
		return err
	}
	if _, err := pilot.Close(); err != nil {
		return err
	}
	fmt.Print(text)
	fmt.Printf("count %d\n", counter.Count.Get())
	return nil
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	headless := len(os.Args) == 2 && os.Args[1] == "--headless"
	if err := run(ctx, headless); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
