# Design for WebAssembly sessions and live demos

## Context

The [browser transport](../../../../docs/browser-transport.md) serves a headless session to
Chromium: `BrowserHost` owns a `tiny_http` socket, answers version 1 JSON packets on
`POST /session`, and serves `app.js`, which paints frame cells as positioned spans and sends
normalized input. The session itself is already transport-neutral: a headless session uses a
manual clock and an in-memory backend. What ties Termite to a native host is the terminal I/O
(Crossterm, `libc`, signal handling), the socket and the host wall clock.

## Goals

- Compile `termite-tui` for `wasm32-unknown-unknown` without changing native behaviour.
- Reuse the browser transport's protocol and page painter rather than writing a second renderer.
- Keep the toolchain small: no new dependencies, no generated bindings.
- Run the repository's own examples, so the demos cannot drift from the code they show.

## Decisions

### Gate terminal I/O by target, with an uninhabited live terminal

`crossterm` moves to a `cfg(not(target_arch = "wasm32"))` dependency, and the `terminal`,
`panel` and `backend_output` modules compile only there. On WebAssembly a stand-in
`LiveTerminal` wraps `Infallible`: `open` returns `UnsupportedOperation`, and every other method
is an empty match. The session's live and suspended paths therefore compile unchanged and are
unreachable. `libc` was already a `cfg(unix)` dependency, and the host wall clock already falls
back to UTC on other targets. Alternatives considered: a `terminal` Cargo feature would change
the default feature set and every consumer's manifest; `cfg` attributes throughout `lib.rs`
would touch dozens of call sites.

### Split the browser module into a protocol core and the HTTP host

`browser/mod.rs` (feature `web`) holds the packet types, frame serialization, input application
and a `Connection` that answers one packet: frame, rejection (status and message), disconnect, or
protocol error. `browser/host.rs` (feature `browser = ["web", ...]`) keeps the socket, headers,
origin and token checks, body limits and timeouts, and calls `Connection::handle` with a closure
that measures elapsed time from `Instant`. Validation order, status codes, messages, sequence
numbering and clock advancement are moved, not rewritten, so the HTTP host replies identically;
the Chromium verifier (`just browser`) is the regression check.

`BrowserPage` is the public in-process host: `handle(packet, now, dispatch)` takes the host's
monotonic time and advances the session clock by the time between accepted packets, so it never
reads `Instant` (which panics on `wasm32-unknown-unknown`). It reports `PageResponse::Frame`,
`Rejected { status, message }` with the HTTP host's values, or `Closed(BrowserExit)`. The caller
sets the wall time with `Session::set_wall_time`.

### A page-provided transport for the painter

`app.js` uses `window.termiteTransport` when a page defines one and otherwise builds the HTTP
transport from the URL fragment token, as before. A transport is `{unavailable, send(message),
disconnect()}`; `autofocus: false` lets an embedded demo wait for a click instead of taking focus
from the surrounding page. The WebAssembly transport answers in a later task: answering within
the same task repaints between `pointerdown` and `mousedown`, and Chromium then moves focus away
from the detached cell that was clicked, losing the first click.

### Hand-written glue instead of wasm-bindgen

The module exports `termite_web_buffer`, `termite_web_open`, `termite_web_send`,
`termite_web_reply`, `termite_web_reply_length` and `termite_web_close`, all safe `extern "C"`
functions over one input buffer and one reply buffer, and imports nothing. `site/demo/termite-web.js`
is about 80 lines. wasm-bindgen would add a build-time CLI pinned to the crate version and
generated JavaScript for an interface of six functions.

### Reuse the examples as modules

`termite-web` includes `calculator.rs`, `counter.rs` and `tutorial_4.rs` with `#[path]`. The
examples expose their app logic as `pub(crate)` items (the calculator's `App::mount`/`act`, the
counter's `view`/`update`, and the to-do list's `update`, split from its polling `step`). Their
`main` functions, terminal behaviour and `--svg` frames are unchanged; the README screenshots
stay byte-identical. Quitting is ignored in the page.

### Website integration that degrades without the module

`site/build.py --wasm FILE` copies the module, `app.js` and `style.css` beside `site/demo/`.
`<!-- demo: name "title" -->` directives become iframes when the module is present and a note
with a fallback screenshot when it is not, so `python3 site/build.py` works without the wasm
toolchain. The demo page also reports a missing module or an unknown demo name in its status
line. A size-optimized `wasm` Cargo profile (opt-level `s`, LTO, abort on panic, stripped) keeps
the module near 2.6 MB uncompressed; it does not affect native profiles.

## Risks and limits

- Workers spawn threads, which `wasm32-unknown-unknown` lacks: `spawn_worker` returns an I/O
  error there. Timers and animations use the session clock and work.
- The `syntax` feature's Tree-sitter grammars are C and are not built for WebAssembly.
- Each demo iframe instantiates its own module; browsers cache the download.

## Verification

- Native: `crates/termite/tests/browser_page.rs` (protocol answers, rejections, closing, clock)
  and `crates/termite-web/tests/demos.rs` (the three demos driven by packets and through the
  exported functions).
- WebAssembly: CI builds the module on Rust 1.88 and lints it with clippy for the wasm target.
- Chromium: `tests/verify_wasm.cjs` loads the landing page and the playground, clicks and types
  into the calculator, counter and to-do list, reads results from the painted DOM cells, checks the
  heartbeat, and checks the fallback notes of a build without the module.
- Regression: `just browser`, `just replay` and `just screenshots` are unchanged.
