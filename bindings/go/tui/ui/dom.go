package ui

// DOMNode is what apps, screens and widgets share: reactive state, message
// handlers, bindings, actions and workers. *App and every Element satisfy
// it, and so does any struct that embeds one of them.
type DOMNode interface {
	domNode() *dom
}

// dom is the state behind DOMNode.
type dom struct {
	// self is the outermost value: the user's type when it embeds a widget
	// or App, so its optional hooks (Compose, Handlers, ...) are found.
	self      any
	app       *App
	elem      *Widget // nil for the app
	reactives []reactiveField
	listeners []Handler
	handlers  []Handler
	cached    bool
}

func (d *dom) domNode() *dom { return d }

// Component composes child widgets. Apps, screens and widgets of your own
// implement it.
type Component interface {
	Compose(c *Composer)
}

// HandlerProvider lists a node's message handlers (see On).
type HandlerProvider interface {
	Handlers() []Handler
}

// Binder lists a node's key bindings. App and screen bindings are global
// while they are active; widget bindings apply while the widget or a
// descendant has focus.
type Binder interface {
	Bindings() []Binding
}

// ActionProvider maps action names to functions for bindings, buttons and
// RunAction. Arguments come from the action string: "set(3, 'x')".
type ActionProvider interface {
	Actions() Actions
}

// Actions maps action names to their functions.
type Actions map[string]func(args ...any)

// Mounter is called once the node is in the runtime's tree.
type Mounter interface {
	OnMount()
}

// Unmounter is called when the node leaves the tree (or the app exits).
type Unmounter interface {
	OnUnmount()
}

// Stylesheet gives an app or a screen Termite stylesheet rules. Type
// selectors that name widget types (Button, Stopwatch) match those widgets.
type Stylesheet interface {
	CSS() string
}

// DefaultStylesheet gives a widget type of your own default rules, added
// once when the first widget of the type mounts.
type DefaultStylesheet interface {
	DefaultCSS() string
}

// Renderer is a widget without children that draws one line of text; its
// node is a label whose text is Render(). Reactive changes repaint it.
type Renderer interface {
	Render() string
}

func (d *dom) ready() bool {
	if d.elem != nil {
		return d.elem.mounted
	}
	return d.app != nil && d.app.running
}

// allHandlers returns Handlers() followed by Listen handlers.
func (d *dom) allHandlers() []Handler {
	if !d.cached {
		d.cached = true
		d.handlers = nil
		if provider, ok := d.self.(HandlerProvider); ok {
			d.handlers = append(d.handlers, provider.Handlers()...)
		}
	}
	if len(d.listeners) == 0 {
		return d.handlers
	}
	return append(append([]Handler(nil), d.handlers...), d.listeners...)
}

// Listen adds message handlers to this node, after those its Handlers
// method returns.
func (d *dom) Listen(handlers ...Handler) {
	d.listeners = append(d.listeners, handlers...)
}

// messageParent is where messages bubble next: the parent widget, then the app.
func (d *dom) messageParent() *dom {
	if d.elem == nil {
		return nil
	}
	if d.elem.parent != nil {
		return &d.elem.parent.dom
	}
	if d.app != nil {
		return &d.app.dom
	}
	return nil
}

// PostMessage queues a message. It is handled by this node, then by each
// ancestor in turn, after the current handler returns. Call it on the UI
// goroutine; from another goroutine use App.Do or Worker.Post. It reports
// false when the node is not attached to a running app.
func (d *dom) PostMessage(message Message) bool {
	if d.app == nil {
		return false
	}
	base := message.message()
	if base.control == nil && d.elem != nil {
		base.control, _ = d.self.(Element)
	}
	d.app.queueMessage(message, d)
	return true
}

// RunAction runs an action string such as "increment", "app.quit" or
// "set(3)" from this node, looking the action up here and in each ancestor.
func (d *dom) RunAction(action string) error {
	if d.app == nil {
		return ErrNotRunning
	}
	return d.app.runAction(action, d)
}

// reactiveChanged runs the watchers and computed values of one change and
// repaints or recomposes the node.
func (d *dom) reactiveChanged(watch func(), recompose, repaint bool) {
	if !d.ready() {
		return
	}
	watch()
	for _, field := range d.reactives {
		field.refreshComputed()
	}
	if d.elem == nil {
		return
	}
	if recompose {
		d.elem.Recompose()
	} else if repaint {
		d.elem.Refresh()
	}
}

func (d *dom) initReactives() {
	for _, field := range d.reactives {
		field.initAtMount()
	}
}
