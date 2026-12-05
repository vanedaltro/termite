## ADDED Requirements

### Requirement: Candlestick datasets
The chart presentation SHALL accept candlestick datasets of candles with finite open, high, low and close prices at an X position. Each candle SHALL draw a wick from its high to its low and a body from its open to its close: hollow when rising, filled when falling, and a horizontal tick when its open equals its close, so direction is readable without color. A candle whose low or high does not bound its open and close, or with a non-finite value, SHALL be rejected.

#### Scenario: Rising, falling and doji candles
- GIVEN a candlestick dataset with a rising candle, a falling candle and a candle whose open equals its close
- WHEN the chart is drawn
- THEN the rising candle SHALL have a hollow `║` body, the falling candle a filled `█` body and the doji a `┼` tick joined to its wick
- AND the bodies SHALL keep their glyphs when the session has no color

#### Scenario: Invalid candles leave the previous scene
- GIVEN a mounted candlestick chart
- WHEN a candle with its low above its open or a non-finite price is submitted
- THEN the update SHALL be rejected and the previous frame SHALL remain

### Requirement: Summary charts on scaled axes
Candlestick and box plot datasets SHALL project their values through the scale of the chart axes, including logarithmic axes, and SHALL measure against the left Y axis. A candlestick or box plot dataset bound to the second Y axis SHALL be rejected.

#### Scenario: Candles on a logarithmic Y axis
- GIVEN a base-10 logarithmic Y axis from 1 to 1000 drawn over seven rows
- WHEN a rising candle opens at 10, closes at 100 and spans 1 to 1000
- THEN its hollow body SHALL fill the middle three rows, one decade from each end
- AND the same candle bound to the right Y axis SHALL be rejected

### Requirement: Candlestick volumes
A candle MAY carry a finite, non-negative volume. When any visible candle has one, volumes SHALL draw as dim bars in the bottom quarter of the plot, scaled to the largest visible volume and painted under the candles. A negative or non-finite volume SHALL be rejected.

#### Scenario: Volume bars under the candles
- GIVEN candles with volumes of 8, 3 and a small nonzero amount
- WHEN the chart is drawn
- THEN the largest volume SHALL fill the band, the second SHALL draw a partial eighth-block bar, and the small volume SHALL still show the lowest eighth

### Requirement: Box plot statistics
A box plot box SHALL carry a category position, an optional label, and either precomputed minimum, quartiles, median, maximum and outliers, which SHALL be finite and ordered, or raw finite samples. Raw samples SHALL be summarized with linearly interpolated quartiles, whiskers reaching the most extreme samples within 1.5 interquartile ranges of the box and never ending inside it, and the samples beyond them as outliers.

#### Scenario: Statistics from raw samples
- GIVEN the samples 1 through 8 and 20
- WHEN a box is built from them
- THEN its quartiles SHALL be 3, 5 and 7, its whiskers SHALL end at 1 and 8, and 20 SHALL be an outlier

#### Scenario: Invalid boxes leave the previous scene
- GIVEN a mounted box plot
- WHEN a box with unordered statistics, empty or non-finite samples, or both samples and statistics is submitted
- THEN the update SHALL be rejected and the previous frame SHALL remain

### Requirement: Box plot drawing
Box plot datasets SHALL draw several boxes per chart, vertically or horizontally, sized to the space each box has on the category axis, with whiskers, a median distinct from the box edges without color, and outliers as markers. When the category axis has no ticks, box labels SHALL be drawn beside it.

#### Scenario: Labelled vertical and horizontal boxes
- GIVEN three labelled vertical boxes and a chart whose X axis has no ticks
- WHEN the chart is drawn
- THEN each box SHALL draw its whiskers, edges, a `╞═╡` median and its outliers, with its label centered under it
- AND the same boxes drawn horizontally SHALL take their values from the X axis and place their labels in the Y gutter

### Requirement: Pie and donut charts
Termite SHALL provide a pie chart node of labelled slices with finite positive values, drawn with a subcell raster corrected for the cell aspect ratio, starting at a configurable angle and proceeding clockwise. A nonzero hole SHALL make a donut that can show a center label, and a legend SHALL list each slice with its percentage. Zero, negative and non-finite values SHALL be rejected.

#### Scenario: A round pie with a legend of percentages
- GIVEN a pie of three slices with values 3, 2 and 1 in a wide area
- WHEN it is drawn with the default two-to-one cell aspect
- THEN the pie SHALL be about twice as many columns wide as it is rows tall
- AND the legend SHALL list the slices with 50.0%, 33.3% and 16.7%

#### Scenario: Invalid pies leave the previous scene
- GIVEN a mounted pie chart
- WHEN a slice with a zero, negative or non-finite value, or a hole of one or more, is submitted
- THEN the update SHALL be rejected and the previous frame SHALL remain

### Requirement: Pie patterns and merged slices
Without color, pie slices SHALL be filled with distinct patterns that their legend markers repeat. Slices below a configurable share SHALL merge into one "Other" slice when at least two qualify.

#### Scenario: Patterns replace color
- GIVEN a pie with automatic fill
- WHEN the session's no-color preference is enabled or its color depth is monochrome
- THEN each slice and its legend marker SHALL use a distinct dot pattern and `widget_state` SHALL report a pattern fill

#### Scenario: A donut with merged small slices
- GIVEN a donut with a center label and two slices below the merge threshold
- WHEN it is drawn
- THEN the two slices SHALL appear as one "Other" slice in the legend and `widget_state` SHALL report that it merges two slices
- AND the center label SHALL be drawn in the hole when it fits and omitted otherwise

### Requirement: Summary chart parts
Candlestick, box plot and pie charts SHALL take stylesheet widget parts for rising, falling and volume candles, box bodies, medians and outliers, and pie center labels, legends and merged slices, each layered over the default paint without changing the glyphs.

#### Scenario: Parts restyle summary charts
- GIVEN a stylesheet that declares `candle-rising-color`, `box-median-color` and `pie-other-color`
- WHEN the charts are drawn
- THEN those parts SHALL paint the rising candles, the box medians and the merged pie slice and leave the glyphs unchanged

### Requirement: Summary chart state and reach
`widget_state` SHALL report candle direction counts, the statistics each box draws, and each pie slice's value, share and merge count. These charts SHALL be available through the scene protocol to every language API and SHALL reach SVG export and the browser transport.

#### Scenario: Bindings match the Rust frames
- GIVEN the same candlestick and donut scenes submitted from Rust and through the Python binding
- WHEN their frames are captured as snapshots
- THEN the snapshot files SHALL be byte-identical
