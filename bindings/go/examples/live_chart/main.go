// Command live_chart streams samples from a producer goroutine into a live
// chart. The goroutine never touches the session: it posts typed samples
// with App.Post, and the event loop appends them with App.AppendPoints.
//
//	go run ./examples/live_chart              # in a terminal; q quits
//	go run ./examples/live_chart --headless   # 40 fast samples, prints the frame
package main

import (
	"context"
	"fmt"
	"math"
	"os"
	"os/signal"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// Sample is one measurement posted by the producer goroutine.
type Sample struct {
	Seconds float64
	Load    float64
}

// View is a following chart with a two-minute window and a status line.
func View() tui.Node {
	chart := tui.Chart([]tui.Dataset{{Name: "load"}}, tui.ChartOptions{
		Rows: 8, XMin: tui.Float(0), XMax: tui.Float(30), YMin: tui.Float(0), YMax: tui.Float(100),
		Capacity: 120, Follow: true, TimeLabels: "elapsed",
	}).ID("load")
	return tui.Column(
		tui.Label("Load (synthetic)").ID("title"),
		chart,
		tui.Label("waiting for samples").ID("status"),
		tui.Footer(),
	)
}

// produce posts a sample every interval until ctx ends or count samples
// were sent (count <= 0 means forever).
func produce(ctx context.Context, app *tui.App, interval time.Duration, count int) {
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	for step := 0; count <= 0 || step < count; step++ {
		seconds := float64(step) / 2
		load := 50 + 35*math.Sin(seconds/3) + 10*math.Sin(seconds*1.7)
		if err := app.Post(Sample{Seconds: seconds, Load: load}); err != nil {
			return
		}
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
		}
	}
}

// Handle appends posted samples and reports how many arrived.
func Handle(app *tui.App, event tui.Event, received *int) error {
	sample, ok := event.(tui.Posted)
	if !ok {
		return nil
	}
	value, ok := sample.Value.(Sample)
	if !ok {
		return nil
	}
	*received++
	if err := app.AppendPoints("load", "load", tui.Point{X: value.Seconds, Y: value.Load}); err != nil {
		return err
	}
	return app.SetText("status", fmt.Sprintf("%d samples, last %.1f%%", *received, value.Load))
}

func run(ctx context.Context, headless bool) (result error) {
	options := []tui.Option{tui.WithBinding("q", "quit", "Quit")}
	interval, count := 500*time.Millisecond, 0
	if headless {
		options = append(options, tui.WithHeadless(), tui.WithSize(48, 12))
		interval, count = time.Millisecond, 40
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
	if err := app.Mount(View()); err != nil {
		return err
	}
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	done := make(chan error, 1)
	go func() { done <- app.Run(ctx) }()
	go produce(ctx, app, interval, count)
	received := 0
	for event := range app.Events() {
		if err := Handle(app, event, &received); err != nil {
			return err
		}
		if headless && received == count {
			app.Quit()
		}
	}
	if err := <-done; err != nil && err != context.Canceled {
		return err
	}
	if headless {
		text, err := app.SnapshotText()
		if err != nil {
			return err
		}
		fmt.Print(text)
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
