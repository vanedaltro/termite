package ui

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
)

// ScreenElement is a screen: a *Screen, a *ModalScreen or a type of your
// own that embeds one.
type ScreenElement interface {
	Element
	screenBase() *Screen
}

// AutoFocuser names the widget (a selector) a screen focuses when it mounts.
type AutoFocuser interface {
	AutoFocus() string
}

// ScreenProvider maps screen names to factories, for PushNamedScreen and
// the push_screen and switch_screen actions.
type ScreenProvider interface {
	Screens() map[string]func() ScreenElement
}

// Screen is a full view. The app pushes screens onto a stack and pops them
// again; the app's own Compose fills the base screen. A screen type of
// your own embeds *Screen, composes its widgets, and may add CSS (while it
// is on the stack), Bindings (while it is active) and AutoFocus.
type Screen struct {
	Widget
	runtimeName string
	callback    func(result any)
	dirty       bool
}

// NewScreen returns a screen to push or to embed.
func NewScreen(options ...Option) *Screen {
	s := &Screen{}
	s.init(s, options)
	return s
}

func (s *Screen) screenBase() *Screen { return s }

// holder returns the outermost value of the screen.
func (s *Screen) holder() ScreenElement {
	if holder, ok := s.self.(ScreenElement); ok {
		return holder
	}
	return s
}

// IsModal reports whether the screen is drawn over the previous one.
func (s *Screen) IsModal() bool {
	_, ok := s.holder().(modalScreen)
	return ok
}

// Dismiss pops this screen, which must be the active one, and hands result
// to the callback it was pushed with.
func (s *Screen) Dismiss(result any) error {
	app := s.app
	if app == nil {
		return ErrNotRunning
	}
	if app.Screen() != s {
		return errors.New("ui: only the active screen can be dismissed")
	}
	return app.PopScreen(result)
}

// modalScreen sizes a modal dialog.
type modalScreen interface {
	modalBounds(columns, rows int) map[string]any
}

// ModalScreen is a screen drawn over the previous one, centred; Escape
// dismisses it with a nil result. Width and Height size it in cells; when
// they are 0, WidthFraction and HeightFraction size it as a share of the
// terminal (0.6 and 0.5 by default).
type ModalScreen struct {
	Screen
	Width, Height                 int
	WidthFraction, HeightFraction float64
}

// NewModalScreen returns a modal screen to push or to embed.
func NewModalScreen(options ...Option) *ModalScreen {
	m := &ModalScreen{WidthFraction: 0.6, HeightFraction: 0.5}
	m.init(m, options)
	return m
}

func (m *ModalScreen) modalBounds(columns, rows int) map[string]any {
	size := func(cells int, fraction float64, total int) int {
		if cells <= 0 {
			cells = int(fraction * float64(total))
		}
		return max(1, min(cells, total))
	}
	width := size(m.Width, m.WidthFraction, columns)
	height := size(m.Height, m.HeightFraction, rows)
	return map[string]any{"x": (columns - width) / 2, "y": (rows - height) / 2, "width": width, "height": height}
}

func init() {
	registerBuiltin((*Screen)(nil), "Screen")
	registerBuiltin((*ModalScreen)(nil), "ModalScreen", "Screen")
}

// appScreen is the base screen, composed from the app's Compose.
type appScreen struct {
	*Screen
	owner *App
}

func newAppScreen(a *App) *appScreen {
	s := &appScreen{Screen: NewScreen(), owner: a}
	adopt(s)
	s.app = a
	return s
}

func (s *appScreen) Compose(c *Composer) {
	if component, ok := s.owner.self.(Component); ok {
		component.Compose(c)
	}
}

func (s *appScreen) CSS() string { return "" }

// ─── The screen stack ──────────────────────────────────────────────────────

// InstallScreen names a screen for PushNamedScreen and the screen actions.
func (a *App) InstallScreen(name string, screen ScreenElement) {
	if a.installed == nil {
		a.installed = map[string]ScreenElement{}
	}
	a.installed[name] = screen
}

func (a *App) resolveScreen(name string) (ScreenElement, error) {
	if screen, ok := a.installed[name]; ok {
		return screen, nil
	}
	if provider, ok := a.self.(ScreenProvider); ok {
		if factory, ok := provider.Screens()[name]; ok {
			screen := factory()
			a.InstallScreen(name, screen)
			return screen, nil
		}
	}
	return nil, fmt.Errorf("ui: no screen named %q", name)
}

// PushScreen shows screen above the current one. callback, if not nil,
// receives the result passed to PopScreen or Dismiss (nil when Escape
// dismisses a modal).
func (a *App) PushScreen(screen ScreenElement, callback func(result any)) error {
	target := screen.screenBase()
	adopt(screen)
	if containsScreen(a.stack, target) {
		return fmt.Errorf("ui: %v is already on the screen stack", target)
	}
	target.callback = callback
	target.runtimeName = ""
	target.app = a
	target.parent = nil
	a.stack = append(a.stack, target)
	a.mount(target.widget(), nil)
	target.dirty = true
	if a.running {
		return a.flush()
	}
	return nil
}

// PushNamedScreen pushes an installed or provided screen by name.
func (a *App) PushNamedScreen(name string, callback func(result any)) error {
	screen, err := a.resolveScreen(name)
	if err != nil {
		return err
	}
	return a.PushScreen(screen, callback)
}

// PopScreen removes the active screen and hands result to its callback.
func (a *App) PopScreen(result any) error {
	if len(a.stack) <= 1 {
		return errors.New("ui: the base screen cannot be popped")
	}
	top := a.stack[len(a.stack)-1]
	if top.runtimeName != "" {
		a.mustCall("pop_screen", nil)
	}
	a.finishPop(top, result)
	return a.failed()
}

func (a *App) finishPop(screen *Screen, result any) {
	for index, item := range a.stack {
		if item == screen {
			a.stack = append(a.stack[:index:index], a.stack[index+1:]...)
			break
		}
	}
	a.unmount(screen.widget())
	screen.composed = false
	screen.children = nil
	screen.key = 0
	screen.runtimeName = ""
	callback := screen.callback
	screen.callback = nil
	a.drainRuntime()
	if callback != nil {
		callback(result)
	}
	if err := a.flush(); err != nil {
		a.Fail(err)
	}
}

// SwitchScreen replaces the active pushed screen with screen.
func (a *App) SwitchScreen(screen ScreenElement) error {
	if len(a.stack) > 1 {
		if err := a.PopScreen(nil); err != nil {
			return err
		}
	}
	return a.PushScreen(screen, nil)
}

func (a *App) reconcileScreens() {
	reply := a.mustCall("screen_stack", nil)
	var names []string
	if reply != nil {
		_ = json.Unmarshal(reply, &names)
	}
	for len(a.stack) > max(1, len(names)) {
		top := a.stack[len(a.stack)-1]
		if containsString(names, top.runtimeName) {
			break
		}
		a.finishPop(top, nil)
	}
}

func containsString(values []string, value string) bool {
	for _, item := range values {
		if item == value {
			return true
		}
	}
	return false
}

// PushScreenWait pushes screen, waits until it is dismissed and returns its
// result. Call it from a worker or another goroutine, never from a handler:
// the UI goroutine would wait for itself. It returns ctx.Err() when ctx
// ends first (the screen stays) and ErrNotRunning when the app exits.
func (a *App) PushScreenWait(ctx context.Context, screen ScreenElement) (any, error) {
	if a.onUIGoroutine() {
		return nil, ErrOnUIGoroutine
	}
	results := make(chan any, 1)
	pushed := make(chan error, 1)
	err := a.Do(func() {
		pushed <- a.PushScreen(screen, func(result any) { results <- result })
	})
	if err != nil {
		return nil, err
	}
	select {
	case err := <-pushed:
		if err != nil {
			return nil, err
		}
	case <-a.finished:
		return nil, ErrNotRunning
	case <-ctx.Done():
		return nil, ctx.Err()
	}
	select {
	case result := <-results:
		return result, nil
	case <-a.finished:
		return nil, ErrNotRunning
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}
