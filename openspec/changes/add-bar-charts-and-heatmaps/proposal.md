# Add bar charts, histograms and heatmaps

## Why

Bars in Termite come one series at a time: the legacy `chart` offsets bar
series by a cell and the chart presentation draws each bar as a column of
markers, with no categories, no stacking and no sub-cell bar ends. There is
no histogram, so a dashboard that shows latency or size distributions has
to bin samples itself and fake the bars, and there is no heatmap for hourly
load, correlation grids or activity calendars. All three are staples of the
dashboards Termite is built for, and they must stay readable without color.

## What Changes

- Add a `bar_chart` node: categories with grouped, stacked or 100% stacked
  series, vertical or horizontal, eighth-block bar ends, negative values
  stacking downward, category labels, a value axis with range end and zero
  labels, explicit or automatic value range, bar width and gaps, and a
  legend row.
- Add a `histogram` node that bins raw samples by bin count, bin width or
  Sturges' rule over an explicit or automatic range, with a cumulative mode,
  drawn as adjacent bars, and reports bin edges and counts in
  `widget_state`.
- Add a `heatmap` node: rows by columns of optional values colored through a
  sequential scale with configurable stops and range, a color bar legend,
  full or half-block cells, configurable cell width, optional printed values
  and a calendar preset of weekdays by weeks.
- Without color (`NO_COLOR` or monochrome depth) bar series switch to fill
  patterns and heatmaps to shade glyphs (` ░▒▓█`), so no chart depends on
  color alone.
- Add the `bar-axis`, `bar-label`, `bar-legend`, `heatmap-label`,
  `heatmap-legend` and `heatmap-missing` widget parts.
- Expose all of it from Rust (`BarChart`, `Histogram`, `Heatmap`,
  `Node::bar_chart`, `Node::histogram`, `Node::heatmap`) and the scene
  protocol, so C, C++, Python, Go and Lua get it; add Python authoring
  helpers, a `plots` example and screenshot, docs and a gallery entry.

The nodes are opt-in. Existing scenes, replies, fixtures and screenshots
are unchanged. The protocol additions take the next ABI minor version
(written ABI 1.NEXT until the integrator assigns it).

## Capabilities

### Modified Capabilities

- **visualization-widgets** Add categorical bar charts, histograms and
  heatmaps with no-color fallbacks.

## Impact

- `crates/termite`: new `cell_plot`, `chart_bars`, `heatmap` and
  `document_plots` modules; one `Kind::CellPlot` variant with its validation,
  measurement and paint arms; six widget parts; a `widget_state` arm;
  `sample_gradient` becomes crate-visible for the heatmap scale.
- Scene protocol: `bar_chart`, `histogram` and `heatmap` node kinds.
- Tests: native Rust tests, a shared replay fixture, a Python binding test
  and a Chromium check.
- Docs: dashboard protocol, support matrix, README, changelog, website
  gallery, and a new `plots` example with a screenshot.
