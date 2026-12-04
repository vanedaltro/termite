# Add a live inspector (devtools)

## Why

Termite already exposes inspection: component queries, `inspect`,
`inspect_cell`, `widget_state`, snapshots, a watched stylesheet and
structured diagnostics. Each one answers a single request from the host
program. To see why a running application looks or behaves the way it does,
a developer has to write that host code. Textual's devtools and browser
developer tools show this live. Termite needs an equivalent that works the
same way from all six language APIs. It must never run unless the developer
turns it on.

## What Changes

- Add an opt-in live inspector to the session. Start it with
  `Session::start_devtools`, the `devtools_start` document operation or
  `TERMITE_DEVTOOLS=1` for live terminal sessions. Stop it with
  `stop_devtools`, `devtools_stop`, `close` or by dropping the session.
- While it runs, the inspector records a bounded ring buffer of events:
  routed input, actions, focus changes, widget outcomes, inspector
  selections and stylesheet edits. It also keeps the timings of the last 32
  drawn frames.
- Add data operations that the browser page uses and every binding can call.
  They return the component tree with keys, ids, classes, kinds and bounds;
  the computed style of a component, meaning the matched rules with their
  specificity, which declarations win, the final values and the painted
  cell; the event log with kind and sequence filters; frame timings; and the
  stylesheet source.
- Selecting a component outlines it in the terminal. F12 toggles a terminal
  inspect mode that outlines and labels the component under the mouse. A
  click in inspect mode selects that component instead of activating it.
- Apply stylesheet edits from the inspector through the same path as a
  watched-file reload, which keeps the last valid stylesheet and queues a
  diagnostic.
- Add a `devtools` Cargo feature. Its local HTTP server (tiny_http, already
  used by the browser transport) serves a plain HTML and JavaScript
  inspector page on 127.0.0.1 behind a random token. The C library enables
  the feature by default, and the `browser` feature implies it.

## Capabilities

### Modified Capabilities

- **developer-tools** Add the live inspector: opt-in activation with no
  overhead when stopped, inspector data operations, the terminal overlay and
  inspect mode, stylesheet edits through the reload path, and the
  token-protected local browser inspector.

## Impact

- Rust: new `termite::devtools` module and public types, new `Session`
  methods, hooks in polling, routing, widget events and drawing that do
  nothing while the inspector is stopped. Stylesheet rules keep their
  selector text and authored declarations for explanation.
- Scene protocol: eleven `devtools_*` operations (ABI 1.NEXT). Existing
  operations, replies and fixtures are unchanged. The feature catalog
  (`feature_capabilities`) is unchanged, so consumers detect the inspector
  by ABI version.
- Dependencies: no new crates. `tiny_http` and `getrandom` become part of
  the C library's default build through the `devtools` feature.
- Security: a new local HTTP surface. It is opt-in, bound to loopback,
  protected by a token and by host and origin checks, and limited to
  read-mostly inspector operations. It is documented in `docs/devtools.md`
  and listed in `SECURITY.md`.
