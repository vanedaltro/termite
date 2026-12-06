## 1. Per-node message pumps (Python)

- [x] 1.1 Add `Pump`, `Delivery`, `Call` and `Await`. [_pump.py](../../../bindings/python/termite_tui/app/_pump.py)
- [x] 1.2 Route handler results, actions, timer ticks (coalesced per timer) and `call_later` through the owning node's pump; deliver messages node by node, parking at busy nodes and resuming after an awaited handler; continue finished tasks on the loop pass. [_app.py](../../../bindings/python/termite_tui/app/_app.py) · [_widget.py](../../../bindings/python/termite_tui/app/_widget.py)
- [x] 1.3 Cancel a node's pump when it unmounts, run `on_unmount` outside the pumps, cancel every pump on exit and resolve idle waiters only when no pump is busy.
- [x] 1.4 Add `Pilot.wait_until`. [_pilot.py](../../../bindings/python/termite_tui/app/_pilot.py)
- [x] 1.5 Run every existing Python test and example under the new model (they pass unchanged, so no serial opt-in is kept) and `mypy --strict`.
- [x] 1.6 Test two widgets with one handler waiting on a controlled event: the other widget, a key binding, timers and repaints continue; per-widget order and one coalesced tick; cancellation on unmount. Both tests fail against the old pump. [test_app_async.py](../../../tests/python/test_app_async.py)

## 2. Theme switches replace default tokens

- [x] 2.1 Find the root cause: the app layers registered their defaults as explicit tokens, which override every palette.
- [x] 2.2 Add fallback tokens below the palette in `Styles::refresh_tokens`, `Session::set_fallback_color_token` and `"fallback": true` on `token`. [stylesheet.rs](../../../crates/termite/src/stylesheet.rs) · [lib.rs](../../../crates/termite/src/lib.rs) · [document.rs](../../../crates/termite/src/document.rs)
- [x] 2.3 Register Python `DEFAULT_TOKENS` and Go `tui.DefaultTokens` as fallbacks; `WithToken` stays explicit. [app.go](../../../bindings/go/tui/app.go)
- [x] 2.4 Rust tests: a switch re-resolves every token, fallbacks the palette lacks and explicit tokens stay, and fallbacks without a palette draw like explicit tokens. [theme_palettes.rs](../../../crates/termite/tests/theme_palettes.rs)
- [x] 2.5 Python `toggle_dark` test with `inspect_cell` (fails without the fix) and a Go `switch_theme` test. [test_app_compose.py](../../../tests/python/test_app_compose.py) · [app_test.go](../../../bindings/go/tui/app_test.go)
- [x] 2.6 Add the `theme-fallback-tokens` replay fixture and register it. [fixture](../../../tests/fixtures/theme-fallback-tokens.ndjson)
- [x] 2.7 Keep the stopwatch's `THEME = "dark"`, which now selects the full dark theme by design; its snapshots are unchanged.

## 3. Real network in the Tokio example

- [x] 3.1 Start an HTTP/1.1 JSON server on 127.0.0.1 with per-service latency and fetch from it with a minimal `tokio::net` client; add `--url` for plain `http://` endpoints and refuse `https://`. [async_dashboard.rs](../../../crates/termite/examples/async_dashboard.rs)
- [x] 3.2 Test the server and client over loopback, a headless run, a refused URL, URL parsing and response decoding; enable the example's tests and run them in CI and `just tokio`. [Cargo.toml](../../../crates/termite/Cargo.toml) · [foundation.yml](../../../.github/workflows/foundation.yml) · [justfile](../../../justfile)
- [x] 3.3 Check the PTY dashboard test still passes and update the roadmap caveat. [roadmap.md](../../roadmap.md)

## 4. Flaky-test audit

- [x] 4.1 Classify every fixed sleep in the Python, Go, Rust, C, Playwright and PTY tests.
- [x] 4.2 Replace the ones that wait for asynchronous work: the Python progress and worker tests, the Go tests that waited for `Run` to start, the WebAssembly heartbeat and the PTY style transition. [verify_wasm.cjs](../../../tests/verify_wasm.cjs) · [verify_transport.py](../../../tests/verify_transport.py)
- [x] 4.3 Add "Writing reliable tests" to CONTRIBUTING.md. [CONTRIBUTING.md](../../../CONTRIBUTING.md)

## 5. Documentation

- [x] 5.1 Describe the pump model, the real-network example and fallback tokens. [async.md](../../../docs/async.md) · [python-apps.md](../../../docs/python-apps.md) · [go.md](../../../docs/go.md) · [dashboard-protocol.md](../../../docs/dashboard-protocol.md)
- [x] 5.2 Update the support matrix, README, CHANGELOG and roadmap. [support-matrix.md](../../../docs/support-matrix.md)
