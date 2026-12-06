"""A weather lookup on the asyncio application layer, with an exclusive async worker.

Each change to the city field starts a worker that "fetches" the weather
(simulated with ``asyncio.sleep``, no network is used). The worker is
exclusive, so typing again cancels the request that is still in flight and
only the latest city is shown. Run it in a terminal:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/app_weather.py

Type a city, keep typing to see requests cancelled, and press Ctrl+Q to exit.
``TERMITE_WEATHER_DELAY`` sets the simulated latency in seconds (default 0.6).
"""

from __future__ import annotations

import asyncio
import os
from typing import Dict, Optional

from termite_tui.app import App, Binding, ComposeResult, Worker, WorkerState, on, work
from termite_tui.widgets import Footer, Input, Label, Vertical

DELAY = float(os.environ.get("TERMITE_WEATHER_DELAY", "0.6"))
SKIES = ["Sunny", "Partly cloudy", "Overcast", "Light rain", "Thunderstorms", "Fog", "Snow"]


def forecast(city: str) -> Dict[str, object]:
    """Deterministic made-up weather for ``city``."""
    seed = sum((index + 1) * ord(character) for index, character in enumerate(city.lower()))
    return {"sky": SKIES[seed % len(SKIES)], "temperature": seed % 35 - 5,
            "wind": seed % 40 + 3, "humidity": 30 + seed % 61}


class WeatherApp(App[None]):
    TITLE = "Weather"
    CSS = """
    #weather { color: $accent; padding: 1 0; }
    #status { color: $muted; }
    """
    BINDINGS = [Binding("ctrl+q", "quit", "Quit")]

    def __init__(self) -> None:
        super().__init__()
        self.cancelled = 0

    def compose(self) -> ComposeResult:
        with Vertical():
            yield Input(placeholder="Search for a city", id="city")
            yield Label("Type a city name", id="weather")
            yield Label("", id="status")
        yield Footer()

    def on_mount(self) -> None:
        self.query_one("#city", Input).focus()

    @on(Input.Changed, "#city")
    def city_changed(self, message: Input.Changed) -> None:
        city = message.value.strip()
        if city:
            self.lookup(city)
        else:
            self.workers.cancel_group(self, "weather")
            self.query_one("#weather", Label).update("Type a city name")

    @work(exclusive=True, group="weather")
    async def lookup(self, city: str) -> Dict[str, object]:
        self.query_one("#status", Label).update(f"Fetching the weather for {city}...")
        await asyncio.sleep(DELAY)  # a request to a weather service
        report = forecast(city)
        self.query_one("#weather", Label).update(
            f"{city}: {report['sky']}, {report['temperature']} C, "
            f"wind {report['wind']} km/h, humidity {report['humidity']}%")
        return report

    def on_worker_state_changed(self, message: Worker.StateChanged) -> None:
        if message.state is WorkerState.CANCELLED:
            self.cancelled += 1
        status: Optional[str] = None
        if message.state is WorkerState.SUCCESS:
            status = f"Updated; {self.cancelled} earlier requests cancelled"
        if status is not None:
            self.query_one("#status", Label).update(status)


if __name__ == "__main__":
    WeatherApp().run()
