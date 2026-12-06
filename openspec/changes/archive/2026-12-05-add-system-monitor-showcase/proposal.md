# Add a system monitor showcase

## Why

The chart features delivered today (histograms, stacked and grouped bars,
heatmaps, candlesticks, box plots, pie charts, threshold lines, log and second
Y axes, crosshairs with zoom and pan, live rolling series and big-digit text)
each have their own example, fixture and screenshot, but nothing shows them
working together in one application, through another language, and in the
browser. A btop-style system monitor is the dashboard people expect a terminal
UI runtime to build, and it doubles as an end-to-end test of the features in
combination: one frame mixes live appends, keyed resubmission of an
interactive chart, breakpoint layouts and the no-color fallbacks.

## What Changes

- Add a `system_monitor` Rust example: a big-digit clock and CPU, memory and
  network headlines; an interactive CPU history with a dashed 90% alert line,
  the load average on a second Y axis and the crosshair, zoom and pan; a live
  network chart that each new second is appended to, with a link-capacity
  line and packets on a second Y axis; a per-core heatmap over time; stacked
  memory bars; a latency histogram and per-endpoint box plots; and a process
  table. Keys toggle help, sort the processes and pause; Escape and `q` quit.
- Drive it from a deterministic, seeded simulation whose readings are pure
  functions of the session clock's second, computed with integer hashing and
  `+ - * /` only, so every platform and WebAssembly agree bit for bit.
- Lay it out with breakpoint classes that collapse panels on narrow and short
  terminals.
- Port it to Python (`examples/python/monitor.py`) through the scene
  protocol, using `append_chart_points`, `set_big_text` and `update` for the
  per-second updates; at the same clock the Python screen matches the Rust
  snapshot cell for cell.
- Add it to the WebAssembly demo module, the playground and the landing
  page, where the painter's heartbeat alone drives the sampling.
- Add snapshot tests at a fixed clock, a PTY check of the running example,
  a Python test, native and Chromium checks of the WebAssembly demo, a
  screenshot, a gallery entry and README and changelog sections.

No runtime, protocol, C ABI, reply, fixture or existing frame changes.

## Capabilities

### Modified Capabilities

- **widget-gallery** Add the system monitor showcase.

## Impact

- New: `crates/termite/examples/system_monitor.rs`,
  `examples/python/monitor.py`, `tests/python/test_monitor.py`,
  `crates/termite/tests/snapshots/system_monitor_{wide,narrow}.snap`,
  `docs/screenshots/app-system-monitor.png`.
- Changed: `crates/termite-web` (the `monitor` demo), `site/` (playground,
  landing page, gallery), `tests/verify_wasm.cjs`,
  `tests/verify_transport.py` (`--system-monitor`),
  `tests/verify-snapshot-bindings.sh`, the CI consumers job, `justfile`,
  `README.md`, `CHANGELOG.md` and `docs/webassembly.md`.
