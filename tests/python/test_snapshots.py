"""Snapshot tests for the Python binding, runnable with pytest or as a script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_snapshots.py

The to-do tests compare the Python tutorial app with the snapshots that the
Rust tutorial's tests store in crates/termite/tests/snapshots, which proves
that both produce byte-identical snapshot files for the same scene.
"""

import json
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "examples" / "python"))

import todo  # noqa: E402
from termite_tui import Session  # noqa: E402
from termite_tui.testing import (  # noqa: E402
    ALWAYS, NEVER, NEW, SessionPilot, SnapshotMismatch, SnapshotMissing, assert_snapshot,
    check_snapshot, clusters, snapshot_text, update_mode,
)

RUST_SNAPSHOTS = ROOT / "crates" / "termite" / "tests" / "snapshots"
GREETING = """termite snapshot v1 8x3
-- text
|Hi      |
|there   |
|        |
-- styles
|AABBBBBB|
|CCCCCBBB|
|BBBBBBBB|
-- legend
A fg=#67e8c0 bg=default bold
B fg=default bg=default
C fg=white bg=default
"""


def greeting(text):
    """The same scene as the Rust snapshot tests' greeting."""
    pilot = SessionPilot(columns=8, rows=3)
    pilot.call("submit", root={"kind": "column", "key": 1, "children": [
        {"kind": "label", "key": 2, "text": "Hi",
         "style": {"foreground": 0x0167e8c0, "background": 0, "bold": True}},
        {"kind": "label", "key": 3, "text": text},
    ]})
    return pilot


class Scratch:
    """A temporary snapshot directory."""

    def __enter__(self):
        self.path = Path(tempfile.mkdtemp(prefix="termite-snapshots-"))
        return self.path

    def __exit__(self, *_):
        shutil.rmtree(self.path)


def files(directory):
    return sorted(path.name for path in directory.iterdir())


def todo_app(session, script):
    app = todo.Todo(session)
    app.start()
    for interaction in script:
        app.call("inject_interaction", input=interaction)
        app.step(0)
    return app


SCRIPT = [{"kind": "paste", "text": "Book the dentist"}, todo.key("enter"),
          todo.key("tab"), todo.key("tab"), todo.key("enter"),
          todo.key("tab"), todo.key("tab"), todo.key("enter"),
          todo.key("tab"), todo.key("tab")]


def test_snapshot_text_matches_the_rust_encoding():
    with greeting("there") as pilot:
        assert snapshot_text(pilot) == GREETING
        # Byte-identical to the file the Rust macro test stores for the same scene.
        assert_snapshot(pilot, "snapshot_testing_greeting", directory=RUST_SNAPSHOTS, update=NEVER)
        assert pilot.screen_text() == "Hi      \nthere   \n        "


def test_the_todo_app_matches_the_rust_tutorial_snapshots():
    with Session(headless=True, columns=64, rows=18) as session:
        app = todo_app(session, SCRIPT[:2])
        assert len(app.tasks) == 4
        assert_snapshot(session, "tutorial_4_added", directory=RUST_SNAPSHOTS, update=NEVER)
    with Session(headless=True, columns=64, rows=18) as session:
        todo_app(session, SCRIPT)
        assert_snapshot(session, "tutorial_4_scripted", directory=RUST_SNAPSHOTS, update=NEVER)
        stored = (RUST_SNAPSHOTS / "tutorial_4_scripted.snap").read_bytes()
        assert snapshot_text(session).encode("utf-8") == stored


def test_the_default_directory_is_next_to_the_test_file():
    with Session(headless=True, columns=64, rows=18) as session:
        todo_app(session, [])
        assert_snapshot(session, "todo_start")
    assert (Path(__file__).parent / "snapshots" / "todo_start.snap").is_file()


def test_a_stored_snapshot_matches_and_removes_review_files():
    with Scratch() as directory, greeting("there") as pilot:
        assert check_snapshot(pilot, "greeting", directory=directory, update=NEW) == "created"
        (directory / "greeting.snap.new").write_text("stale")
        (directory / "greeting.diff.html").write_text("stale")
        assert check_snapshot(pilot, "greeting", directory=directory, update=NEVER) == "matched"
        assert files(directory) == ["greeting.snap"]
        assert (directory / "greeting.snap").read_text() == GREETING
        pilot.assert_snapshot("greeting", directory=directory, update=NEVER)


def test_a_mismatch_raises_the_cell_diff_and_writes_a_report():
    with Scratch() as directory:
        with greeting("there") as pilot:
            assert_snapshot(pilot, "greeting", directory=directory, update=NEW)
        with greeting("thete") as pilot:
            try:
                assert_snapshot(pilot, "greeting", directory=directory, update=NEW)
            except SnapshotMismatch as error:
                mismatch = error
            else:
                raise AssertionError("a changed frame must not match")
        assert isinstance(mismatch, AssertionError)
        assert mismatch.differing_cells == 1
        assert mismatch.diff == (
            "1 cell differs in 1 row\n@@ row 1 @@\n- |there   |\n+ |thete   |\n      ^\n")
        assert "snapshot `greeting` does not match" in str(mismatch)
        assert "TERMITE_UPDATE_SNAPSHOTS=1" in str(mismatch)
        assert files(directory) == ["greeting.diff.html", "greeting.snap", "greeting.snap.new"]
        assert "|there   |" in (directory / "greeting.snap").read_text()
        assert "|thete   |" in mismatch.new_path.read_text()
        report = mismatch.report_path.read_text()
        assert report.startswith("<!doctype html>")
        assert report.count('class="d"') == 2
        assert '<span class="d" style="color:#ffffff;">t</span>' in report


def test_update_mode_always_replaces_a_different_snapshot():
    with Scratch() as directory:
        with greeting("there") as pilot:
            check_snapshot(pilot, "greeting", directory=directory, update=NEW)
        with greeting("thete") as pilot:
            assert check_snapshot(pilot, "greeting", directory=directory,
                                  update=ALWAYS) == "updated"
            assert files(directory) == ["greeting.snap"]
            assert "|thete   |" in (directory / "greeting.snap").read_text()
            assert check_snapshot(pilot, "greeting", directory=directory,
                                  update=NEVER) == "matched"


def test_a_missing_snapshot_is_refused_or_recorded_by_mode():
    with Scratch() as directory, greeting("there") as pilot:
        try:
            check_snapshot(pilot, "fresh", directory=directory, update=NEVER)
        except SnapshotMissing as error:
            assert "snapshot `fresh` is missing" in str(error)
        else:
            raise AssertionError("a missing snapshot must fail in never mode")
        assert files(directory) == ["fresh.snap.new"]
        assert check_snapshot(pilot, "fresh", directory=directory, update=NEW) == "created"
        assert files(directory) == ["fresh.snap"]


def test_the_environment_selects_the_update_mode():
    cases = [
        (None, None, NEW), ("", None, NEW), ("auto", None, NEW), (None, "true", NEVER),
        (None, "1", NEVER), (None, "false", NEW), (None, "0", NEW), ("1", "true", ALWAYS),
        ("always", None, ALWAYS), ("YES", None, ALWAYS), ("new", "true", NEW),
        ("0", None, NEVER), ("never", None, NEVER),
    ]
    for update, ci, mode in cases:
        # `update_mode()` with no arguments reads the environment instead.
        if update is None and ci is None:
            continue
        assert update_mode(update, ci) == mode, (update, ci)


def test_invalid_names_are_rejected():
    with Scratch() as directory, greeting("x") as pilot:
        for name in ["", "../escape", "a/b", ".hidden", "sp ace"]:
            try:
                check_snapshot(pilot, name, directory=directory, update=ALWAYS)
            except ValueError:
                pass
            else:
                raise AssertionError(name)
        assert files(directory) == []


def test_svg_companions_are_stored_and_compared():
    with Scratch() as directory, greeting("there") as pilot:
        check_snapshot(pilot, "greeting", directory=directory, svg=True, update=NEW)
        assert files(directory) == ["greeting.snap", "greeting.svg"]
        assert (directory / "greeting.svg").read_text() == pilot.call("snapshot_svg")["svg"]
        (directory / "greeting.svg").write_text("<svg/>")
        try:
            check_snapshot(pilot, "greeting", directory=directory, svg=True, update=NEW)
        except SnapshotMismatch as error:
            assert "the SVG rendering differs" in str(error)
        else:
            raise AssertionError("a changed SVG must not match")


def test_snapshots_are_deterministic_across_sessions_and_clocks():
    def scene(advance):
        with SessionPilot(columns=30, rows=2) as pilot:
            pilot.call("submit", root={
                "kind": "header", "key": 1, "options": {}, "clock": {"format": "%H:%M:%S"}})
            pilot.advance(advance)
            return snapshot_text(pilot)

    first, second = scene(0), scene(0)
    assert first == second
    assert "00:00:00" in first, first
    assert scene(61) == scene(61)
    assert "00:01:01" in scene(61)


FORM = {"kind": "column", "key": 1, "children": [
    {"kind": "editor", "mode": "field", "key": 2, "id": "name",
     "options": {"placeholder": "Name"}},
    {"kind": "button", "key": 3, "id": "save", "text": "Save", "action": 7},
]}


def test_the_pilot_types_presses_and_clicks():
    with SessionPilot(columns=20, rows=4) as pilot:
        pilot.call("submit", root=FORM)
        pilot.call("focus", key=2)
        assert len(pilot.type("Ada")) == 3
        assert pilot.screen_text().startswith("Ada ")
        assert pilot.press("enter")["target"] == 2
        events = iter(lambda: pilot.call("poll_widget"), None)
        assert any(event["outcome"].get("event") == {"submitted": "Ada"} for event in events)
        clicks = pilot.click("#save")
        assert len(clicks) == 2
        assert {"kind": "action", "action": 7} in [routed["outcome"] for routed in clicks]
        assert pilot.click_point(3) == (9, 1)
        assert pilot.press("shift+tab")["target"] == 3
        assert pilot.call("draw")["focus"] == 2
        try:
            pilot.click("#missing")
        except LookupError:
            pass
        else:
            raise AssertionError("a selector without matches must fail")


def test_the_pilot_types_multi_character_clusters_as_text_inputs():
    # The standard-library segmenter agrees with every corpus line.
    manifest = json.loads((ROOT / "tests" / "fixtures" / "text-corpus" / "manifest.json")
                          .read_text(encoding="utf-8"))
    for entry in manifest["entries"]:
        expected = [grapheme["text"] for grapheme in entry["graphemes"]]
        assert clusters(entry["text"]) == expected, entry["id"]
    typed = "a\U0001F44D\U0001F3FDé\U0001F1EF\U0001F1F5b"
    with SessionPilot(columns=20, rows=2) as pilot:
        pilot.call("submit", root={"kind": "editor", "mode": "field", "key": 2})
        pilot.call("focus", key=2)
        routed = pilot.type(typed)
        kinds = [entry["input"]["kind"] for entry in routed]
        assert kinds == ["key", "text", "text", "text", "key"], kinds
        assert routed[1]["input"]["text"] == "\U0001F44D\U0001F3FD"
        state = pilot.call("widget_state", key=2)
        assert state["value"] == typed
        assert state["cursor_grapheme"] == 5


def test_the_pilot_pastes_and_resizes():
    with SessionPilot(columns=20, rows=4) as pilot:
        pilot.call("submit", root=FORM)
        pilot.call("focus", key=2)
        pilot.paste("Grace")
        assert pilot.screen_text().startswith("Grace")
        pilot.resize(12, 3)
        assert snapshot_text(pilot).startswith("termite snapshot v1 12x3\n")


def test_chart_scenes_match_the_rust_snapshots():
    """Candlestick and pie scenes match the files the Rust chart tests store."""
    with SessionPilot(columns=7, rows=6) as pilot:
        pilot.call("submit", root={"kind": "chart", "key": 1, "presentation": {
            "rows": 6, "x": {"min": 0, "max": 2}, "y": {"min": 0, "max": 5}, "legend": None,
            "datasets": [{"kind": "candlestick", "candles": [
                {"x": 0, "open": 1, "high": 4, "low": 0, "close": 3, "volume": 2},
                {"x": 1, "open": 4, "high": 5, "low": 1, "close": 2, "volume": 4},
                {"x": 2, "open": 2, "high": 4, "low": 0, "close": 2},
            ]}],
        }})
        assert_snapshot(pilot, "chart_candlestick", directory=RUST_SNAPSHOTS, update=NEVER)
        state = pilot.call("widget_state", key=1)
        assert state["datasets"][0]["doji"] == 1, state
    with SessionPilot(columns=30, rows=10) as pilot:
        pilot.call("submit", root={
            "kind": "pie", "key": 1, "rows": 10, "hole": 0.6, "center_label": "52",
            "other_threshold": 0.1, "slices": [
                {"label": "CPU", "value": 30, "style": {"foreground": 260}},
                {"label": "IO", "value": 20}, {"label": "a", "value": 1},
                {"label": "b", "value": 1},
            ]})
        assert_snapshot(pilot, "pie_chart_donut", directory=RUST_SNAPSHOTS, update=NEVER)
        state = pilot.call("widget_state", key=1)
        assert [s["label"] for s in state["slices"]] == ["CPU", "IO", "Other"], state
        assert state["slices"][2]["merged"] == 2
        try:
            pilot.call("submit", root={"kind": "pie", "key": 1, "rows": 10,
                                       "slices": [{"label": "zero", "value": 0}]})
        except Exception:  # noqa: BLE001 - the binding raises its own error type
            pass
        else:
            raise AssertionError("a zero slice must be rejected")
        assert_snapshot(pilot, "pie_chart_donut", directory=RUST_SNAPSHOTS, update=NEVER)


def main():
    tests =[(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python snapshot tests passed")


if __name__ == "__main__":
    main()
