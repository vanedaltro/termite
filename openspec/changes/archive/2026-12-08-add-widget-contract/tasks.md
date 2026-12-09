## 1. Rust contract

- [x] 1.1 Add `termite::widget_api` with `CONTRACT_VERSION`, `CustomWidget`, `Measure`, `WidgetInput`, `EventContext`, `EventResult`, `RenderContext`, `PartStyles`, `Accessibility`, `Role` and the stability policy. [Module](../../../../crates/termite/src/widget_api/mod.rs)
- [x] 1.2 Draw widgets in immediate frames, clipped to their area: `Frame::render_custom`, `render_custom_with`, `Frame::theme`, `render`, `dispatch` and `dispatch_input`. [Module](../../../../crates/termite/src/widget_api/mod.rs)
- [x] 1.3 Mount widgets in the retained tree: `WidgetHandle`, `Node::custom_widget`, the `Kind::Custom` node, measuring, painting through the cell-buffer path, validation of type names. [Node](../../../../crates/termite/src/widget_api/node.rs) · [Render](../../../../crates/termite/src/render.rs) · [View](../../../../crates/termite/src/view.rs)
- [x] 1.4 Route focus, keys, pointer reports and pastes to custom widgets, notify focus changes, repaint consumed input and queue `custom_message` outcomes. [Node](../../../../crates/termite/src/widget_api/node.rs) · [Routing](../../../../crates/termite/src/routing.rs)
- [x] 1.5 Match type names and state classes in selectors and resolve `.<type>--<part>` parts as declared patches. [Stylesheet](../../../../crates/termite/src/stylesheet.rs)
- [x] 1.6 Add `widget_api::testing` (`assert_modes_match`, `retained_frame`, `immediate_frame`, `render_buffer`). [Testing](../../../../crates/termite/src/widget_api/testing.rs)

## 2. Scene protocol and language layers

- [x] 2.1 Add the scene `custom` node (`widget`, `columns`, `rows`, `commands`, `can_focus`, `accessibility`), `Node::custom_drawing`, the `custom` component kind and `custom_event` outcomes. [Document](../../../../crates/termite/src/document.rs)
- [x] 2.2 Add the custom widget replay fixture and register it. [Fixture](../../../../tests/fixtures/custom-widgets.ndjson) · [Registry](../../../../tests/verify_workspace.py)
- [x] 2.3 Add Python `CustomWidget`, `Canvas`, `CustomEvent` and `encode_color`, typed for `mypy --strict`. [Python](../../../../bindings/python/termite_tui/widgets/_custom.py)
- [x] 2.4 Add Go `ui.CustomWidget`, `Canvas`, `CustomPainter`, `CustomEvent`, `CustomInput` and `RGB`. [Go](../../../../bindings/go/tui/ui/custom.go)

## 3. Template and example widgets

- [x] 3.1 Add the cargo-generate template with a sample widget, both-mode snapshot tests and shipped snapshots, a demo, a README and a CI workflow. [Template](../../../../templates/termite-widget)
- [x] 3.2 Add `tests/verify_widget_template.py`, `just widgets` and the `widget-template` CI job that instantiate the template out of tree and run its checks with `CI=true`. [Verifier](../../../../tests/verify_widget_template.py) · [Workflow](../../../../.github/workflows/foundation.yml)
- [x] 3.3 Add `termite-widget-knob` with the `knob_mixer` example, unit tests and both-mode tests with a snapshot. [Crate](../../../../crates/widgets/termite-widget-knob)
- [x] 3.4 Add `termite-widget-gantt` with the `gantt_plan` example, unit tests and both-mode tests with a snapshot. [Crate](../../../../crates/widgets/termite-widget-gantt)

## 4. Verification

- [x] 4.1 Native contract tests: both modes, stylesheet parts against `PartStyles`, focus, keys, pointer presses, messages, selectors and state classes, sizing, handle updates, dispatch, clipping, invalid names, a minimal widget and scene events. [Tests](../../../../crates/termite/tests/widget_contract.rs)
- [x] 4.2 Python and Go layer tests. [Python](../../../../tests/python/test_app_custom_widgets.py) · [Go](../../../../bindings/go/tui/ui/custom_test.go)
- [x] 4.3 Prove the new tests fail without the change (routing, selector matching, part resolution, focus notification and the template's missing snapshots), then restore it.
- [x] 4.4 Existing fixtures replay unchanged and existing snapshots are unchanged.

## 5. Documentation

- [x] 5.1 Add `docs/writing-widgets.md` and the website guide entry. [Guide](../../../../docs/writing-widgets.md)
- [x] 5.2 Document the `custom` node and outcomes in the protocol, and mention custom widgets in the Python, Go and immediate-mode guides. [Protocol](../../../../docs/dashboard-protocol.md#custom-widgets)
- [x] 5.3 Update the README, the support matrix, the changelog and the roadmap's Milestone 9.
