"""Input-method composition from Python: Pilot.compose and Pilot.text drive the
preedit of Input and TextArea, which report it through ``preedit`` until the
commit changes their value. Runnable with pytest or as a script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_composition.py
"""

from __future__ import annotations

import asyncio
from typing import Awaitable, Callable, List

from termite_tui.app import App, ComposeResult, on
from termite_tui.testing import SessionPilot, compose_input
from termite_tui.widgets import Input, TextArea


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


class Form(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def __init__(self) -> None:
        super().__init__()
        self.changes: List[str] = []

    def compose(self) -> ComposeResult:
        yield Input("ab", id="name")
        yield TextArea("", id="notes", rows=2)

    @on(Input.Changed)
    def changed(self, message: Input.Changed) -> None:
        self.changes.append(message.value)


def test_compose_shows_the_preedit_and_commits_one_change() -> None:
    async def scenario() -> None:
        app = Form()
        async with app.run_test(size=(12, 4)) as pilot:
            field = app.query_one("#name", Input)
            field.focus()
            await pilot.pause()
            assert await pilot.compose("start")
            assert await pilot.compose("update", "かん")
            assert pilot.screen_text().splitlines()[0].startswith("abかん"), pilot.screen_text()
            assert field.preedit == ("かん", 2)
            # The caret is a character index: on "字", the second character.
            assert await pilot.compose("update", "漢字", caret=1)
            assert field.preedit == ("漢字", 1)
            assert field.value == "ab" and app.changes == []
            assert await pilot.compose("commit", "漢字")
            assert field.preedit is None
            assert field.value == "ab漢字"
            assert app.changes == ["ab漢字"]
            # Committed text that no key carries arrives as one edit.
            assert await pilot.text("🇧🇷")
            assert field.value == "ab漢字🇧🇷"
            assert app.changes == ["ab漢字", "ab漢字🇧🇷"]
    run(scenario)


def test_cancel_and_text_areas() -> None:
    async def scenario() -> None:
        app = Form()
        async with app.run_test(size=(12, 4)) as pilot:
            notes = app.query_one("#notes", TextArea)
            notes.focus()
            await pilot.pause()
            await pilot.compose("update", "ni")
            assert notes.preedit == ("ni", 2)
            await pilot.compose("cancel")
            assert notes.preedit is None and notes.text == ""
            await pilot.compose("update", "に")
            await pilot.compose("commit", "二")
            assert notes.text == "二"
            assert app.query_one("#name", Input).preedit is None
    run(scenario)


def test_synchronous_app_pilot() -> None:
    app = Form()
    with app.headless(size=(12, 4)) as pilot:
        field = app.query_one("#name", Input)
        field.focus()
        pilot.compose("update", "にほん", caret=2)
        assert field.preedit == ("にほん", 2)
        pilot.compose("commit", "日本")
        pilot.text("!")
        assert field.value == "ab日本!" and app.changes == ["ab日本", "ab日本!"]


def test_session_pilot_and_input_shapes() -> None:
    assert compose_input("update", "かな", 1) == {
        "kind": "compose", "phase": "update", "text": "かな", "caret": 3}
    for phase, text, caret in (("finish", "", None), ("update", "ab", 3)):
        try:
            compose_input(phase, text, caret)
        except ValueError:
            pass
        else:
            raise AssertionError((phase, text, caret))
    with SessionPilot(columns=10, rows=2) as pilot:
        pilot.call("submit", root={"kind": "editor", "key": 1, "mode": "field", "value": "a"})
        pilot.call("focus", key=1)
        routed = pilot.compose("update", "に")
        assert routed is not None and routed["target"] == 1, routed
        assert pilot.call("widget_state", key=1)["preedit"] == {"text": "に", "caret": 3}
        assert pilot.call("frame_state")["caret"] == {"column": 3, "row": 0, "width": 1}
        pilot.compose("commit", "二")
        pilot.text("👍🏽")
        state = pilot.call("widget_state", key=1)
        assert state["value"] == "a二👍🏽" and "preedit" not in state, state


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python composition tests passed")


if __name__ == "__main__":
    main()
