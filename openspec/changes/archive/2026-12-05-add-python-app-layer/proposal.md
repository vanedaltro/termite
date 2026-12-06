# Add an idiomatic Python application layer

## Why

Most people who evaluate Termite compare it with Textual from Python.
Today a Python program drives Termite by hand: it builds scene JSON with
integer keys, polls `poll_interaction` and `poll_widget`, maps action
numbers back to meaning and resubmits the scene after each change
(`examples/python/todo.py`). Milestone 8 of the roadmap asks for a Python
layer that feels like Textual: widget classes composed in `compose()`,
string ids and classes, reactive attributes, typed messages with `@on`
handlers, screens, bindings and a `run()` that owns the loop, with the
low-level `Session` API unchanged underneath.

This change delivers the synchronous half of that layer. The asyncio
driver, `@work`, `run_test()` and `await push_screen_wait()` follow in a
second stage and plug into the event-source abstraction added here.

## What Changes

- Add `termite_tui.app`: `App`, `Screen`, `ModalScreen`, `Widget`,
  `ComposeResult`, `reactive`, `var`, `on`, `Message`, `Binding`, `Timer`,
  the lifecycle messages `Key`, `Resize`, `Focus` and `Blur`, and the
  `EventDriver` abstraction with terminal, headless and manual drivers.
- Add `termite_tui.widgets`, mapping each widget onto an existing
  scene-protocol node kind: `Label`/`Static`, `Button`, `Input`,
  `TextArea`/`Editor`, `Checkbox`, `Switch`, `RadioSet`, `Select`,
  `ListView`, `DataTable`, `Tree`, `Markdown`, `Log`, `ProgressBar`,
  `Sparkline`, `Chart`, `BarChart`, `Histogram`, `Heatmap`, `BigText`,
  `Digits`, `Rule`, `Placeholder`, `LoadingIndicator`, `Tabs`,
  `TabbedContent`/`TabPane`, `Header`, `Footer`, `Split` and the containers
  `Container`, `Vertical`, `Horizontal`, `Grid`, `VerticalScroll`,
  `ScrollView`, `HorizontalScroll`, `Center` and `Middle`.
- Render reactive changes minimally: a widget's changed text, border title,
  border subtitle or tooltip reaches the runtime as one keyed `update`
  batch; other changes resubmit the keyed scene once per loop step; logs,
  big text, digits, chart appends and tab switches use their dedicated
  operations.
- Stylesheets from `CSS`, `CSS_PATH` (optionally reloaded while running)
  and per-class `DEFAULT_CSS`, with type selectors that name Python widget
  classes rewritten onto stylesheet classes; default color tokens so
  `$accent` works without a theme.
- Typed messages for every widget outcome, bubbling from the widget through
  its containers to the screen and the app, matched by `@on(Type,
  selector)` and `on_<widget>_<message>` handlers, with `stop()` and
  `prevent_default()`.
- `BINDINGS` and `action_*` methods registered with `register_binding`,
  shown in the `Footer`, and listed in a command palette built on
  `begin_command_query`, `publish_commands` and `invoke_command`.
- Screens and modals on the runtime's screen stack with result callbacks,
  session-clock timers (`set_interval`, `set_timer`), `call_later`,
  `notify()`, `exit(result)` and `App.run(headless=False, size=None)`.
- A headless test harness (`App.headless()` yielding an `AppPilot`), a
  `py.typed` marker, `mypy --strict` in CI, the `app_counter.py` and
  `app_todo.py` examples, and a PTY check of the counter.

No runtime, protocol, C ABI, reply, fixture or existing frame changes. The
`Session`, `Pilot` and snapshot APIs keep their behavior; a few of their
signatures gain type annotations.

## Capabilities

### New Capabilities

- **python-app-layer** The idiomatic Python application layer.

## Impact

- New: `bindings/python/termite_tui/app/`, `bindings/python/termite_tui/widgets/`,
  `bindings/python/termite_tui/py.typed`, `bindings/python/mypy.ini`,
  `examples/python/app_counter.py`, `examples/python/app_todo.py`,
  `tests/python/test_app_*.py`, `tests/python/snapshots/app_counter_*.snap`,
  `docs/python-apps.md`.
- Changed: `bindings/python/pyproject.toml` (packages, `py.typed`),
  `bindings/python/termite_tui/__init__.py` and `testing.py` (annotations
  only), `tests/verify-snapshot-bindings.sh`, `tests/verify_python_wheel.sh`,
  `tests/verify_transport.py` (`--python-app`), the CI consumers job,
  `README.md`, `CHANGELOG.md`, `docs/support-matrix.md`, `docs/install.md`.
