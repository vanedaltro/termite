package ui

import (
	"encoding/json"
	"time"
)

// Timer is a session-clock timer from SetInterval or SetTimer. It belongs
// to the widget that made it and stops when that widget unmounts. Its
// methods run on the UI goroutine.
type Timer struct {
	owner     *Widget
	interval  time.Duration
	callback  func()
	repeat    int
	repeating bool
	paused    bool
	name      string
	count     int
	ticket    uint64
	action    uint64
	stopped   bool
}

// TimerOption tunes a timer.
type TimerOption func(*Timer)

// Paused starts the timer paused; Resume starts it.
func Paused() TimerOption { return func(t *Timer) { t.paused = true } }

// Repeat limits an interval to n calls (0, the default, repeats until stopped).
func Repeat(n int) TimerOption { return func(t *Timer) { t.repeat = n } }

// TimerName names the timer in the runtime's diagnostics.
func TimerName(name string) TimerOption { return func(t *Timer) { t.name = name } }

func newTimer(owner *Widget, interval time.Duration, fn func(), repeating bool, options []TimerOption) *Timer {
	if interval < 0 {
		panic("ui: a timer interval must not be negative")
	}
	t := &Timer{owner: owner, interval: interval, callback: fn, repeating: repeating}
	for _, option := range options {
		option(t)
	}
	if app := owner.app; app != nil && app.running && owner.mounted {
		app.startTimer(t)
	} else {
		owner.pendingTimers = append(owner.pendingTimers, t)
	}
	return t
}

// Active reports whether the timer can still fire.
func (t *Timer) Active() bool { return !t.stopped }

// Count reports how many times the timer fired.
func (t *Timer) Count() int { return t.count }

func (t *Timer) fire() {
	t.count++
	if !t.repeating || t.repeat > 0 && t.count >= t.repeat {
		t.finish()
	}
	if t.callback != nil {
		t.callback()
	}
}

func (t *Timer) finish() {
	t.stopped = true
	if app := t.owner.app; app != nil && t.action != 0 {
		delete(app.timers, t.action)
	}
}

// Stop cancels the timer.
func (t *Timer) Stop() {
	if t.stopped {
		return
	}
	if app := t.owner.app; app != nil && t.ticket != 0 && app.running {
		app.mustCall("cancel_task", map[string]any{"ticket": t.ticket})
	}
	for index, pending := range t.owner.pendingTimers {
		if pending == t {
			t.owner.pendingTimers = append(t.owner.pendingTimers[:index], t.owner.pendingTimers[index+1:]...)
			break
		}
	}
	t.finish()
}

func (t *Timer) control(control string) {
	if app := t.owner.app; app != nil && t.ticket != 0 && app.running && !t.stopped {
		app.mustCall("control_timer", map[string]any{"ticket": t.ticket, "control": control})
	}
}

// Pause stops the timer from firing until Resume.
func (t *Timer) Pause() { t.paused = true; t.control("pause") }

// Resume lets a paused timer fire again, continuing the time it had left.
// The time spent paused does not count, so a long pause does not make the
// timer fire at once on Resume. A timer that was created paused starts its
// first delay now.
func (t *Timer) Resume() { t.paused = false; t.control("continue") }

// Reset restarts the timer's period and count.
func (t *Timer) Reset() { t.count = 0; t.control("reset") }

// startTimer registers a timer with the runtime.
func (a *App) startTimer(t *Timer) {
	a.nextAction++
	action := a.nextAction
	t.action = action
	millis := max(0, (t.interval+time.Millisecond/2)/time.Millisecond)
	fields := map[string]any{"owner": t.owner.key, "delay_ms": int64(millis), "action": action, "paused": t.paused}
	if t.repeating {
		fields["repeat_ms"] = max(1, int64(millis))
		if t.repeat > 0 {
			fields["ticks"] = t.repeat
		}
	}
	if t.name != "" {
		fields["name"] = t.name
	}
	reply := a.mustCall("timer", fields)
	var started struct {
		Ticket uint64 `json:"ticket"`
	}
	if reply != nil && json.Unmarshal(reply, &started) == nil {
		t.ticket = started.Ticket
	}
	a.timers[action] = t
}
