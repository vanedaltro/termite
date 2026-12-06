# Close the runtime gaps found after Milestone 8

## Why

Milestone 8 shipped with four known gaps:

- An awaiting `async def` handler in the Python app layer held up the
  whole app: input, other widgets, timers and repaints waited for it.
  Textual gives every widget its own message pump, so only that widget
  waits.
- An app without a theme kept some dark colours (`$panel`, `$boost`, ...)
  after `toggle_dark` switched it to light. The stopwatch example set
  `THEME = "dark"` to work around it.
- The Tokio `async_dashboard` example simulated its network delay with
  `tokio::time`; no real network was used.
- Some tests waited for asynchronous work with fixed sleeps, which flaked
  on loaded CI runners (one already did in the asyncio pull request).

## What Changes

- The Python app layer gives each node (the app, every screen and widget)
  its own message pump. A handler that returns an awaitable runs as a
  task in its node's pump; the node's later messages, actions, timer ticks
  and `call_later` callbacks wait for it, other nodes do not. Per-node
  order, bubbling after an awaited handler and `call_next`-style watchers
  are kept; a timer that falls due while its node is busy runs once; a
  widget that unmounts has its running handler cancelled. All existing
  tests and examples pass unchanged, so the new model is the default and
  there is no serial opt-in. `Pilot.wait_until(predicate, timeout)` waits
  for a condition.
- The root cause of the theme bug: the Python and Go layers registered
  their default colours as explicit session tokens, which by design
  override every palette. The `token` operation gains `"fallback": true`
  (ABI 1.NEXT) and Rust gains `Session::set_fallback_color_token`: a
  fallback token sits below the selected palette, so `switch_theme`
  replaces it. The Python `DEFAULT_TOKENS` and Go `tui.DefaultTokens` are
  registered as fallbacks. Without the field, `token` behaves as before.
- `async_dashboard` starts a small HTTP/1.1 JSON server on `127.0.0.1`
  (`tokio::net::TcpListener`) with varying per-service latency; its tasks
  fetch from it over TCP with a minimal hand-written client and time each
  round trip. `--url http://host[:port]/path` fetches an external plain
  HTTP endpoint instead (no TLS). The example's tests run the server and
  client over loopback in CI. The Tokio dev-dependency gains its `net`
  feature (adds `socket2` to the lock file for tests and examples only).
- Fixed sleeps that waited for asynchronous work become condition waits
  with generous deadlines, and CONTRIBUTING.md gets a section on writing
  reliable tests.

## Impact

- Specs: `python-app-layer` (pumps, pilot condition waits, default
  tokens), `styling-and-motion` (fallback tokens), `terminal-runtime`
  (the async dashboard over real TCP), `go-app-layer` (default tokens).
- Code: `bindings/python/termite_tui/app/_app.py`, `_pump.py`,
  `_widget.py`, `_pilot.py`; `crates/termite/src/{stylesheet,lib,document}.rs`;
  `bindings/go/tui/app.go`; `crates/termite/examples/async_dashboard.rs`.
- Protocol: one optional field on `token` (ABI 1.NEXT); every existing
  fixture replays unchanged and every existing snapshot is unchanged.
- The stopwatch keeps `THEME = "dark"`: it selects the full dark theme
  (screen background and widget styles), which an app without a theme does
  not get, so removing it would change its design and snapshots. It is no
  longer a workaround.
