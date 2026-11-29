## MODIFIED Requirements

### Requirement: Progress and indicators
Termite SHALL provide progress bars, gauges, inline gauges and determinate and indeterminate busy indicators with labels and terminal-safe style defaults.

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

### Requirement: Charts and sparklines
Termite SHALL provide bar and grouped bar charts, sparklines, and line and scatter series with axes, labels, bounds, legends and selectable cell marker styles.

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
