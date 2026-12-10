"""The Python system monitor example through the scene protocol.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_monitor.py

``examples/python/monitor.py`` simulates the same machine as the Rust
``system_monitor`` example, so at the same clock its screen matches the
Rust snapshot cell for cell.
"""

import sys
from datetime import datetime, timezone
from pathlib import Path

from termite_tui.testing import SessionPilot

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "examples" / "python"))

import monitor  # noqa: E402


def rust_screen(name):
    """The text rows of a snapshot stored by the Rust tests."""
    lines = (ROOT / "crates/termite/tests/snapshots" / f"{name}.snap").read_text().split("\n")
    rows = int(lines[0].rsplit("x", 1)[1])
    return "\n".join(line[1:-1] for line in lines[2:2 + rows])


def mounted(columns, rows):
    pilot = SessionPilot(columns=columns, rows=rows)
    pilot.call("set_wall_time", time=datetime.fromtimestamp(monitor.FIXED_CLOCK, timezone.utc).isoformat())
    app = monitor.Monitor(pilot.call)
    app.mount()
    return pilot, app


def test_the_python_port_matches_the_rust_example():
    for (columns, rows), name in (((120, 44), "system_monitor_wide"), ((72, 32), "system_monitor_narrow")):
        pilot, _ = mounted(columns, rows)
        with pilot:
            assert pilot.screen_text() == rust_screen(name), pilot.screen_text()


def test_new_seconds_are_appended_with_the_live_push_op():
    pilot, app = mounted(120, 44)
    with pilot:
        state = pilot.call("widget_state", key=monitor.NET_CHART)
        assert [dataset["points"] for dataset in state["datasets"]] == [62, 62, 62], state
        assert state["datasets"][0]["newest"][0] == 0.0, state
        # The next second appends one point per series; the window keeps 62.
        pilot.advance(1)
        assert app.tick()
        state = pilot.call("widget_state", key=monitor.NET_CHART)
        assert [dataset["newest"][0] for dataset in state["datasets"]] == [1.0, 1.0, 1.0], state
        assert pilot.call("widget_state", key=monitor.CLOCK)["text"] == "10:22:09"
        assert "up 3d 04:12:01" in pilot.screen_text()
        assert not app.tick()
        # The second after that rebuilds the dashboard from the simulation.
        pilot.advance(1)
        assert app.tick()
        assert pilot.call("widget_state", key=monitor.NET_CHART)["datasets"][0]["newest"][0] == 2.0


def test_keys_toggle_help_sort_and_pause():
    pilot, app = mounted(120, 44)
    with pilot:
        for key, action in (("?", monitor.HELP), ("s", monitor.SORT), (" ", monitor.PAUSE)):
            routed = pilot.press(key)
            assert routed["outcome"] == {"kind": "action", "action": action}, routed
            assert not app.act(action)
        screen = pilot.screen_text()
        assert "close this help" in screen and "PAUSED" in screen, screen
        pilot.advance(5)
        assert not app.tick()
        assert app.act(monitor.QUIT)


if __name__ == "__main__":
    test_the_python_port_matches_the_rust_example()
    test_new_seconds_are_appended_with_the_live_push_op()
    test_keys_toggle_help_sort_and_pause()
    print("Python system monitor tests passed")
