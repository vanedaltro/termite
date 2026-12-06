## 1. Apps and widget

- [x] 1.1 Add `MarkdownViewer` over the `markdown_viewer` node. [_data.py](../../../../bindings/python/termite_tui/widgets/_data.py)
- [x] 1.2 Add the stopwatch app. [app_stopwatch.py](../../../../examples/python/app_stopwatch.py)
- [x] 1.3 Add the Markdown browser with its async loading worker. [app_markdown_browser.py](../../../../examples/python/app_markdown_browser.py)
- [x] 1.4 Add the hand-written scene-protocol counter. [counter_scene.py](../../../../examples/python/counter_scene.py)
- [x] 1.5 Make `toggle_dark` treat an unnamed theme as dark. [_app.py](../../../../bindings/python/termite_tui/app/_app.py)

## 2. Verification

- [x] 2.1 Compare the counter and the to-do list with their scene-protocol versions frame by frame. [test_app_snapshots.py](../../../../tests/python/test_app_snapshots.py)
- [x] 2.2 Snapshot the stopwatch at 64 by 24 cells on a controlled clock and the Markdown browser at 90 by 18 cells.
- [x] 2.3 Run `mypy --strict` over the new apps. [mypy.ini](../../../../bindings/python/mypy.ini)

## 3. Documentation

- [x] 3.1 Describe the apps and compare line counts with Textual 8.2.8's examples. [python-apps.md](../../../../docs/python-apps.md#example-apps)
- [x] 3.2 Use only the application layer in the website's Python quick start and tutorial. [start.html](../../../../site/pages/start.html) · [tutorial.html](../../../../site/pages/tutorial.html)
- [x] 3.3 Mark Milestone 8 delivered in the roadmap. [roadmap.md](../../../roadmap.md)
