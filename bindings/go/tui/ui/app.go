package ui

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"reflect"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// baseCSS is the stylesheet every app starts with.
const baseCSS = "." + hiddenClass + " { display: none; }\n"

// actionBase is the first action id; widget keys stay below it.
const actionBase = uint64(1) << 40

// maxPollWait bounds one blocking poll so deadlines are re-read regularly.
const maxPollWait = time.Second

// Size is a screen size in cells.
type Size struct {
	Columns, Rows int
}

// AppElement is a type that embeds App; Run and RunTest take one.
type AppElement interface {
	DOMNode
	appBase() *App
}

// App is the root of an application: embed it (as a value) in your app
// type, give it a Compose method and pass a pointer to Run.
//
//	type Hello struct{ ui.App }
//
//	func (h *Hello) Compose(c *ui.Composer) { c.Add(ui.NewLabel("Hello")) }
//
//	result, err := ui.Run(ctx, &Hello{})
//
// The exported fields configure the app before it runs. The methods run on
// the UI goroutine unless their documentation says they are safe from any
// goroutine.
type App struct {
	dom
	// Title fills the Header; it defaults to the app type's name.
	Title string
	// SubTitle follows the title in the Header.
	SubTitle string
	// Theme switches to a built-in or registered theme instead of
	// registering the default dark palette's tokens.
	Theme string
	// DisableCommandPalette turns off the Ctrl+P command palette.
	DisableCommandPalette bool
	// CommandPaletteKey replaces the "ctrl+p" palette binding.
	CommandPaletteKey string

	// session is set once before the app starts and never changes, so
	// other goroutines may wake it; closed marks it released.
	session    *tui.App
	closed     bool
	headless   bool
	realClock  bool
	running    bool
	started    bool
	ctx        context.Context
	cancel     context.CancelFunc
	nextKey    uint64
	nextAction uint64
	widgets    map[uint64]*Widget
	base       *appScreen
	stack      []*Screen
	installed  map[string]ScreenElement
	actions    map[uint64]actionRef
	actionIDs  map[actionRef]uint64
	messages   []queuedMessage
	later      []func()
	refreshes  []*Widget
	refreshSet map[*Widget]bool
	mounts     []*Widget
	timers     map[uint64]*Timer
	focusAsked bool
	focusWant  *Widget
	// afterFlush holds widget requests (scrolling, cursor moves) that run
	// once the scene they name has reached the runtime.
	afterFlush []func()
	focusedKey uint64
	printable  []printableBinding
	textFocus  bool
	stylesheet string
	usedNames  map[string]bool
	cssParts   []string
	size       Size
	opLog      func(op string, fields map[string]any)
	workers    workerSet
	uiGoID     atomic.Uint64

	// mu guards the fields other goroutines touch.
	mu       sync.Mutex
	calls    []*pendingCall
	accept   bool
	exit     atomic.Bool
	result   any
	failure  error
	finished chan struct{}
}

func (a *App) appBase() *App { return a }

type actionRef struct {
	owner  *dom
	action string
}

type queuedMessage struct {
	message Message
	origin  *dom
}

type printableBinding struct {
	scope    any
	shortcut map[string]any
	screen   *Screen
}

type pendingCall struct {
	fn   func()
	done chan struct{}
}

// RunOption configures Run.
type RunOption func(*runConfig) error

type runConfig struct {
	headless      bool
	columns, rows int
	transport     []byte
	manualClock   bool
	// tui holds options passed through to tui.Open (accessibility).
	tui []tui.Option
}

// WithHeadless runs the app without a terminal at the given size; the
// session clock follows real time unless WithManualClock is given.
func WithHeadless(columns, rows int) RunOption {
	return func(c *runConfig) error {
		if columns <= 0 || rows <= 0 || columns > 65535 || rows > 65535 {
			return fmt.Errorf("ui: size %dx%d is out of range", columns, rows)
		}
		c.headless, c.columns, c.rows = true, columns, rows
		return nil
	}
}

// WithManualClock keeps a headless session's clock still; only explicit
// advance_clock calls move it.
func WithManualClock() RunOption {
	return func(c *runConfig) error { c.manualClock = true; return nil }
}

// WithTransportOptions opens the session with a versioned JSON options
// document instead of the default full-screen terminal with mouse and paste.
func WithTransportOptions(document []byte) RunOption {
	return func(c *runConfig) error { c.transport = append([]byte(nil), document...); return nil }
}

// defaultTransport is the Python layer's terminal: full screen, mouse and paste.
var defaultTransport = []byte(`{"version":1,"options":{"backend":"crossterm","viewport":{"kind":"fullscreen"},"input":{"mouse":true,"paste":true}}}`)

// Run opens a session, mounts root and runs its event loop on the calling
// goroutine until the app exits (returning the Exit result), ctx is
// cancelled (returning ctx.Err()) or something fails. It cancels and waits
// for every worker and restores the terminal before returning.
func Run(ctx context.Context, root AppElement, options ...RunOption) (any, error) {
	app, err := open(root, options)
	if err != nil {
		return nil, err
	}
	return app.runLoop(ctx)
}

func open(root AppElement, options []RunOption) (*App, error) {
	config := runConfig{}
	for _, option := range options {
		if err := option(&config); err != nil {
			return nil, err
		}
	}
	a := root.appBase()
	if a.started {
		return nil, errors.New("ui: an App runs only once")
	}
	var tuiOptions []tui.Option
	switch {
	case config.headless:
		tuiOptions = append(tuiOptions, tui.WithHeadless(), tui.WithSize(config.columns, config.rows))
	case config.transport != nil:
		tuiOptions = append(tuiOptions, tui.WithTransportOptions(config.transport))
	default:
		tuiOptions = append(tuiOptions, tui.WithTransportOptions(defaultTransport))
	}
	if a.Theme != "" {
		tuiOptions = append(tuiOptions, tui.WithTheme(a.Theme))
	}
	tuiOptions = append(tuiOptions, config.tui...)
	session, err := tui.Open(tuiOptions...)
	if err != nil {
		return nil, err
	}
	a.attach(root, session, config.headless || session.Headless(), !config.manualClock)
	return a, nil
}

func (a *App) attach(root AppElement, session *tui.App, headless, realClock bool) {
	a.self = root
	a.app = a
	a.started = true
	a.session = session
	a.headless = headless
	a.realClock = realClock
	a.widgets = map[uint64]*Widget{}
	a.installed = map[string]ScreenElement{}
	a.actions = map[uint64]actionRef{}
	a.actionIDs = map[actionRef]uint64{}
	a.refreshSet = map[*Widget]bool{}
	a.timers = map[uint64]*Timer{}
	a.usedNames = map[string]bool{}
	a.nextAction = actionBase - 1
	a.finished = make(chan struct{})
	a.base = newAppScreen(a)
	if a.Title == "" {
		t := reflect.TypeOf(root)
		for t.Kind() == reflect.Pointer {
			t = t.Elem()
		}
		a.Title = t.Name()
	}
}

// LogOperations calls fn with every scene-protocol request the app sends,
// for tests that check which operations a change produces.
func (a *App) LogOperations(fn func(op string, fields map[string]any)) { a.opLog = fn }

// Session returns the underlying tui app (raw protocol access).
func (a *App) Session() *tui.App { return a.session }

// Call sends any scene-protocol request and returns its raw reply.
func (a *App) Call(op string, fields map[string]any) (json.RawMessage, error) {
	if a.session == nil || a.closed {
		return nil, ErrNotRunning
	}
	if a.opLog != nil {
		a.opLog(op, fields)
	}
	return a.session.Call(op, fields)
}

// mustCall sends a request; a failure ends the app with that error.
func (a *App) mustCall(op string, fields map[string]any) json.RawMessage {
	reply, err := a.Call(op, fields)
	if err != nil {
		a.Fail(err)
		return nil
	}
	return reply
}

// ─── Public state ──────────────────────────────────────────────────────────

// Screen returns the active screen.
func (a *App) Screen() *Screen { return a.activeScreen().screenBase() }

func (a *App) activeScreen() ScreenElement {
	if len(a.stack) > 0 {
		return a.stack[len(a.stack)-1].holder()
	}
	return a.base
}

// ScreenStack returns the screens from the base screen to the active one.
func (a *App) ScreenStack() []*Screen { return append([]*Screen(nil), a.stack...) }

// Size reports the screen size.
func (a *App) Size() Size { return a.size }

// IsRunning reports whether the app's loop is running.
func (a *App) IsRunning() bool { return a.running }

// Focused returns the widget with keyboard focus, or nil.
func (a *App) Focused() Element {
	if w, ok := a.widgets[a.focusedKey]; ok && a.focusedKey != 0 {
		return w.Element()
	}
	return nil
}

// SetFocus moves keyboard focus to element (nil clears the request).
func (a *App) SetFocus(element Element) {
	if element == nil {
		a.requestFocus(nil)
		return
	}
	a.requestFocus(element.widget())
}

// SetTitle changes the title shown in the Header.
func (a *App) SetTitle(title string) {
	a.Title = title
	if a.running {
		a.mustCall("set_title", map[string]any{"title": title})
	}
}

// SetSubTitle changes the subtitle shown in the Header.
func (a *App) SetSubTitle(subtitle string) {
	a.SubTitle = subtitle
	if a.running {
		a.mustCall("set_subtitle", map[string]any{"subtitle": subtitle})
	}
}

// Mount adds widgets to the active screen.
func (a *App) Mount(children ...Element) { a.Screen().Mount(children...) }

// Exit stops the app; Run returns result. It is safe from any goroutine.
func (a *App) Exit(result any) {
	a.mu.Lock()
	a.result = result
	a.mu.Unlock()
	a.exit.Store(true)
	a.wake()
}

// Fail stops the app; Run returns err (the first failure wins). It is safe
// from any goroutine.
func (a *App) Fail(err error) {
	a.mu.Lock()
	if a.failure == nil {
		a.failure = err
	}
	a.result = nil
	a.mu.Unlock()
	a.exit.Store(true)
	a.wake()
}

func (a *App) wake() {
	if a.session != nil {
		_ = a.session.Wake()
	}
}

// Do runs fn on the UI goroutine soon and returns at once. It is safe from
// any goroutine, which is how workers and other goroutines change the
// interface. It returns ErrNotRunning when the app is not running.
func (a *App) Do(fn func()) error {
	return a.enqueue(&pendingCall{fn: fn})
}

// DoWait runs fn on the UI goroutine and waits for it to return. Call it
// from another goroutine; on the UI goroutine it returns ErrOnUIGoroutine.
func (a *App) DoWait(fn func()) error {
	if a.onUIGoroutine() {
		return ErrOnUIGoroutine
	}
	call := &pendingCall{fn: fn, done: make(chan struct{})}
	if err := a.enqueue(call); err != nil {
		return err
	}
	select {
	case <-call.done:
		return nil
	case <-a.finished:
		select {
		case <-call.done:
			return nil
		default:
			return ErrNotRunning
		}
	}
}

func (a *App) enqueue(call *pendingCall) error {
	a.mu.Lock()
	if !a.accept {
		a.mu.Unlock()
		return ErrNotRunning
	}
	a.calls = append(a.calls, call)
	a.mu.Unlock()
	a.wake()
	return nil
}

func (a *App) runCalls() {
	for {
		a.mu.Lock()
		calls := a.calls
		a.calls = nil
		a.mu.Unlock()
		if len(calls) == 0 {
			return
		}
		for _, call := range calls {
			call.fn()
			if call.done != nil {
				close(call.done)
			}
		}
		a.drainMessages()
	}
}

func (a *App) hasCalls() bool {
	a.mu.Lock()
	defer a.mu.Unlock()
	return len(a.calls) > 0
}

// CallLater runs fn on the UI goroutine after the current message.
func (a *App) CallLater(fn func()) {
	a.later = append(a.later, fn)
}

func (a *App) markUIGoroutine() { a.uiGoID.Store(goroutineID()) }

func (a *App) onUIGoroutine() bool {
	id := a.uiGoID.Load()
	return id != 0 && id == goroutineID()
}

// goroutineID parses the current goroutine's id from its stack header.
func goroutineID() uint64 {
	var buffer [64]byte
	header := buffer[:runtime.Stack(buffer[:], false)]
	header = []byte(strings.TrimPrefix(string(header), "goroutine "))
	if end := strings.IndexByte(string(header), ' '); end > 0 {
		id, _ := strconv.ParseUint(string(header[:end]), 10, 64)
		return id
	}
	return 0
}

// ─── Lifecycle ─────────────────────────────────────────────────────────────

func (a *App) start(parent context.Context) error {
	a.markUIGoroutine()
	a.ctx, a.cancel = context.WithCancel(parent)
	a.mu.Lock()
	a.accept = true
	a.mu.Unlock()
	a.running = true
	reply, err := a.Call("inspect", nil)
	if err != nil {
		return err
	}
	var inspected struct {
		Columns int `json:"columns"`
		Rows    int `json:"rows"`
	}
	if err := json.Unmarshal(reply, &inspected); err != nil {
		return err
	}
	a.size = Size{inspected.Columns, inspected.Rows}
	a.mustCall("set_title", map[string]any{"title": a.Title})
	if a.SubTitle != "" {
		a.mustCall("set_subtitle", map[string]any{"subtitle": a.SubTitle})
	}
	base := a.base.screenBase()
	base.runtimeName = "root"
	a.stack = []*Screen{base}
	a.mount(base.widget(), nil)
	base.dirty = true
	a.registerBindings(&a.dom, "global")
	if !a.DisableCommandPalette {
		key := a.CommandPaletteKey
		if key == "" {
			key = "ctrl+p"
		}
		shortcut, err := tui.ParseKey(key)
		if err != nil {
			return err
		}
		a.mustCall("set_command_providers", map[string]any{"providers": []string{"app"}})
		a.mustCall("register_binding", map[string]any{"scope": "global", "binding": map[string]any{
			"shortcut": shortcut, "action": a.actionID(&a.dom, "command_palette"), "label": ""}})
	}
	if err := a.flush(); err != nil {
		return err
	}
	a.initReactives()
	if mounter, ok := a.self.(Mounter); ok {
		mounter.OnMount()
	}
	return a.flush()
}

func (a *App) exiting() bool { return a.exit.Load() }

// runLoop owns the event loop until the app exits.
func (a *App) runLoop(ctx context.Context) (result any, err error) {
	defer func() {
		if shutdownErr := a.shutdown(); err == nil {
			err = shutdownErr
		}
		if err == nil {
			result, err = a.outcome()
		} else {
			result = nil
		}
	}()
	if err := a.start(ctx); err != nil {
		return nil, err
	}
	stop := context.AfterFunc(ctx, a.wake)
	defer stop()
	clock := time.Now()
	for !a.exiting() {
		if err := ctx.Err(); err != nil {
			return nil, err
		}
		if err := a.flush(); err != nil {
			return nil, err
		}
		if !a.headless {
			if err := a.session.Session().Draw(); err != nil {
				return nil, err
			}
		}
		if a.exiting() {
			break
		}
		if err := a.step(a.pollWait()); err != nil {
			return nil, err
		}
		if a.headless && a.realClock {
			if elapsed := time.Since(clock).Milliseconds(); elapsed > 0 {
				clock = clock.Add(time.Duration(elapsed) * time.Millisecond)
				a.mustCall("advance_clock", map[string]any{"millis": elapsed})
			}
		}
	}
	return nil, ctx.Err()
}

func (a *App) outcome() (any, error) {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.result, a.failure
}

func (a *App) pollWait() time.Duration {
	if len(a.later) > 0 || len(a.messages) > 0 || a.hasCalls() {
		return 0
	}
	wait, ok, err := a.session.Session().NextDeadline()
	if err != nil || !ok || wait > maxPollWait {
		return maxPollWait
	}
	return wait
}

// shutdown unmounts everything, cancels and waits for the workers and
// closes the session.
func (a *App) shutdown() error {
	if a.session == nil || a.closed {
		return nil
	}
	a.workers.cancelAll()
	if a.running {
		for index := len(a.stack) - 1; index >= 0; index-- {
			a.unmount(a.stack[index].widget())
		}
		if unmounter, ok := a.self.(Unmounter); ok {
			unmounter.OnUnmount()
		}
	}
	a.running = false
	a.stack = nil
	a.mu.Lock()
	a.accept = false
	// Calls still queued are dropped; DoWait callers see finished and
	// report ErrNotRunning.
	a.calls = nil
	a.mu.Unlock()
	if a.cancel != nil {
		a.cancel()
	}
	close(a.finished)
	a.workers.wait()
	a.closed = true
	return a.session.Close()
}

// ─── The loop ──────────────────────────────────────────────────────────────

// routed is one poll_interaction reply.
type routed struct {
	Input   map[string]any `json:"input"`
	Target  *uint64        `json:"target"`
	Outcome struct {
		Kind   string `json:"kind"`
		Action uint64 `json:"action"`
	} `json:"outcome"`
}

// step waits at most timeout for one input, then handles everything queued.
func (a *App) step(timeout time.Duration) error {
	reply, err := a.Call("poll_interaction", map[string]any{"timeout_ms": timeout.Milliseconds()})
	if err != nil {
		return err
	}
	var interaction *routed
	if err := json.Unmarshal(reply, &interaction); err != nil {
		return err
	}
	a.process(interaction)
	return a.failed()
}

func (a *App) failed() error {
	a.mu.Lock()
	defer a.mu.Unlock()
	return a.failure
}

// process dispatches one routed input and drains the runtime's queues.
func (a *App) process(interaction *routed) {
	a.markUIGoroutine()
	a.runCalls()
	if interaction != nil {
		a.processRouted(interaction)
	}
	a.drainRuntime()
	a.runLater()
	if err := a.flush(); err != nil {
		a.Fail(err)
	}
}

func (a *App) processRouted(interaction *routed) {
	input := interaction.Input
	if input["kind"] == "resize" {
		a.size = Size{toInt(input["columns"]), toInt(input["rows"])}
		a.queueMessage(&Resize{Size: a.size}, &a.dom)
	}
	switch interaction.Outcome.Kind {
	case "action":
		a.dispatchActionID(interaction.Outcome.Action)
	case "quit":
		if input["kind"] == "key" && input["key"] == "escape" && len(a.stack) > 1 {
			a.PopScreen(nil)
		} else {
			a.Exit(nil)
		}
	default:
		if input["kind"] == "key" && input["phase"] != "release" {
			name, character := keyName(input)
			origin := &a.activeScreen().widget().dom
			if interaction.Target != nil {
				if w, ok := a.widgets[*interaction.Target]; ok {
					origin = &w.dom
				}
			}
			message := &KeyPressed{Key: name, Character: character}
			if origin.elem != nil {
				message.control = origin.elem.Element()
			}
			a.queueMessage(message, origin)
		}
	}
}

func toInt(value any) int {
	switch v := value.(type) {
	case float64:
		return int(v)
	case int:
		return v
	case json.Number:
		n, _ := v.Int64()
		return int(n)
	}
	return 0
}

func (a *App) drainRuntime() {
	for {
		reply, err := a.Call("poll_widget", nil)
		if err != nil {
			a.Fail(err)
			return
		}
		var event *struct {
			Key     uint64         `json:"key"`
			Outcome map[string]any `json:"outcome"`
		}
		if json.Unmarshal(reply, &event) != nil || event == nil {
			break
		}
		if w, ok := a.widgets[event.Key]; ok && w.mounted {
			if handler, ok := w.self.(outcomeHandler); ok {
				handler.onOutcome(event.Outcome)
			}
			a.drainMessages()
		}
	}
	for {
		reply, err := a.Call("poll_focus_events", nil)
		if err != nil {
			a.Fail(err)
			return
		}
		var transitions []struct {
			Kind      string `json:"kind"`
			Component struct {
				Key uint64 `json:"key"`
			} `json:"component"`
		}
		if string(reply) == "null" || json.Unmarshal(reply, &transitions) != nil || transitions == nil {
			break
		}
		for _, entry := range transitions {
			key := entry.Component.Key
			w := a.widgets[key]
			switch entry.Kind {
			case "focus":
				a.focusedKey = key
				if w != nil {
					a.queueMessage(&Focused{MessageBase{control: w.Element()}}, &w.dom)
				}
			case "blur":
				if a.focusedKey == key {
					a.focusedKey = 0
				}
				if w != nil {
					a.queueMessage(&Blurred{MessageBase{control: w.Element()}}, &w.dom)
				}
			}
		}
	}
	a.syncTextFocus()
	navigated := false
	for {
		reply, err := a.Call("poll_navigation", nil)
		if err != nil || string(reply) == "null" || len(reply) == 0 {
			break
		}
		navigated = true
	}
	if navigated {
		a.reconcileScreens()
	}
	for {
		reply, err := a.Call("poll_runtime", nil)
		if err != nil || string(reply) == "null" || len(reply) == 0 {
			break
		}
		var event struct {
			Kind   string `json:"kind"`
			Action uint64 `json:"action"`
		}
		if json.Unmarshal(reply, &event) == nil && event.Kind == "timer" {
			if t, ok := a.timers[event.Action]; ok && !t.stopped {
				t.fire()
			}
		}
	}
	a.drainMessages()
}

// outcomeHandler is a built-in widget that reacts to poll_widget outcomes.
type outcomeHandler interface{ onOutcome(outcome map[string]any) }

// activator is a built-in widget that reacts to its own action (buttons).
type activator interface{ activate() }

// mountedHook runs when a built-in widget's node reaches the runtime.
type mountedHook interface{ onMounted() }

// messageDefaulter reacts to a message it posted once it has bubbled.
type messageDefaulter interface{ messageDefault(message Message) }

func (a *App) runLater() {
	for len(a.later) > 0 {
		pending := a.later
		a.later = nil
		for _, fn := range pending {
			fn()
		}
		a.drainMessages()
	}
}

// ─── Messages ──────────────────────────────────────────────────────────────

func (a *App) queueMessage(message Message, origin *dom) {
	base := message.message()
	if base.control == nil && origin.elem != nil {
		base.control = origin.elem.Element()
	}
	a.messages = append(a.messages, queuedMessage{message, origin})
}

func (a *App) drainMessages() {
	for len(a.messages) > 0 {
		next := a.messages[0]
		a.messages = a.messages[1:]
		a.deliver(next.message, next.origin)
	}
}

// deliver runs the handlers from origin up through its ancestors.
func (a *App) deliver(message Message, origin *dom) {
	base := message.message()
	for node := origin; node != nil; node = node.messageParent() {
		var self DOMNode = node
		if typed, ok := node.self.(DOMNode); ok {
			self = typed
		}
		for _, handler := range node.allHandlers() {
			if !handler.matches(message) {
				continue
			}
			handler.call(&Context{Context: a.ctx, App: a, Node: self}, message)
			if base.stopped {
				break
			}
		}
		if base.stopped || !message.Bubbles() {
			break
		}
	}
	if !base.prevented && base.control != nil {
		if defaulter, ok := base.control.(messageDefaulter); ok {
			defaulter.messageDefault(message)
		}
	}
}

// ─── Mounting and rendering ────────────────────────────────────────────────

func (a *App) allocateKey() uint64 {
	a.nextKey++
	return a.nextKey
}

// mount composes w and its descendants and queues them for the runtime.
func (a *App) mount(w *Widget, parent *Widget) {
	if parent != nil {
		w.parent = parent
	}
	w.app = a
	if w.key == 0 {
		w.key = a.allocateKey()
	}
	if !w.composed {
		w.composed = true
		composed := composeChildren(w)
		if w.previous != nil {
			transferKeys(w.previous.children, composed)
			w.previous = nil
		}
		for _, child := range composed {
			w.addChild(child)
		}
	}
	for _, child := range w.children {
		a.mount(child, w)
	}
	a.widgets[w.key] = w
	for _, part := range w.defaultCSS() {
		if !a.usedNames[part.name] {
			a.usedNames[part.name] = true
			if part.css != "" {
				a.cssParts = append(a.cssParts, part.css)
			}
		}
	}
	a.mounts = append(a.mounts, w)
}

// unmount forgets w and its descendants and runs their OnUnmount.
func (a *App) unmount(w *Widget) {
	for _, child := range append([]*Widget(nil), w.children...) {
		a.unmount(child)
	}
	if w.key != 0 && a.widgets[w.key] == w {
		delete(a.widgets, w.key)
	}
	for index, pending := range a.mounts {
		if pending == w {
			a.mounts = append(a.mounts[:index], a.mounts[index+1:]...)
			break
		}
	}
	delete(a.refreshSet, w)
	a.workers.cancelOwner(&w.dom)
	for _, t := range a.timers {
		if t.owner == w {
			t.finish()
		}
	}
	w.pendingTimers = nil
	wasMounted := w.mounted
	w.mounted = false
	w.lastShallow = nil
	if wasMounted {
		if unmounter, ok := w.self.(Unmounter); ok {
			unmounter.OnUnmount()
		}
	}
}

func (a *App) structureChanged(w *Widget) {
	if screen := w.screenOrNil(); screen != nil {
		screen.dirty = true
	}
}

func (a *App) queueRefresh(w *Widget) {
	if !a.refreshSet[w] {
		a.refreshSet[w] = true
		a.refreshes = append(a.refreshes, w)
	}
}

// flush sends pending changes and completes mounts until nothing changes.
func (a *App) flush() error {
	if !a.running {
		return nil
	}
	for round := 0; round < 64; round++ {
		if err := a.syncStylesheet(); err != nil {
			return err
		}
		changed := a.sendChanges()
		if len(a.mounts) > 0 {
			mounts := a.mounts
			a.mounts = nil
			for _, w := range mounts {
				a.completeMount(w)
			}
			changed = true
		}
		if len(a.messages) > 0 {
			a.drainMessages()
			changed = true
		}
		if !changed {
			break
		}
	}
	if a.focusAsked {
		a.focusAsked = false
		target := a.focusWant
		a.focusWant = nil
		if target != nil && target.mounted && target.key != 0 && target.Screen() == a.Screen() {
			a.mustCall("focus", map[string]any{"key": target.key})
			a.drainRuntime()
		}
	}
	if len(a.afterFlush) > 0 {
		queued := a.afterFlush
		a.afterFlush = nil
		for _, fn := range queued {
			fn()
		}
		a.drainRuntime()
	}
	return a.failed()
}

var updatable = map[string]bool{"text": true, "border_title": true, "border_subtitle": true, "tooltip": true}

type pendingUpdate struct {
	screen *Screen
	change map[string]any
}

func (a *App) sendChanges() bool {
	var updates []pendingUpdate
	queued := a.refreshes
	a.refreshes = nil
	a.refreshSet = map[*Widget]bool{}
	active := a.Screen()
	for _, w := range queued {
		if !w.mounted || w.lastShallow == nil {
			continue
		}
		screen := w.Screen()
		if screen == nil || screen.dirty {
			continue
		}
		fresh, old := w.shallowNode(), w.lastShallow
		changed := changedFields(old, fresh)
		if len(changed) == 0 {
			continue
		}
		allUpdatable := true
		for _, name := range changed {
			if !updatable[name] {
				allUpdatable = false
			}
		}
		kind := fresh["kind"]
		textOK := !contains(changed, "text") || kind == "label" || kind == "button"
		if allUpdatable && screen == active && textOK {
			for _, name := range changed {
				updates = append(updates, pendingUpdate{screen, map[string]any{
					"property": name, "key": w.key, "value": fresh[name]}})
			}
			w.lastShallow = copyNode(fresh)
		} else {
			screen.dirty = true
		}
	}
	sent := false
	for _, screen := range append([]*Screen(nil), a.stack...) {
		if !screen.dirty {
			continue
		}
		screen.dirty = false
		root := screen.widget().build()
		sent = true
		switch {
		case screen.runtimeName == "":
			screen.runtimeName = fmt.Sprintf("%s-%d", strings.ToLower(screen.widget().typeName()), screen.key)
			var kind any = "screen"
			if modal, ok := screen.holder().(modalScreen); ok {
				kind = map[string]any{"modal": map[string]any{"bounds": modal.modalBounds(a.size.Columns, a.size.Rows)}}
			}
			a.mustCall("push_screen", map[string]any{"name": screen.runtimeName, "screen": kind, "root": root})
			a.registerBindings(&screen.widget().dom, "screen")
		case screen == a.Screen():
			a.mustCall("submit", map[string]any{"root": root})
		default:
			a.mustCall("replace_screen", map[string]any{"name": screen.runtimeName, "root": root})
		}
	}
	var changes []map[string]any
	for _, update := range updates {
		if !update.screen.dirty {
			changes = append(changes, update.change)
		}
	}
	if len(changes) > 0 {
		a.mustCall("update", map[string]any{"changes": changes})
		sent = true
	}
	return sent
}

func contains(values []string, value string) bool {
	for _, item := range values {
		if item == value {
			return true
		}
	}
	return false
}

// changedFields lists the node fields that differ, sorted by name.
func changedFields(old, fresh map[string]any) []string {
	names := map[string]bool{}
	for name := range old {
		names[name] = true
	}
	for name := range fresh {
		names[name] = true
	}
	var changed []string
	for name := range names {
		before, _ := json.Marshal(old[name])
		after, _ := json.Marshal(fresh[name])
		_, hadOld := old[name]
		_, hasNew := fresh[name]
		if hadOld != hasNew || string(before) != string(after) {
			changed = append(changed, name)
		}
	}
	sort.Strings(changed)
	return changed
}

func (a *App) completeMount(w *Widget) {
	if w.mounted || w.app != a {
		return
	}
	w.mounted = true
	if _, isScreen := w.self.(ScreenElement); !isScreen {
		if binder, ok := w.self.(Binder); ok && len(binder.Bindings()) > 0 {
			a.registerBindings(&w.dom, map[string]any{"component": w.key})
		}
	}
	w.initReactives()
	for _, t := range w.pendingTimers {
		a.startTimer(t)
	}
	w.pendingTimers = nil
	if hook, ok := w.self.(mountedHook); ok {
		hook.onMounted()
	}
	if mounter, ok := w.self.(Mounter); ok {
		mounter.OnMount()
	}
	if holder, ok := w.self.(ScreenElement); ok {
		if focus, ok := holder.(AutoFocuser); ok && focus.AutoFocus() != "" {
			if matches := Query[Element](holder, focus.AutoFocus()); len(matches) > 0 {
				matches[0].widget().Focus()
			}
		}
	}
}

// syncStylesheet sends the stylesheet when its source changed.
func (a *App) syncStylesheet() error {
	css := a.stylesheetSource()
	if css == a.stylesheet {
		return nil
	}
	reply, err := a.Call("stylesheet", map[string]any{"css": css})
	if err != nil {
		return err
	}
	previous := a.stylesheet
	a.stylesheet = css
	var result *struct {
		Diagnostic *struct {
			Offset  int    `json:"offset"`
			Message string `json:"message"`
		} `json:"diagnostic"`
	}
	if err := json.Unmarshal(reply, &result); err != nil {
		return err
	}
	if result != nil && result.Diagnostic != nil {
		diagnostic := fmt.Errorf("ui: stylesheet error at byte %d: %s", result.Diagnostic.Offset, result.Diagnostic.Message)
		if previous == "" {
			return diagnostic
		}
		a.Notify(diagnostic.Error(), NotifyTitle("Stylesheet error"), WithSeverity(SeverityError))
	}
	return nil
}

func (a *App) stylesheetSource() string {
	parts := []string{baseCSS}
	parts = append(parts, a.cssParts...)
	if sheet, ok := a.self.(Stylesheet); ok && sheet.CSS() != "" {
		parts = append(parts, sheet.CSS())
	}
	seen := map[reflect.Type]bool{}
	for _, screen := range a.stack {
		holder := screen.holder()
		t := reflect.TypeOf(holder)
		if seen[t] {
			continue
		}
		seen[t] = true
		if sheet, ok := holder.(Stylesheet); ok && sheet.CSS() != "" {
			parts = append(parts, sheet.CSS())
		}
	}
	for index, part := range parts {
		parts[index] = rewriteTypeSelectors(part)
	}
	return strings.Join(parts, "\n")
}

// ─── Focus ─────────────────────────────────────────────────────────────────

func (a *App) requestFocus(w *Widget) {
	a.focusAsked, a.focusWant = true, w
	if a.running && w != nil && w.mounted && len(a.mounts) == 0 && !a.Screen().dirty {
		_ = a.flush()
	}
}

// textConsumer is a focused control that takes printable keys (Input, TextArea).
type textConsumer interface{ consumesText() bool }

// syncTextFocus hides printable app and screen bindings while a text
// control has focus, so typing reaches the control, as Textual does.
func (a *App) syncTextFocus() {
	focused := a.Focused()
	textFocus := false
	if focused != nil {
		if consumer, ok := focused.(textConsumer); ok {
			textFocus = consumer.consumesText()
		}
	}
	if textFocus == a.textFocus {
		return
	}
	a.textFocus = textFocus
	availability := "enabled"
	if textFocus {
		availability = "hidden"
	}
	active := a.Screen()
	kept := a.printable[:0]
	for _, entry := range a.printable {
		if entry.screen == nil || containsScreen(a.stack, entry.screen) {
			kept = append(kept, entry)
		}
	}
	a.printable = kept
	for _, entry := range a.printable {
		if entry.screen == nil || entry.screen == active {
			a.mustCall("set_binding_availability", map[string]any{"scope": entry.scope,
				"shortcut": entry.shortcut, "availability": availability})
		}
	}
}

func containsScreen(stack []*Screen, screen *Screen) bool {
	for _, item := range stack {
		if item == screen {
			return true
		}
	}
	return false
}

// ─── Notifications ─────────────────────────────────────────────────────────

// NotifyOption tunes a notification: NotifyTitle, WithSeverity or
// NotifyTimeout.
type NotifyOption func(*notifyConfig)

type notifyConfig struct {
	title    string
	severity Severity
	timeout  time.Duration
}

// Severity is how a notification is styled.
type Severity string

// The notification severities.
const (
	// SeverityInformation is the default.
	SeverityInformation Severity = "information"
	// SeverityWarning styles a warning.
	SeverityWarning Severity = "warning"
	// SeverityError styles an error.
	SeverityError Severity = "error"
)

// NotifyTitle gives a notification a title.
func NotifyTitle(title string) NotifyOption {
	return func(c *notifyConfig) { c.title = title }
}

// WithSeverity sets the notification's severity (default
// SeverityInformation).
func WithSeverity(severity Severity) NotifyOption {
	return func(c *notifyConfig) { c.severity = severity }
}

// NotifyTimeout sets how long the notification stays.
func NotifyTimeout(timeout time.Duration) NotifyOption {
	return func(c *notifyConfig) { c.timeout = max(time.Millisecond, timeout) }
}

// Notify shows a toast in the lower-right corner.
func (a *App) Notify(message string, options ...NotifyOption) {
	a.mustCall("notify", notifyFields(message, options))
}

func notifyFields(message string, options []NotifyOption) map[string]any {
	config := notifyConfig{severity: SeverityInformation}
	for _, option := range options {
		option(&config)
	}
	if config.severity == "" {
		config.severity = SeverityInformation
	}
	fields := map[string]any{"body": message, "severity": string(config.severity)}
	if config.title != "" {
		fields["title"] = config.title
	}
	if config.timeout > 0 {
		fields["timeout_ms"] = config.timeout.Milliseconds()
	}
	return fields
}

// Bell rings the terminal bell.
func (a *App) Bell() { a.mustCall("bell", nil) }

// SetInterval calls fn every interval on the session clock while the app runs.
func (a *App) SetInterval(interval time.Duration, fn func(), options ...TimerOption) *Timer {
	return a.base.screenBase().SetInterval(interval, fn, options...)
}

// SetTimer calls fn once after delay on the session clock.
func (a *App) SetTimer(delay time.Duration, fn func(), options ...TimerOption) *Timer {
	return a.base.screenBase().SetTimer(delay, fn, options...)
}
