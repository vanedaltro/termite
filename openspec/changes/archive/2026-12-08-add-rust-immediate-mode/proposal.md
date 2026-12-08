# Add Rust immediate mode and a Ratatui porting path

## Why

Milestone 9 opens Termite to applications written in the immediate-mode
style that Ratatui made common in Rust: the application owns its loop and
state and redraws the whole screen every frame. Today a Rust application
must describe a retained node tree, and a Ratatui application has no path
to Termite short of a rewrite. Termite already has everything after the
frame (cell diffing, terminal output, color policy, capability fallbacks,
snapshots, SVG export, the browser transport); it lacks the per-frame API
in front of it.

## What Changes

- Add the `termite::immediate` module:
  - `ImmediateTerminal` (live fullscreen, inline or fixed viewports through
    `SessionOptions`, headless, or an existing session) with
    `draw(|frame| ...)`, `try_draw`, `prepare`, `next_event`,
    `next_event_async`, `waker`, `post`, `inject`, `set_stylesheet` and
    `session_mut`; and `ImmediateRenderer`, which presents frames through a
    session another transport drives (a `BrowserPage` for WebAssembly).
  - `Frame` with `area`, `buffer_mut`, `render_widget`,
    `render_stateful_widget`, `set_cursor_position`, `render_node` and
    `count`.
  - `Buffer`, a rectangle of Termite cells that keeps wide glyphs whole,
    with `set_string`, `set_stringn`, `set_style`, `cell`, `cell_mut`,
    `fill`, `clear`, `merge` and rich-text painting, and `CellStyle` patches.
  - `Layout` with `Length`, `Min`, `Max`, `Percentage`, `Ratio` and `Fill`
    constraints, `Flex` modes, margins and spacing, resolved by documented
    integer rules.
  - `ImmediateWidget` and `StatefulImmediateWidget`, implemented by
    `Block`, `Paragraph`, `Tabs`, `List` with `ListState`, `Clear`, closures,
    `&str` and Termite's data widgets (`LineGauge`, `Sparkline`,
    `ChartPresentation`, `BarChart`, `Histogram`, `Heatmap`, `PieChart`,
    `BigText`, rich text).
- Add `Node::immediate(key, size, paint)`, an immediate region inside a
  retained view, painted at its laid-out size.
- `termite-render` gains `CellBuffer::put_glyph` and `restyle` and `Rect`
  helpers (`inner`, `union`, `offset`, `intersects`, `area`, `rows`,
  `columns`).
- Add `crates/termite/examples/immediate_demo.rs` (tabs, gauges, a
  sparkline, a list, a chart and a retained table) with the same screen
  built with the retained API, and a PTY check.
- Add `docs/immediate-mode.md` and `docs/porting-from-ratatui.md`.
- Add `crates/termite-ratatui-compat` (`publish = false`), a separate Cargo
  workspace with its own lockfile: `TermiteBackend` implements Ratatui's
  `Backend` over an `ImmediateTerminal`, and `RatatuiWidget` and
  `StatefulRatatuiWidget` draw Ratatui widgets into Termite frames. The
  root workspace excludes it; the dependency verifier asserts that boundary.

No scene-protocol or C ABI change: immediate mode is a Rust API. Existing
fixtures, snapshots and screenshots are unchanged.

## Capabilities

### New Capabilities

- `rust-immediate-mode`: the immediate-mode terminal, frame, buffer,
  layout, widget traits, the adapters between immediate and retained
  rendering, and the Ratatui compatibility crate.

### Modified Capabilities

- `rendering-and-platforms`: the Ratatui-free requirement now also covers
  the optional adapter crate staying outside the workspace and every
  release profile.

## Impact

- Rust: new public module `termite::immediate`, `Node::immediate`, and
  additive `termite-render` methods. No behavior change for existing APIs.
- Tooling: `just immediate`, `just immediate-demo`, `just ratatui-compat`,
  a CI step for the demo's PTY check and a `ratatui-compat` CI job (test,
  clippy, `cargo deny`).
