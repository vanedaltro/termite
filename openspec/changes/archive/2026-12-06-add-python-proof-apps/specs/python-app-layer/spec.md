## ADDED Requirements

### Requirement: Markdown viewer widget

`termite_tui.widgets.MarkdownViewer` SHALL render a `markdown_viewer` node that scrolls its document, SHALL list the document's headings as `(level, title)` pairs, SHALL bring a heading into view with `scroll_to_heading(index)`, and SHALL post `MarkdownViewer.LinkClicked` with the link target when a link is activated.

#### Scenario: Jump from a table of contents and follow a link

- GIVEN `examples/python/app_markdown_browser.py` at 90 by 18 cells on `tests/python/markdown_docs`
- WHEN the user opens `README.md`, selects `Usage` in the table of contents, returns to the top of the document and activates its first link
- THEN the document scrolls to `Usage`, then the worker loads `guides/setup.md`, and Back returns to `README.md`

### Requirement: Proof apps match scene-protocol versions

The application-layer counter and to-do list SHALL draw the same frames, symbols and styles, as their hand-written scene-protocol versions for the same input, and the stopwatch and Markdown browser examples SHALL match stored snapshots at fixed sizes.

#### Scenario: Replay the counter through both versions

- GIVEN `examples/python/app_counter.py` and `examples/python/counter_scene.py` at 40 by 6 cells
- WHEN the same script of `+` presses, Tab and button clicks is replayed through each
- THEN every frame is identical and both counts are 2

#### Scenario: Run a stopwatch on a controlled clock

- GIVEN `examples/python/app_stopwatch.py` at 64 by 24 cells with a fake clock
- WHEN the first stopwatch is started and the clock moves 3.25 seconds
- THEN its display reads `00:00:03.25` and the frame matches `stopwatch_running.snap`
