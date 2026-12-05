# Design for interactive charts

## Context

`ChartPresentation` is a pure description rendered into a cell grid: it measures the axes, projects fractional datasets into a plot rectangle and draws an overlay legend. It is mounted as `Kind::ChartPresentation`, which takes no input. Interactive widgets such as tables and calendars are `Kind::Widget` values that keep their state in the node, retain it on keyed resubmission, receive input through `Session::route_widget` and queue typed `WidgetOutcome`s. Pointer gestures that outlive one event use a capture in `Routing`.

## Goals and non-goals

- Goals: a crosshair driven by pointer or keyboard with documented snapping, a tooltip, wheel and keyboard zoom, drag pan, optional select-to-zoom, zoom limits, events and a programmatic view for synchronising charts, identical behaviour in all six APIs, and unchanged rendering when the option is off.
- Non-goals: interpolated values between samples, per-dataset Y axes, interaction for the legacy integer `chart`, animated zoom, and pinch or touch gestures. Applications that need a different snapping rule can read `widget_state` and draw their own overlay.

## Decisions

### A widget that wraps the presentation

`Widget::InteractiveChart(Box<InteractiveChart>)` holds the authored `ChartPresentation`, the `ChartInteraction` options and the user state: the current `ChartView`, the cursor as `(series, index)`, and an active drag. Being a widget gives focus, routing, `retain`, `widget_state` and devtools reporting through the existing paths, and the `chart` component kind stays the same. The scene protocol builds it only when `interactive` is present and not `false`, so every existing request still produces `Kind::ChartPresentation`.

### Render the same presentation with a different view

Each frame clones the presentation, replaces the axis ranges with the view and, only for an axis whose view differs from its authored range, regenerates the same number of tick labels as evenly spaced values. At the authored range the clone is identical, so the cells match the plain presentation exactly; a test compares them at several sizes. The overlay is drawn through one new hook, `ChartPresentation::display_with`, which hands the finished grid and the measured plot rectangle to a closure. `display` calls the same function with an empty closure, so the plain path is unchanged.

### Snapping by X in data space

The cursor is always a real data point, so events and the tooltip report authored values rather than projected cells. Pointer columns map to a data X with the same linear mapping as the projection. The nearest point by X wins, ties go to the earlier dataset and point, and only points inside the view's X range count, so a hidden point is never selected by hovering. Distances are computed on halved values so extreme `f64` ranges do not overflow. Keyboard stepping uses the same data: the next strictly greater (or smaller) X of the cursor's dataset, revealing it by the smallest pan when X zooms.

### Visibility follows focus and hover

The cursor is kept in state but painted only while the chart is focused or under the pointer, matching the `:hover` and `:focus` semantics used elsewhere. Pointer boundary changes and pointer resets repaint charts, so leaving the chart removes the overlay without another event.

### Clamped views

Every view, whether from the wheel, keys, drag, selection, `set_chart_view` or resubmission, goes through one clamp: the span is limited to between the authored span divided by `max_zoom` and the authored span, and the range is moved inside the authored range. Pans shift by at most the distance to the edge, so the span is kept, and a view that reaches the full span snaps to the authored range exactly so `zoomed` becomes false. A drag recomputes the view from the press each time, so it does not drift.

### Reuse the widget pointer capture

A pan or select drag uses the existing widget pointer capture that editors use. That capture already ends on release, unmount, focus change, hidden or covered owners and pointer resets, and `target_for` already routes captured moves to its owner, so drags continue over other components without new routing state.

### Events for synchronisation, none for programmatic changes

`chart_cursor` reports cursor changes and `chart_view` reports user view changes, once per drag on release. `set_chart_view` reports nothing, so an application that mirrors one chart's `chart_view` into others cannot create an event loop.

## Risks and trade-offs

- An interactive chart joins the focus order and can take initial focus. Applications that prefer another first stop call `focus`.
- Snapping ignores Y, so on a dense scatter the cursor picks the nearest X rather than the nearest point on screen. This keeps keyboard and pointer behaviour consistent and is documented.
- Floating-point views are reported exactly as computed. Fixtures use dyadic values so every language parses the same numbers.
- Each frame clones the presentation. Charts are small compared with a frame, and the plain path is unaffected.

## Verification

- Native tests assert exact cell grids for hover, both guides, keyboard stepping, tooltips placed left and right, zoomed ticks, monochrome output and tiny or narrow charts, plus zoom limits, pan clamping, drags with capture, select-to-zoom, Y zoom, programmatic views, retention, rejections, parts and scene-protocol parity.
- The `chart-interaction` fixture replays hover, leave, keyboard, wheel, drag, reset, `set_chart_view`, retention and the SVG export through every binding, and every existing fixture replays unchanged.
- A live Crossterm PTY sends SGR hover, wheel, press, drag and release reports, and Chromium hovers, wheels and drags the chart through the browser transport.
