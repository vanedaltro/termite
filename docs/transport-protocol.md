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
the primary screen. Fixed regions are clipped to the screen. Button
presses and wheel reports outside a fixed or inline viewport are
ignored. In `poll_interaction`, motion, drag and release still reach
the dispatcher so hover can end and captured gestures can complete.
An outside primary release also clears hover when there is no
explicit capture.
An uncaptured outside report has no hit target. Coordinates are
relative to the viewport, with positions above or to its left clamped
to zero. A resize reports the visible dimensions.

From ABI 1.146 the options also take `accessibility`:
`{"screen_reader": true}` writes a linear screen-reader transcript instead
of painting cells, in every terminal viewport, `{"reduced_motion": true}`
starts with reduced motion on, and `{"environment": true}` also applies
`TERMITE_SCREEN_READER` and `TERMITE_ACCESSIBILITY`. The [document
protocol](dashboard-protocol.md#screen-reader-mode) describes the mode.

Use `transport_capabilities` to inspect the backend, configured viewport,
physical area, requested and effective input modes, and available
operations. Requests for unavailable backend and viewport combinations
return `TERMITE_UNSUPPORTED` (10). Termina, Termion, and Termwiz are opt-in
fullscreen output adapters on Unix. Build the Rust crate or shared library
with `backend-termina`, `backend-termion`, or `backend-termwiz`. These adapters
share the same normalized input path and mode ownership as Crossterm.
Use `backend_profiles` to discover which adapters and viewports the installed
library can open.

### Text attributes by profile

Rust custom drawing can set a base `AttributedStyle` through
`CellBuffer::paint_attributed`. `CellBuffer::text_attributes` and
`RenderedFrame::text_attributes` report the resolved attributes, including on a
wide glyph's continuation columns. The legacy frame snapshot still reports
colors and bold in its original format.

The logical frame retains the resolved attributes on every profile.

| Profile | Display behavior |
| --- | --- |
| Crossterm, Termina and Termion | Emit ANSI conceal, slow and rapid blink, double underline, overline and underline color. The terminal determines which effects are visible. |
| Termwiz on Unix | Emits conceal, slow and rapid blink, and double underline. Its terminfo renderer uses the default underline color and omits overline. A cell requesting both bold and dim displays bold. |
| Browser | Hidden glyphs retain their cell width and background. Slow and rapid blink use 1 s and 0.4 s periods and retain their phase across frame updates. The browser shows a steady glyph when reduced motion is requested. Double underline, overline and underline color are rendered in CSS. |
| SVG export | Renders decorations and conceal in a static frame. Glyph ink is clipped to each grapheme's allocated cells. Decorations use pixel-aligned bands across those cells, including spaces, and preserve their resolved colors at the export's native resolution. Blinking glyphs use their visible phase. |

Terminal hyperlink runs use the same backend attribute fallbacks as
ordinary glyphs. Termwiz uses SGR 21 for double underline and the
default underline color in both cases.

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

### Clipboard export and terminal bell

ABI 1.86 adds explicit, write-only transport effects. Native Rust uses
`Session::set_clipboard_export`, `Session::copy_to_clipboard` and
`Session::bell`, which return a `TransportEffect`.

| Document operation | Fields and result |
| --- | --- |
| `set_clipboard_export` | Takes `enabled`. Export is off until the application opts in |
| `clipboard_export` | Returns `{"enabled": bool}` |
| `copy_to_clipboard` | Takes UTF-8 `text`, replaces the session clipboard, and exports it when enabled on a capable transport |
| `bell` | Requests one terminal bell |

Both effects return `{"effect":"emitted"}` when the command was written,
or `{"effect":"unavailable","reason":...}`. The reason is `disabled`
(export is off), `headless`, `suspended`, `gesture` (a browser copy outside
a key press or pointer button) or `unsupported`. The session clipboard
keeps the copied text in every case, and editor copy, cut and Ctrl+V
continue to use it. An empty `text` exports an empty payload and leaves
the session clipboard as an empty string. Effects never repaint or change
the frame, focus or editor state. A closed session rejects them.

A live terminal receives one OSC 52 write, `ESC ] 52 ; c ; <base64> ESC \`,
carrying the text's exact UTF-8 bytes, or one BEL byte. They are written
immediately after the last flushed frame through the fullscreen adapter
or the fixed and inline panel. Termite never sends an OSC 52 query, so a
terminal response cannot change the session value. Terminal and emulator
settings decide whether the copy is accepted and how the bell is shown
or heard.

`transport_capabilities` reports `clipboard_export` and `bell`. They are
true only while a live terminal is attached and not suspended, and
`clipboard_export` also requires the opt-in.

| Profile | Clipboard export | Bell |
| --- | --- | --- |
| Crossterm fullscreen, fixed and inline; Termina, Termion and Termwiz fullscreen | OSC 52 when enabled | BEL |
| Suspended terminal | Unavailable, local value kept | Unavailable |
| Headless memory session | Unavailable, local value kept | Unavailable |
| Browser client | Written with `navigator.clipboard` when copied while dispatching a key press or pointer button | Unavailable |

The browser host attaches the copied text to the response for that input.
In ABI 1.110 the gesture also covers routing the input, so the Ctrl+C copy of
a [screen text selection](dashboard-protocol.md#screen-text-selection) reaches
the page.
The page writes it within the gesture's activation and reports the
result with a `termite:clipboard` event. Browser permission policy decides
whether the write succeeds.

Run `cargo run --locked -p termite-tui --example transport -- inline`
or pass `fixed` to try the example. Escape closes the session. In inline
mode, press `l` to insert a line above the viewport.
Press `w` twice to replace a wide-glyph label with a single-cell label.

## Inspection and authoring

| Document operation | Fields and result |
| --- | --- |
| `inspect` | Takes an optional stylesheet `selector`. Returns local geometry, mounted components, focus, cursor, and frame dimensions |
| `inspect_cell` | Takes `column` and `row`. Returns the glyph, display width, style, owner key, and optional semantic text target. Set `attributes: true` to include text attributes. Out-of-range cells return null |
| `snapshot_attributed` | Returns `version: 1` and `snapshot`, the hexadecimal bytes of the current attributed frame |
| `snapshot_svg` | Returns the current logical frame as an SVG string in `svg`. The fixed export palette keeps snapshots reproducible |
| `snapshot_text` | Returns `version: 1` and `text`, the current frame as reviewable [snapshot text](testing.md#the-snapshot-format) (ABI 1.127) |
| `snapshot_diff` | Compares snapshot texts and returns a cell diff and an HTML report. See [snapshot testing](dashboard-protocol.md#snapshot-testing) (ABI 1.127) |
| `watch_stylesheet` | Takes `path`, the path to a local UTF-8 stylesheet. Draw and diagnostic polling detect file changes |
| `unwatch_stylesheet` | Stops watching the file |
| `report_diagnostic` | Takes `level` (`info`, `warning`, or `error`), `message`, and an optional mounted component `key` |
| `poll_diagnostic` | Returns the next diagnostic or null. Stylesheet syntax errors include the source file and a one-based line and column |

The opt-in [live inspector](devtools.md) builds on these operations. It
adds a browser inspector, a terminal inspect mode, an event log and frame
timings.

Invalid edits preserve the last valid stylesheet. A watched file can be
replaced atomically. A syntax or file-read diagnostic is reported once per
observed content or error. Runtime diagnostics carrying a key include the
component's mount generation. The session retains the latest 64 diagnostics.

### Attributed snapshots and stylesheet flags

ABI 1.56 advertises `TERMITE_CAP_ATTRIBUTED_SNAPSHOT`. The
`termite_snapshot_attributed` symbol uses the same two-pass buffer contract
as `termite_snapshot` and reads the same last successful `termite_draw`.
The `snapshot_attributed` document operation is available through the
shared document API and reads the current logical frame.

An attributed snapshot starts with the ASCII bytes `TMAS`, a little-endian
`u16` version (`1`), and little-endian `u16` columns and rows. Each
row-major record contains `u16` width, `u32` foreground, `u32` background,
`u8` bold, `u16` flags, `u32` underline color, `u32` UTF-8 byte length,
and the text bytes. Colors use the same encoding as the legacy snapshot.
A continuation has zero width and an empty string. Its attributes match
its glyph's leading column.

Flags from bit zero through bit nine are dim, italic, overline, reverse,
hidden, strike, single underline, double underline, slow blink, and rapid
blink. The remaining bits are reserved and zero in version 1.

`text-style`, `link-style`, `link-style-hover`, `border-title-style`, and
`border-subtitle-style` take space-separated flags. Use `not` before a flag
to clear it and `none` to clear all flags. `underline2` and `uu` select
double underline, and `blink` selects slow blink. `underline-color` is a
separate widget declaration and accepts theme tokens and indexed colors.
Widget `text-style` and underline color inherit from ancestors. Descendant
selectors can set or clear flags independently of the inherited values.
SVG export draws italic, decorations, reverse, dim and hidden text using the
fixed palette. It captures the visible phase of blinking text.

ABI 1.57 advertises `TERMITE_CAP_ATTRIBUTED_TEXT`. Each `rich_text` span
and each span in a structured border title or subtitle can include an
`attributes` object. It uses the same keys as `inspect_cell` with
`attributes: true`. Omitted values inherit. Use `false`, `"none"`, or a
color code of `0` to clear an inherited boolean flag, underline or blink
mode, or underline color. A grapheme that crosses a span boundary uses
the style, attributes and target of its first code point.

The `markup` node also accepts `[italic]`, `[uu]`, `[not italic]`,
`[underline-color=#rrggbb]`, `[underline-color=default]`, and combinations
such as `[dim strike]`. Close the most recent tag with `[/]` or close a
specific open tag with its name, such as `[/italic]`.

In Rust, use `AttributedRichText` with `Node::attributed_text` or the
attributed border caption builders. For custom drawing, use
`CellBuffer::paint_attributed_text`. `AttributedRichText::from_markup`
parses extended markup.

Markdown scenes, Markdown viewers and contextual help use italic for
emphasis, bold for strong emphasis, and strike for `~~strikethrough~~`.
These attributes combine on nested runs and follow link text when it
wraps, scrolls, or gains focus. Rust callers can obtain the full runs
through `MarkdownDocument::attributed_text` or `into_attributed_text`.

### Compose a view

Use each language's helpers to build the same document nodes. The dashboard
examples accept `--compose` and render a styled label, row and column layouts,
and a keyed table row.

| API | Helpers |
| --- | --- |
| Rust | `Node::label`, `Node::with_style`, `Node::row`, `Node::column`, and `TableRow::new` |
| C | `termite_authoring.h` provides a caller-owned writer for labels, styles, rows, columns, table rows, and submit documents |
| C++ | `termite_authoring.hpp` provides label, row, column, table row, and submit builders returning strings |
| Python | `termite_tui.authoring` builds document dictionaries for labels, rows, columns, and table rows |
| Go | `LabelNode`, `RowNode`, `ColumnNode`, and `TableRow` build values for `encoding/json` |
| Lua | `require("termite_authoring")` builds JSON with label, style, layout, table row, and submit helpers |

The native `document::replay` driver reads newline-delimited commands and
emits one JSON reply per line. The staged scripts run the same commands over
the foreign runtime calls. Use the headless viewport, normalized injection,
and explicit clock advances to keep replay deterministic.
