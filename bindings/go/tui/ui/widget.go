package ui

import (
	"errors"
	"fmt"
	"math"
	"reflect"
	"regexp"
	"strings"
	"sync"
	"time"
	"unicode"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// Errors that queries and app calls return.
var (
	// ErrNoMatches reports a query that found no widget.
	ErrNoMatches = errors.New("ui: no widget matches")
	// ErrWrongType reports a query whose first match has another type.
	ErrWrongType = errors.New("ui: the matching widget has another type")
	// ErrNotRunning reports a call that needs a running app.
	ErrNotRunning = errors.New("ui: the app is not running")
	// ErrOnUIGoroutine reports a blocking call made on the UI goroutine,
	// where it could never finish.
	ErrOnUIGoroutine = errors.New("ui: this call blocks until the UI goroutine handles it, so it must come from another goroutine (a worker)")
)

// hiddenClass hides a widget with display: none (see SetDisplay).
const hiddenClass = "-display-none"

var identifierPattern = regexp.MustCompile(`^-?[A-Za-z_][A-Za-z0-9_-]*$`)

// Element is a widget: anything built from a Widget. Built-in widgets
// (*Label, *Button, ...) and your own types that embed one are Elements.
type Element interface {
	DOMNode
	widget() *Widget
}

// Widget is the base of every element: its place in the tree, its id and
// classes, and its rendering state. Embed *Widget (from NewWidget) in a
// type of your own to build a widget from others with Compose, or to draw a
// line of text with Render.
type Widget struct {
	dom
	name           string
	id             string
	classes        []string
	children       []*Widget
	parent         *Widget
	key            uint64
	mounted        bool
	composed       bool
	previous       *Widget
	lastShallow    map[string]any
	pendingTimers  []*Timer
	disabled       bool
	borderTitle    *string
	borderSubtitle *string
	tooltip        *string
	accessible     tui.Accessibility
}

func (w *Widget) widget() *Widget { return w }

// Option configures a widget at construction.
type Option func(*Widget)

// ID gives the widget a string id, used by selectors ("#save"), the
// stylesheet and tests. It panics unless the id is letters, digits, '-'
// and '_', not starting with a digit.
func ID(id string) Option {
	checkIdentifier(id, "id")
	return func(w *Widget) { w.id = id }
}

// Classes adds space-separated stylesheet classes.
func Classes(names string) Option {
	fields := strings.Fields(names)
	for _, name := range fields {
		checkIdentifier(name, "class")
	}
	return func(w *Widget) {
		for _, name := range fields {
			w.addClassName(name)
		}
	}
}

// Name sets the widget's free-form name.
func Name(name string) Option { return func(w *Widget) { w.name = name } }

// Disabled starts the widget disabled.
func Disabled() Option { return func(w *Widget) { w.disabled = true } }

// BorderTitle sets the caption drawn in the widget's top border.
func BorderTitle(text string) Option { return func(w *Widget) { w.borderTitle = &text } }

// BorderSubtitle sets the caption drawn in the widget's bottom border.
func BorderSubtitle(text string) Option { return func(w *Widget) { w.borderSubtitle = &text } }

// Tooltip sets the widget's hover tooltip.
func Tooltip(text string) Option { return func(w *Widget) { w.tooltip = &text } }

// Children adds child widgets, as Python's Vertical(child, child) does.
func Children(children ...Element) Option {
	return func(w *Widget) {
		for _, child := range children {
			w.addChild(adopt(child))
		}
	}
}

func checkIdentifier(value, what string) {
	if !identifierPattern.MatchString(value) {
		panic(fmt.Sprintf("ui: %s %q must be letters, digits, '-' or '_', not starting with a digit", what, value))
	}
}

// NewWidget returns a plain widget for a type of your own to embed:
//
//	type Meter struct {
//		*ui.Widget
//		Level *ui.Reactive[int]
//	}
//	m := &Meter{Widget: ui.NewWidget(ui.ID("meter"))}
func NewWidget(options ...Option) *Widget {
	w := &Widget{}
	w.init(w, options)
	return w
}

func (w *Widget) init(self Element, options []Option) {
	w.self = self
	w.elem = w
	for _, option := range options {
		option(w)
	}
}

// adopt records the outermost value of an element entering the tree.
func adopt(element Element) *Widget {
	w := element.widget()
	w.self = element
	w.dom.elem = w
	return w
}

// Element returns the outermost value of the widget: your type when it
// embeds this widget.
func (w *Widget) Element() Element {
	if element, ok := w.self.(Element); ok {
		return element
	}
	return w
}

// ID reports the widget's id, or "".
func (w *Widget) ID() string { return w.id }

// WidgetName reports the name set with Name.
func (w *Widget) WidgetName() string { return w.name }

// Key reports the widget's protocol key, 0 until it is mounted.
func (w *Widget) Key() uint64 { return w.key }

// Parent reports the parent widget, or nil.
func (w *Widget) Parent() Element {
	if w.parent == nil {
		return nil
	}
	return w.parent.Element()
}

// Children reports the child widgets.
func (w *Widget) Children() []Element {
	out := make([]Element, len(w.children))
	for index, child := range w.children {
		out[index] = child.Element()
	}
	return out
}

// App reports the app the widget is mounted in, or nil.
func (w *Widget) App() *App { return w.app }

// IsMounted reports whether the widget is in the runtime's tree.
func (w *Widget) IsMounted() bool { return w.mounted }

// Screen reports the screen the widget is on, or nil.
func (w *Widget) Screen() *Screen {
	for node := w; node != nil; node = node.parent {
		if holder, ok := node.self.(ScreenElement); ok {
			return holder.screenBase()
		}
	}
	return nil
}

func (w *Widget) screenOrNil() *Screen { return w.Screen() }

func (w *Widget) addChild(child *Widget) {
	if adder, ok := w.self.(childAdder); ok {
		child = adder.wrapChild(child)
	}
	if child.parent != nil && child.parent != w {
		panic(fmt.Sprintf("ui: %v already has a parent", child))
	}
	child.parent = w
	w.children = append(w.children, child)
}

// childAdder lets a container wrap the children it receives (TabbedContent).
type childAdder interface {
	wrapChild(child *Widget) *Widget
}

// String describes the widget for debugging, such as <Button id="ok">.
func (w *Widget) String() string {
	var details strings.Builder
	if w.id != "" {
		fmt.Fprintf(&details, " id=%q", w.id)
	}
	if len(w.classes) > 0 {
		fmt.Fprintf(&details, " classes=%q", strings.Join(w.classes, " "))
	}
	return fmt.Sprintf("<%s%s>", w.typeName(), details.String())
}

func (w *Widget) typeName() string {
	if names := w.typeClasses(); len(names) > 0 {
		return names[0]
	}
	return "Widget"
}

// walk calls fn for every descendant, depth first in tree order.
func (w *Widget) walk(fn func(*Widget) bool) bool {
	for _, child := range w.children {
		if !fn(child) || !child.walk(fn) {
			return false
		}
	}
	return true
}

// ─── Classes and properties ────────────────────────────────────────────────

func (w *Widget) addClassName(name string) bool {
	for _, existing := range w.classes {
		if existing == name {
			return false
		}
	}
	w.classes = append(w.classes, name)
	return true
}

// Classes reports the widget's own stylesheet classes.
func (w *Widget) Classes() []string { return append([]string(nil), w.classes...) }

// HasClass reports whether the widget has every one of the classes.
func (w *Widget) HasClass(names ...string) bool {
	for _, name := range names {
		found := false
		for _, existing := range w.classes {
			if existing == name {
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	return true
}

// AddClass adds classes and repaints the widget if any was new.
func (w *Widget) AddClass(names ...string) {
	changed := false
	for _, name := range names {
		checkIdentifier(name, "class")
		if w.addClassName(name) {
			changed = true
		}
	}
	if changed {
		w.Refresh()
	}
}

// RemoveClass removes classes and repaints the widget if any was present.
func (w *Widget) RemoveClass(names ...string) {
	kept := w.classes[:0:0]
	for _, existing := range w.classes {
		remove := false
		for _, name := range names {
			if existing == name {
				remove = true
				break
			}
		}
		if !remove {
			kept = append(kept, existing)
		}
	}
	if len(kept) != len(w.classes) {
		w.classes = kept
		w.Refresh()
	}
}

// ToggleClass adds the classes that are absent and removes the others.
func (w *Widget) ToggleClass(names ...string) {
	for _, name := range names {
		if w.HasClass(name) {
			w.RemoveClass(name)
		} else {
			w.AddClass(name)
		}
	}
}

// SetClass adds the classes when add is true and removes them otherwise.
func (w *Widget) SetClass(add bool, names ...string) {
	if add {
		w.AddClass(names...)
	} else {
		w.RemoveClass(names...)
	}
}

// Display reports false when the widget is hidden with SetDisplay(false).
func (w *Widget) Display() bool { return !w.HasClass(hiddenClass) }

// SetDisplay hides (false) or shows the widget; a hidden widget keeps its state.
func (w *Widget) SetDisplay(visible bool) { w.SetClass(!visible, hiddenClass) }

// IsDisabled reports whether the widget is disabled.
func (w *Widget) IsDisabled() bool { return w.disabled }

// SetDisabled enables or disables the widget.
func (w *Widget) SetDisabled(disabled bool) {
	if disabled != w.disabled {
		w.disabled = disabled
		w.Refresh()
	}
}

// SetBorderTitle changes the caption in the widget's top border.
func (w *Widget) SetBorderTitle(text string) { w.borderTitle = &text; w.Refresh() }

// SetBorderSubtitle changes the caption in the widget's bottom border.
func (w *Widget) SetBorderSubtitle(text string) { w.borderSubtitle = &text; w.Refresh() }

// SetTooltip changes the widget's tooltip.
func (w *Widget) SetTooltip(text string) { w.tooltip = &text; w.Refresh() }

// ─── Type names ─────────────────────────────────────────────────────────────

var (
	elementType = reflect.TypeOf((*Element)(nil)).Elem()
	chainCache  sync.Map // reflect.Type -> []string
)

// builtinChains holds the type names of each built-in widget, most derived
// first, as Python's class hierarchy names them.
var builtinChains = map[reflect.Type][]string{}

func registerBuiltin(value any, names ...string) {
	builtinChains[reflect.TypeOf(value).Elem()] = names
}

// typeClasses reports the widget's type names (its classes in the scene):
// your type's name, then those of the built-in widget it embeds.
func (w *Widget) typeClasses() []string {
	if w.self == nil {
		return nil
	}
	return classChain(reflect.TypeOf(w.self))
}

func classChain(t reflect.Type) []string {
	if cached, ok := chainCache.Load(t); ok {
		return cached.([]string)
	}
	chain := computeChain(t)
	chainCache.Store(t, chain)
	return chain
}

func computeChain(t reflect.Type) []string {
	for t.Kind() == reflect.Pointer {
		t = t.Elem()
	}
	if chain, ok := builtinChains[t]; ok {
		return chain
	}
	if t.Kind() != reflect.Struct {
		return nil
	}
	var names []string
	if name := t.Name(); name != "" && unicode.IsUpper([]rune(name)[0]) {
		names = append(names, name)
	}
	for index := 0; index < t.NumField(); index++ {
		field := t.Field(index)
		if !field.Anonymous {
			continue
		}
		if field.Type.Implements(elementType) || reflect.PointerTo(field.Type).Implements(elementType) {
			return append(names, classChain(field.Type)...)
		}
	}
	return names
}

// typeChainTypes lists the names in w's chain, with the CSS each one adds.
func (w *Widget) defaultCSS() []cssPart {
	chain := w.typeClasses()
	parts := make([]cssPart, 0, len(chain))
	for index := len(chain) - 1; index >= 0; index-- {
		name := chain[index]
		css, builtin := builtinCSS[name]
		if !builtin && index == 0 {
			if own, ok := w.self.(DefaultStylesheet); ok {
				css = own.DefaultCSS()
			}
		}
		parts = append(parts, cssPart{name: name, css: css})
	}
	return parts
}

type cssPart struct{ name, css string }

// builtinCSS holds the default rules of built-in widget types.
var builtinCSS = map[string]string{}

// ─── Rendering ─────────────────────────────────────────────────────────────

// kinder names the scene node kind of a built-in widget.
type kinder interface{ nodeKind() string }

// fielder adds the kind-specific fields of a built-in widget's node.
type fielder interface{ nodeFields() map[string]any }

// attacher builds the children of a node that is not a row or column.
type attacher interface{ attachChildren(node map[string]any) }

func (w *Widget) kind() string {
	if k, ok := w.self.(kinder); ok {
		return k.nodeKind()
	}
	return "column"
}

func (w *Widget) shallowNode() map[string]any {
	node := map[string]any{"kind": w.kind(), "key": w.key}
	if w.id != "" {
		node["id"] = w.id
	}
	classes := append(append([]string{}, w.typeClasses()...), w.classes...)
	node["classes"] = classes
	if w.borderTitle != nil {
		node["border_title"] = *w.borderTitle
	}
	if w.borderSubtitle != nil {
		node["border_subtitle"] = *w.borderSubtitle
	}
	if w.tooltip != nil {
		node["tooltip"] = *w.tooltip
	}
	if f, ok := w.self.(fielder); ok {
		for name, value := range f.nodeFields() {
			node[name] = value
		}
	} else if r, ok := w.self.(Renderer); ok && len(w.children) == 0 {
		node["kind"] = "label"
		node["text"] = r.Render()
	}
	if accessible := w.accessibleField(); accessible != nil {
		node["accessible"] = accessible
	}
	return node
}

// build returns the widget's complete node, recording what was sent.
func (w *Widget) build() map[string]any {
	node := w.shallowNode()
	w.lastShallow = copyNode(node)
	if kind := node["kind"]; kind == "row" || kind == "column" {
		children := make([]map[string]any, 0, len(w.children))
		for _, child := range w.children {
			children = append(children, child.build())
		}
		node["children"] = children
	} else if a, ok := w.self.(attacher); ok {
		a.attachChildren(node)
	} else {
		for _, child := range w.children {
			child.build()
		}
	}
	return node
}

func copyNode(node map[string]any) map[string]any {
	out := make(map[string]any, len(node))
	for name, value := range node {
		out[name] = value
	}
	return out
}

// Refresh sends the widget's changed node to the runtime at the next flush:
// one keyed update for text, border titles and tooltips, otherwise a
// resubmission of its screen.
func (w *Widget) Refresh() {
	if w.mounted && w.app != nil {
		w.app.queueRefresh(w)
	}
}

// Recompose rebuilds the children from Compose, keeping the protocol keys
// of new children that match old ones by type and id.
func (w *Widget) Recompose() {
	if w.app == nil || !w.mounted {
		return
	}
	app := w.app
	old := w.children
	for _, child := range old {
		app.unmount(child)
	}
	w.children = nil
	fresh := composeChildren(w)
	transferKeys(old, fresh)
	for _, child := range fresh {
		w.addChild(child)
		app.mount(child, w)
	}
	app.structureChanged(w)
}

func transferKeys(old, fresh []*Widget) {
	unused := append([]*Widget(nil), old...)
	for _, widget := range fresh {
		for index, candidate := range unused {
			if reflect.TypeOf(candidate.self) == reflect.TypeOf(widget.self) && candidate.id == widget.id && candidate.key != 0 {
				widget.key = candidate.key
				widget.previous = candidate
				unused = append(unused[:index], unused[index+1:]...)
				break
			}
		}
	}
}

// ─── Dynamic changes ───────────────────────────────────────────────────────

// Mount adds widgets as children at the end; MountAt inserts them.
func (w *Widget) Mount(children ...Element) { w.MountAt(len(w.children), children...) }

// MountAt inserts widgets as children starting at position.
func (w *Widget) MountAt(position int, children ...Element) {
	position = max(0, min(position, len(w.children)))
	for offset, element := range children {
		child := adopt(element)
		if child.parent != nil {
			panic(fmt.Sprintf("ui: %v already has a parent", child))
		}
		child.parent = w
		w.children = append(w.children[:position+offset], append([]*Widget{child}, w.children[position+offset:]...)...)
		if w.app != nil && (w.mounted || w.key != 0) {
			w.app.mount(child, w)
		}
	}
	if w.app != nil {
		w.app.structureChanged(w)
	}
}

// Remove takes the widget and its descendants out of the interface.
func (w *Widget) Remove() {
	parent := w.parent
	if parent == nil {
		return
	}
	for index, child := range parent.children {
		if child == w {
			parent.children = append(parent.children[:index:index], parent.children[index+1:]...)
			break
		}
	}
	if w.app != nil {
		app := w.app
		app.unmount(w)
		app.structureChanged(parent)
	}
	w.parent = nil
}

// RemoveChildren removes the children matching selector ("" removes all).
func (w *Widget) RemoveChildren(selectorText string) error {
	var parsed *selector
	if selectorText != "" {
		var err error
		if parsed, err = parseSelector(selectorText); err != nil {
			return err
		}
	}
	for _, child := range append([]*Widget(nil), w.children...) {
		if parsed == nil || parsed.match(child) {
			child.Remove()
		}
	}
	return nil
}

// Focus moves keyboard focus to the widget.
func (w *Widget) Focus() {
	if w.app != nil {
		w.app.requestFocus(w)
	}
}

// HasFocus reports whether the widget has keyboard focus.
func (w *Widget) HasFocus() bool {
	return w.app != nil && w.key != 0 && w.app.focusedKey == w.key
}

// Blur takes keyboard focus away from the widget.
func (w *Widget) Blur() {
	if w.HasFocus() {
		w.app.requestFocus(nil)
	}
}

// ScrollVisible scrolls every enclosing scroll region so the widget is in
// view (the reveal_component operation). It does nothing before mount.
func (w *Widget) ScrollVisible() {
	w.later("reveal_component", map[string]any{})
}

// ScrollTo scrolls a scrolling container (such as a VerticalScroll) to the
// offset x, y within its limits. On a widget that does not scroll, the app
// fails with the runtime's error. It does nothing before mount.
func (w *Widget) ScrollTo(x, y int) {
	w.later("scroll_to", map[string]any{"x": clampU16(x), "y": clampU16(y)})
}

// ScrollHome scrolls a scrolling container to its top, keeping the
// horizontal offset.
func (w *Widget) ScrollHome() { w.later("scroll_to", map[string]any{"y": 0}) }

// ScrollEnd scrolls a scrolling container to its bottom, keeping the
// horizontal offset.
func (w *Widget) ScrollEnd() { w.later("scroll_to", map[string]any{"y": math.MaxUint16}) }

// later sends a request about this widget, with its key, once the pending
// scene changes have reached the runtime: at the end of the current
// handler, or at the next Pilot step. It does nothing before mount.
func (w *Widget) later(op string, fields map[string]any) {
	if w.app == nil || !w.mounted {
		return
	}
	w.app.afterFlush = append(w.app.afterFlush, func() {
		if w.mounted && w.key != 0 {
			fields["key"] = w.key
			w.call(op, fields)
		}
	})
}

func clampU16(value int) int { return max(0, min(value, math.MaxUint16)) }

// SetInterval calls fn every interval on the session clock while the
// widget is mounted (see TimerOption).
func (w *Widget) SetInterval(interval time.Duration, fn func(), options ...TimerOption) *Timer {
	return newTimer(w, interval, fn, true, options)
}

// SetTimer calls fn once after delay on the session clock.
func (w *Widget) SetTimer(delay time.Duration, fn func(), options ...TimerOption) *Timer {
	return newTimer(w, delay, fn, false, options)
}

// CallLater runs fn on the UI goroutine after the current message.
func (w *Widget) CallLater(fn func()) bool {
	if w.app == nil {
		return false
	}
	w.app.CallLater(fn)
	return true
}

// Notify shows a toast through the widget's app.
func (w *Widget) Notify(message string, options ...NotifyOption) {
	if w.app != nil {
		w.app.Notify(message, options...)
	}
}

// post sends a message about this widget (its control is the widget).
func (w *Widget) post(message Message) {
	message.message().control = w.Element()
	w.PostMessage(message)
}

// call sends a protocol request about this mounted widget.
func (w *Widget) call(op string, fields map[string]any) []byte {
	if w.app == nil {
		return nil
	}
	return w.app.mustCall(op, fields)
}

// ─── Queries ───────────────────────────────────────────────────────────────

// queryRoot is where a query on node starts: the active screen for an app.
func queryRoot(node DOMNode) *Widget {
	d := node.domNode()
	if d.elem != nil {
		return d.elem
	}
	if d.app != nil {
		return d.app.activeScreen().widget()
	}
	return nil
}

// Query returns the descendants of node (the active screen for an app)
// that match selector and have type T. "" matches every widget of type T:
//
//	tasks := ui.Query[*Task](app, "")
//	buttons := ui.Query[ui.Element](app, ".start")
func Query[T any](node DOMNode, selectorText string) []T {
	var parsed *selector
	if selectorText != "" {
		var err error
		if parsed, err = parseSelector(selectorText); err != nil {
			panic(err)
		}
	}
	root := queryRoot(node)
	var found []T
	if root == nil {
		return found
	}
	root.walk(func(child *Widget) bool {
		if parsed != nil && !parsed.match(child) {
			return true
		}
		if typed, ok := child.Element().(T); ok {
			found = append(found, typed)
		}
		return true
	})
	return found
}

// QueryOne returns the first descendant matching selector, which must have
// type T; it wraps ErrNoMatches or ErrWrongType otherwise.
func QueryOne[T any](node DOMNode, selectorText string) (T, error) {
	var zero T
	parsed, err := parseSelector(selectorText)
	if err != nil {
		return zero, err
	}
	root := queryRoot(node)
	var match *Widget
	if root != nil {
		root.walk(func(child *Widget) bool {
			if parsed.match(child) {
				match = child
				return false
			}
			return true
		})
	}
	if match == nil {
		return zero, fmt.Errorf("%w %q", ErrNoMatches, selectorText)
	}
	typed, ok := match.Element().(T)
	if !ok {
		return zero, fmt.Errorf("%w: %q matched %v, not %v", ErrWrongType, selectorText, match, reflect.TypeOf((*T)(nil)).Elem())
	}
	return typed, nil
}

// MustQueryOne is QueryOne that panics when nothing matches.
func MustQueryOne[T any](node DOMNode, selectorText string) T {
	found, err := QueryOne[T](node, selectorText)
	if err != nil {
		panic(err)
	}
	return found
}
