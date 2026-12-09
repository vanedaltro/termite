# /// script
# requires-python = ">=3.9"
# dependencies = ["termite-tui>=0.5"]
# ///
"""A monitoring dashboard: live gauges, history sparklines and a service table.

Run it with pipx, which reads the dependency list above and installs
``termite-tui`` into a throwaway environment:

    pipx run dashboard.py

The numbers come from ``DemoMetrics``, a seeded random walk, so the starter
runs anywhere. To watch something real, write a class with the same
``sample()`` method (psutil, an HTTP health endpoint, a database query) and
pass it to ``Dashboard(metrics=...)``. When ``sample()`` blocks on the
network, run it in a ``@work(thread=True)`` worker instead of the timer.

P pauses and resumes sampling, D switches between the dark and light themes,
and Ctrl+Q or Escape quits. An error rate above ``ALERT_ERROR_RATE`` raises a
notification once each time it is crossed.
"""

from __future__ import annotations

import random
from collections import deque
from dataclasses import dataclass, field
from typing import Deque, Dict, List, Optional, Protocol

from termite_tui.app import App, Binding, ComposeResult, Timer
from termite_tui.widgets import (
    DataTable, Digits, Footer, Header, Horizontal, Label, ProgressBar, Sparkline, Vertical,
)

# Seconds between samples, on the session clock.
SAMPLE_SECONDS = 1.0
# How many samples the sparklines keep; 20 columns fit three cards in 80 columns.
HISTORY = 20
# Error rate (percent) that raises an alert.
ALERT_ERROR_RATE = 5.0


@dataclass
class Service:
    name: str
    latency_ms: float
    healthy: bool = True


@dataclass
class Sample:
    """One reading of everything the dashboard shows."""

    cpu: float           # percent, 0 to 100
    memory: float        # percent, 0 to 100
    requests: float      # requests per second
    error_rate: float    # percent of requests that failed
    services: List[Service] = field(default_factory=list)


class Metrics(Protocol):
    """Anything with a ``sample()`` method can feed the dashboard."""

    def sample(self) -> Sample: ...


class DemoMetrics:
    """Plausible, reproducible numbers: each value wanders from the last one."""

    def __init__(self, seed: int = 7) -> None:
        self.random = random.Random(seed)
        self.cpu, self.memory, self.requests, self.errors = 35.0, 52.0, 120.0, 0.8
        self.latency = {"api": 42.0, "worker": 130.0, "postgres": 8.0, "redis": 1.2}

    def wander(self, value: float, step: float, low: float, high: float) -> float:
        return min(high, max(low, value + self.random.uniform(-step, step)))

    def sample(self) -> Sample:
        self.cpu = self.wander(self.cpu, 8, 2, 99)
        self.memory = self.wander(self.memory, 2, 20, 95)
        self.requests = self.wander(self.requests, 25, 0, 400)
        self.errors = self.wander(self.errors, 0.6, 0, 9)
        services = []
        for name, latency in self.latency.items():
            latency = self.wander(latency, latency * 0.2, latency * 0.3, latency * 3)
            self.latency[name] = latency
            # A service is unhealthy while its latency is far above normal.
            services.append(Service(name, latency, healthy=latency < latency_limit(name)))
        return Sample(self.cpu, self.memory, self.requests, self.errors, services)


def latency_limit(name: str) -> float:
    """The latency (ms) above which a demo service counts as unhealthy."""
    return {"api": 100.0, "worker": 300.0, "postgres": 20.0, "redis": 3.0}.get(name, 100.0)


class Dashboard(App[None]):
    TITLE = "Service monitor"
    CSS = """
    #cards { height: 7; }
    .card { width: 1fr; height: 7; padding: 0 1; border: round $panel; }
    .card-title { height: 1; color: $muted; }
    #requests-value { color: $accent; }
    .spark { height: 1; color: $accent; }
    #services { height: 1fr; border: round $panel; }
    #status { height: 1; color: $muted; }
    """
    BINDINGS = [
        Binding("p", "toggle_pause", "Pause"),
        Binding("d", "toggle_dark", "Theme"),
        Binding("ctrl+q", "quit", "Quit"),
    ]

    def __init__(self, metrics: Optional[Metrics] = None) -> None:
        super().__init__()
        self.metrics = metrics if metrics is not None else DemoMetrics()
        self.history: Dict[str, Deque[float]] = {
            name: deque(maxlen=HISTORY) for name in ("cpu", "memory", "requests")}
        self.samples = 0
        self.alerting = False
        self.paused = False
        self.timer: Optional[Timer] = None

    def compose(self) -> ComposeResult:
        yield Header()
        with Horizontal(id="cards"):
            with Vertical(classes="card"):
                yield Label("CPU", classes="card-title")
                yield ProgressBar(total=100, show_eta=False, id="cpu")
                yield Sparkline(columns=HISTORY, id="cpu-history", classes="spark")
            with Vertical(classes="card"):
                yield Label("Memory", classes="card-title")
                yield ProgressBar(total=100, show_eta=False, id="memory")
                yield Sparkline(columns=HISTORY, id="memory-history", classes="spark")
            with Vertical(classes="card"):
                yield Label("Requests per second", classes="card-title")
                yield Digits("0", id="requests-value")
                yield Sparkline(columns=HISTORY, id="requests-history", classes="spark")
        table: DataTable[str] = DataTable(id="services", show_cursor=False)
        for label, width in (("Service", 12), ("Latency", 10), ("Status", 10)):
            table.add_column(label, width=width)
        yield table
        yield Label("", id="status")
        yield Footer()

    def on_mount(self) -> None:
        self.refresh_metrics()
        self.timer = self.set_interval(SAMPLE_SECONDS, self.refresh_metrics)

    def refresh_metrics(self) -> None:
        """Take one sample and update every widget from it."""
        sample = self.metrics.sample()
        self.samples += 1

        self.query_one("#cpu", ProgressBar).update(progress=round(sample.cpu))
        self.query_one("#memory", ProgressBar).update(progress=round(sample.memory))
        self.query_one("#requests-value", Digits).update(f"{sample.requests:.0f}")
        for name, value in (("cpu", sample.cpu), ("memory", sample.memory),
                            ("requests", sample.requests)):
            self.history[name].append(value)
            self.query_one(f"#{name}-history", Sparkline).data = list(self.history[name])

        self.update_services(sample.services)
        self.check_alert(sample.error_rate)
        self.query_one("#status", Label).update(
            f"{self.samples} samples, error rate {sample.error_rate:.1f}%")

    def update_services(self, services: List[Service]) -> None:
        """Add a row per new service and rewrite the cells of known ones."""
        table = self.query_one("#services", DataTable)
        for service in services:
            latency = f"{service.latency_ms:.1f} ms"
            status = "ok" if service.healthy else "SLOW"
            if service.name in table.rows:
                table.update_cell(service.name, "Latency", latency)
                table.update_cell(service.name, "Status", status)
            else:
                table.add_row(service.name, latency, status, key=service.name)

    def check_alert(self, error_rate: float) -> None:
        """Notify when the error rate crosses the threshold, not on every sample."""
        above = error_rate > ALERT_ERROR_RATE
        if above and not self.alerting:
            self.notify(f"Error rate is {error_rate:.1f}%", title="Alert", severity="error")
        self.alerting = above

    def action_toggle_pause(self) -> None:
        """Stop or restart the sampling timer; resuming samples at once."""
        assert self.timer is not None
        self.paused = not self.paused
        if self.paused:
            self.timer.pause()
            self.query_one("#status", Label).update(
                f"{self.samples} samples, paused (P resumes)")
        else:
            # A paused timer keeps its deadline, so it would fire at once on
            # resume as well. Reset it to start a fresh period and sample now.
            self.timer.resume()
            self.timer.reset()
            self.refresh_metrics()


if __name__ == "__main__":
    Dashboard().run()
