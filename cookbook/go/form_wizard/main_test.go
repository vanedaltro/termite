package main

import (
	"strings"
	"testing"

	"github.com/vanedaltro/termite/bindings/go/tui/tuitest"
	"github.com/vanedaltro/termite/bindings/go/tui/ui"
)

func expectOnScreen(t *testing.T, pilot *tuitest.AppPilot, texts ...string) {
	t.Helper()
	screen := pilot.ScreenText()
	for _, text := range texts {
		if !strings.Contains(screen, text) {
			t.Fatalf("%q is not on the screen:\n%s", text, screen)
		}
	}
}

func expectFocus(t *testing.T, wizard *Wizard, selector string) {
	t.Helper()
	if want := ui.MustQueryOne[ui.Element](wizard, selector); wizard.Focused() != want {
		t.Fatalf("focus is on %v, want %s", wizard.Focused(), selector)
	}
}

// The test drives the wizard as a user would: typing, Enter and Tab, and
// clicking buttons.
func TestEachStepIsValidatedAndTheAnswersAreReturned(t *testing.T) {
	wizard := NewWizard()
	pilot := tuitest.RunTest(t, wizard, 70, 26)
	expectOnScreen(t, pilot, "Step 1 of 3: Account")

	// Next with empty fields stays on the step, says why and focuses the name.
	pilot.Click("#next")
	expectOnScreen(t, pilot, "Please enter your name; enter a valid email address.")
	expectFocus(t, wizard, "#name")

	// Enter in the name field moves to the email field.
	pilot.Type("Ada Lovelace")
	pilot.Press("enter")
	expectFocus(t, wizard, "#email")
	pilot.Type("ada@example")
	pilot.Press("enter")
	if wizard.Step != 0 {
		t.Fatal("an invalid email address was accepted")
	}
	pilot.Type(".com")
	pilot.Press("enter")
	expectOnScreen(t, pilot, "Step 2 of 3: Plan")
	if strings.Contains(pilot.ScreenText(), "Ada Lovelace") {
		t.Fatal("the account step is still shown")
	}

	// Five seats are not allowed on the Free plan.
	pilot.Press("tab")
	expectFocus(t, wizard, "#seats")
	pilot.Press("backspace")
	pilot.Type("5")
	pilot.Click("#next")
	expectOnScreen(t, pilot, "the Free plan has one seat")

	// The plan drop-down has focus now: open it and choose Team.
	expectFocus(t, wizard, "#plan")
	pilot.Press("enter", "down", "enter")
	pilot.Click("#news")
	pilot.Press("ctrl+n")
	if wizard.Step != 2 {
		t.Fatalf("still on step %d:\n%s", wizard.Step, pilot.ScreenText())
	}
	expectOnScreen(t, pilot, "Plan: Team, 5 seat(s)", "Newsletter: yes")

	// Going back keeps what was typed.
	pilot.Press("ctrl+b")
	if seats := ui.MustQueryOne[*ui.Input](wizard, "#seats").Value(); wizard.Step != 1 || seats != "5" {
		t.Fatalf("step %d, seats %q", wizard.Step, seats)
	}
	pilot.Press("ctrl+n")

	// Submit has focus on the review step; Enter presses it.
	expectFocus(t, wizard, "#next")
	pilot.Press("enter")
	result, err := pilot.Close()
	if err != nil {
		t.Fatal(err)
	}
	want := Answers{Name: "Ada Lovelace", Email: "ada@example.com", Plan: "Team", Seats: 5, Newsletter: true}
	if result != want {
		t.Fatalf("result %#v", result)
	}
}

func TestEscapeCancelsWithoutAnswers(t *testing.T) {
	pilot := tuitest.RunTest(t, NewWizard(), 70, 26)
	pilot.Type("Grace")
	pilot.Press("escape")
	if !pilot.Exited() {
		t.Fatal("escape did not exit")
	}
	if result, err := pilot.Close(); err != nil || result != nil {
		t.Fatalf("result %#v, error %v", result, err)
	}
}
