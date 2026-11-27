# visualization-widgets Specification

## Purpose
Define terminal indicators, charts, drawing primitives, calendars, and decorative cell art.

## Requirements

### Requirement: Progress and indicators
Termite SHALL provide progress bars, gauges, inline gauges and determinate and indeterminate busy indicators with labels and terminal-safe style defaults.

#### Scenario: Progress and indicators conformance
- GIVEN an unknown-length operation reports a total and begins reporting progress
- WHEN the indicator is updated
- THEN it switches to a bounded determinate value without losing the label

### Requirement: Charts and sparklines
Termite SHALL provide bar and grouped bar charts, sparklines, and line and scatter series with axes, labels, bounds, legends and selectable cell marker styles.

#### Scenario: Charts and sparklines conformance
- GIVEN a chart contains multiple series and points outside configured axis bounds
- WHEN the viewport is resized
- THEN visible points remain clipped to the plot and axis and legend handling follow documented space rules

### Requirement: Canvas and drawing primitives
Termite SHALL provide a cell canvas for points, lines, rectangles, circles, maps, labels, layers and supported subcell markers, along with fill and clear operations.

#### Scenario: Canvas and drawing primitives conformance
- GIVEN a layered canvas draws intersecting shapes and text over an existing scene
- WHEN a clipped region is filled and another is cleared
- THEN cells and styles match the defined operation order without changes outside the clipped region

### Requirement: Calendar and decorative rendering
Termite SHALL offer month calendar rendering, featured day styles, date navigation and generic bitmap-like cell art. Project-specific logos and mascots are upstream assets with Termite-owned or user-supplied equivalents.

#### Scenario: Calendar and decorative rendering conformance
- GIVEN a highlighted date in a leap-year month is drawn along with an app-provided symbol pattern
- WHEN the viewport is resized
- THEN the date remains in the correct weekday column and the pattern clips to its area
