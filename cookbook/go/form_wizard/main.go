// Command form_wizard is a three-step sign-up wizard that validates each
// step before moving on. It is a starter for the Termite ui package.
//
//	go run .
//
// Fill in the account step, choose a plan, review the answers and submit.
// Tab moves between fields, Enter on a button presses it, Ctrl+N and Ctrl+B
// go to the next and previous step, and Escape cancels. When you submit,
// the answers are printed as JSON, ready to pipe into another program.
//
// All steps are composed once and the inactive ones are hidden with
// SetDisplay(false), so going back keeps everything typed so far.
package main

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/signal"
	"regexp"
	"strconv"
	"strings"

	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

// Steps names the wizard's steps in order.
var Steps = []string{"Account", "Plan", "Review"}

// Plans are the choices of the plan drop-down.
var Plans = []string{"Free", "Team", "Enterprise"}

// email is deliberately simple: something@something.something, without spaces.
var email = regexp.MustCompile(`^[^@\s]+@[^@\s]+\.[^@\s]+$`)

// Answers is what the wizard collects; Run returns it when the user submits.
type Answers struct {
	Name       string `json:"name"`
	Email      string `json:"email"`
	Plan       string `json:"plan"`
	Seats      int    `json:"seats"`
	Newsletter bool   `json:"newsletter"`
}

// problem is one thing to fix: the field to focus and what to say.
type problem struct{ field, message string }

// Wizard is the app. Step is the index of the visible step.
type Wizard struct {
	ui.App
	Step int
}

// NewWizard returns a wizard on its first step.
func NewWizard() *Wizard {
	w := &Wizard{}
	w.Title = "Sign up"
	return w
}

// CSS spaces the steps out and frames the fields.
func (w *Wizard) CSS() string {
	return `
#progress { height: 1; color: $accent; bold: true; margin: 1 2; }
.step { height: 1fr; padding: 0 2; }
.field-label { height: 1; color: $muted; }
Input { height: 3; border: round $panel; margin-bottom: 1; }
Input:focus { border: round $accent; }
#plan { width: 24; margin-bottom: 1; }
#summary { height: 1fr; }
#error { height: 1; color: $error; padding: 0 2; }
#nav { height: 1; padding: 0 2; margin-bottom: 1; }
#nav Button { width: 14; margin-right: 2; }
`
}

// Bindings move between steps from anywhere, including inside a field.
func (w *Wizard) Bindings() []ui.Binding {
	return []ui.Binding{ui.Bind("ctrl+n", "next", "Next"), ui.Bind("ctrl+b", "back", "Back")}
}

// Compose builds every step at once; ShowStep hides all but one.
func (w *Wizard) Compose(c *ui.Composer) {
	label := func(text string) *ui.Label { return ui.NewLabel(text, ui.Classes("field-label")) }
	c.Add(ui.NewHeader())
	c.Add(ui.NewLabel("", ui.ID("progress")))
	c.With(ui.NewVertical(ui.ID("step-0"), ui.Classes("step")), func() {
		c.Add(label("Your name"), ui.NewInput("", "Ada Lovelace", ui.ID("name")))
		c.Add(label("Email address"), ui.NewInput("", "ada@example.com", ui.ID("email")))
	})
	c.With(ui.NewVertical(ui.ID("step-1"), ui.Classes("step")), func() {
		choices := make([]ui.SelectOption, len(Plans))
		for index, plan := range Plans {
			choices[index] = ui.SelectOption{Label: plan, Value: plan}
		}
		plan := ui.NewSelect(choices, ui.ID("plan"))
		plan.SetSelected(0)
		seats := ui.NewInput("1", "", ui.ID("seats"))
		seats.Type, seats.MaxLength = "integer", 3
		c.Add(label("Plan"), plan, label("Seats (1 to 500)"), seats)
		c.Add(ui.NewCheckbox("Send me product news", false, ui.ID("news")))
	})
	c.With(ui.NewVertical(ui.ID("step-2"), ui.Classes("step")), func() {
		c.Add(ui.NewMarkdown("", ui.ID("summary")))
	})
	c.Add(ui.NewLabel("", ui.ID("error")))
	c.With(ui.NewHorizontal(ui.ID("nav")), func() {
		c.Add(ui.NewButton("Back", ui.ID("back")), ui.NewButton("Next", ui.ID("next")))
	})
	c.Add(ui.NewFooter())
}

// OnMount shows the first step.
func (w *Wizard) OnMount() { w.ShowStep(0) }

// Answers collects the current values of every field.
func (w *Wizard) Answers() Answers {
	plan, _ := ui.MustQueryOne[*ui.Select](w, "#plan").Value()
	planName, _ := plan.(string)
	seats, err := strconv.Atoi(ui.MustQueryOne[*ui.Input](w, "#seats").Value())
	if err != nil {
		seats = 0 // empty or not a number: caught by validation
	}
	return Answers{
		Name:       strings.TrimSpace(ui.MustQueryOne[*ui.Input](w, "#name").Value()),
		Email:      strings.TrimSpace(ui.MustQueryOne[*ui.Input](w, "#email").Value()),
		Plan:       planName,
		Seats:      seats,
		Newsletter: ui.MustQueryOne[*ui.Checkbox](w, "#news").Value(),
	}
}

// problems reports what is wrong with a step's answers (nothing when valid).
func (w *Wizard) problems(step int) []problem {
	answers := w.Answers()
	var found []problem
	switch step {
	case 0:
		if answers.Name == "" {
			found = append(found, problem{"#name", "enter your name"})
		}
		if !email.MatchString(answers.Email) {
			found = append(found, problem{"#email", "enter a valid email address"})
		}
	case 1:
		if answers.Seats < 1 || answers.Seats > 500 {
			found = append(found, problem{"#seats", "seats must be between 1 and 500"})
		} else if answers.Plan == "Free" && answers.Seats > 1 {
			found = append(found, problem{"#plan", "the Free plan has one seat"})
		}
	}
	return found
}

// ShowStep makes step the visible one and focuses its first control.
func (w *Wizard) ShowStep(step int) {
	w.Step = step
	for index := range Steps {
		ui.MustQueryOne[*ui.Vertical](w, fmt.Sprintf("#step-%d", index)).SetDisplay(index == step)
	}
	ui.MustQueryOne[*ui.Label](w, "#progress").Update(fmt.Sprintf("Step %d of %d: %s", step+1, len(Steps), Steps[step]))
	ui.MustQueryOne[*ui.Button](w, "#back").SetDisabled(step == 0)
	last := step == len(Steps)-1
	next := ui.MustQueryOne[*ui.Button](w, "#next")
	if last {
		next.SetLabel("Submit")
		ui.MustQueryOne[*ui.Markdown](w, "#summary").Update(w.summary())
	} else {
		next.SetLabel("Next")
	}
	ui.MustQueryOne[*ui.Label](w, "#error").Update("")
	// Put the cursor where the user will type next.
	w.focus([]string{"#name", "#plan", "#next"}[step])
}

// focus moves keyboard focus to the widget that matches selector.
func (w *Wizard) focus(selector string) { w.SetFocus(ui.MustQueryOne[ui.Element](w, selector)) }

func (w *Wizard) summary() string {
	a := w.Answers()
	news := "no"
	if a.Newsletter {
		news = "yes"
	}
	return fmt.Sprintf("- **Name:** %s\n- **Email:** %s\n- **Plan:** %s, %d seat(s)\n- **Newsletter:** %s\n\n"+
		"Press *Submit* to create the account, or *Back* to change something.\n",
		a.Name, a.Email, a.Plan, a.Seats, news)
}

// Next validates the step, then moves on or, on the last step, exits
// with the answers.
func (w *Wizard) Next() {
	if problems := w.problems(w.Step); len(problems) > 0 {
		// Stay on the step, say what to fix and focus the first field to fix.
		messages := make([]string, len(problems))
		for index, p := range problems {
			messages[index] = p.message
		}
		ui.MustQueryOne[*ui.Label](w, "#error").Update("Please " + strings.Join(messages, "; ") + ".")
		w.focus(problems[0].field)
		return
	}
	if w.Step == len(Steps)-1 {
		w.Exit(w.Answers())
	} else {
		w.ShowStep(w.Step + 1)
	}
}

// Back returns to the previous step.
func (w *Wizard) Back() {
	if w.Step > 0 {
		w.ShowStep(w.Step - 1)
	}
}

// Actions run the Ctrl+N and Ctrl+B bindings.
func (w *Wizard) Actions() ui.Actions {
	return ui.Actions{"next": func(...any) { w.Next() }, "back": func(...any) { w.Back() }}
}

// Handlers wire the buttons, and Enter in a field moves to the next field
// or, in the last field of a step, to the next step.
func (w *Wizard) Handlers() []ui.Handler {
	following := map[string]string{"name": "#email", "seats": "#news"}
	return []ui.Handler{
		ui.On("#next", func(_ *ui.Context, _ *ui.ButtonPressed) { w.Next() }),
		ui.On("#back", func(_ *ui.Context, _ *ui.ButtonPressed) { w.Back() }),
		ui.On("", func(_ *ui.Context, m *ui.InputSubmitted) {
			if selector, ok := following[m.Input.ID()]; ok {
				w.focus(selector)
			} else {
				w.Next()
			}
		}),
	}
}

func main() {
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()
	result, err := ui.Run(ctx, NewWizard())
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	if answers, ok := result.(Answers); ok {
		out, _ := json.MarshalIndent(answers, "", "  ")
		fmt.Println(string(out))
	}
}
