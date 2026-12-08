// Command ui_stopwatch shows stopwatches on the ui component layer, a port
// of examples/python/app_stopwatch.py that draws the same frames. Each
// stopwatch has Start, Stop and Reset buttons and a large time display that
// a session-clock interval refreshes while it runs.
//
// Press a to add a stopwatch, r to remove the last one, d to toggle dark
// mode and q to quit. Tab moves between the buttons.
//
//	go run ./examples/ui_stopwatch
package main

import (
	"context"
	"fmt"
	"math"
	"os"
	"os/signal"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Clock is where the stopwatches read the time, in seconds; tests replace
// it with a fake clock.
var Clock = func() float64 { return float64(time.Now().UnixNano()) / 1e9 }

// TimeDisplay shows the elapsed time as large digits.
type TimeDisplay struct {
	*ui.Digits
	Elapsed   *ui.Reactive[float64]
	total     float64
	startedAt float64
	ticker    *ui.Timer
}

// NewTimeDisplay returns a display at zero.
func NewTimeDisplay() *TimeDisplay {
	d := &TimeDisplay{Digits: ui.NewDigits("00:00:00.00")}
	d.Elapsed = ui.NewReactive(d, 0.0).Watch(func(_, elapsed float64) {
		totalMinutes, seconds := int(math.Floor(elapsed/60)), math.Mod(elapsed, 60)
		d.Update(fmt.Sprintf("%02d:%02d:%05.2f", totalMinutes/60, totalMinutes%60, seconds))
	})
	return d
}

// OnMount starts a paused 20 Hz ticker.
func (d *TimeDisplay) OnMount() {
	d.ticker = d.SetInterval(time.Second/20, d.tick, ui.Paused())
}

func (d *TimeDisplay) tick() { d.Elapsed.Set(d.total + Clock() - d.startedAt) }

// Start runs the stopwatch.
func (d *TimeDisplay) Start() {
	d.startedAt = Clock()
	d.ticker.Resume()
}

// Stop pauses it and keeps the elapsed time.
func (d *TimeDisplay) Stop() {
	d.ticker.Pause()
	d.total += Clock() - d.startedAt
	d.Elapsed.Set(d.total)
}

// Reset sets it back to zero.
func (d *TimeDisplay) Reset() {
	d.total = 0
	d.startedAt = Clock()
	d.Elapsed.Set(0)
}

// Stopwatch is a row of Start, Stop and Reset buttons beside a display.
type Stopwatch struct{ *ui.Horizontal }

// NewStopwatch returns a stopped stopwatch.
func NewStopwatch() *Stopwatch { return &Stopwatch{ui.NewHorizontal()} }

// Compose builds the buttons and the display.
func (s *Stopwatch) Compose(c *ui.Composer) {
	c.Add(ui.NewButton("Start", ui.Classes("start")), ui.NewButton("Stop", ui.Classes("stop")),
		ui.NewButton("Reset", ui.Classes("reset")), NewTimeDisplay())
}

// Handlers starts, stops and resets the display.
func (s *Stopwatch) Handlers() []ui.Handler {
	return []ui.Handler{ui.On("", func(_ *ui.Context, m *ui.ButtonPressed) {
		display := ui.MustQueryOne[*TimeDisplay](s, "TimeDisplay")
		switch {
		case m.Button.HasClass("start"):
			display.Start()
			s.AddClass("started")
		case m.Button.HasClass("stop"):
			display.Stop()
			s.RemoveClass("started")
		default:
			display.Reset()
		}
	})}
}

// StopwatchApp is the app.
type StopwatchApp struct{ ui.App }

// NewStopwatchApp returns the app on the dark theme.
func NewStopwatchApp() *StopwatchApp {
	app := &StopwatchApp{}
	app.Title = "Stopwatches"
	app.Theme = "dark"
	return app
}

// CSS lays the stopwatches out; type selectors name the widget types.
func (app *StopwatchApp) CSS() string {
	return `
    #timers { height: 1fr; }
    Stopwatch {
        height: 5; margin: 1 1 0 1; padding: 0 1;
        background: $boost; border: round $panel;
    }
    Stopwatch.started { border: round $success; }
    Stopwatch Button { width: 9; height: 3; margin-top: 1; content-align: center middle; }
    Stopwatch Button:focus { color: $accent; }
    .start { color: $success; }
    .stop { color: $error; display: none; }
    .reset { margin-left: 1; }
    Stopwatch.started .start { display: none; }
    Stopwatch.started .stop { display: block; }
    Stopwatch.started .reset { visibility: hidden; }
    TimeDisplay { width: 1fr; height: 3; content-align: center middle; }
    Stopwatch.started TimeDisplay { color: $success; bold: true; }
    `
}

// Bindings are the app's keys; the footer lists them.
func (app *StopwatchApp) Bindings() []ui.Binding {
	return []ui.Binding{
		ui.Bind("d", "toggle_dark", "Toggle dark mode"),
		ui.Bind("a", "add_stopwatch", "Add"),
		ui.Bind("r", "remove_stopwatch", "Remove"),
		ui.Bind("q", "quit", "Quit"),
	}
}

// Compose builds the header, three stopwatches and the footer.
func (app *StopwatchApp) Compose(c *ui.Composer) {
	c.Add(ui.NewHeader())
	c.With(ui.NewVerticalScroll(ui.ID("timers")), func() {
		c.Add(NewStopwatch(), NewStopwatch(), NewStopwatch())
	})
	c.Add(ui.NewFooter())
}

// Actions adds and removes stopwatches.
func (app *StopwatchApp) Actions() ui.Actions {
	return ui.Actions{
		"add_stopwatch": func(...any) {
			ui.MustQueryOne[*ui.VerticalScroll](app, "#timers").Mount(NewStopwatch())
		},
		"remove_stopwatch": func(...any) {
			if stopwatches := ui.Query[*Stopwatch](app, ""); len(stopwatches) > 0 {
				stopwatches[len(stopwatches)-1].Remove()
			}
		},
	}
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	if _, err := ui.Run(ctx, NewStopwatchApp()); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
