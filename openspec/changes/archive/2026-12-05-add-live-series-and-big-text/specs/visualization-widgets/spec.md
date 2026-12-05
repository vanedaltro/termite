## ADDED Requirements

### Requirement: Live chart policy
A chart presentation SHALL accept an opt-in live policy with a per-dataset point `capacity`, an X `window`, a `follow` flag, generated `time_labels` and a `tick_count` of at least two. A zero capacity, a window that is not positive and finite, a tick count below two and unknown fields SHALL be rejected at submit.

#### Scenario: Bound the retained points
- GIVEN a live chart with a capacity of four points
- WHEN six points are appended in one batch
- THEN the dataset SHALL keep the newest four points and the reply SHALL report a length of 4 and 2 dropped points

#### Scenario: Keep a window with one older point
- GIVEN a live line chart with a window of 3
- WHEN points at X 0 to 5 are appended and then a point at X 9
- THEN the dataset SHALL keep the points at X 5 and 9

### Requirement: Chart point appends
Appending points to one dataset of a mounted chart presentation, selected by index or by the plain text of its legend name, SHALL keep the component identity, invalidate paint only, trim the window first and then the capacity, and reply with the retained length and the number of dropped points. An append SHALL reject unknown datasets, non-finite values and X values that decrease within the batch or before the dataset's last point without changing the chart.

#### Scenario: Reject an invalid append
- GIVEN a live chart with two points
- WHEN an append names a missing dataset, carries a non-finite value or an X value before the last point
- THEN the request SHALL fail and the chart and its painted cells SHALL be unchanged

#### Scenario: Repaint only the chart
- GIVEN a column with a label, a live chart and another label
- WHEN one point is appended and the frame is drawn
- THEN the geometry SHALL be unchanged and every changed cell SHALL lie inside the chart

#### Scenario: Stream to a live terminal
- GIVEN the live example in a PTY with a frozen clock and headline
- WHEN it appends one point per series on each of 40 ticks
- THEN every frame after the first SHALL move the cursor only into the rows of the chart and the sparkline and SHALL write less than a third of the first frame's bytes

### Requirement: Following axis and time labels
A following X axis SHALL keep its declared span with its maximum at the newest point of any dataset, and SHALL show the declared range before any point arrives. Generated labels SHALL read X values as seconds, evenly spaced from the axis minimum to its maximum, as `clock` (`HH:MM:SS` modulo one day), `clock_minutes` (`HH:MM`) or `elapsed` (time before the right edge, such as `-30s` or `now`), and SHALL replace the declared X ticks.

#### Scenario: Slide a following axis with elapsed labels
- GIVEN a live line chart with an X range of 0 to 10, `follow`, `elapsed` labels and two ticks
- WHEN points at X 0, 5 and 10 are appended and then a point at X 15
- THEN the X axis SHALL show 5 to 15 with the labels `-10s` and `now`, the earlier peak SHALL move halfway towards the left edge, and `widget_state` SHALL report the displayed range, the point count and the newest point

#### Scenario: Label local clock time
- GIVEN a following chart with a 60-second span and `clock` labels
- WHEN a point at 12:34:56 local seconds is appended
- THEN the labels SHALL read `12:33:56` and `12:34:56`

### Requirement: Rolling sparkline samples
Appending samples to a sparkline presentation SHALL keep the newest `capacity` samples, the sparkline's column count by default, accept absent and styled samples, reject a zero capacity, and report the retained length and dropped count. A plain integer sparkline SHALL reject appends.

#### Scenario: Roll at the column count
- GIVEN a four-column sparkline with two samples
- WHEN three samples are appended without a capacity
- THEN the sparkline SHALL keep the newest four samples and paint them from the left

### Requirement: Big-digit text
A `big_text` node SHALL draw text as large block-character glyphs in a five-row `block` font or a four-row `half` font, aligned to the `start`, `center` or `end` of its area. Digits, `A` to `Z` (lower case drawn as upper case), space and `: . , - + % / = ! ? ( ) ' _` SHALL have large forms, one blank column SHALL separate glyphs, and other graphemes SHALL be painted literally on the bottom row.

#### Scenario: Draw a clock in the block font
- GIVEN a 20 by 6 session with a `big_text` node showing `12:05`
- WHEN the frame is drawn
- THEN the first five rows SHALL show the five-row glyphs with narrow colons and `widget_state` SHALL report 17 columns, 5 rows and no fallback

#### Scenario: Draw on an alloc-only target
- GIVEN the `termite-render` crate without the standard library
- WHEN big text is displayed and painted into a cell buffer
- THEN the buffer SHALL hold the same glyph cells with the ink style

### Requirement: Big text fallback and styling
When its area is narrower than the large form or shorter than the font, a `big_text` node SHALL paint the text as one row of plain text with the same style and alignment. The `glyph` widget part SHALL style the ink cells only, and glyph shapes SHALL not depend on color.

#### Scenario: Fall back to plain text
- GIVEN a `big_text` node showing `12:05` aligned to the end of an eight-column area
- WHEN the frame is drawn
- THEN the first row SHALL show `   12:05` and `widget_state` SHALL report the fallback

#### Scenario: Keep shapes without color
- GIVEN a `big_text` node styled with `glyph-color`
- WHEN the color policy disables color
- THEN the painted symbols SHALL match the colored frame and the ink cells SHALL use the default foreground

### Requirement: Big text updates
`set_big_text` SHALL replace the text of a mounted `big_text` node, keep its identity, report whether the text changed, relayout only when the measured width changes, and reject text with control characters without a change.

#### Scenario: Update a clock in place
- GIVEN a mounted `big_text` node showing `10`
- WHEN its text is set to `10`, then to `11`, then to `1:1`
- THEN the first update SHALL report no change, the second SHALL keep the geometry, and the third SHALL change the measured width to 9 columns
