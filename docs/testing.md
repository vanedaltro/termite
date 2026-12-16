# Testing your app

A headless session behaves like a live terminal without one: you inject input,
the runtime routes it, and you read the frame it paints. Termite builds two
helpers on that. Snapshot assertions compare the whole frame with a stored
file and show a readable cell diff when it changes. A pilot drives the session
the way a person would: it presses keys, types text, clicks nodes and advances
the clock.

Both are available in Rust (`termite::testing`), Python
(`termite_tui.testing`) and Go (`termitetest`). They need no extra
dependencies or test frameworks. The snapshot text comes from one encoder in
the shared runtime, so the same scene produces byte-identical snapshot files
in every language.

## A first snapshot test

In Rust, call `assert_snapshot!` with a session, a pilot or a frame and a
name. The snapshot lives in `tests/snapshots/NAME.snap` next to the crate's
`Cargo.toml`. The [tutorial](../crates/termite/examples/tutorial_4.rs) tests
the finished to-do list like this:

```rust
#[test]
fn the_scripted_session_ticks_off_two_tasks() -> Result<(), Error> {
    let (mut session, mut app) = start()?;
    replay(&mut session, &mut app, script())?;
    assert_eq!(session.focused_key(), Some(app.field));
    assert_snapshot!(session, "tutorial_4_scripted");
    session.close()
}
```

The first run records `tests/snapshots/tutorial_4_scripted.snap`. Review it and
commit it. Later runs compare the frame with the file and fail when a cell's
symbol, colors or text attributes change.

In Python, `assert_snapshot` works under pytest or in a plain script and raises
`SnapshotMismatch`, a subclass of `AssertionError`. Snapshots go in a
`snapshots` directory next to the calling test file:

```python
from termite_tui.testing import SessionPilot, assert_snapshot

def test_greeting():
    with SessionPilot(columns=20, rows=3) as pilot:
        pilot.call("submit", root={"kind": "label", "key": 1, "text": "Hello"})
        assert_snapshot(pilot, "greeting")
```

In Go, `termitetest.AssertSnapshot(t, session, "greeting")` stores snapshots
in `testdata/snapshots` and fails the test with the same diff.

Pass a directory to keep snapshots elsewhere: `Snapshots::new(dir)` in Rust,
`directory=` in Python and `termitetest.Options{Dir: dir}` in Go.

## When a snapshot changes

A mismatch fails the test with a cell diff. Changed rows show the expected and
actual text, a caret under each differing column, and any style change with
its old and new colors and attributes:

```text
snapshot `status_label` does not match crates/termite/tests/snapshots/status_label.snap
2 cells differ in 1 row
@@ row 0 @@
  |ok  |
   ^^
  style at columns 0-1: fg=#ff0000 bg=default -> fg=white bg=default
actual frame: crates/termite/tests/snapshots/status_label.snap.new
side-by-side report: crates/termite/tests/snapshots/status_label.diff.html
run with TERMITE_UPDATE_SNAPSHOTS=1 to accept the new frame
```

The stored snapshot is left alone. The new frame is written next to it as
`NAME.snap.new`, and `NAME.diff.html` shows the expected and actual frames
side by side in their colors with each differing cell outlined. A later
passing run deletes both files, and the repository's `.gitignore` excludes
them.

To accept the new frames, rerun the tests with `TERMITE_UPDATE_SNAPSHOTS=1`
(`just snapshots-update` does this for the Rust tests) and review the changed
`.snap` files in your diff.

| `TERMITE_UPDATE_SNAPSHOTS` | Missing snapshot | Different snapshot |
| --- | --- | --- |
| `1`, `true`, `yes` or `always` | Recorded | Replaced |
| `new` | Recorded | Fails |
| `0`, `false`, `no` or `never` | Fails | Fails |
| Unset or `auto` | Recorded, or fails when `CI` is set | Fails |

So a continuous integration run never records a snapshot that nobody
reviewed. Tests can also pin a mode: `Snapshots::new(dir).update(UpdateMode::Never)`
in Rust, `update="never"` in Python and `Options{Update: termitetest.Never}`
in Go.

Snapshot names use ASCII letters, digits, `-`, `_` and `.`, and cannot start
with a dot, so a snapshot never leaves its directory.

## The snapshot format

A snapshot is plain UTF-8 text that reviews well in a diff:

```text
termite snapshot v1 8x3
-- text
|Hi      |
|there   |
|        |
-- styles
|AABBBBBB|
|CCCCCBBB|
|BBBBBBBB|
-- legend
A fg=#67e8c0 bg=default bold
B fg=default bg=default
C fg=white bg=default
```

- The first line names the format version and the frame size in columns and
  rows.
- `-- text` has one line per row with each cell's symbol. Rows are wrapped in
  `|` so trailing spaces survive editors. A wide glyph is written once, and its
  continuation column adds nothing, so rows line up in a monospace font.
  Control characters appear as their Unicode control pictures.
- `-- styles` has one style letter per column, including continuation columns.
- `-- legend` gives each letter's style: `fg=` and `bg=` colors (`default`;
  `white` and `cyan` for `Color::BrightWhite` and `Color::BrightCyan`;
  `idx(N)` for an indexed color or any other named color, such as `idx(7)`
  for `Color::White`; or `#rrggbb`), then the flags
  `bold`, `dim`, `italic`, `underline`, `double-underline`, `overline`,
  `strike`, `reverse`, `hidden`, `blink` and `rapid-blink` in that order, and
  `underline-color=` when set.

Letters are assigned in order of first appearance, row by row, so the same
frame always gives the same bytes. They run through `A`–`Z`, `a`–`z` and
`0`–`9`, then continue with single-column Latin Extended letters and Private
Use Area characters for frames with more than 62 styles. The diff compares
resolved styles, so a renumbered letter alone never counts as a change.

`RenderedFrame::snapshot_text()` returns this text in Rust. Every binding gets it from
the `snapshot_text` document request, and `snapshot_diff` returns the diff
and the HTML report for two snapshot texts. See the
[document protocol](dashboard-protocol.md#snapshot-testing).

### SVG companions

`Snapshots::new(dir).svg(true)` in Rust, `svg=True` in Python and
`Options{SVG: true}` in Go also store `NAME.svg`, the frame's
[SVG export](transport-protocol.md#inspection-and-authoring), and compare it
like the text snapshot. It is handy for reviewing a change in a browser or a
pull request. The text snapshot remains the precise record.

## Deterministic frames

Headless sessions are deterministic, so snapshots match on every machine:

- The size is fixed when the session opens and only changes with an injected
  resize.
- The clock is virtual. Timers, animations and the header clock only move
  when the test advances it, and wall time starts at the Unix epoch, so a
  header clock shows `00:00:00`. Use `set_wall_time` to show another time.
- The theme is the default theme unless the test sets one, and colors are
  recorded as the frame holds them, independent of the terminal.
- Nothing reads the environment, the time zone or the terminal size.

## Drive the app with a pilot

`Pilot` (Python: `SessionPilot`) wraps a headless session. Each call injects
one normalized input with `inject_interaction` and immediately routes it with
`poll_interaction`, then returns the routed input so the test can pass actions
to the app's own update logic. Python keys use the Textual names of the app
layer: `"enter"`, `"f2"`, `"shift+tab"`, `"ctrl+a"`.

Python's `SessionPilot` was named `Pilot` before 0.6. 0.7 removed the
`termite_tui.testing.Pilot` alias (whose `advance` took milliseconds), the
`shift`, `control` and `alt` keywords of `press` and the `millis` keyword of
`advance`: write `press("shift+tab")` and `advance(0.5)`.

| Rust | Python | Does |
| --- | --- | --- |
| `Pilot::new(columns, rows)` | `SessionPilot(columns=, rows=)` | Opens a headless session with the default theme |
| `press(KeySymbol::Enter)` | `press("enter")` | Presses one key; `press("a", "b")` presses several |
| `press_with(key, modifiers)` | `press("shift+tab")` | Presses a key with modifiers |
| `type_text("Ada")` | `type("Ada")` | Presses each character as a key; a cluster of several characters (an emoji sequence, a letter with combining marks) goes as one `text` input |
| `paste("text")` | `paste("text")` | Sends one bracketed paste |
| `session.inject_interaction(InteractionInput::Text { .. })` | `text("👍🏽")` | Sends committed text that no single key carries |
| `session.inject_interaction(InteractionInput::Compose { .. })` | `compose("update", "かん", caret=1)` | Sends one input-method composition step (`start`, `update`, `commit`, `cancel`); the Python `caret` is a character index |
| `click("#save")` | `click("#save")` | Clicks the middle of the first node matching a selector |
| `click_key(key)`, `click_at(column, row)` | `click_key(key)`, `click_at(column, row)` | Clicks a node or a cell |
| `resize(columns, rows)` | `resize(columns, rows)`, `resize_terminal(columns, rows)` | Resizes the viewport |
| `advance(Duration)` | `advance(seconds)` | Advances the virtual clock |
| `screen_text()` | `screen_text()` | Returns the symbols without styles |

One `advance` longer than several periods of an interval delivers one tick,
not one per period: repeating timers coalesce missed ticks by default (the
`coalesce` policy delivers one overdue tick and schedules the next period from
the current clock time), so the app's interval callback runs once. To see
each tick, advance one period at a time, or schedule the timer with the
`catch_up` missed-tick policy (`missed_ticks: "catch_up"` on the `timer`
request, `TimerMissedTicks::CatchUp` in Rust), which keeps every overdue tick
and delivers them one per `poll_runtime`, in deadline order. The timers of the
Python and Go app layers (`set_interval`, `SetInterval`) always coalesce, so
step their pilots one period at a time.

In Rust the pilot dereferences to its `Session`, so `submit`, `focus`,
`set_stylesheet` and `query` work on it directly. In Python, `call(op, ...)`
sends any document request.

The calculator example's tests click its buttons and type on its keyboard
bindings with a pilot, feeding each routed action to the same `handle`
function its event loop uses:

```rust
let mut app = App::new()?;
for label in ["7", "×", "6"] {
    app.click(label)?;
}
assert_eq!(app.active, Some(Op::Multiply));
assert_snapshot!(app.pilot, "calculator_pending_multiply");
```

When the app's own step function polls input, as in the tutorial, call
`inject_interaction` and let the app poll instead.

## Accessibility snapshots

What a screen reader hears is worth a test of its own: an icon-only button
without a name passes every frame snapshot. Python and Go pilots compare the
linear screen-reader text and the accessibility tree with stored files:

```python
async with app.run_test(size=(40, 6)) as pilot:
    pilot.assert_accessibility_snapshot("player")   # snapshots/player.a11y.txt and .a11y.json
    assert pilot.accessible("#play")["name"] == "Play"
```

```go
pilot := tuitest.RunTest(t, NewPlayer(), 40, 6)
pilot.AssertAccessibilitySnapshot("player")         // testdata/snapshots/player.a11y.*
if pilot.Accessible("#play").Name != "Play" { t.Fatal("unnamed") }
```

`NAME.a11y.txt` holds the `accessibility_text` rendering and `NAME.a11y.json`
the `accessibility_tree` reply without cell bounds, indented with sorted
keys. Trees are compared as JSON values, so a file written by either
language matches the other. The update rules are those of frame snapshots
(`TERMITE_UPDATE_SNAPSHOTS`, `CI`); a mismatch writes `.new` files and shows
a line diff. `termite_tui.testing.assert_accessibility_snapshot(source,
name)` and `termitetest.AssertAccessibilitySnapshot(t, session, name)` work on
any session. Pilots also return `accessibility_tree`, `accessibility_text`,
`accessibility_events` and, for apps started with `screen_reader=True`
(Go: `ui.WithScreenReader()`), the `screen_reader_transcript` lines.

## Count the bytes a frame writes

`termite::testing::terminal_update(previous, frame)` returns the bytes the
default fullscreen adapter writes to the terminal to replace `previous` with
`frame`: the same cell diff, cursor moves and style changes a live session
sends. Pass `None` for a freshly erased screen. A test can use it to check
that an update stays small, for example that changing one label writes a few
dozen bytes instead of repainting the screen:

```rust
use termite::testing::terminal_update;

let before = session.draw()?;
session.update(&[update])?;
let after = session.draw()?;
assert!(terminal_update(Some(&before), &after).len() < 100);
```

The frame benchmarks use it to report bytes per frame; see
[Benchmarks](benchmarks.md).

## Run the tests

```sh
cargo test --locked --workspace --all-targets   # Rust, including the examples' tests
just snapshot-bindings                          # Python and Go snapshot tests
just snapshots-update                           # accept changed Rust snapshots
```

`just snapshot-bindings` runs
[`tests/verify-snapshot-bindings.sh`](../tests/verify-snapshot-bindings.sh). It
builds the C ABI library and runs
[`tests/python/test_snapshots.py`](../tests/python/test_snapshots.py) and the
[Go helper's tests](../bindings/go/termitetest/snapshot_test.go). The Python
to-do test and the Go greeting test compare against the snapshot files the
Rust tests store, which proves that every API writes the same bytes. CI runs
this script on Ubuntu and macOS.
