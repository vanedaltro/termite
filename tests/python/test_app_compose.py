"""Composition, scene JSON, selectors and stylesheets of the Python application layer.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_compose.py
"""

from __future__ import annotations

import os
import shutil
import tempfile
import time
from pathlib import Path

from termite_tui.app import (
    App, ComposeResult, MountError, NoMatches, StylesheetError, Widget, WrongType,
    match_selector,
)
from termite_tui.app._css import rewrite_type_selectors
from termite_tui.widgets import Button, Footer, Horizontal, Input, Label, Vertical


class Card(Widget):
    DEFAULT_CSS = "Card { height: 3; }"

    def compose(self) -> ComposeResult:
        yield Label("title", classes="title")
        yield Button("Open", id="open")


class Composed(App[None]):
    ENABLE_COMMAND_PALETTE = False

    def compose(self) -> ComposeResult:
        with Vertical(id="main", classes="box wide"):
            yield Label("Hello", id="greeting")
            with Horizontal():
                yield Button("A", id="a", classes="choice")
                yield Button("B", id="b", classes="choice")
        yield Card(id="card")
        yield Footer()


def submitted_root(app: App[None]) -> dict:
    assert app.operation_log is not None
    submits = [op for op in app.operation_log if op["op"] == "submit"]
    assert submits, app.operation_log
    return submits[-1]["root"]


def test_compose_builds_the_scene_json() -> None:
    app = Composed()
    app.operation_log = []
    with app.headless(size=(40, 8)):
        root = submitted_root(app)
    main = root["children"][0]
    assert root["kind"] == "column" and root["classes"] == ["Screen"], root
    assert main == {
        "kind": "column", "key": main["key"], "id": "main",
        "classes": ["Vertical", "Container", "box", "wide"],
        "children": [
            {"kind": "label", "key": main["children"][0]["key"], "id": "greeting",
             "classes": ["Label", "Static"], "text": "Hello"},
            {"kind": "row", "key": main["children"][1]["key"],
             "classes": ["Horizontal", "Container"], "children": [
                 {"kind": "button", "key": main["children"][1]["children"][0]["key"], "id": "a",
                  "classes": ["Button", "choice"], "text": "A",
                  "action": main["children"][1]["children"][0]["key"]},
                 {"kind": "button", "key": main["children"][1]["children"][1]["key"], "id": "b",
                  "classes": ["Button", "choice"], "text": "B",
                  "action": main["children"][1]["children"][1]["key"]},
             ]},
        ],
    }, main
    card = root["children"][1]
    assert card["classes"] == ["Card"] and [c["kind"] for c in card["children"]] == [
        "label", "button"], card
    assert root["children"][2]["kind"] == "footer"
    keys = []

    def collect(node: dict) -> None:
        keys.append(node["key"])
        for child in node.get("children", []):
            collect(child)
    collect(root)
    assert len(keys) == len(set(keys)) and all(isinstance(key, int) for key in keys), keys


def test_queries_match_ids_classes_and_types() -> None:
    app = Composed()
    with app.headless(size=(40, 8)) as pilot:
        assert app.query_one("#greeting", Label).renderable == "Hello"
        assert [b.id for b in app.query(".choice")] == ["a", "b"]
        assert [b.id for b in app.query("Button")] == ["a", "b", "open"]
        assert [b.id for b in app.query(Button)] == ["a", "b", "open"]
        assert [b.id for b in app.query("#main Button")] == ["a", "b"]
        assert [b.id for b in app.query("Horizontal > .choice")] == ["a", "b"]
        assert [w.id for w in app.query("Vertical.box.wide")] == ["main"]
        assert app.query_one("#card").query_one(".title", Label).renderable == "title"
        assert [b.id for b in app.query("#a, #open")] == ["a", "open"]
        assert match_selector("Static", app.query_one("#greeting"))
        try:
            app.query_one("#missing")
        except NoMatches:
            pass
        else:
            raise AssertionError("a missing id must raise NoMatches")
        try:
            app.query_one("#greeting", Button)
        except WrongType:
            pass
        else:
            raise AssertionError("a wrong type must raise WrongType")
        # The protocol's own query sees the same ids and the Python type classes.
        labels = [label.runtime_key for label in app.query(Label)]
        assert len(labels) == 2 and pilot.call("query", selector=".Label")["keys"] == labels


def test_classes_change_with_a_keyed_resubmission() -> None:
    app = Composed()
    app.operation_log = []
    with app.headless(size=(40, 8)) as pilot:
        button = app.query_one("#a", Button)
        key = button.runtime_key
        app.operation_log.clear()
        button.add_class("selected")
        pilot.pause()
        submits = [op for op in app.operation_log if op["op"] == "submit"]
        assert len(submits) == 1, app.operation_log
        assert button.runtime_key == key, "keys stay stable across re-renders"
        assert key in pilot.call("query", selector=".selected")["keys"]
        button.toggle_class("selected")
        pilot.pause()
        assert pilot.call("query", selector=".selected")["keys"] == []
        assert not button.has_class("selected")
        button.display = False
        pilot.pause()
        assert "A" not in pilot.screen_text().split("\n")[1], pilot.screen_text()
        button.display = True
        pilot.pause()
        assert pilot.screen_text().split("\n")[1].startswith("A"), pilot.screen_text()


def test_type_selectors_name_python_widget_classes() -> None:
    names = frozenset({"Input", "Card", "Button"})
    css = """$x: red;
Input, Card > Button:focus { color: $x; }
/* Input stays */ #id Input { width: 1; }
Card { & > .title { bold: true; } Button { color: blue; } }
label { content: "Input"; }
"""
    assert rewrite_type_selectors(css, names) == """$x: red;
.Input, .Card > .Button:focus { color: $x; }
/* Input stays */ #id .Input { width: 1; }
.Card { & > .title { bold: true; } .Button { color: blue; } }
label { content: "Input"; }
"""

    class Styled(App[None]):
        ENABLE_COMMAND_PALETTE = False
        CSS = "Input { width: 10; } Card Label { color: #ff0000; }"

        def compose(self) -> ComposeResult:
            yield Input(id="field")
            yield Card()

    app = Styled()
    app.operation_log = []
    with app.headless(size=(30, 6)) as pilot:
        css = [op for op in app.operation_log if op["op"] == "stylesheet"][-1]["css"]
        # Default CSS comes first, from base classes to subclasses, then the app's CSS.
        assert css.index(".Card { height: 3; }") < css.index(".Input { width: 10; }"), css
        assert ".Card .Label { color: #ff0000; }" in css, css
        title = app.query_one(".title")
        cell = pilot.call("inspect_cell", column=0, row=1)
        assert cell["owner"] == title.runtime_key and cell["foreground"] == 0x01FF0000, cell


def test_invalid_input_is_reported() -> None:
    try:
        Label("x", id="1bad")
    except ValueError:
        pass
    else:
        raise AssertionError("ids must be identifiers")
    try:
        with Vertical():
            pass
    except MountError:
        pass
    else:
        raise AssertionError("containers are context managers only inside compose()")

    class Broken(App[None]):
        CSS = "#x { color: $nope; }"

    try:
        with Broken().headless(size=(10, 3)):
            pass
    except StylesheetError as error:
        assert (error.source, error.line, error.column) == ("Broken.CSS", 1, 13), error
        assert "unknown stylesheet variable" in str(error), error
    else:
        raise AssertionError("a stylesheet diagnostic must raise StylesheetError")


def test_css_path_reloads_when_watched() -> None:
    directory = Path(tempfile.mkdtemp(prefix="termite-css-"))
    try:
        sheet = directory / "app.tcss"
        sheet.write_text("#greeting { color: #ff0000; }\n", encoding="utf-8")

        class Reloading(App[None]):
            ENABLE_COMMAND_PALETTE = False
            CSS_PATH = str(sheet)

            def compose(self) -> ComposeResult:
                yield Label("Hello", id="greeting")

        app = Reloading(watch_css=True)
        with app.headless(size=(10, 2)) as pilot:
            assert pilot.call("inspect_cell", column=0, row=0)["foreground"] == 0x01FF0000
            sheet.write_text("#greeting { color: #00ff00; }\n", encoding="utf-8")
            os.utime(sheet, (time.time() + 5, time.time() + 5))
            app._css_next_check = float("-inf")
            pilot.pause()
            assert pilot.call("inspect_cell", column=0, row=0)["foreground"] == 0x0100FF00
            # A broken edit keeps the last valid rules and reports the error.
            sheet.write_text("#greeting { color: $nope; }\n", encoding="utf-8")
            os.utime(sheet, (time.time() + 10, time.time() + 10))
            app._css_next_check = float("-inf")
            pilot.pause()
            assert pilot.call("inspect_cell", column=0, row=0)["foreground"] == 0x0100FF00
            notes = pilot.call("notifications")
            assert notes and notes[-1]["title"] == "Stylesheet error", notes
    finally:
        shutil.rmtree(directory)


def test_toggle_dark_without_a_theme_switches_every_token() -> None:
    from termite_tui.app import DEFAULT_TOKENS

    class Untitled(App[None]):
        ENABLE_COMMAND_PALETTE = False
        BINDINGS = [("d", "toggle_dark", "Dark")]
        CSS = """
        #panel { background: $panel; color: $boost; }
        #surface { background: $surface; color: $accent; }
        """

        def compose(self) -> ComposeResult:
            yield Label("panel", id="panel")
            yield Label("surface", id="surface")

    light = {"panel": 0x01E5EBF3, "boost": 0x01DBE5F1, "surface": 0x01FFFFFF,
             "accent": 0x0100796B, "background": 0x01F5F7FA}

    def colors(pilot: object, row: int) -> tuple:
        cell = pilot.call("inspect_cell", column=0, row=row)  # type: ignore[attr-defined]
        return cell["background"], cell["foreground"]

    app = Untitled()
    with app.headless(size=(12, 2)) as pilot:
        assert colors(pilot, 0) == (DEFAULT_TOKENS["panel"], DEFAULT_TOKENS["boost"])
        assert colors(pilot, 1) == (DEFAULT_TOKENS["surface"], DEFAULT_TOKENS["accent"])
        pilot.press("d")
        assert pilot.call("theme_state")["name"] == "light"
        assert colors(pilot, 0) == (light["panel"], light["boost"]), hex(colors(pilot, 0)[0])
        assert colors(pilot, 1) == (light["surface"], light["accent"])
        tokens = pilot.call("theme_state")["tokens"]
        assert {name: tokens[name] for name in light} == light, tokens
        pilot.press("d")
        assert colors(pilot, 0) == (DEFAULT_TOKENS["panel"], DEFAULT_TOKENS["boost"])


def test_mount_and_remove_change_the_tree() -> None:
    app = Composed()
    with app.headless(size=(40, 8)) as pilot:
        row = app.query_one("Horizontal")
        row.mount(Button("C", id="c"), before=0)
        pilot.pause()
        assert [b.id for b in row.query(Button)] == ["c", "a", "b"]
        assert pilot.screen_text().split("\n")[1].startswith("C"), pilot.screen_text()
        app.query_one("#c").remove()
        app.query_one("#a").remove()
        pilot.pause()
        assert [b.id for b in row.query(Button)] == ["b"]
        assert pilot.screen_text().split("\n")[1].startswith("B"), pilot.screen_text()


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app composition tests passed")


if __name__ == "__main__":
    main()
