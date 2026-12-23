# /// script
# requires-python = ">=3.11"
# dependencies = ["termite-tui>=1.0"]
# ///
"""A three-step sign-up wizard that validates each step before moving on.

Run it with pipx, which reads the dependency list above and installs
``termite-tui`` into a throwaway environment:

    pipx run form_wizard.py

Fill in the account step, choose a plan, review the answers and submit.
Tab moves between fields, Enter on a button presses it, Ctrl+N and Ctrl+B
go to the next and previous step, and Escape cancels. When you submit, the
answers are printed as JSON, ready to pipe into another program.

All steps are composed once and the inactive ones are hidden with
``widget.display = False``, so going back keeps everything typed so far.
"""

from __future__ import annotations

import json
import re
from typing import Any, Dict, List, Optional, Tuple

from termite_tui.app import App, Binding, ComposeResult, on
from termite_tui.widgets import (
    Button, Checkbox, Footer, Header, Horizontal, Input, Label, Markdown, Select, Vertical,
)

STEPS = ["Account", "Plan", "Review"]
PLANS = ["Free", "Team", "Enterprise"]
# Deliberately simple: something@something.something, without spaces.
EMAIL = re.compile(r"^[^@\s]+@[^@\s]+\.[^@\s]+$")


class Wizard(App[Dict[str, Any]]):
    """Exits with the collected answers, or None when cancelled."""

    TITLE = "Sign up"
    CSS = """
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
    """
    BINDINGS = [
        Binding("ctrl+n", "next", "Next"),
        Binding("ctrl+b", "back", "Back"),
    ]

    def __init__(self) -> None:
        super().__init__()
        self.step = 0

    def compose(self) -> ComposeResult:
        yield Header()
        yield Label("", id="progress")
        with Vertical(id="step-0", classes="step"):
            yield Label("Your name", classes="field-label")
            yield Input(placeholder="Ada Lovelace", id="name")
            yield Label("Email address", classes="field-label")
            yield Input(placeholder="ada@example.com", id="email")
        with Vertical(id="step-1", classes="step"):
            yield Label("Plan", classes="field-label")
            yield Select([(plan, plan) for plan in PLANS], value="Free", id="plan")
            yield Label("Seats (1 to 500)", classes="field-label")
            yield Input("1", type="integer", max_length=3, id="seats")
            yield Checkbox("Send me product news", id="news")
        with Vertical(id="step-2", classes="step"):
            yield Markdown("", id="summary")
        yield Label("", id="error")
        with Horizontal(id="nav"):
            yield Button("Back", id="back")
            yield Button("Next", id="next")
        yield Footer()

    def on_mount(self) -> None:
        self.show_step(0)

    # Answers and validation ------------------------------------------------

    def answers(self) -> Dict[str, Any]:
        """Collect the current values of every field."""
        seats = self.query_one("#seats", Input).value
        return {
            "name": self.query_one("#name", Input).value.strip(),
            "email": self.query_one("#email", Input).value.strip(),
            "plan": self.query_one("#plan", Select).value,
            "seats": int(seats) if seats.isdigit() else None,
            "newsletter": self.query_one("#news", Checkbox).value,
        }

    def problems(self, step: int) -> List[Tuple[str, str]]:
        """Return ``(field selector, message)`` for each problem on a step."""
        answers = self.answers()
        found = []
        if step == 0:
            if not answers["name"]:
                found.append(("#name", "enter your name"))
            if not EMAIL.match(answers["email"]):
                found.append(("#email", "enter a valid email address"))
        elif step == 1:
            seats = answers["seats"]
            if seats is None or not 1 <= seats <= 500:
                found.append(("#seats", "seats must be between 1 and 500"))
            elif answers["plan"] == "Free" and seats > 1:
                found.append(("#plan", "the Free plan has one seat"))
        return found

    # Navigation ------------------------------------------------------------

    def show_step(self, step: int, focus: Optional[str] = None) -> None:
        self.step = step
        for index in range(len(STEPS)):
            self.query_one(f"#step-{index}").display = index == step
        self.query_one("#progress", Label).update(
            f"Step {step + 1} of {len(STEPS)}: {STEPS[step]}")
        self.query_one("#back", Button).disabled = step == 0
        last = step == len(STEPS) - 1
        self.query_one("#next", Button).label = "Submit" if last else "Next"
        if last:
            self.query_one("#summary", Markdown).update(self.summary())
        self.query_one("#error", Label).update("")
        # Put the cursor where the user will type next.
        target = focus or {0: "#name", 1: "#plan", 2: "#next"}[step]
        self.query_one(target).focus()

    def summary(self) -> str:
        answers = self.answers()
        news = "yes" if answers["newsletter"] else "no"
        return (f"- **Name:** {answers['name']}\n"
                f"- **Email:** {answers['email']}\n"
                f"- **Plan:** {answers['plan']}, {answers['seats']} seat(s)\n"
                f"- **Newsletter:** {news}\n\n"
                "Press *Submit* to create the account, or *Back* to change something.\n")

    @on(Button.Pressed, "#next")
    def action_next(self) -> None:
        problems = self.problems(self.step)
        if problems:
            # Stay on the step, say what to fix and focus the first field to fix.
            messages = "; ".join(message for _, message in problems)
            self.query_one("#error", Label).update(f"Please {messages}.")
            self.query_one(problems[0][0]).focus()
            return
        if self.step == len(STEPS) - 1:
            self.exit(self.answers())
        else:
            self.show_step(self.step + 1)

    @on(Button.Pressed, "#back")
    def action_back(self) -> None:
        if self.step > 0:
            self.show_step(self.step - 1)

    @on(Input.Submitted)
    def field_submitted(self, message: Input.Submitted) -> None:
        """Enter in a field moves on: to the next field, or to the next step."""
        following = {"name": "#email", "seats": "#news"}
        if message.input.id in following:
            self.query_one(following[message.input.id]).focus()
        else:
            self.action_next()


if __name__ == "__main__":
    result = Wizard().run()
    if result is not None:
        print(json.dumps(result, indent=2))
