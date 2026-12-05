## 1. Rendering

- [x] 1.1 Add the shared cell grid, paint context, parts and value labels for categorical plots. [Cell plot](../../../../crates/termite/src/cell_plot.rs)
- [x] 1.2 Draw grouped, stacked and percent bars, vertically and horizontally, with eighth-block ends, shared stack cells, negative stacking, labels, axis and legend. [Bar charts](../../../../crates/termite/src/chart_bars.rs)
- [x] 1.3 Bin histogram samples by count, width or Sturges' rule, with cumulative totals, skipped and outside counts, and draw them as adjacent bars with edge labels. [Histograms](../../../../crates/termite/src/chart_bars.rs)
- [x] 1.4 Color heatmaps through gradient stops, with half-block cells, printed values, a color bar legend, labels and the calendar preset. [Heatmaps](../../../../crates/termite/src/heatmap.rs)
- [x] 1.5 Paint fill patterns and shade glyphs from the session's no-color state. [Render](../../../../crates/termite/src/render.rs)

## 2. Integration

- [x] 2.1 Add `Kind::CellPlot` with validation, measurement, the `chart` component kind and paint, and `Node::bar_chart`, `Node::histogram` and `Node::heatmap`. [View](../../../../crates/termite/src/view.rs)
- [x] 2.2 Add the `bar_chart`, `histogram` and `heatmap` scene nodes and their `widget_state` replies. [Scene shapes](../../../../crates/termite/src/document_plots.rs) · [Document](../../../../crates/termite/src/document.rs)
- [x] 2.3 Add the `bar-axis`, `bar-label`, `bar-legend`, `heatmap-label`, `heatmap-legend` and `heatmap-missing` widget parts. [Parts](../../../../crates/termite/src/parts.rs) · [Stylesheet](../../../../crates/termite/src/stylesheet.rs)
- [x] 2.4 Add Python authoring helpers. [Authoring](../../../../bindings/python/termite_tui/authoring.py)

## 3. Verification

- [x] 3.1 Assert exact cells and styles for grouped, stacked, percent, negative, horizontal and eighth-block bars, no-color patterns, parts, edge cases and rejections. [Bar chart tests](../../../../crates/termite/tests/chart_bars.rs)
- [x] 3.2 Assert histogram binning, cumulative totals, width and automatic bins, extremes, rejections and rendering. [Bar chart tests](../../../../crates/termite/tests/chart_bars.rs)
- [x] 3.3 Assert heatmap scale colors, shading, half blocks, printed values, custom scales, the calendar, parts, edge cases and rejections. [Heatmap tests](../../../../crates/termite/tests/heatmap.rs)
- [x] 3.4 Add the shared replay fixture and register it. [Fixture](../../../../tests/fixtures/bar-charts-and-heatmaps.ndjson) · [Registration](../../../../tests/verify_workspace.py)
- [x] 3.5 Test the Python helpers through the C ABI. [Python test](../../../../tests/python/test_plots.py)
- [x] 3.6 Check bar eighths, shared-cell colors, heatmap backgrounds and resize in Chromium. [Browser check](../../../../tests/verify_browser.cjs)
- [x] 3.7 Replay the fixture through all six consumers with `tests/verify-consumers.sh` (run by the integrator). [Consumer replay](../../../../tests/verify-consumers.sh)

## 4. Documentation

- [x] 4.1 Document the nodes, parts and fallbacks with ABI 1.131. [Dashboard protocol](../../../../docs/dashboard-protocol.md#bar-charts-histograms-and-heatmaps)
- [x] 4.2 Update the support matrix, README, changelog and website gallery. [Support matrix](../../../../docs/support-matrix.md)
- [x] 4.3 Add the `plots` example and its screenshot. [Example](../../../../crates/termite/examples/plots.rs) · [Screenshot](../../../../docs/screenshots/app-plots.png)
