"""A btop-style system monitor driven through Termite's scene protocol.

This is the Python port of ``crates/termite/examples/system_monitor.rs``. It
simulates the same machine with the same seed and arithmetic, so a given
wall time shows the same readings in both languages, and it builds the same
dashboard as scene JSON: big-digit headlines, an interactive CPU history
with an alert line and a second Y axis, a live network chart, a per-core
heatmap, stacked memory bars, a latency histogram and box plots, and a
process table.

Each new second appends one point per network series with the
``append_chart_points`` operation and updates the big digits with
``set_big_text`` and the uptime with ``update``; every two seconds the rest
of the dashboard is resubmitted from the simulation.

    cargo build --locked -p termite-tui-ffi
    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \\
        python3 examples/python/monitor.py

Keys: ``?`` help, ``s`` sort processes, Space pause, Tab focuses the CPU
chart (arrows, ``+``/``-``, ``h``/``l`` and ``0`` explore it), ``q`` or
Escape quit. ``--snapshot`` prints a headless frame at a fixed clock and
``--ticks N`` exits after N new seconds.
"""

import json
import math
import sys
from datetime import datetime, timezone

from termite_tui import Session

MASK = (1 << 64) - 1
CORES = 8
HISTORY = 180
NET_WINDOW = 60
HEAT_COLUMNS = 40
LATENCY_WINDOW = 30
REFRESH = 2
SEED = 0x5EED7E57AB1E0001
FIXED_CLOCK = 1_796_552_528  # 2026-12-06T10:22:08Z

QUIT, HELP, SORT, PAUSE = 1, 2, 3, 4
UPTIME, STATE = 104, 105
CLOCK, CPU_BIG, MEM_BIG, NET_BIG = 110, 111, 112, 113
CPU_CHART, NET_CHART = 120, 121
CORES_MAP, MEMORY_BARS = 130, 131
PROCESSES, LATENCY, SPREAD, HELP_TEXT = 140, 141, 142, 150


def rgb(value):
    """A packed RGB color for scene styles."""
    return 0x01000000 | value


MUTED, TEXT, GREEN, BLUE = rgb(0x8298B8), rgb(0xE6EEFB), rgb(0x67E8C0), rgb(0x81B8FF)
AMBER, VIOLET, RED, SLATE = rgb(0xFFC978), rgb(0xB7A4FF), rgb(0xFF808C), rgb(0x4A5F86)

# The Rust example's stylesheet, so both ports look the same.
CSS = """
#sysmon { background: #0a1020; padding: 0 1; }
#topbar { layout: horizontal; height: 1; background: #101b30; }
#brand { width: 22; color: #67e8c0; bold: true; }
#host { width: 1fr; color: #adc4e5; }
#uptime { width: 20; color: #adc4e5; text-align: right; }
#state { width: 12; color: #67e8c0; text-align: right; bold: true; }
#headline { layout: horizontal; height: 6; margin-top: 1; }
.metric { width: 1fr; }
#time-metric { width: 34; }
.caption { height: 1; color: #8298b8; }
#clock { glyph-color: #e6eefb; }
#cpu-big { glyph-color: #67e8c0; }
#mem-big { glyph-color: #b7a4ff; }
#net-big { glyph-color: #81b8ff; }
#charts { layout: horizontal; height: 13; }
#cpu { width: 2fr; }
#net { width: 1fr; }
#middle { layout: horizontal; height: 12; }
#cores { width: 3fr; }
#memory { width: 2fr; }
#lower { layout: horizontal; height: 10; }
#procs { width: 2fr; }
#latency { width: 1fr; }
#spread { width: 1fr; }
#help { width: 1fr; color: #adc4e5; }
#footer { height: 1; color: #8298b8; }
.panel {
    border: round #32476b; border-title-color: #e6eefb; border-title-style: bold;
    padding: 0 1; color: #8298b8;
    chart-threshold-color: #ff6b6b; chart-annotation-color: #ffd166;
    chart-crosshair-color: #4a5f86; chart-tooltip-color: #e6eefb;
    bar-axis-color: #4a5f86; bar-label-color: #c3d2ea; bar-legend-color: #c3d2ea;
    heatmap-label-color: #c3d2ea; heatmap-legend-color: #c3d2ea;
}
.panel:focus-within { border: round #67e8c0; }
.-medium #spread { display: none; }
.-narrow #net { display: none; }
.-narrow #host { display: none; }
.-narrow #mem-metric { display: none; }
.-narrow #net-metric { display: none; }
.-narrow #middle { display: none; }
.-narrow #latency { display: none; }
.-narrow #spread { display: none; }
.-short #middle { display: none; }
.-tiny #middle { display: none; }
.-tiny #headline { display: none; }
.-tiny #charts { height: 12; }
"""

PROCESS_LIST = [
    # pid, user, command, typical CPU %, resident GiB, takes part in the build
    (48211, "dev", "rustc --crate-name termite", 4.0, 1.9, True),
    (1187, "postgres", "postgres: checkpointer", 6.5, 2.4, False),
    (3302, "dev", "rust-analyzer", 9.0, 3.1, False),
    (912, "www", "nginx: worker process", 5.5, 0.2, False),
    (2210, "dev", "node vite --port 5173", 7.0, 0.8, False),
    (1544, "redis", "redis-server *:6379", 3.0, 0.6, False),
    (5120, "dev", "python3 train.py --epochs 40", 21.0, 4.4, False),
    (48230, "dev", "cargo build --workspace", 1.5, 0.3, True),
    (701, "root", "sshd: dev@pts/0", 0.6, 0.1, False),
    (88, "root", "kworker/u16:2-events", 1.2, 0.0, False),
]


def mix(z):
    """SplitMix64's finaliser, as in the Rust example."""
    z = (z + 0x9E3779B97F4A7C15) & MASK
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    return z ^ (z >> 31)


def triangle(t, period):
    phase = (t % period) / period
    return 1.0 - abs(2.0 * phase - 1.0)


class Machine:
    """Readings as pure functions of the seed and the second, using only
    ``+ - * /`` so they match the Rust example bit for bit."""

    def __init__(self, seed=SEED):
        self.seed = seed

    def unit(self, t, channel):
        hashed = mix(self.seed ^ mix((t & MASK) ^ ((channel * 0xD6E8FEB86659FD93) & MASK)))
        return (hashed >> 11) / float(1 << 53)

    def smooth(self, t, span, channel):
        knot, f = t // span, (t % span) / span
        ease = f * f * (3.0 - 2.0 * f)
        a, b = self.unit(knot, channel), self.unit(knot + 1, channel)
        return a + (b - a) * ease

    @staticmethod
    def build(t):
        phase = t % 120
        if phase <= 4:
            return phase / 5.0
        if phase <= 24:
            return 1.0
        if phase <= 29:
            return (30 - phase) / 5.0
        return 0.0

    def core(self, t, core):
        base = (24.0, 36.0, 17.0, 41.0, 11.0, 29.0, 14.0, 31.0)[core]
        channel = 10 + core
        wave = 14.0 * triangle(t + core * 7, 23 + core * 4)
        drift = 26.0 * self.smooth(t, 9, channel) - 9.0
        jitter = 7.0 * self.unit(t, channel + 100)
        build = (0.35 if core % 4 == 3 else 1.0) * 64.0 * self.build(t + core)
        return min(max(base + wave + drift + jitter + build, 0.5), 99.5)

    def cpu(self, t):
        return sum(self.core(t, core) for core in range(CORES)) / CORES

    def network(self, t):
        surge = 48.0 if t % 97 < 14 else 0.0
        rx = 22.0 + 30.0 * self.smooth(t, 6, 40) + 9.0 * self.unit(t, 41) + surge
        tx = 6.0 + 14.0 * self.smooth(t, 11, 42) + 4.0 * self.unit(t, 43) + surge * 0.3
        return rx, tx, (rx + tx) * 0.62 + 6.0 * self.unit(t, 44)

    def memory(self, t):
        used = 13.5 + 3.0 * self.smooth(t, 30, 50) + 4.5 * self.build(t)
        return used, 7.0 + 2.5 * self.smooth(t, 45, 51), 0.6 + 1.1 * self.smooth(t, 60, 52)

    def latencies(self, t, endpoint):
        base = (18.0, 9.0, 3.0, 34.0)[endpoint]
        busy = 1.0 + 0.6 * self.build(t)
        for request in range(6):
            channel = 60 + endpoint * 8 + request
            spread = self.unit(t, channel) + self.unit(t, channel + 400)
            tail = self.unit(t, channel + 800)
            yield base * busy * (0.45 + 0.55 * spread) + tail * tail * tail * tail * 70.0

    def process_cpu(self, t, process):
        pid, _, _, cpu, _, builds = process
        busy = cpu * (0.4 + 1.2 * self.smooth(t, 5, 200 + pid))
        return busy + (340.0 * self.build(t) if builds else 0.0)


def rust_round(value):
    """Round half away from zero, as Rust's ``f64::round`` does."""
    floor = math.floor(value)
    if value >= 0:
        return float(floor + 1 if value - floor >= 0.5 else floor)
    return -rust_round(-value)


def points(pairs):
    return [{"x": x, "y": y} for x, y in pairs]


def axis(low, high, ticks=None, **extra):
    data = {"min": low, "max": high, "style": {"foreground": MUTED}, **extra}
    if ticks is not None:
        data["ticks"] = ticks
    return data


def panel(node, ident, title):
    return {**node, "id": ident, "classes": ["panel"], "border_title": title}


LEGEND = {"position": "top_left", "width": "uncapped", "height": "uncapped"}


class Monitor:
    """The dashboard state; the session holds everything else."""

    def __init__(self, call):
        self.call = call
        self.machine = Machine()
        self.now, self.offset = self.wall_time()
        self.started = self.now
        self.paused = self.help = False
        self.sort = "cpu"

    def wall_time(self):
        reply = self.call("wall_time")
        moment = datetime.fromisoformat(reply["time"])
        return int(moment.timestamp()), int(moment.utcoffset().total_seconds())

    def mount(self):
        self.call("stylesheet", css=CSS)
        self.call("set_breakpoints", horizontal=[[0, "-narrow"], [90, "-medium"], [120, "-wide"]],
                  vertical=[[0, "-tiny"], [32, "-short"], [44, "-tall"]])
        self.call("submit", root=self.view())
        for key, action, label in ((
                "escape", QUIT, "Exit"), ({"character": "q"}, QUIT, "Exit"),
                ({"character": "?"}, HELP, "Help"), ({"character": "s"}, SORT, "Sort processes"),
                ({"character": " "}, PAUSE, "Pause")):
            self.call("bind_key", scope="global",
                      binding={"shortcut": {"key": key}, "label": label, "action": action})
        self.call("focus", key=CPU_CHART)

    def act(self, action):
        """Apply a key action; returns True when the monitor should exit."""
        if action == QUIT:
            return True
        if action == HELP:
            self.help = not self.help
        elif action == SORT:
            self.sort = "memory" if self.sort == "cpu" else "cpu"
        elif action == PAUSE:
            self.paused = not self.paused
            if not self.paused:
                self.now = max(self.now, self.wall_time()[0])
        else:
            return False
        self.call("submit", root=self.view())
        return False

    def tick(self):
        """Follow the session clock: append each new second, rebuild every REFRESH."""
        if self.paused:
            return False
        target = self.wall_time()[0]
        if target <= self.now:
            return False
        if target // REFRESH != self.now // REFRESH or target - self.now > NET_WINDOW:
            self.now = target
            self.call("submit", root=self.view())
            return True
        for second in range(self.now + 1, target + 1):
            rx, tx, packets = self.machine.network(second)
            x = float(second - self.started)
            for name, value in (("rx", rx), ("tx", tx), ("pkts", packets)):
                self.call("append_chart_points", key=NET_CHART, dataset=name,
                          points=[{"x": x, "y": value}])
        self.now = target
        for key, text in ((CLOCK, self.clock()), (CPU_BIG, self.cpu_headline()),
                          (MEM_BIG, self.memory_headline()), (NET_BIG, self.network_headline())):
            self.call("set_big_text", key=key, text=text)
        self.call("update", changes=[{"key": UPTIME, "property": "text", "value": self.uptime()}])
        return True

    def clock(self):
        local = self.now + self.offset
        return f"{local // 3600 % 24:02}:{local // 60 % 60:02}:{local % 60:02}"

    def cpu_headline(self):
        return f"{self.machine.cpu(self.now):.0f}%"

    def memory_headline(self):
        return f"{self.machine.memory(self.now)[0] / 32.0 * 100.0:.0f}%"

    def network_headline(self):
        return f"{self.machine.network(self.now)[0]:.0f}"

    def uptime(self):
        up = max(self.now - self.started, 0) + 3 * 86_400 + 4 * 3600 + 12 * 60
        return f"up {up // 86_400}d {up // 3600 % 24:02}:{up // 60 % 60:02}:{up % 60:02}"

    def view(self):
        topbar = {"kind": "row", "key": 101, "id": "topbar", "children": [
            {"kind": "markup", "key": 102, "id": "brand",
             "source": "[fg=#67e8c0]◆[/] [bold]termite sysmon[/]"},
            {"kind": "label", "key": 103, "id": "host",
             "text": "devbox-01 · 8 cores · 32 GiB · simulated"},
            {"kind": "label", "key": UPTIME, "id": "uptime", "text": self.uptime()},
            {"kind": "label", "key": STATE, "id": "state",
             "text": "❚❚ PAUSED" if self.paused else "● LIVE"},
        ]}
        lower = [self.help_panel()] if self.help else [self.processes(), self.latency(), self.spread()]
        footer = ("Tab chart · ←→ cursor · +/- zoom · h/l pan · 0 reset · s sort · Space pause"
                  " · ? help · q quit")
        return {"kind": "column", "key": 100, "id": "sysmon", "children": [
            topbar,
            self.headline(),
            {"kind": "row", "key": 106, "id": "charts", "children": [self.cpu_chart(), self.net_chart()]},
            {"kind": "row", "key": 107, "id": "middle", "children": [self.cores(), self.memory()]},
            {"kind": "row", "key": 108, "id": "lower", "children": lower},
            {"kind": "label", "key": 109, "id": "footer", "text": footer},
        ]}

    def headline(self):
        def metric(key, ident, caption, big_key, big_id, text, align=None):
            big = {"kind": "big_text", "key": big_key, "id": big_id, "text": text}
            if align:
                big["align"] = align
            return {"kind": "column", "key": key, "id": ident, "classes": ["metric"], "children": [
                {"kind": "label", "key": key + 1, "classes": ["caption"], "text": caption}, big]}
        return {"kind": "row", "key": 160, "id": "headline", "children": [
            metric(161, "time-metric", "LOCAL TIME", CLOCK, "clock", self.clock()),
            metric(163, "cpu-metric", "CPU", CPU_BIG, "cpu-big", self.cpu_headline(), "end"),
            metric(165, "mem-metric", "MEMORY IN USE", MEM_BIG, "mem-big", self.memory_headline(), "end"),
            metric(167, "net-metric", "NETWORK RX MB/S", NET_BIG, "net-big", self.network_headline(), "end"),
        ]}

    def cpu_chart(self):
        first = self.now - HISTORY
        busy = [self.machine.cpu(t) * CORES / 100.0 for t in range(first - 59, self.now + 1)]
        window = sum(busy[:59])
        cpu, load = [], []
        for index, t in enumerate(range(first, self.now + 1)):
            window += busy[index + 59]
            x = float(t - self.now)
            cpu.append((x, rust_round(self.machine.cpu(t) * 10.0) / 10.0))
            load.append((x, rust_round(window / 60.0 * 100.0) / 100.0))
            window -= busy[index]
        presentation = {
            "rows": 11,
            "x": axis(-HISTORY, 0, ["-3m", "-2m", "-1m", "now"], alignment="center"),
            "y": axis(0, 100, ["0%", "50%", "100%"], alignment="end"),
            "y2": axis(0, CORES, ["0", "4", "8"]),
            "legend": LEGEND,
            "annotations": [{"kind": "horizontal_line", "value": 90, "label": "alert 90%",
                             "line": "dashed"}],
            "datasets": [
                {"name": "cpu %", "kind": "area", "marker": "braille", "points": points(cpu),
                 "style": {"foreground": GREEN}},
                {"name": "load", "kind": "line", "marker": "braille", "points": points(load),
                 "style": {"foreground": AMBER}, "y_axis": "right"},
            ],
        }
        return panel({"kind": "chart", "key": CPU_CHART, "presentation": presentation,
                      "interactive": True}, "cpu", " CPU · last 3 min · load avg (R) ")

    def net_chart(self):
        rx, tx, packets = [], [], []
        for t in range(self.now - NET_WINDOW - 1, self.now + 1):
            r, s, p = self.machine.network(t)
            x = float(t - self.started)
            rx.append((x, r))
            tx.append((x, s))
            packets.append((x, p))
        presentation = {
            "rows": 11,
            "x": axis(0, NET_WINDOW, alignment="center"),
            "y": axis(0, 125, ["0", "60", "125"], alignment="end"),
            "y2": axis(0, 100, ["0", "50k", "100k"]),
            "legend": LEGEND,
            "live": {"capacity": 4 * NET_WINDOW, "window": NET_WINDOW, "follow": True,
                     "time_labels": "elapsed", "tick_count": 3},
            "annotations": [{"kind": "horizontal_line", "value": 100, "label": "link 100 MB/s",
                             "line": "dotted"}],
            "datasets": [
                {"name": "rx", "kind": "area", "marker": "braille", "points": points(rx),
                 "style": {"foreground": BLUE}},
                {"name": "tx", "kind": "line", "marker": "braille", "points": points(tx),
                 "style": {"foreground": VIOLET}},
                {"name": "pkts", "kind": "scatter", "marker": {"custom": "·"},
                 "points": points(packets), "style": {"foreground": SLATE}, "y_axis": "right"},
            ],
        }
        return panel({"kind": "chart", "key": NET_CHART, "presentation": presentation},
                     "net", " Network MB/s · pkts/s (R) ")

    def cores(self):
        first = self.now - HEAT_COLUMNS + 1
        values = [[rust_round(self.machine.core(t, core)) for t in range(first, self.now + 1)]
                  for core in range(CORES)]
        labels = []
        for column in range(HEAT_COLUMNS):
            ago = HEAT_COLUMNS - 1 - column
            labels.append("now" if ago == 0 else f"-{ago}s" if ago % 10 == 0 else "")
        return panel({"kind": "heatmap", "key": CORES_MAP, "values": values,
                      "row_labels": [f"c{core}" for core in range(CORES)],
                      "column_labels": labels, "range": {"min": 0, "max": 100}},
                     "cores", " Per-core load % ")

    def memory(self):
        used, cache, swap = self.machine.memory(self.now)
        return panel({
            "kind": "bar_chart", "key": MEMORY_BARS, "rows": 10, "layout": "percent",
            "orientation": "horizontal", "bar_width": 2, "bar_gap": 1,
            "categories": [f"RAM {used:.1f}/32G", f"swap {swap:.1f}/8G"],
            "series": [
                {"name": "used", "values": [used, swap], "style": {"foreground": VIOLET}},
                {"name": "cache", "values": [cache, 0.0], "style": {"foreground": BLUE}},
                {"name": "free", "values": [32.0 - used - cache, 8.0 - swap],
                 "style": {"foreground": SLATE}},
            ]}, "memory", " Memory ")

    def request_latencies(self, endpoint):
        return [value for t in range(self.now - LATENCY_WINDOW + 1, self.now + 1)
                for value in self.machine.latencies(t, endpoint)]

    def latency(self):
        samples = [value for endpoint in range(4) for value in self.request_latencies(endpoint)]
        return panel({"kind": "histogram", "key": LATENCY, "rows": 8, "samples": samples,
                      "bin_width": 10, "range": {"min": 0, "max": 100}, "bar_width": 2, "gap": 0,
                      "name": "requests", "style": {"foreground": AMBER}},
                     "latency", " Latency ms ")

    def spread(self):
        boxes = [{"position": index, "label": label, "samples": self.request_latencies(index)}
                 for index, label in enumerate(("api", "db", "kv", "auth"))]
        presentation = {"rows": 8, "x": {"min": -0.5, "max": 3.5},
                        "y": {"min": 0, "max": 120, "ticks": ["0", "60", "120"], "alignment": "end"},
                        "legend": None,
                        "datasets": [{"kind": "box_plot", "boxes": boxes,
                                      "style": {"foreground": GREEN}}]}
        return panel({"kind": "chart", "key": SPREAD, "presentation": presentation},
                     "spread", " Per endpoint ")

    def processes(self):
        rows = [(process, self.machine.process_cpu(self.now, process)) for process in PROCESS_LIST]
        if self.sort == "cpu":
            rows.sort(key=lambda row: (-row[1], row[0][0]))
        else:
            rows.sort(key=lambda row: (-row[0][4], row[0][0]))
        columns = [{"key": index, "header": header, "width": width} for index, (header, width)
                   in enumerate((("PID", 7), ("USER", 9), ("CPU%", 6), ("MEM", 6), ("COMMAND", 30)))]
        table_rows = [{"key": pid, "cells": {"0": str(pid), "1": user, "2": f"{cpu:>5.1f}",
                                             "3": f"{memory:>4.1f}G", "4": command}}
                      for (pid, user, command, _, memory, _), cpu in rows]
        title = " Processes · by CPU (s) " if self.sort == "cpu" else " Processes · by memory (s) "
        return panel({"kind": "table", "key": PROCESSES, "columns": columns, "rows": table_rows,
                      "options": {"height": 8}}, "procs", title)

    def help_panel(self):
        keys = ("[fg=#ffc978]Tab[/]        focus the CPU chart        "
                "[fg=#ffc978]s[/]      sort processes by CPU or memory\n"
                "[fg=#ffc978]← →[/]        move the crosshair         "
                "[fg=#ffc978]Space[/]  pause and resume sampling\n"
                "[fg=#ffc978]↑ ↓[/]        switch cpu / load          [fg=#ffc978]?[/]      close this help\n"
                "[fg=#ffc978]+ - wheel[/]  zoom in and out            [fg=#ffc978]q Esc[/]  quit\n"
                "[fg=#ffc978]h l drag[/]   pan the zoomed window\n"
                "[fg=#ffc978]0 Home[/]     reset the view             The data is simulated from a fixed seed.")
        return panel({"kind": "markup", "key": HELP_TEXT, "source": keys}, "help", " Keys ")


def runtime(session):
    def call(op, **fields):
        return json.loads(session.runtime(json.dumps({"op": op, **fields})))
    return call


def main(arguments):
    ticks = int(arguments[arguments.index("--ticks") + 1]) if "--ticks" in arguments else None
    if "--snapshot" in arguments:
        with Session(headless=True, columns=120, rows=44) as session:
            call = runtime(session)
            moment = datetime.fromtimestamp(FIXED_CLOCK, timezone.utc).isoformat()
            call("set_wall_time", time=moment)
            Monitor(call).mount()
            print(call("snapshot_text")["text"])
        return
    with Session() as session:
        call = runtime(session)
        call("configure_input_modes", modes={"mouse": True})
        monitor = Monitor(call)
        monitor.mount()
        seen = 0
        while ticks is None or seen < ticks:
            call("draw")
            routed = call("poll_interaction", timeout_ms=100)
            outcome = (routed or {}).get("outcome") or {}
            if outcome.get("kind") == "quit":
                break
            if outcome.get("kind") == "action" and monitor.act(outcome["action"]):
                break
            if monitor.tick():
                seen += 1


if __name__ == "__main__":
    main(sys.argv[1:])
