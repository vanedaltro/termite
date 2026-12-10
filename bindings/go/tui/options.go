package tui

import (
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
)

// Option configures Open.
type Option func(*config) error

type binding struct {
	key, action, label string
}

type config struct {
	headless      bool
	columns, rows uint16
	optionsDoc    []byte
	stylesheets   []string
	title         string
	theme         string
	tokens        map[string]uint32
	bindings      []binding
	eventBuffer   int
	realTimeClock bool
	// accessibility holds the open options' accessibility object.
	accessibility map[string]any
}

func defaultConfig() config {
	return config{columns: 80, rows: 24, eventBuffer: 256, realTimeClock: true}
}

// DefaultTokens returns the stylesheet color tokens ($accent, $primary,
// ...) registered when no theme is chosen: Termite's dark palette, the same
// values the Python application layer registers. Colors are 0xRRGGBB.
// They are fallback tokens, so switching to a theme later (for example
// with the switch_theme operation) replaces all of them. Each call returns
// a new map; change the colors of an app with WithToken.
func DefaultTokens() map[string]uint32 {
	tokens := make(map[string]uint32, len(defaultTokens))
	for name, color := range defaultTokens {
		tokens[name] = color
	}
	return tokens
}

var defaultTokens = map[string]uint32{
	"accent": 0x61D6CF, "primary": 0x81B6FF, "secondary": 0x93A7CC,
	"foreground": 0xE6EDF5, "background": 0x151A22, "surface": 0x202834,
	"panel": 0x283547, "boost": 0x36465C, "success": 0x81D697,
	"warning": 0xF2C36E, "error": 0xFF8F92, "muted": 0x9AA8B8,
}

// BaseStylesheet docks the header and footer; user stylesheets follow it.
const BaseStylesheet = "header { dock: top; }\nfooter { dock: bottom; }\n"

// WithHeadless opens an in-memory session without a terminal. Inputs come
// from App.Inject (or tuitest.Pilot), and Run advances the session clock
// with real time so timers fire as they would on a terminal.
func WithHeadless() Option {
	return func(c *config) error { c.headless = true; return nil }
}

// WithSize sets the headless screen size (default 80x24), from 1 to 65535
// cells each way. Live sessions use the terminal's size.
func WithSize(columns, rows int) Option {
	return func(c *config) error {
		if columns <= 0 || rows <= 0 {
			return fmt.Errorf("tui: size %dx%d must be positive", columns, rows)
		}
		if columns > math.MaxUint16 || rows > math.MaxUint16 {
			return fmt.Errorf("tui: size %dx%d is larger than 65535x65535", columns, rows)
		}
		c.columns, c.rows = uint16(columns), uint16(rows)
		return nil
	}
}

// WithTransportOptions opens the session with a versioned JSON options
// document (termite.OpenWithOptions), for mouse, inline viewports and the
// other transport settings. It overrides WithHeadless and WithSize.
func WithTransportOptions(document []byte) Option {
	return func(c *config) error {
		c.optionsDoc = append([]byte(nil), document...)
		return nil
	}
}

// WithStylesheet appends Termite stylesheet source, such as
// "#value { color: $accent; }". It can be given more than once.
func WithStylesheet(css string) Option {
	return func(c *config) error { c.stylesheets = append(c.stylesheets, css); return nil }
}

// WithStylesheetFile appends the stylesheet stored in path.
func WithStylesheetFile(path string) Option {
	return func(c *config) error {
		data, err := os.ReadFile(path)
		if err != nil {
			return err
		}
		c.stylesheets = append(c.stylesheets, string(data))
		return nil
	}
}

// WithTitle sets the session title shown by a Header.
func WithTitle(title string) Option {
	return func(c *config) error { c.title = title; return nil }
}

// WithTheme switches to a built-in or registered theme instead of
// registering the DefaultTokens.
func WithTheme(name string) Option {
	return func(c *config) error { c.theme = name; return nil }
}

// WithToken registers or overrides one stylesheet color token (0xRRGGBB).
func WithToken(name string, color uint32) Option {
	return func(c *config) error {
		if color > 0xFFFFFF {
			return fmt.Errorf("tui: token %s color %#x is not 0xRRGGBB", name, color)
		}
		if c.tokens == nil {
			c.tokens = map[string]uint32{}
		}
		c.tokens[name] = color
		return nil
	}
}

// WithBinding registers a global key binding. key uses names such as "q",
// "+", "enter", "f2" or "ctrl+s". Pressing it delivers an Action event with
// the action name, except "quit", which ends Run. A non-empty label shows
// in the Footer.
func WithBinding(key, action, label string) Option {
	return func(c *config) error {
		if _, err := parseKey(key); err != nil {
			return err
		}
		if action == "" {
			return fmt.Errorf("tui: binding %q needs an action name", key)
		}
		c.bindings = append(c.bindings, binding{key, action, label})
		return nil
	}
}

// WithEventBuffer sets the capacity of the Events channel (default 256).
func WithEventBuffer(size int) Option {
	return func(c *config) error {
		if size < 0 {
			return fmt.Errorf("tui: event buffer %d is negative", size)
		}
		c.eventBuffer = size
		return nil
	}
}

// WithScreenReader opens the session in the terminal screen-reader mode
// (ABI 1.146): instead of painting cells it writes a plain transcript that
// screen readers follow, with the screen outline, one line per focus move
// or change and one per announcement, and keeps reduced motion on. A
// headless session records the same lines for App.ScreenReaderTranscript.
func WithScreenReader() Option {
	return func(c *config) error { c.setAccessibility("screen_reader"); return nil }
}

// WithReducedMotion starts with reduced motion on: transitions, animated
// scrolling and blinking jump to their end state.
func WithReducedMotion() Option {
	return func(c *config) error { c.setAccessibility("reduced_motion"); return nil }
}

// WithHostPreferences also follows the user's TERMITE_SCREEN_READER and
// TERMITE_ACCESSIBILITY settings ("screen-reader", "reduced-motion") when
// the session opens. Without it the environment is never read.
func WithHostPreferences() Option {
	return func(c *config) error { c.setAccessibility("environment"); return nil }
}

func (c *config) setAccessibility(name string) {
	if c.accessibility == nil {
		c.accessibility = map[string]any{}
	}
	c.accessibility[name] = true
}

// WithManualClock keeps a headless session's clock still while Run waits;
// only explicit advance_clock calls move it. Tests use it for determinism.
func WithManualClock() Option {
	return func(c *config) error { c.realTimeClock = false; return nil }
}

var namedKeys = map[string]string{
	"enter": "enter", "return": "enter", "tab": "tab", "escape": "escape", "esc": "escape",
	"backspace": "backspace", "delete": "delete", "insert": "insert", "home": "home", "end": "end",
	"up": "up", "down": "down", "left": "left", "right": "right",
	"pageup": "page_up", "page_up": "page_up", "pagedown": "page_down", "page_down": "page_down",
	"space": " ",
}

// ParseKey turns a key name such as "ctrl+s", "f2", "enter" or "+" into a
// protocol shortcut: {"key": ..., "modifiers": {...}}.
func ParseKey(name string) (map[string]any, error) { return parseKey(name) }

func parseKey(name string) (map[string]any, error) {
	if name == "" {
		return nil, fmt.Errorf("tui: empty key name")
	}
	modifiers := map[string]any{}
	base, prefix := name, ""
	if len(name) > 1 {
		if strings.HasSuffix(name, "++") {
			base, prefix = "+", name[:len(name)-2]
		} else if index := strings.LastIndex(name, "+"); index >= 0 {
			base, prefix = name[index+1:], name[:index]
		}
		if base == "" {
			return nil, fmt.Errorf("tui: key %q has no key after its modifiers", name)
		}
	}
	if prefix != "" {
		for _, modifier := range strings.Split(prefix, "+") {
			switch strings.ToLower(modifier) {
			case "ctrl", "control":
				modifiers["control"] = true
			case "shift":
				modifiers["shift"] = true
			case "alt", "option":
				modifiers["alt"] = true
			case "super", "cmd", "meta":
				modifiers["super_key"] = true
			default:
				return nil, fmt.Errorf("tui: key %q has unknown modifier %q", name, modifier)
			}
		}
	}
	var key any
	lower := strings.ToLower(base)
	switch {
	case len([]rune(base)) == 1:
		key = map[string]any{"character": base}
	case namedKeys[lower] == " ":
		key = map[string]any{"character": " "}
	case namedKeys[lower] != "":
		key = namedKeys[lower]
	case len(lower) > 1 && lower[0] == 'f':
		number, err := strconv.Atoi(lower[1:])
		if err != nil || number < 1 || number > 24 {
			return nil, fmt.Errorf("tui: unknown key %q", name)
		}
		key = map[string]any{"function": number}
	default:
		return nil, fmt.Errorf("tui: unknown key %q", name)
	}
	shortcut := map[string]any{"key": key}
	if len(modifiers) > 0 {
		shortcut["modifiers"] = modifiers
	}
	return shortcut, nil
}
