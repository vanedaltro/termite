# Termite

Termite is a Rust terminal UI runtime with C, C++, Python, Go, and Lua bindings. The [OpenSpec roadmap](openspec/roadmap.md) tracks the path from the foundation counter to a Textual-inspired toolkit.

## Run the foundation counter

```sh
cargo run --locked -p termite-tui --example counter
cargo run --locked -p termite-tui --example counter -- --headless
```

Tab and Shift+Tab select buttons, Enter activates them, and Escape or Ctrl+C exits. Headless mode replays a fixed sequence and prints semantic events and encoded styled frames.

## Run the native dashboard

```sh
cargo run --locked -p termite-tui --example dashboard
cargo run --locked -p termite-tui --example dashboard -- --headless
```

The dashboard exercises dock and grid layout, scrolling regions, custom drawing, owner-scoped updates, and a CSS-style accent switch. This dashboard implements [Milestone 2](openspec/changes/archive/2026-11-27-build-runtime-layout-and-styles/proposal.md).

## Run the interactive workspace

```sh
cargo run --locked -p termite-tui --example workspace
```

Use Ctrl+K for the command palette, Ctrl+H for keyboard help, and Escape to dismiss or exit. The [workspace protocol](docs/workspace-protocol.md) covers input reporting, scoped shortcuts, screens, and commands.

## Run the widget gallery

```sh
cargo run --locked -p termite-tui --example gallery
```

Use F1–F5 to switch between content, editors, controls, visuals, and motion.
Tab moves to a control and Escape exits. The gallery includes fields,
a syntax-highlighted editor, Markdown links, charts, a calendar, and
clock-driven transitions. Pass `-- --hyperlinks` to emit OSC 8 links
on terminals that support them. The [document protocol](docs/dashboard-protocol.md#content-choice-controls-and-motion)
covers capability discovery and use from all five foreign bindings.

## Run additional transport profiles

Use the `transport` example to try fixed and inline terminal viewports.
The optional `browser` feature runs the same session in Chromium, and
`termite-render` supports native Rust targets with an allocator.
[Terminal options and authoring](docs/transport-protocol.md) · [Browser transport](docs/browser-transport.md) · [Alloc-only rendering](docs/alloc-rendering.md)

## Verify the language bindings

```sh
cargo test --locked --workspace --all-targets
tests/verify-consumers.sh
```

The conformance script needs Rust, C11 and C++20 compilers, Python 3.9+, Go with cgo, pkg-config, and the Lua 5.4 interpreter and development headers. It stages the shared library, C and C++ headers, Python package and Go sources in a temporary directory, builds or loads each consumer there, and runs the counter in headless and live modes. It runs the [dashboard](docs/dashboard-protocol.md), [workspace](docs/workspace-protocol.md), and [gallery](tests/fixtures/gallery-content.ndjson) replays through all six APIs and checks live terminal cleanup. Set `GO`, `LUA`, `LUA_PKG_CONFIG`, `CC`, `CXX`, or `PYTHON` to select tools. On macOS with Homebrew Lua 5.4, set `LUA` to the interpreter in that formula's `bin` directory, `LUA_PKG_CONFIG=lua`, and `PKG_CONFIG_PATH` to its `lib/pkgconfig` directory.

The native API is in `crates/termite`. The foreign ABI and snapshot format are documented in [termite.h](crates/termite-ffi/include/termite.h). All bindings use the same ABI and require explicit or scoped session close. The C++, Python and Lua session APIs must run on their opening OS thread. The Go binding owns a dedicated thread.

The implementation uses Ratatui for terminal buffer diffs, Crossterm for terminal I/O, and unicode-segmentation and unicode-width for measuring text. Ratatui and Crossterm use MIT. The Unicode crates offer MIT or Apache-2.0. Cargo metadata records the dependency manifest license declarations.
