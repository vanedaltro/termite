"""Bar charts, histograms and heatmaps through the Python binding (ABI 1.131).

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 tests/python/test_plots.py

The expected screens match the native Rust tests in crates/termite/tests.
"""

from termite_tui.authoring import bar_chart, column, heatmap, histogram
from termite_tui.testing import SessionPilot


def test_stacked_bars():
    with SessionPilot(columns=24, rows=8) as pilot:
        pilot.call("submit", root=bar_chart(1, 8, [
            {"name": "cpu", "values": [3, 5.5, 2.25]},
            {"name": "mem", "values": [1, 2, 4]},
        ], categories=["Q1", "Q2", "Q3"], layout="stacked"))
        assert pilot.screen_text().split("\n") == [
            "7.5┤       ██████ ▁▁▁▁▁▁",
            "   │       ▅▅▅▅▅▅ ██████",
            "   │▅▅▅▅▅▅ ██████ ██████",
            "   │██████ ██████ ▄▄▄▄▄▄",
            "  0┤██████ ██████ ██████",
            "   └────────────────────",
            "      Q1     Q2     Q3  ",
            "█ cpu  █ mem            ",
        ]
        assert pilot.call("widget_state", key=1)["range"] == [0.0, 7.5]


def test_histogram_reports_its_bins():
    with SessionPilot(columns=20, rows=8) as pilot:
        pilot.call("submit", root=histogram(1, 8, [1, 2, 2.5, 3, 3.1, 3.2, 4, 4.5, 5, 9], bins=4))
        state = pilot.call("widget_state", key=1)
        assert state["edges"] == [1.0, 3.0, 5.0, 7.0, 9.0]
        assert state["counts"] == [3, 5, 1, 1]
        assert pilot.screen_text().split("\n")[7] == "   1              9 "


def test_heatmap_shades_without_color():
    with SessionPilot(columns=24, rows=5) as pilot:
        pilot.call("color_policy", no_color=True)
        pilot.call("submit", root=column(1, heatmap(
            2, [[0, 1, 2], [3, None, 5]], row_labels=["r1", "r2"], column_labels=["a", "b", "c"])))
        assert pilot.screen_text().split("\n")[:4] == [
            "   a b c                ",
            "r1   ░░▒▒               ",
            "r2 ▓▓  ██               ",
            "   0    ░░░▒▒▒▓▓▓████ 5 ",
        ]
        assert pilot.call("widget_state", key=2)["shading"] is True


def test_calendar_preset():
    with SessionPilot(columns=12, rows=8) as pilot:
        pilot.call("color_policy", no_color=True)
        pilot.call("submit", root=heatmap(
            1, calendar={"first_weekday": 2, "days": list(range(10))}, cell_width=1))
        assert pilot.screen_text().split("\n")[4] == "Fri ░█      "


if __name__ == "__main__":
    for name, test in sorted(globals().items()):
        if name.startswith("test_"):
            test()
            print(f"{name}: ok")
