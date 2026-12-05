# Design: live time series and big-digit text

## Rolling buffers

The live policy belongs to the chart presentation (`ChartPresentation::live`)
because it changes how the chart paints: a following axis and generated tick
labels are display concerns, not just storage. Appends go through the
session (`append_chart_points`) so the mounted node is edited in place,
keeping its identity, generation and paint-only invalidation, like
`set_digits`.

Points stay in the existing `Vec<(f64, f64)>` of each dataset. Trimming the
front with `drain` moves the retained points once per append, which is
proportional to the retained window and never to the history pushed before
it. A `VecDeque` would make the public dataset type depend on the rolling
policy and break code that reads `points` as a slice.

Order of trimming: the window first, then the capacity. The window keeps one
point older than `newest - window`, so a line still enters from the left
edge instead of starting mid-plot. A following axis without an explicit
window trims at its own span.

Appends must keep X non-decreasing within the batch and after the last
point. This keeps the window trim a binary search and makes "newest" well
defined. Non-finite values are rejected like they are at submit, and a
rejected append changes nothing.

## Following axis and time labels

Painting a live chart builds a copy with the followed X axis and generated
ticks and draws it with the unchanged presentation code. The copy keeps only
the points that can reach the plot (the visible range plus one neighbor on
each side), so its cost matches the drawing itself. The one-line hook in
`ChartPresentation::display` keeps the presentation code shared with the
other chart features.

Labels read X values as seconds. Clock labels take the value modulo one day,
so applications pass local seconds (Unix seconds plus the UTC offset) and no
time zone logic enters the chart. Elapsed labels measure from the right edge
of the displayed axis.

## Invalidation and efficiency

An append invalidates paint only, so layout is untouched and the terminal
backend's cell diff writes only the cells that changed, which are inside the
chart (and the sparkline). Tests prove it three ways: frame cells outside the
chart are identical before and after an append, the scene request is O(new
points) and 10,000 appends stay bounded, and in a PTY every frame after the
first moves the cursor only into the chart and sparkline rows and stays
below a third of the first frame's bytes.

## Big-digit text

The layout and both fonts live in `termite-render` so alloc-only targets get
the same glyphs (the embedded example draws a big clock). Glyphs are pixel
strings; the `block` font paints one full block per pixel and the `half`
font packs two pixel rows per cell with `▀`, `▄` and `█`. Shapes never
depend on color, so `NO_COLOR` and monochrome palettes keep the text
legible. Unsupported graphemes paint literally on the bottom row with blank
cells above, as formatted `digits` do, so every row has the same width.

When the area is narrower than the large form or shorter than the font, the
node paints the text as one plain row with the same style and alignment
instead of clipping glyphs into noise. `widget_state` reports which form is
showing.

Ink cells take the `glyph` widget part (`glyph-color`, `glyph-background`,
`glyph-style`); blank cells keep the node's own colors. A new node kind
(`big_text`) keeps the legacy `digits` output byte-identical.

## Alternatives considered

- A separate live chart node kind: rejected because it would duplicate the
  presentation's validation, measurement and stylesheet handling.
- Streaming deltas over the existing `update` operation: `Property` is a
  closed set of generic edits, while appends need dataset addressing and a
  reply with the retained length.
- Sextant or octant fonts: they need Unicode 13 and 16 glyphs that many
  terminals and fonts still lack; half blocks are universally available.
