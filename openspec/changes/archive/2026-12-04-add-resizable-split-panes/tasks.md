## 1. Runtime

- [x] 1.1 Add `Split`, `SplitPane`, `SplitLength`, `SplitOrientation` and `Node::split`, validate splits, and traverse their panes for keys, lifecycle, deferred mounting, loading covers and displayed children. [split.rs](../../../../crates/termite/src/split.rs)
- [x] 1.2 Resolve pane sizes from declared lengths and user sizes with proportional scaling and limit fitting, and arrange panes and dividers for painting, measurement and hit testing.
- [x] 1.3 Paint dividers with a grip and collapse markers, and layer the `splitter-divider`, `splitter-divider-hover` and `splitter-divider-active` parts.
- [x] 1.4 Route divider hover, captured drags, release events, double-click collapse and resize pointer shapes through `Routing`, releasing the capture on unmount, screen changes, focus loss and covered or hidden owners.
- [x] 1.5 Make splits focusable unless `keyboard` is false, route arrow, Home, End, Enter and Space keys, and keep splits out of default maximize.
- [x] 1.6 Retain sizes, collapsed panes and the active divider across keyed resubmission, and drop a hover that moved away after a resize.
- [x] 1.7 Add `Session::split_state`, `set_split_sizes` and `set_split_collapsed`, and the `SplitResized` widget outcome.

## 2. Scene protocol

- [x] 2.1 Accept `split` nodes with `orientation`, `panes`, `step` and `keyboard`, and panes with `node`, `size`, `min`, `max`, `collapsible` and `collapsed`. [document.rs](../../../../crates/termite/src/document.rs)
- [x] 2.2 Add the `set_split_sizes` and `set_split_collapsed` operations and the split `widget_state` shape.

## 3. Verification

- [x] 3.1 Native tests for layout, nesting, drags, limits, keyboard, collapse, resizing, retention, programmatic sizes, rejections, scroll regions, overlays, maximize, parts and disabled keyboard focus. [split_panes.rs](../../../../crates/termite/tests/split_panes.rs)
- [x] 3.2 A shared replay fixture registered for all six APIs. [split-panes.ndjson](../../../../tests/fixtures/split-panes.ndjson)
- [x] 3.3 A live Crossterm PTY drag with SGR press, motion and release reports. [verify_transport.py](../../../../tests/verify_transport.py)
- [x] 3.4 A Chromium check of hover, cursor, captured drag, release event, double-click collapse and pass-through clicks. [verify_browser.cjs](../../../../tests/verify_browser.cjs)
- [x] 3.5 Confirm that every existing fixture replays and every existing screenshot is byte-identical.

## 4. Example and documentation

- [x] 4.1 Add the `split` showcase scene and its screenshot. [showcase.rs](../../../../crates/termite/examples/showcase.rs)
- [x] 4.2 Document the node, operations, events and parts at ABI 1.130, and update the support matrix, README, changelog and website gallery. [Dashboard protocol](../../../../docs/dashboard-protocol.md#split-panes)
