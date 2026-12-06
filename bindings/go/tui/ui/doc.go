// Package ui is the component layer of the Go binding: widgets with string
// ids and classes, reactive state, typed messages that bubble, screens and
// modals, bindings and actions, session-clock timers, workers and a headless
// test pilot. It mirrors the Python application layer (termite_tui.app and
// termite_tui.widgets) idiomatically for Go, and it draws the same frames:
// the counter, to-do and stopwatch examples render the same cells as their
// Python versions for the same input script.
//
// An app is a struct that embeds App and composes widgets:
//
//	type Counter struct {
//		ui.App
//		count *ui.Reactive[int]
//	}
//
//	func NewCounter() *Counter {
//		c := &Counter{}
//		c.count = ui.NewReactive(c, 0).Watch(func(_, n int) {
//			ui.MustQueryOne[*ui.Label](c, "#value").Update(strconv.Itoa(n))
//		})
//		return c
//	}
//
//	func (c *Counter) Compose(b *ui.Composer) {
//		b.Add(ui.NewLabel("0", ui.ID("value")), ui.NewButton("+", ui.ID("inc")))
//	}
//
//	func (c *Counter) Handlers() []ui.Handler {
//		return []ui.Handler{
//			ui.On("#inc", func(ctx *ui.Context, m *ui.ButtonPressed) { c.count.Set(c.count.Get() + 1) }),
//		}
//	}
//
//	result, err := ui.Run(ctx, NewCounter())
//
// Components implement Component (Compose) and any of the optional hooks:
// Handlers, Bindings, Actions, CSS (apps and screens), DefaultCSS
// (widgets), OnMount and OnUnmount. Widgets of your own embed a built-in
// widget pointer (such as *ui.Button or *ui.Horizontal) or *ui.Widget.
//
// Every handler, watcher, action, timer callback and hook runs on the UI
// goroutine, the one that calls Run (or drives a Pilot), so components need
// no locks. Other goroutines talk to the app through App.Do, App.Exit,
// App.PushScreenWait and Worker.Post, which are safe from anywhere. A worker
// started with RunWorker is a goroutine with a context that is cancelled
// when its owner unmounts or the app exits; Run waits for every worker
// before it returns.
//
// The package is pure Go over tui.App.Call, which sends scene-protocol
// requests; the tui and termite packages stay available underneath.
package ui
