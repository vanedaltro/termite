## ADDED Requirements

### Requirement: Categorical bar charts
Termite SHALL provide a categorical bar chart whose series are grouped side by side, stacked, or stacked to 100% per category, drawn vertically or horizontally, with category labels, a labelled value axis, an explicit or automatic value range, configurable bar width and gaps, and a legend row. Each bar SHALL resolve eight steps per cell along its value axis, and stacked negative values SHALL stack away from zero opposite to positive values.

#### Scenario: Grouped bars end in eighth blocks
- GIVEN a vertical bar chart with three categories and two named series
- WHEN it is drawn
- THEN each category shows one bar per series side by side in the series' palette colors
- AND each bar ends in the lower eighth block nearest its value
- AND the value axis shows the maximum and zero and the legend shows each series' marker and name

#### Scenario: Stacked bars share a cell
- GIVEN a stacked bar chart where one series ends partway through a cell and the next series continues above it
- WHEN it is drawn
- THEN that cell shows a lower eighth block in the first series' color over the second series' color as background

#### Scenario: Negative values stack downward
- GIVEN a stacked chart with positive and negative values in the same category
- WHEN it is drawn vertically and then horizontally
- THEN positive values stack up (right) from zero and negative values stack down (left) from zero, each in series order
- AND the automatic range spans the most negative and most positive stack

#### Scenario: Percent bars fill every category
- GIVEN a percent layout
- WHEN it is drawn
- THEN every category's stack reaches 100 and `widget_state` reports the range 0 to 100

#### Scenario: Reject invalid bars
- GIVEN a non-finite value, an empty or inverted range, a zero bar width, a label with a control character or a fill glyph that is not one cell wide
- WHEN the scene is submitted
- THEN the update is rejected and the previous scene stays intact

### Requirement: Histograms
Termite SHALL bin raw samples into a fixed number of bins, bins of a fixed width, or Sturges' rule bins, over an explicit range or the range of the samples, and draw them as adjacent bars labelled with the first and last bin edges, optionally as running totals. Each bin SHALL include its lower edge and the last bin its upper edge, and `widget_state` SHALL report the edges and counts.

#### Scenario: Bin samples and report the edges
- GIVEN ten samples from 1 to 9 and four bins
- WHEN the histogram is drawn and its state is read
- THEN the bars show counts 3, 5, 1 and 1 over edges 1, 3, 5, 7 and 9
- AND a cumulative histogram of the same samples shows 3, 8, 9 and 10

#### Scenario: Skip and exclude samples
- GIVEN samples that include non-finite values and values outside an explicit range
- WHEN the histogram is binned
- THEN the non-finite samples are skipped and counted as skipped
- AND the samples outside the range are not binned and are counted as outside

#### Scenario: Reject impossible binning
- GIVEN a bin count of zero, both a count and a width, a non-positive width, or more than 4,096 bins
- WHEN the scene is submitted
- THEN the update is rejected and the previous scene stays intact

### Requirement: Heatmaps
Termite SHALL provide a heatmap of rows by columns of optional values colored through a sequential scale with configurable stops and an explicit or automatic range, with optional row and column labels, a color bar legend, a configurable cell width, full or half-block cells, optional printed values in a contrasting color, and a calendar preset of weekdays by weeks. Missing values SHALL leave their cells blank.

#### Scenario: Values take the scale as background
- GIVEN a heatmap with values from 0 to 5 and one missing value
- WHEN it is drawn with color
- THEN the minimum takes the first scale color and the maximum the last as cell background
- AND the missing value's cells keep the frame background
- AND the legend runs from the first to the last scale color between the range labels

#### Scenario: Half blocks double the density
- GIVEN a half-block heatmap with three value rows
- WHEN it is drawn
- THEN each terminal row shows two value rows as an upper half block with the upper value as foreground and the lower value as background

#### Scenario: A calendar of daily values
- GIVEN ten daily values starting on a Wednesday
- WHEN the calendar preset is drawn
- THEN the values fill two week columns from the Wednesday row, with Monday, Wednesday and Friday labelled

### Requirement: Charts without color
Bar charts, histograms and heatmaps SHALL stay readable when the session paints without color. While the no-color state is active, bar series without an explicit fill SHALL use distinct fill patterns by series index, and heatmaps in automatic shading SHALL use the shade glyphs space, `░`, `▒`, `▓` and `█` for the fifths of the range, including in the legend.

#### Scenario: Patterns and shades under NO_COLOR
- GIVEN a stacked bar chart and a heatmap in a session with the no-color preference or monochrome depth
- WHEN they are drawn
- THEN the second series uses `░` in its bars and legend while the first stays solid
- AND each heatmap cell shows the shade glyph for its fifth of the range
- AND `widget_state` reports that the heatmap's shading is active

### Requirement: Chart parts and protocol reach
Bar charts, histograms and heatmaps SHALL be available from Rust and from the scene protocol for every language API, SHALL report the `chart` component kind, SHALL export to SVG and the browser transport as ordinary cells, and SHALL accept the `bar-axis`, `bar-label`, `bar-legend`, `heatmap-label`, `heatmap-legend` and `heatmap-missing` widget parts, which layer over the default text paint and leave data cells in their series and scale colors.

#### Scenario: Parts style the text around the data
- GIVEN a stylesheet that sets `bar-axis-color`, `bar-legend-color`, `heatmap-label-color` and `heatmap-missing-background`
- WHEN the charts are drawn
- THEN the axis, legend names, heatmap labels and missing cells take those colors
- AND the bars, legend markers and heatmap cells keep their own colors

#### Scenario: Equivalent replies in every API
- GIVEN the shared bar chart and heatmap replay fixture
- WHEN it is replayed through the Rust, C, C++, Python, Go and Lua consumers
- THEN every consumer matches the fixture's cells, styles and widget states
