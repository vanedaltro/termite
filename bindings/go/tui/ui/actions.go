package ui

import (
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"strconv"
	"strings"

	"github.com/vanedaltro/termite/bindings/go/tui"
)

// ErrUnknownAction reports an action that no node in the chain provides.
var ErrUnknownAction = errors.New("ui: unknown action")

// Binding maps a key to an action. Key may hold comma-separated
// alternatives ("q,ctrl+c"); Description labels it in the Footer and the
// command palette unless Hidden.
type Binding struct {
	Key         string
	Action      string
	Description string
	Hidden      bool
	KeyDisplay  string
	Priority    bool
	ID          string
}

// Bind is shorthand for a shown Binding.
func Bind(key, action, description string) Binding {
	return Binding{Key: key, Action: action, Description: description}
}

func (b Binding) keys() []string {
	if b.Key == "," {
		return []string{","}
	}
	var keys []string
	for _, part := range strings.Split(b.Key, ",") {
		if part = strings.TrimSpace(part); part != "" {
			keys = append(keys, part)
		}
	}
	return keys
}

// bindingsOf merges a node's bindings by key; a later entry replaces an
// earlier one for the same key but keeps its position.
func bindingsOf(node *dom) []Binding {
	binder, ok := node.self.(Binder)
	if !ok {
		return nil
	}
	var order []string
	merged := map[string]Binding{}
	for _, binding := range binder.Bindings() {
		for _, key := range binding.keys() {
			if _, seen := merged[key]; !seen {
				order = append(order, key)
			}
			merged[key] = binding
		}
	}
	var result []Binding
	seen := map[string]bool{}
	for _, key := range order {
		binding := merged[key]
		identity := binding.Key + "\x00" + binding.Action
		if !seen[identity] {
			seen[identity] = true
			result = append(result, binding)
		}
	}
	return result
}

func (a *App) actionID(owner *dom, action string) uint64 {
	ref := actionRef{owner, action}
	if id, ok := a.actionIDs[ref]; ok {
		return id
	}
	a.nextAction++
	id := a.nextAction
	a.actionIDs[ref] = id
	a.actions[id] = ref
	return id
}

func (a *App) registerBindings(owner *dom, scope any) {
	registered := map[string]bool{}
	for _, binding := range bindingsOf(owner) {
		action := a.actionID(owner, binding.Action)
		for _, key := range binding.keys() {
			if registered[key] {
				continue
			}
			registered[key] = true
			shortcut, err := tui.ParseKey(key)
			if err != nil {
				a.Fail(err)
				return
			}
			label := binding.Description
			if binding.Hidden {
				label = ""
			}
			entry := map[string]any{"shortcut": shortcut, "action": action, "label": label}
			if binding.Priority {
				entry["priority"] = 1
			}
			if binding.ID != "" {
				entry["id"] = binding.ID
			}
			fields := map[string]any{"scope": scope, "binding": entry}
			if binding.KeyDisplay != "" {
				fields["presentation"] = map[string]any{"display": binding.KeyDisplay}
			}
			a.mustCall("register_binding", fields)
			if scope == "global" || scope == "screen" {
				if _, modified := shortcut["modifiers"]; !modified {
					if symbol, ok := shortcut["key"].(map[string]any); ok {
						if _, ok := symbol["character"]; ok {
							var screen *Screen
							if owner.elem != nil {
								screen = owner.elem.Screen()
							}
							a.printable = append(a.printable, printableBinding{scope, shortcut, screen})
							if a.textFocus {
								a.mustCall("set_binding_availability", map[string]any{"scope": scope,
									"shortcut": shortcut, "availability": "hidden"})
							}
						}
					}
				}
			}
		}
	}
}

func (a *App) dispatchActionID(action uint64) {
	if ref, ok := a.actions[action]; ok {
		if err := a.runAction(ref.action, ref.owner); err != nil {
			a.Fail(err)
		}
		return
	}
	if w, ok := a.widgets[action]; ok && w.mounted {
		if target, ok := w.self.(activator); ok {
			target.activate()
			a.drainMessages()
		}
	}
}

var actionPattern = regexp.MustCompile(`^\s*(?:(\w+)\.)?(\w+)\s*(?:\((.*)\))?\s*$`)

// ParseAction splits an action string such as "app.notify('hi', 'Title')"
// into its namespace ("app", "screen", "focused" or ""), name and literal
// arguments (strings, numbers, true/false/True/False, None/null).
func ParseAction(action string) (namespace, name string, args []any, err error) {
	match := actionPattern.FindStringSubmatch(action)
	if match == nil {
		return "", "", nil, fmt.Errorf("ui: invalid action %q", action)
	}
	args, err = parseArguments(match[3])
	if err != nil {
		return "", "", nil, fmt.Errorf("ui: action %q: %w", action, err)
	}
	return match[1], match[2], args, nil
}

func parseArguments(text string) ([]any, error) {
	var args []any
	text = strings.TrimSpace(text)
	for text != "" {
		var value any
		var rest string
		switch quote := text[0]; {
		case quote == '\'' || quote == '"':
			var out strings.Builder
			index := 1
			for ; index < len(text) && text[index] != quote; index++ {
				if text[index] == '\\' && index+1 < len(text) {
					index++
					switch text[index] {
					case 'n':
						out.WriteByte('\n')
					case 't':
						out.WriteByte('\t')
					default:
						out.WriteByte(text[index])
					}
					continue
				}
				out.WriteByte(text[index])
			}
			if index >= len(text) {
				return nil, errors.New("unterminated string")
			}
			value, rest = out.String(), text[index+1:]
		default:
			end := strings.IndexByte(text, ',')
			if end < 0 {
				end = len(text)
			}
			token := strings.TrimSpace(text[:end])
			rest = text[end:]
			switch token {
			case "True", "true":
				value = true
			case "False", "false":
				value = false
			case "None", "null":
				value = nil
			default:
				if number, err := strconv.ParseInt(token, 10, 64); err == nil {
					value = int(number)
				} else if number, err := strconv.ParseFloat(token, 64); err == nil {
					value = number
				} else {
					return nil, fmt.Errorf("unsupported argument %q", token)
				}
			}
		}
		args = append(args, value)
		rest = strings.TrimSpace(rest)
		if rest != "" {
			if rest[0] != ',' {
				return nil, fmt.Errorf("expected ',' before %q", rest)
			}
			rest = strings.TrimSpace(rest[1:])
		}
		text = rest
	}
	return args, nil
}

// RunAction runs an action string from the app (see dom.RunAction).
func (a *App) RunAction(action string) error { return a.runAction(action, &a.dom) }

func (a *App) runAction(action string, origin *dom) error {
	namespace, name, args, err := ParseAction(action)
	if err != nil {
		return err
	}
	var target *dom
	switch namespace {
	case "app":
		target = &a.dom
	case "screen":
		target = &a.Screen().dom
	case "focused":
		target = &a.Screen().dom
		if focused := a.Focused(); focused != nil {
			target = focused.domNode()
		}
	case "":
		target = origin
	default:
		return fmt.Errorf("ui: unknown action namespace %q in %q", namespace, action)
	}
	for node := target; node != nil; node = node.messageParent() {
		if fn := a.lookupAction(node, name); fn != nil {
			fn(args...)
			a.drainMessages()
			return a.failed()
		}
		if namespace != "" {
			break
		}
	}
	return fmt.Errorf("%w %q", ErrUnknownAction, action)
}

func (a *App) lookupAction(node *dom, name string) func(args ...any) {
	if provider, ok := node.self.(ActionProvider); ok {
		if fn, ok := provider.Actions()[name]; ok {
			return fn
		}
	}
	if node == &a.dom {
		return a.builtinAction(name)
	}
	if holder, ok := node.self.(ScreenElement); ok && name == "dismiss" {
		return func(args ...any) {
			var result any
			if len(args) > 0 {
				result = args[0]
			}
			if err := holder.screenBase().Dismiss(result); err != nil {
				a.Fail(err)
			}
		}
	}
	return nil
}

func stringArg(args []any, index int) string {
	if index < len(args) {
		if text, ok := args[index].(string); ok {
			return text
		}
		if args[index] != nil {
			return fmt.Sprint(args[index])
		}
	}
	return ""
}

// builtinAction returns the app's built-in actions: quit, bell,
// push_screen(name), pop_screen, switch_screen(name), toggle_dark,
// notify(message, title, severity), focus(id), add_class(selector, name),
// remove_class, toggle_class and command_palette.
func (a *App) builtinAction(name string) func(args ...any) {
	fail := func(err error) {
		if err != nil {
			a.Fail(err)
		}
	}
	classes := func(apply func(*Widget, string)) func(args ...any) {
		return func(args ...any) {
			for _, element := range Query[Element](a, stringArg(args, 0)) {
				apply(element.widget(), stringArg(args, 1))
			}
		}
	}
	switch name {
	case "quit":
		return func(...any) { a.Exit(nil) }
	case "bell":
		return func(...any) { a.Bell() }
	case "push_screen":
		return func(args ...any) { fail(a.PushNamedScreen(stringArg(args, 0), nil)) }
	case "pop_screen":
		return func(...any) { fail(a.PopScreen(nil)) }
	case "switch_screen":
		return func(args ...any) {
			screen, err := a.resolveScreen(stringArg(args, 0))
			if err == nil {
				err = a.SwitchScreen(screen)
			}
			fail(err)
		}
	case "toggle_dark":
		return func(...any) { a.ToggleDark() }
	case "notify":
		return func(args ...any) {
			severity := stringArg(args, 2)
			if severity == "" {
				severity = "information"
			}
			a.Notify(stringArg(args, 0), NotifyTitle(stringArg(args, 1)), Severity(severity))
		}
	case "focus":
		return func(args ...any) {
			found, err := QueryOne[Element](a, "#"+stringArg(args, 0))
			if err != nil {
				fail(err)
				return
			}
			found.widget().Focus()
		}
	case "add_class":
		return classes(func(w *Widget, class string) { w.AddClass(class) })
	case "remove_class":
		return classes(func(w *Widget, class string) { w.RemoveClass(class) })
	case "toggle_class":
		return classes(func(w *Widget, class string) { w.ToggleClass(class) })
	case "command_palette":
		return func(...any) { a.openCommandPalette() }
	}
	return nil
}

// ToggleDark switches between the light and dark themes. Without a Theme
// the app paints with the dark palette's tokens, so it counts as dark.
func (a *App) ToggleDark() {
	reply := a.mustCall("theme_state", nil)
	var state struct {
		Name string `json:"name"`
	}
	if reply != nil {
		_ = json.Unmarshal(reply, &state)
	}
	next := "light"
	if state.Name == "light" {
		next = "dark"
	}
	a.mustCall("switch_theme", map[string]any{"name": next})
}

// keyName returns the Textual-style key name and printable character of a
// key interaction, as the Python layer names them.
func keyName(input map[string]any) (string, string) {
	character := ""
	isCharacter := false
	var name string
	switch symbol := input["key"].(type) {
	case map[string]any:
		if value, ok := symbol["character"].(string); ok {
			character, isCharacter = value, true
			name = value
			if value == " " {
				name = "space"
			}
		} else if number, ok := symbol["function"]; ok {
			name = fmt.Sprintf("f%d", toInt(number))
		}
	case string:
		name = map[string]string{"page_up": "pageup", "page_down": "pagedown"}[symbol]
		if name == "" {
			name = symbol
		}
	}
	modifiers, _ := input["modifiers"].(map[string]any)
	var prefix strings.Builder
	for _, entry := range [][2]string{{"control", "ctrl"}, {"alt", "alt"}, {"super_key", "super"}, {"shift", "shift"}} {
		if on, _ := modifiers[entry[0]].(bool); on && !(entry[0] == "shift" && isCharacter) {
			prefix.WriteString(entry[1] + "+")
		}
	}
	if prefix.Len() > 0 {
		character = ""
	}
	return prefix.String() + name, character
}
