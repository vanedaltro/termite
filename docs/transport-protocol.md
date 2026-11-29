# Terminal transport options

ABI 1.4 adds `TERMITE_CAP_TRANSPORT_OPTIONS` and `termite_open_with_options`.
Existing constructors keep their behavior. Native Rust uses
`Session::open(SessionOptions, Theme)`. C++ uses `Session::with_options`,
Go uses `termite.OpenWithOptions`, and Lua uses `termite.open_options` with
the versioned options document. Python accepts the inner options mapping
as `Session(options=...)` and writes the versioned document.

```json
{
  "version": 1,
  "options": {
    "backend": "crossterm",
    "viewport": {"kind": "fixed", "x": 4, "y": 2, "columns": 40, "rows": 8},
    "input": {"mouse": true, "paste": true}
  }
}
```

Use `"backend": "memory"` with `{"kind":"headless","columns":40,"rows":8}`
for in-memory sessions. Crossterm supports `{"kind":"fullscreen"}`,
`fixed`, and `{"kind":"inline","rows":6}`. Inline mode obtains the
current cursor row from the terminal. Both fixed and inline render on
the primary screen. Fixed regions are clipped to the screen and mouse
reports outside them are discarded. All coordinates used by views,
semantic input, and inspection are local to the visible region. A resize
reports the visible dimensions.

Use `transport_capabilities` to inspect the backend, configured viewport,
physical area, requested and effective input modes, and available
operations. Requests for unavailable backend and viewport combinations
return `TERMITE_UNSUPPORTED` (10). Termina, Termion, and Termwiz are opt-in
fullscreen output adapters on Unix. Build the Rust crate or shared library
with `backend-termina`, `backend-termion`, or `backend-termwiz`. These adapters
share the same normalized input path and mode ownership as Crossterm.
Use `backend_profiles` to discover which adapters and viewports the installed
library can open.

Rust custom drawing can set a base `AttributedStyle` through
`CellBuffer::paint_attributed`. `CellBuffer::text_attributes` and
`Frame::text_attributes` report the resolved attributes, including on a
wide glyph's continuation columns. The legacy frame snapshot still reports
colors and bold in its original format.

Crossterm, Termina and Termion emit ANSI text attributes. The terminal
determines whether it renders effects such as blink, double underline and
underline color. Termwiz uses a single intensity setting and selects bold
when a cell requests both bold and dim.

| Document operation | Fields and result |
| --- | --- |
| `transport_capabilities` | Returns transport capabilities and the last synchronized physical area |
| `set_cursor` | Takes `cursor` with a zero-based `column` and `row`, or null for hidden |
| `cursor` | Returns the effective local cursor or null |
| `clear_viewport` | Clears the visible terminal region. The next draw repaints from the retained view |
| `scroll_rows` | Takes local `top`, exclusive `bottom`, and signed `amount`. Positive values move content up. The next draw repaints the retained view |
| `insert_before` | Takes plain `text` with newline-separated lines and inserts it above an inline viewport. Each line clips to the current width |

Set `scrolling_regions: true` in the options on a compatible ANSI
terminal to enable temporary scroll margins in the Unix Crossterm
fullscreen profile. The operation resets the margins before returning.
Other profiles report the capability as false. Inline insertion uses
full-screen line feeds when the viewport reaches the bottom of the
terminal. The emulator determines how much scrollback it retains.

Run `cargo run --locked -p termite-tui --example transport -- inline`
or pass `fixed` to try the example. Escape closes the session. In inline
mode, press `l` to insert a line above the viewport.
Press `w` twice to replace a wide-glyph label with a single-cell label.

## Inspection and authoring

| Document operation | Fields and result |
| --- | --- |
| `inspect` | Takes an optional stylesheet `selector`. Returns local geometry, mounted components, focus, cursor, and frame dimensions |
| `inspect_cell` | Takes `column` and `row`. Returns the glyph, display width, style, owner key, and optional semantic text target. Out-of-range cells return null |
| `snapshot_svg` | Returns the current logical frame as an SVG string in `svg`. The fixed export palette keeps snapshots reproducible |
| `watch_stylesheet` | Takes the path to a local UTF-8 stylesheet. Draw and diagnostic polling detect file changes |
| `unwatch_stylesheet` | Stops watching the file |
| `report_diagnostic` | Takes `level` (`info`, `warning`, or `error`), `message`, and an optional mounted component `key` |
| `poll_diagnostic` | Returns the next diagnostic or null. Stylesheet syntax errors include the source file and a one-based line and column |

Invalid edits preserve the last valid stylesheet. A watched file can be
replaced atomically. A syntax or file-read diagnostic is reported once per
observed content or error. Runtime diagnostics carrying a key include the
component's mount generation. The session retains the latest 64 diagnostics.

### Compose a view

Use each language's helpers to build the same document nodes. The dashboard
examples accept `--compose` and render a styled label, row and column layouts,
and a keyed table row.

| API | Helpers |
| --- | --- |
| Rust | `Node::label`, `Node::styled`, `Node::row`, `Node::column`, and `TableRow::new` |
| C | `termite_authoring.h` provides a caller-owned writer for labels, styles, groups, table rows, and submit documents |
| C++ | `termite_authoring.hpp` provides label, group, table row, and submit builders returning strings |
| Python | `termite_tui.authoring` builds document dictionaries for labels, rows, columns, and table rows |
| Go | `LabelNode`, `RowNode`, `ColumnNode`, and `TableRow` build values for `encoding/json` |
| Lua | `require("termite_authoring")` builds JSON with label, style, layout, table row, and submit helpers |

The native `document::replay` driver reads newline-delimited commands and
emits one JSON reply per line. The staged scripts run the same commands over
the foreign runtime calls. Use the headless viewport, normalized injection,
and explicit clock advances to keep replay deterministic.
