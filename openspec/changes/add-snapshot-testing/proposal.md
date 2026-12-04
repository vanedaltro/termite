# Add snapshot testing for Termite apps

## Why

Termite apps can already be driven headless, but their tests read cells by hand
and assert on substrings, as the tutorial does. A changed color, border or
attribute goes unnoticed, and a failure prints a wall of symbols. Textual and
Ratatui users expect snapshot tests: store the whole frame once, compare it on
every run, and review a readable diff when it changes. Because every binding
reaches the same runtime, Termite can make the snapshot files identical in
every language.

## What Changes

- Add a stable, reviewable snapshot text encoding of a frame (symbols, a style
  letter per cell and a legend of colors and attributes), exposed as
  `Frame::snapshot_text` and the read-only `snapshot_text` document operation
  (ABI 1.NEXT).
- Add the read-only `snapshot_diff` document operation (ABI 1.NEXT) and the
  Rust `compare_snapshots` and `snapshot_report` functions: a cell diff with
  row carets and named style changes, and a self-contained side-by-side HTML
  report with differing cells outlined.
- Add `termite::testing` with `assert_snapshot!`, `Snapshots` (directory, SVG
  companion, update mode) and `UpdateMode` driven by `TERMITE_UPDATE_SNAPSHOTS`
  and `CI`. Mismatches write `NAME.snap.new` and `NAME.diff.html` for review.
- Add `Pilot`, a headless input driver that presses keys, types, pastes, clicks
  selectors, keys or cells, resizes and advances the virtual clock.
- Add `termite_tui.testing` for Python (pytest-friendly, no dependencies) and a
  `termitetest` Go package with the same files, update modes and diffs.
- Convert the tutorial and calculator example tests to snapshot tests, test the
  Python tutorial app against the Rust snapshots, and run the Python and Go
  snapshot tests in CI.
- Document the feature in a testing guide, the protocol and support matrix,
  the README, the changelog and the website.

No existing reply, fixture or frame changes. The new operations are additive.

## Capabilities

### Modified Capabilities

- **developer-tools** Add snapshot assertions with readable diffs and update
  modes, a stable cross-language snapshot format, and a scripted input pilot.

## Impact

- New module `crates/termite/src/testing/` and two document operations in
  `crates/termite/src/document.rs`. No new dependencies.
- New `bindings/python/termite_tui/testing.py` and `bindings/go/termitetest/`.
- The C ABI minor version must be bumped by the integrator (ABI 1.NEXT).
