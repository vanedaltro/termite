"""Chart annotations, log scales and a second Y axis through the Python binding.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_chart_axes.py

The scene is the one the Rust tests in crates/termite/tests/chart_axes.rs
build with the Rust API, so both APIs must draw the same cells (ABI 1.134).
"""

from termite_tui import TermiteError
from termite_tui.testing import SessionPilot

ANNOTATED = {
    "kind": "chart", "key": 1,
    "presentation": {
        "rows": 8,
        "legend": None,
        "x": {"min": 0, "max": 10, "value_ticks": {}},
        "y": {"min": 0, "max": 1, "value_ticks": {"format": {"number": "percent"}}},
        "annotations": [
            {"kind": "horizontal_line", "value": 0.75, "label": "SLO", "line": "dashed"},
            {"kind": "horizontal_band", "from": 0, "to": 0.25, "label": "low"},
            {"kind": "vertical_line", "value": 5, "label": "dep",
             "label_position": "start", "line": "dotted"},
        ],
        "datasets": [{"kind": "line", "points": [{"x": 0, "y": 0.1}, {"x": 10, "y": 0.9}]}],
    },
}

# The same cells as ANNOTATED in crates/termite/tests/chart_axes.rs.
EXPECTED = "\n".join([
    "100%┤         ┊dep      ",
    "    │╌╌╌╌╌╌╌╌╌┊╌╌╌ SLO ·",
    "50% ┤         ┊  ····   ",
    "    │       ·····       ",
    "    │░░░····░░┊░░░ low ░",
    "0%  ┤···░░░░░░┊░░░░░░░░░",
    "    └┬───┬──┬───┬──┬───┬",
    "     0   2  4   6  8  10",
])


def test_annotations_draw_the_rust_cells():
    with SessionPilot(columns=24, rows=8) as pilot:
        pilot.call("submit", root=ANNOTATED)
        assert pilot.screen_text() == EXPECTED, pilot.screen_text()


def test_widget_state_reports_ticks_and_annotations():
    with SessionPilot(columns=24, rows=8) as pilot:
        pilot.call("submit", root=ANNOTATED)
        pilot.call("draw")
        state = pilot.call("widget_state", key=1)
        assert state["kind"] == "chart" and state["presentation"] is True
        assert [tick["label"] for tick in state["axes"]["y"]["ticks"]] == ["0%", "50%", "100%"]
        assert state["annotations"][0] == {"kind": "horizontal_line", "visible": True, "row": 1}
        assert state["annotations"][2]["column"] == 14


def test_log_second_axis_and_rejections():
    scene = {
        "kind": "chart", "key": 1,
        "presentation": {
            "rows": 8, "legend": None,
            "x": {"min": 0, "max": 1},
            "y": {"min": 0, "max": 1},
            "y2": {"min": 1, "max": 1000, "scale": "log10",
                   "value_ticks": {"format": {"number": "si", "suffix": "/s"}}},
            "datasets": [{"kind": "scatter", "y_axis": "right",
                          "points": [{"x": 1, "y": 1000}, {"x": 0, "y": 0}]}],
        },
    }
    with SessionPilot(columns=18, rows=8) as pilot:
        pilot.call("submit", root=scene)
        lines = pilot.screen_text().split("\n")
        assert lines[0].endswith("●├1k/s "), lines
        assert lines[-1].endswith("├1/s  "), lines
        state = pilot.call("widget_state", key=1)
        assert state["axes"]["y2"]["scale"] == "log10"
        assert [tick["value"] for tick in state["axes"]["y2"]["ticks"]] == [1, 10, 100, 1000]
        # A log axis needs a positive range, and the right axis needs y2.
        for broken in ({"y2": {**scene["presentation"]["y2"], "min": 0}},
                       {"y2": None}):
            bad = {**scene, "presentation": {**scene["presentation"], **broken}}
            try:
                pilot.call("submit", root=bad)
            except TermiteError:
                pass
            else:
                raise AssertionError(f"{broken} was accepted")
        assert pilot.screen_text().split("\n") == lines


def main():
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} Python chart axis tests passed")


if __name__ == "__main__":
    main()
