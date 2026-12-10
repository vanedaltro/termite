package ui

import (
	"encoding/json"
)

func init() {
	registerBuiltin((*Widget)(nil))
	registerBuiltin((*Static)(nil), "Static")
	registerBuiltin((*Label)(nil), "Label", "Static")
	registerBuiltin((*Button)(nil), "Button")
	registerBuiltin((*Input)(nil), "Input")
	registerBuiltin((*TextArea)(nil), "TextArea")
	registerBuiltin((*Checkbox)(nil), "Checkbox")
	registerBuiltin((*Switch)(nil), "Switch")
	registerBuiltin((*RadioSet)(nil), "RadioSet")
	registerBuiltin((*Select)(nil), "Select")
	registerBuiltin((*ListView)(nil), "ListView")
}

// remount gives a stateful control a fresh key, so the runtime drops the
// value it kept and shows the one set from Go (focus stays with it).
func (w *Widget) remount() {
	if !w.mounted || w.app == nil {
		return
	}
	app := w.app
	hadFocus := w.HasFocus()
	if old := w.key; old != 0 && app.widgets[old] == w {
		delete(app.widgets, old)
	}
	w.key = app.allocateKey()
	app.widgets[w.key] = w
	app.structureChanged(w)
	if hadFocus {
		app.requestFocus(w)
	}
}

// widgetState reads a mounted control's runtime state.
func (w *Widget) widgetState() map[string]any {
	var state map[string]any
	if reply := w.call("widget_state", map[string]any{"key": w.key}); reply != nil {
		_ = json.Unmarshal(reply, &state)
	}
	return state
}

func stringField(fields map[string]any, name string) string {
	text, _ := fields[name].(string)
	return text
}

// ─── Static and Label ──────────────────────────────────────────────────────

// Static is a block of text (a label node). Update replaces the text with
// one keyed update operation.
type Static struct {
	Widget
	text string
}

// NewStatic returns a block of text.
func NewStatic(text string, options ...Option) *Static {
	s := &Static{text: text}
	s.init(s, options)
	return s
}

// Text reports the shown text.
func (s *Static) Text() string { return s.text }

// Update shows new text.
func (s *Static) Update(text string) {
	s.text = text
	s.Refresh()
}

func (s *Static) nodeKind() string           { return "label" }
func (s *Static) nodeFields() map[string]any { return map[string]any{"text": s.text} }

// Label is a line of text (a label node).
type Label struct{ Static }

// NewLabel returns a line of text.
func NewLabel(text string, options ...Option) *Label {
	l := &Label{Static{text: text}}
	l.init(l, options)
	return l
}

// ─── Button ────────────────────────────────────────────────────────────────

// Button is a push button. Pressing it posts ButtonPressed and then, unless
// a handler prevented the default, runs its Action.
type Button struct {
	Widget
	label string
	// Action names an action to run on press, such as "app.quit".
	Action string
}

// NewButton returns a button.
func NewButton(label string, options ...Option) *Button {
	b := &Button{label: label}
	b.init(b, options)
	return b
}

// ButtonVariant names a button style. A variant other than ButtonDefault
// adds the class "-<variant>" (such as "-primary") for stylesheets.
type ButtonVariant string

// The built-in button variants.
const (
	ButtonDefault ButtonVariant = "default"
	ButtonPrimary ButtonVariant = "primary"
	ButtonSuccess ButtonVariant = "success"
	ButtonWarning ButtonVariant = "warning"
	ButtonError   ButtonVariant = "error"
)

// Variant styles a button through the class "-<variant>" (such as
// "-primary"); ButtonDefault and "" add no class.
func Variant(variant ButtonVariant) Option {
	if variant == "" || variant == ButtonDefault {
		return func(*Widget) {}
	}
	return Classes("-" + string(variant))
}

// ButtonAction sets the action a Button runs when pressed.
func ButtonAction(action string) Option {
	return func(w *Widget) {
		if b, ok := w.self.(*Button); ok {
			b.Action = action
		}
	}
}

// Label reports the button's text.
func (b *Button) Label() string { return b.label }

// SetLabel changes the button's text.
func (b *Button) SetLabel(label string) {
	b.label = label
	b.Refresh()
}

// Press presses the button from code.
func (b *Button) Press() {
	if !b.disabled {
		b.post(&ButtonPressed{Button: b})
	}
}

func (b *Button) nodeKind() string { return "button" }

func (b *Button) nodeFields() map[string]any {
	fields := map[string]any{"text": b.label, "action": b.key}
	if b.disabled {
		fields["disabled"] = true
	}
	return fields
}

func (b *Button) activate() { b.Press() }

func (b *Button) messageDefault(message Message) {
	if pressed, ok := message.(*ButtonPressed); ok && pressed.Button == b && b.Action != "" {
		if err := b.RunAction(b.Action); err != nil && b.app != nil {
			b.app.Fail(err)
		}
	}
}

// ─── Input ─────────────────────────────────────────────────────────────────

// Input is a one-line text field (an editor node in field mode). Edits post
// InputChanged and Enter posts InputSubmitted. Change the exported fields
// before it mounts, or call Refresh after.
type Input struct {
	Widget
	value       string
	Placeholder string
	Password    bool
	// Restrict is a pattern each edit must match; Type is "text",
	// "integer" or "number"; MaxLength limits the length (0 for none).
	Restrict    string
	Type        string
	MaxLength   int
	Suggestions []string
}

// NewInput returns a text field.
func NewInput(value, placeholder string, options ...Option) *Input {
	i := &Input{value: value, Placeholder: placeholder, Type: "text"}
	i.init(i, options)
	return i
}

// Password masks an Input's characters.
func Password() Option {
	return func(w *Widget) {
		if i, ok := w.self.(*Input); ok {
			i.Password = true
		}
	}
}

// Value reports the field's text.
func (i *Input) Value() string { return i.value }

// SetValue replaces the text; a mounted field remounts to show it.
func (i *Input) SetValue(value string) {
	if value != i.value {
		i.value = value
		i.remount()
	}
}

// Clear empties the field.
func (i *Input) Clear() { i.SetValue("") }

func (i *Input) consumesText() bool { return true }
func (i *Input) nodeKind() string   { return "editor" }

func (i *Input) nodeFields() map[string]any {
	options := map[string]any{}
	if i.Placeholder != "" {
		options["placeholder"] = i.Placeholder
	}
	if i.Password {
		options["mask"] = "•"
	}
	if i.disabled {
		options["read_only"] = true
	}
	if len(i.Suggestions) > 0 {
		options["suggestions"] = append([]string(nil), i.Suggestions...)
	}
	restrict := map[string]any{}
	if i.Type != "" && i.Type != "text" {
		restrict["type"] = i.Type
	}
	if i.Restrict != "" {
		restrict["pattern"] = i.Restrict
	}
	if i.MaxLength > 0 {
		restrict["max_length"] = i.MaxLength
	}
	if len(restrict) > 0 {
		options["restrict"] = restrict
	}
	fields := map[string]any{"mode": "field", "value": i.value}
	if len(options) > 0 {
		fields["options"] = options
	}
	return fields
}

func (i *Input) onOutcome(outcome map[string]any) {
	if outcome["kind"] != "edit" {
		return
	}
	switch event := outcome["event"].(type) {
	case string:
		if event == "changed" {
			i.value = stringField(i.widgetState(), "value")
			i.post(&InputChanged{Input: i, Value: i.value})
		}
	case map[string]any:
		if submitted, ok := event["submitted"].(string); ok {
			i.value = submitted
			i.post(&InputSubmitted{Input: i, Value: i.value})
		}
	}
}

// ─── TextArea ──────────────────────────────────────────────────────────────

// TextArea is a multi-line editor (an editor node in document mode).
type TextArea struct {
	Widget
	text string
	// Language is "rust" or "json" for syntax highlighting, or "".
	Language        string
	ReadOnly        bool
	ShowLineNumbers bool
	SoftWrap        bool
	Rows            int
}

// NewTextArea returns an editor with soft wrapping and 8 rows.
func NewTextArea(text string, options ...Option) *TextArea {
	t := &TextArea{text: text, SoftWrap: true, Rows: 8}
	t.init(t, options)
	return t
}

// Text reports the editor's text.
func (t *TextArea) Text() string { return t.text }

// SetText replaces the text; a mounted editor remounts to show it.
func (t *TextArea) SetText(text string) {
	if text != t.text {
		t.text = text
		t.remount()
	}
}

func (t *TextArea) consumesText() bool { return true }
func (t *TextArea) nodeKind() string   { return "editor" }

func (t *TextArea) nodeFields() map[string]any {
	options := map[string]any{}
	if t.ReadOnly || t.disabled {
		options["read_only"] = true
	}
	if t.ShowLineNumbers {
		options["line_numbers"] = true
	}
	if t.SoftWrap {
		options["soft_wrap"] = true
	}
	if t.Language == "rust" || t.Language == "json" {
		options["syntax"] = t.Language
	}
	fields := map[string]any{"mode": "document", "value": t.text, "rows": t.Rows}
	if len(options) > 0 {
		fields["options"] = options
	}
	return fields
}

func (t *TextArea) onOutcome(outcome map[string]any) {
	if outcome["kind"] == "edit" && outcome["event"] == "changed" {
		t.text = stringField(t.widgetState(), "value")
		t.post(&TextAreaChanged{TextArea: t})
	}
}

// ─── Checkbox and Switch ───────────────────────────────────────────────────

func toggleFields(control, label string, value, disabled bool) map[string]any {
	item := map[string]any{"key": 1, "label": label}
	if disabled {
		item["disabled"] = true
	}
	selected := []int{}
	if value {
		selected = []int{1}
	}
	return map[string]any{"control": control, "items": []map[string]any{item}, "selected": selected}
}

func chosen(outcome map[string]any) []int {
	values, _ := outcome["selected"].([]any)
	out := make([]int, 0, len(values))
	for _, value := range values {
		out = append(out, toInt(value))
	}
	return out
}

func chosenOne(outcome map[string]any) bool {
	for _, value := range chosen(outcome) {
		if value == 1 {
			return true
		}
	}
	return false
}

// Checkbox is a labelled check box. Toggling it posts CheckboxChanged.
type Checkbox struct {
	Widget
	label string
	value bool
}

// NewCheckbox returns a check box.
func NewCheckbox(label string, value bool, options ...Option) *Checkbox {
	c := &Checkbox{label: label, value: value}
	c.init(c, options)
	return c
}

// Value reports whether the box is checked.
func (c *Checkbox) Value() bool { return c.value }

// SetValue checks or clears the box and posts CheckboxChanged.
func (c *Checkbox) SetValue(value bool) {
	if value != c.value {
		c.value = value
		c.remount()
		c.post(&CheckboxChanged{Checkbox: c, Value: value})
	}
}

// Toggle flips the box.
func (c *Checkbox) Toggle() { c.SetValue(!c.value) }

func (c *Checkbox) nodeKind() string { return "choice" }
func (c *Checkbox) nodeFields() map[string]any {
	return toggleFields("checkbox", c.label, c.value, c.disabled)
}

func (c *Checkbox) onOutcome(outcome map[string]any) {
	if outcome["kind"] == "chosen" {
		c.value = chosenOne(outcome)
		c.post(&CheckboxChanged{Checkbox: c, Value: c.value})
	}
}

// Switch is an on/off switch. Toggling it posts SwitchChanged.
type Switch struct {
	Widget
	value bool
}

// NewSwitch returns a switch.
func NewSwitch(value bool, options ...Option) *Switch {
	s := &Switch{value: value}
	s.init(s, options)
	return s
}

// Value reports whether the switch is on.
func (s *Switch) Value() bool { return s.value }

// SetValue turns the switch on or off and posts SwitchChanged.
func (s *Switch) SetValue(value bool) {
	if value != s.value {
		s.value = value
		s.remount()
		s.post(&SwitchChanged{Switch: s, Value: value})
	}
}

// Toggle flips the switch.
func (s *Switch) Toggle() { s.SetValue(!s.value) }

func (s *Switch) nodeKind() string { return "choice" }
func (s *Switch) nodeFields() map[string]any {
	return toggleFields("switch", "", s.value, s.disabled)
}

func (s *Switch) onOutcome(outcome map[string]any) {
	if outcome["kind"] == "chosen" {
		s.value = chosenOne(outcome)
		s.post(&SwitchChanged{Switch: s, Value: s.value})
	}
}

// ─── RadioSet ──────────────────────────────────────────────────────────────

// RadioSet is a set of mutually exclusive options in the runtime's "set"
// radio mode, one option per row: arrow keys move a cursor, Space, Enter or
// a click presses the option and posts RadioSetChanged, and nothing is
// pressed until then.
type RadioSet struct {
	Widget
	labels []string
	index  int
}

// NewRadioSet returns options with none pressed.
func NewRadioSet(labels []string, options ...Option) *RadioSet {
	r := &RadioSet{labels: append([]string(nil), labels...), index: -1}
	r.init(r, options)
	return r
}

// PressedIndex reports the pressed option, or -1.
func (r *RadioSet) PressedIndex() int { return r.index }

// PressedLabel reports the pressed option's label, or "".
func (r *RadioSet) PressedLabel() string {
	if r.index >= 0 && r.index < len(r.labels) {
		return r.labels[r.index]
	}
	return ""
}

// SetPressedIndex presses an option (-1 for none).
func (r *RadioSet) SetPressedIndex(index int) {
	if index != r.index {
		r.index = index
		r.remount()
	}
}

func (r *RadioSet) nodeKind() string { return "choice" }

func (r *RadioSet) nodeFields() map[string]any {
	items := make([]map[string]any, len(r.labels))
	for index, label := range r.labels {
		items[index] = map[string]any{"key": index + 1, "label": label}
	}
	selected := []int{}
	if r.index >= 0 {
		selected = []int{r.index + 1}
	}
	return map[string]any{"control": "radio", "radio_mode": "set", "rows": max(1, len(r.labels)),
		"items": items, "selected": selected}
}

func (r *RadioSet) onOutcome(outcome map[string]any) {
	if selected := chosen(outcome); outcome["kind"] == "chosen" && len(selected) > 0 {
		index := selected[0] - 1
		if index != r.index && index >= 0 && index < len(r.labels) {
			r.index = index
			r.post(&RadioSetChanged{RadioSet: r, Index: index, Pressed: r.labels[index]})
		}
	}
}

// ─── Select ────────────────────────────────────────────────────────────────

// SelectOption is one Select entry.
type SelectOption struct {
	Label string
	Value any
}

// Select is a drop-down of options. A choice posts SelectChanged.
type Select struct {
	Widget
	options []SelectOption
	index   int
	// Prompt shows while nothing is selected; Floating draws the list
	// over the interface instead of inline.
	Prompt   string
	Floating bool
}

// NewSelect returns a drop-down with nothing selected.
func NewSelect(choices []SelectOption, options ...Option) *Select {
	s := &Select{options: append([]SelectOption(nil), choices...), index: -1, Prompt: "Select"}
	s.init(s, options)
	return s
}

// Selected reports the selected index, or -1.
func (s *Select) Selected() int { return s.index }

// Value reports the selected option's value and whether one is selected.
func (s *Select) Value() (any, bool) {
	if s.index < 0 || s.index >= len(s.options) {
		return nil, false
	}
	return s.options[s.index].Value, true
}

// SetSelected selects an option by index (-1 clears the choice).
func (s *Select) SetSelected(index int) {
	if index != s.index {
		s.index = index
		s.remount()
	}
}

// SetOptions replaces the options and clears the choice.
func (s *Select) SetOptions(choices []SelectOption) {
	s.options = append([]SelectOption(nil), choices...)
	s.index = -1
	s.remount()
}

func (s *Select) nodeKind() string { return "choice" }

func (s *Select) nodeFields() map[string]any {
	items := make([]map[string]any, len(s.options))
	for index, option := range s.options {
		items[index] = map[string]any{"key": index + 1, "label": option.Label}
	}
	selected := []int{}
	if s.index >= 0 {
		selected = []int{s.index + 1}
	}
	fields := map[string]any{"control": "select", "prompt": s.Prompt, "items": items, "selected": selected}
	if s.Floating {
		fields["presentation"] = "floating"
	}
	return fields
}

func (s *Select) onOutcome(outcome map[string]any) {
	switch outcome["kind"] {
	case "chosen":
		if selected := chosen(outcome); len(selected) > 0 && selected[0] >= 1 && selected[0] <= len(s.options) {
			s.index = selected[0] - 1
			s.post(&SelectChanged{Select: s, Index: s.index, Value: s.options[s.index].Value})
		}
	case "select_cleared":
		s.index = -1
		s.post(&SelectChanged{Select: s, Index: -1})
	}
}

// ─── ListView ──────────────────────────────────────────────────────────────

// ListItem is a ListView entry: a label and optional id and data.
type ListItem struct {
	Label string
	ID    string
	Data  any
}

// ListView is a scrolling list. Moving the cursor posts
// ListViewHighlighted; Enter, Space or a click posts ListViewSelected.
type ListView struct {
	Widget
	items []*ListItem
	index int
	// Rows is the visible height; 0 shows every item.
	Rows int
}

// NewListView returns a list of items.
func NewListView(items []*ListItem, options ...Option) *ListView {
	l := &ListView{items: append([]*ListItem(nil), items...), index: -1}
	if len(l.items) > 0 {
		l.index = 0
	}
	l.init(l, options)
	return l
}

// NewListViewOf returns a list of plain labels.
func NewListViewOf(labels []string, options ...Option) *ListView {
	items := make([]*ListItem, len(labels))
	for index, label := range labels {
		items[index] = &ListItem{Label: label}
	}
	return NewListView(items, options...)
}

// Items reports the entries.
func (l *ListView) Items() []*ListItem { return append([]*ListItem(nil), l.items...) }

// Index reports the cursor position, or -1.
func (l *ListView) Index() int { return l.index }

// Len reports the number of entries.
func (l *ListView) Len() int { return len(l.items) }

// Append adds an entry.
func (l *ListView) Append(items ...*ListItem) {
	l.items = append(l.items, items...)
	l.Refresh()
}

// SetItems replaces every entry and resets the cursor.
func (l *ListView) SetItems(items []*ListItem) {
	l.items = append([]*ListItem(nil), items...)
	l.index = -1
	if len(l.items) > 0 {
		l.index = 0
	}
	l.remount()
}

// Clear removes every entry.
func (l *ListView) Clear() { l.SetItems(nil) }

func (l *ListView) nodeKind() string { return "choice" }

func (l *ListView) nodeFields() map[string]any {
	rows := l.Rows
	if rows <= 0 {
		rows = max(1, len(l.items))
	}
	items := make([]map[string]any, len(l.items))
	for index, item := range l.items {
		items[index] = map[string]any{"key": index + 1, "label": item.Label}
	}
	return map[string]any{"control": "list", "rows": rows, "items": items}
}

func (l *ListView) onOutcome(outcome map[string]any) {
	index := -1
	if item, ok := outcome["item"].(float64); ok {
		index = int(item) - 1
	}
	valid := index >= 0 && index < len(l.items)
	switch outcome["kind"] {
	case "cursor":
		var item *ListItem
		if valid {
			item = l.items[index]
		} else {
			index = -1
		}
		l.index = index
		l.post(&ListViewHighlighted{ListView: l, Item: item, Index: index})
	case "activated":
		if valid {
			l.index = index
			l.post(&ListViewSelected{ListView: l, Item: l.items[index], Index: index})
		}
	}
}
