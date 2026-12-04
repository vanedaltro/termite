## 1. Runtime for WebAssembly

- [x] 1.1 Build Crossterm, the live terminal, panel and terminal output only for non-wasm targets, with an uninhabited `LiveTerminal` stand-in that reports `UnsupportedOperation` on WebAssembly.
- [x] 1.2 Add the `web` feature; make `browser` build on it.
- [x] 1.3 Move the browser protocol into a transport-neutral core and keep the HTTP host's validation order, statuses, messages and clock handling.
- [x] 1.4 Add `BrowserPage` with `PageResponse` and `BrowserExit` for in-process hosts.
- [x] 1.5 Check that `termite-tui` builds and lints cleanly for `wasm32-unknown-unknown` on Rust 1.88 and the pinned clippy.

## 2. Demo module

- [x] 2.1 Add the unpublished `termite-web` crate with the calculator, quick-start counter and tutorial to-do examples compiled in through `#[path]`.
- [x] 2.2 Expose the examples' app logic as `pub(crate)` items without changing their terminal behavior or `--svg` frames.
- [x] 2.3 Export six import-free functions for opening demos, sending packets, reading replies and closing.
- [x] 2.4 Add the size-optimized `wasm` Cargo profile and the `just wasm` recipe.

## 3. Page and website

- [x] 3.1 Let `app.js` use a page-provided transport and keep the HTTP transport as the default.
- [x] 3.2 Add the demo page and its loader script, answering in a later task so the first click keeps focus.
- [x] 3.3 Add `--wasm` and `<!-- demo: -->` directives to `site/build.py`, with fallback notes when the module is missing.
- [x] 3.4 Add the "Try it live" landing section, the playground page and the WebAssembly guide.
- [x] 3.5 Build the module in the Pages workflow and include it in `just site` and `just site-serve` when built.

## 4. Verification

- [x] 4.1 Native protocol tests for `BrowserPage`. [browser_page.rs](../../../../crates/termite/tests/browser_page.rs)
- [x] 4.2 Native demo and exported-function tests. [demos.rs](../../../../crates/termite-web/tests/demos.rs)
- [x] 4.3 Chromium playground checks with and without the module, in `just wasm-check` and a CI `wasm` job. [verify_wasm.cjs](../../../../tests/verify_wasm.cjs)
- [x] 4.4 Existing browser verifier, fixture replay and screenshots unchanged.
- [x] 4.5 Document the feature in the guide, README, support matrix, browser transport guide and changelog.
