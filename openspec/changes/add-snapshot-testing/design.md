# Design for snapshot testing

## Context

Headless sessions already fix the frame size, start a virtual clock at the Unix
epoch and use the default theme, and `inject_interaction` with
`poll_interaction` routes input exactly as a live terminal does. The binary
`snapshot_attributed` encoding and the SVG export are complete but not
reviewable in a pull request. This change adds a text encoding and the helpers
that store, compare and report it.

## Decisions

### Encode snapshots as sectioned text in the shared runtime

A snapshot is UTF-8 text: a `termite snapshot v1 COLUMNSxROWS` header, a
`-- text` section with one `|`-wrapped line of symbols per row, a `-- styles`
section with one style letter per column, and a `-- legend` that maps each
letter to `fg=`, `bg=`, ordered flags and an optional `underline-color=`.
Wrapping rows in `|` keeps trailing spaces safe from editors. A wide glyph is
written once and its continuation adds nothing to the text row, so rows align in
a monospace font, while the style row still has one letter per column. Control
characters become Control Pictures so a row never breaks.

Letters are assigned in order of first appearance in row-major order, which
makes the encoding a pure function of the frame. After `A`–`Z`, `a`–`z` and
`0`–`9`, letters continue through single-column Latin Extended letters and the
Private Use Areas, so large gradients still encode.

The encoder lives in Rust (`Frame::snapshot_text`) and every binding reads it
through the `snapshot_text` document operation. One implementation is what
makes the files byte-identical across languages; bindings never re-encode.

### Compare resolved styles and report cells

`compare_snapshots` decodes both texts and compares each cell's symbol and
legend text, not its letter, so renumbering alone is not a change. The diff
lists changed rows with `-` and `+` lines (or one context line when only styles
changed), a caret under each changed column, and runs of style changes as
`old -> new`. Size changes and undecodable files are reported, the latter with
a line diff. `snapshot_report` renders both grids in their colors with
differing cells outlined. The `snapshot_diff` operation returns both, so the
Python and Go helpers print and write exactly what Rust does.

### Store review files next to the snapshot and gate recording on CI

`Snapshots::check` writes `NAME.snap` (and `NAME.svg` when enabled). A mismatch
leaves the stored file untouched and writes `NAME.snap.new` and
`NAME.diff.html`; a passing check removes them. `TERMITE_UPDATE_SNAPSHOTS`
selects `always`, `new` or `never`. When it is unset, missing snapshots are
recorded unless `CI` is set, so continuous integration never records a
snapshot nobody reviewed. Names are restricted to ASCII letters, digits, `-`,
`_` and `.` and cannot start with a dot, so files stay in the directory.

The Rust macro defaults to `tests/snapshots` under `CARGO_MANIFEST_DIR`. Python
defaults to `snapshots` next to the calling test file, and Go to
`testdata/snapshots`, following each ecosystem's conventions. There are no new
dependencies and no cargo feature: the encoder is needed by the protocol, and
the helpers are small.

### Drive input one routed step at a time

`Pilot` owns a headless session and dereferences to it. Each method injects one
normalized input and routes it with a single `poll_interaction`, returning the
routed input so a test can pass actions to the app's own update function.
Clicks press and release the left button at the middle of the node's visible
clip, and `click(selector)` uses the first match in tree order. Apps whose step
function polls input keep calling `inject_interaction` themselves.

## Verification

- Native tests cover the encoding, match, mismatch diffs and report files,
  style-only and size changes, undecodable files, update modes, missing
  snapshots, name validation, SVG companions, determinism across sessions and
  clocks, the document operations, the macro and the pilot.
- The `snapshot-text` replay fixture checks both operations across the six
  APIs.
- The tutorial and calculator tests use the helpers. The Python suite matches
  the Rust tutorial and greeting snapshots byte for byte, and the Go suite
  matches the greeting snapshot.
