# Design for candlestick, box plot and pie charts

## Context

The chart presentation (`ChartPresentation`) measures its axes, projects
fractional datasets through a subcell `MarkerRaster`, and paints the result
into a cell grid that keeps grapheme widths and span attributes. Its output
is ordinary attributed text, so SVG export, snapshots, the browser transport
and every binding already see whatever it draws. Other feature groups extend
the same chart in parallel, so the new code lives in separate modules with
small, delimited hooks into the shared enums and match arms.

## Decisions

### Summary datasets draw at cell resolution after the marker datasets

Candlesticks and box plots are made of box-drawing glyphs whose meaning
depends on the exact character (`║` against `█`, `┴` joining a whisker to a
box edge), which a subcell raster cannot compose. They therefore paint
directly into the grid after the marker datasets are flushed, in dataset
order. `ChartDatasetKind` gains `Candlestick` and `BoxPlot`, `ChartDataset`
gains `candles`, `boxes` and `orientation`, and the marker projection ignores
the two kinds. Candles and boxes are rejected on other kinds, and points on
these kinds, so a misplaced field cannot be silently ignored.

### Candles: hollow and filled bodies

Each candle takes the plot column of its rounded X projection; a later candle
in the same column replaces an earlier one. Rows come from the same
normalized projection as the other datasets, rounded to the nearest cell. A
rising candle uses `║` and a falling candle `█`, the traditional hollow and
filled bodies, so monochrome output keeps the direction. Exact equality of
open and close is a doji: a `─` tick that joins the wick as `┼`, `┴` or `┬`.
Volumes are scaled to the largest visible volume over a band of a quarter of
the plot (at least one row) in eighths of a cell, with a minimum of one
eighth for a nonzero volume, and painted dim before the candles so a wick
crossing the band stays visible.

### Box statistics

Precomputed statistics must be finite and ordered. Raw samples use linear
interpolation between closest ranks (Hyndman and Fan type 7, the default of R
and NumPy) for the quartiles, computed as weighted endpoints so extreme
magnitudes stay finite. Whiskers follow Tukey's rule: the most extreme
samples within 1.5 interquartile ranges of the box. Because interpolated
quartiles can lie between samples, a whisker is clamped so it never ends
inside the box (as matplotlib does). Samples beyond the fences are outliers
in ascending order. Statistics are computed when drawn and when reported, so
the stored box keeps its samples.

Box thickness follows the space each box has on the category axis: the
largest odd width that leaves a one-cell gap, from three up to seven columns
(three rows horizontally), or one cell when the slot is narrower than four
cells. The median uses `═` with `╞`/`╡` (or `━` and `┃` in one-cell boxes),
distinct from the box edges without color, and is bold by default.

Category labels reuse the tick row and gutter that the layout already
measures: when the category axis has no ticks and a box has a label, the
layout reserves the X tick row (vertical) or widens the Y gutter
(horizontal). Ticks take precedence, so an explicit axis is never covered.

### Pie geometry in cell widths

The pie measures everything in cell widths, with each row `cell_aspect`
widths tall (2 by default). The diameter is the smaller of the area width and
height in those units, so the circle stays round; the pie keeps the columns
and rows it needs and the rest goes to the legend or centering. Each subcell
dot is assigned to the slice under its center by its clockwise angle from
twelve o'clock minus the start angle; the last slice closes the circle so
rounding never leaves a gap. A cell takes the color of the slice owning most
of its dots (the earlier slice on a tie). Half blocks are the exception: the
upper and lower dots can show two slices with foreground and background.

### Patterns instead of color

Six dot patterns (solid, checker, horizontal, vertical, sparse and diagonal)
differ within every two-column marker cell, so each slice and its legend
marker are distinguishable in Braille, octant, sextant and quadrant output.
Half-block and block pies use six cell shades instead. `fill: auto`, the
default, uses patterns exactly when the session's `:nocolor` state is active
(`NO_COLOR` preference or monochrome depth), which the renderer reads from
the stylesheet state; `solid` and `pattern` force either. Patterns repeat
after six slices.

### Shares and merging

Values are scaled by the largest value before summing, so even values near
`f64::MAX` produce finite fractions. With a nonzero `other_threshold`, slices
whose share is below it merge into one slice at the end when at least two
qualify; a single small slice keeps its own name, since merging would only
rename it. The merged slice uses color 8 and the `pie-other` part.

### Legend placement

The right legend is used when it leaves at least four columns for the pie;
otherwise the legend goes below when it leaves at least two rows, and is
hidden when neither fits. Percentages use one decimal place and are aligned
by padding labels to the widest one.

### Parts and state

Nine widget parts layer over the default paint through the existing
`widget_parts` resolution, so they follow the owner's selector state and
stylesheet reloads. `widget_state` gains replies for chart presentations
(dataset kinds, candle directions, box statistics) and pie nodes (resolved
fill, total, shares and merge counts); previously both returned an
unsupported-property error, so no existing reply changes. The pie node
reports the existing `chart` component kind.

### Alloc-only renderer

The existing chart presentation is part of `termite-tui`, not the alloc-only
`termite-render` crate, so these charts are available wherever the chart
presentation is, and the alloc-only profile is unchanged.

## Risks

- Braille dots leave gaps in solid fills on some fonts; the sextant and
  octant markers give denser fills where the font supports them.
- Very dense candles share columns; the later candle wins, which the
  documentation states.
