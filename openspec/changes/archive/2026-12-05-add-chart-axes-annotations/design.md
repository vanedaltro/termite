# Design for chart axes and annotations

## Context

Termite has two public chart paths. The legacy `Chart` takes integer
ranges, draws a bare `│`/`└─` frame with optional titles and has no tick
labels; its document shape is frozen for ABI 1.0 clients. `ChartPresentation`
(ABI 1.99) takes finite `f64` ranges, measures tick labels before projecting,
keeps one plot rectangle for every dataset and draws an overlay legend. Other
work is changing chart code in parallel, so this change stays additive and
localised: a new `chart_axes` module and small hooks into the presentation.

## Decisions

### The presentation carries the features

Logarithmic scales and formatted ticks need fractional ranges and tick
labels, which only the presentation has; adding them to the integer chart
would mean a second, lossy implementation of the same layout. The legacy
`Chart` is unchanged and documented as such.

### Scales by linearizing

A dataset on a logarithmic axis, or on the second Y axis, is plotted
through a linear view: a temporary presentation whose axes span the
transformed ranges (`log10` or `log2`, or the second axis's range), and the
dataset's samples transformed into that space. The existing projection,
clipping and rasterizing code then runs unchanged on the view, and every
other dataset takes the original path, so existing output is byte-identical
and the shared plotting code is not restructured. Samples a log axis cannot
show are dropped, and a line or area is split into runs at them, so it
breaks instead of falling to the bottom and a lone sample between gaps is
drawn as a point. Straight segments in log space match the usual log-plot
appearance.

### Value ticks next to explicit ticks

Explicit `ticks` keep their even spacing. `value_ticks` is a separate,
mutually exclusive field so the old meaning never changes. Resolution needs
the axis length in cells, so the layout measures in this order: the plot
height (X rule and label rows), Y and Y2 ticks for that height, the left and
right gutters from their label widths, the plot width, then X ticks for
that width. Automatic selection walks candidate steps from fine to coarse
and takes the first whose labels fit: Y labels two rows apart, X labels one
blank cell apart, comparing the cells each tick is drawn at. Linear steps
are 1, 2 and 5 times powers of ten (clock units for time labels); log axes
use whole powers, thinned by a stride list that spans the full `f64`
exponent range; a log range without a power falls back to linear steps.
Labels show enough decimals for the step. Minor ticks are 2 to 9 times each
power (base 10, unthinned) or half steps (linear).

Rule marks: `┤`, `├` and `┬` mark labelled ticks; with minor ticks the
labelled ones become the heavy `┥`, `┝` and `┰` and the minor ones take the
light glyph, so the two stay distinguishable without colour.

### Second Y axis

`y2` reuses `ChartAxis`. Its rule and gutter come off the right of the plot
only while one plot column remains, the gutter is capped at a third of the
width like the left one, and its title sits at the plot's top right where
the legend's existing title avoidance already applies. Datasets and
horizontal annotations choose an axis with `ChartAxisSide`; binding to the
right without a `y2`, or a vertical mark to the right, is rejected. Legend
entries are tagged `(L)` and `(R)` only while some dataset uses the right
axis, so single-axis legends keep their width.

### Annotations

Bands and lines are drawn after the axes and before the datasets, so data
stays on top; labels are drawn after the datasets and before the titles and
legend, so a label is readable but never hides the legend. Bands use the
`░` shade and line styles use distinct box-drawing glyphs, which keeps them
apart under `NO_COLOR`. Dataset cells over a band keep the band background,
via a write that inherits the covered cell's background; nothing lies under
existing datasets, so this changes no existing output. Lines outside their
axis are hidden, bands are clipped, and log band edges at or below zero
extend to the axis minimum. Labels that do not fit inside the plot are
omitted rather than truncated.

### Parts and precedence

Three parts join the stylesheet part table: `chart-threshold` (lines),
`chart-band` (bands) and `chart-annotation` (labels). The annotation's own
`style` layers over its part, which layers over the default paint. The
chart node resolves parts in its own state, as other widgets do.

### Widget state

Chart presentations had no `widget_state`. The new reply carries
`kind: "chart"` and `presentation: true` (so it is distinguishable from the
legacy chart's `{"kind": "chart"}`), the plot rectangle, each axis's scale,
range and resolved ticks with cell offsets, and each annotation's landing
cells, computed for the last painted bounds. Clients can align overlays and
tests can assert placement without reading cells.

### Scene protocol

Annotations are a flat object with `kind` and optional `value`, `from` and
`to`; a missing or misplaced coordinate becomes NaN and fails validation, so
the scene is rejected like any other invalid chart and the previous scene
stays. Tick formats default every field so `"value_ticks": {}` is valid.

## Risks and trade-offs

- New public fields on `ChartAxis`, `ChartDataset` and `ChartPresentation`
  break Rust struct literals; the builders keep working. The crate is 0.x.
- A dense log axis shows minor marks on most rule rows; they are opt-in.
- Tick selection is greedy; a very small plot may show one label or none,
  which keeps labels legible rather than overlapping.
