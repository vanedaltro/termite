## 1. Review

- [x] Review the proposal, design, capability matrix, and acceptance checkpoints with the maintainer.

## 2. Terminal and frame contracts

- [x] Add viewport, backend, capability, and options-constructor contracts while preserving existing API and ABI behavior.
- [x] Implement fullscreen, fixed, and inline rendering with viewport-local input, cursor control, clipping, redraw, and inline scrollback insertion.
- [x] Implement safe buffer operations and custom drawing with equivalent hosted and foreign frame output.
- [ ] Test terminal mode ownership, rollback, resize, and teardown. Verify compatible optional backends and document unsupported combinations. Local Crossterm PTYs cover clipping, resize, insertion, and rollback.

## 3. Browser and alloc-only profiles

- [x] Implement the opt-in browser adapter and reference client with normalized input, frame delivery, presentation, and disconnect cleanup.
- [x] Extract shared rendering primitives and selected widgets into the alloc-only Rust profile and compile an embedded consumer.

## 4. Authoring tools

- [x] Deliver deterministic replay, cell and component inspection, runtime diagnostics, and SVG snapshot export.
- [x] Implement hosted stylesheet watching and last-valid stylesheet retention with source diagnostics.
- [ ] Add and document idiomatic composition helpers for Rust, C, C++, Python, Go, and Lua.

## 5. Verify and deliver

- [ ] Verify profile-specific PTY, browser, embedded-build, and shared replay checkpoints. Rerun Milestones 1–4 regressions.
- [ ] Record the tested profile matrix, validate OpenSpec, verify delivery on remote main, and archive the completed change.
