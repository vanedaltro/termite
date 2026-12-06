"""Snapshot tests of the Python application layer's example apps.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_snapshots.py

The counter and the to-do port must draw the same frames as
`examples/python/counter_scene.py` and `examples/python/todo.py`, which drive
the scene protocol by hand; the to-do list also matches the Rust tutorial's
snapshot files. The stopwatch and Markdown browser proof apps are checked
against stored snapshots at fixed sizes.
"""

from __future__ import annotations

import asyncio
import sys
from pathlib import Path
from typing import Any, Dict, List

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "examples" / "python"))

import app_counter  # noqa: E402
import app_markdown_browser  # noqa: E402
import app_stopwatch  # noqa: E402
import app_todo  # noqa: E402
import counter_scene  # noqa: E402
import todo  # noqa: E402
from termite_tui import Session  # noqa: E402
from termite_tui.testing import NEVER, assert_snapshot  # noqa: E402

RUST_SNAPSHOTS = ROOT / "crates" / "termite" / "tests" / "snapshots"
SCRIPT: List[Dict[str, Any]] = [
    {"kind": "paste", "text": "Book the dentist"}, todo.key("enter"),
    todo.key("tab"), todo.key("tab"), todo.key("enter"),
    todo.key("tab"), todo.key("tab"), todo.key("enter"),
    todo.key("tab"), todo.key("tab")]


def test_the_counter_example() -> None:
    app = app_counter.Counter()
    with app.headless(size=(40, 6)) as pilot:
        assert_snapshot(pilot, "app_counter_start")
        pilot.press("+", "+")
        assert app.count == 2
        assert_snapshot(pilot, "app_counter_two")
        pilot.click("#dec")
        assert app.count == 1 and pilot.screen_text().startswith("1 ")
        pilot.press("q")
    assert app.return_value is None and not app.is_running


def pointer(column: int, row: int) -> List[Dict[str, Any]]:
    return [{"kind": "pointer", "column": column, "row": row, "pointer": {"down": "left"}},
            {"kind": "pointer", "column": column, "row": row, "pointer": {"up": "left"}}]


COUNTER_SCRIPT: List[Dict[str, Any]] = [
    {"kind": "key", "key": {"character": "+"}, "phase": "press"},
    {"kind": "key", "key": {"character": "+"}, "phase": "press"},
    *pointer(0, 1), todo.key("tab"), *pointer(20, 1), *pointer(20, 1), *pointer(0, 1)]


def test_the_counter_draws_the_hand_written_frames() -> None:
    expected = []
    with Session(headless=True, columns=40, rows=6) as session:
        manual = counter_scene.Counter(session)
        manual.start()
        expected.append(manual.call("snapshot_text")["text"])
        for interaction in COUNTER_SCRIPT:
            manual.call("inject_interaction", input=interaction)
            manual.step(0)
            expected.append(manual.call("snapshot_text")["text"])
    app = app_counter.Counter()
    with app.headless(size=(40, 6)) as pilot:
        actual = [pilot.snapshot_text()]
        for interaction in COUNTER_SCRIPT:
            pilot.send(interaction)
            actual.append(pilot.snapshot_text())
    assert len(expected) == len(actual) == len(COUNTER_SCRIPT) + 1
    for step, (want, got) in enumerate(zip(expected, actual)):
        assert want == got, f"frame {step} differs:\n{want}\n{got}"
    assert app.count == manual.count == 2, (app.count, manual.count)


def test_the_todo_port_draws_the_hand_written_frames() -> None:
    expected = []
    with Session(headless=True, columns=64, rows=18) as session:
        manual = todo.Todo(session)
        manual.start()
        expected.append(manual.call("snapshot_text")["text"])
        for interaction in SCRIPT:
            manual.call("inject_interaction", input=interaction)
            manual.step(0)
            expected.append(manual.call("snapshot_text")["text"])
        tasks = [(task["title"], task["done"]) for task in manual.tasks]
    app = app_todo.Todo()
    with app.headless(size=(64, 18)) as pilot:
        actual = [pilot.snapshot_text()]
        for interaction in SCRIPT:
            pilot.send(interaction)
            actual.append(pilot.snapshot_text())
        for step, (want, got) in enumerate(zip(expected, actual)):
            assert want == got, f"frame {step} differs:\n{want}\n{got}"
        assert [(task.title, task.done) for task in app.query(app_todo.Task)] == tasks, tasks


def test_the_todo_port_matches_the_rust_tutorial_snapshots() -> None:
    app = app_todo.Todo()
    with app.headless(size=(64, 18)) as pilot:
        assert_snapshot(pilot, "todo_start")
        for interaction in SCRIPT[:2]:
            pilot.send(interaction)
        pilot.assert_snapshot("tutorial_4_added", directory=RUST_SNAPSHOTS, update=NEVER)
        for interaction in SCRIPT[2:]:
            pilot.send(interaction)
        pilot.assert_snapshot("tutorial_4_scripted", directory=RUST_SNAPSHOTS, update=NEVER)
        pilot.press("escape")
    assert not app.is_running or app._exit


class FakeClock:
    """A clock the stopwatch test moves together with the session clock."""

    def __init__(self) -> None:
        self.now = 1000.0

    def __call__(self) -> float:
        return self.now


def test_the_stopwatch_app() -> None:
    clock = FakeClock()
    app_stopwatch.clock = clock
    app = app_stopwatch.StopwatchApp()
    with app.headless(size=(64, 24)) as pilot:
        assert len(app.query(app_stopwatch.Stopwatch)) == 3
        assert_snapshot(pilot, "stopwatch_start")
        first, second, _ = app.query(app_stopwatch.Stopwatch)
        pilot.click(".start")
        assert first.has_class("started") and not second.has_class("started")

        def advance(seconds: float) -> None:
            clock.now += seconds
            pilot.advance(seconds)

        advance(3.25)
        assert first.query_one(app_stopwatch.TimeDisplay).value == "00:00:03.25"
        assert_snapshot(pilot, "stopwatch_running")
        pilot.click(".stop")
        advance(10)
        display = first.query_one(app_stopwatch.TimeDisplay)
        assert display.value == "00:00:03.25" and not first.has_class("started")
        pilot.click(".start")
        advance(3725.5)
        assert display.value == "01:02:08.75", display.value
        pilot.click(".stop")
        pilot.click(".reset")
        assert display.value == "00:00:00.00"
        pilot.press("a")
        assert len(app.query(app_stopwatch.Stopwatch)) == 4
        pilot.press("r")
        pilot.press("r")
        assert len(app.query(app_stopwatch.Stopwatch)) == 2
        assert pilot.call("theme_state")["name"] != "light"
        pilot.press("d")
        assert pilot.call("theme_state")["name"] == "light"
        assert_snapshot(pilot, "stopwatch_light")
        pilot.press("q")
    assert not app.is_running


async def browse_markdown() -> None:
    root = Path(__file__).resolve().parent / "markdown_docs"
    app = app_markdown_browser.MarkdownBrowser(root)
    async with app.run_test(size=(90, 18)) as pilot:
        assert_snapshot(pilot, "markdown_browser_start")
        await pilot.press("down", "right")                    # expand guides/
        tree = app.query_one("#files", app_markdown_browser.Tree)
        assert [child.label for child in tree.root.children[0].children] == ["setup.md"]
        await pilot.press("down", "down", "enter")             # README.md
        await pilot.wait_for_workers()
        assert app.current == root / "README.md" and app.sub_title == "README.md"
        toc = app.query_one("#toc", app_markdown_browser.ListView)
        assert [item.label.strip() for item in toc.items] == ["Welcome", "Install", "Usage"]
        assert_snapshot(pilot, "markdown_browser_readme")
        await pilot.press("tab", "tab", "down", "down", "enter")  # Contents: Usage
        lines = pilot.screen_text().splitlines()
        assert lines[3].startswith("│  ▾ guides/") and "│ Usage " in lines[2], lines
        assert_snapshot(pilot, "markdown_browser_heading")
        app.query_one("#document").focus()
        await pilot.press("home", "right", "enter")             # the setup guide link
        await pilot.wait_for_workers()
        assert app.current == root / "guides" / "setup.md", app.current
        assert app.sub_title == "guides/setup.md"
        assert_snapshot(pilot, "markdown_browser_link")
        await pilot.press("b")
        await pilot.wait_for_workers()
        assert app.current == root / "README.md" and not app.history
        await pilot.press("t", "f")
        assert not app.query_one("#toc").display and not app.query_one("#files").display
        await pilot.press("q")


def test_the_markdown_browser() -> None:
    asyncio.run(browse_markdown())


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app snapshot tests passed")


if __name__ == "__main__":
    main()
