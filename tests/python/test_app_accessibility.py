"""Accessibility from Python: widget overrides (accessible_name, role, live,
hidden), App.announce, the reduced-motion property, run(screen_reader=...,
host_preferences=...), the pilots' accessibility helpers and snapshots, and
the low-level Session helpers. Runnable with pytest or as a script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_accessibility.py
"""

from __future__ import annotations

import asyncio
import os
import tempfile
from pathlib import Path
from typing import Any, Awaitable, Callable, Dict, Iterator, List, Optional

from termite_tui import Session
from termite_tui.app import Accessible, App, ComposeResult
from termite_tui.testing import NEVER, SessionPilot, SnapshotMismatch, assert_accessibility_snapshot
from termite_tui.widgets import Button, Checkbox, Label, Sparkline, Static

SNAPSHOTS = Path(__file__).resolve().parent / "snapshots"


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


class Player(App[None]):
    """A media bar whose buttons are icons, named for screen readers."""

    TITLE = "Player"
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        yield Button("▶", id="play", accessible_name="Play",
                     accessible_description="Starts the current track")
        yield Button("★", id="favourite", accessible_name="Add to favourites")
        yield Static("Ready", id="status", live="polite")
        yield Static("────────", id="divider", accessible_hidden=True)
        yield Sparkline([1, 4, 2, 8], id="level", columns=4, accessible_name="Input level",
                        role="img")


def nodes_by_id(tree: Dict[str, Any]) -> Dict[str, Dict[str, Any]]:
    return {str(node["id"]): node for node in tree["nodes"]}


def test_keyword_arguments_name_and_describe_icon_buttons() -> None:
    app = Player()
    with app.headless((40, 6)) as pilot:
        play = pilot.accessible("#play")
        assert (play["role"], play["name"], play["description"]) == \
            ("button", "Play", "Starts the current track"), play
        assert pilot.accessible("#favourite")["name"] == "Add to favourites"
        status = pilot.accessible("#status")
        assert (status["role"], status["live"]) == ("text", "polite"), status
        level = pilot.accessible("#level")
        assert (level["role"], level["name"]) == ("img", "Input level"), level
        divider = app.query_one("#divider")
        assert divider.accessible_hidden and divider.runtime_key is not None
        assert str(divider.runtime_key) not in nodes_by_id(pilot.accessibility_tree())
        assert pilot.accessibility_text() == (
            "Screen: Player\nbutton Play\nbutton Add to favourites\n"
            "Focus: button Play, 1 of 2 controls\n"), pilot.accessibility_text()
        # Rendering never changes: the icons are still what is painted.
        assert pilot.screen_text().splitlines()[0].startswith("▶")


def test_properties_update_the_mounted_tree() -> None:
    app = Player()
    with app.headless((40, 6)) as pilot:
        button = app.query_one("#favourite", Button)
        assert (button.accessible_name, button.role, button.live) == \
            ("Add to favourites", None, None)
        button.accessible_name = "Remove from favourites"
        button.accessible_description = "In your favourites"
        pilot.pause()
        node = pilot.accessible(button)
        assert (node["name"], node["description"]) == \
            ("Remove from favourites", "In your favourites"), node
        status = app.query_one("#status")
        status.role = "status"
        status.live = "assertive"
        pilot.pause()
        assert (pilot.accessible(status)["role"], pilot.accessible(status)["live"]) == \
            ("status", "assertive")
        button.accessible_hidden = True
        pilot.pause()
        assert str(button.runtime_key) not in nodes_by_id(pilot.accessibility_tree())
        button.accessible = Accessible()
        pilot.pause()
        assert pilot.accessible(button)["name"] == "★"


def test_relations_and_the_full_override() -> None:
    class Form(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Label("Saves a copy to disk", id="hint")
            yield Button("💾", id="save")

        def on_mount(self) -> None:
            save = self.query_one("#save")
            save.accessible = Accessible(name="Save", described_by=self.query_one("#hint"),
                                         role_description="toolbar button")

    app = Form()
    with app.headless((40, 4)) as pilot:
        hint = app.query_one("#hint")
        node = pilot.accessible("#save")
        assert node["relations"] == {"described_by": [str(hint.runtime_key)]}, node
        assert node["role_description"] == "toolbar button", node
        assert node["name"] == "Save", node


def test_invalid_overrides_are_refused_before_they_reach_the_runtime() -> None:
    for build in (lambda: Button("x", role="banana"), lambda: Button("x", live="loud"),
                  lambda: Accessible(role="push-button")):
        try:
            build()
        except ValueError:
            pass
        else:
            raise AssertionError("an unknown role or live value was accepted")
    try:
        Button("x", **{"accessible_label": "x"})  # type: ignore[arg-type]
    except TypeError:
        pass
    else:
        raise AssertionError("an unknown accessibility keyword was accepted")
    widget = Static("x")
    try:
        widget.role = "nope"
    except ValueError:
        pass
    else:
        raise AssertionError("the role setter accepted an unknown role")
    assert widget.role is None


def test_widgets_without_overrides_submit_unchanged_nodes() -> None:
    class Plain(App[None]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Button("OK", id="ok")
            yield Checkbox("Remember", id="remember")

    app = Plain()
    app.operation_log = []
    with app.headless((30, 4)):
        pass

    def walk(node: Dict[str, Any]) -> Iterator[Dict[str, Any]]:
        yield node
        for child in node.get("children", []):
            yield from walk(child)

    submitted = [entry["root"] for entry in app.operation_log if entry["op"] == "submit"]
    assert submitted and not any("accessible" in node for root in submitted
                                 for node in walk(root)), submitted


def test_announce_reaches_the_events_and_the_transcript() -> None:
    app = Player()
    with app.headless((40, 6)) as pilot:
        pilot.accessibility_events()
        app.announce("Track saved")
        app.announce("Disk full", assertive=True)
        announcements = pilot.accessibility_events()["announcements"]
        assert [(entry["text"], entry["politeness"]) for entry in announcements] == \
            [("Track saved", "polite"), ("Disk full", "assertive")], announcements
        try:
            app.announce("")
        except ValueError:
            pass
        else:
            raise AssertionError("an empty announcement was accepted")
    app = Player()
    with app.headless((40, 6), screen_reader=True) as pilot:
        assert app.screen_reader and app.reduced_motion
        outline = [line["text"] for line in pilot.screen_reader_transcript()]
        # The outline describes the mounted screen, not the empty one the app
        # measured before mounting.
        assert outline == ["Screen: Player", "button Play", "button Add to favourites",
                           "Focus: button Play, 1 of 2 controls"], outline
        pilot.press("tab")
        app.announce("Disk full", assertive=True)
        pilot.pause()
        lines = pilot.screen_reader_transcript()
        assert [line["text"] for line in lines] == \
            ["Alert: Disk full", "button Add to favourites, 2 of 2 controls"], lines


def test_reduced_motion_property() -> None:
    app = Player()
    assert not app.reduced_motion
    app.reduced_motion = True
    assert app.reduced_motion
    with app.headless((40, 6)) as pilot:
        assert app.reduced_motion and pilot.call("reduced_motion") == {"enabled": True}
        app.reduced_motion = False
        assert not app.reduced_motion
        assert pilot.call("reduced_motion") == {"enabled": False}
    assert not Player().reduced_motion


def run_headless_reading_preferences(**options: Any) -> List[bool]:
    class Probe(App[List[bool]]):
        ENABLE_COMMAND_PALETTE = False

        def compose(self) -> ComposeResult:
            yield Label("probe")

        def on_mount(self) -> None:
            self.exit([self.reduced_motion, self.screen_reader])

    result = Probe().run(headless=True, size=(20, 3), **options)
    assert result is not None
    return result


def test_host_preferences_are_read_only_when_asked_for() -> None:
    saved = {name: os.environ.get(name)
             for name in ("TERMITE_ACCESSIBILITY", "TERMITE_SCREEN_READER")}
    try:
        os.environ["TERMITE_ACCESSIBILITY"] = "reduced-motion"
        os.environ["TERMITE_SCREEN_READER"] = "1"
        assert run_headless_reading_preferences() == [False, False]
        assert run_headless_reading_preferences(host_preferences=True) == [True, True]
        os.environ["TERMITE_SCREEN_READER"] = "0"
        assert run_headless_reading_preferences(host_preferences=True) == [True, False]
        assert run_headless_reading_preferences(screen_reader=True) == [True, True]
    finally:
        for name, value in saved.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value


def test_run_test_pilot_snapshots_and_screen_reader() -> None:
    async def body() -> None:
        app = Player()
        async with app.run_test(size=(40, 6)) as pilot:
            pilot.assert_accessibility_snapshot("a11y_player", directory=SNAPSHOTS,
                                                update=NEVER)
            await pilot.press("tab")
            assert pilot.accessible("#favourite")["states"]["focused"] is True
        app = Player()
        async with app.run_test(size=(40, 6), screen_reader=True) as pilot:
            assert pilot.screen_reader_transcript()[0]["text"] == "Screen: Player"
            await pilot.press("tab")
            assert [line["text"] for line in pilot.screen_reader_transcript()] == \
                ["button Add to favourites, 2 of 2 controls"]
    run(body)


def test_accessibility_snapshot_mismatches_and_records() -> None:
    with tempfile.TemporaryDirectory() as folder, SessionPilot(columns=20, rows=2) as pilot:
        pilot.call("set_title", title="Snap")
        pilot.call("submit", root={"kind": "button", "key": 1, "text": "★", "action": 1,
                                   "accessible": {"name": "Star"}})
        try:
            assert_accessibility_snapshot(pilot, "star", directory=folder, update=NEVER)
        except SnapshotMismatch as missing:
            assert Path(folder, "star.a11y.txt.new").exists(), missing
        else:
            raise AssertionError("a missing snapshot passed")
        pilot.assert_accessibility_snapshot("star", directory=folder, update="new")
        stored = Path(folder, "star.a11y.txt").read_text(encoding="utf-8")
        assert stored == "Screen: Snap\nbutton Star\nFocus: button Star, 1 of 1 controls\n", stored
        # Trees compare as JSON values, whatever the formatting of the file.
        tree = Path(folder, "star.a11y.json")
        tree.write_text(tree.read_text(encoding="utf-8").replace("\n", "").replace("  ", ""),
                        encoding="utf-8")
        pilot.assert_accessibility_snapshot("star", directory=folder, update=NEVER)
        pilot.call("update", changes=[{"key": 1, "property": "text", "value": "☆"}])
        pilot.call("submit", root={"kind": "button", "key": 1, "text": "☆", "action": 1,
                                   "accessible": {"name": "Unstar"}})
        try:
            pilot.assert_accessibility_snapshot("star", directory=folder, update=NEVER)
        except SnapshotMismatch as changed:
            assert "-button Star" in changed.diff and "+button Unstar" in changed.diff, changed
        else:
            raise AssertionError("a changed name passed")


def test_low_level_session_helpers() -> None:
    with Session(headless=True, columns=20, rows=3) as session:
        session.runtime('{"op":"submit","root":{"kind":"button","key":7,"text":"✕",'
                        '"action":1,"accessible":{"name":"Close"}}}')
        tree = session.accessibility_tree(bounds=False)
        assert tree["focus"] == 7 and tree["nodes"][1]["name"] == "Close", tree
        assert "bounds" not in session.accessibility_tree(root=7)["nodes"][0]
        tree = session.accessibility_tree(root=7, bounds=True)
        assert tree["nodes"][0]["bounds"] == [0, 0, 20, 3]
        assert session.accessibility_text(width=12).startswith("Screen:\nTermite\nbutton Close\n")
        assert session.accessibility_text().startswith("Screen: Termite\nbutton Close\n")
        assert session.accessibility_events()["announcements"] == []
        session.announce("Closed", assertive=True)
        announced: List[Optional[str]] = [entry["text"] for entry in
                                          session.accessibility_events()["announcements"]]
        assert announced == ["Closed"], announced
        assert not session.reduced_motion
        session.reduced_motion = True
        assert session.reduced_motion
        assert not session.screen_reader
        session.screen_reader = True
        assert session.screen_reader
        lines = session.screen_reader_transcript()
        assert lines[0] == {"kind": "screen", "text": "Screen: Termite"}, lines


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python accessibility tests passed")


if __name__ == "__main__":
    main()
