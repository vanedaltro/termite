"""Headless tests for the monitoring dashboard starter.

The dashboard samples on a session-clock timer, so the tests move time with
``pilot.advance`` one sample period at a time and get the same frames on
every run. A scripted metrics source checks the alert. Run them with pytest
or directly:

    python3 test_dashboard.py

against an installed ``termite-tui``, or against a checkout's build with
``TERMITE_LIBRARY`` and ``PYTHONPATH=bindings/python`` set (see README.md).
"""

from __future__ import annotations

import asyncio
from typing import Any, Awaitable, Callable, Iterator, List, Optional

from dashboard import HISTORY, SAMPLE_SECONDS, Dashboard, Sample, Service
from termite_tui.app import Pilot, Severity
from termite_tui.widgets import DataTable, ProgressBar, Sparkline


def run(test: Callable[[], Awaitable[None]]) -> None:
    asyncio.run(asyncio.wait_for(test(), 60))


async def tick(pilot: "Pilot[Any]", samples: int = 1) -> None:
    # One advance per period: a single long advance runs the timer once.
    for _ in range(samples):
        await pilot.advance(SAMPLE_SECONDS)


def test_samples_fill_the_gauges_history_and_table() -> None:
    async def scenario() -> None:
        app = Dashboard()
        async with app.run_test(size=(90, 24)) as pilot:
            await tick(pilot, 3)
            assert app.samples == 4, app.samples  # one at mount, one per tick
            assert len(app.query_one("#cpu-history", Sparkline).data) == 4
            table = app.query_one("#services", DataTable)
            assert table.rows == ["api", "worker", "postgres", "redis"], table.rows
            screen = pilot.screen_text()
            for text in ("Service monitor", "CPU", "Memory", "Requests per second",
                         "postgres", "4 samples"):
                assert text in screen, (text, screen)

            # The history keeps the latest HISTORY samples.
            await tick(pilot, HISTORY)
            assert len(app.query_one("#requests-history", Sparkline).data) == HISTORY

    run(scenario)


def test_pause_stops_sampling_until_resumed() -> None:
    async def scenario() -> None:
        app = Dashboard()
        async with app.run_test(size=(90, 24)) as pilot:
            await pilot.press("p")
            assert "paused" in pilot.screen_text()
            await tick(pilot, 3)
            assert app.samples == 1, app.samples
            await pilot.press("p")
            assert app.samples == 2, "resuming samples at once"
            await tick(pilot)
            assert app.samples == 3, app.samples

    run(scenario)


class Scripted:
    """A metrics source that replays fixed error rates and one slow service."""

    def __init__(self, error_rates: List[float]) -> None:
        self.rates: Iterator[float] = iter(error_rates)

    def sample(self) -> Sample:
        return Sample(cpu=50, memory=25, requests=42, error_rate=next(self.rates),
                      services=[Service("api", 250.0, healthy=False)])


class Recording(Dashboard):
    """The dashboard, recording each notification it raises."""

    def __init__(self, metrics: Scripted) -> None:
        super().__init__(metrics)
        self.alerts: List[str] = []

    def notify(self, message: str, *, title: Optional[str] = None,
               severity: Severity = "information", timeout: Optional[float] = None) -> None:
        self.alerts.append(message)
        super().notify(message, title=title, severity=severity, timeout=timeout)


def test_alerts_once_per_threshold_crossing() -> None:
    async def scenario() -> None:
        app = Recording(Scripted([1.0, 7.5, 8.0, 2.0, 6.0]))
        async with app.run_test(size=(90, 24)) as pilot:
            await tick(pilot, 4)
            assert app.alerts == ["Error rate is 7.5%", "Error rate is 6.0%"], app.alerts
            assert "Error rate is 6.0%" in pilot.screen_text()
            assert app.query_one("#cpu", ProgressBar).progress == 50
            assert app.query_one("#services", DataTable).get_cell("api", "Status") == "SLOW"

    run(scenario)


def main() -> None:
    tests = [(name, test) for name, test in sorted(globals().items())
             if name.startswith("test_") and callable(test)]
    for name, test in tests:
        test()
        print(f"ok {name}")
    print(f"{len(tests)} dashboard tests passed")


if __name__ == "__main__":
    main()
