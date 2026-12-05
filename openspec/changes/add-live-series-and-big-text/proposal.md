# Add live time series and big-digit text

## Why

Streaming dashboards rebuild their whole chart to add one sample. The only
way to grow a chart or sparkline today is to resubmit the scene, so the
payload and the work grow with the history, every language binding encodes
the full point list every frame, and the X axis has to be recomputed by the
application to keep "now" at the right edge. Dashboards also lack large
headline text: the `digits` node draws three-row box-drawing glyphs, which
are too thin for a wall clock or a headline number read from across a room.

## What Changes

- Add a rolling-buffer policy to chart presentations (`live` with
  `capacity`, `window`, `follow`, `time_labels` and `tick_count`). A
  following X axis keeps its declared span and slides so its maximum is the
  newest point. Generated time labels read X values as seconds: `clock`
  (`HH:MM:SS`), `clock_minutes` (`HH:MM`) or `elapsed` (`-30s`, `now`).
- Add `append_chart_points` (key, dataset index or legend name, points) and
  `append_sparkline_samples` (key, samples, optional capacity). Both validate
  before committing, keep the component identity, invalidate paint only and
  reply `{"length", "dropped"}`. Rust exposes
  `Session::append_chart_points`, `Session::append_sparkline_samples`,
  `ChartLive`, `ChartTimeLabels`, `ChartDatasetSelector` and `SeriesAppend`,
  and the alloc-only `Sparkline::push_samples`.
- `widget_state` reports a chart presentation's displayed X range and, per
  dataset, its point count and newest point.
- Add a `big_text` node that draws text as large block-character glyphs in a
  five-row `block` font (one full block per pixel of a 3 by 5 font) or a
  four-row `half` font (half blocks over a 5 by 7 font), with `align`
  (`start`, `center`, `end`), digits, `A`-`Z`, space and
  `: . , - + % / = ! ? ( ) ' _`. Text that does not fit falls back to one
  row of plain text. The `glyph` widget part colors ink cells.
  `set_big_text` replaces the text and `widget_state` reports the text, font,
  measured size and whether the fallback is showing. The layout lives in the
  alloc-only `termite-render` crate (`BigText`, `BigTextFont`).
- Add a `live` example (big clock, load headline, following chart and
  rolling sparkline), an embedded big clock, a browser demo mode, a PTY check
  and a Chromium check, two shared fixtures, a Python test and a screenshot.

All options are opt-in: existing scenes, replies, fixtures and screenshots are
unchanged. The protocol additions are documented as ABI 1.NEXT; the
integrator assigns the minor version.

## Impact

- Specs: `visualization-widgets`.
- Code: `crates/termite/src/chart_live.rs`, `crates/termite/src/big_text.rs`,
  `crates/termite-render/src/big_text.rs`, hooks in `chart_presentation.rs`,
  `view.rs`, `render.rs`, `document.rs`, `parts.rs`, `stylesheet.rs` and
  `component.rs`.
- Docs: dashboard protocol, support matrix, styling guide, README, changelog.
