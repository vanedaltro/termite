# Live inspector (devtools)

The live inspector shows what a running Termite application is doing. It
covers the mounted component tree, the stylesheet rules behind each
component, widget state, an event log and frame timings. You can edit the
stylesheet while the application runs. The inspector has two views:

- A **browser inspector** that a session serves on `127.0.0.1` while the
  application keeps running in its terminal.
- A **terminal inspect mode** that outlines and names the component under
  the mouse, so you can inspect without a browser.

The inspector is off unless you turn it on. A session that never starts it
keeps no event log, takes no frame timings, paints no overlay and runs no
server thread. A test checks this.

## Turn it on

Use one of these three switches. Each one starts event capture and terminal
inspect mode. The browser inspector also needs the `devtools` Cargo
feature. The C library that the C, C++, Python, Go and Lua bindings load
includes it by default, and the `browser` feature turns it on for Rust.

**Environment variable.** Run any application with `TERMITE_DEVTOOLS=1`.
Each live terminal session the application opens starts the inspector.
Set `TERMITE_DEVTOOLS_URL_FILE` to a path to receive the browser URL in a
file that only your user can read:

```sh
TERMITE_DEVTOOLS=1 TERMITE_DEVTOOLS_URL_FILE=/tmp/termite-devtools \
    cargo run --locked -p termite-tui --features devtools --example dashboard
```

In another terminal, open the URL in that file. Without the file, press F12
in the application: the inspect mode banner shows the URL.

**Rust API.**

```rust
use termite::devtools::DevtoolsOptions;

let status = session.start_devtools(DevtoolsOptions::default())?;
eprintln!("inspector: {}", status.url.unwrap_or_default());
// ...
session.stop_devtools()?;
```

Use `DevtoolsOptions::new().with_server(false)` to capture events and use
inspect mode without a server. `with_event_limit` sets the size of the event
log, from 1 to 4096 entries. The default is 256.

**Document protocol.** Every language binding can send these requests:

```json
{"op": "devtools_start"}
{"op": "devtools_start", "server": false, "event_limit": 64}
{"op": "devtools_stop"}
```

The browser example shows the inspector next to the terminal page:

```sh
cargo run --locked -p termite-tui --features browser --example browser -- --devtools
```

It prints the terminal URL, then the inspector URL.

## The browser inspector

The inspector page polls the session about twice a second. It has these
panels:

- **Components** lists the mounted tree in depth-first order. Each entry
  shows the component's kind, `#id`, `.classes`, key and arranged bounds as
  `[x, y, width, height]`. Hidden components show `(hidden)`.
- **Accessibility**, the second tab beside Components, lists the semantic
  tree from `accessibility_tree`: each node's role, name, value and states,
  position and live setting, indented by depth. Selecting a node selects
  its component, and a component selected in terminal inspect mode is
  highlighted here too. Below the tree is the linear screen-reader text
  from `accessibility_text`. See the
  [accessibility tree](dashboard-protocol.md#accessibility-tree).
- **Computed style** opens when you select a component. The terminal also
  outlines that component. The panel lists every stylesheet rule that
  matches, starting with the highest priority. Each rule shows its most
  specific matching selector, the specificity as (ids, classes and states,
  kinds), and its declarations. A struck-out declaration has lost to a
  later or more specific one. The final values table shows the winning
  value of each property and the selector it came from. The painted cell
  shows the actual colors of the component's first visible cell.
- **Widget state** shows the `widget_state` reply for a selected widget.
- **Contrast** (ABI 1.139) audits the frame with
  [`contrast_audit`](dashboard-protocol.md#contrast-checks) while **Mark
  low-contrast text in the terminal** is checked. It lists each run of text
  below the chosen level (AA, 4.5:1, or AAA, 7:1) with its component key,
  colors and ratio, counts the runs whose colors come from the terminal's
  palette and cannot be measured, and paints each finding on a yellow
  (indexed color 11) background in the terminal. Use it to check a custom
  theme or a stylesheet edit as you make it.
- **Stylesheet** shows the source the session applies. Edit it and choose
  **Apply**. Edits go through the same path as a watched stylesheet file
  reload. An invalid edit keeps the last valid stylesheet and reports the
  line and column of the error. Both outcomes also reach `poll_diagnostic`.
  If the application also watches a stylesheet file, the next change to
  that file replaces your edit.
- **Events** lists routed input with its target and outcome, application
  actions, focus changes, widget outcomes such as edits and selections,
  inspector selections and stylesheet edits. Filter the list by kind or by
  text. Pointer motion is not recorded, so it cannot flood the log.
- **Frame timings** lists recent drawn frames. Each frame shows its pass,
  the render time and the terminal flush time in microseconds. The pass is
  `layout` when Termite arranged and painted the tree, `paint` when it
  repainted the previous arrangement, or `cached` when nothing changed.
  Termite arranges and paints in one pass, so the inspector does not report
  layout and paint times separately. A headless session has no flush time.

The **Terminal inspect mode** checkbox turns inspect mode on in the
application. **Clear outline** removes the selection outline.

## Terminal inspect mode

While the inspector runs, press **F12** to turn inspect mode on or off.
**Escape** also turns it off. In inspect mode:

- A banner in the top-left corner shows how to leave inspect mode. It also
  shows the inspector URL while the server runs.
- The component under the mouse gets a bright magenta outline. A label
  below the pointer names it, for example `button#save.primary key=3 18x1`.
- A left click selects the component instead of activating it. The outline
  turns magenta and stays after you leave inspect mode. The browser
  inspector follows the selection.
- Other keys reach the application.

The outline tints the background of the component's edge cells. Glyphs,
hit testing and text targets do not change. The overlay is part of the
frame that `draw`, `inspect_cell` and the snapshot operations report. When
the inspector stops or the selection is cleared, the next frame matches a
session without the inspector.

F12 has this meaning only while the inspector runs. Otherwise the key
reaches the application unchanged.

## Document operations

These operations need ABI 1.128. `devtools_tree`, `devtools_style` and
`devtools_stylesheet` also work while the inspector is stopped. The other
operations return an error until `devtools_start` runs.

| Operation | Fields | Reply |
| --- | --- | --- |
| `devtools_start` | Optional `server` (default `true`), optional `event_limit` (1 to 4096, default 256) | The status |
| `devtools_stop` | | `{"stopped": bool}` |
| `devtools_status` | | `active`, `server`, `url` (or null), `inspect_mode`, `selected`, `contrast_overlay` (ABI 1.139, the overlay level or null), `event_limit`, `events` retained, `dropped`, and `servers`, the number of inspector server threads in the process |
| `devtools_tree` | | `nodes`: each has `key`, `generation`, `kind`, `id`, `classes`, `parent`, `depth` and `bounds` (`[x, y, width, height]` or null), plus `focus` and `selected` |
| `devtools_style` | `key` | `key`, `kind`, `id`, `classes`, `inline`, `rules` (lowest priority first, each with `index`, `selector`, `specificity` and `declarations` of `property`, `value`, `important` and `applied`), `values` (the winning `property`, `value`, `important`, `selector` and `rule`), and `cell` (the first visible cell's `column`, `row`, `symbol`, encoded and CSS `foreground` and `background`, and `bold`) |
| `devtools_events` | Optional `since` sequence number and `kinds` list | `events` (each with `sequence`, `time_ms`, `kind`, `key` and `detail`), `retained` and `dropped` |
| `devtools_timings` | | `frames`: the last 32 drawn frames, each with `sequence`, `pass`, `render_us` and `flush_us` |
| `devtools_select` | `key` or null | `{"selected": key}`. The terminal outlines the component with indexed color 5 |
| `devtools_inspect_mode` | `enabled` | `{"inspect_mode": bool}` |
| `devtools_contrast_overlay` | `level` (`aa` or `aaa`) or null | `{"contrast_overlay": level}`. ABI 1.139. The terminal marks each run `contrast_audit` reports at that level with indexed color 11 |
| `devtools_stylesheet` | | `{"css": source}` |
| `devtools_apply_stylesheet` | `css` | `applied`, and a `diagnostic` with `message`, `line` and `column` when the edit was rejected |

Event kinds are `input`, `action`, `focus`, `widget`, `inspect`,
`stylesheet` and, from ABI 1.149, `protocol`. A `protocol` event has a null
`key` and a `detail` with the `op` and the `ignored` request keys: keys
that Termite 0.6 accepted but ignored on an operation, or a legacy `input`
kind, that takes no fields. Termite 0.7 rejects such keys with a syntax
error, so it no longer records `protocol` events; the kind stays valid in
`devtools_events` filters (see
[what ABI 1 freezes](dashboard-protocol.md#what-abi-1-freezes)). `time_ms` uses the session clock, so a headless replay
reports the same times on every run. When the log is full, the oldest event
leaves it and `dropped` increases.

The [devtools fixture](../tests/fixtures/devtools.ndjson) replays these
operations through all six language APIs.

## Security

The browser inspector can read the whole interface and change the
stylesheet. Treat its URL like a password.

- The server listens only on the IPv4 loopback address `127.0.0.1`, on a
  random port. Other machines cannot connect to it.
- The URL carries a random 192-bit token in its fragment. The browser does
  not send the fragment to the server, and the page removes it from the
  address bar. Each API request must send the token in the
  `X-Termite-Token` header. Its `Origin` and `Host` headers must also match
  the server exactly, which blocks requests from other websites and DNS
  rebinding.
- The API runs only the inspector operations above, `widget_state`, the
  read-only `contrast_audit`, `accessibility_tree` and
  `accessibility_text`. It cannot submit views, inject input or read files.
  Each request body is
  limited to 1 MiB.
- Responses carry `Content-Security-Policy: default-src 'self'`,
  `no-store`, `nosniff` and `no-referrer` headers. The page loads no
  external scripts, styles or fonts.
- `TERMITE_DEVTOOLS_URL_FILE` is created with mode 0600 on Unix.
- Other local users or processes that can read your files, environment or
  terminal may see the URL. Do not enable the inspector on a shared machine
  or in production.

## How it works

The server thread never touches the session. It serves the static page
and forwards each authorized request to the session's owner thread
through a bounded queue. The session answers queued requests while it
polls for input or draws. A session that serves the inspector checks the
queue at least every 40 milliseconds while it waits for input. When an
answer changes what the terminal shows, such as a selection or a stylesheet
edit, the wait ends early so the application redraws. A host loop that
neither polls nor draws for a long time can call `service_devtools`. The
browser transport answers the queue between its own requests. Stopping the
inspector, closing the session or dropping it stops the server thread and
waits for it to exit.

## Limitations

- Final values are listed by authored property. Shorthand properties, such
  as `padding` and `padding-left`, are listed separately as written, even
  where one overrides the other.
- The painted cell is the first visible cell of the component. Borders and
  padding can make it differ from the text color.
- The inspector shows one session. An application with several sessions
  gets one server, and one URL, for each session.
