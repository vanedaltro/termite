## 1. Package ui

- [x] 1.1 Add the shared node state, optional hooks, `Composer` and `Widget` with ids, classes, type-name classes, queries, dynamic mounting and refresh. [dom.go](../../../../bindings/go/tui/ui/dom.go), [widget.go](../../../../bindings/go/tui/ui/widget.go), [compose.go](../../../../bindings/go/tui/ui/compose.go)
- [x] 1.2 Add selectors and the stylesheet type-selector rewrite. [selector.go](../../../../bindings/go/tui/ui/selector.go)
- [x] 1.3 Add `Reactive[T]` with watchers, validation, computed values and the recompose, repaint, init and always-update options. [reactive.go](../../../../bindings/go/tui/ui/reactive.go)
- [x] 1.4 Add typed messages, `On` handlers with selectors, bubbling, `Stop` and `PreventDefault`. [message.go](../../../../bindings/go/tui/ui/message.go)
- [x] 1.5 Add `App` and `Run`: start-up, the loop, the flush with keyed updates and screen resubmission, focus, notifications, `Do`, `DoWait`, `Exit` and `Fail`. [app.go](../../../../bindings/go/tui/ui/app.go)
- [x] 1.6 Add screens and modals, `PushScreenWait`, bindings, action strings, built-in actions and the command palette. [screen.go](../../../../bindings/go/tui/ui/screen.go), [actions.go](../../../../bindings/go/tui/ui/actions.go), [palette.go](../../../../bindings/go/tui/ui/palette.go)
- [x] 1.7 Add session-clock timers and goroutine workers with cancellation. [timer.go](../../../../bindings/go/tui/ui/timer.go), [worker.go](../../../../bindings/go/tui/ui/worker.go)
- [x] 1.8 Add the widgets: controls, data and document widgets, containers, tabs, split and charts. [widgets_controls.go](../../../../bindings/go/tui/ui/widgets_controls.go), [widgets_data.go](../../../../bindings/go/tui/ui/widgets_data.go), [widgets_layout.go](../../../../bindings/go/tui/ui/widgets_layout.go)

## 2. Test pilot and examples

- [x] 2.1 Add the synchronous headless `ui.Pilot`, `tuitest.RunTest` and the shared-script helpers `LoadScript`, `ScriptFrames` and `AssertFrames`. [pilot.go](../../../../bindings/go/tui/ui/pilot.go), [app.go](../../../../bindings/go/tui/tuitest/app.go), [script.go](../../../../bindings/go/tui/tuitest/script.go)
- [x] 2.2 Port the Python counter, to-do and stopwatch apps. [ui_counter](../../../../bindings/go/examples/ui_counter/main.go), [ui_todo](../../../../bindings/go/examples/ui_todo/main.go), [ui_stopwatch](../../../../bindings/go/examples/ui_stopwatch/main.go)
- [x] 2.3 Add the parity scripts and the Python test that records their frames. [tests/parity](../../../../tests/parity/todo.json), [test_app_parity.py](../../../../tests/python/test_app_parity.py)

## 3. Verification

- [x] 3.1 Reactive tests mirroring `test_app_reactive.py`: watchers, validation and computed values; one keyed `update` operation and nothing on an idle pass; recompose keeping keys with one `submit`; remounting an assigned control that keeps focus. [reactive_test.go](../../../../bindings/go/tui/ui/reactive_test.go)
- [x] 3.2 Message, selector, key, stylesheet-rewrite and action-parsing tests. [messages_test.go](../../../../bindings/go/tui/ui/messages_test.go)
- [x] 3.3 Screen, modal, `PushScreenWait`, binding and action tests. [screens_test.go](../../../../bindings/go/tui/ui/screens_test.go)
- [x] 3.4 Timer, worker, `Run`, cancellation and goroutine-leak tests. [runtime_test.go](../../../../bindings/go/tui/ui/runtime_test.go)
- [x] 3.5 Widget outcome and rendering tests against the runtime. [widgets_test.go](../../../../bindings/go/tui/ui/widgets_test.go)
- [x] 3.6 The three ports draw every Python frame of their scripts and match the Python and Rust snapshot files. [ui_counter test](../../../../bindings/go/examples/ui_counter/main_test.go), [ui_todo test](../../../../bindings/go/examples/ui_todo/main_test.go), [ui_stopwatch test](../../../../bindings/go/examples/ui_stopwatch/main_test.go)
- [x] 3.7 Show that the tests catch regressions: forcing resubmission instead of keyed updates, skipping the type-selector rewrite, stopping bubbling, not cancelling an unmounted owner's workers and not transferring keys on recompose each fail the matching tests.
- [x] 3.8 Drive the `ui` counter in a PTY (`verify_transport.py --go-ui-app`) on Linux and macOS; build, vet, test and run the examples headless on Windows; `go vet ./...` and `go test -race ./...` run in `verify-snapshot-bindings.sh`. [foundation.yml](../../../../.github/workflows/foundation.yml)

## 4. Documentation

- [x] 4.1 Rewrite `docs/go.md` around the component layer and keep the `tui` reference.
- [x] 4.2 Update the support matrix, README, CHANGELOG [Unreleased] and the roadmap.
