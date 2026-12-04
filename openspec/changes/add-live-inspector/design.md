# Design for the live inspector

## Context

A session belongs to its owner thread. Its existing inspection operations
(`inspect`, `inspect_cell`, `widget_state`, snapshots, `watch_stylesheet`
and `poll_diagnostic`) read session state when the host program asks. The
browser transport already serves a session over tiny_http on loopback, with
a token in the URL fragment and host and origin checks. The stylesheet
cascade ranks declarations by `(important, specificity, rule order,
declaration order)`, but it kept no selector text and no authored
declarations to explain the result.

## Goals and non-goals

Goals: a live view of the component tree, computed styles, widget state,
events and frame timings, plus live stylesheet editing, reachable from all
six APIs. A terminal-only inspect mode. No behavior or cost while the
inspector is stopped.

Non-goals: remote access, editing anything other than the stylesheet,
Textual's devtools console protocol, and per-phase layout and paint timings.
Termite arranges and paints in one pass.

## Decisions

### One optional box on the session

`Session` gains `devtools: Option<Box<Devtools>>`. Every hook first checks
that the box exists: event recording, focus observation, frame timing,
overlay painting, inspect-mode interception and request servicing. A
stopped inspector costs one branch at each hook. It allocates nothing,
spawns no thread and leaves frames, replies and routing unchanged. The
`a_session_without_the_inspector_captures_nothing_and_runs_no_server` test
checks this. Starting the inspector afterwards shows an empty log and no
timings. A process-wide counter of running server threads stays at zero.

### Capture at the existing choke points

Routed input is recorded after `poll_interaction` routes it. Legacy `poll`
outcomes are recorded in `poll`, actions are derived from outcomes, widget
outcomes from `queue_widget` and field validation, and focus changes by
comparing the focused key at each poll and draw. That also catches
programmatic `focus` calls. Pointer motion is skipped so it cannot flush the
log. The log is a `VecDeque` ring with a configurable limit (1 to 4096,
default 256) and a dropped counter. Times use the session clock, so headless
replays are deterministic.

### Explain the cascade from the same data

Each parsed `Selector` keeps its expanded text, and each `Rule` keeps its
authored declarations, with variables expanded and `!important` split off.
`Styles::matched_rules` uses the same `Selector::matches` and the same
sibling positions as paint. For each rule it returns the most specific
matching selector, as the cascade does. The inspector ranks authored
declarations by `(important, specificity, rule index, order)`, marks the
winner of each property as applied, and reports the painted style of the
component's first visible cell next to the declared values. Shorthand
properties are listed as written, which is a documented limitation.

### Overlay on a presented copy

The session's own frame is never modified. `draw` and `inspect_frame` pass a
clone to `present_devtools`, which tints the background of the selected
component's edge cells with indexed color 5. In inspect mode it tints the
hovered component with color 13 and writes a one-line label or a banner.
The cell storage is copy-on-write, so the copy costs only while an overlay
shows. Hit testing, text targets and repaint caching keep using the clean
frame. The presented copy is what the terminal, the browser transport,
`inspect_cell` and snapshots see. After stopping, or after clearing the
selection, frames are byte-identical to a session without the inspector.

### Inspect mode in routing

`devtools_intercept` runs after the routing target is resolved and before
clicks, shortcuts and widgets. F12 toggles inspect mode. Escape leaves it.
Pointer events update the hover cell, and a left press selects the hit
component and consumes its release. Everything else passes through. The
intercept returns `None` immediately while the inspector is stopped, so F12
still reaches applications that bind it.

### A server thread that never touches the session

`devtools::server` binds tiny_http to `127.0.0.1:0` and creates a 24-byte
token with `getrandom`. It serves `index.html`, `devtools.js` and
`devtools.css` from `include_str!`, with no CDN. API requests must carry the
exact `Host`, the page `Origin` and the token header. The token is compared
in constant time. Each request body is bounded and forwarded through a
bounded `sync_channel` to the owner thread, and the server waits up to 5
seconds for the answer. The session drains the queue in `next_input`,
`draw`, `service_devtools` and the browser transport loop. A live wait is
capped at 40 milliseconds while serving. When an answer changes the display
(a selection, inspect mode or a stylesheet edit), the wait ends early so the
host redraws. The page runs a whitelist of document operations through
`document::execute_inspector`. Dropping the server unblocks tiny_http,
answers pending calls and joins the thread.

### Stylesheet edits through the reload path

`refresh_stylesheet` previously applied watched file content inline. That
code moves into `reload_stylesheet`, which applies the source, keeps the
last valid stylesheet on error, adds a line and column to style errors and
queues the diagnostic. Watched files and inspector edits share it. The
session stores the last applied source for display.

### Protocol and feature gating

The eleven `devtools_*` operations are part of the document protocol on
every build. With `server: false` they need no feature, which makes the
shared fixture deterministic. `devtools_start` with the default
`server: true` fails with an unsupported operation when the library lacks
the `devtools` feature. The C library enables it by default, so every
binding can serve the inspector. The `feature_capabilities` catalog keeps
its frozen list, because an existing fixture checks it exactly. Consumers
gate on ABI 1.NEXT.

## Risks

- A local HTTP surface. It is opt-in, on loopback only, behind a token and
  host and origin checks, and limited to a whitelist. The URL file is
  written with mode 0600. The security section of `docs/devtools.md` covers
  the residual risk that other local processes can read the URL.
- Inspector answers wait for the owner thread. A host that neither polls nor
  draws delays them, so `service_devtools` is public and requests time out
  with 503 after 5 seconds.
- Selector text adds memory per rule. It is proportional to the stylesheet
  source and paid once per stylesheet load.
