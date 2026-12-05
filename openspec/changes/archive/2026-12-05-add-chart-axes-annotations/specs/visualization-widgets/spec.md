## ADDED Requirements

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
