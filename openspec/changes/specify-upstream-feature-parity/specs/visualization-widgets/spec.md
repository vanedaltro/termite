## MODIFIED Requirements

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

#### Scenario: Preserve plot geometry as the legend appears or hides

- GIVEN a chart has styled axis ticks, named and unnamed datasets, and an overlay legend with size limits
- WHEN the plot is resized and either legend limit is exceeded
- THEN the chart SHALL keep both datasets plotted relative to the available axes and bounds
- AND the legend SHALL show only named datasets when it fits and be hidden when it exceeds either limit
- AND toggling the legend within one viewport SHALL leave dataset projection unchanged

#### Scenario: Plot fractional data with a configurable area baseline

- GIVEN a chart has finite fractional bounds and line and area series with the same points
- WHEN the area series configures its Y fill baseline
- THEN both series SHALL use the same projected geometry
- AND the area fill SHALL extend from each visible segment toward the configured baseline within the plot clip
- AND invalid bounds or non-finite coordinates SHALL leave the existing scene intact
