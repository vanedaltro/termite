## 1. Live series

- [x] 1.1 Add the live policy, dataset appends with window and capacity trimming, the following axis and generated time labels. [Live charts](../../../../crates/termite/src/chart_live.rs)
- [x] 1.2 Paint a live chart from a copy with the followed axis and only the reachable points. [Chart presentation](../../../../crates/termite/src/chart_presentation.rs)
- [x] 1.3 Add `Sparkline::push_samples` to the alloc-only renderer and the session sparkline append. [Sparkline](../../../../crates/termite-render/src/sparkline.rs)
- [x] 1.4 Add `live`, `append_chart_points`, `append_sparkline_samples` and chart `widget_state` to the scene protocol. [Document](../../../../crates/termite/src/document.rs)

## 2. Big-digit text

- [x] 2.1 Add `BigText` with the `block` and `half` fonts, alignment and the plain fallback to `termite-render`. [Big text layout](../../../../crates/termite-render/src/big_text.rs)
- [x] 2.2 Add the `big_text` node, the `glyph` widget part, `set_big_text` and `widget_state`. [Big text session](../../../../crates/termite/src/big_text.rs)
- [x] 2.3 Draw a big clock in the embedded example. [Embedded](../../../../examples/embedded/src/lib.rs)

## 3. Verification

- [x] 3.1 Rust tests with golden cell grids, edge cases, region-only repaint and 10,000 appends. [Live series tests](../../../../crates/termite/tests/live_series.rs) · [Big text tests](../../../../crates/termite/tests/big_text.rs)
- [x] 3.2 Shared `live-series` and `big-text` replay fixtures. [Workspace](../../../../tests/verify_workspace.py)
- [x] 3.3 Python binding test with the `big_text` and `chart_points` helpers. [Python test](../../../../tests/python/test_live_series.py)
- [x] 3.4 PTY check that appends rewrite only chart and sparkline rows. [Transport](../../../../tests/verify_transport.py)
- [x] 3.5 Chromium check of live appends and big text through the browser transport. [Browser](../../../../tests/verify_browser.cjs)

## 4. Examples and documentation

- [x] 4.1 Add the `live` example with a screenshot and a browser demo mode. [Example](../../../../crates/termite/examples/live.rs)
- [x] 4.2 Document the protocol (ABI 1.132), support matrix, styling guide, README and changelog. [Protocol](../../../../docs/dashboard-protocol.md)
