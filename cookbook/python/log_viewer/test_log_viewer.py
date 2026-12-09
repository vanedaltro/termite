"""Headless tests for the log viewer starter.

They drive the app through ``run_test`` with a pilot, so they need no
terminal. The session clock only moves through ``pilot.advance``, which
makes the polling timer deterministic. Run them with pytest or directly:

    python3 test_log_viewer.py

against an installed ``termite-tui``, or against a checkout's build with
``TERMITE_LIBRARY`` and ``PYTHONPATH=bindings/python`` set (see README.md).
"""

from __future__ import annotations

import asyncio
import tempfile
from pathlib import Path
from typing import Awaitable, Callable

from log_viewer import POLL_SECONDS, LogViewer, level_of
from termite_tui.widgets import Select


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


def append(path: Path, text: str) -> None:
    with path.open("a", encoding="utf-8") as handle:
        handle.write(text)


def test_levels_are_read_from_the_line() -> None:
    assert level_of("2024-05-01 DEBUG starting") == 0
    assert level_of("no level here") == 1
    assert level_of("WARNING: disk at 91%") == 2
    assert level_of("FATAL out of memory") == 3


def test_follows_filters_and_pauses_a_file() -> None:
    async def scenario() -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "app.log"
            path.write_text("INFO boot complete\nWARN cache cold\nERROR db timeout\n",
                            encoding="utf-8")
            app = LogViewer(path)
            async with app.run_test(size=(80, 20)) as pilot:
                # The existing contents show at once.
                screen = pilot.screen_text()
                assert "boot complete" in screen and "db timeout" in screen, screen
                assert "3 of 3 lines shown, following" in screen, screen

                # Appended lines arrive on the next poll; an unfinished line waits.
                append(path, "INFO request served\nINFO half a li")
                await pilot.advance(POLL_SECONDS)
                screen = pilot.screen_text()
                assert "request served" in screen and "half a li" not in screen, screen
                append(path, "ne\n")
                await pilot.advance(POLL_SECONDS)
                assert "half a line" in pilot.screen_text()

                # The filter box has focus: typing narrows the view.
                await pilot.type("TIMEOUT")
                screen = pilot.screen_text()
                assert "db timeout" in screen and "boot complete" not in screen, screen
                assert "1 of 5 lines shown" in screen, screen
                for _ in "TIMEOUT":
                    await pilot.press("backspace")
                assert "5 of 5 lines shown" in pilot.screen_text()

                # Pick ERROR in the level drop-down with the keyboard.
                app.query_one("#level", Select).focus()
                await pilot.pause()
                await pilot.press("enter", "down", "down", "down", "enter")
                assert app.min_level == 3
                screen = pilot.screen_text()
                assert "db timeout" in screen and "cache cold" not in screen, screen

                # F2 pauses: new lines wait until following resumes.
                await pilot.press("f2")
                assert "paused" in pilot.screen_text()
                append(path, "ERROR disk full\n")
                await pilot.advance(POLL_SECONDS * 4)
                assert "disk full" not in pilot.screen_text()
                await pilot.press("f2")
                screen = pilot.screen_text()
                assert "disk full" in screen and "following" in screen, screen

                # A truncated (rotated) file is read again from the top.
                path.write_text("ERROR fresh file\n", encoding="utf-8")
                await pilot.advance(POLL_SECONDS)
                assert "fresh file" in pilot.screen_text()

                # F3 clears the history; new lines keep coming.
                await pilot.press("f3")
                screen = pilot.screen_text()
                assert "0 of 0 lines shown" in screen and "fresh file" not in screen, screen

    run(scenario)


def test_demo_stream_without_a_file() -> None:
    async def scenario() -> None:
        app = LogViewer()
        async with app.run_test(size=(80, 20)) as pilot:
            # Step the clock one tick at a time: a single long advance runs
            # an interval timer once, not once per period that passed.
            for _ in range(3):
                await pilot.advance(POLL_SECONDS)
            # One read at mount and one per tick, two lines each.
            assert len(app.lines) == 8, len(app.lines)
            screen = pilot.screen_text()
            assert "demo stream" in screen and "00008" in screen, screen
            await pilot.press("ctrl+q")
        assert app.return_code == 0

    run(scenario)


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} log viewer tests passed")


if __name__ == "__main__":
    main()
