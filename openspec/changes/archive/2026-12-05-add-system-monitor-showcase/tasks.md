## 1. Example

- [x] 1.1 Add the seeded, clock-driven machine simulation with integer hashing and exact arithmetic.
- [x] 1.2 Build the dashboard: big-digit headlines, the interactive CPU chart with an alert line and a second Y axis, the live network chart, the per-core heatmap, stacked memory bars, the latency histogram and box plots, and the process table.
- [x] 1.3 Append each new second and rebuild every two seconds, keeping the interactive chart's view.
- [x] 1.4 Add breakpoints, key help, sorting, pause and quit, `--svg`, `--no-color` and `--ticks`.

## 2. Other languages and the browser

- [x] 2.1 Port the dashboard to Python through the scene protocol with the live push operations.
- [x] 2.2 Add the `monitor` demo to `termite-web`, ticking before each packet so the heartbeat drives it.
- [x] 2.3 Add the monitor to the playground and its screenshot to the landing page and gallery.

## 3. Verification

- [x] 3.1 Rust snapshot tests at a fixed clock, wide and narrow, plus append, rebuild, key and zoom tests. [system_monitor.rs](../../../../crates/termite/examples/system_monitor.rs)
- [x] 3.2 Python test that matches the Rust snapshots and exercises the push operations. [test_monitor.py](../../../../tests/python/test_monitor.py)
- [x] 3.3 PTY check of the running example in CI. [verify_transport.py](../../../../tests/verify_transport.py)
- [x] 3.4 Native WebAssembly demo test and a Chromium playground check. [demos.rs](../../../../crates/termite-web/tests/demos.rs), [verify_wasm.cjs](../../../../tests/verify_wasm.cjs)
- [x] 3.5 Screenshot, README, changelog and WebAssembly guide.
