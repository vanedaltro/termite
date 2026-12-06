# Add the Milestone 8 proof apps and the Python tutorial

## Why

Milestone 8 delivered the Python application layer, its asyncio loop and
workers, the wakeable event loop and the Go layer. The roadmap's proof and
exit criteria remain: port Textual's tutorial stopwatch app and two gallery
apps (a to-do list and a Markdown browser) to the new layer, compare line
counts with the Textual originals, show that the apps draw the same cells as
scene-protocol versions, and make the website's Python tutorial use only the
new layer.

## What Changes

- `examples/python/app_stopwatch.py`: stopwatches with Start, Stop and
  Reset, a `Digits` time display refreshed by a paused `set_interval`
  timer, add and remove bindings and the `toggle_dark` action. The time
  comes from a module-level `clock` that tests replace.
- `examples/python/app_markdown_browser.py`: a lazily filled directory
  `Tree`, a Markdown viewer and a table of contents. Files load in an
  exclusive async worker that reads them in a thread; links to Markdown
  files are followed, with a Back binding.
- `termite_tui.widgets.MarkdownViewer` wraps the existing
  `markdown_viewer` node: `update()`, `headings`, `scroll_to_heading()` and
  `MarkdownViewer.LinkClicked`.
- `examples/python/counter_scene.py`: `app_counter.py` written by hand
  against the scene protocol.
- Snapshot tests: the counter and the to-do list replay one script through
  both versions and compare every frame cell for cell; the stopwatch and
  the Markdown browser are checked against stored snapshots at fixed sizes.
- `toggle_dark` switches an app without a `THEME` to light on the first
  press instead of selecting the dark theme it already shows.
- `docs/python-apps.md` describes the apps and compares their line counts
  with Textual 8.2.8's published examples; the website's start page and
  tutorial show only the application layer; `just python-app <name>` runs
  an example; the roadmap marks Milestone 8 delivered.

No runtime, protocol, C ABI, reply, fixture or frame changes.

## Capabilities

### Modified Capabilities

- **python-app-layer** Adds the Markdown viewer widget and the proof apps'
  equivalence and snapshot requirements.

## Impact

- New: `examples/python/app_stopwatch.py`, `app_markdown_browser.py`,
  `counter_scene.py`; `tests/python/markdown_docs/`; snapshot files in
  `tests/python/snapshots/`.
- Changed: `bindings/python/termite_tui/widgets/_data.py`, `__init__.py`,
  `bindings/python/termite_tui/app/_app.py`, `bindings/python/mypy.ini`,
  `tests/python/test_app_snapshots.py`, `justfile`, `docs/python-apps.md`,
  `README.md`, `CHANGELOG.md`, `site/build.py`, `site/pages/start.html`,
  `site/pages/tutorial.html`, `openspec/roadmap.md`.
