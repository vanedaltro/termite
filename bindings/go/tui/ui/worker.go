package ui

import (
	"context"
	"errors"
	"sync"
)

// WorkerState is a worker's lifecycle stage.
type WorkerState int

// The stages of a worker, in order.
const (
	// WorkerPending is a worker that has not started its goroutine yet.
	WorkerPending WorkerState = iota
	// WorkerRunning is a worker whose function runs.
	WorkerRunning
	// WorkerSuccess is a worker whose function returned nil.
	WorkerSuccess
	// WorkerError is a worker whose function returned an error.
	WorkerError
	// WorkerCancelled is a worker whose context was cancelled.
	WorkerCancelled
)

// String names the state: pending, running, success, error or cancelled.
func (state WorkerState) String() string {
	return [...]string{"pending", "running", "success", "error", "cancelled"}[state]
}

// Finished reports whether the state is final.
func (state WorkerState) Finished() bool { return state >= WorkerSuccess }

// WorkerFunc is the body of a worker. It runs on its own goroutine and must
// return soon after ctx is cancelled. It reaches the interface through
// worker.Post, App.Do or App.PushScreenWait, never directly.
type WorkerFunc func(ctx context.Context, worker *Worker) error

// WorkerOption tunes RunWorker.
type WorkerOption func(*Worker)

// WorkerName names the worker.
func WorkerName(name string) WorkerOption { return func(w *Worker) { w.Name = name } }

// WorkerGroup puts the worker in a group (default "default").
func WorkerGroup(group string) WorkerOption { return func(w *Worker) { w.Group = group } }

// Exclusive cancels the owner's other workers in the same group first.
func Exclusive() WorkerOption { return func(w *Worker) { w.exclusive = true } }

// ExitOnError makes a failing worker end the app; Run returns its error.
func ExitOnError() WorkerOption { return func(w *Worker) { w.exitOnError = true } }

// Worker is a goroutine that belongs to an app node. Its owner receives
// WorkerStateChanged messages, it is cancelled when the owner unmounts or
// the app exits, and Run waits for it before returning.
type Worker struct {
	Name  string
	Group string

	app         *App
	owner       *dom
	exclusive   bool
	exitOnError bool
	cancel      context.CancelFunc
	done        chan struct{}

	mu    sync.Mutex
	state WorkerState
	err   error
}

// RunWorker starts fn on a new goroutine owned by this node and returns its
// Worker. Call it on the UI goroutine of a running app.
//
//	app.RunWorker(func(ctx context.Context, w *ui.Worker) error {
//		data, err := fetch(ctx)
//		if err != nil {
//			return err
//		}
//		return w.Post(&Loaded{Data: data})
//	}, ui.Exclusive())
func (d *dom) RunWorker(fn WorkerFunc, options ...WorkerOption) *Worker {
	app := d.app
	if app == nil || !app.running {
		panic(ErrNotRunning)
	}
	worker := &Worker{Group: "default", app: app, owner: d, done: make(chan struct{})}
	for _, option := range options {
		option(worker)
	}
	if worker.exclusive {
		app.workers.cancelGroup(d, worker.Group)
	}
	ctx, cancel := context.WithCancel(app.ctx)
	worker.cancel = cancel
	app.workers.add(worker)
	worker.setState(WorkerRunning)
	go func() {
		defer close(worker.done)
		defer app.workers.remove(worker)
		defer cancel()
		err := fn(ctx, worker)
		state := WorkerSuccess
		switch {
		case err == nil:
		case ctx.Err() != nil && errors.Is(err, ctx.Err()):
			state = WorkerCancelled
		default:
			state = WorkerError
		}
		worker.mu.Lock()
		worker.err = err
		worker.mu.Unlock()
		worker.setState(state)
		if state == WorkerError && worker.exitOnError {
			app.Fail(err)
		}
	}()
	return worker
}

// setState records a transition and reports it to the owner.
func (w *Worker) setState(state WorkerState) {
	w.mu.Lock()
	w.state = state
	w.mu.Unlock()
	message := &WorkerStateChanged{Worker: w, State: state}
	_ = w.app.Do(func() {
		if w.owner.app != nil {
			w.owner.PostMessage(message)
		}
	})
}

// State reports the worker's current state.
func (w *Worker) State() WorkerState {
	w.mu.Lock()
	defer w.mu.Unlock()
	return w.state
}

// Err reports the error the worker returned, once it finished.
func (w *Worker) Err() error {
	w.mu.Lock()
	defer w.mu.Unlock()
	return w.err
}

// Cancel cancels the worker's context. It is safe from any goroutine.
func (w *Worker) Cancel() { w.cancel() }

// Done is closed when the worker's goroutine has returned.
func (w *Worker) Done() <-chan struct{} { return w.done }

// Wait blocks until the worker finishes and returns its error.
func (w *Worker) Wait() error {
	<-w.done
	return w.Err()
}

// Post delivers a message to the worker's owner on the UI goroutine, where
// it bubbles as usual. It is safe from any goroutine.
func (w *Worker) Post(message Message) error {
	return w.app.Do(func() {
		if w.owner.app != nil {
			w.owner.PostMessage(message)
		}
	})
}

// workerSet tracks an app's live workers.
type workerSet struct {
	mu      sync.Mutex
	workers map[*Worker]struct{}
	wg      sync.WaitGroup
}

func (s *workerSet) add(w *Worker) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.workers == nil {
		s.workers = map[*Worker]struct{}{}
	}
	s.workers[w] = struct{}{}
	s.wg.Add(1)
}

func (s *workerSet) remove(w *Worker) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, ok := s.workers[w]; ok {
		delete(s.workers, w)
		s.wg.Done()
	}
}

func (s *workerSet) snapshot() []*Worker {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]*Worker, 0, len(s.workers))
	for w := range s.workers {
		out = append(out, w)
	}
	return out
}

func (s *workerSet) cancelGroup(owner *dom, group string) {
	for _, w := range s.snapshot() {
		if w.owner == owner && w.Group == group {
			w.cancel()
		}
	}
}

func (s *workerSet) cancelOwner(owner *dom) {
	for _, w := range s.snapshot() {
		if w.owner == owner {
			w.cancel()
		}
	}
}

func (s *workerSet) cancelAll() {
	for _, w := range s.snapshot() {
		w.cancel()
	}
}

func (s *workerSet) wait() { s.wg.Wait() }

// Workers reports the app's running workers.
func (a *App) Workers() []*Worker { return a.workers.snapshot() }
