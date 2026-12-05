# Add candlestick, box plot and pie charts

## Why

Termite charts draw lines, scatter points, bars and areas. Dashboards for
finance, benchmarks and latency need summaries that these kinds cannot
express: open, high, low and close prices per interval, the spread of a
distribution with its outliers, and the share of a whole. Hosts currently
approximate them with custom drawing, which loses the axes, legends,
stylesheet theming, `widget_state` reporting and the six-language reach of
the chart presentation.

## What Changes

- Add a `candlestick` dataset kind to the chart presentation. Each candle has
  finite `x`, `open`, `high`, `low` and `close` and an optional volume. The
  wick is `│`, a rising candle has a hollow `║` body and a falling candle a
  filled `█` body, so direction reads without color, and a doji draws `┼`,
  `┴`, `┬` or `─`. Volumes draw dim eighth-block bars in the bottom quarter of
  the plot, under the candles.
- Add a `box_plot` dataset kind. Each box has a position on the category
  axis, an optional label, and either precomputed `min`, `q1`, `median`,
  `q3`, `max` and outliers or raw samples, summarized with linearly
  interpolated quartiles and Tukey's 1.5 IQR whiskers. Boxes are vertical or
  horizontal, three to seven cells across when there is room and one cell
  otherwise, with `○` outliers and category labels when the category axis has
  no ticks.
- Add a `pie` node for pie and donut charts. Slices have labels and finite
  positive values; zero, negative and non-finite values are rejected. The pie
  is drawn with a subcell raster (Braille by default, or octant, sextant,
  quadrant, half block or block) with a 2:1 cell aspect correction, a start
  angle, a donut hole with a center label, a legend of percentages placed
  right or below, merged "Other" slices below a threshold, and a distinct fill
  pattern per slice that `auto` fill uses under `NO_COLOR` and monochrome
  depth.
- Add stylesheet widget parts `candle-rising`, `candle-falling`,
  `candle-volume`, `box-plot`, `box-median`, `box-outlier`, `pie-center`,
  `pie-legend` and `pie-other`.
- Report candle directions, box statistics and pie shares from
  `widget_state`.
- Add Rust builders (`ChartDataset::candlestick`, `ChartDataset::box_plot`,
  `Candle`, `ChartBox`, `BoxStats`, `ChartOrientation`, `PieChart`,
  `PieSlice`, `PieFill`, `PieLegendPosition`, `Node::pie_chart`), replay
  fixtures, a Python snapshot test, a showcase `markets` scene and its
  screenshot, and documentation.

Existing charts, fixtures and screenshots are unchanged. The new protocol
fields are opt-in and documented as ABI 1.NEXT; the integrator assigns the
ABI minor version.

## Capabilities

### Modified Capabilities

- **visualization-widgets** Add candlestick and box plot datasets and pie
  and donut charts.

## Impact

- `crates/termite`: new modules under `src/chart_presentation/`
  (`candlestick.rs`, `box_plot.rs`, `pie.rs`), new dataset kinds and fields on
  `ChartDataset`, a `PieChart` view kind, nine widget parts, scene protocol
  parsing and `widget_state` replies.
- Tests: `crates/termite/tests/chart_candlestick_box_plot.rs`,
  `crates/termite/tests/pie_chart.rs`, two stored snapshots, the
  `chart-candlestick-box-plot` and `pie-chart` fixtures, and a Python snapshot
  test.
- Docs: the dashboard protocol, support matrix, README, changelog, website
  gallery and the showcase example.
