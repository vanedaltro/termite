package tui

import "encoding/json"

// ComposePhase is one step of an input-method composition.
type ComposePhase string

// The composition phases of a Compose input.
const (
	// ComposeStart begins a composition.
	ComposeStart ComposePhase = "start"
	// ComposeUpdate replaces the preedit text and moves its caret.
	ComposeUpdate ComposePhase = "update"
	// ComposeCommit drops the preedit and inserts the text as one edit.
	ComposeCommit ComposePhase = "commit"
	// ComposeCancel drops the preedit.
	ComposeCancel ComposePhase = "cancel"
)

// Text returns the protocol input for committed text that no single key
// carries, such as an emoji, a dictated phrase or an input-method commit
// (ABI 1.141, feature "text_input"). Pass it to App.Inject or a tuitest
// Pilot's Send.
func Text(text string) map[string]any {
	return map[string]any{"kind": "text", "text": text}
}

// Compose returns the protocol input for one input-method composition step
// (ABI 1.141, feature "input_composition"), as a GUI or browser host would
// send it. The focused Input or TextArea shows the preedit at its caret
// with an underline, without changing its value until the commit. caret is
// a byte offset into text at a character boundary; a negative caret puts
// it at the end.
func Compose(phase ComposePhase, text string, caret int) map[string]any {
	input := map[string]any{"kind": "compose", "phase": string(phase), "text": text}
	if caret >= 0 {
		input["caret"] = caret
	}
	return input
}

// Preedit is the open input-method composition of an Input or TextArea.
type Preedit struct {
	// Text is the uncommitted composition text.
	Text string `json:"text"`
	// Caret is the composition caret, a byte offset into Text.
	Caret int `json:"caret"`
}

// Preedit reads the open composition of an Input or TextArea; ok is false
// when none is open.
func (app *App) Preedit(id string) (preedit Preedit, ok bool, err error) {
	err = app.do(func() error {
		key, err := app.key(id)
		if err != nil {
			return err
		}
		reply, err := app.call("widget_state", map[string]any{"key": key})
		if err != nil {
			return err
		}
		var state struct {
			Preedit *Preedit `json:"preedit"`
		}
		if err := json.Unmarshal(reply, &state); err != nil {
			return err
		}
		if state.Preedit != nil {
			preedit, ok = *state.Preedit, true
		}
		return nil
	})
	return preedit, ok, err
}
