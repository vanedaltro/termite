# visualization-widgets Specification

## Purpose
Define terminal indicators, charts, drawing primitives, calendars, and decorative cell art.

## Requirements

### Requirement: Progress and indicators
Termite SHALL provide progress bars, gauges, inline gauges and determinate and indeterminate busy indicators with labels and terminal-safe style defaults. A loading indicator SHALL be usable on its own or as a cover over a mounted component.

#### Scenario: Progress and indicators conformance
- GIVEN an unknown-length operation reports a total and begins reporting progress
- WHEN the indicator is updated
- THEN it switches to a bounded determinate value without losing the label

#### Scenario: A thin line gauge reflows on resize
- GIVEN a determinate line gauge has a styled label and separate symbols and styles for each segment
- WHEN the gauge is drawn or its available width changes
- THEN it places the label before a single-row track and calculates the filled segment from the remaining number of cells
- AND the track renders the configured symbols and styles and clamps progress to the total
- AND an invalid segment symbol leaves the previous mounted scene intact

#### Scenario: Render a fractional gradient progress bar with separate status slots
- GIVEN a progress presentation has a gradient, fractional progress and a configured track style
- WHEN it is drawn or its available width changes
- THEN the visible filled and partially filled cells use gradient colors and the unfilled cells use the track style
- AND the percentage and ETA can be enabled independently of one another and of the track
- AND a missing total displays unknown progress while a zero total displays completion
- AND changing the total resets the ETA estimate

#### Scenario: Automatically animate an indicator with a reduced-motion fallback
- GIVEN a standalone loading indicator or a default loading cover is visible
- WHEN the clock advances through animation phases
- THEN the centered indicator repaints with distinct phase styles within the clipped region
- AND enabling reduced motion presents a static loading label and stops periodic repaints

#### Scenario: Cover a component while keeping its retained scene
- GIVEN a mounted scroll container with a focused control, an editor and a sibling outside the container
- WHEN loading begins with a default or custom cover
- THEN the cover follows the container's clipped geometry across resize
- AND covered descendants receive no pointer or keyboard actions while outside controls remain usable
- AND clearing loading restores the current child content and its retained scroll state
- AND unmounting and replacing the owner does not transfer the old cover

### Requirement: Charts and sparklines
Termite SHALL provide bar and grouped bar charts, sparklines, and line and scatter series with axes, labels, bounds, legends and selectable cell and subcell marker modes.

#### Scenario: Charts and sparklines conformance
- GIVEN a chart contains multiple series and points outside configured axis bounds
- WHEN the viewport is resized
- THEN visible points remain clipped to the plot and axis and legend handling follow documented space rules

#### Scenario: A sparkline distinguishes missing and zero samples
- GIVEN an enhanced sparkline has a zero lower bound, missing, zero and styled numeric samples, and configurable fill symbols
- WHEN it is drawn right to left and resized in both dimensions
- THEN missing samples display the missing-data symbol across the available rows
- AND numeric samples keep their style and scale to the available height
- AND the earliest sample stays at the right edge and zero uses the empty fill symbol
- AND invalid symbol widths or inverted bounds leave the previous scene intact

#### Scenario: Preserve plot geometry as the legend appears or hides

- GIVEN a chart has styled axis ticks, named and unnamed datasets, and an overlay legend with size limits
- WHEN the plot is resized and either legend limit is exceeded
- THEN the chart SHALL keep both datasets plotted relative to the available axes and bounds
- AND the legend SHALL show only named datasets when it fits and be hidden when it exceeds either limit
- AND toggling the legend within one viewport SHALL leave dataset projection unchanged

#### Scenario: Rebucket a sparkline when the viewport changes
- GIVEN a sparkline selects maximum, minimum, or mean for a series longer than its allocated width
- WHEN it is drawn and resized
- THEN each column represents the reducer applied to its corresponding bucket across the full source
- AND the fractional mean is preserved when calculating the bar height
- AND existing individual-sample views retain their original display

#### Scenario: Plot fractional data with a configurable area baseline

- GIVEN a chart has finite fractional bounds and line and area series with the same points
- WHEN the area series configures its Y fill baseline
- THEN both series SHALL use the same projected geometry
- AND the area fill SHALL extend from each visible segment toward the configured baseline within the plot clip
- AND invalid bounds or non-finite coordinates SHALL leave the existing scene intact

#### Scenario: Compose marked datasets in plot order
- GIVEN compatible datasets use the same subcell mode and a later dataset uses a different mode
- WHEN the chart projects their values into the visible plot and resizes
- THEN compatible datasets combine occupied positions with later colors taking precedence
- AND incompatible markers replace the glyph where they land
- AND series without a named mode use their existing cell glyph

### Requirement: Canvas and drawing primitives
Termite SHALL provide a cell canvas for points, lines, rectangles, circles, maps, labels, layers and supported subcell markers, along with fill and clear operations.

#### Scenario: Canvas and drawing primitives conformance
- GIVEN a layered canvas draws intersecting shapes and text over an existing scene
- WHEN a clipped region is filled and another is cleared
- THEN cells and styles match the defined operation order without changes outside the clipped region

#### Scenario: Paint a marker batch over an existing drawing
- GIVEN a canvas has ordered marker batches and ordinary drawing commands
- WHEN colored positions overlap inside one cell
- THEN half blocks retain each half's latest color
- AND other subcell patterns combine occupied positions with the latest foreground
- AND a later glyph can use a previously painted block as its background
- AND an ordinary clear removes a batch's occupied glyphs within its bounds

### Requirement: Calendar and decorative rendering
Termite SHALL offer month calendar rendering, featured day styles, date navigation and generic bitmap-like cell art. Project-specific logos and mascots are upstream assets with Termite-owned or user-supplied equivalents.

#### Scenario: Calendar and decorative rendering conformance
- GIVEN a highlighted date in a leap-year month is drawn along with an app-provided symbol pattern
- WHEN the viewport is resized
- THEN the date remains in the correct weekday column and the pattern clips to its area

### Requirement: Inline raster images
Termite SHALL provide an opt-in image node that shows a PNG or JPEG image in the area its layout gives it, through the native Rust API and the scene protocol shared by all six APIs. The node SHALL fit the image with `contain`, `cover`, `fill` or `none` and align it at the start, center or end of each axis. Invalid, unsupported or oversized images SHALL be rejected without changing the mounted scene.

#### Scenario: Fits and alignment are deterministic
- GIVEN a four by four PNG with red, green and blue quadrants and a transparent quadrant in a wide area
- WHEN it is drawn with `cover` and start or end vertical alignment, or with `contain` and end alignment
- THEN the cells show the top or the bottom of the cropped image, or the image at the right edge with background cells to its left, in every language API

#### Scenario: Images follow the layout
- GIVEN a mounted image without a fixed size
- WHEN the viewport resizes or the image is clipped by a scroll region
- THEN the image is refitted to the new area and only its visible cells are painted
- AND `widget_state` reports the new area and visible rectangle

### Requirement: Image cell fallback
Every image SHALL paint a deterministic subcell fallback of half blocks, quadrants or Braille dots into the frame, whatever protocol shows it, so snapshots and every terminal show the picture. Transparent subcells SHALL keep the cell's background.

#### Scenario: Paint the half-block fallback
- GIVEN the quadrant PNG in a headless session of four by two cells with the default fit and fallback
- WHEN the frame is drawn
- THEN the top row shows full blocks in red and green and the bottom row shows blue blocks and two cells that keep the background
- AND `widget_state` reports the `cells` protocol, the decoded and laid-out sizes and the alt text

#### Scenario: Quadrant and Braille fallbacks
- GIVEN the same image in two cells
- WHEN it is drawn with the quadrant or the Braille fallback
- THEN each cell shows the matching quadrant or Braille glyph with the colors of its subcells

### Requirement: Image file access
Image bytes SHALL be accepted as base64 data. File paths SHALL be refused unless the session enables one image directory, and a path that resolves outside that directory SHALL be refused.

#### Scenario: File paths need an opt-in directory
- GIVEN a session without an image directory
- WHEN a scene names an image file
- THEN the request fails and reports that file access is disabled
- AND after `image_options` enables a directory, a relative path inside it loads while `..` and absolute paths outside it fail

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

### Requirement: Interactive chart crosshair
Termite SHALL provide an opt-in interactive chart presentation in Rust and the scene protocol with a cursor on one data point, chosen by pointer hover or by keys while focused. While the chart is focused or hovered it SHALL draw guide lines, a point marker and a tooltip of each dataset's nearest value. Charts without the option SHALL render and behave as before.

#### Scenario: Hover snaps to the nearest point and draws the overlay
- GIVEN an interactive chart with a line and a scatter dataset and no other focus target under the pointer
- WHEN the pointer moves over a column between two points of the line
- THEN the cursor selects the line point nearest by X and one `chart_cursor` event reports its series, index, x and y
- AND a dim `┊` guide fills the blank cells of the point's column, a bold `◆` marks the point, and a boxed tooltip lists `x`, each dataset's marker, name and nearest value, and `›` on the cursor's dataset
- AND moving within the same snapped point reports nothing, and a column equally near two datasets selects the earlier dataset

#### Scenario: The keyboard moves the cursor
- GIVEN a focused interactive chart
- WHEN the user presses Right twice, Down, Right, Up and Left
- THEN the cursor steps to the first and next X of the first dataset, moves to the second dataset at the nearest X, steps along it, returns to the first dataset and steps back, reporting one `chart_cursor` per change
- AND Escape clears the cursor with a `null` event, a second Escape is left to the application, and stepping past the last X keeps the cursor

#### Scenario: The overlay follows focus and hover
- GIVEN an interactive chart beside a focused button, with a cursor chosen by hovering
- WHEN the pointer leaves the chart and the chart is then focused
- THEN the overlay disappears while the cursor stays in `widget_state`, and focusing the chart draws it again

#### Scenario: Interaction off keeps the presentation cells
- GIVEN the same presentation mounted plainly and with interaction at several sizes, including one cell
- WHEN the interactive chart is focused without a cursor
- THEN both paint identical cells, and `interactive: false` is the plain presentation

#### Scenario: The overlay stays legible without color
- GIVEN a monochrome session
- WHEN the pointer hovers an interactive chart
- THEN the guide, point marker and tooltip use the same glyphs as in color

### Requirement: Interactive chart zoom and pan
An interactive chart SHALL zoom with the wheel around the pointer and with `+` and `-`, pan with a captured left drag and with `h`, `l`, `j`, `k` or Shift and the arrows, optionally zoom to a dragged selection, and reset with `0` or Home, on the axes its options name. Every view SHALL stay inside the authored ranges with a span of at least the authored span divided by `max_zoom`, and zoomed axes SHALL show regenerated tick values.

#### Scenario: The wheel zooms around the pointer within the limits
- GIVEN an interactive chart with X ticks
- WHEN the wheel turns up once over a plot column, then forty times, then down forty times
- THEN the first step scales the X span by 0.75 while the value under the pointer keeps its column, the tick labels show the new range, and one `chart_view` event reports the view as zoomed
- AND the span stops at the authored span divided by the default limit of 64, and zooming out restores the authored range exactly with `zoomed` false

#### Scenario: A drag pans with capture and stops at the edge
- GIVEN a zoomed interactive chart above a button
- WHEN the user presses in the plot, drags across the button and past the authored start, and releases
- THEN every move routes to the chart, the view follows the pointer without drift and stops at the authored edge with its span kept, `dragging` is reported during the drag, one `chart_view` event follows the release, and the pointer then reaches the button again

#### Scenario: Keys zoom, pan and reset
- GIVEN a focused interactive chart that zooms X
- WHEN the user presses `+`, Shift and `+`, `l`, Shift and Left twice, `h`, `k`, `-` and `0`
- THEN the view zooms around its center, pans by quarters of the span, stops at the edge, ignores the Y pan, zooms out and returns to the authored range, reporting each change
- AND Home also resets, nothing is reported when the view is already at the authored range, and modified keys are left to the application

#### Scenario: A selection drag zooms to the selected range
- GIVEN an interactive chart with `drag: "select"`
- WHEN the user drags across plot columns and releases
- THEN the selected columns paint reversed during the drag and the release zooms X to their range, while a release in the press cell keeps the view

#### Scenario: Y zoom follows rows
- GIVEN an interactive chart with `zoom: "y"`
- WHEN the wheel turns over the top row, `j` and Shift and Up are pressed, `l` is pressed, and the plot is dragged up one row
- THEN only the Y range zooms and pans and X keys do nothing

#### Scenario: Extreme and degenerate charts stay valid
- GIVEN interactive charts with no datasets, one negative point in one cell, a narrow plot and axis ranges spanning the whole `f64` range
- WHEN the user hovers, zooms, pans and steps the cursor
- THEN empty charts report no cursor, the narrow chart keeps the guide and omits a tooltip that cannot fit, and extreme views stay finite and ordered
- AND NaN data or a `max_zoom` below one, infinite or NaN rejects the view
- AND a chart presentation with a live policy cannot also be interactive

### Requirement: Interactive chart state and synchronisation
Interactive charts SHALL report their view, authored range, zoom state, cursor and drag in `widget_state`, report user changes as `chart_cursor` and `chart_view` widget events, accept a programmatic view through `set_chart_view`, keep the user's view and cursor across keyed resubmission, and style their overlay with widget parts, in all six APIs.

#### Scenario: Applications set views programmatically
- GIVEN an interactive chart with a zoom limit of four
- WHEN the application sets views below the authored start, narrower than the limit, partial, and `null`
- THEN each view is clamped like a user change, partial views keep the other bounds, `null` restores the authored range, the reply reports whether it changed and the applied view, and no event is queued
- AND non-finite or reversed bounds, a plain chart and an unknown key are rejected

#### Scenario: Keyed resubmission keeps the view
- GIVEN a zoomed interactive chart with a cursor
- WHEN the application resubmits it unchanged, then with a shorter range and fewer points, then unzoomed with a longer range
- THEN the view and cursor are kept, the view is clamped to the shorter range and a missing point clears the cursor, and an unzoomed chart follows its new range

#### Scenario: Widget parts style the overlay
- GIVEN a stylesheet that sets `chart-crosshair-color`, `chart-cursor-color`, `chart-tooltip-background` and `chart-selection-background`
- WHEN the pointer hovers and a selection drag runs
- THEN the guide, the point marker, the tooltip box and the selection band take those colors and dataset markers in the tooltip keep theirs

### Requirement: Chart axis scales and value ticks
A chart presentation axis SHALL accept an opt-in linear, base-10 or base-2 logarithmic scale and opt-in value ticks whose labels are formatted from tick values as plain numbers, SI abbreviations, percentages or UTC times of day, with optional fixed decimals, prefix and suffix. Without explicit values the axis SHALL choose round tick values whose labels do not crowd, and it MAY mark unlabelled minor ticks on its rule. Presentations without these options SHALL render as before.

#### Scenario: Place powers on a logarithmic axis
- GIVEN a presentation whose Y axis is base-10 logarithmic from 1 to 1000 with SI value ticks
- AND a line dataset with a sample at zero between positive samples
- WHEN the chart is drawn
- THEN the labels `1`, `10`, `100` and `1k` SHALL sit at their projected rows
- AND the segments that touch the zero sample SHALL be left out instead of clamped
- AND a logarithmic axis with a non-positive minimum SHALL be rejected and leave the previous scene intact

#### Scenario: Thin crowded ticks and format labels
- GIVEN value ticks on a short linear axis, a time-of-day X axis and a logarithmic axis spanning hundreds of decades
- WHEN the chart is drawn and resized
- THEN adjacent Y labels SHALL stay at least two rows apart and X labels one blank cell apart
- AND labels SHALL use round steps, clock units or thinned whole powers with the configured format
- AND explicit tick values outside the axis or at or below zero on a logarithmic axis SHALL be dropped

#### Scenario: Report resolved ticks
- GIVEN a presentation with value ticks that has been drawn
- WHEN `widget_state` is requested for the chart
- THEN the reply SHALL report the plot rectangle and each axis's scale, range and ticks with their values, labels and cell offsets

### Requirement: Second chart Y axis
A chart presentation SHALL accept an opt-in second Y axis drawn on the right with its own range, scale, ticks, style and title. Datasets and horizontal annotations SHALL choose the left or right axis, and the legend SHALL tag each entry with its axis while any dataset uses the right one.

#### Scenario: Plot two series against two axes
- GIVEN a linear left axis from 0 to 100 and a logarithmic right axis from 1 to 1000
- AND one dataset on each axis with legend names
- WHEN the chart is drawn
- THEN each dataset SHALL be projected against its own axis inside one plot rectangle
- AND the right axis SHALL draw its rule, ticks and title on the right
- AND the legend SHALL show `(L)` and `(R)` after the dataset names
- AND binding a dataset or vertical annotation to the right axis without a second axis SHALL be rejected

### Requirement: Chart annotations
A chart presentation SHALL accept horizontal and vertical reference lines and shaded bands with optional labels, solid, dashed or dotted line glyphs and start, center or end label placement. Marks SHALL be drawn beneath the datasets and labels above them, SHALL be styled through the `chart-threshold`, `chart-band` and `chart-annotation` stylesheet parts under each annotation's own style, and SHALL stay distinguishable by glyph without colour.

#### Scenario: Draw a labelled threshold, a band and an event line
- GIVEN a dashed threshold labelled `SLO`, a band between two Y values and a dotted vertical line
- WHEN the chart is drawn
- THEN the threshold SHALL cross the plot with `╌` and carry its label at the configured position
- AND the band SHALL fill its rows with `░` beneath the dataset, whose cells keep the band background
- AND the vertical line SHALL use `┊` with its label beside it
- AND `widget_state` SHALL report where each annotation landed

#### Scenario: Hide, clip and reject annotations
- GIVEN annotations outside their axis, a band that extends past the plot, values at or below zero on a logarithmic axis, and annotations with missing or non-finite coordinates
- WHEN the chart is drawn or submitted
- THEN lines outside the axis SHALL be hidden and bands clipped to the plot
- AND logarithmic lines at or below zero SHALL be hidden while band edges there extend to the axis minimum
- AND labels that do not fit SHALL be omitted
- AND invalid annotations SHALL be rejected and leave the previous scene intact

#### Scenario: Style annotations with parts and keep them readable without colour
- GIVEN a stylesheet declares the three chart annotation parts for a chart
- WHEN the chart is drawn with colour and again under a no-colour policy
- THEN lines, bands and labels SHALL take their part colours and flags in colour
- AND the no-colour frame SHALL show the same annotation glyphs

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
