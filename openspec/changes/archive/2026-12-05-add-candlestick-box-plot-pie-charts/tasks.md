## 1. Candlesticks

- [x] 1.1 Add the `candlestick` dataset kind with `Candle`, hollow rising and filled falling bodies, doji ticks, validation and dim eighth-block volume bars. [Candlesticks](../../../../crates/termite/src/chart_presentation/candlestick.rs)
- [x] 1.2 Draw candlestick and box plot datasets at cell resolution after the marker datasets, and reject candles, boxes and points on the wrong kinds. [Chart presentation](../../../../crates/termite/src/chart_presentation.rs)

## 2. Box plots

- [x] 2.1 Add `BoxStats::from_samples` with interpolated quartiles, Tukey whiskers clamped to the box and ascending outliers. [Box plots](../../../../crates/termite/src/chart_presentation/box_plot.rs)
- [x] 2.2 Draw vertical and horizontal boxes sized to their slot, with medians, caps, outliers and category labels in the tick row or gutter.

## 3. Pie and donut charts

- [x] 3.1 Add the `pie` node with aspect-corrected subcell rasters, a start angle, a donut hole and center label, and a right or bottom legend of percentages. [Pie charts](../../../../crates/termite/src/chart_presentation/pie.rs)
- [x] 3.2 Merge small slices into "Other", reject zero, negative and non-finite values, and fill slices with distinct patterns under `NO_COLOR` and monochrome depth.

## 4. Protocol, parts and state

- [x] 4.1 Parse candles, boxes, orientation and the `pie` node in the scene protocol. [Document](../../../../crates/termite/src/document.rs)
- [x] 4.2 Add the nine stylesheet widget parts and pass them to the chart and pie renderers. [Parts](../../../../crates/termite/src/parts.rs)
- [x] 4.3 Report chart presentation and pie state from `widget_state`.

## 5. Verification

- [x] 5.1 Add native golden-cell tests for candles, boxes and pies, including rejections, clipping, tiny areas, extreme values, `NO_COLOR` and SVG export. [Candlestick and box tests](../../../../crates/termite/tests/chart_candlestick_box_plot.rs) · [Pie tests](../../../../crates/termite/tests/pie_chart.rs)
- [x] 5.2 Add the `chart-candlestick-box-plot` and `pie-chart` replay fixtures and register them. [Workspace verifier](../../../../tests/verify_workspace.py)
- [x] 5.3 Store candlestick and donut snapshots and match them from the Python binding. [Python snapshots](../../../../tests/python/test_snapshots.py)
- [x] 5.4 Check that each new test fails without the rendering, validation and quartile code.

## 6. Examples and documentation

- [x] 6.1 Add the showcase `markets` scene and its screenshot. [Showcase](../../../../crates/termite/examples/showcase.rs)
- [x] 6.2 Document the protocol, parts and state, and update the support matrix, README, changelog and website gallery. [Protocol](../../../../docs/dashboard-protocol.md) · [Support matrix](../../../../docs/support-matrix.md)
