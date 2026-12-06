## 1. Package tui

- [x] 1.1 Add `Open` and the functional options, default tokens and the base stylesheet. [options.go](../../../../bindings/go/tui/options.go)
- [x] 1.2 Add the declarative node builder, key allocation by id and position, and `tui.JSON`. [node.go](../../../../bindings/go/tui/node.go)
- [x] 1.3 Add the typed events and their translation from routed input, widget outcomes, posted messages and runtime results. [events.go](../../../../bindings/go/tui/events.go)
- [x] 1.4 Add `App`: `Run` with context cancellation, the loop-owned request queue, `Post`, `Wake`, `Quit`, `Step`, `Close`, and the keyed update helpers. [app.go](../../../../bindings/go/tui/app.go)

## 2. Test helpers and examples

- [x] 2.1 Add `tuitest.Pilot` and `tuitest.AssertSnapshot` on `termitetest`. [pilot.go](../../../../bindings/go/tui/tuitest/pilot.go)
- [x] 2.2 Add the `app_counter` example mirroring `examples/python/app_counter.py`. [main.go](../../../../bindings/go/examples/app_counter/main.go)
- [x] 2.3 Add the goroutine-driven `live_chart` example. [main.go](../../../../bindings/go/examples/live_chart/main.go)

## 3. Verification

- [x] 3.1 Builder, key parsing and option tests. [node_test.go](../../../../bindings/go/tui/node_test.go)
- [x] 3.2 Event channel, cancellation without goroutine leaks, `Close` during `Run`, posting from many goroutines, cross-goroutine updates waking the loop, and chart appends. [app_test.go](../../../../bindings/go/tui/app_test.go)
- [x] 3.3 The counter's frames match the Python counter snapshots; the live chart receives every posted sample. [app_counter test](../../../../bindings/go/examples/app_counter/main_test.go), [live_chart test](../../../../bindings/go/examples/live_chart/main_test.go)
- [x] 3.4 Run `go vet ./...` and `go test -race ./...` in `verify-snapshot-bindings.sh`; drive the Go counter in a PTY (`verify_transport.py --go-app`) on Linux and macOS; build, test and run the examples headless on Windows.

## 4. Documentation

- [x] 4.1 Write `docs/go.md` and link it from the README, `docs/async.md` and the support matrix.
- [x] 4.2 Add the CHANGELOG entry under [Unreleased].
