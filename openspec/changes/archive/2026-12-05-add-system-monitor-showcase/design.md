# Design: system monitor showcase

## Time and data

Every reading is a function of the seed and one Unix second. Values come
from SplitMix64 hashes turned into uniforms, eased value noise, triangle
waves and a periodic "build" envelope, using only integer hashing and IEEE
`+ - * /`, which are exact on every platform. Transcendental functions
(`sin`, `exp`, `ln`) are avoided because platform math libraries may differ
in the last bit, which could flip a Braille dot in a stored snapshot. The
Python port repeats the same operations in the same order, and rounds half
away from zero like Rust, so both languages produce the same screen.

The monitor follows the session clock (`Session::wall_time`): a live
terminal samples host time, the WebAssembly page advances the clock with its
heartbeat, and tests set a fixed wall time and advance the virtual clock.
History before the start is computed on demand, so the charts are full on
the first frame.

## Updates

An interactive chart cannot carry a rolling `live` policy (its zoom works on
the authored range), so the dashboard uses both update paths:

- Each new second appends one point per network series to the live chart
  with `append_chart_points`, replaces the big digits with `set_big_text`
  and the uptime label with `update`. Only those cells repaint.
- Every two seconds (btop's default interval) the scene is resubmitted from
  the simulation. Keyed resubmission keeps the interactive CPU chart's zoom
  and cursor and the table's state. The resubmitted live chart is seeded
  with the same window the appends would have kept (62 points: the 60-second
  window plus the point before it), so nothing jumps.

Pausing stops sampling; resuming catches up in one rebuild.

## Layout

Breakpoints `-narrow` (< 90 columns), `-medium` (< 120) and `-wide`, and
`-tiny` (< 32 rows), `-short` (< 44) and `-tall` hide panels in CSS: the box
plots below 120 columns; the network chart, heatmap, memory, latency panels
and two headlines below 90; the heatmap row below 44 rows; and the headline
below 32.
