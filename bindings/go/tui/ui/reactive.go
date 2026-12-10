package ui

// Reactive is a value whose changes update the interface. Set validates
// the value, stores it and, when it changed and the owner is mounted (or
// the app running), calls the watchers with the old and new values,
// refreshes the owner's computed values and repaints the owner. A widget
// repaints only its own node, so a label's new text reaches the runtime as
// one keyed update; with Recompose the owner's children are rebuilt from
// Compose instead, keeping the keys of children that match by type and id.
// Watchers also run once with the initial value when the owner mounts,
// unless the reactive was made with NoInit.
//
// Reactive values belong to the UI goroutine: read and set them from
// handlers, watchers, timers and App.Do callbacks.
type Reactive[T any] struct {
	owner     *dom
	value     T
	equal     func(a, b T) bool
	validate  func(T) T
	compute   func() T
	watchers  []func(old, new T)
	recompose bool
	repaint   bool
	init      bool
	always    bool
	seeded    bool
}

// ReactiveOption tunes a reactive value.
type ReactiveOption func(*reactiveConfig)

type reactiveConfig struct {
	recompose, noRepaint, noInit, always bool
}

// Recompose rebuilds the owner's children from Compose on every change.
func Recompose() ReactiveOption { return func(c *reactiveConfig) { c.recompose = true } }

// NoRepaint keeps changes from repainting the owner (Python's var).
func NoRepaint() ReactiveOption { return func(c *reactiveConfig) { c.noRepaint = true } }

// NoInit skips the watcher call with the initial value at mount.
func NoInit() ReactiveOption { return func(c *reactiveConfig) { c.noInit = true } }

// AlwaysUpdate runs watchers and repaints even when the value is unchanged.
func AlwaysUpdate() ReactiveOption { return func(c *reactiveConfig) { c.always = true } }

// NewReactive returns a reactive value owned by owner (an app or a widget).
func NewReactive[T comparable](owner DOMNode, initial T, options ...ReactiveOption) *Reactive[T] {
	return NewReactiveFunc(owner, initial, func(a, b T) bool { return a == b }, options...)
}

// NewVar is NewReactive with NoRepaint: watchers and computed values still
// run, but the owner is not repainted.
func NewVar[T comparable](owner DOMNode, initial T, options ...ReactiveOption) *Reactive[T] {
	return NewReactive(owner, initial, append(options, NoRepaint())...)
}

// NewReactiveFunc is NewReactive for a type that is not comparable with
// ==, such as a slice; equal decides whether a value changed.
func NewReactiveFunc[T any](owner DOMNode, initial T, equal func(a, b T) bool, options ...ReactiveOption) *Reactive[T] {
	config := reactiveConfig{}
	for _, option := range options {
		option(&config)
	}
	r := &Reactive[T]{owner: owner.domNode(), value: initial, equal: equal,
		recompose: config.recompose, repaint: !config.noRepaint, init: !config.noInit, always: config.always}
	r.owner.reactives = append(r.owner.reactives, r)
	return r
}

// ReadOnly is a value that can be read but not set: a *Reactive or a
// *Computed.
type ReadOnly[T any] interface {
	Get() T
}

// Computed is a read-only value computed from reactive values. It has no
// Set, so writing to it is a compile-time error.
type Computed[T any] struct {
	r *Reactive[T]
}

// NewComputed returns a read-only value computed by fn from other reactive
// values of the same owner. It is recomputed after each of their changes,
// and its watchers run when the result differs.
func NewComputed[T comparable](owner DOMNode, fn func() T, options ...ReactiveOption) *Computed[T] {
	var zero T
	r := NewReactive(owner, zero, options...)
	r.compute = fn
	return &Computed[T]{r: r}
}

// Get computes the current value afresh.
func (c *Computed[T]) Get() T { return c.r.Get() }

// Watch adds a watcher called with the old and new values when the
// computed result changes; it returns c.
func (c *Computed[T]) Watch(fn func(old, new T)) *Computed[T] {
	c.r.Watch(fn)
	return c
}

// Get returns the current value.
func (r *Reactive[T]) Get() T {
	if r.compute != nil {
		return r.compute()
	}
	return r.value
}

// Set validates and stores a new value (see Reactive).
func (r *Reactive[T]) Set(value T) {
	if r.validate != nil {
		value = r.validate(value)
	}
	old := r.value
	r.value = value
	if r.always || !r.equal(old, value) {
		r.owner.reactiveChanged(func() { r.notify(old, value) }, r.recompose, r.repaint)
	}
}

// Update sets the value to fn(current).
func (r *Reactive[T]) Update(fn func(T) T) { r.Set(fn(r.Get())) }

// Watch adds a watcher called with the old and new values; it returns r.
func (r *Reactive[T]) Watch(fn func(old, new T)) *Reactive[T] {
	r.watchers = append(r.watchers, fn)
	return r
}

// Validate sets the function every new value passes through; it returns r.
func (r *Reactive[T]) Validate(fn func(T) T) *Reactive[T] {
	r.validate = fn
	r.value = fn(r.value)
	return r
}

func (r *Reactive[T]) notify(old, value T) {
	for _, watcher := range r.watchers {
		watcher(old, value)
	}
}

// reactiveField is what a node needs from each of its reactive values.
type reactiveField interface {
	initAtMount()
	refreshComputed()
}

func (r *Reactive[T]) initAtMount() {
	value := r.Get()
	if r.compute != nil {
		r.value, r.seeded = value, true
	}
	if r.init {
		r.notify(value, value)
	}
}

func (r *Reactive[T]) refreshComputed() {
	if r.compute == nil {
		return
	}
	value := r.compute()
	previous, seeded := r.value, r.seeded
	r.value, r.seeded = value, true
	if seeded && !r.equal(previous, value) {
		r.notify(previous, value)
	}
}
