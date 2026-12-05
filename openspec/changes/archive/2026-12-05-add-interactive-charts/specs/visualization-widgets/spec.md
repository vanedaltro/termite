## ADDED Requirements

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
