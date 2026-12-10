package ui_test

import (
	"context"
	"errors"
	"runtime"
	"strings"
	"sync/atomic"
	"testing"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Ticker has timers on itself and on a child it can remove.
type Ticker struct {
	ui.App
	ticks, once, child int
	interval, limited  *ui.Timer
	states             []ui.WorkerState
	loaded             []string
}

type Loaded struct {
	ui.MessageBase
	Text string
}

func NewTicker() *Ticker {
	app := &Ticker{}
	app.DisableCommandPalette = true
	return app
}

func (app *Ticker) Compose(c *ui.Composer) {
	c.Add(ui.NewLabel("", ui.ID("status")), ui.NewLabel("child", ui.ID("child")))
}

func (app *Ticker) OnMount() {
	app.interval = app.SetInterval(100*time.Millisecond, func() { app.ticks++ })
	app.limited = app.SetInterval(50*time.Millisecond, func() {}, ui.Repeat(3))
	app.SetTimer(250*time.Millisecond, func() { app.once++ })
	child := ui.MustQueryOne[*ui.Label](app, "#child")
	child.SetInterval(100*time.Millisecond, func() { app.child++ })
}

func (app *Ticker) Handlers() []ui.Handler {
	return []ui.Handler{
		ui.On("", func(ctx *ui.Context, m *ui.WorkerStateChanged) { app.states = append(app.states, m.State) }),
		ui.On("", func(ctx *ui.Context, m *Loaded) {
			app.loaded = append(app.loaded, m.Text)
			ui.MustQueryOne[*ui.Label](app, "#status").Update(m.Text)
		}),
	}
}

func TestTimersRunOnTheSessionClock(t *testing.T) {
	app := NewTicker()
	pilot := tuitest.RunTest(t, app, 20, 3)
	// Each Advance delivers at most one tick per timer, as in Python.
	advance := func(steps int) {
		for ; steps > 0; steps-- {
			pilot.Advance(50 * time.Millisecond)
		}
	}
	advance(6)
	if app.ticks != 3 || app.once != 1 || app.child != 3 {
		t.Fatalf("ticks %d, once %d, child %d after 300 ms", app.ticks, app.once, app.child)
	}
	if app.limited.Active() || app.limited.Count() != 3 {
		t.Fatalf("Repeat(3) fired %d times, active %v", app.limited.Count(), app.limited.Active())
	}
	app.interval.Pause()
	advance(6)
	if app.ticks != 3 {
		t.Fatalf("a paused interval fired: %d", app.ticks)
	}
	app.interval.Resume()
	ui.MustQueryOne[*ui.Label](app, "#child").Remove()
	advance(4)
	if app.ticks != 5 || app.child != 6 {
		t.Fatalf("ticks %d, child %d: a removed widget's timer must stop", app.ticks, app.child)
	}
	app.interval.Stop()
	advance(20)
	if app.ticks != 5 || app.once != 1 {
		t.Fatalf("a stopped interval fired: %d", app.ticks)
	}
}

// Paced has one 500 ms interval the test pauses and resumes.
type Paced struct {
	ui.App
	ticks int
	timer *ui.Timer
}

func (app *Paced) Compose(c *ui.Composer) { c.Add(ui.NewLabel("paced")) }

func (app *Paced) OnMount() {
	app.timer = app.SetInterval(500*time.Millisecond, func() { app.ticks++ })
}

func TestResumeContinuesTheTimeAPausedTimerHadLeft(t *testing.T) {
	app := &Paced{}
	app.DisableCommandPalette = true
	pilot := tuitest.RunTest(t, app, 20, 3)
	expect := func(ticks int, when string) {
		t.Helper()
		if app.ticks != ticks {
			t.Fatalf("%d ticks %s, want %d", app.ticks, when, ticks)
		}
	}
	pilot.Advance(500 * time.Millisecond)
	expect(1, "after one period")
	// 300 ms of the period are left when the timer pauses.
	pilot.Advance(200 * time.Millisecond)
	app.timer.Pause()
	pilot.Advance(5 * time.Second)
	expect(1, "while paused")
	// Resuming after a pause much longer than the period does not fire at
	// once: the timer continues the 300 ms it had left.
	app.timer.Resume()
	pilot.Pause()
	expect(1, "right after Resume")
	pilot.Advance(200 * time.Millisecond)
	expect(1, "before the remaining time")
	pilot.Advance(100 * time.Millisecond)
	expect(2, "after the remaining time")
	pilot.Advance(500 * time.Millisecond)
	expect(3, "one period later")
}

func TestWorkersPostBackAndReportTheirStates(t *testing.T) {
	app := NewTicker()
	pilot := tuitest.RunTest(t, app, 20, 3)
	worker := app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
		return w.Post(&Loaded{Text: "loaded"})
	}, ui.WorkerName("loader"))
	pilot.WaitForWorkers()
	if err := worker.Wait(); err != nil || worker.State() != ui.WorkerSuccess {
		t.Fatalf("worker %v, %v", worker.State(), err)
	}
	if len(app.loaded) != 1 || !strings.HasPrefix(pilot.ScreenText(), "loaded") {
		t.Fatalf("loaded %v, screen %q", app.loaded, pilot.ScreenText())
	}
	if len(app.states) != 2 || app.states[0] != ui.WorkerRunning || app.states[1] != ui.WorkerSuccess {
		t.Fatalf("states %v", app.states)
	}
}

func TestWorkersAreCancelledWithTheirOwner(t *testing.T) {
	app := NewTicker()
	pilot := tuitest.RunTest(t, app, 20, 3)
	child := ui.MustQueryOne[*ui.Label](app, "#child")
	started := make(chan struct{})
	worker := child.RunWorker(func(ctx context.Context, w *ui.Worker) error {
		close(started)
		<-ctx.Done()
		return ctx.Err()
	})
	<-started
	first := app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
		<-ctx.Done()
		return ctx.Err()
	}, ui.WorkerGroup("load"))
	second := app.RunWorker(func(ctx context.Context, w *ui.Worker) error { return nil },
		ui.WorkerGroup("load"), ui.Exclusive())
	child.Remove()
	pilot.WaitForWorkers()
	if worker.State() != ui.WorkerCancelled || first.State() != ui.WorkerCancelled || second.State() != ui.WorkerSuccess {
		t.Fatalf("states %v %v %v", worker.State(), first.State(), second.State())
	}
}

func TestAFailingWorkerCanEndTheApp(t *testing.T) {
	app := NewTicker()
	pilot := tuitest.RunTest(t, app, 20, 3)
	boom := errors.New("boom")
	app.RunWorker(func(ctx context.Context, w *ui.Worker) error { return boom }, ui.ExitOnError())
	if err := pilot.Headless().WaitFor(10*time.Second, func() bool { return false }); !errors.Is(err, boom) {
		t.Fatalf("the pilot reported %v", err)
	}
	if !pilot.Exited() {
		t.Fatal("the app did not exit")
	}
	if _, err := pilot.Close(); !errors.Is(err, boom) {
		t.Fatalf("Close reported %v", err)
	}
}

// Greeter runs with the real event loop.
type Greeter struct {
	ui.App
	ready chan struct{}
}

func (app *Greeter) Compose(c *ui.Composer) { c.Add(ui.NewLabel("hello", ui.ID("greeting"))) }

func (app *Greeter) OnMount() { close(app.ready) }

func TestRunServesOtherGoroutinesAndReturnsTheExitResult(t *testing.T) {
	before := runtime.NumGoroutine()
	app := &Greeter{ready: make(chan struct{})}
	type outcome struct {
		result any
		err    error
	}
	done := make(chan outcome, 1)
	go func() {
		result, err := ui.Run(context.Background(), app, ui.WithHeadless(20, 3))
		done <- outcome{result, err}
	}()
	<-app.ready
	var text atomic.Value
	if err := app.DoWait(func() {
		label := ui.MustQueryOne[*ui.Label](app, "#greeting")
		label.Update("from a goroutine")
		text.Store(label.Text())
	}); err != nil {
		t.Fatal(err)
	}
	if text.Load() != "from a goroutine" {
		t.Fatalf("DoWait ran %v", text.Load())
	}
	stopped := make(chan struct{})
	if err := app.DoWait(func() {
		app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
			<-ctx.Done()
			close(stopped)
			return ctx.Err()
		})
	}); err != nil {
		t.Fatal(err)
	}
	app.Exit(42)
	select {
	case got := <-done:
		if got.result != 42 || got.err != nil {
			t.Fatalf("Run returned %v, %v", got.result, got.err)
		}
	case <-time.After(10 * time.Second):
		t.Fatal("Run did not return after Exit")
	}
	select {
	case <-stopped:
	default:
		t.Fatal("Run returned before its worker stopped")
	}
	if err := app.Do(func() {}); !errors.Is(err, ui.ErrNotRunning) {
		t.Fatalf("Do after exit: %v", err)
	}
	if err := app.DoWait(func() {}); !errors.Is(err, ui.ErrNotRunning) {
		t.Fatalf("DoWait after exit: %v", err)
	}
	app.Exit(nil) // waking a closed app is harmless

	waitForGoroutines(t, before)
}

func TestRunEndsWhenTheContextIsCancelled(t *testing.T) {
	app := &Greeter{ready: make(chan struct{})}
	ctx, cancel := context.WithCancel(context.Background())
	done := make(chan error, 1)
	go func() {
		_, err := ui.Run(ctx, app, ui.WithHeadless(20, 3))
		done <- err
	}()
	<-app.ready
	cancel()
	select {
	case err := <-done:
		if !errors.Is(err, context.Canceled) {
			t.Fatalf("Run returned %v", err)
		}
	case <-time.After(10 * time.Second):
		t.Fatal("Run did not return after cancel")
	}
	if _, err := ui.Run(context.Background(), app, ui.WithHeadless(20, 3)); err == nil {
		t.Fatal("an App runs only once")
	}
}

// waitForGoroutines fails when goroutines started by the test outlive it.
func waitForGoroutines(t *testing.T, before int) {
	t.Helper()
	deadline := time.Now().Add(10 * time.Second)
	for runtime.NumGoroutine() > before {
		if time.Now().After(deadline) {
			buffer := make([]byte, 1<<16)
			t.Fatalf("%d goroutines leaked:\n%s", runtime.NumGoroutine()-before, buffer[:runtime.Stack(buffer, true)])
		}
		time.Sleep(10 * time.Millisecond)
	}
}
