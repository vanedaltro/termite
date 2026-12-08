## 1. Cell grid and geometry

- [x] 1.1 Add `CellBuffer::put_glyph` and `restyle`, and report whether the internal writer wrote. [Buffer](../../../../crates/termite-render/src/buffer.rs)
- [x] 1.2 Add `Rect::inner`, `union`, `offset`, `intersects`, `area`, `rows` and `columns`. [Geometry](../../../../crates/termite-render/src/geometry.rs)

## 2. Immediate-mode API

- [x] 2.1 Add `immediate::Buffer`, `CellMut` and `CellStyle` with wide-glyph-safe writes and style patches. [Buffer](../../../../crates/termite/src/immediate/buffer.rs)
- [x] 2.2 Add `Layout`, `Constraint`, `Flex`, `Direction` and `Margin` with the documented integer rules. [Layout](../../../../crates/termite/src/immediate/layout.rs)
- [x] 2.3 Add `Frame`, `ImmediateWidget`, `StatefulImmediateWidget` and the retained-node renderer behind `Frame::render_node`. [Frame](../../../../crates/termite/src/immediate/frame.rs)
- [x] 2.4 Add `ImmediateTerminal` and `ImmediateRenderer` (draw, try_draw, prepare, size refresh, cursor, events, waker, async events, injection). [Terminal](../../../../crates/termite/src/immediate/terminal.rs)
- [x] 2.5 Add `Block`, `Paragraph`, `Tabs`, `List` with `ListState`, `Clear`, and immediate implementations for Termite's data widgets. [Widgets](../../../../crates/termite/src/immediate/widgets.rs)
- [x] 2.6 Add `Node::immediate` and the `Kind::Immediate` painter, sharing the cell-buffer painting code. [View](../../../../crates/termite/src/view.rs) · [Render](../../../../crates/termite/src/render.rs)

## 3. Proof

- [x] 3.1 Add `immediate_demo` (tabs, gauges, sparkline, list, chart, a retained table, inline viewport) and its retained version. [Example](../../../../crates/termite/examples/immediate_demo.rs)
- [x] 3.2 Test that both versions draw identical attributed frames for every tab at three sizes and with a scrolled list, and store snapshots. [Tests](../../../../crates/termite/tests/immediate_mode.rs)
- [x] 3.3 Drive the demo in a PTY: fullscreen and inline, small output for a selection change, a tab switch to the retained table, and `q` restoring the terminal. [Transport](../../../../tests/verify_transport.py)

## 4. Verification

- [x] 4.1 Unit tests for the buffer, the layout solver edge cases and the widgets. [Buffer](../../../../crates/termite/src/immediate/buffer.rs) · [Layout](../../../../crates/termite/src/immediate/layout.rs) · [Widgets](../../../../crates/termite/src/immediate/widgets.rs)
- [x] 4.2 A diff test proving a whole-frame redraw writes only the changed cell. [Terminal](../../../../crates/termite/src/immediate/terminal.rs)
- [x] 4.3 Integration tests for frames, cursor, resize, keys, posts and wakes, a Tokio task, stateful widgets, retained nodes in frames, immediate regions in a retained view, a failed draw, a browser page and snapshots. [Tests](../../../../crates/termite/tests/immediate_mode.rs)

## 5. Ratatui path

- [x] 5.1 Add `crates/termite-ratatui-compat` as an unpublished, separate workspace: `TermiteBackend`, `RatatuiWidget`, `StatefulRatatuiWidget` and color and modifier conversion. [Crate](../../../../crates/termite-ratatui-compat/src/lib.rs)
- [x] 5.2 Test Ratatui widgets drawn through Ratatui's test backend and through Termite cell for cell, and Ratatui widgets inside a Termite frame. [Tests](../../../../crates/termite-ratatui-compat/tests/widgets.rs)
- [x] 5.3 Exclude the crate from the workspace and extend the dependency verifier to assert the boundary. [Verifier](../../../../tests/verify_dependency_profiles.py)
- [x] 5.4 Add `just ratatui-compat` and a CI job that tests, lints and audits the crate with `cargo deny`. [Justfile](../../../../justfile) · [Workflow](../../../../.github/workflows/foundation.yml)

## 6. Documentation

- [x] 6.1 Write the immediate-mode guide and the Ratatui porting guide, and list both on the site. [Guide](../../../../docs/immediate-mode.md) · [Porting](../../../../docs/porting-from-ratatui.md)
- [x] 6.2 Update the support matrix, README, CHANGELOG and the Milestone 9 roadmap entry. [Support matrix](../../../../docs/support-matrix.md) · [Roadmap](../../../roadmap.md)
