"""Record the frames the Python example apps draw for the shared parity scripts.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_app_parity.py

Each `tests/parity/<app>.json` script drives the Python app headless and
every frame (the start, then one per step) must match `<app>.frames`. The Go
ports under `bindings/go/examples/ui_*` replay the same scripts and compare
with the same files, so both languages draw identical cells, styles
included. Set TERMITE_UPDATE_SNAPSHOTS=1 to record the frames again.
"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path
from typing import Any, Callable, Dict, List

ROOT = Path(__file__).resolve().parents[2]
PARITY = ROOT / "tests" / "parity"
sys.path.insert(0, str(ROOT / "examples" / "python"))

import app_counter  # noqa: E402
import app_stopwatch  # noqa: E402
import app_todo  # noqa: E402


def frames(app: Any, script: Dict[str, Any],
           on_advance: Callable[[float], None] = lambda seconds: None) -> str:
    """Run ``script`` and return every frame, each after a ``== step`` line."""
    out: List[str] = []
    with app.headless(size=(script["columns"], script["rows"])) as pilot:
        out.append("== start\n" + pilot.snapshot_text())
        for index, step in enumerate(script["steps"], 1):
            if "press" in step:
                pilot.press(step["press"])
            elif "type" in step:
                pilot.type(step["type"])
            elif "paste" in step:
                pilot.paste(step["paste"])
            elif "click" in step:
                pilot.click(step["click"])
            elif "input" in step:
                pilot.send(step["input"])
            elif "advance" in step:
                on_advance(float(step["advance"]))
                pilot.advance(float(step["advance"]))
            else:
                raise ValueError(f"unknown step {step!r}")
            out.append(f"== step {index}\n" + pilot.snapshot_text())
    return "".join(out)


def check(name: str, text: str) -> None:
    path = PARITY / f"{name}.frames"
    update = os.environ.get("TERMITE_UPDATE_SNAPSHOTS", "").lower() in ("1", "true", "yes", "always")
    if update or not path.exists():
        path.write_text(text, encoding="utf-8")
        return
    stored = path.read_text(encoding="utf-8")
    if stored != text:
        want, got = stored.split("== "), text.split("== ")
        for index, (expected, actual) in enumerate(zip(want, got)):
            assert expected == actual, f"{name} frame {index - 1} differs:\n{expected}\n{actual}"
        raise AssertionError(f"{name}: {len(want) - 1} stored frames, {len(got) - 1} drawn")


def script(name: str) -> Dict[str, Any]:
    loaded: Dict[str, Any] = json.loads((PARITY / f"{name}.json").read_text(encoding="utf-8"))
    return loaded


def test_the_counter_frames() -> None:
    check("counter", frames(app_counter.Counter(), script("counter")))


def test_the_todo_frames() -> None:
    check("todo", frames(app_todo.Todo(), script("todo")))


class FakeClock:
    def __init__(self) -> None:
        self.now = 1000.0

    def __call__(self) -> float:
        return self.now

    def advance(self, seconds: float) -> None:
        self.now += seconds


def test_the_stopwatch_frames() -> None:
    clock = FakeClock()
    original = app_stopwatch.clock
    app_stopwatch.clock = clock
    try:
        check("stopwatch", frames(app_stopwatch.StopwatchApp(), script("stopwatch"), clock.advance))
    finally:
        app_stopwatch.clock = original


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python app parity tests passed")


if __name__ == "__main__":
    main()
