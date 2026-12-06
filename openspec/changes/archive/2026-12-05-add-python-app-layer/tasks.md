## 1. Application core

- [x] 1.1 Add `Widget`, `Screen`, `ModalScreen`, composition with context-manager containers, and selector queries. [_widget.py](../../../../bindings/python/termite_tui/app/_widget.py)
- [x] 1.2 Add `reactive` and `var` with validate, watch, compute, `init` and `recompose`. [_reactive.py](../../../../bindings/python/termite_tui/app/_reactive.py)
- [x] 1.3 Add `Message`, `@on` with selectors and attribute selectors, and handler naming. [_message.py](../../../../bindings/python/termite_tui/app/_message.py)
- [x] 1.4 Add the `EventDriver` abstraction with terminal, headless and manual drivers. [_driver.py](../../../../bindings/python/termite_tui/app/_driver.py)
- [x] 1.5 Add `App`: mounting, keyed rendering with minimal `update` batches, the flush loop, message draining, bindings and actions, screens, timers, notifications, `run()` and `exit()`. [_app.py](../../../../bindings/python/termite_tui/app/_app.py)
- [x] 1.6 Combine `CSS`, `CSS_PATH` and `DEFAULT_CSS`, rewrite Python type selectors, locate diagnostics, reload watched files and register default color tokens. [_css.py](../../../../bindings/python/termite_tui/app/_css.py)
- [x] 1.7 Add the command palette on the runtime's command query operations. [_palette.py](../../../../bindings/python/termite_tui/app/_palette.py)

## 2. Widgets

- [x] 2.1 Text and controls: `Label`, `Static`, `Button`, `Input`, `TextArea`, `Checkbox`, `Switch`, `RadioSet`, `Select`, `ListView`, with their messages.
- [x] 2.2 Data and chrome: `DataTable`, `Tree`, `Markdown`, `Log`, `ProgressBar`, `Sparkline`, `Digits`, `Rule`, `Placeholder`, `LoadingIndicator`, `Header`, `Footer`.
- [x] 2.3 Charts: `Chart` (with interaction messages and appends), `BarChart`, `Histogram`, `Heatmap`, `BigText`.
- [x] 2.4 Containers: `Container`, `Vertical`, `Horizontal`, `Grid`, `VerticalScroll`, `ScrollView`, `HorizontalScroll`, `Center`, `Middle`, `Split`, `Tabs`, `TabbedContent` and `TabPane`.

## 3. Packaging and examples

- [x] 3.1 Ship `termite_tui.app`, `termite_tui.widgets` and `py.typed` in the wheel and check them from the installed wheel. [verify_python_wheel.sh](../../../../tests/verify_python_wheel.sh)
- [x] 3.2 Add `mypy.ini` (`--strict`) and run it in `verify-snapshot-bindings.sh` and the CI consumers job.
- [x] 3.3 Add `examples/python/app_counter.py` and port `todo.py` to `examples/python/app_todo.py`.

## 4. Verification

- [x] 4.1 Composition, scene JSON, selectors, stylesheets, reload and mounting tests. [test_app_compose.py](../../../../tests/python/test_app_compose.py)
- [x] 4.2 Reactive tests, including the operation log proof of one keyed update and recomposition keys. [test_app_reactive.py](../../../../tests/python/test_app_reactive.py)
- [x] 4.3 Message dispatch, bubbling, selectors, `stop()` and `prevent_default()`. [test_app_messages.py](../../../../tests/python/test_app_messages.py)
- [x] 4.4 Bindings, actions, the command palette, screens, modals, timers, notifications and headless `run()`. [test_app_screens.py](../../../../tests/python/test_app_screens.py)
- [x] 4.5 Counter and to-do snapshots; the to-do port matches `todo.py` frame for frame and the Rust tutorial snapshots. [test_app_snapshots.py](../../../../tests/python/test_app_snapshots.py)
- [x] 4.6 PTY check of `app_counter.py` (`+`, `+`, `q`) in CI on Linux and macOS. [verify_transport.py](../../../../tests/verify_transport.py)

## 5. Documentation

- [x] 5.1 Add the Python application guide. [python-apps.md](../../../../docs/python-apps.md)
- [x] 5.2 Update the support matrix, the install guide, the README and the changelog.
