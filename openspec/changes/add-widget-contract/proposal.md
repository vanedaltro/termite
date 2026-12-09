# Add a third-party widget contract and template

## Why

Milestone 9's second half opens Termite to widgets written outside the
repository. Rust immediate mode is merged, so Rust now has two ways to draw
(immediate frames and retained views), but a widget author has no stable
API to target either, no way to write one widget that works in both, and
no project skeleton. Python, Go and C applications can only compose the
built-in node kinds: they can draw with drawing commands, but a drawing
node takes no focus and reports no input, so nothing interactive can be
published from those languages.

## What Changes

- Add the `termite::widget_api` module, a semver-stable contract with its
  own version (`CONTRACT_VERSION` 1) and a documented stability policy:
  - `CustomWidget`: `type_name` and `render` (required), and defaulted
    `measure` (`Measure` with a minimum and preferred size), `focusable`,
    `handle_event` (`WidgetInput` keys, pointer reports, pastes and focus
    changes, returning `EventResult` and emitting messages through
    `EventContext`), `parts`, `classes` (state classes) and
    `accessibility` (placeholder `Accessibility` with a `Role`).
  - `RenderContext` with the theme, focus, hover and `part(name)` style
    patches; `PartStyles` for immediate frames.
  - Immediate mode: `Frame::render_custom`, `render_custom_with`,
    `widget_api::render`, `dispatch` and `dispatch_input`.
  - Retained mode: `WidgetHandle` (shared state through `read` and
    `update` closures) and `Node::custom_widget`. The session lays the
    widget out at its preferred size, puts it in the Tab order when it is
    focusable, focuses it on a left press, routes keys, pointer reports,
    pastes and focus changes to it, repaints it after a consumed input,
    lets ignored input continue, and queues its messages as
    `custom_message` widget outcomes. Its type name works as a type
    selector, its state classes as classes, and its parts resolve as
    `.<type>--<part>` children. `Session::custom_accessibility` reports the
    metadata.
  - `widget_api::testing`: draw a widget in both modes and require
    identical cells, for snapshot tests.
- Add the scene protocol's `custom` node (ABI 1.NEXT): a type name, a
  natural size, drawing commands, `can_focus` and optional accessibility
  metadata. The runtime focuses and routes input to it and queues each
  input as a `custom_event` outcome for the application, which redraws by
  submitting new commands. Rust builds it with `Node::custom_drawing`.
  Python gains `termite_tui.widgets.CustomWidget` with `render(canvas)`
  and `on_event`, and Go gains `ui.NewCustomWidget` with a
  `CustomPainter`.
- Add `templates/termite-widget`, a cargo-generate template (manifest,
  sample widget, both-mode snapshot tests, demo, README, CI workflow) and
  the naming convention `termite-widget-<name>`, plus
  `tests/verify_widget_template.py`, `just widgets` and a CI job that
  instantiate it out of tree and run its checks.
- Add two example community widgets as unpublished workspace crates,
  `crates/widgets/termite-widget-knob` (a rotary gauge) and
  `crates/widgets/termite-widget-gantt` (a timeline), each with an example
  drawn in immediate and retained mode with identical frames.
- Add `docs/writing-widgets.md`, the protocol section, and mentions in the
  README, the website guides, the Python, Go and immediate-mode guides,
  the support matrix, the changelog and the roadmap.

Existing fixtures replay unchanged, existing snapshots and screenshots are
unchanged, and the C ABI number is not bumped here (the integrator assigns
ABI 1.NEXT).

## Capabilities

### New Capabilities

- `widget-contract`: the Rust widget contract in both rendering modes, its
  stability policy, scene-protocol custom widgets and their language
  wrappers, the template and the example widgets.

### Modified Capabilities

None. The contract adds a node kind and outcomes without changing any
existing requirement.

## Impact

- Rust: new public module `termite::widget_api`, `Node::custom_widget`,
  `Node::custom_drawing`, `Node::with_accessibility`, `Frame::theme`,
  `Frame::render_custom`, `Session::custom_accessibility`, the
  `custom_event` and `custom_message` variants of `WidgetOutcome`, and
  the `custom` component kind. No behavior change for existing nodes.
- Scene protocol: the `custom` node kind and two widget outcomes.
- Python: `CustomWidget`, `Canvas`, `CustomEvent` and `encode_color` in
  `termite_tui.widgets`. Go: `ui.CustomWidget`, `ui.Canvas`,
  `ui.CustomEvent`, `ui.CustomInput`, `ui.CustomPainter` and `ui.RGB`.
- Workspace: two new `publish = false` member crates; `templates/` is not
  a workspace member.
