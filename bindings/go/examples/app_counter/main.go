// Command app_counter is the idiomatic Go counter. It mirrors
// examples/python/app_counter.py and draws the same frames.
//
//	go run ./examples/app_counter             # in a terminal; q quits
//	go run ./examples/app_counter --headless  # scripted, prints the final frame
package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	"strconv"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// Options configure the app like the Python class attributes CSS and BINDINGS.
func Options() []tui.Option {
	return []tui.Option{
		tui.WithTitle("Counter"),
		tui.WithStylesheet("#value { color: $accent; }"),
		tui.WithBinding("q", "quit", "Quit"),
		tui.WithBinding("+", "increment", "Add"),
	}
}

// View is the scene for a count.
func View(count int) tui.Node {
	return tui.Column(
		tui.Column(
			tui.Label(strconv.Itoa(count)).ID("value"),
			tui.Row(tui.Button("-").ID("dec"), tui.Button("+").ID("inc")),
		),
		tui.Footer(),
	)
}

// Counter holds the state and reacts to events.
type Counter struct {
	App   *tui.App
	Count int
}

// Handle updates the count for one event and repaints only the label.
func (counter *Counter) Handle(event tui.Event) error {
	before := counter.Count
	switch event := event.(type) {
	case tui.Action:
		if event.Name == "increment" {
			counter.Count++
		}
	case tui.ButtonPressed:
		switch event.ID {
		case "inc":
			counter.Count++
		case "dec":
			counter.Count--
		}
	}
	if counter.Count == before {
		return nil
	}
	return counter.App.SetText("value", strconv.Itoa(counter.Count))
}

func run(ctx context.Context, headless bool) (result error) {
	options := Options()
	if headless {
		options = append(options, tui.WithHeadless(), tui.WithSize(40, 6))
	}
	app, err := tui.Open(options...)
	if err != nil {
		return err
	}
	defer func() {
		if err := app.Close(); result == nil {
			result = err
		}
	}()
	counter := &Counter{App: app}
	if err := app.Mount(View(0)); err != nil {
		return err
	}
	done := make(chan error, 1)
	go func() { done <- app.Run(ctx) }()
	if headless {
		// Press "+" twice, then "q", from another goroutine while Run owns the loop.
		go func() {
			for _, key := range []string{"+", "+", "q"} {
				shortcut, _ := tui.ParseKey(key)
				if err := app.Inject(map[string]any{"kind": "key", "key": shortcut["key"], "phase": "press"}); err != nil {
					fmt.Fprintln(os.Stderr, err)
				}
			}
		}()
	}
	for event := range app.Events() {
		if err := counter.Handle(event); err != nil {
			return err
		}
	}
	if err := <-done; err != nil {
		return err
	}
	if headless {
		text, err := app.SnapshotText()
		if err != nil {
			return err
		}
		fmt.Print(text)
		fmt.Printf("count %d\n", counter.Count)
	}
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
