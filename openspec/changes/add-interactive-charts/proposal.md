# Add interactive charts

## Why

Termite charts are display-only. A dashboard that plots latency or throughput cannot answer "what was the value here?" or "show me just this burst" without the application tracking the pointer, mapping cells back to data, redrawing a tooltip and rebuilding the chart for every zoom step, in every language. Interactive charts are standard in desktop and web dashboards, and terminal users expect the same from a mouse-capable terminal and from the keyboard. A shared, opt-in interaction layer gives all six APIs the same crosshair, tooltip, zoom and pan behaviour.

## What Changes

- Add an opt-in `interactive` field to `chart` nodes with a `presentation`, and `Node::interactive_chart` with `ChartInteraction` in Rust. `true` uses the defaults; an object selects the crosshair guides (`vertical`, `both`, `none`), the tooltip, the zoom axes (`x`, `y`, `both`, `none`), the drag gesture (`pan`, `select`, `none`) and a `max_zoom` limit.
- Track a cursor on one data point. Pointer hover snaps to the nearest point by X across the datasets in view. With focus, Left and Right step through the X values of the cursor's dataset, Up and Down cycle datasets, and Escape clears the cursor.
- Draw a dim vertical guide (and an optional horizontal guide), a bold point marker and a boxed tooltip with the cursor X and each dataset's nearest value while the chart is focused or hovered. Glyphs carry the meaning, so monochrome and `NO_COLOR` sessions stay legible.
- Zoom with the wheel around the pointer and with `+` and `-`, pan with a captured drag and with `h`, `l`, `j`, `k` or Shift and the arrows, select a range to zoom with `drag: "select"`, and reset with `0` or Home. Views stay inside the authored ranges and above the zoom limit, and zoomed axes show regenerated tick values.
- Report `chart_cursor` and `chart_view` widget events, add the interactive chart shape of `widget_state`, and add a `set_chart_view` operation so applications can synchronise several charts. Keyed resubmission keeps the user's view and cursor.
- Style the overlay with the `chart-crosshair`, `chart-cursor`, `chart-tooltip` and `chart-selection` widget parts.
- Show the feature in a new `explore` showcase scene with a screenshot.

Charts without the field, the legacy `chart` object, existing fixtures and screenshots are unchanged. The protocol additions are additive and documented as ABI 1.NEXT; the integrator assigns the ABI minor.

## Capabilities

### Modified Capabilities

- **visualization-widgets** Add interactive chart crosshairs, tooltips, zoom and pan.

## Impact

- `crates/termite/src/chart_interaction.rs` (new); small hooks in `chart_presentation.rs` (overlay and plot-area access), `widget.rs` (the `InteractiveChart` widget, outcomes and routing), `view.rs`, `render.rs`, `routing.rs` (hover repaint), `document.rs`, `parts.rs`, `stylesheet.rs` and `lib.rs`.
- Scene protocol: the `interactive` chart field, the `set_chart_view` operation, the `chart_cursor` and `chart_view` widget events and the interactive chart `widget_state`.
- Tests: native `crates/termite/tests/chart_interaction.rs`, the `chart-interaction` replay fixture, a live Crossterm PTY check in `tests/verify_transport.py` and a Chromium check in `tests/verify_browser.cjs` with the browser example's `--chart-interaction` scene.
- Docs: `docs/dashboard-protocol.md`, `docs/support-matrix.md`, `README.md`, `CHANGELOG.md`, the website gallery and `docs/screenshots/showcase-explore.png`.
