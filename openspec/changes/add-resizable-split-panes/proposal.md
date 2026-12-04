# Add resizable split panes

## Why

Workspace applications put a navigator, an editor and a console side by side and let the user decide how much room each gets. Termite can arrange fixed rows, columns, grids and docks, but an application that wants a draggable divider has to track the pointer, compute sizes, repaint and remember them itself, in every language. Textual applications reach for a splitter for the same reason. A shared split container gives all six APIs the same resizing, collapse and persistence behavior.

## What Changes

- Add an opt-in `split` scene node and `Node::split` with horizontal and vertical orientation, two or more panes and nesting. One-cell dividers separate the panes and paint a grip.
- Size panes from optional initial, minimum and maximum lengths in cells or fractions of the shared space. Sizes are fitted to the limits and the available space.
- Drag a divider with pointer capture and a resize pointer shape. Resize from the keyboard on the focused split with a configurable step, Home and End, and divider selection.
- Collapse and expand collapsible panes with a double click on a divider, Enter or Space, or `set_split_collapsed`.
- Scale user sizes in proportion when the terminal resizes, within the limits, and keep them across keyed resubmission.
- Report sizes through `widget_state` and `split_resized` widget events, and set them with `set_split_sizes`.
- Style dividers with the `splitter-divider`, `splitter-divider-hover` and `splitter-divider-active` widget parts.
- Clip and hit test panes and dividers correctly while dragging, inside scroll regions, under overlays and with maximize and restore.
- Show the feature in a new `split` showcase scene with a screenshot.

Existing node kinds, fixtures and screenshots are unchanged. The protocol additions are additive and documented at ABI 1.NEXT; the integrator assigns the ABI minor version.

## Capabilities

### Modified Capabilities

- **layout-and-scrolling** Add resizable split panes to the layout primitives.

## Impact

- `crates/termite/src/split.rs` (new), `view.rs`, `render.rs`, `routing.rs`, `document.rs`, `parts.rs`, `stylesheet.rs` and small hooks in `lib.rs`, `widget.rs`, `component.rs`, `loading.rs`, `deferred_mount.rs` and `maximize.rs`.
- Scene protocol: the `split` node kind, the `set_split_sizes` and `set_split_collapsed` operations, the split `widget_state` shape and the `split_resized` widget event.
- Tests: native `crates/termite/tests/split_panes.rs`, the `split-panes` replay fixture, a live Crossterm PTY drag in `tests/verify_transport.py` and a Chromium drag in `tests/verify_browser.cjs` with the browser example's `--split-panes` scene.
- Docs: `docs/dashboard-protocol.md`, `docs/support-matrix.md`, `README.md`, `CHANGELOG.md`, the website gallery and `docs/screenshots/showcase-split.png`.
