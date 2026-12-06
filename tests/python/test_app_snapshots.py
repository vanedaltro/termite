"""Snapshot tests of the Python application layer's example apps.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_snapshots.py

The to-do port must draw the same frames as `examples/python/todo.py`, which
drives the scene protocol by hand, and so the same snapshot files as the Rust
tutorial.
"""

from __future__ import annotations

import sys
from pathlib import Path
from typing import Any, Dict, List

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "examples" / "python"))

import app_counter  # noqa: E402
import app_todo  # noqa: E402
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


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app snapshot tests passed")


if __name__ == "__main__":
    main()
