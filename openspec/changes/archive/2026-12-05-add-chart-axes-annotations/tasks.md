## 1. Rust API

- [x] 1.1 Add `ChartScale`, `ChartNumberFormat`, `ChartTickFormat` and `ChartTicks`, with tick formatting and automatic tick selection. [Chart axes](../../../../crates/termite/src/chart_axes.rs)
- [x] 1.2 Add `scale` and `value_ticks` to `ChartAxis`, project logarithmic axes by linearizing, and skip samples a log axis cannot show. [Chart presentation](../../../../crates/termite/src/chart_presentation.rs)
- [x] 1.3 Add the second Y axis (`ChartPresentation::y2`, `ChartDataset::axis`) with its layout, rule, ticks, title and legend tags.
- [x] 1.4 Add `ChartAnnotation`, `ChartMark` and `ChartLineStyle`, drawn beneath the datasets with labels above them.
- [x] 1.5 Add the `chart-threshold`, `chart-band` and `chart-annotation` widget parts. [Parts](../../../../crates/termite/src/parts.rs) · [Stylesheet](../../../../crates/termite/src/stylesheet.rs)

## 2. Scene protocol

- [x] 2.1 Accept `scale`, `value_ticks`, `y2`, `y_axis` and `annotations` in a chart `presentation`, rejecting invalid values. [Document](../../../../crates/termite/src/document.rs)
- [x] 2.2 Report the plot rectangle, axis scales, resolved ticks and annotation cells from `widget_state`.
- [x] 2.3 Add the shared replay fixture and register it. [Fixture](../../../../tests/fixtures/chart-axes-annotations.ndjson)

## 3. Verification

- [x] 3.1 Native tests with golden cell grids, edge cases, rejections, parts, `NO_COLOR` and SVG export. [Tests](../../../../crates/termite/tests/chart_axes.rs)
- [x] 3.2 Python binding test. [Python](../../../../tests/python/test_chart_axes.py)
- [x] 3.3 Chromium check of ticks, parts, the second axis and resize through the browser transport. [Browser](../../../../tests/verify_browser.cjs)
- [x] 3.4 Confirm every existing fixture replays unchanged and existing screenshots stay byte-identical.

## 4. Example and documentation

- [x] 4.1 Add the SLO board example and its screenshot. [Example](../../../../crates/termite/examples/chart_axes.rs)
- [x] 4.2 Document the protocol, support matrix, README and website galleries, and changelog. [Protocol](../../../../docs/dashboard-protocol.md#chart-axes-and-annotations)
