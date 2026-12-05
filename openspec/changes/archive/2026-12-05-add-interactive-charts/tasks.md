## 1. Runtime

- [x] 1.1 Add `ChartInteraction`, `ChartCrosshair`, `ChartZoom`, `ChartDrag`, `ChartView`, `ChartCursor`, `ChartInteractionState`, `InteractiveChart`, `Widget::InteractiveChart` and `Node::interactive_chart`, and validate the zoom limit. [chart_interaction.rs](../../../../crates/termite/src/chart_interaction.rs)
- [x] 1.2 Render the presentation at the current view with regenerated ticks for zoomed axes, and draw the guides, point marker, tooltip and selection band through a `display_with` overlay hook. [chart_presentation.rs](../../../../crates/termite/src/chart_presentation.rs)
- [x] 1.3 Snap pointer hover to the nearest point by X, step and cycle the cursor from the keyboard, and show the overlay only while focused or hovered, repainting on pointer boundary changes. [routing.rs](../../../../crates/termite/src/routing.rs)
- [x] 1.4 Zoom with the wheel and keys, pan with keys and a captured drag, zoom to a selected range, reset, and clamp every view to the authored ranges and the zoom limit.
- [x] 1.5 Queue `chart_cursor` and `chart_view` outcomes, add `Session::chart_state` and `Session::set_chart_view`, and keep the view and cursor across keyed resubmission. [widget.rs](../../../../crates/termite/src/widget.rs)
- [x] 1.6 Add the `chart-crosshair`, `chart-cursor`, `chart-tooltip` and `chart-selection` widget parts. [parts.rs](../../../../crates/termite/src/parts.rs)

## 2. Scene protocol

- [x] 2.1 Accept `interactive` (`true`, `false` or options) beside `presentation` on `chart` nodes and reject it with the legacy `chart`. [document.rs](../../../../crates/termite/src/document.rs)
- [x] 2.2 Add the `set_chart_view` operation with partial and `null` views and the interactive chart `widget_state` shape.

## 3. Verification

- [x] 3.1 Native tests with golden cell grids, edge cases, limits, drags, retention, rejections, parts and protocol parity. [chart_interaction.rs](../../../../crates/termite/tests/chart_interaction.rs)
- [x] 3.2 A shared replay fixture registered for all six APIs. [chart-interaction.ndjson](../../../../tests/fixtures/chart-interaction.ndjson)
- [x] 3.3 A live Crossterm PTY check with SGR hover, wheel, press, drag and release reports. [verify_transport.py](../../../../tests/verify_transport.py)
- [x] 3.4 A Chromium check of hover crosshair and tooltip, leave, wheel zoom, captured drag pan and keyboard reset. [verify_browser.cjs](../../../../tests/verify_browser.cjs)
- [x] 3.5 Confirm that every existing fixture replays and every existing screenshot is byte-identical.

## 4. Example and documentation

- [x] 4.1 Add the `explore` showcase scene and its screenshot. [showcase.rs](../../../../crates/termite/examples/showcase.rs)
- [x] 4.2 Document the option, operation, events and parts at ABI 1.133, and update the support matrix, README, changelog and website gallery. [Dashboard protocol](../../../../docs/dashboard-protocol.md#interactive-charts)
