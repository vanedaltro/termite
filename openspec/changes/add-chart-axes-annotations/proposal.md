# Add chart axes and annotations

## Why

Dashboards built on Termite charts need the extras that make a metric
readable at a glance: a threshold line labelled "SLO 99.9%", a shaded warning
zone, a latency axis that spans 1 ms to 10 s, a request rate drawn against
its own right-hand axis, and tick labels such as `1k`, `99.9%` or `14:00`.
Today the chart presentation draws only explicit tick labels spaced evenly
along linear axes, with a single Y axis and no reference marks, so users
fake thresholds with extra datasets and pre-format tick text by hand.

## What Changes

- Logarithmic axes: an axis takes `scale` `log10` or `log2` (Rust
  `ChartScale`). The range must be positive; samples at or below zero are
  skipped and lines and areas are split at them, and a baseline at or
  below zero extends to the axis minimum.
- Value ticks: `value_ticks` (Rust `ChartTicks`) places ticks at data
  values and formats their labels. Without explicit values the axis picks
  round values that fit (1-2-5 steps, clock units for time labels, whole
  powers on log axes, thinned when crowded), with optional minor ticks.
  `format` (Rust `ChartTickFormat`) offers `plain`, `si`, `percent`,
  `time_of_day` and `time_of_day_seconds` numbers, fixed decimals, and a
  prefix and suffix for units.
- Second Y axis: `y2` is a full axis drawn on the right. Datasets and
  horizontal annotations bind to it with `y_axis: "right"`, and the legend
  tags every entry `(L)` or `(R)` while any dataset uses it.
- Annotations: horizontal and vertical lines and bands with labels, line
  styles (solid, dashed, dotted) and label placement (start, center, end),
  drawn beneath the datasets with labels above them (Rust
  `ChartAnnotation`, `ChartMark`, `ChartLineStyle`).
- Stylesheet widget parts `chart-threshold`, `chart-band` and
  `chart-annotation`; glyphs alone distinguish every mark so `NO_COLOR`
  keeps them readable.
- `widget_state` on a chart presentation reports the plot rectangle, each
  axis's scale and resolved value ticks, and where each annotation landed.
- An SLO board example with a new screenshot, a shared replay fixture, a
  Python binding test and a Chromium check.

All fields are optional: existing presentations, the legacy integer
`chart`, every existing fixture reply and every existing screenshot stay
identical. The protocol gains fields, the ABI minor is bumped by the
integrator (written ABI 1.NEXT here).

## Capabilities

### Modified Capabilities

- **visualization-widgets** Add axis scales, value ticks and tick formats,
  a second Y axis, and chart annotations.

## Impact

- `crates/termite`: new `chart_axes` module; additive fields on
  `ChartAxis`, `ChartDataset` and `ChartPresentation`; scene fields in
  `document.rs`; three widget parts; a `widget_state` arm; the
  `chart_axes` example.
- Rust code that builds `ChartAxis`, `ChartDataset` or `ChartPresentation`
  with struct literals must add the new fields (the builders are
  unaffected).
- Tests: `crates/termite/tests/chart_axes.rs`,
  `tests/fixtures/chart-axes-annotations.ndjson`,
  `tests/python/test_chart_axes.py`, `tests/verify_browser.cjs`.
- Docs: dashboard protocol, support matrix, README gallery, website
  gallery, changelog.
