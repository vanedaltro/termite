## 1. Snapshot format and comparison

- [x] 1.1 Encode a frame as version 1 snapshot text with `Frame::snapshot_text`, assigning style letters by first appearance and keeping wide glyphs aligned. [Format](../../../../crates/termite/src/testing/format.rs)
- [x] 1.2 Decode snapshots, compare resolved cells, and render a text diff with row carets and style changes plus a side-by-side HTML report. [Diff and report](../../../../crates/termite/src/testing/diff.rs)
- [x] 1.3 Add the read-only `snapshot_text` and `snapshot_diff` document operations (ABI 1.127) and a replay fixture. [Replay](../../../../tests/fixtures/snapshot-text.ndjson)

## 2. Rust helpers

- [x] 2.1 Add `Snapshots`, `UpdateMode`, `SnapshotSource` and `assert_snapshot!`, writing `.snap.new` and `.diff.html` on mismatch and cleaning them up on a pass. [Module](../../../../crates/termite/src/testing/mod.rs)
- [x] 2.2 Add `Pilot` for key presses, typing, paste, selector, key and cell clicks, resize and clock advances. [Pilot](../../../../crates/termite/src/testing/pilot.rs)
- [x] 2.3 Test match, mismatch output and report files, style and size changes, update modes, missing snapshots, names, SVG companions, determinism, the protocol, the macro and the pilot. [Native tests](../../../../crates/termite/tests/snapshot_testing.rs)

## 3. Bindings

- [x] 3.1 Add `termite_tui.testing` with `assert_snapshot`, `check_snapshot`, update modes and a `Pilot`, with no dependencies. [Python](../../../../bindings/python/termite_tui/testing.py)
- [x] 3.2 Add the `termitetest` Go package with `AssertSnapshot` and `Check`. [Go](../../../../bindings/go/termitetest/snapshot.go)
- [x] 3.3 Prove byte-identical files: the Python suite matches the Rust tutorial and greeting snapshots, and the Go suite matches the greeting snapshot. [Python tests](../../../../tests/python/test_snapshots.py) · [Go tests](../../../../bindings/go/termitetest/snapshot_test.go)
- [x] 3.4 Run the Python and Go snapshot tests in CI and with `just snapshot-bindings`. [Script](../../../../tests/verify-snapshot-bindings.sh)

## 4. Dogfooding and documentation

- [x] 4.1 Convert the tutorial tests to snapshot tests and add pilot-driven calculator snapshot tests. [Tutorial](../../../../crates/termite/examples/tutorial_4.rs) · [Calculator](../../../../crates/termite/examples/calculator.rs)
- [x] 4.2 Write the testing guide and publish it on the website, and update the protocol documents, support matrix, README, Python README, tutorial page and changelog. [Guide](../../../../docs/testing.md)
- [x] 4.3 Assign the ABI minor version (1.127) and archive this change.
