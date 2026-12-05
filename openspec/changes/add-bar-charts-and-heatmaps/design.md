# Design for bar charts, histograms and heatmaps

## Context

The legacy `chart` and the chart presentation project points into a marker
raster, which is the right tool for lines, scatter and areas but cannot give
a bar an eighth-block end, a stacked cell two colors, or a heatmap cell its
own background. Other work is changing the chart presentation in parallel
(axis scales, crosshairs, live series), so these features must stay
additive and touch shared code only through small hooks.

## Decisions

### Separate nodes painted cell by cell

`bar_chart`, `histogram` and `heatmap` are new node kinds rather than new
dataset kinds of the chart presentation. They render into a small cell grid
of their own (`cell_plot.rs`) that keeps grapheme widths and attributes and
produces the same attributed text the presentation paints. The view gains a
single `Kind::CellPlot` variant that wraps all three, so the shared
validation, measurement, component-kind and paint matches each grow by one
arm. The scene shapes live in `document_plots.rs`, a child module of the
document adapter, and the node enum gains three boxed newtype variants.

All three report the `chart` component kind, so existing `Chart` type
selectors and lifecycle consumers treat them as charts.

### Eighth units along the value axis

A bar's value axis is measured in eighths of a cell. Values are normalized
against the range with the halving trick the chart presentation uses, so
the extremes of `f64` stay finite. The zero baseline snaps to the nearer
cell edge so bars in both directions start on a whole cell. Each cell of a
bar is composed from the segments that overlap it:

- a segment covering the cell paints its fill glyph;
- a solid segment starting at the cell's lower (or left) edge paints a lower
  (left) eighth block of its length, and the next segment's color becomes the
  cell background, which shows two stacked series in one cell;
- a solid segment ending at the cell's upper (right) edge, as a bar growing
  down or left does, paints `▔`/`▕`, `▀`/`▐` or `█` by quarters, because
  terminals have no upper or right eighth blocks beyond one eighth and a half;
- otherwise the segment covering most of the cell paints it when at least
  half the cell is covered.

Stacking keeps separate positive and negative running totals, so negative
values stack downward from zero in series order. The 100% layout scales
each category by the sum of its absolute values.

### No-color fallbacks

The renderer receives a `PlotContext` with the session's no-color state
(`NO_COLOR` through the color policy, or monochrome depth). Without color,
bar series without an explicit fill take `█`, `░`, `▓` and `▒` by series
index; only solid fills use eighth blocks, so patterned series round to
whole cells. Heatmaps in the default `auto` shading switch to the shade
glyphs ` ░▒▓█` for the fifths of the range. `always` shading is available
for low color depths or a deliberately textured look and colors the glyphs
through the scale when color is available.

### Histogram binning

Bins are computed from the samples alone, independent of geometry, so
`widget_state` can report edges and counts. Count bins interpolate their
edges between the range ends (the last edge is exactly the maximum); width
bins step from the minimum. Each bin includes its lower edge and the last
also its upper edge; after the arithmetic index, a short correction loop
moves a sample across an edge that rounding put it on the wrong side of.
Non-finite samples are skipped and counted; JSON cannot carry them. A cap
of 4,096 bins keeps a tiny bin width from exhausting memory.

### Heatmap color

The scale reuses the progress bar's gradient stops and sampling, so scene
`scale` takes the same bare or positioned color stops. The default scale is
a dark-blue, teal and yellow ramp that keeps its order in lightness, so it
also survives conversion to 256 colors. Printed values pick black or white
by the background's luminance. Half-block cells draw `▀` with the upper
value as foreground and the lower as background.

### Stylesheet parts

Six parts style the text around the data: `bar-axis`, `bar-label`,
`bar-legend`, `heatmap-label`, `heatmap-legend` and `heatmap-missing`. Data
cells keep their series and scale colors, which come from the scene. The
parts follow the existing part machinery and are appended after the split
divider parts.

## Risks and trade-offs

- Without color, the lowest heatmap fifth and a missing value are both
  blank. The shade set is the one users expect; a `heatmap-missing`
  background distinguishes them where color exists.
- A stacked cell that three segments share shows only two of them.
- Category labels wider than their group are truncated, and adjacent heatmap
  column labels that would touch are omitted.
- The nodes live in the `termite` crate, as the existing charts do; the
  alloc-only renderer has no chart today and gains none.
