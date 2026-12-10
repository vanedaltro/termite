"""Live series and big text through the Python binding, runnable with pytest or as a script.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_live_series.py
"""

from termite_tui.authoring import big_text, chart_points, column
from termite_tui.testing import SessionPilot

LIVE_CHART = {
    "key": 2, "kind": "chart",
    "presentation": {
        "rows": 6,
        "x": {"min": 0, "max": 10},
        "y": {"min": 0, "max": 4, "ticks": ["0", "4"]},
        "legend": None,
        "live": {"capacity": 3, "follow": True, "time_labels": "elapsed", "tick_count": 2},
        "datasets": [{"name": "cpu", "kind": "line", "points": []}],
    },
}


def test_appended_points_slide_the_live_chart():
    with SessionPilot(columns=14, rows=7) as pilot:
        pilot.call("submit", root=column(1, LIVE_CHART, big_text(3, "ok")))
        reply = pilot.call("append_chart_points", key=2, dataset="cpu",
                           points=chart_points([(0, 0), (5, 4), (10, 0)]))
        assert reply == {"length": 3, "dropped": 0}, reply
        assert pilot.screen_text().split("\n")[:6] == [
            "4│     ··     ",
            " │   ··  ··   ",
            " │ ··      ·· ",
            "0│·          ·",
            " └────────────",
            "  -10s     now",
        ]
        # The capacity of three drops the oldest point.
        reply = pilot.call("append_chart_points", key=2, dataset=0, points=chart_points([(15, 4)]))
        assert reply == {"length": 3, "dropped": 1}, reply
        state = pilot.call("widget_state", key=2)
        # The state also reports the plot and axes (ABI 1.134).
        live = {key: state.get(key) for key in ("kind", "x", "datasets")}
        assert live == {"kind": "chart", "x": [5.0, 15.0],
                        "datasets": [{"kind": "line", "points": 3, "newest": [15.0, 4.0]}]}, state
        assert state["axes"]["x"]["min"] == 5.0, state


def test_big_text_draws_large_digits_and_falls_back():
    with SessionPilot(columns=12, rows=5) as pilot:
        pilot.call("stylesheet", css="big_text { glyph-color: #ff0000; }")
        pilot.call("submit", root=big_text(1, "12", align="center"))
        assert pilot.screen_text().split("\n") == [
            "   █  ███   ",
            "  ██    █   ",
            "   █  ███   ",
            "   █  █     ",
            "  ███ ███   ",
        ]
        assert pilot.call("inspect_cell", column=3, row=0)["foreground"] == 0x01FF0000
        assert pilot.call("set_big_text", key=1, text="12:34:56") == {"changed": True}
        assert pilot.screen_text().split("\n")[0] == "  12:34:56  "
        assert pilot.call("widget_state", key=1)["fallback"] is True


if __name__ == "__main__":
    test_appended_points_slide_the_live_chart()
    test_big_text_draws_large_digits_and_falls_back()
    print("Python live series and big text tests passed")
