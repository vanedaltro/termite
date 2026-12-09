"""Headless tests for the form wizard starter.

They drive the wizard through ``run_test`` with a pilot, the way a user
would: typing, pressing Enter and Tab, and clicking buttons. Run them with
pytest or directly:

    python3 test_form_wizard.py

against an installed ``termite-tui``, or against a checkout's build with
``TERMITE_LIBRARY`` and ``PYTHONPATH=bindings/python`` set (see README.md).
"""

from __future__ import annotations

import asyncio
from typing import Awaitable, Callable

from form_wizard import Wizard
from termite_tui.widgets import Input


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


def test_each_step_is_validated_and_the_answers_are_returned() -> None:
    async def scenario() -> None:
        app = Wizard()
        async with app.run_test(size=(70, 26)) as pilot:
            assert "Step 1 of 3: Account" in pilot.screen_text()

            # Next with empty fields stays on the step and says why.
            await pilot.click("#next")
            screen = pilot.screen_text()
            assert app.step == 0, app.step
            assert "Please enter your name; enter a valid email address." in screen, screen

            # Enter in the name field moves to the email field.
            await pilot.type("Ada Lovelace")
            await pilot.press("enter")
            assert app.focused is app.query_one("#email")
            await pilot.type("ada@example")
            await pilot.press("enter")
            assert app.step == 0 and "valid email address" in pilot.screen_text()
            await pilot.type(".com")
            await pilot.press("enter")
            screen = pilot.screen_text()
            assert app.step == 1 and "Step 2 of 3: Plan" in screen, screen
            assert "Ada Lovelace" not in screen, "the account step is hidden"

            # Five seats are not allowed on the Free plan.
            await pilot.press("tab")
            assert app.focused is app.query_one("#seats")
            await pilot.press("backspace")
            await pilot.type("5")
            await pilot.click("#next")
            assert app.step == 1 and "the Free plan has one seat" in pilot.screen_text()

            # Open the plan drop-down and choose Team.
            app.query_one("#plan").focus()
            await pilot.pause()
            await pilot.press("enter", "down", "enter")
            await pilot.click("#news")
            await pilot.press("ctrl+n")
            screen = pilot.screen_text()
            assert app.step == 2, screen
            assert "Plan: Team, 5 seat(s)" in screen and "Newsletter: yes" in screen, screen

            # Going back keeps what was typed.
            await pilot.press("ctrl+b")
            assert app.step == 1 and app.query_one("#seats", Input).value == "5"
            await pilot.press("ctrl+n")

            # Submit is focused on the review step; Enter presses it.
            assert app.focused is app.query_one("#next")
            await pilot.press("enter")
        assert app.return_value == {
            "name": "Ada Lovelace", "email": "ada@example.com", "plan": "Team", "seats": 5,
            "newsletter": True,
        }, app.return_value

    run(scenario)


def test_escape_cancels_without_answers() -> None:
    async def scenario() -> None:
        app = Wizard()
        async with app.run_test(size=(70, 26)) as pilot:
            await pilot.type("Grace")
            await pilot.press("escape")
        assert app.return_value is None

    run(scenario)


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} form wizard tests passed")


if __name__ == "__main__":
    main()
