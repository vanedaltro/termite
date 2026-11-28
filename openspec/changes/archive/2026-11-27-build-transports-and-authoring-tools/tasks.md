## 1. Review

- [x] Review the proposal, design, capability matrix, and acceptance checkpoints with the maintainer.

## 2. Terminal and frame contracts

- [x] Add viewport, backend, capability, and options-constructor contracts while preserving existing API and ABI behavior.
- [x] Implement fullscreen, fixed, and inline rendering with viewport-local input, cursor control, clipping, redraw, and inline scrollback insertion.
- [x] Implement safe buffer operations and custom drawing with equivalent hosted and foreign frame output.
- [x] Test terminal mode ownership, rollback, resize, and teardown. Local PTYs cover Crossterm clipping, resize, insertion and rollback, and the three opt-in fullscreen backends.

## 3. Browser and alloc-only profiles

- [x] Implement the opt-in browser adapter and reference client with normalized input, frame delivery, presentation, and disconnect cleanup.
- [x] Extract shared rendering primitives and selected widgets into the alloc-only Rust profile and compile an embedded consumer.

## 4. Authoring tools

- [x] Deliver deterministic replay, cell and component inspection, runtime diagnostics, and SVG snapshot export.
- [x] Implement hosted stylesheet watching and last-valid stylesheet retention with source diagnostics.
- [x] Add and document idiomatic composition helpers for Rust, C, C++, Python, Go, and Lua.

## 5. Verify and deliver

- [x] Verify profile-specific PTY, browser, embedded-build, and shared replay checkpoints. Rerun Milestones 1–4 regressions.
- [x] Record the tested profile matrix, validate OpenSpec, verify delivery on remote main, and archive the completed change.

Linux and macOS passed the 22-step transport and 4-step authoring replays across Rust, C, C++, Python, Go, and Lua. The run also verified fullscreen, fixed, and inline PTYs, the three opt-in fullscreen backends, and Milestones 1–4. Linux ran Chromium parity and teardown checks and built the bare-metal consumer for `thumbv7em-none-eabihf`. The tested [implementation revision](https://github.com/vanedaltro/termite/commit/eb5423f2d43bd793d3e92a26cd287f9b61fdbf5d) reached remote main. [Consumer CI](https://github.com/vanedaltro/termite/actions/runs/46091975140)
