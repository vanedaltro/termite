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
return `TERMITE_UNSUPPORTED` (10). Termina, Termion, and Termwiz are reserved
backend names while their adapters are being evaluated.

| Document operation | Fields and result |
| --- | --- |
| `transport_capabilities` | Returns transport capabilities and the last synchronized physical area |
| `set_cursor` | Takes `cursor` with a zero-based `column` and `row`, or null for hidden |
| `cursor` | Returns the effective local cursor or null |
| `clear_viewport` | Clears the visible terminal region. The next draw repaints from the retained view |
| `insert_before` | Takes plain `text` with newline-separated lines and inserts it above an inline viewport. Each line clips to the current width |

Inline insertion uses full-screen line feeds when the viewport reaches
the bottom of the terminal. The emulator determines how much scrollback
it retains. `scrolling_regions` reports false for this fallback.

Run `cargo run --locked -p termite-tui --example transport -- inline`
or pass `fixed` to try the example. Escape closes the session. In inline
mode, press `l` to insert a line above the viewport.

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
