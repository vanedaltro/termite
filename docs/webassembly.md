# WebAssembly

Termite apps can run entirely inside a web page. The runtime compiles for
`wasm32-unknown-unknown`, a headless session runs in the page, and the
[browser transport](browser-transport.md)'s page script paints its frames.
No server is involved: the website's [playground](https://vanedaltro.github.io/termite/playground.html)
runs the calculator, the quick-start counter, the tutorial to-do list and the
[system monitor](../crates/termite/examples/system_monitor.rs) this way.

## Build the demos

```sh
rustup target add wasm32-unknown-unknown
just wasm
just site-serve
```

`just wasm` builds the `termite-web` crate with the `wasm` profile (optimized
for size, no unwinding) into
`target/wasm32-unknown-unknown/wasm/termite_web.wasm`. `just site` and
`just site-serve` pass that module to `site/build.py --wasm`, which copies it
next to the demo page. Open <http://localhost:8000/termite/playground.html>.
Without the module the site still builds, and each demo shows a note with the
command that adds it. The Pages workflow always builds the module, and CI
loads the playground in Chromium.

## How it fits together

| Piece | Where | Role |
| --- | --- | --- |
| `web` feature | `crates/termite` | The browser frame and input protocol without a server: `termite::browser::BrowserPage`. `browser` builds on it and adds the HTTP host. |
| WebAssembly target | `crates/termite` | Crossterm, the live terminal, signal handling and `libc` are compiled only for other targets. `Session::live` returns `UnsupportedOperation` on WebAssembly; use `Session::headless`. |
| `termite-web` | `crates/termite-web` | The demo module. It compiles the examples `calculator.rs`, `counter.rs`, `system_monitor.rs` and `tutorial_4.rs` unchanged and exports six plain functions. Not published. |
| Demo page | `site/demo/` | `termite-web.js` loads the module with no generated bindings, opens the demo named by `?app=`, and installs it as the painter's transport. |
| Painter | `crates/termite/src/browser/app.js` | The same script `BrowserHost` serves. It sends packets to `window.termiteTransport` when a page provides one, and to `POST /session` otherwise. |

Each demo is a headless session wrapped in a `BrowserPage`. The page sends the
same version 1 JSON packets it would send to `BrowserHost` (`connect`,
`input`, `refresh`, `disconnect`) and gets the same replies: a frame response
with status 200, or the HTTP status and message the host would refuse the
packet with. The painter's 120 ms heartbeat sends `refresh`, and the session
clock advances by the page time between packets, so timers, animations,
caret blinking and clocks keep running. The page sets the session's wall time
from the browser clock and time zone offset when it opens a demo. The system
monitor reads that clock before each packet is answered, so the heartbeat
alone makes it sample: each new second appends to its live network chart and
updates its big digits, and every two seconds it rebuilds the other panels.

The painter also asks for the semantic tree, so screen readers read the demos
through the same ARIA mirror as a `BrowserHost` page: roles, names and states
over the painted widgets, `aria-activedescendant` for the focused node, live
regions for announcements, and accessibility actions when a reader presses a
mirror element ([browser transport](browser-transport.md#accessibility)).
`termite-web` needs no change for it.

## Use it from your own app

Enable the `web` feature and build a `cdylib` for `wasm32-unknown-unknown`:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
termite-tui = { version = "0.4", features = ["web"] }
```

Create the session with `Session::headless`, mount your view, and wrap it:

```rust
let mut session = Session::headless(Size::new(80, 24), Theme::default())?;
session.set_wall_time(WallTime::new(unix_seconds, utc_offset_seconds)?)?;
session.submit(view(&state))?;
let mut page = BrowserPage::new(session)?;
// For every packet the painter sends:
let reply = page.handle(packet_bytes, page_time, |session, routed| {
    // Apply the routed outcome to your state and submit the new view.
    Ok(())
})?;
```

`PageResponse::Frame` holds the JSON body to hand back to the painter.
`PageResponse::Rejected` carries the status and message for a refused packet,
and `PageResponse::Closed` reports that the client disconnected.
`crates/termite-web/src/lib.rs` is a complete host in about 250 lines,
including the exported functions, and `site/demo/termite-web.js` is the
matching JavaScript.

## Limits

- `wasm32-unknown-unknown` has no threads, so `Session::spawn_worker` and
  its variants return an I/O error. Timers, animations and the other
  scheduler features run on the session clock and work.
- There is no terminal: `Session::live`, inline and fixed viewports, terminal
  backends and transport effects that write escape sequences are unavailable.
  Clipboard copies reach the page as the browser transport delivers them.
- The demo module is about 2.6 MB uncompressed. Pages and most static hosts
  serve it compressed.
- The optional `syntax` feature's Tree-sitter grammars are C code and are not
  part of the WebAssembly build.
