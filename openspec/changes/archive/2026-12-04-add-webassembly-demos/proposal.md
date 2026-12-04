# Run Termite apps in the browser through WebAssembly

## Why

The browser transport already paints a Termite session in Chromium, but it needs a local
server process. People evaluating Termite from the website cannot try an app without cloning
and building the repository. A WebAssembly build lets the same runtime and the same page
painter run inside a static web page, so the website can show working apps instead of
screenshots, and applications can embed a Termite view in a page with no backend.

## What Changes

- `termite-tui` compiles for `wasm32-unknown-unknown`. Crossterm, the live terminal, signal
  handling and `libc` are built only for other targets; native builds are unchanged.
- A new opt-in `web` feature provides the browser frame and input protocol without a socket:
  `termite::browser::BrowserPage` answers the same version 1 packets in-process. The existing
  `browser` feature builds on it and keeps its HTTP host, URL, headers and replies.
- The browser page painter accepts a page-provided transport (`window.termiteTransport`) and
  otherwise talks to `BrowserHost` exactly as before.
- A new unpublished `termite-web` crate compiles the calculator, quick-start counter and
  tutorial to-do examples, unchanged, into one module with a six-function interface and no
  imports, loaded by a small hand-written script.
- The website gains a "Try it live" section on the landing page and a playground page. The
  Pages workflow builds the module; without it the site builds and shows a note instead.
- `just wasm`, `just wasm-check`, and `just site`/`just site-serve` include the demos when built.
  CI builds the module and drives the playground in Chromium.

No C ABI or scene protocol change: the feature does not reach the document protocol, and no
ABI version bump is needed.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- **rendering-and-platforms** Add WebAssembly sessions and the in-process browser page.
- **developer-tools** Add live website demos built from the repository's examples.

## Impact

- Code: `crates/termite/src/browser/` (split into protocol core and HTTP host),
  `crates/termite/src/terminal_wasm.rs`, `crates/termite-web/`, three examples expose their app
  logic to the demo crate, `site/` and `tests/verify_wasm.cjs`.
- Dependencies: none added. `crossterm` becomes a non-wasm target dependency.
- CI: a `wasm` job and a WebAssembly clippy step; the Pages workflow builds the module.
