# Termite foundation design

## Context

Textual demonstrates the value of an application-level component model, named actions, and headless input automation. Ratatui provides frame composition and terminal-cell rendering. Raven demonstrates how one native library can support several language-specific interfaces. The [source review](../../../../docs/research/termite-tui-architecture.md) records the implementation paths and tradeoffs.

## Decisions proposed for review

### Own application behavior and delegate rendering

A native Rust crate owns typed components, session state, layout policy, focus, and event routing. A private adapter translates the resulting view into Ratatui widgets and buffers. Crossterm supplies terminal input and mode changes. Headless sessions render through the same component code and expose a read-only view of the resulting cells. Public Rust types stay independent of Ratatui and Crossterm so the adapter can evolve privately.

A private renderer keeps Termite free to change rendering engines. Building a cell renderer now would make Unicode width, clipping, and buffer diffing part of the first milestone. Publishing Ratatui types directly would couple Termite’s public API to the current rendering engine.

The initial tree has horizontal and vertical containers, labels, and buttons. The application keeps its business state, supplies node keys stable within each session, and submits a complete updated tree through a builder. Submission validates the entire tree before replacing it. The runtime retains focus by key and keeps other interaction state as needed. A small typed theme supplies color and text styles. The [graphical roadmap](../../../../docs/graphics-roadmap.md) sequences stylesheets, reactive updates, advanced layout, animation, overlays, rich content, and widgets as follow-on proposals.

### Use a caller-driven event loop

The caller owns the session and drives polling, rendering, and shutdown on its owner thread. One bounded poll step processes terminal or injected input and can yield a semantic action or a quit request. The application handles actions after the step returns, then updates the view. The example maps Escape to a quit request and treats Ctrl+C in raw mode as an input shortcut for clean shutdown. Idle polling waits for input up to the caller's deadline. One live session owns terminal state per process. The live backend assumes its caller grants exclusive access to the terminal and starts from the normal screen. It uses caller-managed Ratatui terminal construction and leaves process-wide panic and signal handlers under host control. Startup records each terminal change for rollback, and explicit close attempts each restoration step even if an earlier restoration step fails. Rust drop and binding cleanup provide fallback paths where their runtime permits it. Forced process termination and aborting panics can bypass cleanup.

### Share a versioned C ABI

Put the C ABI in a separate crate. Keep the surface at session, tree submission, event, frame snapshot, error, and lifecycle operations. Use opaque integral tokens for handles, fixed-width public value fields, and explicit byte lengths for UTF-8. A checked registry can distinguish released tokens from live ones and return an error for wrong-thread calls. Inputs are copied during calls, and outputs use caller-owned buffers with a size-query contract. Document pointer validity and handle lifetimes in the public header.

Export ABI version discovery, reserve stable numeric status and event meanings, and make incompatible layouts distinguishable. Catch unwinding Rust panics at the boundary, report a failure, and allow cleanup of affected sessions. If an unwind interrupts a session mutation, that session becomes close-only. The initial ABI passes data and returns events through polling. This keeps widget-level function calls and host callbacks outside the frame path. Use a compiled C client as the source of truth for symbol names, struct layout, and linkage. See the [Rust FFI guide](https://doc.rust-lang.org/nomicon/ffi.html).

### Keep language packages thin

| Language | Proposed entry point |
| --- | --- |
| Rust | Cargo crate with typed builders and a session API |
| C | Public header, shared library, and explicit lifecycle functions |
| C++ | Header wrapper with move-only RAII ownership and explicit close |
| Python | Typed facade over the C library, with a context manager and an initial ctypes packaging check |
| Go | cgo wrapper that owns a locked OS thread for session work and copies transient data |
| Lua | Lua 5.4 C module with userdata and explicit close via the C API |

Go serializes operations on the owner thread and marshals data within each cgo call. Lua raises Lua errors only after the Termite call returns. For Python, evaluate a compiled extension if the ctypes package cannot provide a reliable installed experience. Sources include the [cgo pointer rules](https://pkg.go.dev/cmd/cgo), the [Lua C API manual](https://www.lua.org/manual/5.4/manual.html#4), and the [PyO3 guide](https://pyo3.rs/).

### Test behavior before expanding the API

Drive identical headless input through all six examples. Compare action IDs and frame contents, including style and wide-character columns, using the [shared counter fixture](counter-conformance.md). Test live mode in a pseudoterminal with observable restoration after normal exit, startup failure where injectable, and a supported interrupt. Record input-to-frame time and ABI call counts on each measured platform before setting performance targets.

## Risks and decisions to confirm

- Ratatui's public widget and buffer behavior can change during dependency upgrades. Pin a compatible dependency range and run the headless fixtures before upgrading.
- Unicode width can vary by terminal. Document Termite's width policy and verify clipping and resize behavior with combining marks, wide characters, and zero-sized areas.
- Runtime packaging spans six languages. Confirm supported tools and platform targets, including Linux and macOS architectures, with clean install tests before advertising them.
- Confirm whether Windows joins the first acceptance matrix, whether the first milestone needs registry releases, and what license Termite should use. The bare `termite` name is already used on both crates.io and PyPI. Verify alternate registry names before release. [crates.io entry](https://crates.io/crates/termite) · [PyPI entry](https://pypi.org/project/termite/)
