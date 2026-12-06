package ui

import (
	"encoding/json"
	"strings"
)

// Command is one command palette entry; choosing it runs Action.
type Command struct {
	ID, Label, Description, Action string
}

// CommandProvider replaces the app's default command palette entries.
type CommandProvider interface {
	Commands() []Command
}

// commands returns the palette entries: each shown, described binding of
// the app and the active screen, then Quit (unless a binding already offers it).
func (a *App) commands() []Command {
	if provider, ok := a.self.(CommandProvider); ok {
		return provider.Commands()
	}
	seen := map[string]bool{}
	var commands []Command
	for _, owner := range []*dom{&a.dom, &a.Screen().dom} {
		for _, binding := range bindingsOf(owner) {
			if binding.Description == "" || binding.Hidden || seen[binding.Action] {
				continue
			}
			seen[binding.Action] = true
			action := binding.Action
			if !strings.Contains(action, ".") {
				if owner == &a.dom {
					action = "app." + action
				} else {
					action = "screen." + action
				}
			}
			commands = append(commands, Command{binding.Action, binding.Description, binding.Key + " key", action})
		}
	}
	if !seen["quit"] {
		commands = append(commands, Command{"quit", "Quit", "Quit the application", "app.quit"})
	}
	return commands
}

// commandPalette searches the app's commands through the runtime's command
// query operations; choosing one dismisses it with the command's action id.
type commandPalette struct {
	*ModalScreen
	matches []map[string]any
}

const paletteProvider = "app"

func init() {
	registerBuiltin((*commandPalette)(nil), "CommandPalette", "ModalScreen", "Screen")
	builtinCSS["CommandPalette"] = "\nCommandPalette { background: $panel; padding: 0 1; }\nCommandPalette #command-input { height: 1; }\n"
}

func (a *App) openCommandPalette() {
	if _, open := a.activeScreen().(*commandPalette); open {
		return
	}
	palette := &commandPalette{ModalScreen: NewModalScreen(ID("command-palette"))}
	palette.WidthFraction, palette.HeightFraction = 0.6, 0.6
	err := a.PushScreen(palette, func(result any) {
		if action, ok := result.(uint64); ok {
			a.dispatchActionID(action)
		}
	})
	if err != nil {
		a.Fail(err)
	}
}

func (p *commandPalette) Compose(c *Composer) {
	c.Add(NewInput("", "Search for commands…", ID("command-input")))
	list := NewListView(nil, ID("command-list"))
	list.Rows = 8
	c.Add(list)
}

func (p *commandPalette) OnMount() {
	p.search("")
	MustQueryOne[*Input](p, "#command-input").Focus()
}

func (p *commandPalette) Handlers() []Handler {
	return []Handler{
		On("", func(_ *Context, m *InputChanged) { p.search(m.Value) }),
		On("", func(_ *Context, m *InputSubmitted) {
			if len(p.matches) > 0 {
				p.invoke(p.matches[0])
			} else {
				p.invoke(nil)
			}
		}),
		On("", func(_ *Context, m *ListViewSelected) {
			entry, _ := m.Item.Data.(map[string]any)
			p.invoke(entry)
		}),
	}
}

func (p *commandPalette) search(text string) {
	app := p.app
	reply := app.mustCall("begin_command_query", map[string]any{"text": text, "mode": "fuzzy"})
	var query struct {
		Ticket uint64 `json:"ticket"`
	}
	if reply != nil {
		_ = json.Unmarshal(reply, &query)
	}
	var entries []map[string]any
	for _, command := range app.commands() {
		entries = append(entries, map[string]any{"id": command.ID, "label": command.Label,
			"description": command.Description, "available": true,
			"action": app.actionID(&app.dom, command.Action)})
	}
	if entries == nil {
		entries = []map[string]any{}
	}
	app.mustCall("publish_commands", map[string]any{"ticket": query.Ticket, "provider": paletteProvider, "entries": entries})
	var matches []struct {
		Provider string         `json:"provider"`
		Entry    map[string]any `json:"entry"`
	}
	if reply := app.mustCall("command_matches", nil); reply != nil {
		_ = json.Unmarshal(reply, &matches)
	}
	p.matches = nil
	var items []*ListItem
	for _, match := range matches {
		if match.Provider != paletteProvider {
			continue
		}
		p.matches = append(p.matches, match.Entry)
		label, _ := match.Entry["label"].(string)
		items = append(items, &ListItem{Label: label, Data: match.Entry})
	}
	MustQueryOne[*ListView](p, "#command-list").SetItems(items)
}

func (p *commandPalette) invoke(entry map[string]any) {
	if entry == nil {
		return
	}
	reply := p.app.mustCall("invoke_command", map[string]any{"provider": paletteProvider, "id": entry["id"]})
	var event struct {
		Action *uint64 `json:"action"`
	}
	var result any
	if reply != nil && json.Unmarshal(reply, &event) == nil && event.Action != nil {
		result = *event.Action
	}
	if err := p.Dismiss(result); err != nil {
		p.app.Fail(err)
	}
}
