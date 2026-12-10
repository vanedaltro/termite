// Package tui is an idiomatic Go layer over the Termite scene protocol.
//
// It builds on the low-level termite package: functional options open the
// session, a declarative node builder describes the scene with string ids,
// Run owns the event loop until its context is cancelled or the app quits,
// and typed events arrive on a channel. Post and Wake are safe from any
// goroutine.
//
//	app, err := tui.Open(tui.WithBinding("q", "quit", "Quit"))
//	if err != nil { ... }
//	defer app.Close()
//	app.Mount(tui.Column(tui.Label("0").ID("value"), tui.Button("+").ID("inc")))
//	go func() { errc <- app.Run(ctx) }()
//	for event := range app.Events() {
//		if pressed, ok := event.(tui.ButtonPressed); ok && pressed.ID == "inc" {
//			count++
//			app.SetText("value", strconv.Itoa(count))
//		}
//	}
//
// The low-level termite.Session stays available through App.Session. For
// widget types, reactive state, bubbling messages and screens, use the ui
// subpackage, which builds on this one.
package tui

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"sort"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	termite "github.com/vanedaltro/termite/bindings/go"
)

// Errors that App methods return.
var (
	// ErrClosed reports a call on a closed App.
	ErrClosed = errors.New("tui: the app is closed")
	// ErrRunning reports a Step while Run owns the event loop.
	ErrRunning = errors.New("tui: Run owns the event loop")
	// ErrAlreadyRan reports a second Run; the Events channel closes when Run returns.
	ErrAlreadyRan = errors.New("tui: Run was already called on this app")
	// ErrUnknownID reports an id that is not in the mounted tree.
	ErrUnknownID = errors.New("tui: no mounted node has this id")
)

// MinABIMinor is the oldest ABI 1 minor the tui and ui packages work with
// (ABI 1.148 added the timer continue control). Open fails with an
// *ABIMismatchError when the loaded library is older.
const MinABIMinor = 148

// ABIMismatchError reports a loaded library whose ABI major is not 1 or
// whose minor is below MinABIMinor. It unwraps to termite.ErrUnsupported,
// so errors.Is(err, termite.ErrUnsupported) holds.
type ABIMismatchError struct {
	// Major and Minor are the loaded library's ABI version.
	Major, Minor uint32
}

// Error describes the mismatch.
func (e *ABIMismatchError) Error() string {
	return fmt.Sprintf("tui: the Termite library has ABI %d.%d; this package needs ABI 1.%d or a later 1.x",
		e.Major, e.Minor, MinABIMinor)
}

// Unwrap returns termite.ErrUnsupported.
func (e *ABIMismatchError) Unwrap() error { return termite.ErrUnsupported }

// checkABI reports an *ABIMismatchError unless version (major in the upper
// 16 bits) is ABI 1.MinABIMinor or a later 1.x.
func checkABI(version uint32) error {
	major, minor := version>>16, version&0xFFFF
	if major != 1 || minor < MinABIMinor {
		return &ABIMismatchError{Major: major, Minor: minor}
	}
	return nil
}

// bindingBase is the first action id of key bindings; node keys stay below it.
const bindingBase = uint64(1) << 40

// postBase is the first tag App.Post uses, above tags raw wakers typically use.
const postBase = uint64(1) << 56

// maxPollWait bounds one blocking poll so deadlines are re-read regularly.
const maxPollWait = time.Second

// App is an open Termite session with an event loop, a mounted scene and an
// event channel. Its methods are safe for concurrent use; while Run is
// active, calls from other goroutines are handed to the loop goroutine,
// which wakes to serve them.
type App struct {
	session *termite.Session
	waker   *termite.Waker
	cfg     config
	events  chan Event
	quit    atomic.Bool
	nextTag atomic.Uint64
	posts   sync.Map // tag -> posted Go value

	// direct is read-locked by calls that run without a loop and locked by
	// Run while it installs the loop.
	direct sync.RWMutex

	mu      sync.Mutex
	keys    *keyAllocator
	nodes   map[uint64]mounted
	ids     map[string]uint64
	actions map[uint64]string
	loop    *loopState
	ran     bool
	closed  bool
}

type loopState struct {
	requests chan func()
	done     chan struct{}
}

// Open starts a session configured by options, enables cross-goroutine
// wakeups, registers the theme tokens, bindings and stylesheet, and returns
// the app. Call Close to release it. A library older than ABI
// 1.MinABIMinor fails with an *ABIMismatchError before a session opens.
func Open(options ...Option) (*App, error) {
	if err := checkABI(termite.ABIVersion()); err != nil {
		return nil, err
	}
	cfg := defaultConfig()
	for _, option := range options {
		if err := option(&cfg); err != nil {
			return nil, err
		}
	}
	var session *termite.Session
	var err error
	if cfg.accessibility != nil {
		if cfg.optionsDoc, err = accessibleDocument(cfg); err != nil {
			return nil, err
		}
	}
	if cfg.optionsDoc != nil {
		session, err = termite.OpenWithOptions(cfg.optionsDoc)
		cfg.headless = documentIsHeadless(cfg.optionsDoc)
	} else {
		session, err = termite.Open(cfg.headless, cfg.columns, cfg.rows)
	}
	if err != nil {
		return nil, err
	}
	app := &App{
		session: session,
		cfg:     cfg,
		events:  make(chan Event, cfg.eventBuffer),
		keys:    newKeyAllocator(),
		nodes:   map[uint64]mounted{},
		ids:     map[string]uint64{},
		actions: map[uint64]string{},
	}
	app.nextTag.Store(postBase)
	if err := app.setup(); err != nil {
		session.Close()
		return nil, err
	}
	return app, nil
}

func (app *App) setup() error {
	waker, err := app.session.Waker()
	if err != nil {
		return err
	}
	app.waker = waker
	if app.cfg.theme != "" {
		if _, err := app.call("switch_theme", map[string]any{"name": app.cfg.theme}); err != nil {
			return err
		}
	}
	// The default tokens are fallbacks (ABI 1.137): a theme selected later
	// replaces every one of them. WithToken colors are explicit overrides.
	tokens := map[string]uint32{}
	fallback := map[string]bool{}
	if app.cfg.theme == "" {
		for name, color := range defaultTokens {
			tokens[name] = color
			fallback[name] = true
		}
	}
	for name, color := range app.cfg.tokens {
		tokens[name] = color
		fallback[name] = false
	}
	names := make([]string, 0, len(tokens))
	for name := range tokens {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		request := map[string]any{"name": name, "color": 0x01000000 | tokens[name]}
		if fallback[name] {
			request["fallback"] = true
		}
		if _, err := app.call("token", request); err != nil {
			return err
		}
	}
	if app.cfg.title != "" {
		if _, err := app.call("set_title", map[string]any{"title": app.cfg.title}); err != nil {
			return err
		}
	}
	for index, entry := range app.cfg.bindings {
		shortcut, _ := parseKey(entry.key)
		action := bindingBase + uint64(index)
		app.actions[action] = entry.action
		if _, err := app.call("register_binding", map[string]any{"scope": "global",
			"binding": map[string]any{"shortcut": shortcut, "action": action, "label": entry.label}}); err != nil {
			return err
		}
	}
	return app.setStylesheet(BaseStylesheet + strings.Join(app.cfg.stylesheets, "\n"))
}

// accessibleDocument returns the transport options document that opens
// the configured session with its accessibility options: the given one
// with them added, or the session termite.Open would open (the in-memory
// headless viewport with every input report, or the full-screen terminal).
func accessibleDocument(cfg config) ([]byte, error) {
	var document map[string]any
	switch {
	case cfg.optionsDoc != nil:
		if err := json.Unmarshal(cfg.optionsDoc, &document); err != nil {
			return nil, fmt.Errorf("tui: transport options: %w", err)
		}
	case cfg.headless:
		document = map[string]any{"version": 1, "options": map[string]any{
			"backend":  "memory",
			"viewport": map[string]any{"kind": "headless", "columns": cfg.columns, "rows": cfg.rows},
			"input":    map[string]any{"mouse": true, "paste": true, "focus": true, "key_phases": true},
		}}
	default:
		document = map[string]any{"version": 1, "options": map[string]any{
			"backend": "crossterm", "viewport": map[string]any{"kind": "fullscreen"},
		}}
	}
	options, ok := document["options"].(map[string]any)
	if !ok {
		return nil, fmt.Errorf("tui: transport options lack an options object")
	}
	accessibility, _ := options["accessibility"].(map[string]any)
	if accessibility == nil {
		accessibility = map[string]any{}
	}
	for name, value := range cfg.accessibility {
		accessibility[name] = value
	}
	options["accessibility"] = accessibility
	return json.Marshal(document)
}

// documentIsHeadless reports whether a transport options document opens
// the in-memory backend's headless viewport.
func documentIsHeadless(document []byte) bool {
	var parsed struct {
		Options struct {
			Viewport struct {
				Kind string `json:"kind"`
			} `json:"viewport"`
		} `json:"options"`
	}
	return json.Unmarshal(document, &parsed) == nil && parsed.Options.Viewport.Kind == "headless"
}

// call sends one protocol request on the calling goroutine.
func (app *App) call(op string, fields map[string]any) (json.RawMessage, error) {
	request := map[string]any{"op": op}
	for name, value := range fields {
		request[name] = value
	}
	data, err := json.Marshal(request)
	if err != nil {
		return nil, err
	}
	reply, err := app.session.Runtime(data)
	if err != nil {
		return nil, fmt.Errorf("tui: %s: %w", op, err)
	}
	return reply, nil
}

// do runs fn on the loop goroutine while Run is active, or directly otherwise.
func (app *App) do(fn func() error) error {
	app.mu.Lock()
	if app.closed {
		app.mu.Unlock()
		return ErrClosed
	}
	app.mu.Unlock()
	// Without a loop, run on this goroutine. The read lock keeps Run from
	// starting (and blocking in a poll) underneath the call.
	app.direct.RLock()
	app.mu.Lock()
	loop := app.loop
	app.mu.Unlock()
	if loop == nil {
		defer app.direct.RUnlock()
		return fn()
	}
	app.direct.RUnlock()
	result := make(chan error, 1)
	select {
	case loop.requests <- func() { result <- fn() }:
	case <-loop.done:
		return fn()
	}
	// Queue first, then wake: a wake that lands before the loop polls is kept.
	_ = app.waker.Wake()
	select {
	case err := <-result:
		return err
	case <-loop.done:
		select {
		case err := <-result:
			return err
		default:
			return fn()
		}
	}
}

// Session returns the underlying low-level session. While Run is active,
// its calls wait for the loop's current poll to return.
func (app *App) Session() *termite.Session { return app.session }

// Headless reports whether the session has no terminal.
func (app *App) Headless() bool { return app.cfg.headless }

// Call sends any scene-protocol request ({"op": op, ...fields}) and returns
// its raw JSON reply. It is safe from any goroutine.
func (app *App) Call(op string, fields map[string]any) (json.RawMessage, error) {
	var reply json.RawMessage
	err := app.do(func() error {
		var err error
		reply, err = app.call(op, fields)
		return err
	})
	return reply, err
}

// Mount submits root as the whole scene. Ids keep their integer keys
// across mounts, so the runtime keeps the state of nodes that stay.
func (app *App) Mount(root Node) error {
	return app.do(func() error {
		app.mu.Lock()
		tree, nodes, ids, err := app.keys.resolve(root)
		app.mu.Unlock()
		if err != nil {
			return err
		}
		if _, err := app.call("submit", map[string]any{"root": tree}); err != nil {
			return err
		}
		app.mu.Lock()
		app.nodes, app.ids = nodes, ids
		app.mu.Unlock()
		return nil
	})
}

// Key reports the protocol key of a mounted id.
func (app *App) Key(id string) (uint64, bool) {
	app.mu.Lock()
	defer app.mu.Unlock()
	key, ok := app.ids[id]
	return key, ok
}

func (app *App) key(id string) (uint64, error) {
	if key, ok := app.Key(id); ok {
		return key, nil
	}
	return 0, fmt.Errorf("%w: %q", ErrUnknownID, id)
}

// SetStylesheet replaces the user stylesheet (BaseStylesheet stays first).
// A parse error is returned with its byte offset and keeps the old rules.
func (app *App) SetStylesheet(css string) error {
	return app.do(func() error { return app.setStylesheet(BaseStylesheet + css) })
}

func (app *App) setStylesheet(css string) error {
	reply, err := app.call("stylesheet", map[string]any{"css": css})
	if err != nil {
		return err
	}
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
		return fmt.Errorf("tui: stylesheet error at byte %d: %s", result.Diagnostic.Offset, result.Diagnostic.Message)
	}
	return nil
}

// Change is one keyed property update for App.Update.
type Change struct {
	ID       string
	Property string
	Value    any
}

// SetText changes the text of a label or button.
func SetText(id, text string) Change { return Change{id, "text", text} }

// SetTooltip changes a node's tooltip.
func SetTooltip(id, text string) Change { return Change{id, "tooltip", text} }

// SetBorderTitle changes a node's border title.
func SetBorderTitle(id, text string) Change { return Change{id, "border_title", text} }

// Update applies keyed property changes in one request, repainting only
// the changed nodes instead of resubmitting the scene.
func (app *App) Update(changes ...Change) error {
	if len(changes) == 0 {
		return nil
	}
	return app.do(func() error {
		encoded := make([]map[string]any, len(changes))
		for index, change := range changes {
			key, err := app.key(change.ID)
			if err != nil {
				return err
			}
			encoded[index] = map[string]any{"property": change.Property, "key": key, "value": change.Value}
		}
		_, err := app.call("update", map[string]any{"changes": encoded})
		return err
	})
}

// SetText changes the text of the label or button with this id.
func (app *App) SetText(id, text string) error { return app.Update(SetText(id, text)) }

// AppendPoints pushes points onto a mounted chart's dataset, given by
// index (int) or legend name (string), without resubmitting the scene.
func (app *App) AppendPoints(id string, dataset any, points ...Point) error {
	switch dataset.(type) {
	case int, string:
	default:
		return fmt.Errorf("tui: dataset %v must be an index or a name", dataset)
	}
	if points == nil {
		points = []Point{}
	}
	return app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		_, err = app.call("append_chart_points", map[string]any{"key": key, "dataset": dataset, "points": points})
		return err
	})
}

// SetBigText changes the text of a BigText node.
func (app *App) SetBigText(id, text string) error {
	return app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		_, err = app.call("set_big_text", map[string]any{"key": key, "text": text})
		return err
	})
}

// Focus moves keyboard focus to the node with this id.
func (app *App) Focus(id string) error {
	return app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		_, err = app.call("focus", map[string]any{"key": key})
		return err
	})
}

// Value reads the current text of an Input or TextArea.
func (app *App) Value(id string) (string, error) {
	var value string
	err := app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		value, err = app.widgetValue(key)
		return err
	})
	return value, err
}

func (app *App) widgetValue(key uint64) (string, error) {
	reply, err := app.call("widget_state", map[string]any{"key": key})
	if err != nil {
		return "", err
	}
	var state struct {
		Value string `json:"value"`
	}
	err = json.Unmarshal(reply, &state)
	return state.Value, err
}

// SnapshotText returns the current frame as snapshot text, the format the
// termitetest package stores.
func (app *App) SnapshotText() (string, error) {
	reply, err := app.Call("snapshot_text", nil)
	if err != nil {
		return "", err
	}
	var snapshot struct {
		Text string `json:"text"`
	}
	err = json.Unmarshal(reply, &snapshot)
	return snapshot.Text, err
}

// Inject queues one input on a headless session, such as
// {"kind":"key","key":"enter","phase":"press"}. While Run is active the
// loop delivers its events; otherwise call Step.
func (app *App) Inject(input map[string]any) error {
	return app.do(func() error {
		reply, err := app.call("inject_interaction", map[string]any{"input": input})
		if err != nil {
			return err
		}
		var result struct {
			Accepted bool `json:"accepted"`
		}
		if err := json.Unmarshal(reply, &result); err != nil {
			return err
		}
		if !result.Accepted {
			return fmt.Errorf("tui: the session did not accept input %v", input)
		}
		return nil
	})
}

// Post sends a Go value to the app from any goroutine. Run delivers it as
// Posted with the same value; posts from one goroutine arrive in order.
// It never blocks on the event loop.
func (app *App) Post(message any) error {
	app.mu.Lock()
	closed := app.closed
	app.mu.Unlock()
	if closed {
		return ErrClosed
	}
	tag := app.nextTag.Add(1)
	app.posts.Store(tag, message)
	if err := app.waker.Post(tag, nil); err != nil {
		app.posts.Delete(tag)
		return err
	}
	return nil
}

// Wake makes a waiting Run poll return at once. It is safe from any goroutine.
func (app *App) Wake() error { return app.waker.Wake() }

// Quit asks Run to deliver Quit and return nil. It is safe from any goroutine.
func (app *App) Quit() {
	app.quit.Store(true)
	_ = app.waker.Wake()
}

// Events returns the channel Run delivers events on. It is closed when Run
// returns.
func (app *App) Events() <-chan Event { return app.events }

// Run owns the event loop until ctx is cancelled (returning ctx.Err()),
// the app quits (returning nil after delivering Quit) or a call fails.
// Events go to the Events channel, which Run closes on return. Run may be
// called once per App.
func (app *App) Run(ctx context.Context) error {
	app.direct.Lock()
	app.mu.Lock()
	switch {
	case app.closed:
		app.mu.Unlock()
		app.direct.Unlock()
		return ErrClosed
	case app.ran:
		app.mu.Unlock()
		app.direct.Unlock()
		return ErrAlreadyRan
	}
	app.ran = true
	loop := &loopState{requests: make(chan func(), 64), done: make(chan struct{})}
	app.loop = loop
	app.mu.Unlock()
	app.direct.Unlock()

	stop := context.AfterFunc(ctx, func() { _ = app.waker.Wake() })
	defer func() {
		stop()
		app.mu.Lock()
		app.loop = nil
		app.mu.Unlock()
		close(loop.done)
		close(app.events)
	}()

	clock := time.Now()
	if !app.cfg.headless {
		if err := app.session.Draw(); err != nil {
			return err
		}
	}
	for {
		app.serve(loop)
		if err := ctx.Err(); err != nil {
			return err
		}
		if app.quit.Load() {
			app.deliver(ctx, loop, Quit{})
			return nil
		}
		events, err := app.step(app.pollWait())
		if err != nil {
			return err
		}
		if app.cfg.headless && app.cfg.realTimeClock {
			if elapsed := time.Since(clock).Milliseconds(); elapsed > 0 {
				clock = clock.Add(time.Duration(elapsed) * time.Millisecond)
				if _, err := app.call("advance_clock", map[string]any{"millis": elapsed}); err != nil {
					return err
				}
			}
		}
		for _, event := range events {
			if !app.deliver(ctx, loop, event) {
				return ctx.Err()
			}
			if _, quit := event.(Quit); quit {
				return nil
			}
		}
		if !app.cfg.headless {
			if err := app.session.Draw(); err != nil {
				return err
			}
		}
	}
}

// serve runs every queued request without waiting.
func (app *App) serve(loop *loopState) {
	for {
		select {
		case request := <-loop.requests:
			request()
		default:
			return
		}
	}
}

// deliver sends one event, serving requests while the consumer is busy.
func (app *App) deliver(ctx context.Context, loop *loopState, event Event) bool {
	for {
		select {
		case app.events <- event:
			return true
		case request := <-loop.requests:
			request()
		case <-ctx.Done():
			return false
		}
	}
}

// pollWait is how long the loop may block: until the next deadline, at most maxPollWait.
func (app *App) pollWait() time.Duration {
	wait, ok, err := app.session.NextDeadline()
	if err != nil || !ok || wait > maxPollWait {
		return maxPollWait
	}
	return wait
}

// Step handles pending input once, waiting at most timeout for it, and
// returns the resulting events. Use it to drive an app without Run, as
// tuitest.Pilot does; it fails with ErrRunning while Run is active.
func (app *App) Step(timeout time.Duration) ([]Event, error) {
	app.direct.RLock()
	defer app.direct.RUnlock()
	app.mu.Lock()
	running, closed := app.loop != nil, app.closed
	app.mu.Unlock()
	if closed {
		return nil, ErrClosed
	}
	if running {
		return nil, ErrRunning
	}
	if app.quit.Swap(false) {
		return []Event{Quit{}}, nil
	}
	return app.step(timeout)
}

// step polls one routed input and drains the widget, posted and runtime queues.
func (app *App) step(timeout time.Duration) ([]Event, error) {
	var events []Event
	reply, err := app.call("poll_interaction", map[string]any{"timeout_ms": timeout.Milliseconds()})
	if err != nil {
		return nil, err
	}
	var interaction *routed
	if err := json.Unmarshal(reply, &interaction); err != nil {
		return nil, err
	}
	if interaction != nil {
		events = append(events, app.translateRouted(interaction)...)
	}
	for {
		reply, err := app.call("poll_widget", nil)
		if err != nil {
			return nil, err
		}
		var widget *struct {
			Key     uint64          `json:"key"`
			Outcome json.RawMessage `json:"outcome"`
		}
		if err := json.Unmarshal(reply, &widget); err != nil {
			return nil, err
		}
		if widget == nil {
			break
		}
		event, err := app.translateWidget(widget.Key, widget.Outcome)
		if err != nil {
			return nil, err
		}
		events = append(events, event)
	}
	for {
		posted, err := app.session.PollPosted()
		if err != nil {
			return nil, err
		}
		if posted == nil {
			break
		}
		event := Posted{Tag: posted.Tag, Payload: posted.Payload}
		if value, ok := app.posts.LoadAndDelete(posted.Tag); ok {
			event.Value = value
		}
		events = append(events, event)
	}
	for {
		reply, err := app.call("poll_runtime", nil)
		if err != nil {
			return nil, err
		}
		if string(reply) == "null" || len(reply) == 0 {
			break
		}
		events = append(events, RuntimeEvent{Raw: append(json.RawMessage(nil), reply...)})
	}
	if app.quit.Swap(false) {
		events = append(events, Quit{})
	}
	return events, nil
}

func (app *App) node(key uint64) (mounted, bool) {
	app.mu.Lock()
	defer app.mu.Unlock()
	node, ok := app.nodes[key]
	return node, ok
}

func (app *App) translateRouted(interaction *routed) []Event {
	var events []Event
	input := interaction.Input
	if input.Kind == "resize" {
		events = append(events, Resize{Columns: input.Columns, Rows: input.Rows})
	}
	switch interaction.Outcome.Kind {
	case "action":
		action := interaction.Outcome.Action
		app.mu.Lock()
		name, isBinding := app.actions[action]
		node, isNode := app.nodes[action]
		app.mu.Unlock()
		switch {
		case isBinding && name == "quit":
			events = append(events, Quit{})
		case isBinding:
			events = append(events, Action{Name: name})
		case isNode && node.kind == "button":
			events = append(events, ButtonPressed{ID: node.id, Key: action})
		default:
			events = append(events, Action{Code: action})
		}
	case "quit":
		events = append(events, Quit{})
	default:
		if input.Kind == "key" && input.Phase != "release" {
			event := KeyPressed{Key: keyName(input.Key), Modifiers: Modifiers{
				Shift: input.Modifiers.Shift, Control: input.Modifiers.Control,
				Alt: input.Modifiers.Alt, Super: input.Modifiers.SuperKey}}
			if interaction.Target != nil {
				if node, ok := app.node(*interaction.Target); ok {
					event.Target = node.id
				}
			}
			events = append(events, event)
		}
	}
	return events
}

func (app *App) translateWidget(key uint64, raw json.RawMessage) (Event, error) {
	node, _ := app.node(key)
	var outcome struct {
		Kind      string          `json:"kind"`
		Event     json.RawMessage `json:"event"`
		Selected  []uint64        `json:"selected"`
		Activated bool            `json:"activated"`
		Position  struct {
			Row    int `json:"row"`
			Column int `json:"column"`
		} `json:"position"`
		Cursor json.RawMessage `json:"cursor"`
	}
	if err := json.Unmarshal(raw, &outcome); err != nil {
		return nil, err
	}
	switch outcome.Kind {
	case "edit":
		var name string
		if json.Unmarshal(outcome.Event, &name) == nil && name == "changed" {
			value, err := app.widgetValue(key)
			if err != nil {
				return nil, err
			}
			return InputChanged{ID: node.id, Key: key, Value: value}, nil
		}
		var submitted struct {
			Submitted *string `json:"submitted"`
		}
		if json.Unmarshal(outcome.Event, &submitted) == nil && submitted.Submitted != nil {
			return InputSubmitted{ID: node.id, Key: key, Value: *submitted.Submitted}, nil
		}
	case "chosen":
		selected := outcome.Selected
		if selected == nil {
			selected = []uint64{}
		}
		return Toggled{ID: node.id, Key: key, Selected: selected}, nil
	case "table_selected":
		return TableRowSelected{ID: node.id, Key: key, Row: outcome.Position.Row - 1,
			Column: outcome.Position.Column - 1, Activated: outcome.Activated}, nil
	case "chart_cursor":
		var cursor json.RawMessage
		if len(outcome.Cursor) > 0 && string(outcome.Cursor) != "null" {
			cursor = append(json.RawMessage(nil), outcome.Cursor...)
		}
		return ChartCursorMoved{ID: node.id, Key: key, Cursor: cursor}, nil
	}
	return WidgetEvent{ID: node.id, Key: key, Kind: outcome.Kind, Outcome: append(json.RawMessage(nil), raw...)}, nil
}

// Close ends a running Run (as Quit does), waits for it and releases the
// session. Calling it again does nothing.
func (app *App) Close() error {
	app.mu.Lock()
	if app.closed {
		app.mu.Unlock()
		return nil
	}
	loop := app.loop
	app.mu.Unlock()
	if loop != nil {
		app.Quit()
		// Run delivers Quit unless the consumer stopped reading; drain so it
		// cannot block, then wait for the loop to finish.
	drain:
		for {
			select {
			case <-loop.done:
				break drain
			case <-app.events:
			}
		}
	}
	app.mu.Lock()
	app.closed = true
	app.mu.Unlock()
	return app.session.Close()
}
